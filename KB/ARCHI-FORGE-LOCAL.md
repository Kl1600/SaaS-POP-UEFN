# POP Forge hybride : plan d'architecture (#1204)

Plan des tâches qui appliquent la décision du 10/12 (`KB/DECISIONS.md`) : Forge sert le MCP en local, les actions
UEFN ne passent plus par le VPS, l'interface est embarquée, et Forge reste utilisable sans VPS. Écrit le 10/12 à partir
du code de `main` (commit `58c6de59`). Les références `fichier:ligne` datent de ce commit.

## 1. Aujourd'hui

```
IA (PC) ──https──► pop-uefn.com/mcp (VPS, server/src/mcp.rs:570)
                     │ uefn::exec (uefn.rs:2101) : journal uefn_actions, file d'attente, annulation
                     ▼
               /api/relay/ws (uefn.rs:431, RelayHub uefn.rs:70)
                     │ wss
                     ▼
            relais dans Forge (link/src/lib.rs:1286 session(), exec_action lib.rs:483)
                     │ http localhost:8000
                     ▼
                   UEFN (PC)
```

- Toute la logique (outils MCP, journal, annulation, plan 2D, moteur, tâches) est dans `server/` (91 fichiers,
  67 912 lignes). Le relais n'est qu'un exécutant distant.
- Forge n'a ni base de données ni serveur HTTP à lui. Seule exception : la page d'état du relais sur `127.0.0.1:47800`
  (`link/src/lib.rs:1541`), qui ne sert qu'à afficher l'état.
- La fenêtre de Forge charge `/forge` sur le POP choisi (`forge/src/main.rs:192-206`).
- Les agents lancés par Forge sont configurés sur `{serveur}/mcp` (`forge/src/agents_locaux.rs:226-241`,
  `forge/src/direct.rs:705`, `:925`, `:1040`).

## 2. Choix : Forge embarque `pop-server` en mode local

### Options étudiées

| Option | Pour | Contre |
|---|---|---|
| **A. Forge fait tourner le même `pop-server`, compilé en bibliothèque, avec sa propre base SQLite (recommandé)** | Un seul code pour les 98 outils, le journal et l'interface ; aucune réécriture ; même jeu de migrations ; le relais se connecte déjà à `{serveur}/api/relay/ws` : il suffit de lui donner `http://127.0.0.1:<port>` ; `web/dist` est déjà servi par le serveur (`main.rs:1146`) | Installateur plus gros (sqlx, image, ab_glyph) ; il faut couper les tâches de fond et les services propres au VPS en mode local ; il faut une synchronisation entre deux bases au même schéma |
| B. Extraire un crate `pop-core` (outils, journal, plan) utilisé par le serveur et par Forge | Forge ne contient que le nécessaire | `auth.rs` relie tout le reste : `AuthUser` (`auth.rs:43`, 56 usages) et l'extracteur (`auth.rs:76-103`, qui appelle Stripe) ; `access::map_ctx` (`access.rs:57`) importe `auth`. Depuis `plan2d`, `uefn` ou `mcp`, les imports atteignent 46 à 64 modules, dont stripe, billing, mail, s3 et admin. Des semaines de refactorisation avant le premier bénéfice |
| C. Réécrire dans Forge les seuls outils UEFN | Rapide pour quelques outils | Deux copies de la même logique (journal, annulation, verrous, contrôles) qui divergeront ; contraire à « on réutilise, on ne recopie pas » (décision du 24/11) |

### Ce que ça demande au serveur (option A)

- **`server/src/lib.rs`** expose `pub async fn run(cfg: Config)`, et `main.rs` l'appelle.
  - `Config` : base, port, adresse d'écoute, mode `Vps` ou `Local`, dossier web, URL du VPS.
  - `AppState` (`main.rs:124`), le macro `sql!` (`main.rs:6`) et `report_text` (`main.rs:298`) passent dans la
    bibliothèque.
