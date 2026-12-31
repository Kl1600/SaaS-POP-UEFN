# Ce qu'on sait du vrai UEFN

Faits vérifiés sur le vrai UEFN (pas sur un faux serveur), avec la date du test. Ajoutez en bas de la section
concernée ; corrigez une ligne fausse en le disant.

## Serveur MCP d'UEFN (testé le 16-17/11/2026, projet VaultRush)

- Adresse : `http://127.0.0.1:8000/mcp`, protocole MCP `2025-06-18`, réponses JSON (pas de flux SSE).
  À démarrer dans UEFN : Édition → Préférences de l'éditeur → Agentic Workflows → Model Context Protocol → Start Server.
- **Origine** : accepté sans en-tête `Origin` ou avec `http://localhost[:port]` / `http://127.0.0.1[:port]` ;
  **403** pour un site en ligne, `null` et `chrome-extension://…`. Une page POP hébergée ne peut donc pas piloter
  UEFN : il faut le relais local.
- **UEFN 44.00 (vu le 07/12/2026, #1029)** : `describe_toolset` n'existe plus. Les outils méta sont `list_toolsets`,
  `describe_toolsets { toolset_names: [..], include_schemas }` (rend `{toolsets: {nom: {tools: [{name, description,
  inputSchema}]}}, errors}`), `describe_tools { tool_names }` et `call_tool` (inchangé). Et `execute_python` ne rend plus
  la sortie de `print` (partie dans le journal LogPython) mais la **valeur de la dernière expression** du script ; les
  `import` hors du premier niveau, `time.sleep`, `subprocess.run` et `urllib.request.urlopen` sont refusés avant
  exécution. Le relais accepte les deux formes et enveloppe ses scripts (`envelopper_python`) : sortie capturée,
  rendue comme dernière expression.
- **UEFN 44.00, toolsets déplacés (vérifié avec le vrai UEFN le 08/12/2026, version 6.0.0-61084164, #999)** :
  - la compilation Verse `BuildAll` est dans `SolarisEditor.VerseSourceEditorSubsystem` (sans arguments ; rend
    `{returnValue: [{severity, code, message, filePath, span}]}`), plus dans `VerseToolset.VerseToolset` ;
  - les options d'appareils classiques `ListClassicDeviceOptions`, `SetClassicDeviceOption`,
    `GetClassicDeviceOptionValues` (mêmes arguments, `devicePath: { refPath }`) sont dans
    `CreativeDeviceTools.CreativeDeviceSubsystem` ; `ValkyrieFortniteToolset.DeviceToolset` n'existe plus ;
  - le relais ne décrit à la connexion que les toolsets de `USEFUL_TOOLSETS` (`link/src/mcpdriver.rs`) : un toolset
    renommé y est invisible, même s'il apparaît dans `pop-link diagnostic` (qui décrit tout). Vérifier avec
    `cargo test uefn_reel_roles -- --ignored --nocapture` dans `link/`, UEFN ouvert ;
  - **catalogue des appareils** : les appareils sont des assets « PID_… » (`FortPlaysetItemDefinition`) rangés dans
    des plugins (`/CreativeCoreDevices/SetupAssets/PID_Device_Button.PID_Device_Button`,
    `/CRD_SkydomeDevice/SetupAssets/PID_DaySequence_Device…`), invisibles pour l'ancien script de l'Asset Registry
    (Blueprints sous /Fortnite et /Game). `CreativeDeviceSubsystem.ListDeviceAssets { nameFilter }` les rend tous
    (228 sur TestPopHub, 0,1 s) : `displayName`, `assetPath.refPath`, `contentBrowserPath`
    (`/All/Fortnite/Devices/Logic/…`), `category`, `bIsVerseDevice` ;
  - un `PID_…` se pose toujours avec `EditorAssetLibrary.load_asset` + `spawn_actor_from_object` (Day Sequence →
    `BP_DaySequenceModifier_Device_C`), puis se règle avec `ListClassicDeviceOptions` (62 options : `DayNightCycleTime`,
    `SunlightIntensity`, `SunlightColor`, `SunlightRotationX/Z`, `FogDensity`, `FogColor`, `SkylightColor`,
    `SkyGradient…`) ;
  - les réglages `@editable` des appareils Verse (`ListDeviceProperties`, `GetDeviceProperties`, `SetDeviceProperty`)
    n'ont plus d'outil : passer par `ObjectToolset` sur le sous-objet `Script` (#1082).
- Avant UEFN 44.00 : `tools/list` ne renvoyait que 3 outils méta : `list_toolsets`, `describe_toolset`, `call_tool`. Les vrais outils
  sont dans 62 toolsets (854 outils) et s'appellent par
  `call_tool { toolset_name, tool_name (nom court), arguments }`. Le nom complet en `tool_name` est refusé.
- Les résultats arrivent enveloppés : `{"returnValue": …}`. Une erreur revient avec `isError: true` et un texte.
- Positions : les outils prennent et renvoient les coordonnées natives du moteur (X avant, Y droite, Z haut),
  pas les coordonnées LUF affichées dans l'éditeur.

## Outils utilisés par pop-link (`link/src/mcpdriver.rs`)

| Rôle | Toolset · outil | Arguments |
|---|---|---|
| Python | `editor_toolset.toolsets.python_scripting.PythonScriptingTools` · `execute_python` | `script: { content, language: "Python" }` ; la sortie `print` revenait dans `returnValue` avant UEFN 44.00 ; depuis, c'est la dernière expression (le relais enveloppe ses scripts, #1029) |
| Compiler | `VerseToolset.VerseToolset` · `BuildAll` | aucun ; renvoie une liste `{severity, code, message, filePath, span}` |
| Session | `ValkyrieFortniteToolset.SessionToolset` · `GetSessionStatus`, `PushChanges` | `PushChanges { bVerseOnly }` ; statut `Disconnected` sans session |
| Options classiques | `ValkyrieFortniteToolset.DeviceToolset` · `ListClassicDeviceOptions`, `SetClassicDeviceOption` | `devicePath: { refPath }`, `optionName`, `value` (une des `allowedValues`) |
| Réglages Verse | même toolset · `ListDeviceProperties`, `GetDeviceProperties`, `SetDeviceProperty` | `device: { refPath }` ; `value` encodée en JSON |
| Archivage | `ValkyrieEditor.ValkyrieRevisionControl` · `CheckIn` | `description` ; enregistre tout puis archive **toutes** les modifications en attente |

## Pièges

- `BuildAll` : lignes et colonnes **comptées à partir de 0** ; chemins Verse `/<id du projet>/x.verse`, qui
  correspondent à `Content/x.verse` sur le disque.
- Une suppression d'acteurs par Python (`destroy_actors`, même dans `ScopedEditorTransaction`, ou
  `delete_selected_actors`) **n'entre pas** dans l'historique d'annulation d'UEFN : Ctrl+Z ne la rattrape pas.
  Restauration fiable : `TypedElementCommonActions().copy_selected_elements_to_string(selection)` avant de
  supprimer, puis `paste_elements_from_string(...)` (même nom, position, dossier, options ; nouvel identifiant).
- La liste d'acteurs lue par Python ne contient pas les options des appareils : elles se lisent une par une.
- `unreal.Paths.project_dir()` renvoie `../../../FortniteGame/`, pas le dossier du projet ; le chemin du monde
  (`get_editor_world().get_path_name()`) contient le nom de la map.
- Projet de test : VaultRush, Lore actif (`GetRevisionControlStatus`), 1 175 acteurs, un seul appareil Verse, sans
  réglage `@editable`.

## UEFN 44.00 : réglages @editable par `ObjectToolset` (testé le 13/12/2026, GrassCutter, #1082)

- `EditorToolset.ObjectToolset.GetProperties { instance: { refPath: <appareil> }, properties: ["Script"] }` →
  `{"Script": {"refPath": "<appareil>.herbe_coupe_0"}}` ; `null` si le Verse du projet n'est pas compilé.
- `GetPropertySchema { instance: <Script> }` → `{nom: {type}}` : `number`, `integer`, `boolean`, `array` (`items`),
  référence → `{"type": "object", "title": "/Script/Engine.Actor"}` ou la classe Verse (`/<projet>/_Verse.dangers_tondeuse`).
  Les noms gardent leur casse Verse (`casesParCote`), contrairement à l'ancien `ListDeviceProperties`.
- `GetProperties { instance: <Script>, properties: [noms] }` → valeurs ; une référence vaut `{"refPath": …}` ou `null`,
  un tableau de références une liste de `{refPath}`. `properties: []` renvoie `{}` : il faut donner les noms.
- `SetProperties { instance: <appareil>, values: "{\"Script\": {nom: valeur}}" }` (JSON dans une chaîne, sur l'appareil,
  pas sur le Script) → `true`. Une référence s'écrit `{"refPath": "<id>"}`, `{"refPath": null}` l'efface.
- Python voit aussi le sous-objet : `acteur.get_editor_property('script')` (classe Verse `herbe_coupe`).
- POP (relais) : `get_actor` rend les références par l'identifiant de l'acteur ; `update_actors` `props` accepte
  ces identifiants et des nombres en texte (« 0,2 ») ; un nom inconnu est refusé avant l'envoi.
- Références et sous-objets (testé le 13/12/2026, GrassCutter, #1303) :
  - un lien vers un **autre appareil Verse** (`Dangers : dangers_tondeuse`) s'écrit avec le chemin de l'**acteur**
    (`{"refPath": "<id acteur>"}`) et se relit pareil ; un acteur d'une autre classe est refusé (« is not a
    dangers_tondeuse ») ;
  - un tel lien **ne se vide pas** par l'API : `null`, `{"refPath": null}`, `""`, `ResetProperties` et Python
    `set_editor_property('__verse_0x…_Dangers', None)` répondent sans erreur mais gardent l'ancien lien ;
  - un tableau de structs ou de classes `<concrete>` (`[]terrain_dangers`) contient des **sous-objets instanciés**
    (`<Script>.__verse_0x7E1A71B9_Terrains___verse_0x7E1A71B9_Terrains`) : leurs champs se lisent et s'écrivent avec
    ces chemins comme `instance` (`SetProperties` directement sur le sous-objet) ; les chemins pointés (`terrains[0].x`)
    sont refusés (« paths do not cross object references ») ;
  - **pas de nouvel élément** par l'API : `{"refPath": "/<projet>/_Verse.terrain_dangers", …}` est refusé (« expected
    shape: existing terrain_dangers ») ; on ajoute un élément dans le panneau Détails ;
  - noms internes (T3D, Python) : `__verse_0x<hash>_<NomVerse>` ; Python ne trouve pas les noms Verse simples.

## Réglages @editable d'un appareil Verse (testé le 18/11/2026, projet TestPopHub, #6)

- Appareil de test `pop_test_device` : `@editable` `Nombre : int`, `Actif : logic`, `Texte : string`,
  `Bouton : button_device`.
- `ListDeviceProperties { device: { refPath } }` renvoie un schéma JSON dont les **noms sont en minuscules**
  (`nombre`, `actif`, `texte`, `bouton`) : `int` → `"type": "integer"`, `logic` → `"boolean"`, `string` → `{}` (aucun
  type), référence → `"type": "object"` avec `refPath`.
- `GetDeviceProperties` exige `propertyNames` (liste) et renvoie un objet `{ "nombre": 3, "actif": true,
  "texte": "bonjour", "bouton": null }` ; une référence vide vaut `null`.
- `SetDeviceProperty { device, propertyName, value }` : `value` est du **JSON dans une chaîne** (`"7"`, `"false"`,
  `"\"salut\""`, `{"refPath": "…"}`).
- **UEFN arrondit sans prévenir** : `2.5` envoyé à un `int` devient `2`. POP refuse donc lui-même une valeur qui
  change de type (`check_prop_type` dans `server/src/uefn.rs`).
- Une référence invalide est refusée par UEFN (texte anglais) ; POP l'affiche en français et garde le texte brut
  dans le journal.
- Un appareil Verse ne se pose pas par Python (`spawn_actor_from_class` refuse une `VerseClass`) : il se glisse
  depuis le Content Browser (`<projet> Content → CreativeDevices`).
- Python renvoie `None` comme dossier d'un acteur sans dossier : l'Organiseur affiche un dossier « None »
  (à corriger dans `link/src/mcpdriver.rs`).

## Session de test (testé le 18/11/2026, projet TestPopHub, #5)

- `SessionToolset` : `GetSessionStatus` (`Connected` / `Disconnected`), `GetGameState` (`Running`…),
  `PushChanges { bVerseOnly }`, `StartSession`, `StopSession`, `StartGame`, `StopGame`, et surtout
  **`GetVerseOutput { pattern, maxResults, cursor }`** : il lit les `Print` et les erreurs Verse de la session
  (horodatage, fichier, ligne, `runId` de la partie). Pratique pour vérifier un envoi sans regarder l'écran.
- `PushChanges` **relance les appareils Verse dans la même partie** (même `runId`, `OnBegin` rejoué) : un `Print`
  modifié s'affiche sans relancer la session.
- `bVerseOnly: true` suffit quand seul le Verse a changé : **12 s** contre **78 s** pour un envoi complet (recuisson
  des assets). L'éditeur Verse de POP l'utilise ; le bouton « Envoyer en session » de l'Organiseur fait un envoi
  complet, nécessaire pour une modification d'acteur ou de réglage.
- Sans session, `GetSessionStatus` répond `Disconnected` : pop-link refuse avant d'appeler `PushChanges`.
- L'éditeur de code (Monaco) de POP ne reçoit pas la saisie quand le navigateur qui l'affiche est caché : pour un
  test piloté, garder la page visible.

## Lancer la session de test par un agent (#803, **pas encore vérifié sur le vrai UEFN**)

- Constaté le 29/11/2026 (Kl1600, GrassCutter, Forge 0.3.49) : `write_file`, `compile`, `actor_update`, `save_level`
  puis `StartSession` ; environ 95 s plus tard UEFN coupe la connexion (`os error 10054`) puis se ferme. Sur TestPopHub
  (petit projet, 21/11) le même appel avait marché en 1 min 40.
- `StartSession` est un outil **synchrone** du `SessionToolset` : la requête MCP reste ouverte pendant tout le lancement
  et l'éditeur est occupé. Hypothèse (non vérifiée) : une autre requête au même moment fait tomber UEFN. Avant #803,
  pendant ce temps, Forge continuait d'envoyer des `ping` et, avec plusieurs projets reliés, le script Python de
  détection du projet ouvert (toutes les 15 s) ; le client HTTP coupait aussi toute requête à 180 s.
- Façon de faire du relais depuis #803 : `GetSessionStatus` d'abord (`Connected` → rien n'est relancé) ; un seul
  lancement à la fois ; **aucune autre requête** de Forge vers UEFN pendant le lancement et 10 s après (tous projets
  reliés) ; délai de 290 s pour `StartSession` (le serveur attend 300 s) ; si la connexion tombe, l'erreur dit
  qu'UEFN s'est fermé pendant le lancement.
- Pas d'API Python connue pour lancer la session en différé (commande « Lancer la session » de l'éditeur) : on reste
  sur `StartSession`. Si UEFN plante encore : lancer la session à la main depuis UEFN sur la même map pour savoir si
  le plantage vient de la map ou de l'appel par MCP, et noter le résultat ici.

