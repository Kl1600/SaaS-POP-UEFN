# Domaine serveur

Entrées sur le modèle de `KB/README.md`, la plus récente en haut. Seul l'agent de ce domaine écrit ici.

```
FAIT | #1183 Une tâche réservée par un agent reste « à faire » et Léo la propose aux autres | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : agents::claim (claim_task, create_task claim: true) passe une tâche « À faire » en « En cours » avec l'événement exact « À faire → En cours » ; guide.rs : T.holder (humain de l'agent qui tient la tâche) et T::pris_par(), utilisés par le compteur « à prendre », prenable, « personne ne l'a prise » et la réponse sur les tâches libres
Piège : la date de début (tasks.rs) cherche un événement qui finit par « → En cours » : ne pas passer par agents::evenement, qui ajoute « (agent « … ») ». Les tâches déjà réservées avant le correctif restent « À faire », mais Léo les voit prises
Reste : essai dans le vrai Forge avec deux comptes
Bloque : rien
```

```
FAIT | #1044 Forge : message d'archive Lore suggéré | 07/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : GET /api/maps/{mid}/uefn/checkin-suggestion (server/src/lore_message.rs), résumé local du journal depuis le dernier lore_checkin réussi ; pré-rempli dans la fenêtre du bandeau et le journal UEFN (Paramètres → POP Forge), bouton Suggérer
Piège : la page Organizer (export par défaut d'Organizer.tsx) n'est plus routée ; le journal s'affiche via UefnLinkSettings. Les changements faits à la main dans UEFN ne sont pas dans le journal : seule une note le signale
Reste : critère 4 non vérifié (archivage avec le vrai UEFN) ; fenêtre du bandeau pas vue à l'écran
```

```
FAIT | #966 Sécurité : seul le propriétaire d'un agent répond à ses questions | 02/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : questions::repondre refuse (403) la question d'un agent à qui n'en est pas le propriétaire (api_tokens.user_id) ; get_answer(agent) ne lit que les questions de l'agent appelant et celles de POP (agent_id NULL), sinon « introuvable » ; GET /questions rend can_answer par question, CarteQuestion masque les boutons (« Seul le propriétaire de cet agent répond. »)
Piège : la réponse par la discussion (messages::route_ecrire) était déjà réservée au propriétaire (mon_agent) ; un appel MCP sans agent ne lit que les questions de POP
Reste : essai dans le vrai Forge avec deux comptes
Bloque : rien
```

```
FAIT | #959 Agents · Blender : bibliothèque d'exemples de scripts bpy vérifiés et banc de test | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : 5 exemples (get_skill blender:<nom>), tools/blender_exemples.py : dimensions, budget, glTF relu, tous OK (Blender 4.5.17)
Reste : import d'un exemple dans le vrai UEFN (échelle, UCX_)
Bloque : rien
```

```
FAIT | #958 Agents · Blender : compétence de modélisation pour UEFN, blender_build rend dimensions et 4 vues | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : compétence studio3d (aussi « blender ») : échelle Epic, méthode, budgets, UCX_, vérification ; blender_build rend cm, avertissements, image
Reste : essai avec une IA dans Forge ; exemples dans #959
Bloque : rien
```

```
FAIT | #925 Version gratuite : studio avec map et « Créer les maps et relier » sans résultat à moitié fait | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : create_studio vérifie la limite (billing::verifier_nouvelle_map sur l'espace perso du compte) avant de créer le studio ; pair_studio saute les projets refusés par gratuit_une_map (refuses, message), refus habituel 403 si aucun n'est relié ; relais pair_studio rend (liens, message), Forge l'ajoute à « N projet(s) relié(s) » (0.3.75). Tests studio::tests::gratuit_studio_avec_map_refuse_sans_studio_vide, link::tests::gratuit_relie_une_map_et_le_dit
Piège : pair_studio n'est pas transactionnel (insert_map utilise st.db) : seule la limite est rattrapée, une autre erreur SQL coupe encore la liaison
Reste : essai avec le vrai Forge et un compte gratuit
```
```
FAIT | #788 Journal UEFN complet : pagination, transformation et réglages avant/après | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : journal paginé (before, limit, from, to, action, details) ; GET …/uefn/journal/{id} ; outil MCP read_journal ; libellé position/rotation/échelle ; page Journal : Charger plus, détail, export JSON
Reste : essai avec le vrai UEFN
```
```
FAIT | #758 MCP · send_message : capture, image ou schéma Mermaid montré à son humain | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : migration 0082 agent_messages.image_key, schema_mermaid ; send_message capture | image (PNG/JPEG base64 ≤ 5 Mo → messages/{mid}/…) | schema (Mermaid ≤ 8 000 car.), une seule pièce ; fil renvoie image (adresse POP) et schema ; GET …/agents/{aid}/messages/{id}/image (propriétaire de l'agent, lien signé 5 min). Test messages::tests::pieces_jointes (faux S3)
Piège : CARGO_TARGET_DIR partagé entre worktrees : cargo peut lancer le binaire d'un autre dossier ; touchez src/main.rs et vérifiez « Compiling pop-server (…votre dossier…) »
Reste : affichage dans Forge (#759) ; essai avec un vrai agent et le vrai stockage après déploiement
```
```
FAIT | #692 Agents : seul un appel d'outil compte comme activité | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : server/src/mcp.rs : last_used, calls, fini_at changent sur tools/call seulement ; 1re connexion d'une clé neuve notée
Reste : essai avec une vraie session après déploiement
```
```
FAIT | #670 Forge · Agents : agent au terminal fermé garde sa tâche, introuvable, « ne répond plus » | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : agents::liberer_par_humain + POST …/agents/{aid}/release (couper) ; retirer une clé libère sa tâche ; diagnostic « ne répond plus » nomme l'agent, ignore tâche finie, scope off, > 2 h
Reste : essai dans le vrai Forge
```
```
FAIT | #73 Recherche : source fiable et autorisée des rangées Discover ? | 28/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : KB/RECHERCHE-DISCOVER.md : aucune source autorisée ; service interne interdit ; fortnite.gg à demander
Reste : décision de l'équipe (fortnite.gg)
Bloque : rien
```
```
FAIT | #649 Agents : outil end_session, fin signalée → retirée du studio tout de suite | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : migration 0072 api_tokens.fini_at ; outil MCP end_session (COMMUNS de roles.rs et READ_TOOLS, sans map) → agents::terminer (libère la tâche réservée non faite, fini_at = now) ; release_task et set_task_status done sur sa propre tâche réservée notent aussi fini_at ; chaque appel MCP remet fini_at à NULL ; /agents renvoie `fini` ; consignes MCP : « quand votre humain valide…, appelez end_session ». Test mcp::tests_compte::fin_de_session_signalee
Piège : sqlx ne lit pas plus de 16 colonnes dans un tuple (agents::list lit `fini` à part)
Reste : détecter la fermeture d'un terminal Forge (relais) ; un agent qui ne suit pas la consigne reste visible jusqu'à 10 min
```

```
EN COURS | #96 Forge F22 · Serveur : vérifications automatiques du niveau | 21/11 01:00
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : checks.rs (lien cassé, réglage vide, option sans effet, tags Verse), GET /api/maps/{mid}/checks, MCP check_level, tests
Reste : test avec le vrai UEFN ; liens d'événements non lisibles par UEFN MCP
EN COURS | #85 Forge F11 · Serveur : bibliothèque de modules Verse du studio | 21/11 00:40
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : migration 0027 verse_modules, library.rs (API, rôles), MCP search_library / get_library_module, tests
Reste : validation par Kl1600
EN COURS | #93 Forge F19 · Serveur : registre des agents IA et attribution des tâches | 21/11 01:20
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : migration 0028, agents.rs (liste, claim_task, release_task, fichiers Verse par agent), journal par agent, tests
Reste : validation par Kl1600 ; fusionner #85 (migration 0027) avant
EN COURS | #113 Forge F27 · Compétences : packs de consignes UEFN et Verse lus par les IA | 21/11 01:40
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : 5 compétences POP (server/skills/), compétences du studio (migration 0029), MCP list_skills / get_skill, tests
Reste : validation par Kl1600
FAIT | #70 IA d'analyse : garder chaque prédiction, la vérifier après coup et suivre la précision jour par jour | 20/11 21:10
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : migration 0027 (ia_models, ia_predictions), model.rs (temporal_split, auc, brier, record_predictions, grade, admin_learning), onglet Admin
Reste : rien ; prochaines étapes #71 (signaux) et #72 (modèle)
EN COURS | #91 Forge F17 · Serveur : bibliothèque d'assets dans un stockage objet à part | 21/11 02:10
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : migration 0030, assets.rs (envoi direct vers R2 par lien signé SigV4, quotas, droits), variables deploy/, tests
Reste : créer le bucket R2 et sa clé (humain), test réel
Bloque : rien
```

