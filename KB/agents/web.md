# Domaine web

Entrées sur le modèle de `KB/README.md`, la plus récente en haut. Seul l'agent de ce domaine écrit ici.

### 2026-12-21 · #1357 · Vitrine : aperçus sur l'interface simple de POP Forge
- Fait : images `web/public/vitrine/{fr,en}-{studio,mamap,tache,ia}.webp` (Studio en direct, Ma map, une tâche avec son IA, Connectez votre IA) ; Landing : image principale = Studio, 4 onglets (`v.tabs`, `ECRANS`), ligne `v.complete` (interface complète), étapes de l'IA via « Studio ». Une langue sans `v.complete` montre ces onglets en anglais.
- Refaire les images : `cd web && npm run build`, puis `python tools/vitrine.py` (serveur compilé dans server/target). Le script lance pop-server sur une base temporaire, crée par les vraies routes une map par langue (sortie, jalons, tâches) et une clé MCP qui appelle /mcp (claim_task, send_message, save_progress, ask_user), puis capture /forge avec Playwright (faux pont Tauri : Forge sans UEFN, mode simple, thème sombre, 2000 × 1222). « Connectez votre IA » est capturé avant le premier appel de l'IA.
- Reste : les 14 autres langues (textes du bloc v) et la suppression des anciennes images (taches, plan, tableau, lancer, gains) : issue de suite.
- Piège : le bandeau d'état de la map (« pas reliée à UEFN ») est masqué sur les captures (aucun relais sur la machine) ; ne pas retirer un nœud géré par React avec `remove()` (page noire), le masquer en CSS.
- Vérifié : script lancé de bout en bout ; Playwright sur la vitrine fr, en, de à 1440 et 390 px ; tsc, vite, i18n, docs.

