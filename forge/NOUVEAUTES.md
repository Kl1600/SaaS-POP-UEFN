# Nouveautés de POP Forge

Une entrée par version de `forge/tauri.conf.json` (#437) : `## version · date`, puis 1 à 5 lignes en français.
Le workflow « relais Windows » en tire les notes de la mise à jour ; le CI refuse une version sans entrée.

## 0.3.133 · 31/12/2026
- Un agent repris après une fermeture de Forge le dit dans sa discussion : il se souvient des échanges d'avant, même s'ils ne s'affichent plus.
- Après l'enregistrement du niveau par un agent, POP n'annonce plus à tort des changements non enregistrés.
- En anglais, le bouton qui défait une action de l'IA dans UEFN s'appelle « Undo ».

## 0.3.132 · 31/12/2026
- Un agent qui crée sa tâche peut agir tout de suite dans UEFN : sa première action était refusée pendant une quinzaine de secondes.

## 0.3.131 · 31/12/2026
- Un agent passé en « Coupé » ou « Lecture seule » s'arrête tout de suite : il pouvait encore agir dans UEFN pendant une quinzaine de secondes.

## 0.3.130 · 30/12/2026
- UEFN ouvert sur un projet qui n'est relié à aucune map n'est plus annoncé « connecté » : Forge le dit, et une action d'un agent est refusée au lieu de partir dans le mauvais projet.

## 0.3.129 · 23/12/2026
- UEFN ouvert sur son écran d'accueil n'est plus annoncé « connecté » : Forge dit qu'aucun projet n'est ouvert et lequel ouvrir, puis passe à « connecté » tout seul.

## 0.3.128 · 22/12/2026
- Un agent qui passe une tâche « En cours » la réserve du même coup : ses notes de progression ne sont plus refusées. Une tâche déjà tenue par un autre agent est refusée, avec son nom.

## 0.3.127 · 22/12/2026
- Une tâche créée, libérée ou prise par un agent s'affiche en quelques secondes : sa proposition « Je prends la tâche… » n'attend plus un rechargement (F5).

## 0.3.126 · 21/12/2026
- Désinstaller POP Forge efface votre session (et les préférences de la fenêtre) : réinstallé, il redemande la connexion. Une mise à jour garde tout.

## 0.3.125 · 21/12/2026
- Correction interne des tests, sans changement visible.

## 0.3.124 · 21/12/2026
- « Une session par tâche » marche vraiment : chaque tâche confiée à un agent part d'une conversation neuve, avec moins de jetons.
- Après une fermeture de Forge, vos agents interrompus se reprennent (« Reprendre ») ; la dictée et le suivi du lancement d'UEFN ne sont plus bloqués.

## 0.3.123 · 21/12/2026
- Une action de votre agent dans UEFN reste annulable même quand UEFN met longtemps à répondre.

## 0.3.122 · 21/12/2026
- Après un archivage Lore « #n », la tâche apparaît tout de suite comme faite pour l'agent : il ne la ferme plus à la main.

## 0.3.121 · 20/12/2026
- « Signaler un problème » dans le menu du profil : décrivez ce qui s'est passé, joignez une capture, l'équipe le reçoit.

## 0.3.120 · 20/12/2026
- « Nouvelle session » dans la discussion d'un agent : il repart d'une conversation neuve, sans être coupé.
- « Coupé » dit qu'il bloque la session ; un agent coupé apprend comment être réactivé et que changer de tâche n'exige pas de le couper.

## 0.3.119 · 20/12/2026
- Dans la discussion d'un agent : « Une session par tâche » (conversation neuve à chaque tâche) ou « Garder la session ».
- Le nom de l'agent montre sa tâche en cours (« Claude · agent 1 · #49 ») et la discussion les jetons utilisés pour la tâche.

## 0.3.118 · 17/12/2026
- Correction interne des tests, sans changement visible.

## 0.3.117 · 17/12/2026
- Forge retrouve UEFN avec le nouveau launcher Epic, où qu'il soit installé (plus de « UEFN n'est pas installé »).