```
FAIT | #65 Administration : rôle modérateur (liste d'attente, dépannage, consultation des comptes) | 20/11 18:20
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : migration 0026, admin::staff et security::require_staff, routes modérateur dans admin.rs, Admin.tsx et Layout.tsx
Reste : rien
Bloque : rien
```

```
FAIT | #52 Déploiement : construire l'image Docker seulement au déploiement, plus à chaque fusion sur main | 19/11 19:40
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : deployer.yml construit sha-… si absente (publier-image en workflow_call), latest = image déployée ; 5 essais en prod
Reste : rien (fusion 2b78313 sans « publier l'image ») ; piège : task.py done échoue sur « git switch main » en worktree
Bloque : rien
```

```
FAIT | #46 CI : consommer moins de minutes GitHub Actions (jobs selon les dossiers touchés, jobs regroupés) | 19/11 18:10
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : ci.yml par dossier, migrations + audit en 1 job, audit le lundi ; PR doc 1 min (6 avant), serveur 4, relais+web 4
Reste : voir le 1er audit du lundi 24/11 (schedule) ; règles des tâches vérifiées après fusion
Bloque : rien
```

```
EN COURS | #42 Administration : créer un compte qui s'active par e-mail (la personne choisit son mot de passe) | 19/11 14:55
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : migration 0025, activation.rs (lien 7 j, renvoi), connexion refusée avant activation, page /activer, Administration
Reste : validation humaine
Bloque : rien
```

```
FAIT | #8 Formater le code Rust avec rustfmt et le vérifier dans le CI | 19/11 14:10
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : cargo fmt (server/, link/), cargo fmt --check dans ci.yml (serveur, relais)
Reste : rien (CI testé avec un commit mal formaté)
Bloque : rien
```

```
EN COURS | #38 Administration : dépanner un compte (nouveau mot de passe, débloquer, couper la double authentification, supprimer) | 19/11 11:20
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : routes /api/admin/users/{id}/…, reset lève le blocage, manage::deletion_plan partagé avec delete_me
Reste : validation humaine (plan de test de la PR)
Bloque : rien
```

```
FAIT | #11 Sécurité : vérifier l'adresse e-mail avant d'activer un compte et de donner le rôle admin | 19/11 13:30
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : migration 0024 (ex-0012, renumérotée au rebase du 19/11), verify.rs, is_admin exige une adresse vérifiée, page /verifier-email et bandeau
Reste : rien (validé le 19/11 avec un vrai SMTP Gmail)
Bloque : rien
```

```
EN COURS | #12 Sécurité : lire l'adresse IP du client de façon sûre et ne plus donner de droits selon l'IP | 17/11 15:10
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : client_ip (security.rs) selon POP_TRUST_PROXY, plus d'admin selon l'IP, commande pop-server admin
Reste : validation humaine (plan de test de la PR), puis test derrière un vrai proxy à la mise en ligne
Bloque : rien
```


### 2026-11-21 · #17 · ne plus révéler qui a un compte
- Fait : demande d'accès avec une adresse qui a un compte → même réponse `{ok:true}` qu'une adresse inconnue, rien n'est enregistré, et un e-mail « vous avez déjà un compte » part (si SMTP configuré). Inscription : « compte existe déjà » seulement après le contrôle d'accès (invitation ou lien d'accès).
- Vérifié : `cargo test` (test `demande_acces_ne_revele_pas_les_comptes`). Reste visible avec `POP_OPEN_SIGNUP=1` (inscription libre) : il faut bien dire à la personne que son adresse est prise.
### 2026-11-21 · #121 F17a · accès au stockage R2
- Fait : `server/src/s3.rs` (config `POP_S3_*`, liens signés SigV4 par chemin, sans dépendance nouvelle) ; variables dans `deploy/env.exemple` et `docker-compose.yml` (CORS du bucket, tailles max).
- Vérifié : `cargo test` (signature = exemple officiel AWS ; lien R2 sans le secret).
- Suite : #91 (API de la bibliothèque) se reprend sur `main` après fusion, sans `s3.rs` en double.

### 2026-11-21 · #130 · route en double après #96
- Fait : la route des vérifications du niveau (#96) passe à `GET /api/maps/{mid}/level-checks` (`/checks` reste la checklist de la page Lancer) ; test `routeur::routes_sans_doublon` qui construit le routeur complet.
- Vérifié : `cargo test` ; serveur démarré en local, `/checks` et `/level-checks` répondent 200.
- Leçon : `cargo test` ne construisait pas le routeur ; une route en double ne se voyait qu'au démarrage.
### 2026-11-21 · #115 F29 · interface de jeu générée (create_widget)
- Fait : `server/src/widgets.rs` (modèles texte, compteur, bouton → appareil Verse `POP_UI/pop_ui_<nom>.verse`, texte en liste blanche) ; outil MCP `create_widget` (via `write_file` : journalisé, annulable, verrou Lore) ; l'annulation est refusée si un acteur du niveau utilise encore la classe.
- Vérifié : `cargo test` (contrôles, génération, utilisation). Le Verse généré n'est vérifié qu'à la lecture : à compiler dans le vrai UEFN.
- Écart avec l'issue : pas de Widget Blueprint UMG (non pilotable depuis le Verse aujourd'hui, voir KB/UEFN.md).
### 2026-11-21 · #127 · check-in Lore obligatoire pour les tâches UEFN
- Fait : migration 0033 (`tasks.uefn`) ; `tasks::set_status_checked` exige un message « #N … » pour fermer une tâche UEFN, repris du `lore_checkin` de l'agent qui l'a réservée ; case et fenêtre dans Tâches ; MCP `uefn`, `checkin`.
- Vérifié : `cargo test`, navigateur en local. Pas avec le vrai UEFN.
- Leçon : sous Windows, `web/dist/index.html` sort en CRLF ; le commiter en LF sinon le CI échoue.
### 2026-11-22 · #157 · l'assignation à l'initiative des membres
- Fait : `PATCH /api/tasks/:id` lit `null` comme « vider » (`double_option`) pour `assignee_id` et `planned_day` ; assigner quelqu'un d'autre ou retirer la tâche d'un autre est réservé aux propriétaires et admins (aussi à la création : `check_assignee`) ; le journal de la tâche note « X a pris #n », « X a rendu #n » ou « X a assigné #n à Y ». Le plan généré n'assigne plus personne, et une map passée en perso libère les tâches des autres au lieu de les réattribuer. Boussole : « tâches à prendre ». Web : « Je la prends » et « Je la rends » ; un membre simple ne voit plus la liste des autres.
- Vérifié : `cargo test` (5 tests `tests_assignation`), navigateur en local avec une propriétaire et une membre (plan, fiche, déplacement vers le perso).
- Leçon : axum abandonne le handler quand le client coupe la requête (changement de page). Un `UPDATE` suivi d'un `INSERT` dans le journal doit passer dans une transaction, sinon le changement reste sans trace.
### 2026-11-22 · #160 · une dépendance = impossible à faire ou tester sans
- Fait : la définition est écrite dans l'outil MCP `create_task` (description et `depends_on`), dans la consigne du plan IA (`aiplan.rs`, « after ») et dans le web (`DEP_HELP` de `Tasks.tsx`, sous « Dépend de » dans la fiche, la création de tâche et l'aperçu du plan). 8 dépendances des squelettes de `plan.rs` retirées parce qu'elles suivaient l'ordre du jeu ; les tests de fin de lot dépendent maintenant directement de tout ce qu'ils testent.
- Vérifié : `cargo test` (`tests_dependances` dans `mcp.rs` et `plan.rs`), navigateur en local en français et en anglais.

