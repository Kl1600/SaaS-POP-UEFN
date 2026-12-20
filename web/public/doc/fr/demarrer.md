# Démarrer avec POP Forge

Cette page vous guide de l'installation de POP Forge à la première tâche faite par votre IA dans UEFN. Comptez une vingtaine de minutes.

POP Forge est l'application Windows où l'on travaille : votre map, ses tâches, votre IA et le lien avec UEFN. Le site [pop-uefn.com](https://pop-uefn.com) sert au compte, à l'abonnement, au téléchargement et à cette documentation.

| Offre | Prix | Contenu |
|---|---|---|
| Gratuit | 0 € | tout POP Forge sur une map, sans limite de durée et sans carte |
| Forge Pro | 24,99 € par mois | maps illimitées, Analyse et l'onglet Discover |

Pendant la bêta, tous les comptes ont les maps illimitées sans payer. Pour faire construire la map dans UEFN, il faut votre IA (Claude Code, Codex, Cursor ou Gemini) avec votre propre abonnement, qui n'est pas compris dans POP.

## 1. Installer POP Forge

1. Sur [pop-uefn.com](https://pop-uefn.com), cliquez sur **Installer POP Forge** et créez votre compte.
2. Téléchargez POP Forge depuis votre espace, installez-le et ouvrez-le.
3. Connectez-vous avec votre compte POP.

POP Forge se met à jour tout seul quand une nouvelle version sort.

## 2. Ouvrir ou créer une map

À l'ouverture, POP Forge demande ce que vous voulez faire :

- **Ouvrir une map** : choisissez une de vos maps.
- **Nouvelle map** : donnez-lui un nom ; elle est créée et ouverte.

En haut, trois onglets restent toujours là :

| Onglet | Ce qu'il contient |
|---|---|
| **Studio** | la salle du studio et vos agents : c'est d'ici qu'on les démarre et qu'on leur parle |
| **Ma map** | la date de sortie, les jalons et les tâches à faire |
| **Documents** | la documentation de la map |

Chaque tâche que vous ouvrez s'ajoute en onglet à côté, comme dans un navigateur. Le menu du profil (votre initiale, en haut à droite) donne **Interface complète** pour voir tous les écrans de POP, ainsi que les **Réglages**.

## 3. Relier la map à son projet UEFN

Tant que la map n'est pas reliée, le Studio affiche **Cette map n'est pas reliée à UEFN**.

1. Dans UEFN, ouvrez votre projet. Dans les paramètres du projet, activez **UEFN MCP Toolsets** et **Enable Project Python Scripts**, puis redémarrez UEFN.
2. Vérifiez que le serveur MCP d'UEFN tourne : **Édition → Préférences de l'éditeur → Agentic Workflows → Model Context Protocol → Start Server**.
3. Dans POP Forge, cliquez sur **Relier** et choisissez le projet : POP Forge propose celui ouvert dans UEFN et ceux de vos Documents (**Parcourir…** pour un autre dossier).

Laissez POP Forge ouvert pendant que votre IA travaille. Le badge en haut à droite indique l'état de la liaison avec UEFN. En cas de doute : **Réglages → Diagnostic** (détails dans [Installer et relier POP Forge](/docs/fr/forge)).

> Testez d'abord sur une copie de votre projet. Chaque action de l'IA dans UEFN est journalisée et peut être annulée depuis le journal.

## 4. Démarrer un agent

Un agent, c'est votre IA lancée par POP Forge sur cette map.

1. Onglet **Studio** → **+ Agent**, puis choisissez l'IA : Claude, Codex, Cursor ou Gemini.
2. Si elle n'est pas encore installée ou connectée, POP Forge propose de l'installer, puis ouvre une fenêtre où vous vous connectez à votre compte de cette IA. POP Forge ne voit jamais vos identifiants.
3. L'agent apparaît dans la salle sous le nom « Claude · agent 1 » (ou celui de votre IA).

Vous préférez une IA ouverte ailleurs (Claude dans le navigateur, VS Code…) ? Suivez [Connecter une IA](/docs/fr/connecter-une-ia) : elle apparaît aussi dans le Studio dès son premier appel.

## 5. Lui confier une première tâche

Sans tâche, l'agent en propose une : **Je prends la tâche #12 « … » ?**

- **Oui** : il la prend.
- **Assigner une tâche…** : choisissez-en une autre.
- **Faire un retour** : décrivez ce que vous voulez ; l'agent en fait des tâches de la map, sans les commencer.

Pendant qu'il travaille, son nom montre la tâche en cours (« Claude · agent 1 · #12 ») et l'étiquette sous son icône dit ce qu'il fait. Quand il vous pose une question ou demande une autorisation, une bulle apparaît au-dessus de lui : répondez par ses boutons.

## 6. Suivre et piloter l'agent

Cliquez sur l'icône de l'agent pour ouvrir sa discussion : vous lisez ce qu'il fait et vous pouvez lui écrire. En haut de la discussion :

| Réglage | Effet |
|---|---|
| **Demander** / **Mode auto** | Claude vous demande avant de modifier un fichier ou de lancer une commande, ou le fait seul et ne demande que ce qui paraît risqué |
| **Une session par tâche** / **Garder la session** | chaque tâche part d'une conversation neuve (moins de jetons), ou continue la conversation en cours |
| **Nouvelle session** | l'agent repart d'une conversation neuve, sans être coupé |
| **Agit** / **Lecture seule** / **Coupé** | l'agent modifie la map, la lit seulement, ou ne peut plus rien faire jusqu'à ce que vous le repassiez en **Agit** |

En bas, **Session** donne les jetons utilisés par la conversation, et **Tâche #12** ceux de la tâche en cours.

## 7. Quand la tâche est finie

Une tâche UEFN se termine par un **check-in Lore** fait par l'agent : la tâche passe alors en faite toute seule. L'agent affiche **Tâche #12 « … » finie**, avec trois choix :

- **Prendre la tâche suivante** ;
- **Continuer à discuter** ;
- **Arrêter l'agent**.

Pour faire avancer plusieurs agents sans cliquer à chaque fois, activez **Travail automatique** dans le Studio et choisissez combien d'agents travaillent à la fois.

## 8. Travailler en studio

Seul, vos maps sont dans « Mes maps (seul) » du sélecteur de map. En équipe, créez un studio depuis le sélecteur, puis invitez vos coéquipiers (le lien d'invitation est valable 7 jours). Chaque membre installe POP Forge sur son PC : les actions d'un membre n'arrivent jamais dans l'UEFN d'un autre.

| Rôle | Ce qu'il peut faire |
|---|---|
| Propriétaire | tout, y compris la rémunération |
| Admin | membres, intégrations, gains |
| Membre | pages, tableaux, tâches, planning |
| Freelance | ses tâches, pages et tableaux |
| Invité | lecture seule et commentaires |

## Un problème ?

- Menu du profil → **Signaler un problème** : décrivez ce qui s'est passé et joignez une capture ; l'équipe le reçoit directement.
- [Dépannage](/docs/fr/depannage) pour les cas les plus courants.