## 0.3.116 · 15/12/2026
- Juste après la prise d'une tâche, les actions de l'agent restent sur votre PC au lieu de partir sur le serveur.

## 0.3.115 · 15/12/2026
- Une tâche créée et prise par un agent est tout de suite reconnue par Forge : ses actions UEFN ne sont plus refusées.

## 0.3.114 · 15/12/2026
- Copies multiples et alignées en une action ; les délais et autres options à valeurs nombreuses se règlent sans erreur de format.

## 0.3.113 · 15/12/2026
- Vos agents voient quels appareils Verse visent un acteur et sont prévenus d'un bouton relié deux fois ; nouvelle aide « Tags Verse et liens ».

## 0.3.112 · 15/12/2026
- Nouvelle compétence « matériaux UEFN » : vos agents construisent un matériau complet du premier coup, avec ses variantes.

## 0.3.111 · 15/12/2026
- Vos agents voient tous les acteurs d'un grand niveau : la liste dit quand elle est coupée et donne la suite.

## 0.3.110 · 15/12/2026
- Vos agents posent de vrais tags Verse (Verse Tag Markup) sur les appareils, ceux que trouve le code Verse, et voient la différence avec les tags d'acteur.

## 0.3.109 · 14/12/2026
- Vos agents relient vos appareils Verse entre eux : un appareil, une liste de boutons ou d'effets, et les champs des listes de structures (ex. les boutons et poubelles de chaque terrain), sans passer par des tags.

## 0.3.108 · 14/12/2026
- Préparation de l'interface dans Forge (essai, désactivé par défaut) : Forge garde lui-même votre session POP.

## 0.3.107 · 14/12/2026
- Vos agents créent les instances d'un matériau (couleurs, nombres, textures) et posent un matériau sur l'emplacement de vos meshes, sans passer par Verse ; l'annulation remet tout comme avant.

## 0.3.106 · 13/12/2026
- Vos agents créent des matériaux UEFN complets (nodes réglés, reliés et compilés) sans que vous touchiez à l'éditeur de matériaux ; l'annulation les retire ou remet la version d'avant.

## 0.3.105 · 13/12/2026
- Correction interne des vérifications automatiques du relais, sans changement visible.