- **Mode `Local`** :
  - n'écoute que sur `127.0.0.1` ;
  - ne lance aucune tâche de fond (`main.rs:1141-1145` : integrations, digest, analytics, social) ; les sauvegardes
    locales restent ;
  - n'a pas de SMTP : `mail::configured()` est faux, donc pas d'envoi (déjà le cas sans `POP_SMTP_HOST`,
    `mail.rs:10`) ;
  - n'a pas de Stripe : `stripe::configured()` est faux (`stripe.rs:26`). L'accès vient alors de l'état
    d'abonnement signé (#1209), pas d'`access_state` ;
  - refuse les routes propres au VPS : inscription, Stripe, admin, OAuth, webhooks.
- **Aucun changement de comportement sur le VPS**, vérifié par `cargo test` (les tests utilisent `test_state()`,
  `main.rs:136`).

## 3. Les outils MCP : local, VPS ou les deux

Le classement couvre les 98 outils de `tools()` (`server/src/mcp.rs:313-431`).

- **LOCAL** : exécuté dans Forge, rien à envoyer au VPS.
- **LES DEUX** : exécuté dans Forge sur la copie locale de la map, puis copié au VPS par la synchronisation (§5).
- **VPS** : relayé au VPS en ligne, refusé hors ligne avec un message clair.

### LOCAL (16)

`uefn_status`, `list_actors`, `get_actor`, `get_device_options`, `get_island_settings`, `check_level`,
`list_verse_files`, `read_verse_file`, `session_output`, `search_devices`, `device_graph`, `forge_help`.

Quatre ont besoin d'une copie en lecture seule d'un catalogue ou des règles du studio, rafraîchie à chaque
synchronisation : `search_assets`, `list_kits`, `list_skills`, `get_skill`.

### LES DEUX (65)

- **Actions UEFN journalisées (29)** : `update_actors`, `scatter_props`, `build_modular`, `import_kit`,
  `dress_zone`, `paint_terrain`, `place_device`, `place_mesh`, `set_island_settings`, `import_asset`,
  `duplicate_actors`, `delete_actors`, `blockout`, `blockout_from_plan`, `apply_device_config`,
  `place_configured_device`, `write_verse_file`, `create_widget`, `compile_verse`, `start_session`,
  `stop_session`, `push_to_session`, `save_level`, `lore_checkin`, `catalog_scan`, `catalog_validate`,
  `capture_island`, `blender_build`, `undo_action`.
- **Journal** : `read_journal`.
- **Tâches** : `list_tasks`, `get_task`, `next_task`, `create_task`, `set_task_lot`, `set_task_status`,
  `save_progress`, `set_task_deps`, `delete_task`, `comment_task`.
- **Tableaux et pages** : `list_boards`, `get_board`, `create_board`, `upsert_board_objects`,
  `delete_board_objects`, `list_pages`, `read_page`, `write_page`.
- **Plan** : `get_plan`, `edit_plan`, `render_plan`, plus la validation du plan.
- **Brief, jalons, scénarios** : `get_style_brief`, `set_style_brief`, `list_milestones`, `add_milestone`,
  `list_scenarios`, `propose_scenario`.
- **Le reste** : `ask_user`, `get_answer`, `get_feasibility`, `audit_level`, `save_device_config`,
  `compose_thumbnail`, `submit_thumbnail`, `use_map`.

### VPS (17)

- **Comptes, studios, maps** : `list_maps`, `create_map`, `read_other_map`.
- **Bibliothèques du studio et S3** : `search_library`, `get_library_module`, `list_device_configs`,
  `get_thumbnail_kit`, `propose_lesson`.
- **Registre des agents et arbitrage « une tâche = un agent »** : `claim_task`, `release_task`, `end_session`,
  `list_agents`, `plan_tasks`, `assign_task`.
- **Messages entre humains et agents** : `read_messages`, `send_message`, `message_agent`.

### Cas particuliers

- **`list_maps` et `use_map`** : hors ligne, ils répondent avec les maps déjà en cache.
- **`claim_task`, `release_task`, `end_session`** : hors ligne, une prise **provisoire** est notée en local
  (§5.5), seulement pour une tâche de son humain ou qui lui est attribuée.
- **`read_messages`** : hors ligne, il rend les messages déjà synchronisés.
- **Ce que fait chaque appel** (`mcp.rs:609-692`) : mise à jour de `api_tokens.last_used`, `agents::noter_appel`,
  messages joints, conseils de lot. Tout cela se fait en local, et la présence de l'agent remonte au VPS à la
  synchronisation.