### 2026-12-09 · #1174 · Forge · Agents : une longue réponse de l'agent n'est plus coupée
- Fait : `compacter` (ForgeAgents.tsx, #809) garde en entier les blocs `text` d'un message `assistant` ; ses `tool_use`, les résultats d'outils et les lignes brutes restent coupés à 2 000 caractères au-delà de 20 000 par ligne.
- Reste : pas essayé dans l'application Forge avec un vrai agent.
- Piège : le web n'a pas de framework de tests ; pour tester une fonction de ForgeAgents.tsx, `npx esbuild script.ts --bundle --platform=node --format=esm --loader:.css=empty` puis `node`.
- Vérifié : script local (assistant de 30 000 caractères entier, tool_result de 50 000 coupé à 2 026) ; tsc, vite, i18n.

### 2026-12-08 · #1148 · Création d'un agent : Oui, Faire un retour, Assigner une tâche et ✕ pour l'annuler
- Fait : `ProchaineTache.tsx` : trois choix (Oui ; Faire un retour = champ de texte, l'agent reçoit `consigneRetour` : découper en tâches avec create_task / plan_tasks sans les commencer, puis demander laquelle prendre ; Assigner une tâche = `Selecteur` de toutes les tâches disponibles, remplace « Une autre… »). Prop `annuler` : ✕ en haut à droite de la bulle, passée seulement par la page Agents (`fermer(true)` : arrêt sans `confirm`). Le sélecteur du pied de discussion est masqué tant que la proposition est affichée.
- Reste : vraie application Forge pas essayée ; fiche du studio et liste IA vues en lecture du code seulement (même composant, sans ✕).
- Piège : dans Forge simulé, les agents de Forge ne s'affichent que s'ils sont « en direct » : faux pont avec `direct_actifs` → leurs ids et `direct_lire` → `{vivant: true, suite: 0, texte: ''}`. `confirm()` est refusé par l'outil du navigateur : une action qui le demande ne fait rien. Après quelques rechargements de Forge simulé, la session peut tomber (401 partout) sans rapport avec le code testé : se reconnecter.
- Vérifié : Forge simulé (clair et sombre, 1280 px) : trois choix et ✕, retour envoyé avec la consigne, #3 assignée, ✕ → `direct_fermer` et clé supprimée ; tsc, vite, i18n.

### 2026-12-08 · #1143 · Proposition d'un agent : menu dans la bulle, discussion fermée jusqu'au lancement
- Fait : CSS `.prochaine-tache .sel/.sel-btn` (le `Selecteur` fait 240 px au moins ailleurs) ; `creerAgent` et « + Agent » (ForgeAgents) n'appellent plus `basculer(id, true)` ; `ProchaineTache` reçoit `apres={() => basculer(true)}` : la discussion s'ouvre quand on confie la tâche.
- Reste : thème clair et vraie application Forge pas regardés.
- Piège : vérifier que `git status` montre `web/dist` modifié après `npx vite build` : un build lancé trop tôt laisse l'ancien `web/dist` et le test regarde l'ancienne version. Une base de test créée par une version plus ancienne du serveur peut refuser de démarrer (« migration 1 … modified ») : prendre une base neuve.
- Vérifié : Forge simulé (sombre, 1120 px) : création sans discussion, menu dans la bulle, choix d'une autre tâche → consigne envoyée et discussion ouverte ; tsc, vite, i18n.

### 2026-12-08 · #1136 · Agent de Forge sans tâche : « Je prends la tâche #N ? » (Oui / Une autre…)
- Fait : `ProchaineTache.tsx` : `chercherDisponibles` (conseillées par `/guide` puis les autres `todo` libres ou à moi, par numéro ; jamais une tâche tenue par un de mes agents) ; `chercherProchaine` = la première. Le composant parle à la place de l'agent : « Je prends la tâche #N « titre » ? », Oui, et un `Selecteur` « Une autre… » ; le choix de l'humain vaut attribution (#967), donc l'agent d'un membre peut prendre une tâche créée par un autre.
- Reste : pas essayé dans l'application Forge installée ; la discussion (ForgeAgents) n'a été vue qu'à la lecture du code (même composant).
- Piège : la règle #967 fait répondre « aucune tâche » à `next_task` quand toutes les tâches ont été créées par un autre membre : il faut une attribution (ce bouton, ou l'humain). Bug lié : #1137 (`take(5)` avant le filtre).
- Vérifié : serveur local, Forge simulé, 5 agents de Forge : fiche du studio, liste IA, Oui, Une autre…, « Plus aucune tâche », clair et sombre ; tsc, vite, i18n.

### 2026-12-08 · #1133 · Agent de Forge sans tâche : il propose la prochaine tâche
- Fait : `ProchaineTache.tsx` : `chercherProchaine` (suggestion `/guide`, sinon 1re tâche `todo` libre ou à moi ; jamais une tâche tenue par un de mes agents, même hors ligne), `confierTache` (attribution + consigne dans le terminal en direct via `direct_actifs`/`direct_ecrire`, sinon message), composant « Prochaine tâche : #N / Lui confier ». Utilisé par la bulle du studio, la liste « IA », la bulle au-dessus de la tête et la discussion (ForgeAgents) ; « Prendre la tâche suivante » de la carte de fin passe par le même calcul. `consigneTache` y vit maintenant (réexportée par ForgeAgents).
- Reste : pas essayé dans l'application Forge installée ni avec un vrai Claude.
- Piège : Forge simulé dans le navigateur : ouvrir `/api/me`, définir `window.__TAURI__` puis `document.write` du HTML de `/forge` (les modules ne se rejouent pas sur une page déjà chargée) ; `etat_relais` doit rendre une chaîne, sinon écran noir. `Forge.tsx` garde l'`invoke` du chargement : changer le faux pont ensuite ne sert à rien. Écrire un fichier en Python sous Windows sans `newline=''` passe un fichier LF en CRLF.
- Vérifié : serveur local, 3 agents de Forge (jeton + appel MCP), proposition aux quatre endroits, « Lui confier », « Plus aucune tâche », mise à jour en direct, clair et sombre ; tsc, vite, i18n.

### 2026-12-08 · #1124 · Studio en direct : la question d'un agent au-dessus de sa tête
- Fait : `StudioScene.tsx` lit `useQuestionsIA` ; un agent avec une question `ask_user` sans réponse a une bulle SVG (`BulleQuestion`, dessinée par-dessus la scène comme les noms) ; sa fiche montre la question et « Ouvrir la conversation » (`voirQuestion` passé par `ForgeEquipe` depuis `Forge.tsx` : section Agents + `voirQuestion`). Un « ? » sur le « +N » qui contient un agent en attente.
- Reste : vu seulement dans le navigateur (Forge simulé), pas dans l'application installée ni en thème sombre.
- Piège : le texte SVG de la scène est réduit d'environ 0,8 ; en dessous de 11 px il devient illisible. `StudioScene.tsx` est en CRLF : un `sed -i` le passe en LF et tout le fichier apparaît modifié. Un message de commit qui commence par « #N » perd son titre dans `git rebase` (ligne prise pour un commentaire) : `--cleanup=verbatim`.
- Vérifié : serveur local + agent de test (ask_user par MCP), bulle, fiche, ouverture de la discussion, disparition en direct après réponse ; tsc, vite, i18n.

### 2026-12-01 · #916 · Offre gratuite : écrans de POP Forge (le site est fait par #918)
- Fait : profil de Forge « Version gratuite · 1 map » (d'après `me.analyse`) ; `refusGratuit` + `PasserForgePro` (Billing.tsx) : à la 2e map, message du serveur et bouton « Mon abonnement » (ouvre /abonnement dans le navigateur) dans l'écran d'ouverture, la fenêtre Nouvelle map (MapSwitcher) et « Créer les maps et relier » (reconnu au message, le relais perd le code) ; `pricing.p` des 16 langues sans essai ; docs forge fr/en ; Nouveautés.
- Reste : « Créer les maps et relier » avec plusieurs projets en gratuit pas testé (relais réel) ; Paywall de Billing.tsx inutile (le serveur ne renvoie plus « expired »).
- Vérifié : Playwright sur serveur local (Forge simulé, Stripe factice) ; tsc, vite, i18n, docs --check.

### 2026-12-01 · #881 · Forge : reste bloqué sur « UEFN démarre… » quand UEFN ne s'est pas lancé
- Fait : relais `link/src/poste.rs` (Suivi, lancement() : libre/demarre/ouvert/se_ferme/echoue), refus 15 s après la fermeture ; Forge observe le processus toutes les 2 s (`forge/src/main.rs`, setup) et expose `etat_lancement` ; `useLancementUefn` dans `web/src/pages/Forge.tsx`. Forge 0.3.74 (#910 : notes manquantes).
- Reste : voir dans Forge, après déploiement, « UEFN se ferme… », « UEFN est ouvert… » et le message de lancement raté.
- Piège : une commande Tauri se déclare dans `forge/build.rs` **et** `forge/capabilities/default.json`, sinon elle est refusée sans bruit. L'interface de Forge vient de pop-uefn.com : un changement de `web/` ne se teste dans Forge qu'une fois déployé.
- Vérifié : vrai UEFN, 3/3 (voir KB/UEFN.md) ; cargo test du relais, tsc, vite, i18n.

#784 : onglet **Documentation** public façon GitBook (/docs/fr|en/…), lien dans la vitrine. Contenu en Markdown dans web/public/doc/{fr,en}/ (ordre : sommaire.json), lisible brut par les IA ; llms.txt et llms-full.txt générés par tools/docs.py (--check au CI : page manquante dans une langue, lien /docs cassé, llms.txt pas à jour). Pages : Bienvenue, Démarrer, Connecter une IA, Guide pour les IA, POP Forge, Dépannage. Ajouter une page : un .md par langue + une entrée dans sommaire.json, puis python tools/docs.py.

### 2026-11-30 · #849 · Renommage en « POP Forge » partout
- Fait : vitrine 16 langues (web/src/i18n/<lang>.ts : meta.title, hero.h1a/h1b/subA, menu, tarifs, FAQ Windows, menu.bottom), e-mails (server/src/mail.rs pied, activation.rs, admin.rs), docs fr/en + tools/docs.py (en-tête llms.txt), Didacticiel.tsx, Nouveautés.
- Reste : libellés d'écran « Installer Forge », « Ouvrir dans Forge » ; messages sur l'ancien pop-link.exe gardés.
- Vérifié : tsc, vite, i18n, docs --check, cargo test ; affichage des 16 langues pas vu dans un navigateur.

#861 : nouvelle vitrine façon Raycast (version E validée par Kl1600 sur le canevas « Vitrine POP Forge, propositions ») : barre flottante avec le logo POP Forge (logo + FORGE), traînées orange, vraies captures de POP Forge dans web/public/vitrine/{fr,en}-{taches,plan,tableau,gains}.webp (prises en local avec un faux pont Tauri : window.__TAURI__.core.invoke qui rend '' ; base de test seed.py ; thème sombre pop.dark=1). Textes dans le bloc v des 16 dictionnaires (menu, hero, marquee, pain, feat, stats, mock, final retirés). Nouveautés : les 3 dernières entrées « nouveau ». Les anciennes classes de landing.css restent pour la liste d'attente (lw*, lbtn, ltable).

#863 : vitrine, menu Fonctionnalités au survol (t.menu.items, Organiseur et « POP Forge » retirés de la liste), liste « Toutes les fonctionnalités » sous les onglets, onglet Lancer et suivre (captures vitrine/{fr,en}-lancer.webp), scroll-margin-top:120px sur les sections pour ne plus cacher les titres sous la barre flottante.

#865 : accueil du site connecté (EspaceSite.tsx, espace.css) selon la proposition A : barre légère (logo POP Forge, Accueil, Mon abonnement, Mon compte → /parametres#compte, Documentation, Discord en couleur, Administration seulement admin/modérateur), « Bonjour » + offre, Télécharger pour Windows, 3 étapes, cartes abonnement/compte/aide, aides repliables. Couleurs du thème ; traînées orange en sombre seulement. L'e-mail n'est plus affiché.

#867 : le site connecté passe à la proposition B (choix de Kl1600 après #865) : CadreSite = barre latérale noire (.side, comme POP Forge) avec Mon espace, Aide (Discord en couleur), Équipe POP (Administration, admin/modérateur seulement), profil + offre + déconnexion ; accueil = carte noire de téléchargement, Bien démarrer, configuration, aide Windows. Paramètres et Administration s'affichent dans le même cadre.

#875 : site connecté, /abonnement (Abonnement, BillingSettings seul) séparé de /parametres (Mon compte seul) ; Forge → Mon abonnement ouvre /abonnement. /docs défile dans son propre conteneur (.docs height 100vh, overflow-y:auto), car html,body ont overflow:hidden. Onglet « Infos légales » retiré de l'administration (l'API /api/admin/legal reste).

#892 (serveur) : version gratuite = une map (billing::verifier_nouvelle_map dans studio::insert_map : propriétaire sans Forge Pro et déjà une map → Guard gratuit_une_map ; COALESCE autour de SQL_PRO car trial_until NULL donne NULL), plus d'essai à l'inscription, access_state toujours « ok », paiement Forge Pro seul (STRIPE_PRICE_PRO, annuel si STRIPE_PRICE_PRO_ANNUAL). Les tests qui créent plusieurs maps mettent leurs comptes en Pro.

#918 : la vitrine (16 langues), Abonnement, l’espace du site, le guide, les conditions de vente et la doc « Démarrer » montrent la nouvelle offre : Gratuit (une map, 0 €) et Forge Pro (24,99 €/mois). Plus de Starter ni d’essai de 7 jours dans les textes. Le plan « starter » de la base reste la version gratuite.

#922 : la grille « Toutes les fonctionnalités » de la vitrine montre 16 fonctionnalités de plus (t.menu.more, 16 langues, icônes PLUS_IC dans Landing.tsx) ; le menu du haut reste court.

#927 : sommaire de /docs façon GitBook : titres de section en gras avec une puce orange, pages en retrait sous un trait vertical, page ouverte en orange sur fond teinté (variables --d-hl, --d-hl-bg, --d-hover dans docs.css).

#932 : connexion avec Google côté serveur (server/src/google.rs, OpenID Connect avec PKCE, state et nonce dans un cookie court). Compte existant relié par l’adresse vérifiée (colonne users.google_sub, migration 0085), nouveau compte selon les règles de la liste d’attente. Bouton caché sans GOOGLE_CLIENT_ID / GOOGLE_CLIENT_SECRET, et dans POP Forge (Google refuse les WebView intégrées).

#935 : bouton « Continuer avec Google » sur Connexion et Inscription (Auth.tsx, BoutonGoogle), caché sans configuration serveur et dans POP Forge ; messages de refus /connexion?google=… ; politique de confidentialité FR/EN.

#938 : page de connexion façon Raycast (proposition A) : classe .auth-a dans styles.css, composant Connexions dans Auth.tsx (bouton large pour un seul fournisseur, ligne d’icônes à partir de deux).

#945 : « Continuer avec Discord » (server/src/discord_login.rs, OAuth 2 identify+email, state en cookie court ; colonne users.discord_login_id, migration 0086). google::compte_pour_fournisseur sert aux deux fournisseurs. Bouton : issue suivante.

#948 : bouton Discord sur /connexion ; avec Google, la page montre la ligne d’icônes (proposition A). Messages ?discord=… FR/EN, confidentialité FR/EN.

#977 : error::check_nom refuse < > { } [ ] ` $ \ | ^ ~ et les caractères de contrôle dans les noms d'utilisateur, de studio et de map (création, renommage, MCP) ; error::nettoyer_nom retire ces caractères des noms reçus de Google et Discord.

#981 : /admin passe par RouteAdmin (main.tsx) : sans droits d'admin ou de modération, retour à l'accueil, sans charger la page admin.

#986 : codes promo Forge Pro (server/src/promos.rs, Administration → Codes promo) : coupon + code créés chez Stripe (API fixée à 2024-06-20), toujours avec restrictions[first_time_transaction]=true, donc une fois par compte ; max d'utilisations et date de fin tenus par Stripe ; doublon vérifié avant de créer le coupon. Retour du paiement et du portail sur /abonnement.

#988 : les sections de l'administration sont des sous-onglets sous « Administration » dans la barre latérale du site (adminOnglets.ts partagé, adresse /admin?onglet=…) ; plus de rangée d'onglets en haut de la page.

#1011 : quand la langue du navigateur n'est pas traduite, la vitrine et l'espace s'affichent en anglais (avant : français pour la vitrine).

#1013 : réglages de la Game Jam dans la table jam (migration 0089, une ligne) : interrupteur, code (JAM27), début de la jam, période du code, fin de Forge Pro offert, utilisations max. GET /api/jam (public, active:false quand éteinte) ; Administration → Game Jam. users.acces_jam garde le code utilisé à l'inscription (#1006).

#1006 : code d'accès de la Game Jam (JAM27) : POST /api/jam/code le vérifie (jam allumée, dates, quota) ; /inscription?jam=CODE ouvre l'inscription sans lien d'accès (mot de passe, Google, Discord) ; le compte reçoit trial_until = pro_until (Forge Pro offert, puis version gratuite) et acces_jam = code. Dates de la jam en UTC (migration 0090 : fins à 23:59 heure de Paris).

#1003 : modèle « Game Jam · 7 jours » dans le Générateur de projet (genre jam, plan.rs plan_jam) : 20 tâches, une liste par jour du premier au septième jour (week-ends compris), objectifs Début / Fin de la jam, page « Règles de la jam » à compléter créée à la validation. Forge n'est pas modifié.

#1007 : page /jam (pages/Jam.tsx, jam.css, FR/EN par tr()) : présentation, fenêtre du code (POST /api/jam/code puis /inscription?jam=CODE), modèle 7 jours, FAQ ; lien « Jam 2027 » avec compte à rebours dans le menu de la vitrine (jamRebours.ts). Les deux lisent /api/jam : jam éteinte → page renvoyée à l'accueil, lien retiré.

### 2026-11-29 · #782 · bouton Dashboard de la vitrine à droite
- Fait : Landing.tsx : bouton « Dashboard » (compte connecté) déplacé dans .lacts, après le choix de langue.
- Vérifié : capture Playwright.

### 2026-11-29 · #777 · logo POP → vitrine connectée
- Fait : route /vitrine pour un compte connecté (main.tsx), logo de la barre latérale → /vitrine ; Landing.tsx lit useApp().me : bouton « Dashboard » à côté du logo, « Se connecter » / « Rejoindre » masqués, inscription → Dashboard. Vitrine déconnectée inchangée sur /.
- Vérifié : Playwright (déconnecté, logo → /vitrine, Dashboard → /, application normale ensuite) ; i18n --check vert.

### 2026-11-29 · #738 · Bandeau « Prise par » pour une tâche seulement attribuée
- Fait : ForgeAgents : « Prise par » seulement si l'agent tient la tâche (`task`) ; attribuée seulement (`attribuees`), le bandeau dit ce qu'elle attend (deps pas faites de /tasks) et quelle tâche l'agent fait d'abord.
- Piège : `porteur` mêle tenue et attribution : comparer `porteur.task.number` à la tâche avant de dire « Prise ».
- Vérifié : tsc, vite build, i18n ; logique confrontée aux vraies données (agent 5 tient #44, #35 attend #34) ; vrai Forge pas essayé.

### 2026-11-29 · #670 et #688 · Agents hors ligne qui gardent une tâche
- Fait : Forge : alerte « <humain> Agent #N ne répond plus (tâche #T) » + « Libérer la tâche » ; page Agents : ligne par agent sans terminal qui tient une tâche (Libérer, Couper) ; Membres : tâche grisée « agent hors ligne · dernier appel il y a X » (#688 : libellé corrigé, ago() dit déjà « il y a »).
- Vérifié : Forge simulé dans le navigateur (alerte, libération, coupure) ; vrai Forge pas essayé.

### 2026-11-28 · #668 · Forge · Agents : consigne d'un retour renvoyée à chaque retour sur l'onglet
- Fait : ForgeAgents retenait la dernière mission/demande envoyée dans des useRef, remis à zéro au démontage (changement d'onglet) ; gardée hors du composant (variables de module). « Prendre » numéroté avec Date.now() pour qu'un nouveau clic ne soit jamais pris pour un ancien.
- Piège : un état « déjà fait » d'une section de Forge ne survit pas à un changement d'onglet s'il est dans un useRef.
- Vérifié : banc happy-dom sur le vrai composant (API simulée) : 1 → 3 consignes avant, 1 → 1 après ; pas testé dans le vrai Forge.

### 2026-11-28 · #657 · « Installer Forge » dans la barre latérale
- Fait : bouton OuvrirForge retiré de la barre du haut (reste dans le détail d'une tâche) ; lien « Installer Forge » (marteau) au-dessus de Discord, vers /forge.
- Vérifié : Playwright (0 marteau en haut, lien /forge, capture).

### 2026-11-28 · #654 · Rémunérer : revenus estimés automatiquement
- Fait : money.rs : fourchette() (0,267 $ à 1,00 $ pour 1 000 minutes jouées), route GET /api/maps/{mid}/money/estimate?month= (minutes du mois dans fn_metrics, interroge Epic si la mesure a plus d'1 h ; ensure_island rendu pub(crate)). Money.tsx : carte « Revenus de <mois> » : estimation en dollars, ou vrai montant (revenues) mis en avant avec l'estimation en comparaison ; messages sans code d'île / sans données. Les parts restent calculées sur le vrai montant seulement.
- Décision de l'humain : pas de lecture de fortnite.gg.
- Vérifié : cargo test (165 ok) ; Playwright sur 4 cas (estimation, vrai montant, sans code, sans données).

### 2026-11-28 · #660 · « Aucune tâche en cours » alors que mon agent travaille
- Fait : ForgeEquipe : ma ligne Membres ajoute les tâches tenues par mes agents (réservées via claim_task = api_tokens.task_id, ou attribuées = tasks.agent_id, champ `attribuees` de /agents), « · Agent #id » ; ligne d'agent et bulle de la scène : « Attribuée : #n » quand rien n'est réservé ; une tâche réservée déjà faite n'est plus affichée.
- Piège : claim_task ne passe pas la tâche « en cours » et ne l'assigne pas à l'humain : seule l'API /agents dit qui la tient.
- Vérifié : vrai Forge dans le navigateur + vrais appels MCP (claim_task, set_task_status done), mise à jour en direct.

### 2026-11-28 · #656 · agents « <humain> Agent #id » avec le logo de leur IA
- Fait : AiLogo.logoSvg (SVG brut, ids suffixés) posé dans la tête des IA de la scène ; étiquette sur deux lignes (humain / « Agent #id ») ; StudioScene.nomAgent pour la bulle et la liste Équipe (nom du jeton en complément). PLACES recalculées pour l'étiquette à deux lignes, et sans place cachée derrière la table de la maquette.
- Vérifié : vrai Forge dans le navigateur, 4 agents (Claude Code, Codex, Cursor, Claude) au tableau, thèmes clair et sombre, bulle.

### 2026-11-28 · #649 · IA finie retirée du studio tout de suite
- Fait : `fini` (renvoyé par /agents) passé à `iaActive(last_used, fini)` : une IA qui a signalé sa fin quitte la scène et le haut de la liste, et passe dans « Actives récemment ». Côté serveur : voir KB/agents/serveur.md.
- Vérifié : vrai Forge dans le navigateur + vrais appels MCP (curl) : end_session → « 0 AI connected » au même instant, appel suivant → de retour.

### 2026-11-28 · #645 · IA « connectées » = actives depuis moins de 10 min
- Fait : StudioScene.iaActive / IA_ACTIVE_MS (10 min, même seuil que la pause). Scène et résumé : seulement les IA actives. ForgeEquipe : IA actives en haut, puis bloc grisé « Actives récemment » (10 min à 24 h : dernière action, dernier appel, tâche) ; message « Aucune IA ne travaille… » quand aucune n'est active.
- Piège : POP ne sait pas qu'une session MCP est fermée, il n'a que `api_tokens.last_used`.
- Vérifié : vrai Forge dans le navigateur, base locale avec des last_used à −2 min, −3 h, −5 h, −30 h, puis basculés en direct.

### 2026-11-28 · #635 · scène du studio redessinée
- Fait : StudioScene.tsx en SVG maison (pas d'assets externes, choix de benybens) : projection axonométrique « en bandeau » (`iso`, constantes XX/XY/YX/YY/ZZ), pavés ombrés 3 faces (`Pave`), murs, sol en dalles, mobilier des 6 postes, tri du peintre (`prof`). Places fixes par poste (`PLACES`) calculées hors ligne sans chevauchement personnage/nom ni sortie du cadre ; au-delà, la dernière place devient « +N » (bulle avec la liste). Couleurs `--sc-*` sur `.scene` et `.app.dark .scene`. `ScenePiece` = le dessin seul, testable sans données.
- Piège : un meuble ajouté ou une projection changée oblige à recalculer `PLACES` (boîtes : personnage 26 × 57 px, nom 46 × 12 px).
- Vérifié : banc d'essai local (24 personnages, clair et sombre) et vrai Forge dans le navigateur (section Équipe).

### 2026-11-28 · #632 · Léo : membres et maps
- Fait : leoActions.ts : « liste les membres (de <studio>) », « qui est dans l'équipe ? », « combien de membres ? » (rôles, studio courant ou nommé) ; « liste mes maps » (groupées par studio). Ctx reçoit me.studios. Forge en profite (même GuideDrawer).
- Vérifié : Playwright (5 demandes).

### 2026-11-28 · #578 · séparation sous la barre du haut
- Fait : .app .top : bordure rgb(200,200,200) (sombre rgb(66,66,66)) et ombre légère, règle hors couche.
- Vérifié : captures thème clair et sombre.

### 2026-11-28 · #573 · didacticiel : « Bienvenue dans … » et visite complète
- Fait : Didacticiel.tsx : fenêtre d'accueil centrée (Léo, « Bienvenue dans <onglet> », nombre d'étapes, Passer / Suivant) via ACCUEIL ; visites complètes des 8 onglets du SaaS (Dashboard 10 étapes…) ; option txt d'une étape (vise une carte par son titre) ; étapes dont la zone manque sautées au départ ; Précédent depuis l'étape 1 revient à l'accueil.
- Vérifié : Playwright sur les 8 onglets (accueil, toutes les étapes avec zone).

### 2026-11-28 · #569 · Léo liste les tâches
- Fait : leoActions.ts : lister / compter les tâches avec filtres (mes, de <prénom>, en retard, bloquées, en cours, à faire, faites, pour <jour>), accords singulier / pluriel ; « hier », « avant-hier » ; Guide.tsx : curseur dans le champ à l'ouverture et après Confirmer / Annuler ; panneau 470 px.
- Vérifié : Playwright (7 demandes de liste, focus à l'ouverture, largeur).

### 2026-11-28 · #566 · barre du haut compacte, lien Discord
- Fait : barre du haut 73 → 47 px affichés (boutons 28-30 px, pastilles 24 px, fil d'Ariane 15,5 px) ; mégaphone Nouveautés retiré de la barre (reste dans le menu du compte) ; lien Discord (logo en couleur, https://discord.gg/UVhrZKMUE) au-dessus du compte.
- Piège : .top .plusbtn est hors couche @layer : une règle dans @layer app ne le bat pas, il faut une règle hors couche.

### 2026-11-28 · #557 · onglet Nouveautés
- Fait : web/src/nouveautes.ts (liste des changements livrés, plus récent en tête), pages/Nouveautes.tsx (/nouveautes, groupé par jour, Nouveau / Amélioré / Corrigé), bouton mégaphone dans la barre du haut avec un point tant que ui_prefs.news_seen n'est pas la dernière date ; entrée dans le menu du compte.
- Pour un changement visible : ajouter une entrée en tête de NOUVEAUTES (et sa traduction dans app-en.ts).
- Vérifié : Playwright (point avant, 13 entrées sur 4 jours, plus de point après).

### 2026-11-28 · #554 · vitrine sans maquette du Dashboard
- Fait : Landing.tsx : AppShot (« pop · Dashboard ») retiré du haut de page, composant supprimé.
- Vérifié : capture 1440 px.

### 2026-11-28 · #552 · Léo fait des actions
- Fait : web/src/leoActions.ts (règles, FR et EN, sans IA externe) : créer une tâche (titre, jour, personne), une page, un tableau blanc, un objectif ; sur « #N » : statut, assigner, déplacer, commenter, ouvrir ; aller sur une page. Guide.tsx : Léo propose l'action, « Confirmer » / « Annuler », puis lien « Voir ». Les « comment… ? » restent aux fiches.
- Pour ajouter une action : une branche de plus dans comprendre(), avant la navigation.
- Vérifié : Playwright, 12 demandes, résultat contrôlé en base.

### 2026-11-28 · #548 · UEFN Link → POP Forge (application), Léo rond
- Fait : textes de l'application et du serveur (Paramètres, aide, abonnement, pastille, Léo, MCP) : « UEFN Link » → « POP Forge », « Organiseur → UEFN Link » → « Paramètres → POP Forge » ; avertissements pop-link.exe inchangés. 5 clés en double retirées de app-en.ts. Visage et bouton de Léo ronds.
- Vérifié : Dashboard, Paramètres (POP Forge, Abonnement), Aide sans « UEFN Link » ; cargo test 151 ok. Côté serveur : guide.rs, mcp.rs, uefn.rs, aide_forge.rs (« Paramètres → POP Forge », relais nommé « POP Forge » par défaut).

### 2026-11-28 · #546 · panneau de Léo en bas à droite
- Fait : .drawer.gdrawer ancré au-dessus du bouton (right 28, bottom 96, 410 × 620 max), animation depuis le coin bas droit, voile transparent (.gscrim) ; plein largeur sur mobile.
- Vérifié : capture Playwright 1440 px.

### 2026-11-28 · #543 · Popy devient Léo
- Fait : components/LeoVisage.tsx (carré sombre, yeux orange qui clignent, regardent la souris ou au hasard ; coupé si prefers-reduced-motion) sur le bouton flottant et l'en-tête du panneau ; tous les textes « Popy » → « Léo » (FR, EN, serveur guide.rs / mcp.rs). Les identifiants (popy-fab, guide) restent.
- Nom choisi par l'humain : « Léo » (pas « Léon », nom de l'assistant de Vinteer).

### 2026-11-28 · #539 · menus de la barre latérale ouverts à droite
- Fait : MapSwitcher.tsx (position fixe à droite de .side, alignée sur le haut du bouton) et menu du compte dans Layout.tsx (fixe, aligné sur le bas du bouton) ; retour au placement d'avant si la place manque (mobile).
- Vérifié : Playwright 1440 px (menu des maps x=263 / haut 118, menu du compte bas 847 = bas du bouton, fermeture au clic à côté).

### 2026-11-28 · #533 · didacticiel : flou, défilement, centrage
- Fait : Didacticiel.tsx : voile flouté (.tuto-voile, backdrop-filter) percé par clip-path path(evenodd) autour de la zone ; contour à 8 px de chaque côté, gardé dans l'écran ; défilement automatique (scrollIntoView center/start) si la zone est coupée ; molette, tactile et touches de défilement bloquées pendant le didacticiel ; Précédent toujours visible, ← → Échap ; points de progression.
- Vérifié : Playwright 1440×760 sur le Dashboard (écarts 8 px, molette sans effet, défilement auto à l'étape 3, page libre à la fin).

### 2026-11-28 · #519 · vitrine : prix par jour et explications du comparatif
- Fait : pricing.perDay et pricing.hints (alignés sur pricing.rows, '' pour les titres de groupe) dans les 16 dictionnaires ; Landing.tsx les affiche (.lperday, small.lhint).
- Vérifié : captures FR, EN, AR (droite à gauche).

### 2026-11-28 · #516 · abonnement : prix par jour, annuel, fin d'essai
- Fait : Billing.tsx : « moins de 0,50 € / d'1 € par jour », choix Mensuel / Annuel (2 mois offerts, 129,90 € et 249,90 €), réassurance ; écran de fin d'essai plus doux. stripe.rs : STRIPE_PRICE_STARTER_ANNUAL / STRIPE_PRICE_PRO_ANNUAL facultatifs (choix affiché si les deux existent), reconnus par le webhook ; checkout { kind, annuel }.
- Reste à faire par l'humain ou benybens : créer les deux prix annuels dans Stripe et les mettre dans /opt/pop/.env.
- Vérifié : faux Stripe local (POP_STRIPE_BASE) : Annuel Pro envoie price_a_p ; captures.

### 2026-11-28 · #508 · icônes Tabler (style Vinteer)
- Fait : @tabler/icons-react ; web/src/icons.tsx ré-exporte chaque icône sous son ancien nom lucide (props size / strokeWidth / className, trait 1,75 par défaut, classe pi pi-<nom>). Tous les imports passent par ce module ; seul lucideAll.ts (icônes choisies pour les pages) garde lucide.
- Nouvelle icône : l'ajouter dans icons.tsx (vérifier que IconXxx existe dans @tabler/icons-react).
- Vérifié : 6 onglets de map + vitrine, aucune icône vide ; JS principal +2 %.

### 2026-11-28 · #506 · barre latérale façon Vinteer
- Fait : .side 284 px (≈256 affichés avec zoom 0,9), titres de catégorie en capitales ; tri au pointeur dans Layout.tsx (triDebut/triMove/triFin : setPointerCapture sur la poignée, translateY de l'onglet et des voisins, bornes de la catégorie), plus de glisser-déposer HTML5.
- Piège : clientY est en pixels écran, translateY en pixels CSS : diviser par le zoom.
- Vérifié : Playwright 1440 px (largeur 255,6 px, capture en cours de glisser, bornes, rechargement).

### 2026-11-28 · #503 · poignée dans un cadre
- Fait : .nav-grip en carré bordé arrondi 26 px (comme la capture de l'humain).
- Vérifié : Playwright 1440 px, capture + glisser dans Organiser.

### 2026-11-28 · #499 · poignée de déplacement des onglets
- Fait : Layout.tsx : poignée ⋮⋮ (GripVertical) à droite de l'onglet, visible au survol ; seule elle est draggable (setDragImage sur le lien entier) ; dépôt accepté seulement dans la catégorie d'origine (dragCat).
- Vérifié : Playwright 1440 px (poignée, texte, autre catégorie, rechargement).

### 2026-11-28 · #496 · didacticiel au premier passage
- Fait : components/Didacticiel.tsx : 2 à 4 bulles par onglet (Dashboard, Planifier, Tâches, Pages, Tableau blanc, Lancer et suivre, Rémunérer, Maps à faire), zone visée entourée, Précédent / Suivant / Passer ; onglets vus dans ui_prefs.tours ; Paramètres → Affichage → « Revoir les didacticiels ». Piège : html { zoom: .9 } sur grand écran, il faut diviser getBoundingClientRect et innerWidth par le zoom pour placer un élément fixe.
- Vérifié : navigateur 1440 px, les 8 onglets.

### 2026-11-28 · #493 · barre latérale personnalisable
- Fait : Layout.tsx : titres de catégorie cliquables (replier / déplier, chevron), onglets de la map déplaçables par glisser-déposer entre Organiser, Créer et Publier (arrange() : ordre du compte puis onglets nouveaux à leur place d'origine) ; Studio et Analyse repliables. Préférences dans ui_prefs.nav ({order, collapsed}). Barre en icônes : pas de repli ni de glisser. Paramètres → Mon compte → Affichage : « Rétablir l'ordre d'origine ».
- Vérifié : navigateur 1440 px (repli, glisser Rémunérer avant Planifier, gardé après rechargement, rétablir) et 900 px.

### 2026-11-27 · #448 · Planifier sans l'avis de faisabilité au-dessus du calendrier
- Fait : Plan.tsx : AvisFaisabilite n'est plus affiché sur le calendrier, seulement dans la vue « Équipe et faisabilité ». Le Dashboard le garde.
- Vérifié : navigateur 1440 px.

### 2026-11-26 · #396 · Planifier : détail de la tâche sur place
- Fait : PlanCalendar.tsx : « Ouvrir la tâche » ouvre TaskDrawer (exporté de Tasks.tsx) au lieu d'aller dans Tâches ; la liste des tâches n'est chargée qu'à l'ouverture (dépendances) ; à la fermeture, le calendrier se recharge.
- Vérifié : navigateur 1440 px.

### 2026-11-25 · #384 · crédits IA retirés de l'interface
- Fait : carte « Crédits IA » et packs retirés de Paramètres → Abonnement (Billing.tsx) ; bouton du plan de production par l'IA retiré de Tâches (AiPlan.tsx supprimé) ; onglet admin « Paiements et IA » retiré ; ligne « Crédits » retirée des CGV.
- Vérifié : navigateur 1440 px (Abonnement, Tâches, Administration, CGV).

### 2026-11-25 · #379 · Connecter une IA en 3 étapes
- Fait : ConnectTabs (AiTokens.tsx) : choix de l'IA (Claude, ChatGPT, Gemini, Le Chat en grand, les autres sous « Autres IA »), puis 3 étapes numérotées avec une phrase et un bouton chacune (copier ou installer, ouvrir l'IA ou coller, « Autoriser » qui passe au vert). Notes et clé de secours repliées dans « Besoin d'aide ? ».
- Vérifié : navigateur 1440 px.

### 2026-11-25 · #375 · « Connecter une IA » par onglet
- Fait : AiTokens.tsx : TABS / ConnectTabs, un onglet par IA (Claude, ChatGPT, Gemini, Le Chat, Cursor, VS Code, Windsurf, Codex, Claude Code, Gemini CLI, Autre client MCP), étapes vérifiées dans la doc officielle de chacune le 25/11/2026, adresse ou configuration OAuth à copier, liens profonds Cursor et VS Code, et clé API en secours par onglet. ConnectAI.tsx : les onglets remplacent l'ancien « en un clic » ; le prompt pour agents de code est replié. IA connectées : type, OAuth ou clé, dernier usage, bouton Révoquer. Logos ChatGPT, Le Chat, Gemini (AiLogo).
- Vérifié : navigateur 1440 px, révocation testée avec Gemini CLI (Disconnected, 401).

### 2026-11-25 · #371 · l'Organiseur retiré du site vitrine
- Fait : Landing.tsx : bloc de fonctionnalité et capture de l'Organiseur retirés (FEATURES garde l'index du texte, k), entrée du méga-menu masquée (index 4), ligne « Organiseur d'acteurs » du comparatif masquée (ORGANISEUR_ROW) ; mention retirée de l'accroche dans les 16 langues. Les textes restent dans les dictionnaires.
- Vérifié : navigateur 1440 px, fr et en.

### 2026-11-25 · #372 · Dashboard sans les trois blocs du haut
- Fait : Overview.tsx n'affiche plus la scène du studio (#176), les premiers pas avec l'IA (#146) ni le parcours de questions de cadrage (#135), à la demande de Kl1600. Les composants Parcours et PremiersPas sont retirés de la page ; StudioScene.tsx et les routes serveur (suggestions, questions, outil MCP ask_user) restent.
- Vérifié : navigateur 1440 px sur une map avec données.

### 2026-11-25 · #368 · retour à la version précédente du site vitrine
- Fait : Landing.tsx et landing.css remis comme avant #362 (demande de Kl1600) ; les menus à jour de la capture (fr, en) sont gardés.
- Vérifié : navigateur 1440 px.

### 2026-11-25 · #362 · site vitrine simple et hiérarchisé
- Fait : Landing.tsx : nav sans méga-menu ; hero avec un seul bouton principal (« Voir les fonctionnalités » en lien discret), sans ligne « micro » ; retirés : bandeau de logos, bloc avant/après, chiffres, grandes captures alternées et listes à puces ; fonctions en liste courte (icône, titre, première phrase seulement, fonction first()) avec l'IA en dernière ligne ; tarifs en 2 cartes, comparatif replié (<details>) ; FAQ toute repliée. Capture de l'app : menus actuels (fr, en). Les textes inutilisés restent dans les dictionnaires.
- Vérifié : navigateur 1440 et 390 px.

### 2026-11-25 · #360 · barre latérale à gauche sur téléphone et tablette
- Fait : ≤ 1024 px la barre est repliée en icônes par défaut (dépliable) ; ≤ 760 px elle reste à gauche en rail de 60 px (plus de barre en haut), le bouton « Replier » l'ouvre par-dessus la page avec un fond assombri, fermée en touchant à côté ou en changeant de page (useMq dans Layout.tsx). L'avatar du compte reste visible ≤ 900 px ; barre du haut sans retour à la ligne sur téléphone.
- Vérifié : navigateur 390, 820 et 1440 px.

### 2026-11-24 · #316 · Analyse : salon « Maps à faire »
- Fait : Analyse n'a plus qu'une entrée dans la barre (« Maps à faire », /analyse/a-faire) ; les pages détaillées restent joignables par un lien en bas du salon. Premier passage : 4 sources facultatives (YouTube, TikTok, X, Reddit) puis « Passer » (mémorisé par compte, localStorage) ; dans le salon, une ligne « Sources » toujours visible, chaque source connectable seule à tout moment (vert connecté, rouge erreur avec le message en info-bulle). Liste : rang, type de map, une phrase, concurrence, « Voir » (exemple qui marche). Reprise du début de travail d'une autre session.
- Vérifié : navigateur 1440 et 390 px, connexions X et Reddit contre des serveurs simulés.

### 2026-11-24 · #290 · connexion en un clic par IA
- Fait : IA connectées → « Connecter une IA en un clic » : onglets Claude (copie l'adresse puis ouvre claude.ai/settings/connectors), ChatGPT, Cursor (deeplink cursor://anysphere.cursor-deeplink/mcp/install, config base64 {url}), VS Code (vscode:mcp/install?{name,type:http,url}), Claude Code (commande), Autre ; 3 étapes chacun. La copie se fait avant l'ouverture d'onglet (sinon le presse-papiers refuse). Fiche Popy ai-connect mise à jour.
- Vérifié : navigateur (rendu, boutons) ; deeplinks : format de la doc Cursor / VS Code, non ouverts ici (pas d'éditeur).

### 2026-11-24 · #288 · Popy épuré
- Fait : récap = une phrase + 2 tâches max (Prendre/Continuer) ; objectif affiché seulement s'il est en retard ; plus de liste de points ni de bulle « Une question ? » ; 3 suggestions max ; barre de saisie mise en avant (.gask-main : bordure orange, ombre, 44 px).
- Vérifié : navigateur.

### 2026-11-24 · #284 · Popy : un seul chat
- Fait : plus d'onglets « Mon jour » / « Poser une question » ; le chat s'ouvre sur un message récap (phrase, 3 points max, objectif, 3 tâches max avec Prendre / Continuer), puis l'invitation à poser une question. « Voir ma journée » remet le récap. GuidePanel et AskBar supprimés (plus utilisés).
- Vérifié : navigateur (récap, Prendre, question, 390 px).

### 2026-11-24 · #282 · bêta : seul le message de confirmation après l'envoi
- Fait : CSS .lwbox:has(.lwdone) masque l'en-tête (Bêta privée, titre, introduction, erreur) une fois la demande envoyée, dans la fenêtre du site vitrine et sur /inscription.
- Vérifié : navigateur (/inscription : en-tête visible avant, masqué après).

### 2026-11-24 · #280 · IA connectées : seulement les IA vraiment connectées
- Fait : « Vos IA » et le compteur des cartes ne gardent que les jetons déjà utilisés (last_used) ; les jetons jamais utilisés sont « en attente » (ligne discrète avec Annuler) ; recliquer « Connecter » remplace le jeton en attente de la même IA ; la fenêtre de connexion recharge toutes les 3 s et passe de « En attente de connexion… » à « Connectée ».
- Vérifié : navigateur (2 clics + fermeture → 1 seul jeton en base, rien dans Vos IA ; appel simulé → Connectée, la ligne apparaît).

### 2026-11-24 · #277 · logo de la barre latérale plus grand
- Fait : logo 34 → 56 px de haut en barre normale (halo agrandi), barre repliée inchangée.
- Vérifié : navigateur 1440 px, barre normale et repliée.

### 2026-11-24 · #276 · bêta : message de confirmation
- Fait : okText/approvedText de la liste d'attente, dans les 16 langues : annoncent l'e-mail d'activation (lien pour choisir son mot de passe) et rappellent les spams, au lieu de « identifiant et mot de passe provisoire ».
- Vérifié : tsc -b, vite build.

### 2026-11-23 · #271 · menu du compte
- Fait : adresse e-mail coupée par « … » avec l'adresse complète au survol (.acct-mail) ; menu borné à l'écran ; barre latérale repliée : le menu sort à droite de la barre (position fixe, 260 px) au lieu de faire 39 px de large.
- Vérifié : navigateur (1440 px normal et replié, 1100 px, 390 px).

### 2026-11-23 · #269 · supprimer une map ou un studio
- Fait : sélecteur de map, bouton « ⋯ » au survol d'une map (clic droit aussi) : Renommer (PATCH /api/maps/N), Déplacer vers… (previewMove + ConfirmMove), Supprimer la map ; « ⋯ » sur un studio d'équipe : Ouvrir, Paramètres, Supprimer le studio (propriétaire). Paramètres > onglet « Maps et studios » (components/MapsStudios.tsx) : studios et maps, Ouvrir, Supprimer, Quitter. Fenêtre commune components/DeleteDialog.tsx (ce qui sera perdu, Exporter le studio d'abord, nom à taper) qui remplace les prompt() de la page du studio. Dernière map perso supprimable depuis l'interface ; dernière map d'un studio d'équipe : explication au lieu du bouton.
- Vérifié : navigateur (renommer, supprimer la map ouverte → accueil, dernière map, onglet, suppression du studio).

### 2026-11-23 · #265 · arborescence profonde
- Fait : retrait 16 px par niveau (chevron .tchev 16 px, guides 9+7 px), au-delà de 4 niveaux le retrait est plafonné (marque « ⋯ », .tdeep), titre complet au survol (title), colonne élargissable 200–480 px en tirant son bord (.tree-resize, var --treew, pop.tree.width ; double-clic = 250), lignes en color-mix(--text 22 %) pour le sombre.
- Vérifié : navigateur, 11 niveaux.

### 2026-11-23 · #261 · calendrier : heure, détail, tâches
- Fait : migration 0035 (milestones.time HH:MM facultative, milestones.detail) ; add_milestone accepte time/detail, nouvelle route PATCH /api/milestones/{id} (update_milestone) ; /plan/timeline renvoie time et detail. Web : clic sur un jour ou « Ajouter » → fenêtre « Nouvel événement » : Objectif (titre, date, heure, détail) ou Tâche (titre, jour prévu, personne, via POST /tasks). Heure affichée en gras sur la pastille, détail dans la fiche, bouton Modifier.
- Tests : tests_objectifs (format de l'heure, création, refus de 25:00, modification).
- Vérifié : navigateur.

### 2026-11-23 · #260 · logos des IA
- Fait : components/AiLogo.tsx, logos de @lobehub/icons-static-svg 1.106 (MIT), importés en ?raw (SVG du paquet, pas de saisie) : Claude Code, Claude, Codex, Copilot (VS Code), Gemini CLI en couleur ; Cursor, Windsurf et MCP (« Autre IA ») en une couleur qui suit le thème. Le logo Codex officiel est bleu-violet : c'est la couleur de la marque, pas de la DA de POP.
- Vérifié : navigateur, clair et sombre.

### 2026-11-23 · #259 · barre du haut
- Fait : loupe, cloche, bouton clair/sombre (Soleil/Lune, app.toggleDark) et + alignés à droite (.top-spacer) ; la recherche ouverte (Ctrl K) s'élargit vers la gauche.
- Vérifié : navigateur (1440 et 390 px, bascule gardée après rechargement).

### 2026-11-23 · #257 · Planifier : calendrier façon Apple
- Fait : onglet Planning (Gantt) retiré, Planifier ouvre directement PlanCalendar. Colonne de gauche : mini-mois (point sur les jours chargés), « Calendriers » = filtres par type avec case de couleur (pop.cal.filters) + « Tâches finies » (pop.cal.done), « À planifier » (tâches sans jour, à glisser). En-tête : mois en gras + année, sélecteur Semaine / Mois / Année, flèches, Aujourd'hui, Recalculer, + Objectif. Glisser une tâche sur un jour → POST /plan/move (le serveur recalcule les dépendances : une tâche glissée sur un jour passé revient à aujourd'hui). Week-ends grisés, vue Année en 12 mini-mois.
- Vérifié : navigateur (glisser, filtres mémorisés, 3 vues, sombre, 390 px).

### 2026-11-22 · #151 · flèches entre objets
- Fait : tracé en glissant d'un objet à un autre (les deux clics restent possibles), ligne d'aperçu orange qui suit la souris, cadre orange sur l'objet de départ (plein) et l'objet visé (pointillé) ; Échap, clic dans le vide ou changement d'outil annulent ; flèche sélectionnée : 2 poignées (.endhandle, data-endhandle=id:from|to) pour raccrocher un bout à un autre objet (annulable). Objet sous le pointeur trouvé par elementFromPoint (marche pendant la capture du pointeur). Les bouts partent du bord (edge) et suivent les objets.
- Vérifié : navigateur (geste, aperçu, Échap, clic vide, deux clics, raccrochage, annuler/rétablir, déplacement, 2e onglet).

### 2026-11-22 · #193 · calendrier de Planifier
- Fait : onglet « Calendrier » (pages/PlanCalendar.tsx) à la place de « Saisons et mises à jour » : grille mois (6 semaines, lundi d'abord, aujourd'hui en rond rouge) et semaine, pastilles colorées par tag (Sortie, Objectif de la map, Date à éviter, Date Fortnite à viser, Impact revenus, Tâche planifiée), filtres par tag mémorisés (localStorage pop.cal.filters), clic sur un événement → détail (ouvrir la tâche, supprimer l'objectif), clic sur un jour → nouvel objectif. Carte « Objectifs » et bloc des saisons retirés (ajout et suppression d'objectif passent par le calendrier). Données : /plan/timeline + /seasons, sans changement serveur. /planifier?vue=calendrier ouvre l'onglet.
- Piège : la classe `.cal` existe déjà (mini-calendrier) : la carte s'appelle `.pcal`.
- Vérifié : navigateur (clair, sombre, 390 px).

### 2026-11-22 · #207 · artefact Claude dans le tableau blanc
- Fait : nouvel objet `artifact` (menu Plus d'outils > Artefact Claude) : lien + titre, affiché en carte avec « Ouvrir dans Claude ». Déplaçable, redimensionnable, annulable, synchronisé (même circuit que les autres objets), exporté en SVG.
- Constat (22/11) : claude.ai renvoie `Content-Security-Policy: frame-ancestors 'self'` : impossible de l'afficher dans une iframe de POP, d'où la carte. Les artefacts sont aussi privés par défaut (connexion claude.ai).
- Sécurité : seuls les liens https://claude.ai/(artifact|public/artifacts|share)/<id> passent, vérifiés dans le navigateur ET par le serveur (boards::artifact_url_ok, test tests_artefact) ; un autre objet est ignoré.
- Vérifié : navigateur (lien refusé, ajout, synchro dans un 2e onglet, déplacement, redimensionnement, 3 annulations) + cargo test.

### 2026-11-22 · #202 · idées de maps
- Fait : chiffres des cartes en grille icône + valeur + libellé (joueurs par jour, temps de jeu moyen, nouvelles maps qui percent, évolution sur 7 jours) ; bannières sobres (fond neutre, liseré de couleur du genre à gauche, plus de dégradé) ; fiche élargie (980 px) : accroche, badges et actions en haut, puis deux colonnes (pourquoi / chiffres à battre + graphique), puis maps à étudier / twists et pièges ; mini-courbe des cartes retirée ; graphique « Joueurs par jour » avec axes (joueurs, jours) dans la fiche.
- Vérifié : navigateur avec des données de marché factices dans la base de test locale (/tmp), clair et sombre.

### 2026-11-22 · #204 · onglet Test
- Fait : « Échange de playtests » devient « Test » ; onglet « Pourquoi ils partent » retiré. Section « Demandes de test » : à tester (demandes des autres) + nos demandes avec leur état (en cours / terminée, retours reçus : champ serveur `received`) + formulaire. Section « Retours » : raisons d'arrêt (ancien /churn) puis chaque retour avec ses réponses. Crédits inchangés. Aide, guide et README mis à jour.
- Vérifié : navigateur (publication d'une demande, retour inséré dans la base de test locale) + cargo test.

### 2026-11-22 · #188 · sélecteur de map
- Fait : groupes titrés « Mes maps (seul) » puis un par studio, avec rôle et nombre de maps ; map ouverte marquée (barre orange + « Ouverte ») ; créations regroupées en bas sous « Créer » (map perso, map dans un studio, studio) au lieu d'une ligne sous chaque groupe ; « Toutes mes maps » devient « Vue d’ensemble des maps » ; astuce de glisser-déposer. Le glisser-déposer (#167) est inchangé.
- Vérifié : navigateur (3 groupes, chaque bouton Créer ouvre la bonne fenêtre, glisser vers un autre studio : zone surlignée puis contrôle du serveur).

### 2026-11-22 · #201 · pages du studio
- Fait : « Maps du studio » = bouton « Créer une map » en haut à gauche + tableau (map, état, genre, sortie visée modifiable par un admin, avancement, dernière activité, gains, suppression) ; grand bloc « Créer » retiré (« Nouveau studio » reste dans l'espace perso et le +). Nouvel onglet « Paramètres » (/studio/N/parametres) avec nom, export, transfert, zone sensible (StudioSettings, sorti de Maps). Serveur : maps_summary renvoie `last_activity` (MAX(activity.at)), sans migration.
- Vérifié : navigateur (création d'une map dans le studio, renommage) + cargo test.

### 2026-11-22 · #203 · Marché allégé
- Fait : bloc « Votre map » (code d'île + maps suivies) et « Joueurs par jour » retirés du Marché (studio et Analyse). Le code d'île se relie toujours dans Lancer et suivre, une map se suit toujours depuis sa fiche (bouton Suivre). En-tête et « En bref » raccourcis (3 lignes), « En bref » et « Les genres » repliables (details.fold). Maps qui marchent : recherche à droite de la ligne des filtres.
- Vérifié : navigateur avec une base de test locale (60 îles factices dans /tmp, jamais dans le dépôt).

### 2026-11-22 · #197 · icône de page
- Fait : icône à gauche du titre (bouton .picon) ; panneau IconPicker chargé à l'ouverture : 1 539 icônes Lucide (étiquettes tirées de lucide-static 0.460, ISC) en catégories Jeu / Économie / Carte et décor / Projet / Équipe, recherche avec mots-clés français (épée, argent, trophée…) et classement, emojis (unicode-emoji-json, MIT, jusqu'à la v14) et récentes ; « Retirer ». Stockage : emoji ou `lucide:<nom>` (limite serveur portée à 64 caractères). Rendu dans l'arborescence par PageIcon, qui charge lucideAll à part.
- Piège : `.card .card` rend une carte imbriquée transparente, d'où la règle `.card .ipick.card`.
- Données : components/iconData.json, régénérable depuis lucide-static/tags.json et unicode-emoji-json/data-by-group.json.
- Vérifié : navigateur (recherche, choix, emoji, retrait, sombre, chunks à part).

### 2026-11-22 · #198 · arborescence des pages
- Fait : lignes de rattachement en angle droit entre une page et ses sous-pages (.tguide, .telbow, en CSS), « Tout replier », repli mémorisé par map (localStorage pop.tree.closed.<map>).
- Vérifié : navigateur (3 niveaux, repli gardé après rechargement).

### 2026-11-22 · #192 · infobulles
- Fait : composant `Tooltips` (components/Tooltip.tsx), monté dans Layout : une bulle noire unique (claire en thème sombre) au survol (300 ms) et au focus clavier, pour `[data-tip]` et les boutons à icône (.iconbtn, .tool, .plusbtn, .popy-fab) ; au-dessus ou en dessous selon la place, recentrée pour ne pas sortir de l'écran ; un `title` est repris (pas de double bulle). Anciennes infobulles CSS ::after retirées.
- Piège : positions en pixels CSS avec `cssRect`/`uiScale` (zoom 90 %).
- Vérifié : navigateur (tableau blanc, barre du haut, Popy, admin).

### 2026-11-22 · #190 · Popy
- Fait : « Boussole » renommée « Popy » (interface, aide, messages du serveur, outil MCP next_task) ; icône retirée de la barre du haut ; bouton rond flottant `.popy-fab` en bas à droite sur les pages d'une map, il ouvre l'assistant (évènement `boussole` gardé dans le code).
- Vérifié : navigateur (bouton au même endroit sur 3 pages, ouverture), aucune erreur JS.

### 2026-11-22 · #214 · « jalon » devient « objectif »
- Fait : remplacement dans web/src et server/src (accords : l’objectif, de l’objectif, cet objectif, Nouvel objectif), traductions anglaises milestone → goal ; mots-clés de l'aide gardent « jalon » pour la recherche ; valeur stockée `kind = 'jalon'` (plan.rs) et mots-clés de guide.rs inchangés.
- Vérifié : cargo test, tsc + vite build, navigateur (Dashboard, Planifier : aucun « jalon »).

### 2026-11-22 · #210 · Organiseur retiré
- Fait : page Organiseur retirée du menu ; /organiseur et la pastille d'état mènent à Paramètres → UEFN Link (`UefnLinkSettings` dans Organizer.tsx, chargé à la demande) : relais (Pairing), suppressions à valider, journal des actions UEFN avec annulation. Mentions de l'Organiseur retirées de l'appli, de l'aide et du README ; décision notée dans KB/DECISIONS.md. Page d'accueil publique (Landing) pas encore mise à jour.
- Vérifié : navigateur, aucune erreur JS.

### 2026-11-22 · #205 · IA connectées dans Paramètres
- Fait : page Settings.tsx en onglets (Mon compte, IA connectées ?onglet=ia) ; AI.tsx s'affiche intégrée (embedded) pour la map ouverte ; /map/N/ia redirige ; entrée « IA connectées » retirée de la barre ; logos (Brand) devant chaque IA (Codex et « Autre » gardent l'icône robot : pas de logo OpenAI dans simple-icons).
- Corrige aussi #200 : la classe .brand des logos entrait en conflit avec celle du logo POP (renommée .blogo).
- Vérifié : navigateur, aucune erreur JS.

### 2026-11-22 · #200 · logos des intégrations
- Fait : composant `Brand` (components/Brand.tsx) : logos simple-icons (CC0, nouvelle dépendance), dessinés en currentColor ; Discord, GitHub, Lore (logo Epic Games) devant leur titre dans Intégrations. +12 Ko au bundle.
- Vérifié : tsc + vite build.

### 2026-11-22 · #194 · Planifier allégé
- Fait : carte « Charge par personne » retirée ; onglet Générateur retiré de Planifier : il s'ouvre par /planifier?vue=generateur, depuis la dernière ligne du sélecteur de map (quand une map est ouverte).
- Vérifié : navigateur, aucune erreur JS.

### 2026-11-22 · #212 · rouvrir une tâche finie
- Fait : `reblock_after_reopen` (tasks.rs) quand une tâche passe de « fait » à autre chose : les suivantes non commencées l'attendent de nouveau (évènement + journal « de nouveau bloquée » ; elles restent « à faire », le serveur refuse déjà de les passer en cours), celles en cours restent et leur responsable reçoit une notification.
- Vérifié : cargo test `rouvrir_rebloque_les_taches_suivantes`.

### 2026-11-22 · #195 · fiche de tâche large
- Fait : nom complet du responsable sur les cartes ; détail : « Prise le » (dernier passage à « En cours » lu dans task_events, champ started_at de /api/tasks/{id} : pas de migration) et « Finie le » (done_at) ; Drawer reçoit wide, fiche en deux colonnes (.tgrid : contenu à gauche, propriétés et dates à droite, empilé sur mobile).
- Vérifié : cargo build, navigateur 1440 et 390 px, aucune erreur JS.

### 2026-11-22 · #196 · tâches bloquées sur le Kanban
- Fait : onglet « Par personne » (Charge de la semaine, Qui bloque qui) retiré ; carte qui attend une autre tâche : bordure rouge, icône danger (infobulle « Bloquée par #N ») et « Attend #N · ne peut pas être prise » ; détail : encadré « Bloquée par » avec liens cliquables (TaskDrawer reçoit onOpen). Le refus de passer en cours existait déjà côté serveur.
- Vérifié : navigateur (onglets, icône, glisser refusé avec message, lien vers #1), aucune erreur JS.

### 2026-11-22 · #209 · Tâches sans « Fichiers verrouillés »
- Fait : onglet et composant Locks retirés de Tasks.tsx ; route /locks et webhook Lore gardés côté serveur.
- Vérifié : tsc + vite build.

### 2026-11-22 · #199 · Rémunérer allégé
- Fait : cartes « Simulateur passage à 50 % » et « Offres en jeu » retirées de Money.tsx (API /offers et données gardées).
- Vérifié : tsc + vite build.

### 2026-11-22 · #206 · tableau blanc sans Atelier
- Fait : menu « Atelier » (minuteur, vote, masquer, regrouper, suivre) retiré de la barre du tableau ; données et code de méta conservés.
- Vérifié : tsc + vite build.

### 2026-11-22 · #191 · barre du haut
- Fait : avatars de présence retirés ; recherche = loupe qui s'ouvre en champ (clic ou Ctrl K via l'évènement `pop:search`, Échap ou sortie à vide la referme) ; bouton « + » (`CreateMenu` : tâche si map modifiable, map, studio) ; « Relais hors ligne » → « UEFN déconnecté » ; compte en bas de la barre latérale (`.side-foot`), menu ouvert vers le haut avec Aide et support.
- Vérifié : navigateur 1440 px, chaque élément cliqué, aucune erreur JS.
- Piège : `.side` a `overflow-x: hidden` ; un menu qui en dépasse est coupé, d'où `.acct-menu` à la largeur de la barre.

### 2026-11-22 · #189 · Dashboard
- Fait : « Vue d'ensemble » renommée « Dashboard » (menu, titre, aide) ; Boussole retirée de la page (bouton flottant : #190) ; tuiles `.tiles.six` (6, 3 × 2 ou 2 × 3, jamais une seule) ; journal limité à 5 + « Voir plus » (fiche avec les 60 dernières actions, `LIMIT 60` dans `plan::overview`) ; 3 prochains jalons + « Voir plus » vers Planifier ; calendrier du mois retiré.
- Vérifié : navigateur 1800, 1440, 1000 et 390 px, aucune erreur JS.

### 2026-11-22 · #174 · thème et langue dans Paramètres, interface à 90 %
- Fait (travail de l'agent 2, repris car sans accès GitHub) : thème et langue déplacés vers Paramètres → Mon compte ; `zoom` 90 % sur `<html>` au-delà de 1100 px (`--ui-zoom`), conversions souris dans `web/src/zoom.ts` ; fiches centrées (#172) recalculées avec `--ui-zoom`.
- Vérifié : navigateur 1440 et 1000 px : zoom 0,9 / 1, barre sans thème ni langue, Clair/Sombre gardé après rechargement, post-it posé et glissé au bon endroit, sélecteur sous son bouton, Boussole centrée, langue sur la page d'accueil publique. Organiseur avec UEFN : non testé (pas d'UEFN ici).
- Piège : avec `zoom` sur `<html>`, `clientX` et `getBoundingClientRect` sont en pixels d'écran ; passer par `cssRect`/`uiScale` de `zoom.ts` pour poser des éléments, et diviser les `100vh`/`100vw` par `--ui-zoom`.

### 2026-11-22 · #172 · fiches en fenêtre centrée arrondie
- Fait : `.drawer` devient une fenêtre centrée aux coins arrondis (hauteur selon le contenu, défilement interne, plein écran ou presque sur mobile) ; `Layer` dans `ui.tsx` rend les fiches dans `.app` par un portail ; Boussole : `.guide-sugs` en `minmax(0,1fr)` (les boutons ne débordent plus).
- Vérifié : navigateur, 1440 px et 390 px, clair et sombre : Boussole et détail de tâche centrés, sans défilement horizontal ; Échap et clic à côté ferment. Fiches île, genre, idée : compilé et code lu seulement (pas de données de marché en local).
- Piège : un `position: fixed` dans une page se cale sur le parent animé ou transformé, pas sur l'écran ; passer par `Layer` (portail dans `.app`, pas dans `body`, sinon on perd les variables du thème).

### 2026-11-21 · #169 · menu du compte sans création
- Fait : « Nouvelle map » et « Nouveau studio » retirés du menu du compte ; on crée depuis le sélecteur de map.
- Vérifié : navigateur (menu, création map et studio depuis le sélecteur), aucune erreur JS.

### 2026-11-21 · #167 · sélecteur : plus d'« Accueil », glisser-déposer des maps
- Fait : lien « Accueil » retiré de la barre latérale (la page `/` reste via « Toutes mes maps ») ; dans le sélecteur, une map se glisse vers un autre groupe → même confirmation que l'Accueil ; la confirmation et l'aperçu sont dans `components/MoveMap.tsx`, partagés par `Home.tsx` et `MapSwitcher.tsx`.
- Vérifié : navigateur (perso → studio, studio → perso, annuler, clic simple, Accueil), aucune erreur JS.
- Piège : le serveur refuse de sortir la dernière map d'un studio (message en toast) ; à revoir depuis que #140 permet les studios vides.

### 2026-11-21 · #140 · studio sans première map
- Fait : `POST /api/studios` accepte `map_name` absent ou vide (aucune map créée, `map_id: null`) ; fenêtre « Nouveau studio » : « Première map (facultatif) », Genre et Sortie visée affichés seulement si un nom de map est saisi ; studio vide → page Équipe du studio.
- Vérifié : `cargo test` (`studio_avec_ou_sans_premiere_map`) ; navigateur : création vide, pages du studio, Accueil, sélecteur de maps, puis « Une map » en équipe, et studio avec première map comme avant ; aucune erreur JS.
- Piège : `pop-server` lancé pour les tests navigateur doit être recompilé (`cargo build`) : `cargo test` ne met pas à jour le binaire.

### 2026-11-21 · #67 · annonce pour tous les comptes
- Fait : migration 0031 (annonces + fermetures), `server/src/announce.rs` (publier, retirer, fermer ; une seule active ; date de fin), annonce dans `/api/me` ; bandeau dans `Layout.tsx` et onglet Administration → Annonce.
- Vérifié : `cargo test` (publier, fermer, nouvelle annonce, retirer, échue, non-admin refusé) ; bandeau vu en clair, sombre et mobile (captures).
- Piège : les styles sont dans `@layer app` ; un `!important` hors couche perd contre celui d'une couche.
```
EN COURS | #84 Forge F10 · Organiseur : rangement et renommage automatiques | 21/11 02:20
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : bouton « Ranger le niveau » (aperçu avant → après), action serveur actor_organize annulable, tests
Reste : test avec le vrai UEFN
Bloque : rien
```
### 2026-11-22 · #150 · Pages : plus rien de coupé à droite
- Fait : le titre de page et les cellules des tableaux sont des zones de texte qui grandissent (`AutoText` dans `Pages.tsx`) au lieu d'`<input>` qui ne passent jamais à la ligne ; Entrée n'y ajoute pas de ligne. Le bloc de code défile seul à l'horizontale, une longue URL se coupe (`overflow-wrap:anywhere`, `min-width:0` sur `.btext`).
- Vérifié : navigateur en local à 900 px, thèmes clair et sombre (largeur de page = largeur de fenêtre), saisie dans le titre et une cellule enregistrée.
- Leçon : un `<input>` dans une cellule ou un titre coupe toujours le texte long ; dans un conteneur flex, un enfant qui doit rétrécir a besoin de `min-width:0`.
### 2026-11-22 · #171 · noms des jalons lisibles dans la chronologie
- Fait : `MilestoneRow` dans `Plan.tsx` mesure chaque nom après le rendu, le garde dans la piste (bords gauche et droit) et le pose sur la première rangée libre, dans l'ordre des dates ; la ligne « Jalons » grandit avec les rangées. Nom complet et date au survol du losange et du nom ; nom raccourci au-delà de 220 px.
- Vérifié : navigateur en local, 8 jalons dont 6 sur 5 jours consécutifs et 2 le même jour : aucun chevauchement, aucun nom hors de la piste, en clair (écran large) et en sombre (900 px).
- Vu en passant (hors périmètre) : les dates du haut de la chronologie se chevauchent aussi au début de la période (« 15 nov. »).
### 2026-11-22 · #163 · vue « Dépendances » des tâches (lecture)
- Fait : onglet « Dépendances » dans Tâches (`?vue=dependances`), composant `components/DepGraph.tsx` : un nœud par tâche, colonne = plus longue chaîne de dépendances avant elle (ce qui débloque à gauche), une bande par lot (« Sans fonctionnalité » à la fin), flèches SVG. États sans couleur : prenable (trait plein), en cours (trait épais), bloquée (pointillés), faite (remplie) ; chemin critique repris de `/plan/timeline` (barre à gauche). Survol : dépendances et tâches débloquées en évidence ; clic : panneau de la tâche ; filtres membre/étiquette/texte de la page grisent le reste. Aucune nouvelle route.
- Vérifié : navigateur en local sur une copie de GrassCutter (22 tâches, 26 dépendances, lue par le MCP le 22/11) : ordre gauche-droite du critère 1, cadres des lots, états, survol, clic, filtre, thème sombre.
- Suite : édition des flèches et des lots, `lot` dans le MCP → #182.
### 2026-11-22 · #182 · modifier les dépendances et les lots depuis la vue Dépendances
- Fait : dans `DepGraph`, tirer le rond à droite d'une tâche vers une autre ajoute la dépendance ; cliquer une flèche puis « Retirer la dépendance » (ou Suppr) la retire ; refus de boucle affiché tel que le serveur le dit. Champ « Fonctionnalité » (liste des lots de la map) dans le panneau d'une tâche. Serveur : `lot` dans `PATCH /api/tasks/:id` (journalisé), `set_deps` vérifie tout avant d'écrire puis écrit dans une transaction (un refus n'efface plus les dépendances existantes), MCP `create_task` avec `lot` et nouvel outil `set_task_lot`.
- Vérifié : `cargo test` (`tests_lots_deps`, test MCP), navigateur en local sur la copie de GrassCutter (boucle #21 → #18 refusée en français, flèche #12 → #21 ajoutée et visible dans le panneau, retirée, #20 rangée dans « Terrains »).
- Leçon : dans une page zoomée (`html{zoom}`), convertir la souris en coordonnées du graphe avec le rapport `getBoundingClientRect().width / offsetWidth`.

### 2026-11-24 · #129 · importer des fichiers Markdown en pages
- Fait : `POST /api/maps/{mid}/pages/import` (`pages::import_md`, 300 fichiers, 1 Mo chacun, 10 Mo en tout ; `.md` seulement, refus clair sinon) ; un dossier = une page parente ; un `# titre` en tête devient le titre ; liens `(autre.md)` réécrits vers `/map/{mid}/pages/{id}` ; pages `team`, version 1 gardée. `from_markdown` : titres 1 à 6, élément de liste replié sur plusieurs lignes gardé entier, langue du code laissée vide si absente. Pages : bouton « Importer » (fichiers ou dossier entier) ; gras, italique, code et liens Markdown affichés dans le texte des blocs (composant `Inline`), le texte redevient brut pendant la saisie (clés `riche` / `saisie` pour que React ne garde pas l'ancien texte).
- Limite : la mise en forme dans les cellules de tableau reste en Markdown brut.
- Vérifié : `cargo test` (`pages::tests_import`) ; Chrome sans tête : import du dossier `KB/` de POP (13 fichiers) + une carte d'essai, liens entre pages, thèmes clair et sombre, aller-retour de `DECISIONS.md` par l'export Markdown (33 lignes sur 33).

### 2026-11-24 · #68 · statistiques par jour dans l'administration
- Fait : migration 0043 (`admin_stats_day`, photo quotidienne des comptes actifs et des plans, mise à jour chaque minute par `digest_loop` et à l'ouverture de la vue générale) ; `GET /api/admin/overview?days=30|90` rend `stats` (inscriptions, comptes actifs, demandes par jour ; Starter, Pro, essais et leur évolution). « Actif » = connecté ou a agi (tâche, page, UEFN) ce jour-là. Web : courbes en barres (`Barres`), choix 30 / 90 jours, carte Abonnements.
- Limite : l'évolution des plans commence le jour de la mise en service (la base ne gardait pas l'historique des plans).
- Vérifié : `cargo test` (`admin::stats_tests`) ; Chrome sans tête en clair et en sombre, 90 barres.

### 2026-11-24 · #134 · « Mes IA » sur l'accueil (au lieu de « Connecte ton IA » par map)
- Fait (périmètre changé par l'humain, voir les commentaires de #134) : section « Mes IA » sous les maps (`components/ConnectAI.tsx`, `AiSection`) : une carte par IA du compte, « en attente de connexion » tant que `last_used` est vide, « connectée » au premier appel MCP, × pour retirer une tentative ; « Connecter une IA » : prompt à coller avec clé incluse (l'IA s'ajoute POP), en un clic et clé API repliés. Pastille d'état dans la barre du haut (`AiPill`, mène à `/#ia`). Paramètres → IA connectées réutilise le même bouton (`ConnectAiButton`). Aucune migration.
- Corrigé en passant : `AiLogo` suffixe les id des dégradés (un logo caché rendait les autres copies invisibles).
- Vérifié : `cargo test` (`agent_en_attente_puis_connecte`) ; navigateur en local, appels MCP réels par HTTP ; testé par l'humain avec Claude Code et le prompt.
- Leçon : un mot = une chose ; « IA » = l'outil connecté au compte, « agent » = une IA au travail sur une tâche (rôle, `claim_task`).
### 2026-11-24 · #78 F4 · interface de Forge d'après les maquettes validées
- Fait : `web/src/pages/Forge.tsx` refait (barre latérale Accueil, Agents, Construire, Bibliothèque, Outils ; sélecteur studio / map ; « Ouvrir POP » ; profil avec menu : Réglages, IA connectées, thème, mon compte, déconnexion ; cloche des notifications ; « En ce moment » = agents de la map et leur tâche avec « Voir dans POP ») ; liaison : seulement une map existante + « Créer la map dans POP » (navigateur) ; écrans vides avec leurs issues. Branche rebasée sur `main` (92 commits de retard) et réduite à un seul commit.
- Vérifié : `tsc` + build ; Forge compilé sous Linux (`cargo build`) ; page `/forge` vue dans Chrome avec un relais simulé pour la capture (clair, sombre, menu du profil). Pas vérifié : Windows, vrai UEFN, garde de navigation dans WebView2 (PC de benybens).

### 2026-11-24 · #78 · retours de Kl1600 sur Forge (test Windows)
- Fait : la fenêtre de Forge n'a plus le cadre ni le menu de Windows (`decorations(false)`) ; barre de titre dessinée par la page (`TitleBar` dans Forge.tsx, `.barre` dans forge/ui/index.html) : glisser = déplacer, double-clic = agrandir, réduire / agrandir / fermer par la commande `fenetre` ; l'ancien menu (état du relais, changer l'adresse, recharger, F5) est dans le menu du profil par `action_forge`. Sélecteur de map sur le modèle de `MapSwitcher` du site (classes `mapsw-*`), sans gestion des maps (renvoi vers POP). Un compte sans map n'a plus l'écran de bienvenue du site (« Télécharger UEFN Link ») dans Forge.
- Vérifié : Chrome sans tête avec un pont Tauri simulé (appels `fenetre` et `action_forge`, choix de map), `cargo test` de forge sous Linux ; reste à voir dans la vraie fenêtre Windows.

```
FAIT | #445 Forge · Accueil : trois gros boutons d'action selon le contexte | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : contexteForge (relais, fermé, concept, dev, prête), 3 cartes en haut de l'Accueil, « Ouvrir UEFN » dans le bandeau UEFN fermé ; testé dans une Forge isolée avec le vrai UEFN (TestPopHub)
Reste : rien ; #528 (Auto Start Server non détecté) ouverte
Bloque : rien
```

```
FAIT | #531 CI rouge sur main : web/dist construit depuis des sources en CRLF (régression de #445) | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : web/dist reconstruit depuis une copie en LF ; mêmes noms d'assets que le CI
Reste : rien
Piège : sous Windows (core.autocrlf=true), un fichier réécrit en CRLF change les empreintes de Vite : construire web/dist
        depuis une copie en LF (git -c core.autocrlf=false worktree add …), sinon le CI de main passe au rouge.
```

```
FAIT | #537 Forge · Écran d'ouverture : « Que voulez-vous faire ? » avant le tableau de bord | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : écran d'ouverture (choisir, créer, gérer), Accueil de la map (feuille de route, tâches), réglage ui_prefs.forge_ouverture ; testé dans le navigateur avec les commandes de Forge simulées
Reste : rien
```

```
FAIT | #567 Forge · « Faire un retour » : compléter une tâche existante de la map ou en créer une | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : bouton « Faire un retour » (Accueil de la map dans Forge, Dashboard et Tâches du site, composant Retour.tsx) ; POST /api/maps/{id}/retours/analyse (server/src/retours.rs, TF-IDF + cosinus, local) ; ajouter = commentaire « Retour : … » (+ rouvrir), créer = tâche étiquette test, origin « retour »
Reste : rien. Les tâches n'ont pas de jalon (table milestones sans lien) : le « jalon en cours » du périmètre n'est pas posé
```

```
FAIT | #570 Forge · « Prendre » une tâche : un clic ouvre le terminal de l'IA et lui donne la consigne | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : cause : Claude Code en direct (-p, stream-json) attend un premier message et Forge ne lui en envoyait aucun. « Prendre » (Forge.tsx, compteur `demande`) → ForgeAgents.demarrer : terminal direct ouvert → direct_ecrire ; sinon direct_ouvrir puis direct_ecrire ; sinon IA MCP la plus récente : attribuer + message ; sinon « Connecter une IA ». Web seulement, Forge inchangé
Reste : chemin « IA connectée par MCP seulement » vérifié par lecture du code, pas dans le navigateur
```

```
FAIT | #590 Les questions à boutons posées par une IA (ask_user) s'affichent dans Forge et sur le site | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : cause : #372 avait retiré le seul affichage des questions (Dashboard). components/QuestionsIA.tsx : carte au-dessus du terminal de l'agent (Forge, page Agents) ou en haut de la page s'il n'a pas de terminal, repère sur « Agents » + notification, Dashboard du site (questions des IA seulement, cadrage toujours masqué), notification du site vers /map/N?question=Q. La réponse part aussi à l'agent (direct_ecrire ou message). Dernier message du terminal proposé comme réponse. ask_user dit où la question s'affiche
Reste : rien ; essai avec le vrai Claude Code à faire par l'humain
```

```
FAIT | #595 Plan 2D lisible : couleurs par zone, étiquettes sans chevauchement, appareils regroupés | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Plan2D.tsx : teinte par zone (id % palette de 10, sans violet, CSS --h), légende, étiquettes nom + dimensions à taille suivant la zone, coupées « … » ou masquées, placées par priorité (sélection, grandes zones, appareils) sans chevauchement, appareils obstacles ; appareils à moins de 26 px regroupés en pastille (clic = zoom) ; chemins gris au lieu d'orange (axes). Rendu seulement
Reste : rien
```

```
FAIT | #609 Forge · Équipe : qui du studio est connecté, sur quelle tâche il travaille et ce qu'il fait | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : section « Équipe » de Forge (components/ForgeEquipe.tsx, groupe Construire) : membres connectés (présence du WebSocket) avec leur page, leurs tâches « doing » et « Faire signe » ; IA de la map (appel depuis moins de 24 h) avec logo, humain, activité (même table que la scène #176, StudioScene.activiteIA), dernière action, dernier appel et tâche réservée. Forge envoie maintenant sa présence (`place` = « Forge · section », `page` = `forge-<section>`). Pas de changement serveur
Reste : rien ; StudioScene.tsx n'est plus affiché nulle part (#372), seules ses fonctions d'activité servent encore
```

```
FAIT | #624 Forge · Équipe : la scène du studio en tête de la section | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : StudioScene (#176) affichée en tête de ForgeEquipe, repliable ; prop `ouvrir` pour que les liens de la bulle passent par ouvrirPOP dans Forge ; postes des sections Forge (agents → tableau, plan/outils/vérifier → maquette, autres → café) ; pastille « IA » traduite ; noms coupés à 9 caractères (postes espacés de 46 px)
Reste : rien ; la scène n'est toujours pas sur le site (#372)
```

```
EN REVUE | #613 Forge · Terminal Claude : il demande l'autorisation (on répond d'un clic) et on peut lui coller une capture | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : forge/src/direct.rs lance Claude Code avec `--permission-prompt-tool stdio` ; `control_request` can_use_tool gardée, réponse `control_response` (oui / toujours / non) par direct_autoriser ; « toujours » : Forge répond seul pour cet outil jusqu'à la fermeture. Images PNG/JPEG (5 Mo, 5 par message) en blocs `image` ; vignettes dans le fil. Forge 0.3.39
Piège : sans `--permission-prompt-tool stdio`, Claude Code en `-p` refuse tout outil hors --allowedTools sans rien demander (permission_denials). Compiler forge/ demande libclang : direct.rs testé dans un crate à part, contre le vrai Claude Code 2.1.332
Reste : critères 2 à 4 avec l'installateur 0.3.39 dans le vrai Forge
```

```
FAIT | #592 Forge · « Faire un retour » : Envoyer démarre un agent qui formalise, pose ses questions et crée une vraie tâche | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Retour.tsx : « Envoyer à mon IA » (principal) construit consigneRetour (retour, nom, pistes de /retours/analyse) ; Forge → page Agents avec une Mission (ForgeAgents.lancer, factorisé avec « Prendre » #570) ; site → message à l'IA MCP la plus récente. Brouillon gardé (localStorage pop-retour-<map>) jusqu'à ce qu'une IA le reçoive. « Ajouter moi-même à une tâche » = l'ancien rapprochement de #567
Reste : essai avec le vrai Claude Code (questions et création de la tâche)
```

```
EN REVUE | #594 Agents : passer une IA en « agit » prend effet sans reconnexion, et on reconnaît chaque agent dans Forge | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : serveur (mcp.rs) : en lecture seule, outils d'écriture listés avec la mention « lecture seule pour l'instant », refus qui nomme l'agent et Forge → Agents ; Forge → Agents : ligne d'identité (clé, outil, « lancé par Forge » / « clé créée sur le site », dernier appel), badge « lecture seule », « Agit » mis en avant, indice « au prochain appel ». Décision ajoutée dans DECISIONS.md
Reste : rien
```

```
FAIT | #591 Forge · Tâche finie : l'agent propose de fermer le terminal, continuer à discuter ou prendre la suivante | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : ForgeAgents : une tâche qui passe à « Faite » alors qu'un agent la portait (a.task ou attribuees) → carte « Tâche #N finie » dans son terminal : Prendre la suivante (guide, sinon première tâche libre ; direct_ecrire ou message + assign), Continuer à discuter (focus du champ), Fermer le terminal (direct seulement : direct_fermer + clé Forge retirée). consigneTache demande de résumer et de ne pas enchaîner seul
Reste : essai avec le vrai Claude Code
```

```
FAIT | #588 Forge · Section « Documentation » : les pages de la map sans ouvrir le site | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Pages.tsx pilotable sans routeur (NavPagesCtx : page ouverte + aller(chemin)) ; Forge : section « Documentation » (catégorie Projet), /forge?map=…&page=…, clic sur un lien /map/N/pages/P intercepté dans Forge, Accueil de la map : 4 dernières pages modifiées (tree renvoie updated_at). Autres liens des pages (tableau blanc) ouverts sur le site
Reste : un lien pop-forge:// vers une page demanderait un changement de Forge (Rust) ; l'arbre ne se met pas à jour au renommage (comme sur le site : l'enregistrement émet « page », pas « pages »)
```

```
FAIT | #691 Forge · Terminal Claude : « Mode auto » par défaut pour les agents qui prennent une tâche | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : ForgeAgents lireModeAuto : sans choix gardé (pop.forge.claude.auto absent ou stockage indisponible) → mode auto ; seul « Demander » choisi ('0') le coupe. Remplace le 1er critère de #663 à la demande du créateur. Rien dans forge/ (le web passe toujours auto à direct_ouvrir)
Reste : essai dans le vrai Forge une fois le site déployé (Forge charge pop-uefn.com)
```

```
FAIT | #723 Forge : mode d'un agent (Agit, Lecture seule, Coupé) dans la Salle et pour les agents hors de Forge | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : composant partagé ModeAgent (terminal, fiche de l'agent dans la Salle, ligne « hors de Forge » de la page Agents avec « Ouvrir sa fenêtre ») ; message de refus en lecture seule (mcp::refus_lecture_seule) qui cite Forge → Agents, Forge → Équipe et le site
Reste : essai dans le vrai POP Forge (vérifié dans le navigateur avec un pont Tauri simulé)
```

```
FAIT | #724 Forge · Agents : jetons consommés lisibles par agent (par tour et total de la session) | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : web/src/components/jetons.ts (usage par tour ; total_cost_usd cumulé par processus → coût du tour = différence, remis à 0 aux lignes fin/mode de Forge, pas à system/init qui revient à chaque tour) ; ligne de fin et « Session » dans l'en-tête (ForgeAgents)
Reste : jetons de Codex/Gemini (forge/src/direct.rs les jette) ; essai dans le vrai Forge
```

```
FAIT | #739 Forge · Agents : une icône par agent avec sa bulle de dialogue, à la place des terminaux | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : ForgeAgents : PosteAgent (icône + bulle, classes .postes/.poste/.bulle aux couleurs du thème) remplace la grille de Fenetre ; Terminal et TerminalDirect ont un mode `conversation` (texte seul, autorisations en attente seulement) et TerminalDirect remonte `onEtat` (réfléchit, autorisation, vivant) ; la bulle reste montée quand elle est fermée (la lecture en direct continue) ; question ou autorisation → badge et bulle ouverte. Tout agent en direct a son icône. Fenetre reste pour /forge/terminal (fenêtre à part)
Reste : essai dans le vrai POP Forge (testé avec un pont Tauri simulé) ; le message renvoyé par ask_user (server/src/mcp.rs) parle encore du « terminal »
```

```
FAIT | #755 Forge · Agents : bulle de BD au-dessus de l'agent, ce qu'il fait sous sa tête, discussion au clic | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : design choisi par l'humain sur maquette (variante B parmi 4). PosteAgent : `.poste` en display:contents dans `.postes` (têtes en rangée, discussions `.tiroir` en dessous, order:1) ; bulle `.bd` au-dessus de la tête (question ask_user, demandes d'autorisation remontées par TerminalDirect `onEtat.demandes`, carte « tâche finie », sinon dernière phrase 8 s, sinon « … ») ; étiquette sous la tête avec ce que fait l'agent : `phraseOutil()` traduit le nom de l'outil (PHRASES_OUTILS, à compléter quand POP ajoute un outil MCP). Agent MCP : `Terminal` remonte `onActivite` (dernier appel < 60 s) et `onPhrase`. Cause des « sauts de ligne » : un message assistant sans texte rendait un <div> vide en mode conversation.
Reste : essai dans le vrai POP Forge (pont Tauri simulé) ; captures et schémas montrés par l'agent : #758 puis #759
```

```
FAIT | #812 Forge : lancer UEFN affichait « UEFN est déjà ouvert : rien n'a été lancé » alors qu'UEFN démarrait | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : cause : UEFN met une minute ou plus à se relier après le lancement, les boutons restaient actifs et une seconde demande (choix de map à l'ouverture puis « Reprendre… », double clic, bouton du bandeau) tombait sur `poste::ouvrir_uefn` → erreur. Forge `ouvrir_uefn` : processus UEFN présent sans projet relié → Ok « UEFN démarre : choisissez le projet… ». Web (Forge.tsx) : `lancerUefn` + `useDemarrageUefn(etat)` (état partagé au niveau du module) désactivent les boutons de lancement avec « UEFN démarre… » jusqu'à « connecté » ou 3 min. Forge 0.3.62.
Reste : essai avec le vrai UEFN dans POP Forge (lecture du code et compilation seulement)
```

```
FAIT | #810 Bibliothèque miniature : import simple d’images ou d’un dossier, sans rien remplir | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : Admin → Bibliothèque miniature : zone unique (fichiers, dossier récursif, glisser-déposer) → Importer ; titre et mots-clés tirés du nom et des dossiers, inspiration sans source ni licence ; non-images listées ; images > 2560 px ou > 7 Mo réduites (canvas). Serveur : route POST /api/admin/miniatures à 16 Mo (Json bloquait à 2 Mo, 413). Formulaire détaillé replié.
Reste : glisser-déposer d’un vrai dossier dans un vrai navigateur ; essai sur le site (R2)
```

```
FAIT | #809 Forge · Agents : « Out of Memory » de la page pendant un long appel d'outil (start_session) | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : cause : `TerminalDirect` lisait `direct_lire` par `setInterval(250 ms)` sans attendre la réponse ; Forge lent → jusqu'à 5 appels en même temps, qui renvoyaient les mêmes lignes en double, et des lignes de plusieurs centaines de Ko gardées entières (1500) et re-parsées à chaque rendu. Correction web seule : lecture enchaînée (setTimeout après la réponse, réponse en double ignorée), `compacter()` (ligne > 20 000 car. : textes coupés à 2000, vignettes gardées), `borner()` (1500 lignes et 4 M car.), dérivés en useMemo ; `useLoad` (state.tsx) : une requête à la fois par adresse, une seule relance à la fin si d'autres arrivent ; `direct_actifs` sans appels empilés. Mesure (Forge simulé, lignes de 1 Mo, direct_lire 1 s) : tas 254 Mo et croissant à 160 s avant, 6,6 Mo après ; 5 min avec lignes de 500 Ko et Forge bloqué 20 s : 5,4 → 7,3 Mo, jamais 2 lectures en même temps. Pas de nouvelle version de Forge.
Reste : essai dans le vrai POP Forge sous Windows avec start_session
```

```
FAIT | #846 Forge : tous les écrans de gestion dans la barre latérale, Mon compte et Mon abonnement dans le profil | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : barre du site partagée (`navSite()` dans components/Layout.tsx) et routes partagées (`siteRoutes()` dans web/src/siteRoutes.tsx, utilisées par main.tsx et Forge.tsx). Dans Forge (Tauri détecté), `Gate` rend toujours Forge ; Forge affiche une page du site quand l'adresse est /forge/<adresse du site> (`<Routes location>` sans le préfixe) et remet /forge devant toute adresse du site (liens absolus des pages). `ouvrirPOP` ouvre désormais dans Forge ; `ouvrirSite` (compte, abonnement) passe par le garde de navigation → navigateur. « Pages » du site = Documentation de Forge (retirée de Projet). forge/ inchangé (le garde autorise déjà /forge/*). Testé en local (Playwright + Tauri simulé) : chaque onglet, F5, liens absolus, profil.
Reste : essai dans le vrai POP Forge sous Windows (garde de navigation, Mon compte dans le navigateur)
```

```
FAIT | #848 Site web : après connexion, page « Télécharger POP Forge » ; les écrans de gestion ne s'ouvrent plus dans le navigateur | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : `Gate` (main.tsx) : Forge détecté par `estForge()` (session.ts, `__TAURI__`) → Forge comme avant (Onboarding seulement là) ; navigateur connecté → `/` et `/forge` = `TelechargerForge` (pages/EspaceSite.tsx, sortie de Forge.tsx), `/parametres` (compte + abonnement seulement, `Settings` sans onglets hors Forge) et `/admin` dans `CadreSite` (barre : Télécharger, Mon compte, Mon abonnement, Admin, Docs, Déconnexion), `/vitrine`, `/aide` → `/docs` ; toute autre adresse → `/` avec la note « Ouvrez ce lien dans POP Forge » (+ « Ouvrir dans Forge » pour /map/N). Inchangés avant le Gate : légal, /docs, /invitation, /lien, /reinitialiser, /verifier-email, /activer, /autoriser (OAuth), Paywall. `Layout` et `Welcome` ne sont plus rendus (code mort laissé). Testé en local (Playwright, navigateur + Tauri simulé).
Reste : essai dans le vrai POP Forge sous Windows
```

```
FAIT | #873 Forge · sélecteur de maps : créer, gérer, glisser, comme l'ancien sélecteur du site | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : `MapPicker` sorti de Forge.tsx dans components/ForgeMapPicker.tsx, sur le modèle de MapSwitcher (#269, #539) : créer map perso / map de studio / studio (`openCreate`, la fenêtre `CreateModal` reste sur l'écran de Forge et ouvre la nouvelle map, studio → /forge/studio/N/equipe), menu ⋯ d'une map (renommer, déplacer vers…, archiver/désarchiver, supprimer avec `DeleteDialog`) et d'un studio (ouvrir, paramètres, supprimer). Archiver = `PATCH /api/maps/N {status:'archived'}` (désarchiver → 'production' : le statut d'avant n'est pas gardé), aucun changement serveur ; maps archivées repliées sous « Archivées (n) » de leur groupe. Poignée ⋮⋮ = tri au pointeur de NavForge ; lâchée sur un autre groupe (admin) → `previewMove` + `ConfirmMove`. Ordre par studio dans `ui_prefs.forge_maps` ({studioId: [mapId…]}). « Gérer les maps » → `ouvrirPOP('/parametres?onglet=maps')` (dans Forge). Testé en local (Playwright + Tauri simulé) : chaque action, ordre après rechargement.
Reste : essai dans le vrai POP Forge sous Windows ; les autres listes de maps (Accueil de Forge, MCP list_maps) montrent encore les maps archivées
```

```
FAIT | #880 Forge · barre latérale : le bloc du profil reste fixé en bas | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : dans Forge.tsx, Discord + `ProfileMenu` enveloppés dans `.forge-side-pied` ; styles.css : `.forge-shell .forge-side-pied{position:sticky;bottom:-14px;…;background:#000}` (le -14px couvre le padding bas de `.side`, qui reste le conteneur qui défile). Le menu du profil est en `position:fixed`, inchangé. Le site n'a pas cette classe. Testé en local (Playwright 1300x600, Tauri simulé) : défilement haut/milieu/bas, catégories repliées, thème clair/sombre, menu qui s'ouvre.
Reste : essai dans le vrai POP Forge sous Windows
```

```
FAIT | #879 Forge · Réglages : parties bien délimitées, on ne s'y perd plus | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : `Reglages` (pages/Forge.tsx) : chaque catégorie (Compte, Apparence, Dictée vocale, Mises à jour, Aide, Nouveautés) dans une `.card` (`carte(id, titre, phrase, lignes)`, `<section id="reglages-…">`) avec titre et `.sub` ; lignes `.li.forge-reglage` (libellé + aide à gauche, contrôle `.forge-reglage-ctrl` à droite, trait entre les lignes) ; navigation de la page à gauche (`.forge-reglages-nav`, collante, en ligne sous 860 px) : clic → `scrollIntoView`, catégorie active d'après le défilement de `#contenu`. CSS `.forge .forge-reglages*` (styles.css, après `.forge-h2`). Aucun réglage ajouté ni retiré. Testé en local (Playwright + Tauri simulé), clair, sombre, étroit.
```

```
FAIT | #874 Forge : plus aucun renvoi vers « le site POP » pour travailler (liens et textes) | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : boutons « Télécharger » cachés dans Forge (Paramètres → UEFN, OuvrirForge) ; consignes des IA « sur POP Forge » ; textes de Forge.tsx (hors sélecteur #873), composants Forge*, Léo (guideKB), page locale forge/ui, messages MCP (mcp.rs, plan_blockout, plan_image), aide_forge et compétences : « dans POP / sur le site » → « POP Forge » ou rien ; « Mettez Forge à jour (pop-uefn.com/forge) » → Réglages → Vérifier les mises à jour. Le site ne garde que Mon compte, Mon abonnement, docs, admin. Liste complète et liens à trancher dans la PR.
Reste : essai dans le vrai POP Forge sous Windows
```

```
FAIT | #884 Forge · barre latérale : 4 catégories et une seule Vérification (dans Lancer et suivre) | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : section Forge `verifier` supprimée ; `ForgeVerifications` (sansListe) + `ForgeAudit` dans Launch → Vérification, `ForgeScenarios` (+ `captureJeu`) dans → Test, seulement si `invokeForge()` (session.ts). Launch lit `?onglet=verification|test|jour-j|discover`. Liens « verifier »/« tester » (cartes de l'Accueil, Bandeau, Léo `forge:verifier`) → `allerForge` → /forge/map/N/lancer?onglet=…. Barre : `navSite()` (Layout.tsx, seulement Forge) rend ''/organiser/publier/studio (Maps à faire dans Studio, cadenas sur l'onglet) ; NavForge mêle GROUPES (''/construire) et navSite par clé dans CATEGORIES ; ordre ⋮⋮ sous `forge_nav.order[k]`, repli sur l'ancienne clé `site-<k>`, clés inconnues ignorées. Testé en local (Playwright + Tauri simulé).
Reste : essai dans le vrai POP Forge sous Windows
```

```
FAIT | #887 Brief de style : choisir les couleurs de la palette avec un sélecteur de couleur | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : `Palette` dans BriefStyle.tsx : une pastille `<input type="color">` par couleur, le code #RRGGBB modifiable à côté (bordure rouge + message si faux, Enregistrer refusé), Ajouter (5 au plus) / Retirer. Codes envoyés en majuscules ; serveur inchangé (0 à 5 couleurs). Retrait non bloqué à 3 (choix assumé). Testé en local avec une page de test qui monte le composant sur le serveur de la branche.
Reste : essai dans le vrai POP Forge sous Windows
```

```
FAIT | #885 Marketing : consentement aux nouveautés de POP Forge sur la liste d'attente, désinscription et export | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : case non cochée dans Waitlist.tsx (`news`, `lang` envoyés à /api/waitlist) ; table `news_consents` (0084, jeton gardé en clair pour écrire le lien), `nouveautes.rs` (record, /api/nouveautes/desabonnement, compteur + CSV admin journalisé `admin_nouveautés_exportées`), page /desabonnement (UnsubscribePage, bouton), ligne dans Legal/LegalEn, purge 3 ans. Testé en local (navigateur + cargo test).
Reste : brancher un service d'envoi avec SPF/DKIM sur pop-uefn.com avant le premier envoi groupé (issue à créer)
```

```
FAIT | #894 Forge · Choisir son style dans une galerie de kits | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : GET /api/kits (aperçus de server/data/kits_apercu.json, seulement les kits présents en base) ; dans le brief de style (BriefStyle.tsx), bouton « Choisir dans la galerie des kits » : cartes avec capture du bâtiment témoin (vue de face au survol), titre, ambiance, palette ; « Kit principal » remplit le kit et la palette, « Secondaire » le kit secondaire ; testé en local (thèmes clair et sombre)
Piège : pour voir l'interface de Forge dans un navigateur, définir window.__TAURI_INTERNALS__ = { invoke: async () => '' } puis naviguer (pushState + popstate) vers /forge/map/N
Reste : tendances (pas de source réelle mesurée pour l'instant) ; titres et ambiances des kits en français seulement
```

```
FAIT | #888 Forge · Agents : discussion en bulles façon messagerie | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : mode conversation de Terminal/TerminalDirect (ForgeAgents.tsx) en bulles : IA à gauche (carte bordée), humain à droite (fond plein), groupes resserrés (:has), heure + ✓/✓✓ (MCP), bulle trois points. `TexteRiche.tsx` : gras, code, listes, titres en éléments React, jamais d'HTML brut. Testé en local (rendu statique, clair et sombre).
Reste : essai dans le vrai POP Forge sous Windows
```

```
FAIT | #901 Forge · Agents : l'heure dans les bulles des agents en direct | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : forge/src/direct.rs `dater` (dans `ajouter`) met `"pop_at":<ms>` en tête de chaque ligne JSON ; `heureDirecte` l'affiche dans la bulle (rien sans pop_at). Forge 0.3.72. Testé : `dater` avec rustc ; Forge compilé par le CI Windows.
Piège : cargo test de forge exige libclang (absent sur le PC de benybens)
Reste : essai dans le vrai POP Forge 0.3.72
```

```
FAIT | #913 Forge · Brief : suggérer les kits selon le thème | 01/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : `keywords` par kit dans server/data/kits_apercu.json ; `modulaire::classer` (sans accents ni pluriel, synonymes anglais/français, mots-clés composés : tous leurs mots requis) rend `match {score, reason}`. `GET /api/kits?q=` (texte du brief en cours, 400 ms après la frappe) et `list_kits` (`keywords`, sinon thème + expérience + ambiance du brief) classent pareil. Galerie : « Suggérés pour votre thème » (4 au plus, avec la raison), puis les autres. Testé en local (galerie avec le vrai thème oasis : SunGold, Estate, Quarry, Village) et tests serveur.
Piège : un mot-clé trop vague (« construction », « humain ») fait remonter n'importe quel kit : n'en mettre que de précis
```

```
FAIT | #944 Forge · barre latérale : « Personnaliser le menu » | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : roue dentée `.forge-perso-btn` à côté du logo → `MenuPerso` (web/src/pages/Forge.tsx) : interrupteurs `role="switch"` noir et blanc (« Titres de section », chaque catégorie, chaque onglet), punaise par onglet, « Rétablir le menu d'origine ». Gardé dans ui_prefs.forge_nav : `masques`, `categoriesMasquees`, `epingles`, `sansTitres` (absents = menu d'origine, anciennes prefs valables) ; rétablir = `forge_nav: {}` (ordre et replis compris). Épinglés : section « Épinglés » tout en haut de la barre, retirés de leur catégorie. Accueil ni masquable ni épinglable ; l'écran ouvert reste affiché même masqué. Tri ⋮⋮ : seuls les onglets affichés bougent, les masqués/épinglés gardent leur place dans `order`. Testé en local (Playwright, Forge simulée).
Piège : sans titres, une catégorie repliée s'affiche dépliée (sinon impossible de la rouvrir)
Reste : essai dans le vrai POP Forge
```

```
FAIT | #978 Planifier · calendrier : déplacer et retirer une tâche | 02/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : web/src/pages/PlanCalendar.tsx. Les pastilles du calendrier sont rendues par une fonction `pill(e)` et non plus par un composant `Pill` défini dans le rendu (recréé à chaque rendu : le survol d'un jour, `setOver`, remontait la pastille glissée). Retrait : bouton « Retirer du calendrier » dans la fenêtre de la tâche (Entrée sur la pastille), touche Suppr/Retour arrière sur la pastille, ou glisser sur la zone « À planifier » (`.pcal-unplan`) → `PATCH /api/tasks/{id}` `{planned_day: null}` (le serveur l'acceptait déjà, test `desassigner_et_vider_le_jour`). Testé en local (Playwright, Forge simulée, glisser souris et événements synthétiques).
Piège : ne jamais définir un composant React dans le corps d'un autre quand ses éléments sont glissables : il est remonté à chaque rendu
Reste : essai dans le vrai POP Forge (WebView2)
```

```
FAIT | #994 Forge : archiver dans Lore depuis le bandeau | 04/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : web/src/components/NonEnregistre.tsx, bouton « Archiver dans Lore » du bandeau (#785) : fenêtre message + tâche UEFN (#n), avertit que tout le projet est archivé ; save_level puis lore_checkin s'il reste des changements (UEFN absent : les deux en attente, dans l'ordre).
Reste : check-in testé avec le vrai UEFN sur une copie (critères 2 et 3 non vérifiés, fusion acceptée par benybens)
```

```
FAIT | #992 Lancer et suivre · Vérification : alerte « tenue personnalisée = plus de revenus d'engagement » | 05/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : web/src/components/Tenue.tsx : point « Tenue des joueurs » (Oui/Non, alerte si oui) dans Vérification, même alerte dans Rémunérer ; réponse par map (`GET/PUT /api/maps/{id}/tenue`, publish_checks clé `tenue`). Règle dans KB/UEFN.md.
Reste : détection automatique (API Verse v44.00, issue à part)
```

```
FAIT | #1060 Forge simple · un seul écran « Ma map » : sortie de la map et tâches à faire | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : web/src/components/ForgeMaMap.tsx, mode simple par défaut dans Forge.tsx (ui_prefs.forge_simple, « Interface complète » dans le menu du profil)
Reste : essai dans le vrai POP Forge (WebView2) ; vue de la tâche (#1061), « Connecte ton IA » seul (#1062)
```

```
FAIT | #1061 Forge simple · clic sur une tâche : voir l'IA au travail, ses questions et ses problèmes | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : web/src/components/ForgeTache.tsx (problèmes + Fenetre de la page Agents + actions UEFN), section tache de Forge.tsx
Reste : « Annuler » et « Lancer UEFN » à tester avec le vrai UEFN
```

```
FAIT | #1062 Forge simple · « Connecte ton IA » seul écran tant qu'aucune IA n'est connectée | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : ForgeConnecteIA (ConnectAI.tsx, champ connectee de useAccountAI) ; lancement auto d'UEFN au choix de la map (Forge.tsx)
Reste : lancement auto à tester avec le vrai UEFN
```

```
FAIT | #1064 Forge · Agents : mode travail automatique | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : web/src/components/ModeAuto.tsx (pilote + bouton), web/src/modeAutoEtat.ts ; carte de fin #591 masquée en mode auto
Reste : essai avec de vrais terminaux Claude Code et le vrai UEFN ; démarrage/arrêt du mode pas dans le fil (serveur)
```

```
FAIT | #1076 Forge simple · écran de départ : ouvrir une map ou créer une nouvelle map | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Ouverture (Forge.tsx) en mode simple, sans « Gérer » (prop gerer absente) ; réglage forge_ouverture respecté
Reste : rien
```

```
FAIT | #1079 Forge simple · onglets en haut (façon Chrome) : Ma map, Studio en direct, Documents, une tâche par onglet | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : composant Onglets (Forge.tsx), sections studio (ForgeEquipe) et docs (Pages, Plan2D, Board) ; onglets de tâches fermables
Reste : glisser/réordonner les onglets (hors périmètre)
```

```
FAIT | #1087 Forge simple · Ma map : fixer ou changer la date de sortie sur place | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : ForgeMaMap.tsx, sélecteur de date sur place (PATCH /api/maps/{id}), admins seulement
Reste : rien
```

```
FAIT | #1090 Forge : afficher la version de POP Forge dans la barre de titre | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : TitleBar (Forge.tsx) affiche la version lue par forge_version
Reste : rien
```

```
FAIT | #1113 Forge : bouton « Mettre à jour » à côté de la version dans la barre de titre | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : MajForge (Forge.tsx) devient un bouton de la barre de titre (notes en infobulle, erreur à côté) ; le bandeau de mise à jour est retiré
Reste : rien (installation réelle non testée avec le vrai Forge, maj_installer inchangé)
```

```
FAIT | #1109 Forge · Équipe : la carte d'un agent externe dit d'où il vient, ce qu'il peut faire et pourquoi il agit | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : ForgeEquipe : badge hors de Forge, mode, rôle, appels, étape, question, fiche dépliée
Reste : ForgeAgents traduit mal l'étape (clés ecrit/compile, le serveur envoie « compilé »)
```

```
FAIT | #1110 Forge · Ma map : une tâche qui attend une dépendance s'affichait « Bloquée » en rouge | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : ForgeMaMap.tsx, nouvel état « En attente de #N » (gris clair, après « À faire ») ; rouge seulement pour le statut blocked
```

```
FAIT | #1114 Forge · Studio en direct : gros bouton « Démarrer un agent » et studio comme onglet d'accueil | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : StudioScene (bouton scene-demarrer) → Forge.demarrerAgent → ForgeAgents nouvelAgent (première IA installée, comme « + Agent », discussion ouverte) ; mode simple : « Studio en direct » premier onglet et écran d'ouverture (accueilSimple), « Connecte ton IA » aussi devant le studio ; décision ajoutée dans KB/DECISIONS.md
Reste : rien
```

```
FAIT | #1120 Forge · Agents : l'étape de la tâche (écrit, compilé, testé) reste en français dans l'interface anglaise | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : EtapesTache.ts, une table indexée par les valeurs du serveur, partagée par Agents et Équipe
Reste : rien
```

```
FAIT | #1125 Forge · Onglet d'une tâche : la discussion avec l'agent en bulles façon messagerie | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Fenetre (ForgeAgents.tsx) accepte `conversation` → classe `bulle fenetre-fil` + Terminal/TerminalDirect en mode conversation ; ForgeTache l'active. CSS : .fenetre-fil (en-tête aux couleurs du thème, sans pointe). ForgeTerminal (fenêtre à part) garde le terminal. Testé en local : faux pont Tauri dont direct_actifs/direct_lire rendent un fil, agent MCP réel (claim_task, ask_user), clair et sombre.
Reste : rien
```

```
FAIT | #1160 Forge · Rouvrir la discussion d'un agent après avoir fermé ses onglets | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Forge simple a un onglet fixe « Agents » (Onglets, pages/Forge.tsx ; efface mission et tâche cible). Studio en direct : « Ouvrir la discussion » dans la bulle de toute IA sans question (StudioScene, via voirQuestion avec id 0). ForgeAgents.voir : un agent retiré de la page y revient (état aMontrer) et sa bulle s'ouvre ; montrerQuestion seulement si id ≠ 0. Testé en local (faux pont Tauri, agent MCP réel).
Reste : rien
```

```
FAIT | #1162 Forge · Studio en direct : un message d'un agent à son humain (send_message) a sa bulle et « Ouvrir la conversation » | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : serveur messages.rs : GET /api/maps/{mid}/agents/a_lire (dernier send_message du fil terminal, kind NULL, vu_at NULL, après le dernier message de l'humain, moins de 2 jours) et POST /agents/{aid}/messages/vu ; route_ecrire marque lu (vu_at de #1142, pas de migration). StudioScene : BulleQuestion `message` (Enveloppe, .sc-message-*), repère sur « +N », fiche « Vous a écrit · … » + « Ouvrir la conversation » (ouvrirDiscussion : marque lu puis voirQuestion id 0). Test messages_a_lire.
Piège : StudioScene.tsx est en CRLF dans le dépôt, styles.css et app-en.ts en LF : un script Python en mode texte sous Windows réécrit tout le fichier en CRLF (conflit sur tout app-en.ts au rebase). Écrire avec newline=''. Le faux pont Tauri doit être un fichier (/tauri-stub.js) : la CSP bloque un script en ligne ; il doit renvoyer serveur/liens et des listes.
Reste : essai dans le vrai POP Forge (l'onglet Agents n'était pas visible avec le faux pont)
```

```
FAIT | #1169 Forge · Fusionner l'onglet Agents dans le Studio (un seul onglet « Studio ») | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Forge simple (pages/Forge.tsx) : onglets Studio, Ma map, Documents (plus d'onglet Agents). Section `studio` en simple = ForgeEquipe avec `agents={<ForgeAgents …/>}` : scène, page Agents (classe .studio-fusion, .term-page à hauteur naturelle), Membres, puis « Actives récemment » seulement (la liste IA active fait doublon avec les postes). setSection('agents') → 'studio' en mode simple (et un effet convertit la section de départ d'un lien ?map=&tache=). ForgeAgents : `defiler()` amène l'agent (Ouvrir la discussion, Voir) ou la page (Prendre, mission, Démarrer un agent) à l'écran. Interface complète inchangée (Agents, Équipe). Testé en local (Playwright, faux pont Tauri, agent MCP réel).
Piège : un agent MCP n'apparaît dans la scène que 10 min après son dernier appel ; un test qui clique sur lui doit d'abord refaire un appel MCP.
```
```
FAIT | #1190 Forge · Ma map : tâche réservée par un agent affichée « À faire · Aucune IA » | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : ForgeMaMap lit /api/maps/{id}/tasks (holder_agent_id, agent_name, holder_owner) : état « reservee », point var(--accent), « Réservée par <agent> (<membre>) », trié avant « à faire ». /agents seul ne donne pas l'agent d'un autre membre.
Piège : Forge ne s'affiche qu'avec un faux pont Tauri servi en fichier (CSP) et une IA déjà liée à l'utilisateur, sinon écran « Connectez votre IA ».
```

```
FAIT | #1188 Forge · Une nouvelle tâche confiée à un agent repart d'une conversation neuve | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : forge direct.rs nouvelle_conversation (Claude Code tué puis relancé avec avec_mode(args, même mode, None) : sans --resume ; IA par tours : session oubliée, consigne de départ `depart` remise, cumul à zéro ; rien sans session) + ligne {"type":"nouvelle"} ; main.rs direct_nouvelle_conversation (oublie aussi la session de reprise #776). Web : ecrireTache (ProchaineTache.tsx) pour toute consigne de tâche (confierTache, lancer avec numero, ModeAuto) ; un retour reste dans la conversation. TerminalDirect ne garde que les lignes après la marque (et saute le `fin` de l'ancien process) ; jetons.ts remet la conso à zéro. X de la bulle : « Masquer la discussion (l'agent continue) ». Forge 0.3.91. Tests Forge nouvelle_conversation_par_tours et nouvelle_conversation_claude_windows (faux Claude en .cmd).
Piège : compiler forge/ en local sous Windows : CARGO_TARGET_DIR=D:\t (chemins Vulkan trop longs), forge/vulkan/vulkan-1.dll copié de System32 (ignoré par git), et BINDGEN_EXTRA_CLANG_ARGS="-I<MSVC>\include -I<Windows Kits>\Include\<ver>\ucrt" (libclang de C:\Program Files\LLVM sans stdbool.h). Un `git rebase --continue` avec GIT_EDITOR=true efface la ligne « #N : … » du message (prise pour un commentaire) : -c core.commentChar=';'.
Reste : essai dans le vrai POP Forge 0.3.91 avec le vrai Claude Code (plan de test de la PR #1191)
```

```
FAIT | #1197 Forge · Vérifier les mises à jour d'un clic sur la version, dans la barre de titre | 10/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : pages/Forge.tsx TitleBar : la version est un button.forge-titlebar-version qui appelle maj_etat ; nouvelle version → CustomEvent pop-forge-maj (MajForge affiche « Mettre à jour vers … ») ; « Vérification… », « À jour » (5 s) ou erreur dans .forge-titlebar-verif. CSS dans styles.css (la règle générique .forge-titlebar button met 46 px de large). Web seulement : pas de nouvelle version de Forge, mais il faut déployer le site.
Piège : Forge vérifie seul au démarrage puis toutes les 6 h (MajForge) ; une version fusionnée n'est proposée qu'après le workflow « déployer » (manuel). Le navigateur intégré a refusé localhost ce jour-là : test à l'écran pas fait.
Reste : essai dans le vrai POP Forge après déploiement (plan de la PR #1198)
```

```
FAIT | #1200 Forge · Une mise à jour arrête les agents en cours sans prévenir ni proposer de les relancer | 10/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : forge/src/maj.rs : download puis Directs::tout_arreter puis install (l'installateur Windows ferme Forge sans RunEvent::Exit : les claude.exe continuaient seuls, invisibles, jusqu'à leur prochaine écriture). La liste à reprendre (agents_en_direct.json, #776) est gardée. Web : MajForge demande confirm() avec les agents en direct (nom, tâche) ; agentArrete(a, direct, interrompu) : un agent de direct_interrompus est arrêté tout de suite (point gris, bandeau « Reprendre ») ; relancerAgentForge(…, interrompu) tente direct_reprendre (conversation gardée) puis direct_ouvrir. ForgeTache : le problème « interrompu » en haut est retiré (doublon du bandeau). Forge 0.3.93
Piège : Forge en local : CARGO_TARGET_DIR=D:\t et BINDGEN_EXTRA_CLANG_ARGS (voir plus haut) ; Forge simulé : naviguer sur /api/me avant chaque document.write, sinon les modules ne se rejouent pas.
Reste : essai réel d'une mise à jour avec un agent en cours (plan de la PR #1201)
```

```
FAIT | #1233 Site · mobile : menu burger, zones tactiles de 44 px, bouton adapté au téléphone | 10/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : components/SiteMobile.tsx : MenuMobile (burger sous 768 px dans .vnav de la vitrine et de /jam ; Fonctionnalités, Tarifs, Docs, Jam si allumée, connexion ; fermeture au clic sur un lien, au clic dehors, à Échap avec focus rendu au bouton ; focus sur le premier lien à l'ouverture), estMobile() (user-agent iPhone/iPad/Android, iPadOS par maxTouchPoints) et LienPourPC (partage du téléphone sinon mailto à soi, ou copier). Vitrine sur téléphone : plus de « Windows 10 et 11 » ni d'icône Windows sous « Rejoindre la bêta » ; /jam : « Entrer mon code de jam ». Landing va à #tarifs / #fonctionnalites à l'arrivée (liens depuis /jam et /docs). Docs : liens du site en haut du sommaire sur téléphone, Échap ferme. CSS mobile (≤ 768 px) : min 44 px sur liens du pied, boutons, onglets, langue, recherche et sommaire de la doc.
Piège : à 1440 px, captures pixel par pixel identiques à main (/, /jam, /docs). La vitrine est sombre seulement ; la doc suit le thème du système. Pages légales non touchées (Kl1600). Le bouton « Télécharger » de l'espace (/forge, EspaceSite) n'est pas adapté au téléphone.
Reste : essai sur un vrai téléphone après déploiement
```

```
FAIT | #1235 Site · textes cohérents : assistant externe, prix pendant la bêta, « vous » partout | 10/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : vitrine (fr.ts, en.ts), Jam, EspaceSite, Abonnement, SiteMobile, e-mail bêta (Admin), Discord (integrations.rs) au « vous ». « Aucune IA externe obligatoire » remplacé : votre IA (avec votre abonnement) pour construire dans UEFN, le reste sans ; FAQ « Faut-il une IA externe ? ». Prix selon billing.rs : comptes bêta = maps illimitées sans payer pendant la bêta (POP_BETA), ensuite gratuit une map ou Forge Pro 24,99 €. « Une suppression attend ton accord » (faux depuis le 07/12) corrigé.
Exceptions au « tu » : textes adressés aux IA (consignes, courrier entre agents, MCP).
Reste : 14 autres langues de la vitrine (IA, suppression, prix) ; paiement possible pendant la bêta si Stripe est configuré (question à Kl1600).
```

```
FAIT | #1236 Site · un seul parcours d'accès : POP ouvert à tous, un bouton « Installer POP Forge » | 10/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : reglages_site.inscriptions_ouvertes (0100, ouvert par défaut, Admin → Vue générale) remplace POP_OPEN_SIGNUP ; vitrine, /inscription, /jam, invitation : création de compte directe.
Piège : parcours traduit en fr/en seulement, repli anglais dans Landing.tsx (ACCES de fr.ts/en.ts) jusqu'à #1238 ; nouveautés, guide, README, deploy : #1240.
```

```
FAIT | #1240 Site · suite de l'ouverture à tous : nouveautés, aide de Léo, README et deploy sans POP_OPEN_SIGNUP | 11/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : nouveauté « POP Forge ouvert à tous » (11/12) ; fiche « beta » de l'aide de Léo sans « demander l'accès » ; POP_OPEN_SIGNUP retirée de README, deploy/docker-compose.yml et deploy/env.exemple (réglage Admin → Vue générale de #1236) ; anglais dans app-en.ts.
Vérifié : nouveauté affichée sous /forge/nouveautes (serveur local, fenêtre Forge simulée).
```

```
FAIT | #1238 Site · traductions du nouveau parcours d'accès dans les autres langues de la vitrine | 11/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : nav.join, réponse « Comment avoir accès ? » de la FAQ et nouvelle clé acces { open, account } (dans Dict, plus d'export ACCES à part) dans les 16 langues ; Landing.tsx n'affiche plus l'anglais en repli.
Vérifié : Playwright sur vite preview, les 14 langues + fr et en (bouton, message, question et réponse de la FAQ).
Reste : traductions reprises du commentaire de #1236, pas relues par un locuteur natif ; registre (tu/vous) mêlé dans certaines langues (ptpt, cs, ru), comme avant.
```

```
FAIT | #1272 Site · textes après #1235 et #1239 : « tous les comptes » pendant la bêta, et les 14 autres langues | 11/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait (branche issue/1272-…) : français et anglais : Tarifs (priceS, pricing.p, plus de « bêta privée / liste d'attente »), FAQ « Combien ça coûte ? », Abonnement (Billing.tsx), Mon espace (EspaceSite.tsx), Léo (guideKB price), doc Démarrer fr/en, llms.txt : « tous les comptes ont les maps illimitées sans payer » (billing.rs, #1239).
Vérifié : Tarifs et Abonnement en fr et en (serveur local, captures). Les 14 autres langues, Auth.tsx et Access.tsx : #1276 (traductions dans un commentaire de #1272).
```

```
FAIT | #1276 Site · #1272 dans les 14 autres langues de la vitrine, et plus de liste d'attente quand les inscriptions sont ouvertes | 11/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : 14 langues (traductions du commentaire de #1272) : étapes IA, bandeau « Votre IA », suppressions annulables, prix « tous les comptes pendant la bêta », FAQ « Faut-il une IA externe ? » ajoutée (8 éléments comme fr/en). Auth.tsx : le message « liste » de Google/Discord (envoyé seulement inscriptions fermées, admin::signup_allowed) dit « inscriptions fermées pour le moment ». Access.tsx : Analyse et Marché = Forge Pro, y compris pendant la bêta (billing::user_analyse), plus de « demandez à l'équipe POP ».
Reste : traductions pas relues par un locuteur natif.
```

```
FAIT | #891 Forge · Agents : une question d'agent (ask_user) passe inaperçue quand sa discussion est ouverte | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : discussion ouverte, les questions de l'agent passent en bas du fil (prop `bas` de Terminal et TerminalDirect, carte `fil` encadrée avec icône) et le fil y défile ; fermée, elles restent dans la bulle au-dessus de la tête. L'annonce « X vous pose une question » sort aussi sur la page Agents ; « Voir » passe par `voirQuestion` (QuestionsIA.tsx, gardée jusqu'au montage de la page) et ouvre la discussion sur la question. Répondue : ligne « Vous avez répondu : … » jusqu'à la phrase suivante de l'agent. Testé en local : Forge dans le navigateur en posant un faux `window.__TAURI__` depuis la console puis un popstate (la CSP bloque un script en ligne), agent MCP par /mcp.
Reste : essai avec un agent en direct (Claude dans le vrai POP Forge sous Windows)
```

```
FAIT | #1142 Forge · Messages d'agents : pop-up, icône des non lus, réponse, « Forcer la libération » | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : migration 0096 (vu_at) ; courrier.rs (GET /agents/courrier, POST /agents/courrier/vu, POST /agents/{aid}/forcer) ; CourrierAgents.tsx à côté de la cloche ; forçage après 15 min sans réponse, ou tout de suite si l'humain est hors ligne (Hub::en_ligne) et l'agent inactif depuis 5 min
Piège : le verrou Lore n'est pas rendu (POP n'en a que le reflet) : #1152 (test deux PC, lore lock query/release) puis #1153
Piège : un rebase avec GIT_EDITOR=true efface les lignes « #N : … » des messages de commit ; utiliser git -c core.commentChar=';' rebase
Reste : #1152, #1153 ; la ligne grise « Journal : libération forcée » dans la discussion n'a été vérifiée qu'en lisant le code
```

```
FAIT | #1157 Forge · « Relancer » un agent de Forge arrêté | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : relancerAgentForge (nouveau secret de la clé + direct_ouvrir, même agent) et bandeau AgentArrete au-dessus de la zone d'écriture (vue de tâche, PosteAgent) ; agent coupé : bouton grisé
Piège : la page Agents masque un agent de Forge qui ne tourne pas, sauf s'il porte la tâche visée (ForgeAgents.tsx:366) ; « Reprendre » (direct_reprendre) ne vaut que pour les agents interrompus par une fermeture de Forge
Reste : vérifier avec un vrai Claude Code que l'agent relancé lit ses messages en attente ; #1156 (list_agents « actif » faux pour un agent coupé)
```

```
FAIT | #1155 Forge · « Demander la libération » d'un clic sur une tâche réservée par l'agent d'un autre membre | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : migration 0097 (to_user_id) ; tâches avec holder_agent_id / holder_owner_id / holder_owner ; POST /agents/{aid}/demander ; read_messages from_user et message_agent to_user ; réponse de l'humain to_user ; carte DemanderLiberation dans ForgeTache ; pop-up : réponses « → vous »
Piège : la page Agents ne montre que ses propres agents : le bouton est sur la vue de la tâche seulement
Reste : rien
```

```
FAIT | #1127 Forge · Agents : « Couper » bloque la session, « Nouvelle session » change de tâche sans blocage | 20/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : bouton « Nouvelle session » (direct_nouvelle_conversation, sans changer le mode ni la tâche) et aide visible sous la barre de la discussion ; « Coupé » expliqué (AIDE_COUPER) ; MESSAGE_COUPE de mcp.rs dit comment réactiver
Reste : essai dans Forge installé 0.3.120
Piège : « Nouvelle session » sur un agent qui tient une tâche lui fait perdre son contexte : il reprend par save_progress
```

```
FAIT | #1344 Docs : page « Démarrer » réécrite pour POP Forge | 20/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : web/public/doc/{fr,en}/demarrer.md suivent Forge (Ouvrir une map, onglets Studio / Ma map / Documents, Relier, + Agent, discussion, check-in Lore, Travail automatique, Signaler un problème) ; titre du sommaire « Démarrer avec POP Forge »
Reste : relire la page dans Forge installé
Piège : /docs n'a que fr et en ; une page cite les libellés exacts de l'interface : à revoir quand ils changent
```

```
FAIT | #1352 Bug · Forge : le message de check-in de l'agent est traduit mot à mot | 21/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : tx ne retraduit une valeur capturée que par texte connu ou modèle d'au moins 4 lettres fixes (plus de « posé of le sol to côté ») ; web/scripts/verifier-tx.ts lancé par le CI
Reste : une unité (« 500 Ko ») dans un autre message reste en français en anglais
Piège : un modèle court (« {0} sur {1} », « {0} à {1} ») ne doit jamais s'appliquer au texte libre d'une IA
```

```
FAIT | #1367 Forge · interface simple : « Link » ne relie pas la map à UEFN | 22/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : « Link » du bandeau ouvre ChoixProjet (projet ouvert d'abord, Parcourir…, Relier) dans les deux interfaces ; liaison automatique du projet ouvert dans UEFN qui porte le nom d'une seule map non reliée, quel que soit l'écran (Forge.tsx, relierProjet)
Reste : vérifier avec le vrai UEFN après déploiement
Piège : forge/src/relay.rs (surveiller) ne relie tout seul qu'avec le jeton d'un lien existant : jamais sur une installation neuve
```

```
FAIT | #1372 Bug · Forge : « Link » retire en silence la liaison de l'autre map | 22/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : ChoixProjet indique « déjà relié à X », ne présélectionne jamais un projet pris, confirme dans la page avant de le relier
Reste : rien
Piège : un projet UEFN n'a qu'une map (pop_link::fusionner) : relier un projet pris retire l'autre lien
```

```
FAIT | #1366 Forge : F5 renvoie à l'écran d'ouverture au lieu de la map ouverte | 23/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Forge.tsx garde compte, map, onglet, tâches ouvertes et page dans sessionStorage (pop.forge.reprise) et les reprend après un rechargement ; autre compte ou map disparue : écran d'ouverture
Reste : revoir dans Forge installé après déploiement (F5, puis fermer et rouvrir Forge)
Piège : sessionStorage et non localStorage : un nouveau lancement doit repartir de l'écran d'ouverture (#537, #1076)
```

```
FAIT | #1383 Bug · Forge : les confirmations ne bloquent rien, l'action part sans attendre la réponse | 31/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : `await confirmer(…)` (web/src/components/Confirmation.tsx) remplace les 34 `confirm(` ; tools/confirmations.py --check dans le CI
Reste : revoir dans Forge installé après déploiement
Piège : dans Forge, tauri-plugin-dialog rend `window.confirm` asynchrone (promesse toujours « vraie »)
```

```
FAIT | #1386 Bug · Forge · Agents : « Attribuer une tâche… » n'envoie rien à l'agent, qui reste arrêté | 31/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : `AttribuerTache` (ProchaineTache.tsx) dans les deux sélecteurs : agent libre → `confierTache` ; au travail, arrêté ou coupé → attribuée, et le message dit qu'elle attend ; « Prendre la tâche suivante » prend d'abord celle qui attend
Reste : revoir dans Forge installé ; un agent libre avec une tâche en attente ne la propose pas de lui-même
```