## 0.3.104 · 13/12/2026
- Vos agents relisent et règlent de nouveau les réglages @editable de vos appareils Verse avec UEFN 44.00 (nombres, textes, booléens, liens vers d'autres acteurs), et l'annulation remet les anciennes valeurs.

## 0.3.103 · 11/12/2026
- Les actions de vos agents dans UEFN (déplacer, poser, supprimer des acteurs, écrire du Verse, compiler, lancer la session) partent de Forge, sans passer par pop-uefn.com ; leur journal arrive sur le site.
- Les verrous Lore des autres membres sont respectés dans Forge aussi.

## 0.3.102 · 11/12/2026
- Vos agents travaillent les tâches, le plan, les pages et les tableaux directement dans Forge ; les changements partent sur POP en 2 secondes.
- Si l'équipe a changé la même chose entre-temps, sa version est gardée et Forge note le conflit.

## 0.3.101 · 11/12/2026
- Si la copie locale de vos maps est abîmée, Forge la met de côté au démarrage et en recopie une neuve depuis POP, au lieu de rester en erreur.

## 0.3.100 · 11/12/2026
- Vos agents lisent le niveau UEFN (acteurs, vérifications, fichiers Verse) directement dans Forge, sans passer par pop-uefn.com : réponses plus rapides.
- Les actions lancées depuis le site arrivent toujours dans UEFN.

## 0.3.99 · 11/12/2026
- Import dans UEFN : un dossier donné sous le nom du projet (/MaMap/POP/…) arrive bien dans votre projet, et un dossier hors du projet est refusé avec un message clair.
- Si UEFN est occupé par une tâche longue, Forge attend jusqu'à une minute et relance l'import au lieu d'échouer.

## 0.3.98 · 11/12/2026
- Forge garde sur votre PC une copie de vos maps reliées (tâches, plan, pages), mise à jour depuis POP toutes les 15 s : c'est la base du travail sans connexion qui arrive.
- Si le port 47811 est déjà pris, le titre de la fenêtre le dit et Forge fonctionne comme avant.

## 0.3.97 · 10/12/2026
- Agents en direct : choisissez le modèle de l'IA (par exemple opus, sonnet ou haiku pour Claude) au lancement (« + Agent ») et dans la conversation de l'agent.
- Changer de modèle garde la conversation ; le choix est gardé pour chaque agent sur ce PC.

## 0.3.96 · 10/12/2026
- Agents en direct : crayon sur votre dernier message (ou un message en attente) pour le corriger ; l'agent reçoit la version corrigée, le fil montre « modifié » et l'ancien « remplacé ».

## 0.3.95 · 10/12/2026
- Agents en direct : bouton « Interrompre » (ou Échap) pendant qu'un agent travaille ; il reste ouvert et garde sa conversation.
- On peut lui écrire pendant qu'il travaille : le message est « en attente » puis part à la fin du tour ; Ctrl+Entrée interrompt et envoie.

## 0.3.94 · 10/12/2026
- Vos agents se connectent à POP par Forge, sur votre PC : ils démarrent tout de suite, même quand pop-uefn.com met du temps à répondre.
- Si le port 47810 est déjà pris, le titre de la fenêtre le dit et les agents passent directement par pop-uefn.com.

## 0.3.93 · 10/12/2026
- Mettre à jour Forge pendant qu'un agent travaille : Forge prévient et nomme les agents qui seront arrêtés.
- Après la mise à jour, un agent arrêté se montre tout de suite arrêté ; « Reprendre » le relance avec sa conversation et sa tâche.

## 0.3.92 · 09/12/2026
- Une nouvelle tâche confiée à un agent démarre une conversation neuve, sans l'historique de la tâche d'avant (notes de la 0.3.91).

## 0.3.91 · 09/12/2026
- Une nouvelle tâche confiée à un agent démarre une conversation neuve : il ne traîne plus l'historique de la tâche d'avant.
- Le X d'une discussion la masque seulement (l'agent continue) ; « Arrêter l'agent » l'arrête.

## 0.3.90 · 09/12/2026
- Les agents ouverts dans Forge vous répondent directement dans leur fenêtre, sans vous dire de leur écrire « dans Forge ».

## 0.3.89 · 08/12/2026
- UEFN fermé : Forge le dit (« UEFN est fermé ») et propose « Ouvrir UEFN », au lieu de rester sur « UEFN démarre… ».
- Un client Fortnite ouvert, qui empêche UEFN de démarrer, est signalé.
- « Réessayer » montre « Vérification… » puis le résultat.

## 0.3.88 · 08/12/2026
- UEFN : les options d'un appareil se lisent en entier (valeurs permises, option active ou non), une option qui dépend d'une autre du même changement passe, et annuler remet la vraie valeur d'avant.
- UEFN 44.00 : les réglages de l'île se lisent par catégorie (ex. ambiance).

## 0.3.87 · 08/12/2026
- UEFN 44.00 : la compilation Verse, les réglages des appareils et de l'île marchent de nouveau.
- UEFN 44.00 : la recherche d'appareils retrouve tous les appareils (bouton, Day Sequence…).

## 0.3.86 · 07/12/2026
- Sécurité : bibliothèque de lecture JSON mise à jour (deux failles corrigées).

## 0.3.85 · 07/12/2026
- UEFN 44.00 : les photos de l'île (capture_island) marchent de nouveau, en quelques secondes, sans bouger la vue de l'éditeur.

## 0.3.84 · 07/12/2026
- UEFN : tourner un acteur avec update_actors le tourne vraiment (lacet) au lieu de le coucher, et annuler une modification remet bien sa rotation.

## 0.3.83 · 07/12/2026
- UEFN 44.00 : POP Forge retrouve les outils d'UEFN (import, pose, scripts) ; avec la version 0.3.82, publiée sans notes.
- UEFN : avant de modifier ou supprimer un acteur, Forge demande à Lore si son fichier est réservé par quelqu'un d'autre et refuse alors, avec le nom de la personne (version 0.3.81, publiée sans notes).

