// Textes du site vitrine et de la liste d'attente — français (langue source).
// Les autres langues reprennent exactement la même forme (type Dict).
const fr = {
  meta: { title: 'POP Forge · L’espace de travail des créateurs UEFN' },
  nav: { features: 'Fonctionnalités', pricing: 'Tarifs', faq: 'FAQ', login: 'Se connecter', join: 'Rejoindre la bêta', home: 'POP, accueil', lang: 'Langue', search: 'Chercher un pays' },
  menu: { groups: ['S’organiser', 'Relier UEFN', 'Faire grandir la map'], items: [{ t: 'Tâches et planning', d: 'Des tâches d’une heure, des objectifs, les retards suivis.' }, { t: 'Pages', d: 'Docs, règles et bases de données de la map.' }, { t: 'Tableau blanc', d: 'Post-it, formes et flèches, à plusieurs en direct.' }, { t: 'Équipe et rôles', d: 'Invitez, donnez un rôle, chacun sait quoi faire.' }, { t: 'Organiseur', d: 'Les acteurs du niveau rangés et modifiés en lot.' }, { t: 'Projets UEFN', d: 'Vos projets UEFN synchronisés avec POP.' }, { t: 'IA connectées', d: 'Claude, Cursor ou Codex avancent sur vos tâches.' }, { t: 'POP Forge', d: 'L’app de bureau qui construit dans UEFN.' }, { t: 'Analyse du marché', d: 'Les genres qui attirent et ceux qui sont saturés.' }, { t: 'Tendances vidéo', d: 'Ce qui buzze sur TikTok et YouTube Shorts.' }, { t: 'Playtests et jour J', d: 'Faites tester la map et préparez la sortie.' }, { t: 'Rémunérer', d: 'Partage des gains et relevé de chacun.' }], bottom: ['Discord et GitHub reliés', 'Sur PC Windows'], all: 'Toutes les fonctionnalités' },
  hero: {
    announce: 'Bêta privée ouverte aux créateurs UEFN', h1a: 'POP Forge,', h1b: 'l’espace de travail des créateurs UEFN, sur ton PC.',
    subA: 'POP Forge aide les créateurs UEFN, de l’idée à la sortie : ', subB: 'tâches d’une heure', subC: ', tableau blanc, IA connectées, analyse du marché et partage des gains.',
    cta: 'Rejoindre la liste d’attente', see: 'Voir les fonctionnalités', micro1: 'Bêta privée', micro2: 'Accès sur liste d’attente', micro3: 'Relié à UEFN',
  },
  marquee: { label: 'Fonctionne avec vos outils', epic: 'API Fortnite d’Epic' },
  pain: {
    eyebrow: 'Le problème', h2a: 'Discord, des Google Docs, des fichiers partout…', h2b: 'et la map n’avance pas.', without: 'Sans POP', with: 'Avec POP',
    bad: ['« Qui a touché au spawner ? »', 'Les idées se perdent dans Discord', 'Une liste de tâches sur un Google Doc', 'Le tableur des gains, version 7', '« On sort quand déjà ? »', 'On construit sans savoir si le genre marche'],
    good: ['Chaque action est tracée et annulable', 'Les idées du tableau deviennent des tâches', 'Des tâches d’une heure, avec dépendances', 'Un relevé clair pour chacun', 'Objectifs et retards suivis automatiquement', 'Un verdict par genre, avec les vrais chiffres'],
  },
  feat: {
    eyebrow: 'Fonctionnalités', h2: 'Tout pour créer sur UEFN, de l’idée au jour J.', p: 'Ce que vous voyez ici, ce sont les vrais écrans de POP, en plus simple.',
    items: [
      { tag: 'Tâches et planning', h: 'Des tâches d’une heure. Un planning qui tient.', p: 'Le générateur découpe la map en tâches d’une heure, avec leurs dépendances. Le planning suit les objectifs et signale les retards, et un assistant intégré résume la journée.', pts: ['Kanban et dépendances', 'Objectifs et retards suivis', 'Résumé du jour'] },
      { tag: 'Organiseur', h: 'Tous vos appareils. Rangés en trois secondes.', p: 'Cherchez par tag, type ou dossier, sélectionnez-en vingt et renommez, déplacez ou dupliquez d’un coup. Ctrl+Z annule. Si UEFN est fermé, les changements attendent.', pts: ['Recherche tag:, type:, dossier:', 'Modifications en lot', 'Tout est annulable'] },
      { tag: 'Tableau blanc', h: 'Dessinez la map à plusieurs.', p: 'Post-it, formes, flèches, couleurs, gras, souligné : tout ce qu’il faut pour poser les idées. Votez, puis transformez les meilleurs post-it en tâches.', pts: ['Mise en forme complète', 'Temps réel à plusieurs', 'Post-it → tâches'] },
      { tag: 'Analyse', h: 'Sachez quoi construire avant de construire.', p: 'Quels genres attirent les joueurs, où la place est libre, quelles maps décollent dès leur sortie, et ce qui buzze en vidéo. Chiffres de l’API officielle d’Epic.', pts: ['Verdict par genre', 'Maps qui marchent', 'Tendances TikTok et Shorts'] },
      { tag: 'Rémunérer', h: 'Chacun sait ce qu’il touche.', p: 'Règles de partage au pourcentage, au fixe ou à la tâche, import des gains, relevé par personne. Plus de tableur qui traîne sur Discord.', pts: ['Pourcentage, fixe, par tâche', 'Import CSV', 'Relevé de chacun'] },
    ],
    aiB: 'Vous avez déjà une IA ?', aiText: 'Connectez Claude, Cursor, Codex ou une autre IA compatible MCP : elle prend une tâche, écrit le Verse, compile, puis ferme la tâche avec une note. Chaque action est notée et annulable. Compatibles : Claude Code, Claude Desktop, Cursor, Codex, Windsurf, VS Code (GitHub Copilot), Gemini CLI.',
  },
  stats: [['1 h', 'par tâche, pour avancer chaque jour'], ['0', 'service d’IA externe obligatoire'], ['7 jours', 'de stats par map, de l’API d’Epic'], ['100 %', 'des actions UEFN annulables']],
  pricing: {
    eyebrow: 'Tarifs', h2: 'Choisissez votre plan.', p: "POP est en bêta privée : l’accès se fait sur liste d’attente. À l’ouverture, chaque compte commence par 7 jours d’essai gratuit de Pro, sans carte.",
    perMonth: '/ mois', compare: 'Comparer les plans', unlimited: 'Illimité', soon: 'Bientôt',
    plans: [
      { name: 'Starter', tag: "Pour créer", desc: "Tout l’espace de travail pour créer vos maps, seul ou en équipe.", cta: 'Rejoindre la liste' },
      { name: 'Pro', tag: "Le plus complet", desc: "Tout Starter, plus l’analyse : idées de maps, marché, suivi Discover.", cta: 'Rejoindre la liste' },
    ],
    rows: ['Organisation', 'Tâches d’une heure, Kanban, dépendances', 'Assistant intégré (résumé du jour, retards)', 'Pages, tableau blanc, planning et objectifs', 'Maps', 'Membres', 'UEFN', 'POP Forge : projets synchronisés', 'Organiseur d’acteurs et modifications en lot', 'IA connectées (Claude, Cursor, Codex…)', 'POP Forge : construction assistée dans UEFN', 'Croissance', "Idées de maps, analyse du marché, suivi Discover", 'Tendances vidéo TikTok et YouTube Shorts', 'Échange de playtests et jour J', 'Partage des gains et relevés', 'Discord, GitHub, Lore'],
    perDay: ["Moins de 0,50 € par jour", "Moins d’1 € par jour"],
    hints: ["", "La map découpée en tâches d’une heure, avec ce qui bloque quoi", "Chaque matin : ce qui est en retard et par quoi commencer", "La doc de la map, les idées en direct et le calendrier", "Autant de maps que vous voulez", "Invitez toute l’équipe, sans supplément", "", "Vos IA voient le vrai projet UEFN : acteurs et Verse", "", "Branchez votre IA par MCP ; chaque action est annulable", "Construire dans UEFN à partir d’une demande", "", "Les genres qui attirent des joueurs et où il reste de la place", "Ce qui monte en ce moment sur TikTok et YouTube Shorts", "Trouvez des testeurs et préparez le jour de la sortie", "Qui touche combien, avec un relevé pour chacun", "Notifications et liens vers vos outils"],
  },
  faq: {
    eyebrow: 'FAQ', h2: 'Les questions qu’on nous pose.',
    items: [
      ['Faut-il un PC Windows ?', 'Oui : POP Forge tourne sur PC Windows, comme UEFN. Le site sert au compte, à l’abonnement et à sa résiliation, au téléchargement de POP Forge et à la documentation.'],
      ['Est-ce que POP publie ma map ?', 'Non. POP prépare tout (vérification avant publication, playtests, plan du jour J), mais la publication se fait toujours dans le portail créateur d’Epic.'],
      ['POP marche-t-il si je crée seul ?', "Oui. POP sert aux créateurs seuls comme aux équipes, dès le plan Starter : vous pouvez inviter des membres plus tard sans rien changer."],
      ['Quelles IA puis-je connecter ?', 'Celles qui acceptent les serveurs MCP : Claude Code, Claude Desktop, Cursor, Codex, Windsurf, VS Code (GitHub Copilot), Gemini CLI. Claude Desktop demande que POP soit en ligne en HTTPS. L’abonnement à votre IA n’est pas compris dans POP. Les IA de discussion dans le navigateur (ChatGPT, Gemini, Copilot sur le web) ne sont pas prises en charge pour l’instant. Une fois connectée dans « IA connectées », votre IA lit et modifie vos tâches et vos acteurs UEFN, écrit le Verse, et chaque action est notée et annulable.'],
      ['D’où viennent les chiffres de l’analyse ?', 'De l’API officielle Fortnite d’Epic : joueurs, pic de joueurs simultanés, temps de jeu et rétention de chaque map publique, sur 7 jours.'],
      ['Comment avoir accès ?', 'POP est en bêta privée. Rejoignez la liste d’attente : on valide les demandes une par une, puis on vous envoie votre identifiant et un mot de passe provisoire, que vous changez à la première connexion.'],
      ['Combien ça coûte ?', 'Les tarifs sont affichés plus haut. Ils s’appliquent à l’ouverture de POP ; les membres de la bêta sont prévenus avant tout paiement.'],
    ] as [string, string][],
  },
  final: { h2a: 'Votre prochaine map', h2b: 'commence ici.', p: 'Rejoignez la liste d’attente : on vous envoie votre accès dès qu’une place se libère.' },
  foot: { legalTitle: 'Légal', made: 'Fait par des créateurs Fortnite, pour des créateurs Fortnite.', legal: 'Fortnite et UEFN sont des marques d’Epic Games. POP n’est ni affilié à Epic Games ni approuvé par Epic Games.', product: 'Produit', help: 'Aide', account: 'Compte' },
  mock: {
    overview: 'Dashboard', nav: ['Dashboard', 'Planifier', 'Tâches', 'Pages', 'Tableau blanc', 'Maps à faire'],
    hello: 'Bonjour Léa, je vous propose de commencer par #42.', late: '2 tâches en retard (la plus ancienne était prévue le 12 nov.).', mile: 'Objectif « Bêta » dans 5 jours : 9 tâches à finir, retard prévu de 1 jour.',
    take: 'Prendre', start: 'Commencer', unlocks: 'débloque 3 autres tâches', today: 'prévue aujourd’hui', waits: 'attend #42',
    todo: 'À faire', doing: 'En cours', done: 'Fait', tasks: ['Système de score', 'Décor de la zone 2', 'Écran de fin', 'Playtest interne', 'Spawn des joueurs', 'Tempête'],
    sent: 'envoyé à UEFN', err: 'Ligne 12 : int et float ne s’additionnent pas.', fix: 'Corriger : Points += 1',
    red: 'Équipe rouge', selected: '2 sélectionnés', rename: 'Renommer', move: 'Déplacer', dup: 'Dupliquer',
    s1: 'Mode équipe 4v4', s2a: 'Boss final', s2b: 'au centre', s3: 'Économie : 1 pièce / élimination',
    verdicts: ['Bonne opportunité', 'Populaire mais disputé', 'Saturé', 'Niche'], typical: 'joueurs / map typique',
    earnings: 'Gains d’octobre', roles: ['Code · 40 %', 'Carte · 35 %', 'Musique · fixe', 'Reste'], noTransfer: 'POP calcule, il ne fait aucun virement.',
  },
  wl: {
    eyebrow: 'Bêta privée', title: 'Rejoindre la liste d’attente', intro: 'On ouvre POP petit à petit pour accompagner chaque créateur. Dites-nous qui vous êtes, on vous envoie votre accès dès que possible.',
    pageIntro: 'Les comptes POP sont créés par l’équipe pendant la bêta. Dites-nous qui vous êtes : dès que votre accès est validé, vous recevez votre identifiant et un mot de passe provisoire.',
    invalid: 'Ce lien d’accès est invalide, déjà utilisé ou expiré. Refaites une demande, ou écrivez à l’équipe POP.',
    name: 'Nom ou pseudo', email: 'E-mail', studio: 'Studio', optional: '(facultatif)', studioPh: 'Nom du studio', team: 'Taille de l’équipe',
    teams: ['Seul', '2 à 3', '4 à 10', 'Plus de 10'], exp: 'Expérience', exps: ['Débutant UEFN', 'Quelques maps publiées', 'Créateur confirmé', 'Studio professionnel'],
    links: 'Vos maps ou réseaux', linksPh: 'Codes d’îles, TikTok, YouTube…', msg: 'Ce que vous voulez faire avec POP', msgPh: 'Ex. : on est 4 sur une map tycoon et on se perd entre Discord et les Google Docs.',
    send: 'Demander mon accès', sending: 'Envoi…', nospam: 'Pas de spam : on vous écrit seulement pour vous donner votre accès.', privacy: 'Politique de confidentialité',
    okTitle: 'C’est noté, merci !', okText: 'Vous recevrez un e-mail à l’adresse indiquée dès que votre accès sera prêt, avec un lien pour activer votre compte. Pensez à vérifier vos spams.',
    alreadyTitle: 'Vous êtes déjà sur la liste.', approvedTitle: 'Votre accès est déjà validé.', approvedText: 'Votre compte est prêt : vous avez reçu un e-mail avec un lien pour l’activer et choisir votre mot de passe. Pensez à vérifier vos spams.', close: 'Fermer',
  },
}
export type Dict = typeof fr
export default fr