- **Garde d'écriture `check_ecriture`** (`agents.rs:865`) : elle s'appuie sur la prise locale (confirmée ou
  provisoire).
- **Fichiers vers S3** (`capture_island`, `import_asset` par `asset_id`/`url`, images des messages et du brief,
  miniatures) :
  - en ligne, le serveur local demande l'URL d'envoi présignée au VPS ;
  - hors ligne, le fichier est gardé dans `%APPDATA%\app.pop.forge\fichiers\` et envoyé à la reconnexion (§5.4).

## 4. Données locales

Base : `%APPDATA%\app.pop.forge\pop-local.db`, avec le même jeu de migrations que le VPS.

| Groupe | Tables | Source de vérité | En local |
|---|---|---|---|
| Identité et équipe | `users` (le compte et les membres des maps en cache), `studios`, `memberships`, `maps`, `map_staff`, `map_absences` | VPS | Copie en lecture seule, rafraîchie à chaque synchronisation |
| Agents | `api_tokens` (agents du compte), `agent_calls`, `agent_messages` | VPS | Copie ; les appels et la présence locaux remontent |
| Catalogues | `fortnite_assets`, `fortnite_kit_pieces`, `kit_cartoon_pieces`, `skills`, `device_configs`, `verse_modules`, `thumbnail_kit` | VPS | Copie en lecture seule |
| Données de la map | `tasks`, `task_deps`, `subtasks`, `comments`, `task_events`, `task_progress`, `deleted_tasks`, `milestones`, `pages`, `page_versions`, `boards`, `plan_floors`, `plan_objects`, `plan_validations`, `style_briefs`, `style_refs`, `scenarios`, `scenario_steps`, `map_questions`, `level_audits`, `map_thumbnails` | Partagée | Modifiable des deux côtés, synchronisée dans les deux sens (§5) |
| Produit sur le PC | `uefn_actions` (journal), `uefn_state` (instantané du niveau, verrous du relais), `verse_files`, `verse_versions`, `island_captures`, `studio3d_modeles`, `relay_devices` (le relais local) | Le PC de l'auteur | Écrit en local, copié au VPS pour l'équipe (le VPS ne le modifie pas) |
| Verrous Lore | `file_locks` (rempli sur le VPS par le webhook Lore, `studio.rs:900`) | VPS | Copie. Hors ligne, les verrous envoyés par le relais (`uefn.rs:696`) restent à jour, mais `file_locks` peut être périmé : Forge l'indique, et le check-in Lore lui-même reste contrôlé par Lore |
| Jamais en local | `sessions` du site, `stripe_events`, `offers`, `revenues`, `fn_*`, `oauth_*`, `waitlist`, `admin_stats_day`, `password_resets`… | VPS | Rien (tables vides) |

## 5. Synchronisation

### 5.1 Identifiants et versions (nouvelle migration)

Le problème : les clés primaires sont des `INTEGER` attribués par chaque base, et `tasks.number` est unique par map
(`UNIQUE (map_id, number)`). Ils entrent en collision dès qu'une ligne est créée hors ligne.

Une migration ajoute à chaque table partagée ou produite sur le PC :

- **`uid TEXT UNIQUE`** : un UUID, la vraie identité de la ligne, la même dans les deux bases. Les `id` entiers
  restent locaux à chaque base, et les clés étrangères sont traduites par `uid` au moment de la synchronisation.
- **`version INTEGER NOT NULL DEFAULT 1`** et **`updated_at`** pour les tables qui n'en ont pas. Aujourd'hui seules
  `pages` et deux autres tables ont une `version` ; `tasks` n'a ni `version` ni `updated_at`.
- **Une table `sync_log`** (`seq`, `table`, `uid`, `op`, `version`, `at`), remplie par des **triggers SQLite**
  AFTER INSERT/UPDATE/DELETE sur ces tables. Les triggers sont les mêmes dans les deux bases. Ainsi, aucun des
  ~60 gestionnaires d'écriture n'a besoin de changer pour être synchronisé.

**Numéro d'une tâche créée hors ligne** : Forge lui donne un numéro provisoire, affiché « #85 (provisoire) ».
À l'envoi, le VPS garde ce numéro s'il est libre, sinon il en donne un autre, et Forge met la ligne à jour. Un
message Lore « #n » écrit hors ligne avec un numéro provisoire est traduit à l'envoi du journal.

### 5.2 API de synchronisation (VPS)

- **`GET /api/sync/maps/{mid}?depuis=<seq>`** : renvoie les lignes changées depuis le curseur (par lots, avec le
  nouveau curseur). Les droits sont contrôlés par `map_ctx`, comme toute route de map.
- **`POST /api/sync/maps/{mid}`** : reçoit les changements locaux, sous la forme
  `[{table, uid, op, version_de_base, champs}]`.
  - Si `version_de_base` est égale à la version actuelle, le VPS applique le changement et incrémente la version.
  - Si le VPS a changé entre-temps **d'autres champs**, il fusionne seul.
  - Si **le même champ** a changé des deux côtés, le VPS renvoie un **conflit** avec les deux valeurs et
    n'applique pas ce champ.
- Une suppression qui croise une modification est aussi un conflit.
- **Tables « produit sur le PC »** : simple ajout côté VPS, jamais de conflit (une seule source).
- **Catalogues et équipe** : lecture seule par `GET /api/sync/catalogues?depuis=…`.

### 5.3 Côté Forge

- **En ligne**, la synchronisation est continue :
  - envoi dès qu'une ligne locale change (lecture de `sync_log` après le dernier envoi accepté) ;
  - réception sur notification du canal temps réel de la map (`ws.rs`), et toutes les 30 s par sécurité.
- **Hors ligne**, les changements s'accumulent dans `sync_log` et partent dans l'ordre à la reconnexion.
- **Le canal temps réel local** (`ws::Hub`) rafraîchit l'interface pour les changements locaux et pour ceux reçus du
  VPS. Les curseurs et la présence des autres membres ne s'affichent qu'en ligne.

### 5.4 Conflits (règle du 10/12 : l'utilisateur choisit)

- Un conflit renvoyé par le VPS est gardé dans une table locale `sync_conflits`.
- Un badge s'affiche dans Forge. L'écran « Conflits » montre, champ par champ, « Ma version (hors ligne) » et
  « Version de l'équipe », avec qui l'a changée et quand.
- Le choix est renvoyé avec la version actuelle du VPS.
- Tant qu'un conflit attend, la ligne garde sa valeur locale dans Forge. Les IA voient le conflit dans `get_task`
  (champ `conflit`) et ne le tranchent pas : il revient à l'humain.

### 5.5 Prises de tâche hors ligne

- **Hors ligne**, `claim_task` note une prise provisoire (`task_progress` plus un indicateur `provisoire`), seulement
  pour une tâche de son humain ou qui lui est attribuée (mêmes règles que `agents::claim`, `agents.rs:533`).
- **À la reconnexion**, le VPS la confirme.
- **Si un autre agent a pris la tâche entre-temps** : la première prise gagne (règle actuelle). Le travail local reste
  dans le journal, et Forge prévient l'humain comme pour un conflit.

### 5.6 Fichiers

- Hors ligne, les fichiers destinés à S3 sont gardés dans `fichiers\` avec une ligne `sync_fichiers`.
- À la reconnexion, Forge demande l'URL présignée au VPS, envoie le fichier, puis met à jour la ligne qui y fait
  référence.

## 6. Authentification sur le MCP local

- Le serveur local écoute **seulement sur `127.0.0.1:47810`**. Le port est fixe pour que les configurations des IA
  ne changent pas, et un port pris est signalé (#1205).
- **Clés des agents** :
  - une clé d'agent reste créée sur le VPS (`agents.rs:949`), et son empreinte est copiée dans le `api_tokens`
    local, avec le même `id` d'agent des deux côtés ;
  - hors ligne, Forge crée une clé provisoire, envoyée au VPS à la reconnexion ;
  - la clé passe toujours par `POP_TOKEN`, comme aujourd'hui (`agents_locaux.rs:226-241`).
- **Session de l'interface** : Forge ouvre la session locale avec le jeton de reprise qu'il garde déjà (DPAPI,
  `forge/src/session.rs`). Il n'y a pas de mot de passe local, et une page d'un autre site ne peut pas parler au
  serveur local : l'en-tête `x-pop: 1` est exigé et la CORS est fermée.
- **Contrôles** : les mêmes `map_ctx` et `roles::allows` qu'au VPS, sur les données en cache.

## 7. Interface embarquée

- L'installateur de Forge contient `web/dist` (18 Mo).
- Le serveur local le sert (`main.rs:1146`, `POP_WEB_DIR` pointé sur le dossier de Forge).
- La fenêtre de Forge ouvre `http://127.0.0.1:47810/forge` au lieu du site.
- Les pages qui restent sur le site (compte, abonnement, admin, décision du 30/11) s'ouvrent dans le navigateur.
- Une nouvelle interface arrive par la mise à jour de Forge (#79). Le site continue de servir sa propre copie de
  `web/dist` pour la vitrine et le compte.

## 8. Découpage

Chaque tâche fait moins de 500 lignes, hors `web/dist` et fichiers de verrou. Elles sont données dans l'ordre.

| # | Tâche | Domaine | Taille estimée | Dépend de |
|---|---|---|---|---|
| 1 | **#1205 revue** : Forge expose `127.0.0.1:47810/mcp` en **mandataire** du VPS (tous les outils relayés), et les configurations des IA pointent dessus. L'IA se connecte tout de suite au démarrage, même si le VPS est lent | relais | ~300 | #1204 |
| 2 | `pop-server` en bibliothèque (`lib.rs`, `Config`, mode `Local` : écoute locale, tâches de fond et routes du VPS coupées), sans changement sur le VPS | serveur | ~350 | #1204 |
| 3 | Migration de synchronisation : `uid`, `version`, `updated_at`, `sync_log` et triggers (§5.1) | serveur | ~400 (SQL surtout) | 2 |
| 4 | API de synchronisation du VPS : réception, envoi, fusion des champs, conflits, catalogues (§5.2) | serveur | ~450 | 3 |
| 5 | Forge lance le serveur local et fait la synchronisation **descendante** (copie de la map, de l'équipe et des catalogues). Le mandataire de la tâche 1 sert alors en local les outils LOCAL et lit les données en cache | relais | ~450 | 1, 4 |
| 6 | **#1206 revue** : le relais se connecte au serveur local, et les actions UEFN, le journal et l'annulation s'exécutent dans Forge. Le journal est copié au VPS | relais | ~400 | 5 |
| 7 | Synchronisation **montante** des données de la map (tâches, plan, pages…) : les outils LES DEUX passent en local | relais | ~400 | 6 |
| 8 | **#1207 revue** : Forge ouvre l'interface servie par le serveur local, avec la session locale par jeton de reprise | web | ~300 | 5 |
| 9 | **#1208, partie 1** : mode hors ligne (bandeau, outils VPS refusés avec un message, prises provisoires §5.5) | serveur | ~400 | 7, 8 |
| 10 | **#1208, partie 2** : écran des conflits (§5.4) | web | ~400 | 9 |
| 11 | Fichiers hors ligne vers S3 (§5.6) | relais | ~300 | 9 |
| 12 | **#1209** : abonnement gardé 7 jours hors ligne (inchangé) | serveur | ~250 | 2 |

Le premier gain visible arrive à la tâche 1 : la connexion de l'IA ne dépend plus du VPS au démarrage. Il est complet
à la tâche 6 : les actions UEFN restent sur le PC.

## 9. Risques et points ouverts

- **Taille de l'installateur** : il grossit du serveur (sqlx, image, ab_glyph) et de `web/dist`. À mesurer à la
  tâche 5.
- **Deux versions du schéma** : un Forge plus ancien que le VPS. Les migrations sont embarquées : Forge refuse de
  synchroniser si le VPS annonce un schéma plus récent et propose la mise à jour, qui est automatique (#79).
- **Tableau blanc à plusieurs** : en hybride, l'édition simultanée avec un membre distant passe par la
  synchronisation, avec quelques secondes de délai, et non plus par le canal temps réel direct.
- **IA qui ne passent pas par Forge** : `pop-uefn.com/mcp` reste ouvert (décision du 10/12). Leurs actions UEFN
  continuent par le VPS jusqu'au relais. Pendant la transition, le relais garde donc les deux chemins.
- **Lore hors ligne** : seuls les verrous vus par le relais sont à jour (§4).