## 0.3.82 · 07/12/2026
- UEFN 44.00 : POP Forge retrouve les outils d'UEFN (import, pose, scripts), que la nouvelle version d'UEFN avait renommés.

## 0.3.81 · 07/12/2026
- UEFN : avant de modifier ou supprimer un acteur, Forge demande à Lore si son fichier est réservé par quelqu'un d'autre et refuse alors, avec le nom de la personne.

## 0.3.80 · 02/12/2026
- Blender : les textures cuites ou peintes d'un modèle (T_*.png) restent avec lui dans la galerie, sont importées dans UEFN dans le même dossier que le mesh et publiées avec lui dans la bibliothèque.

## 0.3.79 · 02/12/2026
- Blender passe à la version 5.2 LTS : Outils → Blender propose la mise à jour sur le même disque si Blender 4.5 est installé (l'ancienne version n'est pas effacée).

## 0.3.78 · 01/12/2026
- Blender : un modèle de la galerie importé dans UEFN (par vous ou par un agent) est publié dans la bibliothèque publique, avec son aperçu, une seule fois ; la galerie montre « Publié dans la bibliothèque ».

## 0.3.77 · 01/12/2026
- Blender : les scripts des IA disposent d'outils de finition pour UEFN (matériau, pivot au sol, UV, collision), et Forge mesure le modèle (dimensions en cm, matériaux, avertissements) et le montre sous 4 angles ; une erreur de script indique sa ligne.

## 0.3.76 · 01/12/2026
- Outils → Blender : galerie des modèles faits dans Blender (essai, ou agent avec blender_build) : vignette, nom, date, triangles, objets, taille et créateur ; clic pour l'aperçu 3D qu'on tourne à la souris, « Importer dans UEFN » (journalisé et annulable) et « Supprimer ».
- L'essai Blender prend un nom et garde un FBX prêt à importer.

## 0.3.75 · 01/12/2026
- Version gratuite : « Créer les maps et relier » avec plusieurs projets relie la première map et dit pourquoi les autres projets ne sont pas reliés, au lieu d'échouer au milieu.

## 0.3.74 · 30/11/2026
- Notes de version complétées (aucun changement visible).

## 0.3.73 · 30/11/2026
- « Ouvrir dans UEFN » juste après avoir fermé UEFN : Forge attend qu'UEFN ait fini de se fermer au lieu de lancer un UEFN qui s'arrêtait aussitôt.
- Forge ne reste plus bloqué sur « UEFN démarre… » quand UEFN ne s'est pas lancé : les boutons reviennent et Forge le dit.

## 0.3.71 · 30/11/2026
- Page de connexion de Forge : « Retour au studio » et un code d'appairage sans renvoi à l'ancien Organiseur du site.
- Les consignes données à vos IA disent « POP Forge » ; plus de bouton « Télécharger Forge » dans Forge.

## 0.3.70 · 30/11/2026
- Terrain : votre IA peut peindre le sol de votre terrain d'après le plan (gravier sur la place, terre sur les chemins…), en une action annulable qui remet le terrain à l'identique.

## 0.3.69 · 30/11/2026
- Correction interne des tests du relais (aucun changement visible).

## 0.3.68 · 30/11/2026
- Level design : nouvelles méthodes pour les IA (compétences « level-design » et « habillage ») ; outils d'essai du relais seulement, rien ne change pour vous.

## 0.3.67 · 30/11/2026
- Après chaque action d'une IA sur le niveau, Forge vérifie qu'UEFN a bien marqué les acteurs comme modifiés ; sinon l'action est notée en échec, au lieu d'être perdue à la fermeture d'UEFN.
- Bandeau « N changements non enregistrés depuis X min » au-delà de 15 min sans Ctrl+S ni check-in Lore, et rappel aux IA.

## 0.3.66 · 30/11/2026
- Habillage par zones : les IA habillent une zone du plan selon son usage (place, rue, bureau…), en groupes, sans rien poser sur les chemins ni les portes. Les plantes se traversent.