## Archivage Lore (testé le 18/11/2026, projet TestPopHub, #4)

- `CheckIn { description }` enregistre tout puis archive **toutes** les modifications en attente en une révision ;
  le message saisi dans POP (préfixé `#N` si une tâche est liée) apparaît tel quel dans l'historique Lore d'UEFN.
- Sans modification en attente, `CheckIn` répond `CheckIn: there is nothing to check in.` : POP affiche « Rien à
  archiver : aucune modification en attente dans Lore. »
- `GetRevisionControlStatus` : `bHasChangesToCheckIn` passe à `false` après l'archivage et `revision` change. Les
  champs `branch` / `revision` changent aussi quand des modifications sont en attente (un identifiant `01a1…`
  apparaît, puis la branche principale revient après l'archivage) : ce n'est pas un archivage.
- Deux projets du même compte ont le même `remote_url` et la même `identity` dans `.lore/config.toml`, mais un
  `.lore/id` différent : c'est `id` qui identifie le dépôt.
- **Réouverture d'UEFN** : le serveur MCP répond **avant** que le projet soit chargé (`CheckIn: no project is
  currently open.` pendant environ 2 min 30, même pour un petit projet). POP garde l'action en attente et réessaie
  toutes les 20 s pendant 10 minutes.
- Une session MCP ne survit pas au redémarrage d'UEFN (`Missing required Mcp-Session-Id header`) ; `ping` passe
  pourtant sans session. pop-link refait donc une connexion complète (initialize) au lieu de se fier au `ping`.

## Parcours complet de l'éditeur Verse (testé le 18/11/2026, projet TestPopHub, #7)

- `BuildAll` donne l'étendue exacte d'une erreur (`span.startLine/startCharacter/endLine/endCharacter`, à partir de
  0) : `Printt` ligne 20 → `startLine 19, startCharacter 8, endCharacter 14`. POP souligne maintenant cette étendue
  (avant : toujours 40 caractères).
- « Envoyer à UEFN » avec session et Lore cochés : écriture, compilation, session (Verse seul) et archivage en
  **38 s** ; le `Print` modifié arrive en jeu et la révision porte le message `#N …`.
- « Revenir à cette version » réécrit le fichier sur le disque puis recompile dans UEFN.
- Deux comptes dans le même fichier (onglets `127.0.0.1` et `localhost`, cookies séparés) : chacun voit la saisie de
  l'autre et sa présence dans l'onglet du fichier.

## Poser un appareil (testé le 21/11/2026, projet TestPopHub, #81)

- `place_device` par `asset` : `EditorAssetLibrary.load_asset` veut le chemin **de la classe** de l'appareil, avec
  `_C` (ex. `/CRD_PlayerSpawn/BP_Creative_Player_Spawner_Prop.BP_Creative_Player_Spawner_Prop_C`) ; le chemin du
  paquet seul (`/CRD_PlayerSpawn/BP_Creative_Player_Spawner_Prop`) répond « Asset introuvable ». Le chemin de classe
  d'un acteur se lit par `a.get_class().get_path_name()`.
- Par `like` (copie d'un appareil du niveau) : nom, dossier et position appliqués ; un Spawn Pad copié crée aussi
  son `FortPlayerStartCreative`, que la suppression du Spawn Pad retire avec lui.
- Annulation depuis le journal (humain) : l'appareil disparaît du niveau. Annulation par une IA (`undo_action`) :
  rien n'est supprimé avant la validation d'un humain (`/api/approvals/{id}/approve`).

## Interface de jeu (HUD, menus) créée par une IA (recherche puis test du 21/11/2026, projet TestPopHub, #115)

- Un Widget Blueprint (UMG) se crée par Python (`AssetTools.create_asset` + `WidgetBlueprintFactory`, à vérifier dans
  UEFN) et s'affiche depuis le Verse par `Assets.digest.verse` (`PlayerUI.AddWidget(Dossier.WBP_X{})`), mais **ne se
  pilote pas** : un champ ajouté par `VerseFieldsToolset.AddVerseField` (MCP ou Python) est listé mais n'arrive pas
  dans la classe Verse générée (bug signalé sur le forum Epic, nov. 2026). Construire l'arbre de widgets par script
  reste mal documenté.
- Choix de POP : `create_widget` génère un **appareil Verse** (`Content/POP_UI/pop_ui_<nom>.verse`) qui construit l'interface
  avec l'API UI de Verse (`canvas`, `text_block`, `button_loud`) : texte, compteur par joueur, bouton qui active un
  appareil. Après compilation il est dans le Content Browser et se pose comme un appareil. À revoir quand les champs
  Verse des widgets UMG marcheront.
- À vérifier au premier test : compilation des trois modèles, le compteur qui monte, le bouton qui rend la souris
  (`ui_input_mode.All`) puis la retire à la fermeture.
- Testé : le Verse **hors de `Content/`** (ex. `POP_UI/` à la racine du projet) n'est pas compilé, sans aucune
  erreur ; dans `Content/POP_UI/`, l'appareil apparaît comme `POP_UI-pop_ui_score` (`ListDeviceAssets`).
- Un appareil Verse se pose par `DeviceToolset.PlaceDevice { assetPath: { refPath: "/<projet>/_Verse.POP_UI-pop_ui_score" } }`
  (Python refuse). Posé, sa classe est `VerseDevice_C` ; **sa classe Verse est celle de
  `actor.get_editor_property('script')`** : pop-link la remonte dans `verse_class`.
- Un appareil posé pendant une session n'apparaît en jeu qu'après un envoi **complet** (`PushChanges { bVerseOnly: false }`) :
  le compteur « Score 0 » s'affiche alors en haut de l'écran.

## Importer un fichier (testé le 21/11/2026, projet TestPopHub, #90)

- `AssetImportTask` (automated, `replace_existing=False`) : PNG → `Texture2D`, WAV → `SoundWave`, FBX → `StaticMesh`
  **plus un matériau par matériau du fichier** (6 pour le cube de test), tous dans le dossier choisi.
- Le contenu du projet est monté sous le **nom du monde** (`get_editor_world().get_path_name().split('/')[1]`), ici
  un identifiant (`/44f07e39-…/`), pas sous le nom du dossier du projet : `/TestPopHub/POP` n'importe rien.
  Depuis #1252, le relais ramène un dossier `/<nom du projet>/…` (ou relatif, `POP/…`) sous cette racine et refuse
  toute autre racine avec un message clair. Juste après un import raté, UEFN répond « running a slow task » à tout
  appel (rien n'est fait) : le relais attend et réessaie l'import jusqu'à 60 s (10/12/2026, GrassCutter, #98).
- `find_package_referencers_for_asset` : un acteur posé dans le niveau apparaît comme
  `/<projet>/__ExternalActors__/<map>/…` ; les matériaux d'un FBX sont « utilisés par » son mesh. Pour annuler un
  import, on ignore les références internes au lot et on retire le mesh avant ses matériaux.
- `EditorAssetLibrary.delete_directory` retire un dossier vide du Content Browser ; le dossier reste sur le disque
  jusqu'à ce qu'on le supprime.

## Modèles 3D faits par Blender : formats et limites d'import (#351, d'après la documentation d'Epic, **pas encore vérifié sur le vrai UEFN**)

- Testé (#90) : FBX → `StaticMesh` + un matériau par matériau du fichier ; PNG → `Texture2D`.
- Documentation d'Epic (page « Importing Assets in UEFN ») : le FBX passe par les options d'import FBX, avec les
  mêmes restrictions que l'import FBX d'Unreal (FBX 2020.2) ; les autres formats (dont glTF/GLB) passent par
  **Interchange**. Le relais n'accepte pas encore `.glb`/`.gltf` à l'import (`IMPORT_EXT`, link/src/lib.rs) : à
  ajouter quand l'import d'un GLB sera vérifié.
- Budgets conseillés par Epic (« Fortnite-ready assets ») : petit objet ≤ 1 000 sommets ; LOD0 de 400 à 9 000
  polygones selon la taille et la complexité. Le validateur de mesh d'Epic avertit au-delà de 30 000 sommets (#325).
- Import GLB prêt dans le relais (#563), désactivé par défaut. Pour le vérifier : fermer Forge, lancer
  `setx POP_IMPORT_GLB 1` dans une invite de commandes, rouvrir Forge, importer un `.glb` (Outils → Blender, essai
  → le fichier produit, ou `import_asset` d'un agent) dans une copie de projet ; noter ici le résultat (asset créé,
  matériaux, échelle), puis `setx POP_IMPORT_GLB ""` pour revenir. S'il marche, une issue l'active par défaut.
- À vérifier sur le vrai UEFN (benybens, copie de projet) : import d'un GLB produit par Blender (Interchange),
  taille maximale de texture, échelle (Blender en mètres, UEFN en centimètres : facteur 100 à l'export FBX).

## Cotes et budgets pour modéliser (#958, #959, documentation d'Epic lue le 01/12/2026, **pas encore vérifié sur le vrai UEFN**)

- « Fortnite-ready assets » : 1 unité = 1 cm, Z en haut, grille de 512 cm, joueur de 192 cm ; budgets LOD0 (polygones)
  simple 400 / 900 / 2 500, moyen 700 / 2 000 / 6 000, complexe 1 200 / 4 000 / 9 000 (petit / moyen / grand) ;
  collision obligatoire, formes convexes `UCX_<mesh>_01`, 10 au plus ; textures en puissance de 2, 2K au plus ; un
  matériau par mesh de préférence ; LOD : chacun la moitié du précédent.
- « Architectural modeling guidelines » : mur 512 × 24 × 384 cm (demi 192, quart 96), sol 512 × 512 × 24, escalier
  et toit 512 × 512 × 384 ; sommets LOD0 max d'un mur 700 / 1 400 / 2 000, d'une porte 400 / 900 / 1 500.
- Import par `AssetImportTask` automatique (options par défaut) : **vérifié le 07/12/2026** (UEFN 44.00, TestPopHub,
  13 pièces du kit cartoon de #1021) : un StaticMesh par objet, aux dimensions de Blender, et les `UCX_` reconnus comme
  collision (une forme convexe dans le mesh). UEFN crée aussi un `EntityPrefab` nommé `<mesh>1` à chaque import. L'export
  de POP inverse Y : un point (x, y) du script Blender arrive en (x, -y) dans le niveau.
- Exemples bpy vérifiés hors Forge (Blender 5.2.5 LTS en module, et 4.5.17 avant #964) par `tools/blender_exemples.py` :
  dimensions, triangles, glTF relu ; l'enveloppe par le test `enveloppe_avec_blender` du relais (`POP_BPY_PYTHON`).

### Blender 5.2 LTS dans Forge (#964, 02/12/2026, testé en local avec bpy 5.2.5, **pas sur le vrai Windows**)
- Version fixée `5.2.5` (5.2 LTS, juillet 2026, support 2 ans) : zip `download.blender.org/release/Blender5.2/
  blender-5.2.5-windows-x64.zip`, empreinte lue au téléchargement dans `blender-5.2.5.sha256` publié à côté (pas
  d'empreinte écrite dans le code). Installée dans `<disque choisi>\5.2.5\` ; un dossier `4.5.x` complet au même
  endroit → Forge propose « Mettre à jour » sur le même disque (`emplacement.txt` gardé) et n'efface pas l'ancienne.
- bpy 5.2 en module : Python **3.13** exactement (`pip install bpy==5.2.5` dans un venv 3.13).
- Changements d'API qui touchent POP : un nouveau matériau et un nouveau **monde** ont leurs nœuds d'office
  (`use_nodes` déprécié, retiré en 6.0) ; le monde neuf ignore `world.color` (fond à 0,05) : l'enveloppe règle le
  nœud Background, sinon l'aperçu sort plus sombre. EEVEE s'appelle `BLENDER_EEVEE` (`BLENDER_EEVEE_NEXT` en 4.2-4.5).
  Sans changement : export glTF et FBX (mêmes options), `to_mesh`/`loop_triangles`, `bpy.ops` utilisés, EXR 16 bits
  d'AutoVAT (mêmes résultats qu'en 4.5).
- Les 5 exemples : mêmes dimensions et triangles qu'en 4.5 (104, 84, 540, 72, 320).

### Textures cuites ou peintes avec le modèle (#972, 02/12/2026, testé en local avec bpy 5.2.5, **pas sur le vrai UEFN**)
- L'enveloppe (`pop_textures`, appelée par l'export FBX de POP avant `export_scene.fbx`) enregistre chaque image d'un
  nœud Image Texture des matériaux exportés en `T_<nom>.png` dans TRAVAIL (4096 px au plus, avertit hors puissance de
  deux) et la fait pointer dessus : le FBX cite `T_<nom>.png` en chemin relatif (`RelativeFilename`), le GLB l'embarque.
  Image empaquetée : enregistrée puis dépaquetée. Une image cuite non branchée dans le matériau n'est pas gardée.
- Galerie : `T_*.png` à côté du FBX (`infos.json` → `textures`) ; bibliothèque : à côté du FBX dans l'asset dossier.
- Import : le FBX d'abord (UEFN crée peut-être les textures et les relie en lisant le FBX, options par défaut), puis
  chaque `T_*.png` dans le même dossier, sauté si un asset du même nom y est déjà. **À vérifier (benybens, copie de
  projet)** : le matériau créé par l'import du FBX affiche-t-il la texture ? une texture en double (`T_x_1`) ?
  Sinon l'import rend une `consigne` (brancher la texture dans le matériau à la main).

## Décor : meshes, réglages de l'île, mesh en Verse (testé le 23/11/2026, projet TestPopHub, UEFN 43.12, #148)

**Toolsets repérés** (62 au total) :
- `EditorToolset.LevelToolset` : `AddToSceneFromAsset` / `AddToSceneFromClass` (poser), `ReplaceActorsWithAsset`,
  `SetActorFolder`, `RemoveFromScene`, `TraceWorld`, dossiers, data layers.
- `EditorToolset.StaticMeshToolset` : `ImportFile` (FBX, OBJ, glTF → StaticMesh), `GetBounds`, matériaux, LOD,
  collisions, Nanite. `EditorToolset.ActorToolset` : transformations, labels, composants.
- `ValkyrieToolset.EntityToolset` / `PrefabToolset` (Scene Graph : entités, composants, prefabs Verse),
  `PCGToolset`, `geometry_toolset.geometry_ops.GeometryTools` (hors périmètre de #148).
- **Aucun toolset Landscape ni « île »** : les réglages de l'île passent par `DeviceToolset` (voir plus bas).

**Poser un mesh** (`place_mesh`, action relais `mesh_spawn`) : `EditorActorSubsystem.spawn_actor_from_object` avec
un `StaticMesh` crée un `FortStaticMeshActor`, puis position, rotation et `set_actor_scale3d`.
- Formes de base disponibles dans UEFN : `/Engine/BasicShapes/Plane|Cube|Sphere|Cylinder|Cone`, toutes de **1 m**
  (le plan : 1 m × 1 m, épaisseur nulle). Plan de 20 m × 20 m = échelle `[20, 20, 1]` (vérifié : bornes 2 000 cm).
- Un mesh importé (`StaticMeshToolset.ImportFile` ou `import_asset`) se pose de la même façon à sa taille d'origine
  × l'échelle (OBJ de 2 m, échelle 2 → 4 m vérifié).
- L'annulation supprime l'acteur créé (`actor_delete`), comme `place_device`.

**Réglages de l'île** : ce sont les options d'un appareil classique, `IslandSettings0`
(`Device_ExperienceSettings_V2_UEFN_C`, chemin `…:PersistentLevel.IslandSettings_0`). `ListClassicDeviceOptions`
en rend **287** avec valeur actuelle et valeurs permises (réponse de 177 Ko) ; `MaxPlayers` accepte 1 à 16, puis
20, 24, 30, 32, 40, 48, 50, 60…100. `set_island_settings` vérifie nom et valeur, puis passe par `actor_update`
(`SetClassicDeviceOption`) : 16 → 12 puis annulation → 16 vérifiés dans UEFN.

**Un mesh importé utilisable par le Verse, sans manipulation** : avec le Scene Graph activé (par défaut sur
TestPopHub : `EnableSceneGraph` dans le `.uplugin`), chaque StaticMesh du projet apparaît dans
`Assets.digest.verse` comme un composant `NomDuMesh := class(mesh_component)` (et `NomDuMesh_asset:mesh`) dans le
module de son dossier. Testé en session : ce Verse fait apparaître le mesh importé `POP_TEST/POP_Bloc`, et le
`Print` est arrivé sans erreur :
```verse
if (Racine := GetSimulationEntity[]):
    E := entity{}
    Racine.AddEntities(array{E})
    E.AddComponents(array{POP_TEST.POP_Bloc{Entity := E}})
    E.SetGlobalTransform(transform{Translation := vector3{Forward := 0.0, Left := 0.0, Up := 400.0}})
```
(`using { /Verse.org/SceneGraph }`, `{ /Verse.org/SpatialMath }`, `{ /Verse.org/Simulation }`). Le Verse
compilé, le digest se met à jour à la compilation suivante (`BuildAll`).

**Ce qui ne marche pas** : un blueprint créé en Python avec pour parent `BuildingProp` (mesh réglé sur le CDO,
compilé, enregistré) **n'apparaît pas** comme `creative_prop_asset` dans le digest, donc `SpawnProp` ne peut pas
l'utiliser. Pas d'outil `make_prop` : la voie Scene Graph ci-dessus suffit. Pour `SpawnProp` (ancienne API), il
faut un prop de la galerie Fortnite (`creative_prop_asset` du digest Fortnite), pas un mesh importé.

## Ouvrir UEFN sur un projet sans le launcher Epic (constat de benybens du 26/11/2026, UEFN 43.12, #402)

- **Exécutable** : manifestes `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item`, entrée
  `AppName = Fortnite_Studio` (`InstallLocation` + `LaunchExecutable`, par exemple
  `E:\Fortnite\FortniteGame\Binaries\Win64\UnrealEditorFortnite-Win64-Shipping.exe`). Lancé sans argument, il se
  connecte seul au compte Epic quand le launcher tourne en fond.
- **Nouveau launcher Epic (« eglv2 », constat du 17/12/2026, UEFN 44.10, #1335)** : il reprend les manifestes
  ci-dessus dans `%LOCALAPPDATA%\com.epicgames.eglv2\import-scan\v1-items` et **supprime** le dossier
  `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests`. Les installations sont dans
  `%LOCALAPPDATA%\com.epicgames.eglv2\installations.jsonl` : une ligne d'en-tête, puis une ligne JSON par écriture
  (`installationId`, `complete`, `dir`, `artifactId`, `launchExecutable`, `version`) ; une installation y revient à
  chaque mise à jour, la dernière ligne compte. UEFN : `artifactId = Fortnite_Studio`. Forge lit ce fichier d'abord,
  puis les anciens manifestes.
- **Projet présélectionné** : UEFN ignore le `.uefnproject` passé en argument et `LastProjectFileName`. Il
  présélectionne le projet dont `LastOpenedTime` est le plus récent dans
  `%LOCALAPPDATA%\UnrealEditorFortnite\Saved\Config\WindowsEditor\VK_Projects\<projectId>.ini`, section
  `[/Script/ValkyrieEditor.ValkyriePerProjectUserConfig]`, heure UTC au format `2026.11.26-15.21.51`.
  `<projectId>` = `bindings.projectId` du `.uefnproject`.
- **Reste un clic** : UEFN reste sur l'écran de choix avec le bon projet présélectionné ; il faut cliquer « Lancer ».
  `bStartupWithLastProject=True` n'y change rien ; le serveur MCP tourne déjà sur cet écran mais aucun toolset
  n'ouvre un projet.
- **Ce que fait Forge** (« Ouvrir dans UEFN », #402) : met `LastOpenedTime` à l'heure actuelle (seule ligne
  modifiée, section créée si besoin), lance l'exécutable, puis dit de cliquer « Lancer ». Rien si UEFN est déjà
  ouvert.
- **UEFN 44.10 (23/12/2026, #1376)** : l'écran de choix est l'accueil (« Home », Recent Projects) ; le projet présélectionné
  s'ouvre d'un double-clic, il n'y a plus de bouton « Lancer ». « Load on Startup » propose « Home Panel » ou « Most
  Recent Project » (pas testé avec le lancement par Forge).
- **Accueil ou projet ouvert ?** Le serveur MCP répond dans les deux cas. Sur l'accueil, le monde est
  `/Temp/Untitled_0.Untitled`. Projet ouvert : la racine `/<module>` est montée (`get_sub_paths('/', False)` de l'Asset
  Registry), où `<module>` est une clé de `bindings.modules` du `.uefnproject`, **pas** `bindings.projectId`
  (`link/src/ouvert.rs`).
- **Projet non relié ouvert (#1379)** : un module inconnu est monté et aucun de ceux des projets reliés ne l'est ; le relais
  dit « autre projet » et refuse les actions. Une copie de projet garde les modules de l'original : elle n'est pas
  distinguée de lui (testé avec un faux UEFN, pas avec le vrai).
- **Pas encore testé** : le lancement quand le launcher Epic est fermé (critère 6 de #402).

## Blockout en un seul script et instantané par différences (#686, **pas encore mesuré sur le vrai UEFN**)

- `blockout` et `scatter_props` : tous les éléments dans un seul `execute_python` (`PY_LOT`), dans une `ScopedEditorTransaction`. Si un élément échoue, le script retire ceux déjà posés et renvoie `ECHEC=<n>|<message>`.
- Après une action, le relais renvoie `changed` (fiches des acteurs créés ou modifiés, `PY_IDS`) et `removed` au lieu de tout le niveau (`actors`). Le serveur les fusionne dans `uefn_state.actors` (`fusionner`, `server/src/uefn.rs`). Un relais plus ancien renvoie encore `actors`, toujours accepté.
- `update_actors` ne lit plus que les classes des acteurs visés.
- Testé le 29/11/2026 avec un faux module `unreal` seulement (100 éléments, 50e invalide → rien ne reste). **À mesurer** sur un PC Windows avec UEFN : durée d'un blockout de 100 éléments et d'un `update_actors` sur 20 acteurs, avant (Forge 0.3.44) et après (0.3.45).

## Couleur unie d'un mesh de blockout (#667, **vérifié avec le vrai UEFN le 29/11/2026**)

- `place_mesh` avec `color` : le relais crée une `MaterialInstanceConstant` par couleur dans `/<projet>/POP/Blockout/`
  (`MI_Blockout_<rôle>` ou `MI_Blockout_<RRGGBB>`), parent `/Engine/BasicShapes/BasicShapeMaterial`, paramètre vecteur
  **`Color`**, puis l'applique à chaque emplacement de matériau du `StaticMeshComponent`.
- Python d'UEFN : `AssetToolsHelpers.get_asset_tools().create_asset(nom, dossier, MaterialInstanceConstant,
  MaterialInstanceConstantFactoryNew())`, `MaterialEditingLibrary.set_material_instance_parent` /
  `set_material_instance_vector_parameter_value` / `update_material_instance`, `EditorAssetLibrary.save_loaded_asset` :
  tous exposés et fonctionnels.
- `Color` attend du **linéaire** : le relais convertit le sRGB de la palette (`#454B55` → 0,0595 / 0,0704 / 0,0908).
  Relu dans UEFN : valeurs identiques au calcul.
- Testé sur GrassCutter : deux cubes `mur` partagent la même `MI_Blockout_mur` (pas de second matériau), `#FF8800`
  donne `MI_Blockout_FF8800` (1 / 0,246 / 0). Tout a été retiré ensuite (acteurs, matériaux, dossier).
- Piège : un matériau supprimé reste en mémoire jusqu'au ramasse-miettes et bloque son nom ; le relais essaie alors
  `_2`, `_3`… Un `MI_Blockout_zz` sans parent (création interrompue par un test précédent) a été vu : le relais règle
  de nouveau un matériau trouvé sans parent.
- Le serveur se sert du script tel quel par `execute_python` du toolset
  `editor_toolset.toolsets.python_scripting.PythonScriptingTools`. La pose par un Forge 0.3.50 installé (relais
  reconstruit) reste à refaire une fois l'installateur publié.

## Photo de l'île sans vue 3D active (#715, **vérifié avec le vrai UEFN le 07/12/2026, voir #1040**)

- Constaté le 29/11/2026 : `UnrealEditorSubsystem.get_level_viewport_camera_info()` rend `None` quand aucune vue 3D du niveau n'est active (onglet Verse au premier plan, vue jamais cliquée…). `take_high_res_screenshot` a besoin de cette vue.
- Secours dans `PY_CAPTURE` : `SceneCapture2D` posé le temps de la photo, `RenderingLibrary.create_render_target2d` (RGBA8), `capture_source = SCS_FINAL_COLOR_LDR`, `capture_scene()`, `RenderingLibrary.export_render_target`, puis l'acteur est retiré. À confirmer : ces appels sont-ils exposés dans le Python d'UEFN, et l'export donne-t-il bien un PNG (le relais accepte aussi un `.png` ajouté au nom) ?
- Si le secours échoue, l'erreur dit d'ouvrir Fenêtre > Viewports > Viewport 1 et de cliquer dans la vue.

## Photo de l'île avec UEFN 44.00 : caméra de capture seulement (#1040, **vérifié avec le vrai UEFN le 07/12/2026**)

- `AutomationLibrary.take_high_res_screenshot` crée bien sa tâche (`AutomationEditorTask`) mais n'écrit plus aucun fichier,
  même après plusieurs minutes : `capture_island` expirait.
- La caméra de capture ci-dessus (#715) marche : 2 vues 1920 × 1080 en 0,6 s, lumière et ciel rendus, PNG écrit
  aussitôt. Depuis Forge 0.3.85, `PY_CAPTURE` ne passe plus que par elle ; la vue de l'éditeur n'est plus touchée.
- Une seule différence : pas d'icônes ni d'aides de l'éditeur, mais aussi pas de « vue jeu » à activer.

## Un acteur changé par Python n'est pas enregistré sans `modify()` (#763, **vérifié avec le vrai UEFN le 29/11/2026**)

- `set_actor_location` / `set_actor_rotation` / `set_actor_scale3d` par Python, même dans une `ScopedEditorTransaction`,
  **ne marquent pas** le paquet de l'acteur externe comme modifié : `EditorLoadingAndSavingUtils.get_dirty_map_packages()`
  reste vide. L'acteur bouge dans l'éditeur, mais Ctrl+S, le check-in Lore et Push Changes l'ignorent, et il revient à sa
  place à la réouverture d'UEFN. Vu sur GrassCutter : terrains et sol de l'île déplacés par les IA, absents en session
  puis perdus à la fermeture ; les acteurs **créés**, eux, sont restés (la création marque le paquet).
- `a.modify()` avant le changement marque le paquet (1 paquet modifié) ; `save_packages` le réécrit alors sur le disque.
  Le relais (`PY_PATCH`, `PY_POSER`, `PY_MESH`) appelle `modify()` sur l'acteur et son composant racine.
- Règle pour tout script Python qui change un acteur existant : `modify()` d'abord.

## Catalogue des props de Fortnite : scan, vignette, validation (#815, **vérifié avec le vrai UEFN le 30/11/2026**, projet GrassCutter, UEFN 6.0.0 Release-43.12)

- **Registre d'assets** : les props de la galerie sont des `BlueprintGeneratedClass` (pas `Blueprint`) et leur `asset_name`
  finit déjà par `_C`. Filtre : `ARFilter(class_paths=[…BlueprintGeneratedClass, …Blueprint], package_paths=["/Game"], recursive_paths=True)`.
  `EditorAssetLibrary.load_asset("<paquet>.<Nom>_C")` puis `spawn_actor_from_object` pose le prop.
- **Mesure** : bornes de l'acteur posé à 600 m de l'île (y = -60 000), relatives au pivot ; 3 bancs mesurés et retirés en 3 s.
- **Vignette** : `capture` marche seulement si la vue 3D d'UEFN est affichée à l'écran (UEFN réduit : aucune image en 60 s,
  `capture_island` compris). Cadrage retenu : recul = plus grande taille × 0,9 + 80 cm, 15° au-dessus, à 45°.
- **Validation par envoi en session** : un prop refusé bloque **tout** l'envoi. Le journal
  (`%LOCALAPPDATA%/UnrealEditorFortnite/Saved/Logs/UnrealEditorFortnite.log`, lu à partir de sa taille avant l'envoi) donne
  `Disallowed reference to <classe>` et l'acteur fautif ; la fenêtre « Unable to Refresh » se ferme par `WM_CLOSE`
  (sinon elle bloque tous les appels MCP). Essai : 3 bancs acceptés, `Mansion_Chandelier_01_C` refusé, fenêtre fermée, niveau propre.
- **Juste après « Lancer la session »**, l'envoi répond « The Refresh command is not currently available » : la session
  se charge encore. Réessayer une minute plus tard.
- Après un envoi réussi, la session garde les props d'essai (loin de l'île) jusqu'au prochain envoi ; l'éditeur, lui, est propre.

## Kits modulaires : blockout → pièces de construction (#817, **vérifié avec le vrai UEFN le 30/11/2026**, GrassCutter, UEFN 43.12)

- **Un seul script Python** pour tout le lot (`modular_build`) : 38 pièces ArtDeco posées en 0,25 à 0,36 s, 8 étages
  HLOD_City en 0,13 s (une pièce par appel prenait plus de 10 minutes pour des centaines de garde-corps sur Escape).
- **Indestructible** : `act.set_editor_property('can_be_damaged', False)` marche sur toutes les pièces essayées
  (relu ensuite à faux).
- **Masquer le blockout sans le supprimer** : `set_actor_hidden_in_game(True)`, `set_actor_enable_collision(False)`,
  `set_is_temporarily_hidden_in_editor(True)`, après `modify()` ; l'annulation remet les trois.
- **Porte** : la double porte `AD_Bank_DoubleDoor_Main_01_C` se pose avec la position, la rotation et l'échelle du
  mur-porte `AD_Bank_DoorWall_01_C` et tombe juste dans son encadrement.
- Pièces ArtDeco du kit (mur, mur-porte, porte, fenêtre AD_Window_01, sol, plafond Ceiling02_b, escaliers F et W)
  **acceptées à l'envoi en session** le 30/11 ; l'envoi avec la scène d'essai posée (38 pièces) passe aussi.
- Immeuble HLOD_City : un volume de 23 m × 15,4 m donne deux façades d'environ 11,5 m (échelle x 1,15) et 4 étages de
  3,85 m ; les fenêtres ne sont pas déformées.
- Essai : `cargo test plan_de_la_scene_d_essai -- --ignored` (serveur, écrit le plan) puis `kit_vrai_uefn` (relais).

## Blockout d'après le plan validé (#816, **vérifié avec le vrai UEFN le 30/11/2026**, GrassCutter)

- `mesh_lot` : un seul script pose tout le lot de formes de base (fonction `poser_mesh` partagée avec `mesh_spawn`) ;
  les 9 blocs du plan d'essai (2 zones, escalier, mur, repère, apparition, objectif, mezzanine) posés et retirés en 3 s.
- Une couleur de rôle (`sol`, `chemin`…) crée une fois `MI_Blockout_<rôle>` dans `/<projet>/POP/Blockout`, **gardé dans le
  projet** : l'essai sur le projet d'un humain s'est fait sans couleur pour ne pas y ajouter de matériaux.

## Habillage par zones (#818, **vérifié avec le vrai UEFN le 30/11/2026**, GrassCutter)

- 42 props (place de 30 × 30 m et bureau de 8 × 6 m) posés en 0,3 s par la pose par lot des kits modulaires ; envoi en
  session accepté ; annulation : tout retiré d'un coup.
- **`CP_ArtDeco_WallArt_08_C` est refusé par Epic** (« Disallowed reference ») alors que la liste d'Escape le donnait
  accepté : passé `refuse` dans la graine. Valider un lot avec `catalog_validate` avant de l'envoyer en session.
- Un envoi refusé laisse « Unable to Refresh » ouverte et coupe les appels MCP : la fermer (`WM_CLOSE`) avant toute autre
  action, sinon l'annulation n'arrive pas.
- **Cadres muraux sans « face avant »** dont l'épaisseur va de y = 0 à +y (WallArt, OrnateFrame, AnglePatch) : la face
  peinte est au pivot et regarde **-Y** à lacet 0. Un cadre symétrique (PaintingFrame, -2,5 à 2,5) regarde +Y.
- `pose_par_origine` sur un cadre : le pivot est au milieu ; on place le milieu des bornes à 1,60 m.
- `act.set_actor_enable_collision(False)` rend une plante traversable.

## Audit d'habillage sur des acteurs réels (#819, relevés dans le vrai UEFN le 30/11/2026, GrassCutter)

- `get_actor_bounds(False)` rend des bornes monde alignées sur les axes : centre et demi-tailles, ce qu'utilise l'audit.
- Fiches d'une scène d'essai (chaise loin de sa table, plante à 1,4 m, armoire contre un mur, fougère sur un escalier)
  gardées dans `server/data/essais/audit_grasscutter.json` : le test `scene_relevee_dans_uefn` rejoue l'audit dessus.
- La fiche d'un acteur ne dit pas de quel mesh vient un `StaticMeshActor` : un mesh brut de /Game ne se voit pas dans
  l'instantané (il faudrait lire `static_mesh_component.static_mesh` côté relais).
## Paquets non marqués et changements non enregistrés (#785, **pas encore vérifié sur le vrai UEFN**)

- Après chaque action qui crée ou change des acteurs (`MODIFIANTES`, `link/src/lib.rs`), le relais lance `PY_SALE` : noms
  des paquets de `EditorLoadingAndSavingUtils.get_dirty_map_packages()` + `get_dirty_content_packages()`, puis pour chaque
  acteur de `changed` son paquet (`a.get_package()`, sinon `get_outermost()`). Paquet absent de la liste (et `is_dirty()`
  faux ou absent) → l'action passe en échec avec un message clair. `SALE=null` si ces fonctions manquent : rien n'est conclu.
- Toutes les 30 s (jamais pendant un lancement de session) : nombre de paquets modifiés et `bHasChangesToCheckIn` de
  `GetRevisionControlStatus` → message `dirty` vers POP (durées en secondes, converties en heures du serveur).
- À vérifier : `get_package()` rend bien le paquet externe `__ExternalActors__` de l'acteur, et son nom est celui que
  rend `get_dirty_map_packages()` ; `GetRevisionControlStatus` sans argument ; essai sans `modify()` dans `PY_PATCH`.
- **Vérifié avec le vrai UEFN le 31/12/2026** (#1387, RecetteBeta1342) : un acteur posé ou supprimé donne bien un paquet
  `/<projet>/__ExternalActors__/…` dans `get_dirty_map_packages()`, et la liste est vide après `save_current_level()`.
  Juste après cet enregistrement, UEFN refuse toute lecture (« Not run: the Unreal Editor is running a slow task ») : il
  faut attendre qu'il soit libre avant de relire (`attendre_libre`).

## Terrain (Landscape) peint par script (#854, **vérifié avec le vrai UEFN le 30/11/2026**, GrassCutter, UEFN 43.12)

- **Pas de création par script** : ni toolset Landscape dans le serveur MCP, ni `LandscapeEditorSubsystem`. L'humain crée
  le terrain en mode Landscape. Celui de GrassCutter : 504 × 504 m centré sur l'île (`pos` -25 200, échelle 100,
  16 `LandscapeStreamingProxy` de 4 composants), matériau `MI_Creative_Landscape_Apollo_Standard`.
- **Couches** : le matériau a 6 emplacements `Layer1`…`Layer6` ; tant qu'ils n'ont pas de fiche (`LayerInfo`),
  `get_target_layer_names()` est vide et rien n'est peignable. L'humain crée les fiches : mode Landscape → Paint → « + »
  sur chaque couche → Weight-Blended Layer (normal) ; puis **Save All** (sinon « hard references an unsaved package »).
- **Rendu des couches de `MI_Creative_Landscape_Apollo_Standard`** (sans peinture : herbe verte par défaut) :
  1 terre battue sableuse (chemin), 2 terre brune, 3 sable très clair, 4 goudron, 5 herbe mêlée de terre, 6 gravier.
- **Peindre** : image PNG de 505 × 505 (un pixel par mètre, colonne → X, ligne → Y, (0, 0) = coin -25 200,
  -25 200) → `RenderingLibrary.import_file_as_texture2d` → `begin_draw_canvas_to_render_target` + `canvas.draw_texture`
  (BLEND_OPAQUE) sur une cible RTF_RGBA8 → `landscape.landscape_import_weightmap_from_render_target(rt, "LayerN")` sur
  l'acteur `Landscape` (il couvre tous les proxies). La peinture est nette, sans fondu : adoucir les bords dans l'image.
- **Sauvegarder et remettre** : `render_weightmap(Transform(), Box2D(), "LayerN", rt)` (étendue nulle = tout le terrain)
  puis `RenderingLibrary.export_render_target` → PNG ; la hauteur : `landscape_export_heightmap_to_render_target(rt16f,
  True, True)` → EXR. Réimporter la sauvegarde remet le terrain à l'identique (vérifié par capture).
- **Piège** : `render_weightmap` relu juste après un import rend l'état **précédent** (une étape de retard) : ne pas
  s'en servir pour vérifier un import ; vérifier par capture.


## Kits de construction de la bibliothèque (#893, **vérifié avec le vrai UEFN le 30/11/2026**, UEFN 43.12)

- 38 ensembles du registre ont des murs et des sols (`/Game/Environments/{Helios,Asteria,Artemis,Apollo}/Sets/…`,
  `/Game/Creative/Sets/…`) ; mesurer leurs 2 701 pièces candidates (pose à Y = -600 m, bornes, retrait dans le même
  script) prend 6 s.
- **Refusés par Epic à l'envoi en session** (pièces de base : murs, sols) : Explorer (tout l'ensemble), GreenTown
  (intérieurs), FloatMax (murs, sols), ScrapHeap (sols) ; aussi des pièces isolées de LightCastle (murs-fenêtres),
  Brimstone (porte de cellule), GenericSet (un escalier). Ces ensembles ne servent pas de kit.
- Écartés à l'œil (bâtiment témoin) : Glass (pièces triangulaires), Dojo (murs en barrières), Yacht (motifs incohérents).
- Retenus (pièces toutes validées) : Ancients, Brimstone, BurntTires, Estate, GenericSet, GrandStation, GrayBox,
  LightCastle, Oak, PrincessCastle, Quarry, RealityFortress, SharkBait, SunGold, Vaults, Village, plus ArtDeco_Bank et
  HLOD_City. Captures des témoins dans `web/public/kits`, aperçus dans `server/data/kits_apercu.json`.
- Les pièces de 5,12 m se repèrent par leur taille (mur 512 × <120 × 300–560 cm, sol 512 × 512 × <90 cm) ; le nom seul
  trompe (« Crn » = angle, « Half », « Thin »).

## Kits de props et décoration (#914, **vérifié avec le vrai UEFN le 04/12/2026**, TestPopHub, UEFN 43.12)

- 10 kits (désert, oasis, plage, forêt, ferme, marché, château, industriel, rue, antique), 116 pièces : toutes
  validées par un envoi en session propre (`push_ok`, aucun refus) après remplacement des pièces refusées.
- **Refusés par Epic à l'envoi en session** : presque tout l'ensemble Helios « Farm » (`Farm_HayBale_A`, ChickenCoop,
  CornWalls, PitchFork, Rake, Windmill, Pulley ; restent acceptés HayBale_B, GasCan, Tractor, Trailer, WheelBarrow) ;
  Brimstone Torch_A et StandingBanner_A ; `BP_Outdoor_BeachChair_A`, `Apollo_BigBush_Desert`,
  `BP_Helios_DesertPlant`, `BP_Helios_BorPlant_SaplingOak` ; côté Apollo_Farm : HayBaler, HayTrough et Pumpkin_01.
  Les autres Apollo_Farm (épouvantail, chou, brouette, cageot, girouette, citrouilles en vigne, bêche) passent.
- Juste après « Lancer la session », l'envoi est refusé (« not currently available ») tant que le journal n'a pas
  écrit `Complete Activity: LoadingNewContent` (environ 1 min après le lancement).
- Scène témoin : pièces posées en rangées à Y = -600 m (les plus hautes au fond), caméra de trois quarts à
  1,9 × le rayon de la boîte (lacet 55°, tangage -32°) et de face à 1,3 × (tangage -22°) : en plus près, la grande
  arche (20 m) sort du cadre. `BP_Oak_Prop_Arid_RockArch_01` est classée `repere` pour ne pas être dispersée.

## Fermeture d'UEFN et relance juste après (#881, **vérifié avec le vrai UEFN le 30/11/2026**, TestPopHub, UEFN 43.12)

- Une fois la fermeture demandée, le processus `UnrealEditorFortnite-Win64-Shipping.exe` met 10 à 16 s à disparaître
  (16 s avec un projet ouvert, 11 s sur l'écran de choix).
- Le 30/11 à 21:47, un clic sur « Ouvrir » juste après la fermeture n'a rien lancé (aucun journal, aucun plantage) :
  Forge prenait le processus encore présent pour un UEFN qui démarre. Qu'un UEFN lancé pendant la fermeture
  s'arrête seul n'est **pas prouvé** ; par prudence, Forge refuse un lancement pendant 15 s après la disparition du
  processus (`link/src/poste.rs`, `DELAI_FERMETURE`).
- Lancé 15 s ou plus après la disparition du processus, il démarre normalement (3 essais sur 3, 30/11 23:31–23:35).
- Une demande de fermeture (message de fermeture de fenêtre) envoyée pendant qu'UEFN charge un projet est ignorée.

## UEFN v44.00 : fonctions sorties de l'expérimental (#1001, annonce Epic lue le 05/12/2026, **pas encore vérifié sur le vrai UEFN**)

Source : annonce d'Epic « Fortnite Ecosystem v44.00 - coming December 5 », forum Epic Developer Community, publiée
le 02/12/2026 (https://forums.unrealengine.com/t/fortnite-ecosystem-v44-00-coming-december-5/2876324). Les notes de
version complètes (page « 44.00 Fortnite Ecosystem Updates and Release Notes » de dev.epicgames.com) n'étaient
**pas encore publiées** le 05/12/2026 : la page « What's new in UEFN » s'arrêtait à 43.10. À relire quand elles
sortent.

- **Publiables depuis v44.00** (plus expérimentales) : l'API des caméras Scene Graph, les modificateurs de caméra et
  le système santé et dégâts (*health and damage pipeline*). Jusqu'à 43.x, les notes 43.00 disaient qu'une île qui
  utilisait santé/dégâts ne pourrait être publiée qu'à la sortie de l'expérimental.
- **Nouvelles API expérimentales** (donc île non publiable si elle s'en sert) : navigation, loot pools, cartes (*maps*).
- Dans POP : aucune vérification de « Lancer et suivre » ne traitait ces fonctions comme expérimentales (vérifié dans
  le code, test `launch::tests`) ; la compétence `verse` (get_skill) dit ce qui est publiable et ce qui ne l'est pas.
- À vérifier avec le vrai UEFN 44.00 : un appareil Verse qui utilise `camera_director_component` ou santé/dégâts
  compile sans avertissement « expérimental » et passe la validation de publication.

## Animation FBX en Vertex Animation Texture (AutoVAT, #326, étude du 01/12/2026, **pas encore vérifié sur le vrai UEFN**)

**Principe.** Une VAT rejoue une animation sans squelette : un mesh statique au repos, une texture de position (une
colonne par sommet, une ligne par image, décalage par rapport au repos) et souvent une texture de normale ; le
matériau lit la ligne de l'image courante (`Time`) au second jeu d'UV du sommet et la branche sur **World Position
Offset** (et la normale sur `Normal`, espace tangent coupé). Rien n'a besoin d'un plugin : seulement un matériau.

**Ce qui marche ou pas dans UEFN (d'après les sources, à vérifier) :**
- Pas de plugin moteur dans UEFN : le plugin `AnimToTexture` d'Unreal (cuisson dans l'éditeur) n'y est **pas** ; la
  cuisson doit se faire hors d'UEFN (Blender, Houdini). Le matériau, lui, se fait dans l'éditeur de matériaux
  d'UEFN (World Position Offset disponible, utilisé par les effets de matériaux d'Epic).
- **Bogue connu** depuis la v41.00 (juin 2026) : des meshes animés par VAT ou par World Position Offset s'affichent
  en silhouette noire (fil de fer qui bouge, rendu noir), surtout en mode de fusion *Masked* ; ticket Epic
  FORT-1113646 « Ready for QA » le 10/08/2026, sans correction annoncée (fil « Vertex Animations Broken » du forum
  Epic). À tester sur 43.x en premier : matériau **Opaque**, éclairé et non éclairé.
- Textures : 4096 texels au plus par côté ; au-delà de 1024, puissance de deux et streaming obligatoires
  (« Textures best practices in Fortnite ») ; un cube map est limité à 1024. Une VAT doit être lue **sans
  compression ni sRGB, filtre Nearest, sans mips** (sinon les sommets tremblent : « jaggy », lignes dans la
  texture, cas signalé sur le forum en avril 2026) ; un EXR importé par Unreal prend d'office la compression HDR
  (RGBA16F). À vérifier : import EXR accepté par UEFN, réglages `compression_settings`, `filter`,
  `mip_gen_settings`, `srgb` modifiables (texture et Python) et acceptés par la validation à la publication.
- Mesh : Nanite coupé (Nanite étire les VAT, signalé avec AnimToTexture) ; second jeu d'UV en pleine précision
  (`use_full_precision_uvs`) pour viser le bon sommet.
- Outils existants : OpenVAT (extension Blender 4.2+, **GPL-3**, export PNG 16 bits ou EXR + JSON de bornes, matériau
  UE5 en WPO, demande le *Forward Shading* pour un éclairage juste : réglage de projet, sans doute pas accessible
  dans UEFN, à vérifier) ; VAT de SideFX Labs (demande Houdini) ; AnimToTexture (plugin UE5, absent d'UEFN). On n'embarque pas leur code : POP a son propre
  script.

**Prototype de cuisson (testé en local, Blender 4.5.17 en module Python, pas dans Forge) :** `tools/autovat_bake.py`
(lancement dans son en-tête) produit `vat_mesh.fbx` (repos, UV « VAT »), `vat_pos.exr` (décalage en cm, axes
d'Unreal x, -y, z), `vat_nrm.exr` et `vat.json`. Essai : cylindre de 1 440 sommets plié par deux os sur 40 images
→ textures 2048 × 64 ; positions reconstruites à partir du FBX et de l'EXR relus : écart max 0,6 mm, normales
unitaires à 0,0003 près.

**À faire par benybens sur une copie de projet (étape « étude sur le vrai UEFN » de l'issue) :**
1. Importer à la main `vat_mesh.fbx`, `vat_pos.exr`, `vat_nrm.exr` (produits par le script ci-dessus).
2. Textures : compression HDR, sRGB décoché, filtre Nearest, Mip Gen « NoMipmaps ». Mesh : Nanite coupé.
3. Matériau Opaque : `TexCoord[1]` ; V = (floor(Time × fps mod images) + 0,5) / hauteur ; U de l'UV ; échantillonner
   la position → `TransformVector` local → monde → World Position Offset ; même chose pour la normale.
4. Poser le mesh, lancer une session : noter si l'animation joue, si le rendu est noir (FORT-1113646), et si la
   validation de publication accepte les textures.
5. Tester `unreal.MaterialEditingLibrary.create_material_expression` et `connect_material_property` en Python
   d'UEFN : sans eux, le matériau ne peut pas être créé « sans manipulation » (critère 2).

**Estimation de la réalisation si les 5 points passent : environ 2,5 j**, en trois morceaux : outil Forge
(Outils → AutoVAT, cuisson par Blender, aperçu) ~1 j ; import EXR + réglages des textures et du mesh par le relais
~0,5 j ; matériau VAT créé par Python et posé ~1 j. Si le point 4 échoue (bogue Epic), rien à réaliser tant
qu'Epic ne l'a pas corrigé ; si le point 5 échoue, Forge livrerait un matériau à copier à la main (critère 2 non
tenu).

## Tenues personnalisées des joueurs : plus de revenus d'engagement (#992, annonce Epic du 02/12/2026, **pas encore vu dans le vrai UEFN**)

**Règle** (source : annonce Epic du 02/12/2026, fortnite.com/news/custom-player-character-outfits-are-coming-to-uefn) :
- À partir du 05/12/2026 (UEFN v44.00), une île peut remplacer la tenue du joueur par un personnage personnalisé
  (Unreal Canvas, ou skeletal mesh skinné sur le squelette Fortnite et réglé en Verse).
- Une île qui remplace la tenue équipée des joueurs n'a **plus droit aux revenus d'engagement** d'Epic.
- Les îles publiées avant le 02/12/2026 ont un délai de grâce, **perdu** si elles augmentent l'usage des tenues
  personnalisées.
- Interdit : recopier une tenue Fortnite ; vendre ces tenues dans l'île.

**Dans POP** : point « Tenue des joueurs » de Lancer et suivre → Vérification (question au créateur, réponse gardée
par map dans `publish_checks`, clé `tenue`, routes `GET/PUT /api/maps/{id}/tenue`) et avertissement dans Rémunérer
si la map est marquée « tenue personnalisée ». Pas de détection automatique : le nom de l'API Verse n'est pas connu
avant la sortie de v44.00 (issue à part).

## Réservations Lore d'un acteur (#787, API **vérifiée avec le vrai UEFN le 29/11/2026**, refus par un autre compte **jamais vu**, projet GrassCutter)

- Lore réserve le **fichier** de l'acteur externe, pas l'acteur : `a.get_package().get_name()` donne
  `/<guid>/__ExternalActors__/GrassCutter/0/AE/F8JD…`, et l'état Lore a `filename` =
  `…/Content/__ExternalActors__/GrassCutter/0/AE/F8JD….uasset`. On les rapproche par la partie à partir de
  `__ExternalActors__/`, sans extension. L'identifiant de l'acteur (`…:PersistentLevel.Device_…`) ne correspond jamais.
- `unreal.SourceControl.is_enabled()` est vrai, `current_provider()` rend `Lore`.
- États : `is_checked_out` (par soi), `is_checked_out_other`, `checked_out_other` (qui), `is_source_controlled`, `filename`.
- `query_file_state(paquet, True)` une à une : environ 0,5 s par acteur. `query_file_states([paquets], True)` :
  200 acteurs en 0,53 s. Le relais (`PY_VERROUS`) fait donc une seule requête groupée avant chaque modification
  ou suppression, et rapproche les états des acteurs par le fichier.
- **Test du 04/12/2026 (Forge 0.3.81)** : KL a déplacé « herbe coupe » sans check-in sur son PC ; depuis le PC de
  benybens, `is_checked_out_other` restait faux et `checked_out_other` vide, et la modification par POP est passée.
  Dans UEFN, le menu Contrôle de révision d'un acteur n'a que Actualiser, Historique et Rétablir : pas de Check Out
  ni de Lock. On ne sait pas encore quand Lore pose un verrou visible des autres (peut-être à l'enregistrement,
  Ctrl+S : le 29/11 un check-in a été bloqué par IslandSettings « verrouillé par Beysir »). À revérifier.
- Quand le serveur Lore n'est pas joignable (`SourceControl.is_available()` faux, « Revision control server is
  currently not available »), `query_file_states` rend une liste vide : `PY_VERROUS` ne refuse alors rien.

## Options des appareils classiques dans UEFN 44.00 (#1093, **vérifié avec le vrai UEFN le 08/12/2026**, TestPopHub)

- `CreativeDeviceTools.CreativeDeviceSubsystem.ListClassicDeviceOptions {devicePath, nameFilter, categoryFilter}` rend
  chaque option : `name`, `displayName`, `category`, `currentValue`, `allowedValues` (ou `minValue` / `maxValue`),
  `bIsActive`. Les Réglages de l'île (286 options) sont refusés sans filtre, avec la liste des catégories
  (`World.Ambiance` : 7 options).
- `SetClassicDeviceOption` refuse une option inactive (« is not active with the device's current settings ») : le
  Day Sequence n'accepte `FogDensity` qu'après `OverrideFog = True`, `DayNightCycleTime` qu'après
  `DayNightCycleMode = FixedTime`. Le relais reprend les options inactives après les autres.
- Day Sequence (`BP_DaySequenceModifier_Device_C`) : 62 options, dont heure (`DayNightCycleTime`, 0 à 24), soleil
  (`OverrideSunlight`, `SunlightIntensity`, `SunlightColor`), brouillard (`OverrideFog`, `FogDensity`, `FogColor`), ciel
  (`OverrideSky`, `SkyGradient*Color`) et nuages (`OverrideClouds`, `CloudCoverage`). Couleurs au format `(R=,G=,B=,A=)`.

## Matériaux construits par Python (#1310, **vérifié avec le vrai UEFN le 13/12/2026**, GrassCutter)

- `unreal.MaterialEditingLibrary` marche dans UEFN : `create_material_expression`, `connect_material_expressions`,
  `connect_material_property`, `recompile_material`, `get_material_error_expressions`, `delete_all_material_expressions`,
  `layout_material_expressions` ; `AssetTools.create_asset(nom, dossier, unreal.Material, unreal.MaterialFactoryNew())`.
  `build_material` s'en sert : `M_Herbe` de #98 (38 nodes, 36 liens, 4 entrées) recréé sans toucher au graphe.
- Noms d'entrées et de sorties lisibles **sans créer d'asset**, sur un node temporaire (`unreal.MaterialExpressionSine()`) :
  `get_material_expression_input_names` / `get_material_expression_output_names`. Ce sont les noms affichés : `UVs`
  (pas `Coordinates`), `Exp` (pas `Exponent`), `Base`, `Alpha`, `Input`, `VectorInput` (Normalize).
- Classes : `Dot` s'appelle `DotProduct`, `Lerp` `LinearInterpolate`.
- **Piège** : un `ComponentMask` posé dans un matériau a **R et G cochés d'office** (un node temporaire les a à faux).
  Avec seulement `G=True`, il sort RG, et une texture qui reçoit `Append(U, RG)` en UV ne compile pas.
  `build_material` met à faux les canaux non donnés.
- Propriétés en snake_case (`const_b`, `parameter_name`, `default_value`, `sampler_source`, `period`) ;
  `desc` = bulle de commentaire (`b_comment_bubble_visible` n'existe pas en Python).
- Réglages : `two_sided`, `blend_mode` (`unreal.BlendMode.BLEND_*`), `shading_model` (`MSM_*`).
- Après `recompile_material`, l'éditeur compile les shaders (« slow task ») : l'appel MCP suivant est refusé quelques
  secondes ; le relais attend (`python_patient`). Supprimer l'asset juste après échoue aussi tant que Python en tient
  une référence : `gc.collect()` avant.
- `EditorAssetLibrary.consolidate_assets` + `rename_asset` pour remettre une sauvegarde a laissé un matériau cassé
  (1 node) : ne pas s'en servir. `replace` reconstruit sur place (instances et meshes gardent leur lien).
- Paramètres visibles dans le digest des assets Verse après une compilation Verse
  (`%LOCALAPPDATA%\UnrealEditorFortnite\Saved\VerseProject\<projet>\Digests\<id>-Assets\…digest.verse`) :
  `M_X := class(material)` avec `var Vitesse:float`…

## Lire le graphe d'un matériau (#1312, **vérifié avec le vrai UEFN le 15/12/2026**, GrassCutter)

- `MaterialEditingLibrary.get_material_expressions(m)` rend les nodes ; `get_inputs_for_material_expression(m, e)` leurs
  entrées dans l'ordre de `get_material_expression_input_names(e)` (`None` si vide) ;
  `get_input_node_output_name_for_material_expression(e, src)` la sortie utilisée (`RGB`, `XYZ`…, vide = la première) ;
  `get_material_property_input_node(m, MaterialProperty.MP_…)` les sorties du matériau ; `get_material_expression_node_position`.
  `m.get_editor_property('expressions')` est refusé (propriété protégée).
- `M_Herbe` relu ainsi : 39 nodes (le `OneMinus` du V retourné ajouté après #98), 37 liens, 4 sorties. C'est l'exemple de la
  compétence `materiaux-uefn`, que `build_material` accepte tel quel (test `exemple_de_la_competence`).
- Piège des FBX venus de Blender : V inversé dans UEFN ; un masque pied → pointe tiré de `TexCoord.G` passe par `OneMinus`.

## Instances de matériau et matériau d'un mesh (#1311, **vérifié avec le vrai UEFN le 14/12/2026**, GrassCutter)

- `set_material_instance_scalar/vector/texture_parameter_value` rendent **`False` même quand la valeur est prise** :
  relire avec `get_material_instance_*_parameter_value` pour savoir si c'est fait.
- Paramètres du parent : `get_scalar/vector/texture_parameter_names(parent)`.
- `StaticMesh.get_material(i)` / `set_material(i, mat)` sur l'asset, emplacements dans `static_materials`
  (`material_slot_name`) ; `save_loaded_asset` ensuite. Toutes les copies posées du mesh changent.
- L'annulation d'un changement de valeurs remet les valeurs d'avant **comme valeurs propres** de l'instance (même
  rendu, mais la case reste cochée dans le panneau Détails si la valeur venait du parent).
- Testé : 3 instances de `M_Herbe` (normale, dorée, arc-en-ciel ; `#FFCC00` → 1 / 0,6038 / 0 en linéaire), pose sur
  l'emplacement `Herbe` des 16 `Touffe4_*` puis retour : relevé identique avant et après. Tout a été retiré.

## Tags Verse : composant Verse Tag Markup (#1302, **vérifié avec le vrai UEFN le 15/12/2026**, GrassCutter, UEFN 44.00)

- `Actor.Tags` (ce que pose `tags_add`) n'est **pas** lu par `FindCreativeObjectsWithTag`. Verse ne lit que le composant
  `VerseTagMarkupComponent` (`/Script/VerseTags.VerseTagMarkupComponent`, nom `VerseTagMarkup`).
- Ses tags sont dans `internal_tags` : struct `VerseTagTypeInfoContainer` dont la propriété `internal_tags` est une liste de
  `VerseTagTypeInfo { internal_tag: classe }`. Texte : `(InternalTags=((InternalTag="/Script/CoreUObject.VerseClass'/<montage>/_Verse.danger_poubelle'")))`.
  Il n'y a **pas** de propriété `tags` (l'ancien code de `PY_FICHE` la lisait et échouait sans rien dire).
- Classe tag `nom := class(tag){}` déclarée en tête d'un `.verse` : `unreal.load_object(None, '/<montage>/_Verse.<nom>')`
  (`<montage>` = premier segment du chemin du monde) ; `None` si le nom est faux ou si Verse n'est pas compilé.
- Ajout sur un acteur posé : `SubobjectDataSubsystem` (`get_engine_subsystem`), `k2_gather_subobject_data_for_instance(acteur)[0]`
  comme parent, `add_new_subobject(AddNewSubobjectParams(parent_handle=…, new_class=unreal.VerseTagMarkupComponent))`,
  objet par `SubobjectDataBlueprintFunctionLibrary.get_object(get_data(h))`. Puis `internal_tags.import_text(…)` et
  `set_editor_property('internal_tags', …)`. Retrait : `k2_delete_subobject_from_instance(racine, h)` (rend 1).
- Session de test : après `push_to_session` (PushChanges), le Verse trouve le bouton tagué (« TEST : 1 bouton(s) de test
  rapide » au lieu de 0) ; après retrait et un nouveau push, il ne le trouve plus. Pas besoin d'un Push Changes complet.
- Un composant retiré puis remis prend un autre nom (`VerseTagMarkup1`) : ne pas s'y fier, chercher par classe.

## Copies multiples et options à valeurs nombreuses (#1304, **vérifié avec le vrai UEFN le 15/12/2026**, GrassCutter, UEFN 44.00)

- `EditorActorSubsystem.duplicate_actors(src, None, Vector(dx, dy, dz))` pose la copie décalée de (dx, dy, dz) par
  rapport à l'original (300 cm en X par défaut chez POP). Copies multiples : un appel par copie, décalage i × offset.
- `ListClassicDeviceOptions` laisse `allowedValues` vide quand l'option en a trop (`numAllowedValues` : 118 pour
  `ResetDelay` d'un bouton) : `CreativeDeviceTools.CreativeDeviceSubsystem.GetClassicDeviceOptionValues {devicePath,
  optionName, labelFilter}` les rend (`[{value, label}]`).
- Les valeurs s'écrivent comme dans cette liste : `0.25`, `1.0` ; `currentValue` est rendu `1.000000` mais
  `SetClassicDeviceOption` refuse `0.250000` (« not an allowed value »). `ResetDelay` va par quarts de seconde : 0,2 s
  n'existe pas. Le relais réécrit un nombre sous la forme `0.25` et, en cas de refus, donne les valeurs les plus proches.

## Notes rattrapées des 21-22/11/2026 (UEFN 43.x, GrassCutter, #10, #13, #20)

Écrites à l'époque dans des PR de KB jamais fusionnées, reportées le 14/12/2026. Elles datent d'UEFN 43.x : l'API
`SetDeviceProperty` / `GetDeviceProperties` qu'elles citent n'existe plus en 44.00 (voir #1082 et #1303 plus haut).
Le point sur `modify()` est déjà couvert (#763) ; les listes `@editable` d'acteurs se règlent maintenant par
`update_actors` (#1303), plus par des tags.

- **Hauteur des appareils** : lire l'emprise réelle (`a.get_actor_bounds(False)`) et poser sur le **dessus** du sol,
  pas sur le pivot. Une dalle `CP_ColorGrass_Solid` (échelle Z 1) va de `z = -8` à `z = +4`.
- **Bouton (`Device_Button_V2_C`)** : maillage de 46 cm **centré sur le pivot** (à `z = 0`, à moitié dans le sol),
  sphère de collision de 25 cm, `InteractionRadius` à 0 par défaut (bornes 0 à 2,5) : très dur à déclencher. Retenu :
  pivot à `z = 100` et `options: { "InteractionRadius": "2.5" }`.
- **Spawn Pad (`BP_Creative_Player_Spawner_Prop_C`)** : avec un roulis de 180°, son `FortPlayerStartCreative` passe sous
  le sol (`z = -116`) et le joueur tombe sous la carte. Contrôle : roulis 0, départ joueur au-dessus du sol (`z = +120`
  pour un pad posé à `z = 4`).
- **Props du jeu de base refusés en session** (`/Game/Building/ActorBlueprints/Prop/`) : ils se posent sans erreur,
  puis la session refuse de démarrer (`Disallowed reference`). Refusés : `Utility_Lawnmower_01`, `Tree_Pine_01`,
  `Tree_Small_1`, `Recreation_Park_Swing01`, `Recreation_Park_Slide01`. Acceptés : `Tree_04`, `Tree_Small_2`,
  `Tree_Bush_1a`, `Gnome01/02`, `Prop_Llama_LawnOrnament`, `Picnic_Table`, `Recreation_ParkBench_01`, `MetalBleachers`,
  `LAb_Stadium_Floodlight`, `Golf_Flag_Pin`, `GolfCourse_Golf_Bag`, `Car_Tractor`.
- **Un asset du projet ne peut pas référencer un asset de Fortnite** (`/Game/Creative/…`, `/CRG_Props/…`) : matériau
  avec une texture Fortnite, ou instance dont le parent est un matériau Fortnite → « illegally references », et
  `PushChanges` échoue (`Validation failed`) ; le serveur MCP d'UEFN a cessé de répondre plusieurs minutes. Les assets
  créés en Python ne sont validés qu'à l'envoi : vérifier le Message Log (« Asset Check ») avant.
- **Modèle importé (FBX) en prop** : `import_asset` crée un `StaticMesh`, pas un prop. Un Blueprint de parent
  `unreal.BuildingProp` dont le `static_mesh_component` du CDO reçoit le maillage est posable par `place_device`, avec le
  chemin **du Blueprint** (`…/BP_X.BP_X`), pas celui de sa classe (`…_C`, refusé).
- **Objet qui suit le joueur** : un `creative_prop` déplacé en boucle (`MoveTo`) traîne et saccade ; pas d'attache pour
  les props. Ce qui marche : une entité de la Scene Graph avec le composant du maillage importé (classe du digest des
  assets, ex. `POP.SM_X{Entity := E}`), ajoutée à `GetSimulationEntity[]`, puis
  `E.SetOrigin(entity_origin{Entity := Perso.GetEntity[]})` et `E.SetLocalTransform(…)` (`/Verse.org/SpatialMath`).
  Couper la physique du maillage (`Collidable`, `Queryable`, `CanAffectNavigation` à `false`, de nouveau après
  `AddEntities`), sinon il bloque le personnage. Seuls les maillages importés ont une classe Verse.
- **Couleur d'un prop de galerie** : `editor_only_set_instance_material_vector_parameter("BlueprintColor", …)` sur
  `CP_Grass_Tall_01` ne teinte que le premier de ses 9 composants. `creative_prop.SetMaterial` n'accepte qu'un matériau
  entièrement fait dans le projet ; le matériau d'origine ne se remet pas par le Verse.
- **`creative_prop` ou pas** : `CP_P_Atmospheric_Sparkles` n'en est pas un ; `CP_ArtDeco_Gold_Bar_Pile` en est un.
  Sous 43.x, un `@editable` de type `creative_prop` pointait vers un sous-objet `<appareil>.<classe>_0.Devices_creative_prop_N`
  (champ `SavedActor` vers l'acteur), pas vers l'acteur : à revérifier avec 44.00.
- **Props des galeries** : environ 100 000 `FortPlaysetPropItemDefinition` dans l'Asset Registry ; la classe à poser est
  le `BlueprintGeneratedClass` du même nom (ex. `/CRG_Props/SetupAssets/Blueprints/CP_Grass_Tall_01.CP_Grass_Tall_01_C`),
  que `place_device` accepte. `CP_Grass_Tall_01` fait environ 5 × 5 × 2 m.
- **`duplicate_actors`** (22/11) : une seule copie par identifiant distinct, même s'il est répété (voir #1304).