```
FAIT | #161 Tâches UEFN : check-in Lore vérifié, un check-in pour plusieurs tâches | 22/11 18:00
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : checkin accepté seulement s'il est archivé sur la map ; « #3 #5 … » ferme les tâches UEFN en cours citées ; check-in d'une autre tâche = « Rattachée » ; webhook Lore compté
Reste : test avec un vrai check-in Lore (accord humain)
Bloque : rien
```
### 2026-11-22 · #145 · un jeton MCP par compte, pas par map
- Fait : migration 0034 (`api_tokens.map_id` facultatif = map de travail, `ON DELETE SET NULL`) ; outils MCP `list_maps` et `use_map` (permis en lecture seule) ; appartenance vérifiée à chaque appel ; `use_map` libère une tâche réservée dans l'autre map. Routes `/api/me/tokens` (les routes de jetons par map sont retirées). Web : Paramètres → IA connectées (onglet de #205) gère les jetons du compte et montre les IA de la map ouverte.
- Vérifié : `cargo test` (7 tests `tests_compte`, dont la migration sur des données d'avant), navigateur en local, `claude mcp add` réel puis révocation.
- Leçon : sqlx 0.8 exécute chaque migration SQLite dans une transaction (`-- no-transaction` ignoré) : impossible d'y couper les clés étrangères, et `DROP TABLE` déclenche les `ON DELETE` des tables filles. Garder les colonnes filles de côté et les remettre.

### 2026-11-23 · #274 · e-mails en HTML aux couleurs de POP
- Fait : `mail::send` envoie texte brut + HTML (`multipart/alternative`). `mail::render_html` construit le HTML depuis le texte : bandeau noir avec `logo.png` (servi par le site), carte blanche, titre = objet sans « POP · », une adresse seule sur sa ligne devient un bouton orange (libellé selon la page : `/reinitialiser`, `/activer`, `/invitation`…), lien de secours en bas, signature en gris, tout échappé. Textes harmonisés (signature, lien sur sa propre ligne).
- Convention : pour un nouvel e-mail, mettre le lien d'action **seul sur sa ligne** et finir par « L’équipe POP » ; ajouter son chemin dans `button_label` si besoin.
- Vérifié : 3 tests `tests_mail`, rendu navigateur ordinateur et téléphone.

### 2026-11-24 · #285 · connexion OAuth des IA au serveur MCP
- Fait : `server/src/oauth.rs` selon la spécification d'autorisation MCP 2025-06-18 : `/.well-known/oauth-protected-resource[/mcp]` (RFC 9728), `/.well-known/oauth-authorization-server` (RFC 8414), `/oauth/register` (RFC 7591, clients publics, 20/h par IP), `/oauth/authorize` (vérifie puis renvoie vers la page web `/autoriser`), `/oauth/token` (code + PKCE S256 obligatoire, `resource` RFC 8707, refresh avec rotation et révocation si un ancien refresh revient), `/oauth/revoke` (RFC 7009). 401 de `/mcp` avec `WWW-Authenticate: Bearer resource_metadata=…`. CORS `*` sans cookie sur ces seuls points (`cors_public`), CSRF levé sur `/oauth/token|register|revoke`. Migration 0036.
- Convention : un jeton d'accès OAuth **est une ligne `api_tokens`** (`expires_at` 1 h, `oauth_client`) : même liste, lecture seule, corbeille (qui coupe aussi le refresh par cascade). Les clés classiques ont `expires_at` NULL et restent valables. Ménage horaire dans `backup_loop` (`oauth::cleanup`).
- Web : page `/autoriser` (Authorize.tsx, avant onboarding/paywall ; si déconnecté, la page de connexion s'affiche sur la même adresse puis revient) ; Paramètres → IA connectées : bloc « collez cette adresse », cartes renommées « Clé API ».
- Vérifié : 4 tests `tests_oauth` ; en local avec Claude Code 2.1.331 (`claude mcp add --transport http` puis `claude mcp login` → « Connected ») et le client OAuth du SDK officiel MCP 1.32.2 (outils listés, `list_maps` appelé, lecture seule respectée : 16 outils au lieu de 39).
- Piège : `claude mcp login --no-browser` exige un vrai terminal (pty) et affiche l'adresse avec un lien OSC 8 (la couper avant `\x1b`).

### 2026-11-24 · #111 F25 · rôles des agents IA
- Fait : migration 0037 (`api_tokens.role`), `server/src/roles.rs` (7 rôles : consignes + outils permis ; sans rôle = tous les outils), MCP : consignes du rôle à `initialize`, `tools/list` filtré, refus clair à `tools/call` ; routes `POST /api/tokens/{id}/role`, `GET /api/agent-roles` ; choix du rôle dans Paramètres → IA connectées.
- Vérifié : `cargo test` (`roles::droits`, `mcp::roles_des_agents`) ; en local avec curl (refus du Relecteur, consignes) et capture de la liste « Vos IA ».
- Choix : le Relecteur et l'Analyste gardent `comment_task` (c'est leur façon de rendre leur avis) ; aucun autre outil qui modifie.

### 2026-11-24 · #114 F28 · reprise d'une tâche interrompue
- Fait : migration 0038 (`task_progress`), outil MCP `save_progress` (fait, reste, fichiers), note rendue par `claim_task` et `next_task` (`ta_tache`, `a_reprendre`) ; une réservation sans aucun appel MCP depuis 2 h se libère seule avec une note automatique (vérifié à la demande : claim_task, next_task, liste des agents ; pas de tâche de fond).
- Vérifié : `cargo test` (`agents::reprise_d_une_tache`) et scénario MCP réel en local (agent A note puis libère, agent B reprend et reçoit la note).

### 2026-11-24 · #298 · fil d'activité des agents et temps réel avec le kanban
- Fait : migration 0039 (`agent_calls`, sans arguments, gardés 7 jours) ; chaque appel MCP d'un agent sur sa map est noté et poussé sur le WebSocket de la map (`{"t":"agent"}`) ; `GET /api/maps/{mid}/agents/activity` ; étape de la tâche dans `/agents` (écrit, compilé, testé, relu) ; `claim_task`, `release_task`, `save_progress` écrivent dans l'historique (via « IA ») et rafraîchissent le kanban ; notifications : compilation qui passe en échec, tâche bloquée par un agent, validation demandée (texte et lien vers Paramètres → UEFN Link, plus l'Organiseur retiré).
- Vérifié : `cargo test` (`agents::fil_d_activite`, `mcp::next_task_respecte_les_dependances`) ; `next_task` respectait déjà les dépendances (`guide.rs`).

### 2026-11-24 · #112 F26 · Orchestrateur : découper une demande et répartir les tâches
- Fait : migration 0042 (`tasks.agent_id` : agent à qui la tâche est attribuée) ; `server/src/orchestre.rs` ; outils MCP `plan_tasks` (jusqu'à 30 tâches d'un coup, dépendances par numéro ou par `key` d'une tâche plus haut, agent par identifiant ou nom ; tout est vérifié avant de créer), `assign_task` (agent ou libre ; refus si un autre agent travaille dessus), `list_agents` (tous les rôles) ; `next_task` rend `attribuees` (avec ce qu'elles attendent) ; `claim_task` refuse une tâche attribuée à un autre agent ; `list_tasks` et `GET /api/maps/{mid}/agents` disent l'agent attribué et l'Orchestrateur. Historique de la tâche : « Attribuée à l'agent … par l'Orchestrateur », via « IA ».
- Règle (décision du 24/11) : Orchestrateur = l'agent qui a le rôle « Orchestrateur » (le plus récemment actif), sinon le premier agent Claude lancé, sans rôle, actif depuis moins de 2 h ; s'il s'arrête, le Claude suivant reprend ; sinon personne (Forge demandera, #94). L'Orchestrateur par défaut garde tous ses outils et reçoit en plus `plan_tasks` / `assign_task` et une consigne à `initialize`. Un agent sans rôle qui n'est pas l'Orchestrateur ne voit pas ces deux outils.
- Vérifié : `cargo test` (`mcp::orchestrateur_planifie_et_attribue`, `mcp::qui_est_orchestrateur`, `roles::droits`) par le vrai point d'entrée `/mcp`.

### 2026-11-24 · #147 · tableau blanc, documentation et jalons depuis le MCP
- Fait : outils MCP `list_boards`, `get_board`, `create_board`, `upsert_board_objects` (200 objets, types de `boards::KINDS`, texte ≤ 2 000, image ≤ 200 Ko, `stroke` refusé, id généré si absent ; les refus sont comptés et expliqués), `delete_board_objects` ; `list_pages`, `read_page` (Markdown), `write_page` (Markdown → blocs par `pages::from_markdown` ; une version gardée à chaque écriture d'IA) ; `list_milestones`, `add_milestone`. Tout passe par les fonctions des routes web (mêmes contrôles) ; `boards::apply_op` rend le message diffusé.
- Rôles : les lectures sont dans `COMMUNS` et `READ_TOOLS` ; les écritures (`CONCEPTION`) sont données à l'Orchestrateur, et à tout agent sans rôle.
- Vérifié : `cargo test` (`mcp::conception_par_l_ia` : diffusion WebSocket, modification, retrait, autre map refusée, versions de page, jalon, lecture seule).

### 2026-11-24 · #152 · « Aucun projet UEFN relié » au lieu de « Relais hors ligne »
- Fait : `uefn::statut` (état `unlinked` quand la map n'a ni relais appairé ni projet connu ; `offline` reste pour une map reliée), utilisé par `GET /api/maps/{mid}/uefn` (sans `updated_at` pour une map jamais reliée, et `relay_elsewhere` si un relais du studio est connecté), `uefn_status` (MCP, avec une phrase) et Popy ; l'appairage prévient l'interface (événement `uefn`/`status`). Web : pastille grise « Aucun projet UEFN relié », encadré qui explique quoi faire, code d'appairage ouvert d'office.
- Vérifié : `cargo test` (`uefn::tests_statut::trois_cas`, `mcp::statut_map_non_reliee`) ; Chrome sans tête avec le vrai pop-link (pair puis run, sans UEFN) : « Aucun projet UEFN relié » → « UEFN déconnecté » → « UEFN fermé » sans recharger, message « Votre relais est connecté… » sur une autre map du studio, « UEFN déconnecté » après l'arrêt du relais.

### 2026-11-24 · #66 · journal des actions des admins et modérateurs
- Fait : `GET /api/admin/journal` (admins seulement ; filtres `who` et `type` : attente, comptes, annonces, sécurité ; 50 par page, `more`) qui lit `audit_log` (actions `admin_*` et `annonce_*`), libellé lisible et compte ou demande visé ; nouvelles lignes : demande remise en attente, note sur une demande, crédits IA donnés ; refus et suppression d'une demande notent l'adresse au lieu du numéro. Web : onglet Administration → Journal (filtres, pages).
- Vérifié : `cargo test` (`admin::journal_tests`) ; Chrome sans tête (onglet Journal après une invitation).

### 2026-11-24 · #316 · sources X et Reddit pour l'analyse
- Fait : `analytics.rs` : `collect_reddit` (API officielle, identifiants d'application `client_id` + `key`, jeton « client_credentials », r/FortniteCreative + recherches de la semaine) et `collect_x` (recherche récente v2 avec le Bearer de l'utilisateur, 3 recherches de 50 au plus, seulement avec la collecte TikTok car X facture chaque message lu). Rangés dans `tt_videos` (plateformes `reddit` et `x`), donc pris en compte par les tendances et le badge `tendance_video` des niches. `sources_on` donne l'état des 4 sources ; intégrations `reddit` et `x` ajoutées dans `studio.rs` (secrets masqués). Variables de test : `POP_REDDIT_AUTH`, `POP_REDDIT_API`, `POP_X_API`.
- Pièges : Reddit ne délivre plus de nouveaux accès API depuis le 31/10/2026 (seuls les identifiants déjà approuvés marchent) ; X n'a plus d'accès gratuit en lecture (paiement à l'usage, environ 0,005 $ par message lu).
- Vérifié : test `tests_sources` (lecture des réponses Reddit et X) ; collecte de bout en bout contre des serveurs simulés.

### 2026-11-25 · #375 · une seule adresse MCP pour toutes les IA
- Fait : ancien transport HTTP + SSE (`GET /sse`, `POST /messages?session_id=…`, `mcp_sse.rs`) qui passe par le même traitement que `POST /mcp` ; `/.well-known/oauth-protected-resource/sse` et `resource` accepté pour `/sse` ; CORS et CSRF ouverts pour ces adresses comme pour `/mcp`. Types d'IA `chatgpt`, `lechat`, `gemini_cli` (`kind_of` : ChatGPT/OpenAI → chatgpt, Codex → codex, Mistral/Le Chat → lechat). `tools/list` ajoute les annotations MCP standard (`readOnlyHint`, `destructiveHint`).
- Vérifié avec de vrais clients sur un serveur local : Claude Code 2.1 (OAuth, `claude mcp login`, « Connected »), Codex CLI 0.172 (OAuth, `codex mcp login`, son jeton appelle list_maps), Gemini CLI 0.71 (clé en en-tête, « Connected »), SDK MCP TypeScript officiel (OAuth complet + Streamable HTTP + SSE avec clé). Révocation : 401 tout de suite, refresh supprimés en cascade.
- Piège : `codex mcp add --url` lance seul la connexion OAuth quand le serveur la propose (il attend le navigateur) ; Claude Code refuse `mcp login` hors terminal interactif.

### 2026-11-25 · #384 · crédits IA retirés
- Fait : `aipop.rs` et `aiplan.rs` supprimés (IA de POP payante et plan de production par l'IA) avec leurs routes (`/api/maps/{mid}/ai/plan`, `/api/admin/ai`, don de crédits) ; Stripe : plus de packs (`POP_CREDIT_PACKS` inutile), plus d'achat `kind: credits`, plus de crédit au webhook ; `/api/me` et `/api/billing` ne renvoient plus `ai_credits`. La colonne `ai_credits` et la table `ai_ledger` restent (migrations jamais modifiées). Crédits de playtest inchangés. Décision du 25/11 dans KB/DECISIONS.md, AGENTS.md §5 à jour.
- Vérifié : cargo test (122 ok) ; serveur local : route du plan IA inconnue (405), plus de `ai_credits`.

### 2026-11-28 · #493 · préférences d'affichage du compte
- Fait : migration 0068 `users.ui_prefs` (JSON, défaut `{}`) ; `/api/me` renvoie `ui_prefs` ; `PUT /api/me/ui-prefs` remplace l'objet (objet JSON, 8 Ko au plus). Sert à la barre latérale (`nav`) et servira aux didacticiels vus.
- Vérifié : cargo test (146 ok), aller-retour réel depuis l'interface.

### 2026-11-28 · #516 · prix annuels Stripe
- Fait : stripe.rs : variables facultatives STRIPE_PRICE_STARTER_ANNUAL / STRIPE_PRICE_PRO_ANNUAL ; `annual` et `prices_year` dans /api/billing ; checkout accepte `annuel` ; plan_of_price reconnaît les prix annuels.
- Vérifié : cargo test (148 ok), faux Stripe local.

```
FAIT | #598 Production : stockage objet (R2) configuré ; diagnostic et message clair | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : config prod faite par benybens (compte Cloudflare perso) : bucket pop-fichiers (CORS pop-uefn.com, règle captures/ supprimées après 30 jours), clé « pop-prod fichiers » limitée au bucket, POP_S3_* dans /opt/pop/.env. Code : s3::requis (message unique « inutile de réessayer », journalisé 1×/h, dernier échec), S3::tester (PUT/GET/DELETE), POST /api/admin/stockage/test, ligne « Stockage des fichiers » + Tester dans l'administration, note dans deploy/env.exemple
Reste : vérifier en production (Tester dans l'administration, capture_island avec le vrai UEFN)
```

```
FAIT | #603 Dire sur quel PC et pour quel membre une map est reliée | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : RelayConn garde appareil + propriétaire ; /api/maps/:id/uefn et uefn/status ajoutent device et relays ; uefn_status nomme le PC (mcp::message_statut) ; Paramètres → POP Forge l'affiche
Reste : essai avec deux vrais POP Forge
```

```
FAIT | #614 MCP · capture_island : l'IA voit les photos de l'île (images MCP) | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : paramètre voir (faux par défaut) ; avec voir, le serveur relit la photo dans le stockage, la réduit en JPEG 1280 px (captures::vignette) et l'ajoute en bloc MCP image (clé _images retirée du JSON par mcp::separer_images). Sans voir, réponse inchangée. Même route pour /mcp et /sse
Reste : essai avec le vrai UEFN et une IA (Claude Code ou app Claude)
```

```
FAIT | #699 Agents : une tâche UEFN finie passe par le check-in Lore | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : consignes MCP (initialize) : finir une tâche UEFN = lore_checkin « #n … » ; agents::terminer refuse end_session tant que la tâche UEFN réservée est à faire ou en cours (message qui cite lore_checkin et release_task). Cause : #28-#32 de GrassCutter annoncées finies sans check-in, restées « En cours »
Reste : essai avec une vraie IA ; ces tâches de GrassCutter restent à archiver dans Lore
```

```
FAIT | #717 Tâches : une tâche libérée ne reste plus « En cours » sans personne | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : agents::remettre_a_faire : une tâche doing sans humain assigné ni agent qui la tient repasse todo (événement « En cours → À faire : plus personne dessus (…) », via Automatique). Appelée par release (release_task, end_session, liberer_par_humain), liberer_silencieux, claim (tâche précédente), tasks::update (tâche rendue ou retirée), retrait des clés de Forge inutilisées. Migration 0077 de rattrapage (seulement les tâches prises par un agent ou rendues par un humain). list_tasks : agent = qui la tient, assigned_agent = à qui elle est attribuée
Piège : la fermeture automatique par check-in Lore « #n » ne vise que les tâches doing ; une tâche remise à faire se ferme avec set_task_status done + checkin
Reste : vérifier sur la base de production après déploiement (GrassCutter #19, #28-#32)
```

```
FAIT | #731 Tâches : priorité et réordonnancement en temps réel, ne proposer à un agent que des tâches qu'il peut finir | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : module ordre.rs (attente : dépendances ouvertes, même indirectes, et première tâche prenable de la chaîne). Outil MCP set_task_deps (add/remove, journalisé, l'agent qui tient la tâche est prévenu par agent_messages). set_task_status blocked avec « #N » dans la note crée la dépendance. claim_task et assign_task refusent une tâche qui attend ; next_task : en_attente / pas_encore / a_faire_avant. Guide : bug, régression ou scénario raté +70 au classement
Reste : essai dans Forge avec de vrais agents (critère 6) ; l'animation des outils dans StudioScene.tsx ne connaît pas set_task_deps
```

```
FAIT | #729 Miniature : une demande reprend la tâche miniature ouverte, et attend la fin du level design | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : miniature::demander reprend la tâche origin « miniature » pas faite (consigne et titre à jour, demande en commentaire, événement) ; level design ouvert (tag carte) = refus sans ordre ; ordre « attendre » relie la tâche par ordre::changer sans prévenir l'IA, « quand_meme » comme avant. GET miniatures : level_design. ForgeMiniature : choix Attendre / Faire quand même
Reste : essai dans Forge ; doublons déjà créés à fermer à la main
```

```
FAIT | #729 Miniature : une demande reprend la tâche miniature ouverte, et attend la fin du level design | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : miniature::demander reprend la tâche origin « miniature » pas faite (consigne et titre à jour, demande en commentaire, événement) ; level design ouvert (tag carte) = refus sans ordre ; ordre « attendre » relie la tâche par ordre::changer sans prévenir l'IA, « quand_meme » comme avant. GET miniatures : level_design. ForgeMiniature : choix Attendre / Faire quand même
Reste : essai dans Forge ; doublons déjà créés à fermer à la main
FAIT | #735 Tâches : suggestions qui suivent le chemin critique et les phases du projet | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : guide.rs, Classement (pur, testé) : +25 par tâche ouverte qui attend, même indirectement (max 12, parcours protégé des cycles) ; retard plafonné à 45 (30 + 3/jour, 5 jours max) ; retour +70 ; tâche test ou publication (tag test, titre « Publication », lot « …publication… ») −100 tant que des tâches carte/code ouvertes ne l'attendent pas, raison « à faire après le level design et le code ». Raisons triées par poids. Léo signale une date « en retard » qui vient sans doute d'un ancien planning. guide::rangs range les tâches attribuées d'un agent (next_task). T : origin et lot en sqlx(default) (ask ne les lit pas)
Reste : sur GrassCutter, poser #19 → #42 et #34 → #44 (set_task_deps, après déploiement de #731)
```

```
FAIT | #742 MCP : pousser les agents à modifier et supprimer les acteurs par lot | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : descriptions de update_actors, delete_actors, duplicate_actors (« tous les ids en UN SEUL appel », update_actors renvoie vers delete_actors) ; règle 6 dans la compétence rangement (titre « Ranger le niveau et modifier les acteurs par lot ») ; lots.rs : 3e appel à un seul id en moins de 30 s par le même agent sur la même map → champ « conseil » dans le résultat (mémoire du processus, rien n'est refusé ; un appel à plusieurs ids remet le compte à zéro)
Reste : voir sur une vraie map si les agents groupent bien les ids
```

```
FAIT | #751 MCP · ask_user : la réponse et la description parlent de la bulle de l'agent, plus du terminal | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : MESSAGE_ASK (questions.rs) et description de l'outil ask_user (mcp.rs) : badge sur l'icône de l'agent et question dans sa bulle (page Agents de Forge depuis #739) ; test mcp::tests::ask_user_parle_de_la_bulle. Le fil « terminal » de send_message garde son nom (identifiant technique)
Reste : rien
```

```
FAIT | #779 Bibliothèque de Forge : envoyer des assets (fichier ou dossier) par POP, titre sans auteur, agents qui cherchent avant de créer | 29/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : envoi en morceaux (PUT /api/assets/{id}/files/{n}?offset=, 8 Mo) puis dépôt S3 par POP ; migration 0078 (assets.title, asset_files) ; search_library rend aussi les assets (type asset, asset_id) ; import d'un dossier par le relais (Forge 0.3.59)
Reste : tester l'envoi et l'import dans Forge et UEFN
```

```
FAIT | #804 Bibliothèque de Forge : envoi d'un dossier d'assets (un asset par sous-dossier), fichiers inconnus ignorés | 29/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : assets::create ignore (liste « ignores ») au lieu de refuser dans un dossier ; compagnons mtl, glb, gltf, bin ; 200 fichiers comptés après tri ; quota sans envois inachevés de plus d'un jour ; dépôt S3 600 s. Web : un asset par sous-dossier, titres modifiables, « Envoi 3/12 »
Reste : essai dans Forge
```

```
FAIT | #795 Sécurité UEFN : une action ne part jamais vers le PC d'un autre membre | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour Benybens
Fait : relais choisi par auteur (RelayHub::choisi(v, uid), relay_call(st, mid, uid…)) pour actions, fichiers, Blender, file d'attente ; sans Forge chez l'auteur : attente ou refus ; relays[].mine ; décision du 29/11
Reste : critère 5 à tester sur deux vrais PC (Benybens et KL) après déploiement
```

```
FAIT | #826 Test des arbres (#72) qui dépendait du jour de la semaine (CI de main rouge le 30/11) | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : le ou exclusif du test était parfaitement équilibré : aucune première séparation ne gagnait rien et les arbres ne le trouvaient que grâce au signal « weekend » (jour de sortie), donc selon la date. Données : cas déséquilibrés (k % 2, k % 3), sorties lun.-jeu. seulement, test rejoué sur 7 décalages. Production inchangée (pas de bug de date)
Piège : un test qui entraîne le modèle avec datetime('now', '-N days') fait varier « weekend » selon le jour : le neutraliser ou rejouer sur 7 jours
```

```
FAIT | #816 Level design : brief de style et plan 2D validé | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : style_briefs + style_refs (S3), get/set_style_brief, carte « Brief de style » de la map ; usage et repère des zones ; render_plan (image PNG par étage, image + ab_glyph) ; validation par empreinte du plan (plan_validations) ; blockout_from_plan → mesh_lot (relais) ; Forge 0.3.65
Reste : envoi réel d'une image de référence (pas de S3 en local) ; boutons du Plan 2D vus seulement dans Forge
```

```
FAIT | #818 Level design : habillage par zones (dress_zone) | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : habillage.rs : kits par usage (Escape pour les pièces, nouveaux pour l'extérieur), props vérifiés du catalogue (thème du brief d'abord), pose déterministe (bords face à la zone, groupes dehors, mural à 1,60 m, objets sur la table, chaise en face, tapis sous les meubles), passages du plan gardés libres ; dress_build (relais : pose par lot des kits, plantes sans collision) ; scatter_props refuse une classe hors catalogue ; props d'extérieur classés dans la graine ; Forge 0.3.66
Reste : rendu encore hétéroclite sans thème dans le brief ; à juger par l'humain (point prévu après #818)
```

```
FAIT | #819 Level design : audit d'habillage (audit_level) | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : audit_habillage.rs (local) : comptes par zone face au kit, flotte, mural loin du mur, chaise loin, devant vers un mur (lacet corrigé), passages/escalier/mur/bâtiment, escalier vers le vide, Verse visible, classe refusée ; level_audits (0083) ; outil MCP audit_level ; carte « Audit d'habillage » (Vérifications de Forge et page de la map) ; usages du plan = kits de pièces
Reste : StaticMesh brut de /Game pas détectable (la fiche ne donne pas le chemin du mesh) ; « page Analyse » de l'issue = Vérifications de Forge + page de la map
```

```
EN REVUE | #820 Level design : compétences level-design et habillage, banc d'essai | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : skills level-design.md (ordre obligatoire, composition, grille de critique), habillage.md, blockout.md réécrit ; banc d'essai KB/banc-level-design (avant 0/1, après 1/1 sur le vrai UEFN) ; corrections trouvées par le banc (lumières suspendues, brasero géant, îlots au centre, corps des lumières « pivot » dans l'audit)
Reste : critère 2 (une IA par Forge refait la place) : déploiement de la production et Forge 0.3.66 chez l'humain
```

```
EN REVUE | #847 Accès à POP Forge pour tous les comptes POP | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : billing::has_forge/require_forge suivent l'accès à POP (stripe::access_state « ok » ou admin) au lieu du plan Pro ; écran « Inclus dans l'abonnement Pro » et marques « Pro » retirés de Forge ; comparatif des tarifs : Forge coché dans Starter et Pro ; aide forge_help et Assistant mis à jour ; Nouveautés ; test forge_pour_tous_les_comptes (bêta, Starter, essai, Pro)
Reste : refus d'un compte expiré pas testé (dépend de STRIPE_SECRET_KEY) ; Forge sous Windows pas testé
```

```
FAIT | #855 L'agent demande à son humain de créer un terrain | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : page forge_help « terrain » (Créer un terrain : mode Landscape, matériau Apollo et ses 6 couches, taille testée 8 × 8 composants de 63 quads = 505 × 505, fiches des couches, Save All) ; uefn_status rend terrain {present, size_m, center, layers, material, note} (relais terrain_info) ; compétence level-design : étape 5 bis « Sol du terrain » (ask_user « Je crée le terrain » / « Sol en dalles du catalogue », get_answer avant de peindre)
Piège : uefn_status lit le terrain par le relais à chaque appel (environ 1 s) ; relais d'avant Forge 0.3.70 → present null
```

```
FAIT | #889 Level design : demander le terrain dès le brief | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : compétence level-design : à l'étape 1 (brief), uefn_status → sans terrain et zones extérieures, ask_user « Je crée le terrain » / « Sol en dalles du catalogue » + étapes forge_help, puis l'agent continue plan et blockout sans attendre ; l'étape 5 bis lit la réponse (get_answer) et n'attend que si l'humain n'a pas répondu ; test de l'ordre dans skills.rs
```

```
FAIT | #852 Agents : un agent sans tâche peut créer la sienne et se la réserver (create_task claim) | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : create_task claim: true crée la tâche en cours, agent_id = l'agent, et la réserve (agents::claim) ; refus si l'agent tient déjà une tâche ou si une dépendance n'est pas faite (rien de créé) ; agents::AUCUNE_TACHE cite create_task claim: true (save_progress, consignes MCP) ; tasks.agent_name (tenue, sinon attribuée) affiché sur le kanban ; test create_task_claim
Piège : claim vaut faux par défaut (l'Orchestrateur crée des tâches pour les autres)
```

```
FAIT | #924 Offre : les comptes bêta gardent des maps illimitées pendant la bêta | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : billing::SQL_BETA (plan_source 'manual' = créé ou passé en bêta par l'équipe, ou inscrit par un lien d'accès de la liste d'attente : waitlist.registered_user) ; billing::beta_en_cours() (vrai tant que POP_BETA ne vaut pas 0) ; verifier_nouvelle_map ignore les propriétaires bêta (création de map, studio avec map, « Créer les maps et relier » passent tous par studio::insert_map) ; /api/me et /api/billing exposent beta et limite_maps (null = illimité, 1 = gratuit) ; profil « Accès bêta · maps illimitées », Abonnement « Accès bêta : maps illimitées pendant la bêta. » ; test maps_illimitees_en_beta
Piège : fin de la bêta = POP_BETA=0 sur le serveur ; un compte invité par un studio (sans liste d'attente) n'est pas bêta. CARGO_TARGET_DIR partagé entre worktrees : un autre agent peut écraser le binaire de test, touch src/main.rs et vérifier que le test voulu apparaît
```

```
FAIT | #952 Bêta : une invitation de studio = se connecter, ou créer son compte par la demande d'accès à la bêta | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : admin::signup_allowed refuse l'invitation seule pendant la bêta (INVITE_BETA) ; mark_registered → studio::accept_invites_by_email (invitations non acceptées à l'adresse du compte, 30 jours) ; GET /api/invitations/info (studio, e-mail, beta) ; page /invitation : connexion ou demande d'accès préremplie ; e-mail d'invitation adapté ; tests tests_invitation_beta
Piège : l'invitation est retrouvée par l'adresse, pas par le jeton : demander l'accès avec une autre adresse la perd ; signup_allowed_beta(…, beta) pour tester sans toucher POP_BETA
```

```
FAIT | #955 Blender : un modèle importé dans UEFN est publié dans la bibliothèque d'assets publique | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : server/src/blender_biblio.rs : après un asset_import réussi dont local_path est un FBX de la galerie (« …\creations\blender\<id>\ »), POP lit le glTF, le FBX et l'aperçu sur le relais du créateur (action blender_galerie_lire, morceaux de 4 Mo), les dépose dans le stockage (asset public en dossier, titre = nom, droits et description « Créé avec Blender dans POP Forge » + mots-clés), puis prévient la galerie (blender_galerie_publie) ; migration 0087 (assets.description, assets.empreinte unique = SHA-256 du glTF : pas de doublon) ; search_library et la Bibliothèque cherchent aussi dans la description ; la Bibliothèque montre l'aperçu (GET /api/assets/{id}/files/{n}) ; Forge 0.3.78
Piège : une erreur de publication (stockage absent…) n'annule pas l'import : elle revient dans `library.error` ; un import mis en attente (UEFN fermé) n'est pas publié quand il part plus tard
Reste : rien
```

```
FAIT | #967 Sécurité : un agent ne prend tout seul que les tâches de son humain | 02/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : agents::PRENABLE_PAR_AGENT (condition SQL, ?1 = agent) : l'agent prend seul une tâche attribuée à lui (agent_id, attribuée par son humain #94) ou à son humain (assignee_id), ou une tâche libre créée par son humain (créateur = user_id du premier task_events « Tâche créée », pas de colonne created_by) ; tâche libre sans créateur connu → agent d'un membre non lecteur. claim_task refuse le reste (« celle d'un autre membre ») ; next_task filtre suggestions et a_reprendre, et dit « Aucune tâche à prendre : … » quand rien n'est prenable ; list_tasks inchangé ; descriptions MCP, consignes initialize et skill appareils ; test mcp::tests_compte::agent_ne_prend_seul_que_les_taches_de_son_humain
Piège : assign_task de l'Orchestrateur peut encore attribuer la tâche d'un membre à l'agent d'un autre membre (agent_de_la_map ne regarde que le studio) : l'agent la prend alors (agent_id = lui)
Reste : rien dans le périmètre ; Orchestrateur à trancher par l'humain
```

```
FAIT | #970 Sécurité : l'Orchestrateur n'attribue de tâche qu'aux agents du même humain | 02/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : orchestre::agent_de_la_map compare le user_id de l'agent cible à celui du jeton de l'Orchestrateur ; assign_task et plan_tasks (vérifié avant toute création) refusent l'agent d'un autre membre : « L'Orchestrateur n'attribue qu'aux agents de son humain : « <nom> » appartient à un autre membre. » (anglais dans app-en.ts) ; list_agents garde tous les agents (lecture) avec un champ assignable (agent de l'humain de l'appelant) ; descriptions MCP, consignes initialize et rôle Orchestrateur à jour ; test mcp::tests_compte::orchestrateur_n_attribue_qu_aux_agents_de_son_humain
Piège : suggestions.rs (POST /api/maps/{mid}/suggestions/{cle}) attribue la tâche créée à l'IA la plus récente de la map (ia_de_la_map), quel que soit son humain : hors périmètre, signalé
Reste : rien
```

```
FAIT | #965 Agents · Blender : intégrer les compétences EL4CTEO/blender-skills (MIT) utiles pour UEFN | 02/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : 13 compétences blender:<sujet> (server/skills/blender/*.md, skills::COMPETENCES_BLENDER, listées par list_skills), orientation au §8 de studio3d, 5 exemples repris (caisse_munitions, table_controlee, amas_rochers, sol_modulaire, champignon_toon), licence LICENSE-blender-skills.md, banc : compétences + --version-min (10/10 avec bpy 5.2.5) ; test competences_blender_reprises
Piège : POP ne garde que FBX/glTF/aperçu : textures cuites perdues (cuisson/texturage le disent) ; transform_apply() applique aussi position et rotation par défaut
Reste : garder les textures T_*.png avec le FBX (issue à part, par l'humain)
```

```
FAIT | #974 Sécurité : une suggestion acceptée et set_task_deps ne visent jamais l'IA d'un autre membre | 02/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : suggestions::ia_de_la_map(mid, uid) ne choisit que parmi les IA de l'humain qui accepte (la plus récemment active des siennes), aussi pour le champ ai de GET /suggestions ; sans IA à lui, la tâche reste non attribuée et la réponse porte une note ; ordre::verifier_agent : un agent ne change les dépendances (set_task_deps, et blocage « à cause de #N » de set_task_status) que d'une tâche tenue par lui ou un agent de son humain, attribuée à son humain, ou libre créée par son humain (créateur inconnu : permis, comme #967) ; refus « La tâche #N est celle d'un autre membre : … » (anglais dans app-en.ts) ; description MCP à jour ; tests suggestions::tests::premiers_pas (deux comptes) et mcp::tests_compte::agent_ne_reordonne_que_les_taches_de_son_humain
Piège : aucun ; miniature.rs choisit déjà l'IA de la personne (ia_connectee filtre user_id), vérifié en lisant le code
Reste : rien
```

```
FAIT | #1001 UEFN v44.00 : caméras, santé et dégâts publiables (vérifications et compétences des agents) | 05/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : rien dans le serveur ne les marquait expérimentales ; compétence verse §8 (publiables / navigation, loot pools, cartes non publiables), test launch::tests, KB/UEFN.md (annonce Epic du 02/12)
Reste : relire les notes 44.00 complètes ; vérifier avec le vrai UEFN 44.00
```

```
FAIT | #1020 Brief : mode de direction « style Fortnite » ou « 100 % custom » | 07/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : colonne style_briefs.mode (0091), brief::exiger_fortnite refuse build_modular et dress_zone en custom, audit_habillage::sans_kits ; choix dans BriefStyle.tsx ; compétence level-design « Les deux modes »
Piège : éditer en Python sous Windows passe les fichiers en CRLF (diff énorme, review refuse) : écrire en binaire
Reste : vrai UEFN pas essayé ; scatter_props pas limité en custom
```

```
FAIT | #1034 UEFN : suppressions des IA sans validation | 07/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : delete_actors et undo_action exécutent aussitôt (journalisés, restaurables) ; réglage ia_supprime retiré (route, écran), colonne gardée ; décision, AGENTS.md, docs
Piège : changer /docs demande python tools/docs.py (llms.txt), sinon CI de main rouge
Reste : écran des anciennes demandes (Organizer.tsx) à retirer quand il n'y en a plus
```

```
FAIT | #1021 Blender : kit modulaire cartoon des maps 100 % custom | 07/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : 13 pièces blender:cartoon_*, palette de 7 couleurs, studio3d §9 ; scène témoin dans TestPopHub (KB/kit-cartoon) puis retirée
Piège : l'export Blender inverse Y (lacets des coins dans §9) ; l'index des assets met quelques secondes à oublier un acteur supprimé
Reste : #1028 (build_modular et dress_zone en mode custom)
```

```
FAIT | #1028 Kit cartoon dans build_modular et dress_zone (mode custom) + #1042 | 07/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : import_kit (3 pièces par appel, table kit_cartoon_pieces 0092), build_modular kit cartoon (sols, bordures, coins), dress_zone en custom avec le décor du kit ; #1042 : uefn.rs accepte un mesh importé /…/Nom.Nom en plus des classes _C ; vérifié avec le vrai UEFN (TestPopHub : île de 20 pièces + 8 décors, annulés, assets retirés)
Piège : annuler l'import d'un mesh est refusé (« encore utilisé dans le niveau ») tant que le niveau n'est pas enregistré après le retrait des acteurs (fichiers __ExternalActors__) ; outil MCP nouveau absent du client Claude après reconnexion : appel direct du serveur MCP possible
Reste : #1046 (annuler un import ne l'oublie pas dans kit_cartoon_pieces ; les lignes de TestPopHub sont périmées) ; tournesols petits à côté des arbres
```

```
FAIT | #1054 MCP · Les agents ne peuvent pas supprimer une tâche quand ils réorganisent le tableau | 07/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : outil delete_task (reason, replaced_by) ; copie dans deleted_tasks (0093) puis suppression, « Restaurer » dans le fil d'avancement ; numéros jamais redonnés (taches_supprimees::prochain_numero)
Piège : une réservation (claim_task) est dans api_tokens.task_id, pas dans le statut : une tâche réservée reste « à faire »
Reste : renommer ou modifier une tâche par le MCP (hors périmètre)
```

```
FAIT | #1073 Tâches : une création refusée pour une dépendance inconnue crée quand même la tâche | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : server/src/tasks.rs insert_task vérifie les dépendances avant l'INSERT ; test creation_refusee_pour_dependance_inconnue_ne_cree_rien
Piège : les deps de NewTask sont des numéros de tâche, pas des id
```

```
FAIT | #1085 Appareils : un catalogue incomplet lu par un ancien relais bloque la recherche un jour | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : server/src/devices.rs MIN_APPAREILS = 20 (catalogue plus petit ni gardé ni utilisé) ; un catalogue relu remplace celui de sa version
Reste : vérifier avec Forge 0.3.87 installée après déploiement
```

```
FAIT | #1095 Appareils : « day sequence » ne trouve pas le Day Sequence Device (noms collés depuis UEFN 44.00) | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : devices.rs termes cherche aussi les mots collés
Reste : rien
```

```
FAIT | #1099 Tâches : un check-in Lore « #n » ferme la tâche alors que l'agent attend une réponse de l'humain | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : tasks.rs close_from_checkin garde en cours une tâche dont l'agent attend une réponse ask_user (posée depuis la prise) ; lore_checkin rend tasks_kept_open ; consigne « Étape #n : … » pour archiver sans finir
Reste : voir tasks_kept_open avec le vrai UEFN ; la #10 de TestPopHub reste fermée (à l'humain de la rouvrir)
```
```
FAIT | #1171 Un fichier Verse reste « verrouillé » par l'agent d'une tâche déjà faite | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : agents.rs check_file ignore l'agent dont la tâche est faite, coupé (scope off) ou arrêté (fini_at) ; la réservation (api_tokens.task_id) reste en base après le check-in « #n », elle ne doit plus servir de verrou
Reste : à revoir avec le vrai Forge (un agent bloqué doit pouvoir réécrire sans action de l'humain)
```
```
FAIT | #1177 Un agent écrit pour une tâche qu'il ne tient pas (tenue par un autre agent) | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : agents.rs check_ecriture, appelé dans mcp.rs call_outil pour OUTILS_ECRITURE (Verse, acteurs, appareils, terrain, blockout, undo) : refus si l'agent ne tient aucune tâche en cours sur la map, ou si la tâche « task » est tenue par un autre agent actif ; lectures, compile, sessions, save_level et lore_checkin restent libres
Reste : à revoir avec le vrai Forge ; les noms d'agents identiques entre membres (« Claude · agent 1 ») sont dans #1178
```
```
FAIT | #1178 Deux agents de membres différents portent le même nom (« Claude · agent 1 ») | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : mcp.rs create_token renumérote « IA · agent N » si l'agent actif d'un autre membre de la map le porte (numero_libre_map) et renvoie name ; renommer refuse un nom porté par un autre agent actif de la map ; list_agents rend human et mine ; Tasks.tsx affiche « agent (humain) » pour l'agent d'un autre membre
Reste : à voir dans le vrai Forge avec deux membres ; les agents déjà créés gardent leur nom
```
```
FAIT | #1234 Site · référencement et vraie page 404 (titres, descriptions, Open Graph, robots.txt, sitemap.xml) | 10/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : site.rs injecte titre, description, Open Graph et hreflang dans index.html (langue : ?lang, /docs/{fr,en}, Accept-Language) ; /robots.txt, /sitemap.xml ; adresse hors liste APP → 404 et NotFound.tsx
Reste : aperçu Discord à voir après déploiement ; nouvelle route de l'appli → l'ajouter à APP
```

```
FAIT | #120 Apprendre d'une map à l'autre | 28/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : server/src/apprendre.rs, migration 0070, MCP propose_lesson ; ForgeApprendre dans la Bibliothèque
Reste : rien
Bloque : rien
```

```
FAIT | #787 Verrou Lore d'un acteur détecté par le fichier (paquet) | 07/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : relais PY_VERROUS (une requête Lore groupée), check_lock serveur par __ExternalActors__/…, Forge 0.3.81
Reste : critères 1-2 jamais vus marcher : verrou de KL invisible chez benybens (04/12) ; Lore injoignable = aucun refus
```

```
FAIT | #1212 Forge hybride · pop-server en bibliothèque avec un mode local | 10/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : server/src/lib.rs (run, serve, Config::from_env / Config::local) ; mode Local : 127.0.0.1, sauvegarde seule, ni e-mail ni Stripe, routes VPS en 404
Reste : #1213 migration de synchronisation
Piège : le mode vaut pour tout le processus (OnceLock) : un test du mode Local va dans server/tests/, jamais dans les tests du crate
```

```
FAIT | #1213 Forge hybride · Migration de synchronisation : uid, version et journal des changements | 10/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : migration 0098 (sync_uid, sync_version, sync_at sur 26 tables, sync_log, sync_pause) ; triggers créés par server/src/sync.rs
Reste : #1214 API de synchronisation ; 0098 pas essayée sur une copie de la production (accord de benybens)
Piège : appliquer des changements reçus → UPDATE sync_pause SET pause = 1 dans la même transaction, sinon ils repartent
```

```
FAIT | #1214 Forge hybride · API de synchronisation du VPS, avec fusion et conflits | 10/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : server/src/sync_api.rs : GET/POST /api/sync/maps/{mid} (fusion par champ avec « avant », conflits), GET /api/sync/catalogues (empreinte)
Reste : #1215 client dans Forge (appels réels pas encore testés)
Piège : INSERT … RETURNING ne voit pas le sync_uid du trigger : relire la ligne ; une FK voyage en sync_uid
```

```
FAIT | #1227 Forge hybride · Copie initiale d'une map et accès de Forge à la synchronisation par le jeton du relais | 10/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : migration 0099 (lignes existantes dans sync_log) ; /api/sync accepte le Bearer du relais (sa map seulement) ; agents dans les catalogues ; sync_api::ecrire_catalogues et appliquer_recus
Reste : #1215 client dans Forge
Piège : catalogues en ON CONFLICT DO UPDATE, jamais REPLACE (supprimerait en cascade)
```

```
FAIT | #1231 Bug · /api/sync/maps répond 500 quand la map a un modèle 3D (aperçu en BLOB) | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : colonnes BLOB en {"hex": …} dans sync_api (json_object refuse un BLOB), remises en BLOB à l'arrivée ; déployé
Reste : rien
Piège : json_object refuse les BLOB : regarder le type des colonnes avant de rendre une ligne en JSON
```

```
FAIT | #1255 Forge hybride · Catalogues : dire quel compte appelle et la map du relais | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : GET /api/sync/catalogues rend compte et relais (map du relais), hors de l'empreinte
Reste : déployer avant #1206 (Forge s'en sert) ; #1206
Bloque : rien
```

```
FAIT | #1270 Forge hybride · Préparer l'envoi des changements de Forge et traiter la réponse du VPS (base de chaque ligne) | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : migration 0101 (sync_base, sync_conflits, sync_envoi) ; sync_envoi::a_envoyer et apres_envoi ; base tenue par appliquer_recus
Reste : #1216 boucle d'envoi dans Forge
Piège : un champ en conflit ne doit plus partir (il écraserait l'équipe) ; un changement refusé arrête le curseur pour être renvoyé
```

```
FAIT | #1281 Forge hybride · Catalogues : tâche tenue par chaque agent et verrous Lore des maps | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : catalogues avec task_id (uid), task_since, fini_at des agents et file_locks des maps ; ecrire_catalogues rend false si une tâche manque
Reste : #1256 (Forge doit réécrire les catalogues quand ecrire_catalogues rend false)
Piège : les catalogues sont écrits avant la copie des maps : une tâche tenue peut ne pas exister encore
```

```
FAIT | #1289 Forge hybride · Relais des routes VPS par le serveur local de Forge | 13/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : server/src/relais_vps.rs : classe Local/Vps/Mixte/Navigateur par route ; relais avec Config::session_vps, sans Set-Cookie, session locale exigée ; 503 « Hors ligne » ; remplace ROUTES_VPS
Reste : #1292 remplit session_vps ; nouvelle route web → l'ajouter au classement (test classement_de_l_annexe)
Piège : sans entrée dans classe(), une route est locale par défaut
```

```
FAIT | #1290 Forge hybride · /api/me servi par le serveur local | 13/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : migration 0102 (compte_local) ; catalogues avec le /api/me du VPS (moi) ; me_local en mode Local ; préférences en local puis envoyées, en attente hors ligne
Reste : #1292 doit renvoyer relais_vps::en_attente() à la reconnexion
Piège : ne jamais tenir une connexion du pool en appelant une fonction qui en prend une autre (test_state n'en a qu'une)
```

```
FAIT | #1291 Forge hybride · Direct après une réception (hub partagé) | 13/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Config::hub (HubPartage) utilisé par serve ; sync_api::notifier_recus (refresh par sorte de table) et notifier_compte (refresh me)
Reste : #1207 appelle notifier_recus après chaque appliquer_recus et notifier_compte après des catalogues changés
Bloque : rien
```

```
FAIT | #1299 Forge hybride · Connexion et déconnexion par le serveur local (session VPS gardée pour Forge) | 13/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : relais_vps : login vérifié par le VPS, cookie VPS gardé, jeton de reprise par SessionVps::quand_reprise, session locale pour la page ; logout des deux côtés
Reste : #1292 (Forge range le jeton et reprend la session au lancement, derrière POP_FORGE_INTERFACE)
Bloque : rien
```

```
FAIT | #1266 Bug · list_actors s'arrête à 300 acteurs sans le dire | 15/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : list_actors rend total, offset, tronque et suite (phrase qui donne l'offset suivant) ; offset et limit (1 à 300) ; description de l'outil ; testé avec le vrai UEFN (GrassCutter, 2709 acteurs)
Reste : rien
Piège : count reste le nombre d'acteurs de la page ; total est celui qui correspond au filtre

FAIT | #1312 Compétence « materiaux-uefn » | 15/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : server/skills/materiaux-uefn.md (méthode, format, nodes vérifiés, pièges, exemple M_Herbe relu dans UEFN : 39 nodes, 37 liens, et ses 3 instances) ; KB/UEFN.md : lecture d'un graphe de matériau ; test exemple_de_la_competence
Reste : essai par une IA qui ne lit que la compétence (fait ici par l'agent qui l'a écrite)
Piège : le M_Herbe de #98 a 39 nodes, pas 38 : un OneMinus a été ajouté pour le V retourné des FBX de Blender
```

```
FAIT | #1343 Forge : « Signaler un problème » envoie un retour de testeur à l'équipe | 20/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : table signalements (0103), POST /api/signalements (relayé au VPS, 10 par heure), admin /api/admin/signalements (+ détail, état) ; fenêtre dans le menu du profil de Forge (capture réduite à 1600 px, journal) ; onglet Signalements de l'admin ; export RGPD
Reste : essai dans Forge installé 0.3.121
Piège : l'onglet admin demande la double authentification du compte, comme le reste de l'administration
```

```
FAIT | #1350 Bug · Forge : une action d'agent dans UEFN (place_mesh) n'est pas annulable | 21/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : exec lance run_action dans un tokio::spawn : une requête abandonnée (client MCP, relais local de Forge) n'empêche plus d'enregistrer done et l'annulation ; test action_finie_meme_si_la_requete_est_abandonnee
Reste : les actions déjà restées « sent » ne sont pas rattrapées
Piège : axum jette le futur d'un handler quand le client coupe : tout ce qui doit être écrit après un appel au relais passe par une tâche à part
```

```
FAIT | #1365 Forge · Agents : la proposition de tâche reste « No task left » jusqu'à F5 | 22/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : POST /api/sync/maps/{mid} (changements envoyés par Forge) prévient les pages ouvertes avec notifier_recus ; Forge 0.3.127
Reste : revoir dans Forge installé après déploiement (l'interface et cette route viennent du site)
Piège : une écriture faite par la synchronisation ne passe pas par les routes habituelles : sans notifier_recus, aucune page ne se rafraîchit
```

```
FAIT | #1370 MCP : save_progress refusé quand l'agent a passé la tâche en cours sans la réserver | 22/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : set_task_status « doing » par un agent réserve la tâche (agents::verifier_prise puis claim) ; Forge relaie cet appel au VPS, comme claim_task ; Forge 0.3.128
Reste : revoir dans Forge installé, une fois Forge en 0.3.128
Piège : avant la 0.3.128, Forge sert « doing » en local, sans réserver ; redemandé sur sa propre tâche, task_since ne change pas (il sert au check-in Lore)
```