## 0.3.65 · 30/11/2026
- Plan 2D : chaque zone a un usage (place, jardin, rue…) et peut être un repère ; « Valider le plan » et l'image de chaque étage. Les IA ne construisent le blockout que d'après un plan que vous avez validé.

## 0.3.64 · 30/11/2026
- Kits modulaires : les IA peuvent remplacer un blockout par de vraies pièces de Fortnite (murs, sols, portes, escaliers, garde-corps, immeubles), en une seule action annulable. Le blockout est masqué, pas supprimé.

## 0.3.63 · 30/11/2026
- Catalogue des assets de Fortnite : les IA peuvent mesurer de nouveaux props (avec une vignette) et, si vous le demandez, les faire valider par un envoi en session. Rien ne reste dans le niveau.

## 0.3.62 · 30/11/2026
- « Reprendre là où j’en étais » et « Ouvrir UEFN » : plus d’erreur « UEFN est déjà ouvert » pendant qu’UEFN démarre ; les boutons attendent qu’il soit relié.

## 0.3.61 · 29/11/2026
- Session de test lancée par un agent : jamais deux lancements à la fois, rien d’autre n’est envoyé à UEFN pendant le lancement, et un message clair si UEFN se ferme pendant ce temps.

## 0.3.60 · 29/11/2026
- Blender : le script d’essai démarre de nouveau dans son isolation (plus de « os error 203 »), sur C: comme sur un autre disque.

## 0.3.59 · 29/11/2026
- Bibliothèque : l’envoi d’un asset passe par POP (plus de « Failed to fetch ») ; on peut envoyer un dossier entier (mesh et textures) avec un titre.
- « Ajouter au projet » d’un asset en dossier importe tous ses fichiers dans UEFN.

## 0.3.58 · 29/11/2026
- Outils → Blender : choisissez le disque d’installation (C:, D:…), avec sa place libre ; Blender va dans `<disque>:\POP Forge\blender` et les outils 3D l’y retrouvent. Un disque trop plein est refusé avec un message clair.

## 0.3.57 · 29/11/2026
- Après un plantage de Forge, la page Agents propose « Reprendre » : l’agent revient avec sa conversation et sa tâche.

## 0.3.56 · 29/11/2026
- Réglages → « Vérifier les mises à jour » marche aussi sans adresse de POP enregistrée (plus de « Forge n’est relié à aucun POP »).

## 0.3.55 · 29/11/2026
- Dictée vocale : plus de délai à l’appui, juste un micro qui grossit avec votre voix, et une voix normale ou basse suffit (volume ajusté automatiquement avant la transcription). La dictée suit la langue de Forge ; « Écouter la dernière dictée » est retiré (moins de mémoire utilisée).

## 0.3.54 · 29/11/2026
- Correctif important : un acteur déplacé, tourné ou redimensionné par une IA est maintenant enregistré. Avant, il bougeait dans l'éditeur mais n'était ni sauvegardé, ni archivé, ni envoyé en session, et revenait à sa place à la fermeture d'UEFN.

## 0.3.53 · 29/11/2026
- Agents : cliquer sur un agent met le curseur dans sa barre d’écriture ; on peut ranger les agents en les glissant (ou Alt+← / Alt+→), « Disposition par défaut » remet l’ordre d’origine.

## 0.3.52 · 29/11/2026
- Dictée vocale : le premier mot n’est plus coupé. Quand vous cliquez dans un champ de texte, Forge prépare le micro (20 secondes) et garde la demi-seconde d’avant l’appui. Réglages → « Écouter la dernière dictée » : le son reçu et ce que Whisper a compris. Transcription plus juste (amorce en français, silences retirés), langue de la dictée réglable (français par défaut, même avec l’interface en anglais), et « Retranscrire sans la carte graphique » pour savoir si la carte est en cause.

## 0.3.51 · 29/11/2026
- Agents : les jetons de Codex s’affichent à la fin de chaque tour et dans le total de la session, comme ceux de Claude.

