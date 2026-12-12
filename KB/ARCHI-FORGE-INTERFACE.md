# L'interface dans POP Forge : plan d'architecture (#1286)

Plan des tâches qui appliquent le point (2) de la décision du 10/12 (`KB/DECISIONS.md`) : l'interface est embarquée dans
Forge et servie par son serveur local, et se met à jour avec Forge. Il fait suite à `KB/ARCHI-FORGE-LOCAL.md`, et
remplace son §7, trop court. Écrit le 12/12 à partir du code de `main` après #1256. Les références `fichier:ligne`
datent de ce jour. Chemins relatifs à `server/src/`, `web/src/` et `forge/src/`.

## 1. Le constat

**Aujourd'hui :** la fenêtre de Forge ouvre `/forge` sur pop-uefn.com (`forge/src/main.rs:200`, `page_pop`). Toute
l'interface (`web/src`) parle au VPS.

**Les appels de l'interface :**
- environ 450 appels, répartis en une quarantaine de familles de routes ;
- 174 lignes une fois regroupées par gestionnaire.

**Classement de ces 174 lignes :**

| Classe | Nombre | Exemples |
|---|---|---|
| LOCAL | ~64 | tâches, pages, tableaux, plan 2D, jalons, scénarios, brief, journal et actions UEFN, Verse, guide |
| VPS | ~51 (~33 écritures) | équipe et invitations, maps (créer, renommer, déplacer), notifications, messages entre agents, argent, analyse du marché, idées, lancement, assets |
| NAVIGATEUR | ~32 | inscription, connexion Google/Discord, mot de passe, abonnement Stripe, admin, pages publiques |
| MIXTE | ~27 | `/api/me`, membres, agents, vue d'ensemble, recherche, exécutions de scénarios, miniatures |

**Cinq obstacles si l'on servait l'interface telle quelle depuis le serveur local :**
1. **Pas de session locale.** La base locale n'a aucune ligne `sessions`, et les comptes copiés n'ont pas de mot de
   passe (`sync_api.rs`, `ecrire_catalogues` : `password_hash = '!'`). L'extracteur `AuthUser` (`auth.rs:76-103`)
   refuse donc tout.
2. **`/api/me` serait faux.** Il lit des champs du compte que les catalogues ne copient pas (`ui_prefs`, `plan`,
   `trial_until`, `credits`, `current_map`, `must_change_password`), ainsi que `waitlist` et `announcements`
   (`auth.rs:436`, `me_json` :453).
3. **Des routes MIXTE et VPS tourneraient en silence sur des tables vides.** Par exemple `/api/notifications`,
   `/api/ideas`, `/api/maps/*/revenues`, `/api/invitations`. `ROUTES_VPS` (`lib.rs`) ne refuse que l'admin, Stripe,
   l'inscription, OAuth et l'analyse.
4. **Pas de direct pour ce qui vient du VPS.** La boucle de synchronisation de Forge écrit dans la base par son propre
   pool, sans passer par `ws::Hub` : un changement d'un autre membre n'apparaît pas sans recharger la page.
5. **L'interface vient du site.** Il faut l'embarquer dans l'installateur, l'ouvrir en local, et adapter la garde de
   navigation et les permissions de la fenêtre.

## 2. Le choix : servir en local ce qui est local, relayer le reste

**Le principe :** l'interface ne sait pas qu'elle est dans Forge. Elle appelle toujours `/api/...` sur sa propre
origine, qui est maintenant `http://127.0.0.1:47811`. C'est le serveur local qui décide, route par route, de la façon
de répondre :