## 0.3.50 · 29/11/2026
- Blockout en couleurs : les IA posent des blocs colorés selon leur rôle (sol, murs, chemins, couvertures, équipes, objectifs, danger…) au lieu de blocs tout blancs.

## 0.3.49 · 29/11/2026
- Au lancement, plus de fenêtre blanche : le logo POP s'anime avec un indicateur de chargement et de petites phrases sur ce qui se passe, jusqu'à l'ouverture du studio.

## 0.3.48 · 29/11/2026
- Blender : Forge vérifie la place libre sur le disque avant de l’installer et dit combien il en faut ; un échec ne laisse plus de fichiers à moitié installés.

## 0.3.47 · 29/11/2026
- Photos de l’île pour la miniature : elles marchent même si la vue 3D d’UEFN n’est pas active (photo de secours), sinon Forge dit quoi faire.

## 0.3.46 · 29/11/2026
- Dictée vocale : elle écrit ce que vous dites, au lieu de phrases inventées comme « Merci. » sur un mot court ; son du micro mieux préparé pour la transcription.

## 0.3.45 · 29/11/2026
- Blockouts et dispersions bien plus rapides : tous les éléments sont posés en une seule fois dans UEFN, et POP ne relit plus tout le niveau après chaque action.

## 0.3.44 · 29/11/2026
- Dictée vocale bien plus rapide : la transcription utilise la carte graphique (NVIDIA, AMD ou Intel) et ne refait plus les phrases déjà transcrites. Toujours sur votre PC : aucun son ne part sur Internet.

## 0.3.43 · 28/11/2026
- Terminal Claude : « Mode auto », au choix dans « + Terminal » ou dans l'en-tête du terminal. Claude modifie les fichiers et lance les commandes sans vous demander à chaque fois ; il ne demande que ce qui lui paraît risqué, et les suppressions dans UEFN attendent toujours votre validation.

## 0.3.42 · 28/11/2026
- Agents : « + Terminal » → Gemini crée un agent Gemini (Antigravity CLI) à qui vous parlez tout de suite, avec votre compte Google ; si l'outil manque, Forge l'installe (installateur officiel) et ouvre la connexion.

## 0.3.41 · 28/11/2026
- Agents : « + Terminal » → Cursor crée un agent Cursor à qui vous parlez tout de suite, avec votre compte Cursor ; si Cursor Agent manque, Forge l'installe (installateur officiel) et ouvre la connexion.

## 0.3.40 · 28/11/2026
- Journal de Forge : les échecs du relais (liaison refusée, connexion perdue, commande UEFN en erreur) sont notés ERREUR.

## 0.3.39 · 28/11/2026
- Terminal Claude : quand Claude veut modifier un fichier ou lancer une commande, il vous le demande ; « Autoriser », « Toujours » (pour cette session) ou « Refuser », d'un clic. Avant, c'était refusé sans rien dire.
- Collez (Ctrl+V) ou glissez une capture d'écran dans le terminal : Claude la voit.

## 0.3.38 · 28/11/2026
- Si Codex n'est pas encore sur votre PC, Forge l'installe (installateur officiel d'OpenAI) et ouvre la connexion à votre compte ChatGPT ; « Connecter Codex (ChatGPT) » quand aucune IA n'est connectée.

## 0.3.37 · 28/11/2026
- Relais sur une ancienne adresse de POP : Forge le dit et le corrige en un clic (« Utiliser … »), sans perdre vos projets reliés.
- Relais hors ligne : Forge dit pourquoi (ancienne adresse, liaison refusée, réseau) au lieu de « POP injoignable ».

## 0.3.36 · 28/11/2026
- Agents : « + Terminal » → Codex crée un agent Codex à qui vous parlez tout de suite, avec votre compte ChatGPT (Codex installé et connecté sur ce PC).

## 0.3.35 · 28/11/2026
- Réglages → Diagnostic : « Copier les dernières lignes » et « Ouvrir le dossier des journaux » fonctionnent (ils étaient refusés).

## 0.3.34 · 28/11/2026
- Agents : « + Terminal » → Claude crée un agent à qui vous parlez tout de suite ; plusieurs agents Claude possibles.
- Si Claude n'est pas encore sur votre PC, Forge l'installe (installateur officiel d'Anthropic) et ouvre la connexion à votre compte Claude.

## 0.3.33 · 28/11/2026
- Aucune nouveauté visible : remise en forme du code du journal (0.3.32).

## 0.3.32 · 28/11/2026
- Forge garde un journal sur votre PC (relais, erreurs, plantages), qui survit à une fermeture ; aucun jeton ni code n'y est écrit.
- Réglages → Diagnostic : « Ouvrir le dossier des journaux » et « Copier les dernières lignes » pour une demande d'aide.

## 0.3.31 · 28/11/2026
- Léo, l'assistant, arrive dans Forge : bouton en bas à droite, récap du jour, tâches, pages et écrans de Forge (« ouvre les agents »), toujours avec votre accord avant d'agir.

## 0.3.30 · 28/11/2026
- Barre du haut plus compacte, comme sur le site.
- Lien vers le Discord de POP en bas de la barre latérale (il s'ouvre dans votre navigateur).
- Didacticiels : une fenêtre « Bienvenue dans … » avant la visite, et une visite qui présente toutes les parties de chaque écran.

## 0.3.29 · 28/11/2026
- Import GLB/glTF préparé (désactivé tant qu'il n'est pas vérifié dans UEFN) ; en attendant, un message clair conseille le FBX.

## 0.3.28 · 28/11/2026
- Pendant qu'un script Blender tourne, Forge continue de piloter UEFN (les autres commandes ne l'attendent plus).

## 0.3.27 · 28/11/2026
- Texte 2D sans Blender : l'image est dessinée dans Forge, avec un aperçu en direct (police, couleur, contour, taille), puis importée dans UEFN.

## 0.3.26 · 28/11/2026
- Rester connecté : Forge rouvre votre session au lancement, même après une fermeture ou une mise à jour, sans redemander vos identifiants (jeton chiffré pour votre compte Windows).

## 0.3.25 · 28/11/2026
- Le sélecteur de map et le menu du compte s'ouvrent à droite de la barre latérale, comme sur le site ; glissez une map vers un autre groupe pour la déplacer.

## 0.3.24 · 28/11/2026
- « Ouvrir UEFN » présélectionne toujours le bon projet, même juste après en avoir ouvert un autre.
- Quand UEFN est ouvert sur une autre map, Forge le dit (« UEFN est ouvert sur TestPopHub, pas sur GrassCutter ») et propose d'y passer.

## 0.3.23 · 28/11/2026
- Didacticiel comme sur le site : zone entourée à 8 px, reste flouté, défilement automatique ; ← → et Échap marchent toujours.
- Réglages : « Revoir les didacticiels » relance les bulles des écrans de Forge.

## 0.3.22 · 28/11/2026
- Assistant de liaison : le démarrage automatique du serveur MCP d'UEFN, actif par défaut, n'est plus signalé comme manquant.

## 0.3.21 · 28/11/2026
- Même thème que le site : barre latérale avec catégories repliables, onglets à réordonner en tenant ⋮⋮.
- Didacticiel à la première visite de chaque écran de Forge (Accueil, Agents, Terminal, Outils, Vérifications, Plan 2D, Bibliothèque).
- Offre Pro présentée comme sur le site : prix par jour, choix annuel, réassurance.

## 0.3.20 · 28/11/2026
- Outils → Texte 3D : une vraie 3D qu'on tourne à la souris ; épaisseur, biseau, hauteur, couleur et police changent en direct, puis import dans UEFN aux mêmes réglages.
- Outils → Texte 2D : à part, en image transparente. Nouvelle police libre : Anton.
- 3D Studio retiré des Outils : demandez un modèle 3D directement aux agents du projet.

## 0.3.19 · 28/11/2026
- Sécurité : la décompression de Blender utilise une version corrigée de la bibliothèque zip.

## 0.3.18 · 28/11/2026
- Outils → 3D Studio : décrivez un objet à votre IA ; elle le construit avec Blender sur votre PC, vous voyez l'aperçu et vous l'acceptez avant tout import dans UEFN.

## 0.3.17 · 28/11/2026
- Outils → Low Mesh : allégez un modèle 3D (FBX, OBJ, GLB) avant import, avec aperçu et nombre de triangles avant et après ; Forge prévient au-delà de 30 000 sommets.

## 0.3.16 · 28/11/2026
- Outils → Texte 3D et 2D : un titre, un panneau ou un logo en mesh 3D (FBX) ou en image transparente (PNG), fait par Blender sur votre PC, avec aperçu, puis importé dans UEFN en un clic.

## 0.3.15 · 28/11/2026
- Outils → Blender : installez Blender (logiciel libre) une seule fois, si vous le voulez ; il servira aux outils 3D. Ses scripts tournent isolés : sans Internet, sans accès à vos fichiers, 2 minutes au plus.

## 0.3.14 · 28/11/2026
- Dictée : le texte n'est plus perdu (la transcription rendait souvent un texte vide) ; le texte provisoire est gardé.
- Dictée : niveau et nom du micro affichés pendant qu'on parle ; si le micro ne capte rien, Forge dit quoi régler dans Windows.

## 0.3.13 · 28/11/2026
- Terminal en direct : si Claude Code n'est pas connecté à votre compte, Forge le dit et vous aide à le connecter, puis à le relancer.

## 0.3.12 · 28/11/2026
- Dictée bien plus rapide : le texte suit la voix et le texte final arrive dès le relâchement.

## 0.3.11 · 27/11/2026
- La dictée vocale ne ferme plus Forge : reconnaissance vocale compilée pour tous les PC récents.

## 0.3.10 · 27/11/2026
- Dictée en temps réel : le texte s'écrit pendant que vous parlez ; au relâchement de Ctrl+Espace, le texte final reste.

## 0.3.9 · 27/11/2026
- Terminal en direct : « + Terminal » → Claude Code tourne dans Forge ; votre message lui arrive tout de suite et sa réponse s'écrit en direct.

## 0.3.8 · 27/11/2026
- Installateur et désinstalleur aux couleurs de POP (logo, images, en français).
- L'outil Miniature et le terminal de l'agent ont chacun leur discussion.

## 0.3.7 · 27/11/2026
- « Fenêtre à part » d'un terminal ne bloque plus Forge.
- « + Terminal » propose seulement les IA connectées à la map.

## 0.3.6 · 27/11/2026
- « + Terminal » ouvre une IA sans choisir de tâche : donnez-lui vos instructions dans son terminal.

## 0.3.5 · 27/11/2026
- Agents : les terminaux ouverts remplissent la page (plein écran, moitiés, quarts) ; × en ferme un.
- Chaque terminal peut s'ouvrir dans une fenêtre à part.
- « + Terminal » en haut à gauche ouvre une IA connectée ou en lance une sur votre PC.

## 0.3.4 · 27/11/2026
- Dictée vocale : gardez Ctrl+Espace appuyé dans un champ pour dicter, transcrit sur votre PC (aucun son ne quitte l'ordinateur).
- Le modèle de reconnaissance (547 Mio) se télécharge au premier usage, après votre accord ; raccourci modifiable dans Réglages.

## 0.3.3 · 27/11/2026
- La version de Forge est visible dans le menu du profil et dans Réglages.
- Réglages → « Vérifier les mises à jour » et liste des nouveautés de chaque version.
- Le diagnostic à copier contient la version de Forge.

## 0.3.2 · 27/11/2026
- Un nouveau projet UEFN est détecté et relié tout seul, sans toucher aux autres liens.

## 0.3.1 · 26/11/2026
- En reliant UEFN, chaque projet va dans son espace : en solo, ou dans le studio de son équipe Creator.

## 0.3.0 · 26/11/2026
- Mises à jour de Forge proposées dans Forge et installées en un clic.
- Plan 2D et agents en mini-terminaux dans Forge.