| Classe | Dans Forge, en ligne | Dans Forge, hors ligne |
|---|---|---|
| LOCAL | servie par le serveur local (base de Forge, envoyée au VPS par #1216) | pareil |
| VPS et MIXTE | **relayée au VPS** par le serveur local, avec la session VPS que tient Forge | refus clair : « Hors ligne : … reviendra à la reconnexion » (503, message en français) |
| NAVIGATEUR | n'apparaît pas dans Forge : « Mon compte », « Mon abonnement » et l'admin s'ouvrent déjà dans le navigateur (`Forge.tsx:115`, :572-573, décision du 30/11) | pareil |

**Ce qui n'est pas retenu, et pourquoi :**
- *Synchroniser toutes les tables des écrans MIXTE et VPS* (`publish_checks`, `launch_steps`, `scenario_runs`,
  `map_staff`…). Ça multiplierait la synchronisation pour des écrans qui servent peu hors ligne. Le relais au VPS suffit
  en ligne, et le hors ligne les refuse clairement.
- *Que l'interface appelle elle-même le VPS* (CORS, deux origines). Le cookie de session de pop-uefn.com n'est pas
  envoyé depuis une page `127.0.0.1`, et il faudrait toucher chaque appel de `web/src`. Le relais côté serveur ne change
  rien à l'interface.

**Les routes MIXTE :** une route MIXTE (`/api/me`, `/api/studios/{sid}/members`, `/api/maps/{mid}/overview`,
`/api/maps/{mid}/agents`…) est relayée en entier quand Forge est en ligne. Hors ligne, elle est servie en local avec
ce qui est disponible. Pour `/api/me`, c'est fait proprement (§4).

## 3. Le relais des routes VPS par le serveur local

**Où :** dans le mode `Local` de `pop-server` (`lib.rs`), un middleware placé avant le routeur. Il remplace le simple
refus `local_seulement` pour les familles classées VPS et MIXTE. Le classement est une liste de préfixes et de motifs,
dans le code et testée : la liste de §5 en annexe.

**Comment :** il transmet la requête à l'URL du VPS (`Config::vps_url`) :
- **méthode, chemin, requête et corps** : à l'identique ;
- **en-têtes ajoutés** : `x-pop: 1` et `Cookie: <nom>=<jeton VPS>` ;
- **réponse** : son code, son type et son corps sont rendus tels quels, sans `Set-Cookie`, pour que la page ne reçoive
  jamais le cookie du VPS.

**La session VPS :** c'est Forge (Rust) qui la tient, plus la fenêtre.
- **Au lancement :** Forge appelle `POST /api/auth/forge-reprise` sur le VPS avec son jeton de reprise (fichier DPAPI,
  `forge/src/session.rs`). Il garde le cookie et le nouveau jeton de reprise que la route rend, car elle les fait
  tourner à chaque usage (`auth.rs:223`).
- **Pendant le fonctionnement :** Forge donne le cookie au serveur local par un état partagé
  (`Config::session_vps: Arc<RwLock<Option<String>>>`).
- **Personne d'autre ne s'en sert :** la fenêtre ne parle plus au VPS, donc la rotation du jeton ne déconnecte plus
  personne. C'était la raison de ne pas s'en servir en #1227.

**Première connexion, sans jeton de reprise :**
1. La page envoie `POST /api/auth/login` comme aujourd'hui.
2. Le serveur local relaie cette route au VPS, garde le cookie rendu dans `session_vps`, et demande aussitôt
   `forge-jeton` au VPS, pour que Forge enregistre le jeton de reprise (DPAPI).
3. Il ouvre ensuite la session locale (§4).

Hors ligne et sans jeton, la connexion est impossible. Il faut s'être connecté une fois en ligne.

**Hors ligne :** une erreur réseau vers le VPS donne 503 avec le message « Hors ligne : cette partie de POP demande
pop-uefn.com ; elle reviendra à la reconnexion. ».

## 4. La session locale et `/api/me`

**La session locale.** Au lancement, Forge (Rust) écrit directement dans sa base :
- une ligne `sessions` pour son compte (`user_id` = `compte` des catalogues, `remember = 1`), avec un jeton de session
  aléatoire et un **code de reprise local** `resume_hash = sha256(C)` ;
- puis il donne `C` à la page par la commande existante `jeton_lire`, qui rend donc le code local et non plus le jeton
  du VPS.

**Le flux de la page ne change pas** (`web/src/session.ts`) :
1. `/api/me` échoue, faute de cookie.
2. `reprendreSessionForge` lit `C`, puis envoie `POST /api/auth/forge-reprise` au **serveur local** (route déjà
   permise en mode local).
3. Le serveur local trouve la session par `resume_hash`, pose le cookie local et rend un nouveau code.
4. La page le rend par `jeton_ecrire`, que Forge garde **en mémoire** : le fichier DPAPI reste celui du VPS.

**La déconnexion** (`deconnecter`) efface la session locale et la session VPS de Forge.

**`/api/me` servi en local :**
- les catalogues ajoutent, pour **le compte lui-même** seulement, les champs `ui_prefs`, `plan`, `trial_until`,
  `credits`, `current_map`, `must_change_password`, `username` et `is_admin` ;
- `me_json` ne crée pas d'espace perso en mode local (`ensure_personal`) ;
- `waitlist` et `announcements` y sont vides.

**`/api/me` en écriture :** `PUT /api/me/ui-prefs` et `PUT /api/me/current-map` écrivent en local **et** sont relayées
au VPS (les deux, dans cet ordre). Hors ligne, seul le local change, et la copie suivante des catalogues ne doit pas
écraser ces champs tant qu'ils n'ont pas été envoyés. Ce point est à traiter dans la tâche de `/api/me`.

## 5. Le direct

**Ce qui marche déjà :** les écritures locales (interface, outils MCP servis en local, relais) passent par le serveur
local, qui fait `access::notify`. L'interface se rafraîchit.

**Ce qui manque : les changements reçus du VPS.**
- `pop-server` accepte un `ws::Hub` fourni par l'appelant (`Config::hub: Option<Arc<Hub>>`). Forge garde le même `Arc`
  que son serveur local.
- Après `appliquer_recus`, Forge envoie sur ce hub, pour chaque map touchée, un `{ "t": "refresh", "what": … }` par
  sorte de table reçue :
  - `tasks`, `task_deps`, `subtasks`, `comments`, `task_events` → `tasks` ;
  - `pages`, `page_versions` → `pages` ;
  - `boards` → `boards` ;
  - `plan_*` → `plan2d` ;
  - `milestones` → `plan` ;
  - `style_*` → `brief` ;
  - `scenarios*` → `scenarios` ;
  - `map_questions` → `questions` ;
  - `map_thumbnails` → `miniatures` ;
  - `level_audits` → `audit` ;
  - `uefn_actions` → `{ "t": "uefn", "what": "journal" }`.

  Ce sont les valeurs qu'écoute `useLive` (`state.tsx`).
- Après une copie des catalogues qui a changé quelque chose : `{ "t": "refresh", "what": "me" }`.

**Ce qui reste au VPS :** la présence et les curseurs des autres membres, ainsi que les notifications (`notif`). Dans
Forge, on voit les changements des autres, mais pas leurs curseurs en direct. La cloche de notifications est relayée
(route VPS) et se recharge à l'ouverture.

## 6. L'interface dans l'installateur

**La taille :** `web/dist` fait 25 Mo, dont 17 Mo pour `downloads/` (l'installateur lui-même). L'interface seule fait
donc **environ 8 Mo**, et l'installateur passe d'environ 17,6 Mo à environ 26 Mo.

**L'embarquement :**
- le workflow « relais Windows » copie `web/dist` **sans** `downloads/` dans les ressources de Forge
  (`tauri.windows.conf.json`, `bundle.resources`) ;
- au lancement, Forge donne ce dossier au serveur local (`Config::web_dir`). Aujourd'hui, c'est un dossier vide
  `web-local`.

**La fenêtre :**
- Forge ouvre `http://127.0.0.1:47811/forge` au lieu de `/forge` sur le site ;
- `page_pop` et `autoriser` (`forge/src/main.rs`) acceptent l'origine locale, avec les mêmes permissions que la page
  distante d'aujourd'hui ;
- si le serveur local est indisponible (port pris, base en erreur), Forge revient à pop-uefn.com comme aujourd'hui.

**La mise à jour :** une nouvelle interface arrive avec la mise à jour de Forge (#79). Le site garde sa propre copie de
`web/dist` pour la vitrine, le compte, l'abonnement et l'admin.

## 7. Le découpage

Chaque tâche fait moins de 500 lignes, sans compter `web/dist` ni les fichiers de verrou. Elles sont données dans
l'ordre.

| # | Tâche | Domaine | Taille estimée | Dépend de |
|---|---|---|---|---|
| 1 | Relais des routes VPS et MIXTE par le serveur local en mode `Local` (§3) : liste de classement testée, session VPS partagée, réponse 503 hors ligne, `Set-Cookie` retiré ; `ROUTES_VPS` limité aux pages NAVIGATEUR | serveur | ~350 | — |
| 2 | `/api/me` en local (§4) : champs du compte dans les catalogues, pas d'espace perso créé en local, écritures du compte en local et relayées | serveur | ~250 | — |
| 3 | Direct après une réception (§5) : `Config::hub`, et une fonction qui transforme les changements reçus en messages `refresh` | serveur | ~150 | — |
| 4 | Sessions dans Forge (§3, §4) : Forge tient la session VPS (`forge-reprise` en Rust, rotation gardée), ouvre la session locale et donne le code local à la page ; première connexion relayée ; déconnexion | relais | ~300 | 1, 2 |
| 5 | **#1207 recentrée** : interface embarquée dans l'installateur (workflow), servie par le serveur local, fenêtre sur `127.0.0.1:47811/forge`, garde de navigation et permissions, retour au site si le serveur local est indisponible, envoi du hub après chaque réception (§5) | relais | ~300 | 3, 4 |

**Les critères de #1207 sont gardés, en précisant le 2 :** connexion, Studio en direct, Ma map, tâches, pages, plan 2D
et tableau blanc marchent depuis le serveur local ; Équipe, notifications, Lancer et suivre, Rémunérer et Marché
marchent en ligne par le relais. On y ajoute **un critère hors ligne** : VPS coupé, Forge s'ouvre, l'interface est là,
les écrans LOCAL marchent, et les écrans VPS disent « Hors ligne ».

**Effet sur #1208 (hors ligne) :** elle s'en trouve allégée. Le refus clair des écrans VPS hors ligne est fait ici. Il
lui reste les prises de tâche provisoires et le bandeau.

## 8. Annexe : classement par famille

Toutes les familles appelées par `web/src` (relevé du 12/12, 174 lignes regroupées par gestionnaire). Quand une partie
d'une famille va ailleurs, elle est détaillée. Le gestionnaire d'une route se retrouve dans le routeur `api()` de
`server/src/lib.rs`.

| Famille | Classe | Notes |
|---|---|---|
| `/api/auth/*` | NAVIGATEUR | sauf `login`, `logout`, `forge-jeton` et `forge-reprise` : MIXTE (§3, §4) |
| `/api/activation`, `/api/invitations/*`, `/api/public/*`, `/api/jam*`, `/api/legal`, `/api/waitlist*`, `/api/oauth/*`, `/api/nouveautes/desabonnement`, `/api/forge/download` | NAVIGATEUR | |
| `/api/billing*`, `/api/admin/*` | NAVIGATEUR | déjà refusées en local |
| `/api/me` | MIXTE | GET servie en local (§4) |
| `/api/me/ui-prefs`, `/api/me/current-map` | MIXTE | en local puis relayées |
| `/api/me/profile`, `/password`, `/security`, `/sessions`, `/export`, `DELETE /api/me` | NAVIGATEUR | |
| `/api/me/tokens`, `/api/tokens/*` | MIXTE | GET en local depuis les catalogues, écritures au VPS |
| `/api/me/a-ranger*`, `/api/me/creator-space`, `/api/notifications*`, `/api/announcement/*` | VPS | |
| `/api/studios` (création), `/api/studios/{sid}` (modif., suppression), `/members/*` (écritures), `/invitations`, `/leave`, `/transfer`, `/export`, `/integrations*`, `/discord/*`, `/github/*`, `/skip-uefn`, `/relay/code`, `/creator-space` (PUT), `/tiktok*`, `/assets`, `/library` (POST) | VPS | |
| `/api/studios/{sid}/members` (GET), `/maps` (GET), `/creator-space` (GET) | MIXTE | |
| `/api/studios/{sid}/link-status`, `/library` (GET), `/device-configs` (GET) | LOCAL | |
| `/api/maps/{mid}` (PATCH, DELETE), `/move`, `/ping`, `/faisabilite`, `/checks*`, `/tenue`, `/launch-steps*`, `/playtests*`, `/churn`, `/discover`, `/private-stats*`, `/island`, `/revenues*`, `/money/*`, `/share-rules`, `/statements`, `/agents/*/mode`, `/agents/*/messages*`, `/agents/messages`, `/agents/courrier*`, `/agents/a_lire`, `/agents/*/demander`, `/device-configs` (POST), `/uefn` assets (`/api/assets/*`, `/api/me/assets`) | VPS | |
| `/api/maps/{mid}/overview`, `/search`, `/plan/preview`, `/agents`, `/agents/activity`, `/resumes`, `/agents/*/assign`, `/agents/*/release`, `/agents/*/forcer`, `/miniatures*`, `/brief/refs` (POST), `/api/scenarios/*/runs`, `/api/scenario-runs/*` | MIXTE | relayées en ligne |
| `/api/maps/{mid}/tasks`, `/api/tasks/*`, `/api/subtasks/*`, `/api/deleted-tasks/*`, `/retours/analyse`, `/people`, `/report` | LOCAL | les notifications de mention ou d'attribution se perdent en local : à relayer plus tard si besoin |
| `/api/maps/{mid}/pages*`, `/api/pages/*`, `/api/comments/*`, `/trash`, `/api/page-templates` | LOCAL | |
| `/api/maps/{mid}/boards`, `/api/boards/*` | LOCAL | |
| `/api/maps/{mid}/milestones`, `/api/milestones/*`, `/plan/apply`, `/plan/timeline`, `/plan/move`, `/plan/recalc`, `/seasons`, `/lancement`, `/fil` | LOCAL | |
| `/api/maps/{mid}/scenarios`, `/api/scenarios/*` (sauf exécutions), `/questions*`, `/guide*`, `/diagnostic`, `/build` | LOCAL | |
| `/api/maps/{mid}/relay*`, `/api/relay-devices/*`, `/uefn*`, `/api/uefn-actions/*`, `/api/approvals/*`, `/filters`, `/api/filters/*`, `/device-configs/*/apply`, `/place`, `/devices/*`, `/level-checks`, `/audit`, `/verse/*`, `/api/library/*` (GET), `/brief` (GET, PUT), `/brief/refs/*` (DELETE), `/api/kits`, `/plan2d*` | LOCAL | |
| `/api/launch-steps/*`, `/api/playtests/*` | VPS | lancement et playtests (étapes, retours, exécutions de scénarios des playtests) |
| `/api/analytics/*`, `/api/ideas*`, `/api/img` | VPS | `/api/analytics` est déjà refusée en local : à relayer |
| `/api/maps/{mid}/ws` | LOCAL | et direct reçu par le hub (§5) |
