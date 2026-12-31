# Domaine relais

Entrées sur le modèle de `KB/README.md`, la plus récente en haut. Seul l'agent de ce domaine écrit ici.

```
FAIT | #1303 Relais : réglages @editable Verse vers des acteurs (références, tableaux, structs imbriquées) | 14/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : sous-objets instanciés lus (développés) et écrits champ par champ, refus traduits, lien Verse non vidable détecté ; get_actor (MCP) relit les @editable d'un appareil Verse dans UEFN au lieu de l'instantané ; Forge 0.3.109
Constat : 14/12, GrassCutter, par le MCP local de Forge : session de test « 3 bouton(s) « Ramasser », 1 poubelle(s) » ; annulation d'un réglage props remise à la vraie valeur. Un appel MCP juste après claim_task part au VPS (copie des agents à refaire) : sur un VPS pas redéployé, l'annulation d'un props y est fausse
Reste : ajout d'élément impossible par l'API (KB/UEFN.md) ; le workflow « relais Windows » ne se déclenche pas sur server/ alors que Forge l'embarque
Bloque : rien
```

```
FAIT | #1082 Relais : réglages @editable des appareils Verse avec UEFN 44.00 (ObjectToolset) | 13/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : lecture/écriture par le sous-objet Script (GetProperties, GetPropertySchema, SetProperties), annulation des props ; Forge 0.3.104
Reste : références vers des acteurs au-delà du simple lien, structs imbriquées : #1303
Bloque : rien
```

```
FAIT | #1019 Forge : UEFN ne se lance pas à cause d'un client Fortnite ouvert, « UEFN démarre… » reste bloqué | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : fenêtre d'UEFN suivie (fermée + processus = se_ferme), état fortnite, bandeau « UEFN est fermé » ; Forge 0.3.89
Reste : test sur le vrai UEFN et un vrai client Fortnite
Bloque : rien
```

```
FAIT | #972 Blender : garder et importer dans UEFN les textures cuites ou peintes avec le modèle | 02/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : T_*.png gardées (enveloppe, galerie, bibliothèque), importées avec le mesh + consigne ; test bpy 5.2 (cuisson)
Reste : vérifier sur le vrai UEFN le lien matériau → texture (benybens, KB/UEFN.md)
Bloque : rien
```

```
FAIT | #956 Agents : être excellents en Blender (relais : enveloppe) | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : enveloppe Blender : pop_materiau/finaliser/collision, mesures en cm, avertissements, 4 vues, erreur avec ligne
Reste : essai dans Forge (Windows) ; suite dans #958 (compétence, blender_build) et #959 (exemples)
Bloque : rien
```

```
EN COURS | #326 Forge · Outils : AutoVAT (animation FBX en Vertex Animation Texture), étude puis réalisation | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : étude dans KB/UEFN.md, prototype tools/autovat_bake.py testé en local (écart 0,6 mm)
Reste : 5 vérifications sur le vrai UEFN (benybens), puis outil Forge, import, matériau
Bloque : bogue Epic FORT-1113646 (VAT noir depuis 41.00) à vérifier
```

```
FAIT | #785 UEFN : vérifier après chaque action que les fichiers sont marqués modifiés, et prévenir des changements non enregistrés | 30/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : PY_SALE après chaque action modifiante (échec si non marqué), message dirty toutes les 30 s, bandeau Forge et map, rappel MCP
Reste : test avec le vrai UEFN (benybens)
Bloque : rien
```

```
FAIT | #803 Relais : lancer une session de test UEFN par un agent (start_session) fait planter UEFN | 29/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : start_session jamais deux fois, aucune requête vers UEFN pendant le lancement, délai 290 s, message si UEFN tombe
Reste : test avec le vrai UEFN (GrassCutter)
Bloque : rien
```

```
EN COURS | #81 Forge F7 · Relais et serveur : poser un appareil classique | 21/11 01:30
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : action actor_spawn (asset ou modèle du niveau), MCP place_device, annulation par IA soumise à validation
Reste : test avec le vrai UEFN (chemin d'asset d'un appareil, spawn_actor_from_object)
EN COURS | #82 Forge F8 · Session de test pilotable par les IA (démarrer, arrêter, lire la sortie) | 21/11 02:00
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : actions relais start/stop_session et session_output (GetVerseOutput), outils MCP, aide du moteur sur compile_verse
Reste : test avec le vrai UEFN (noms d'arguments de StartSession à confirmer)
EN COURS | #90 Forge F16 · Relais : importer un fichier dans le projet UEFN | 21/11 01:50
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : actions asset_import (fichier du PC ou URL du serveur POP) et asset_delete, MCP import_asset, tests
Reste : test avec le vrai UEFN (AssetImportTask, dossier par défaut /<projet>/POP)
Bloque : rien
```

```
EN COURS | #77 Forge F3 · UEFN Link intégré à Forge | 20/11 23:30
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : relais dans Forge (config de pop-link), menu UEFN Link, état dans le titre, conflit pop-link.exe
Reste : test avec le vrai UEFN sur Windows
Bloque : rien
```

```
FAIT | #76 Forge F2 · Squelette de l'application Windows (Tauri 2) qui ouvre POP | 20/11 22:58
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : forge/ Tauri 2, page d'adresse, job CI Windows ; validé par Kl1600 sur Windows
Reste : rien
Bloque : rien
```

```
FAIT | #75 Forge F1 · Relais : faire de pop-link une bibliothèque réutilisable | 20/11 22:00
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : lib.rs (start → Handle), validé sur Mac par Kl1600
Reste : test avec le vrai UEFN, repris dans #77
Bloque : rien
```

```
INFO | PR #1 pop-link : piloter le vrai UEFN via ses toolsets MCP | 17/11 03:00
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : toolsets + call_tool, options, compilation, suppression annulable (T3D), testés sur VaultRush
Reste : tester CheckIn, PushChanges en session, réglages @editable
Bloque : rien
```

```
FAIT | #404 Forge remplace UEFN Link : une seule application, gratuite en mode relais | 26/11 18:30
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Forge sans Pro = relais (écrans Pro en carte), « Créer les maps et relier », hello.app → bandeau ancien pop-link ; pop-link.exe retiré ; testé avec le vrai UEFN
Reste : rien
Bloque : rien
```

```
FAIT | #410 Forge : une console noire s'ouvre et se ferme toutes les 5 s (tasklist) | 26/11 19:30
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : pop_link::commande() = CREATE_NO_WINDOW (tasklist, lore_cmd) ; tasklist en CSV (nom coupé à 25 car.) ; 5 fenêtres → 0 mesuré sur le PC
Reste : rien
Bloque : rien
```

```
FAIT | #413 Forge : lancer Claude Code sur une tâche échoue (consigne lue comme --mcp-config) | 26/11 20:30
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : consigne avant --mcp-config (option à plusieurs valeurs) ; vrai Claude Code : ancien ordre = erreur, nouveau = list_maps OK
Reste : rien
Bloque : rien
```

```
FAIT | #79 Forge F5 · Mises à jour automatiques de Forge | 26/11 22:00
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : module updater Tauri (https seulement), /api/forge/latest, bandeau ; signé avec secrets ; CI : version de Forge à augmenter ; testé 0.2.90→0.2.91 et signature fausse refusée
Reste : signature Authenticode (#422)
Bloque : rien
```

```
FAIT | #153 Relais : détecter un nouveau projet UEFN et le relier tout seul, sans écraser les autres liens | 27/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Forge relit les projets toutes les 30 s, /api/relay/discover, ajout à chaud, Accueil « Nouveaux projets » (Relier, Créer, Ignorer), pair garde les liens ; testé avec une Forge isolée
Reste : rien
Bloque : rien
```

```
EN REVUE | #351 Forge · Blender : installation au premier usage et lancement isolé | 28/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : link/src/blender.rs (4.5.11 LTS, SHA-256 publiée, zip dans %LOCALAPPDATA%\POP Forge\blender, AppContainer sans capacité + icacls, Job Object 4 Gio, arrêt à 120 s), enveloppe Python (scène vide, export GLB, triangles, aperçu Cycles CPU), action du relais blender_run, Forge → Outils → Blender (installer, essai)
Reste : critères (Forge) et (UEFN) à tester sur le PC Windows de benybens ; import GLB à vérifier (KB/UEFN.md)
Bloque : rien
```

```
EN REVUE | #324 Forge · Outils : texte 3D et texte 2D importés dans le projet UEFN | 28/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : link/src/texte3d.rs (réglages en JSON hors du script, Poppins ou Inter, OFL), Blender rend FBX (3D) ou PNG transparent (2D) ; Forge garde le fichier et sa licence dans « POP Forge\creations » ; Outils → Texte 3D et 2D (aperçu, import par asset_import, journalisé et annulable)
Reste : critères (UEFN) à tester sur le PC de benybens
Bloque : rien
```

```
EN REVUE | #325 Forge · Outils : Low Mesh (réduire les polygones avant import) | 28/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : link/src/lowmesh.rs (FBX/OBJ/GLB, Decimate de Blender, comptes et aperçus avant/après, export FBX) ; commande lowmesh_reduire (5 min au plus) ; Outils → Low Mesh (alerte au-delà de 30 000 sommets, import par asset_import)
Reste : critère (UEFN) à tester sur le PC de benybens
Bloque : rien
```

```
EN REVUE | #327 Forge · Outils : 3D Studio (modèle 3D depuis un texte ou une image) | 28/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : outil MCP blender_build (script de l'IA + export FBX, exécuté par le relais blender_run keep=true, FBX gardé dans « POP Forge\creations »), table studio3d_modeles (0069), routes liste/aperçu/accepter (asset_import, journalisé)/refuser/demandes (fil « studio3d »), compétence « studio3d », Outils → 3D Studio
Reste : critère (UEFN) à tester sur le PC de benybens ; image en entrée (seulement le texte pour l'instant)
Bloque : rien
```

```
FAIT | #538 Forge : UEFN s'ouvre sur un autre projet (heure UTC au lieu de locale) et états contradictoires | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : LastOpenedTime = max(maintenant, plus récente des autres + 1 s) ; badge et bandeau « UEFN ouvert sur X » ; testé avec le vrai UEFN (GrassCutter présélectionné)
Piège : UEFN écrit LastOpenedTime dans VK_Projects en heure locale ; ne pas comparer avec une heure UTC
```

```
FAIT | #597 Forge · Journaux sur le disque : relais, erreurs et plantages, avec rotation et accès depuis Diagnostic | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : link/src/journal.rs (forge.log, rotation 5 Mo × 3, secrets masqués) ; Forge 0.3.32 ; Diagnostic : dossier et dernières lignes
Reste : rien (critères 1 à 5 testés avec le vrai Forge, après #604 et #619 ; 6 par lecture du code)
Piège : compiler forge/ en local demande libclang (whisper-rs-sys) ; sinon, le workflow relais Windows
```

```
FAIT | #602 Forge · relais « hors ligne (POP injoignable) » à cause d'une ancienne adresse de POP | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : link Cause (certificat / refusee / reseau) dans Ui.cause et le journal ; voyant selon la cause ; commande corriger_adresse_relais (server seul, liens gardés) ; bandeau Accueil/Réglages ; Forge 0.3.37
Piège : le bandeau vit dans le site (web/) : il n'apparaît dans Forge qu'une fois le serveur déployé
```

```
FAIT | #627 Forge · Journal : les erreurs du relais sont notées INFO au lieu d'ERREUR | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : log_erreur / log_resultat dans link/src/lib.rs ; échecs en ERREUR dans forge.log ; testé avec le vrai Forge (0.3.37 → 0.3.40)
Piège : plusieurs agents sortent des versions de Forge en même temps : vérifier la version de main juste avant review et done
```

```
FAIT | #663 Forge · Terminal Claude : « Mode auto » au choix | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : direct.rs `--permission-mode auto` (garde `--permission-prompt-tool stdio`) ; commande direct_mode (relance avec `--resume` de la session) ; mode réel lu dans le message `init` (permissionMode) ; repli en « Demander » si Claude Code refuse ; choix dans « + Terminal » et l'en-tête (localStorage pop.forge.claude.auto) ; Forge 0.3.43
Piège : les tests du terminal en direct sont #[cfg(unix)] (faux outil /bin/sh) : sous Windows, les lancer dans WSL (crate de test avec direct.rs + link/ + server/assets/polices)
```

```
FAIT | #690 Forge · écran de démarrage animé au lieu d'une fenêtre blanche | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : fenêtre principale `.background_color(tauri::window::Color(0,0,0,255))` ; forge/ui : écran #demarrage (logo, roue, phrases PHRASES.connexion puis PHRASES.ouverture) ; carte() le remplace pour injoignable / changer / relier ; Forge 0.3.49
Piège : forge/ui se teste dans le navigateur avec un faux window.__TAURI__ (invoke('start') retardé) servi en http (le panneau n'agit pas sur un file://)
```

```
FAIT | #667 Forge · Blockout en couleurs : place_mesh accepte une couleur et une compétence « blockout » guide les IA | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : color (13 rôles ou #RRGGBB) → MI_Blockout_<nom> dans /<projet>/POP/Blockout, réutilisée ; skills/blockout.md ; Forge 0.3.50 ; couleur vérifiée dans le vrai UEFN (PY_MESH lancé par execute_python)
Piège : un message de commit qui commence par « #667 » perd cette ligne quand git ouvre un éditeur (rebase) : git -c core.commentChar=';'
```

```
FAIT | #733 Forge · Agents : jetons de Codex et Gemini (Forge les jette en traduisant leur flux) | 29/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : direct.rs jetons_du_tour : `codex exec resume` donne dans turn.completed le CUMUL de la conversation (codex-cli 0.166 : 14 650 puis 29 320) ; CumulCodex par agent → usage du tour (entrée hors cache) dans result ; Forge 0.3.51
Reste : Gemini (#745), agy absent ici, rien relevé
```

```
FAIT | #770 Forge · Blender : choisir le disque d'installation | 29/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : blender::disques() (GetLogicalDrives + DRIVE_FIXED + place libre), installer(Some("D:")) → D:\POP Forge\blender, chemin gardé dans <Forge>\blender\emplacement.txt (installation()) ; dossier de travail des scripts inchangé ; Forge 0.3.58
Reste : installer sur D: avec le vrai Forge (pas de Windows ici)
```

```
FAIT | #802 Forge · Blender : script d'essai en échec « os error 203 » (isolation) | 29/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : cause = bloc d'environnement trop réduit passé à CreateProcessW pour l'AppContainer (ni USERPROFILE, ni LOCALAPPDATA, ni windir…) → ERROR_ENVVAR_NOT_FOUND ; variables_isolees() reprend les variables système (défauts sinon, sans PATH ni secrets), bloc_environnement() testé ; erreur lue juste après CreateProcessW ; RX sans héritage sur le dossier d'installation choisi ; Forge 0.3.60
Piège Windows : un processus AppContainer a besoin des variables système dans son environnement ; GetLastError se lit avant tout autre appel
Reste : script d'essai sur C: et sur D: avec le vrai Forge (pas de Windows ici)
```

```
FAIT | #815 Level design : catalogue d'assets Fortnite | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : table fortnite_assets + graine Escape (395) ; search_assets, catalog_scan (mesure + vignette), catalog_validate (envoi en session, refus lus dans le journal, fenêtre fermée) ; refus et avertissements dans scatter_props/place_mesh/place_device ; PROTO 3 ; Forge 0.3.63
Piège : registre = BlueprintGeneratedClass ; Git Bash déforme « /Game/… » dans une variable d'environnement (MSYS_NO_PATHCONV=1)
```

```
FAIT | #817 Level design : kits modulaires (build_modular) | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : fortnite_kit_pieces (ArtDeco_Bank, HLOD_City) ; modulaire.rs calcule murs, portes, fenêtres, dalles, escaliers à leur taille, garde-corps, immeubles ; refus avant envoi ; relais : un script, blockout masqué, modular_undo ; Forge 0.3.64
Reste : kit d'extérieur, rôles pilier et mur-fenêtre
```


```
FAIT | #854 UEFN : terrain peint d'après le plan (paint_terrain) | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : serveur terrain.rs (zones du rez-de-chaussée → couche de l'usage, chemins devant, bords adoucis ; une PNG par couche : RVB = couche choisie, alpha = intensité) ; relais terrain_info / terrain_paint (sauvegarde PNG de chaque couche dans %LOCALAPPDATA%\POP Forge\terrain\<jeton>, mélange BLEND_TRANSLUCENT sur le GPU, import) / terrain_restore ; annulation journalisée ; refus sans terrain → aide « Créer un terrain » ; Forge 0.3.70
Piège : la sauvegarde reste sur le PC qui a peint : l'annulation depuis un autre PC est refusée
Reste : carte de hauteur (option du périmètre, non faite) ; aide Forge et ask_user (#855)
```

```
FAIT | #893 Passer en revue tous les kits Fortnite | 30/11
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : 38 ensembles sondés, 2 701 pièces mesurées sur le vrai UEFN ; choix des pièces par taille ; 16 nouveaux kits (18 au total) dont toutes les pièces sont validées par envoi en session (3 tours de remplacement des pièces refusées) ; bâtiment témoin posé, capturé (trois quarts, face) et retiré pour chaque kit ; palettes tirées des captures ; list_kits rend preview {title, mood, palette, images}
Piège : des ensembles entiers sont refusés par Epic (Explorer) : toujours valider avant de proposer un kit
Reste : galerie dans Forge (#894)
```

```
FAIT | #954 Forge · Outils → Blender : galerie des modèles créés | 01/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : link/src/galerie.rs : chaque modèle (essai de Forge, blender_build) gardé dans « POP Forge\creations\blender\<id> » (modele.glb, apercu.png, FBX, infos.json avec nom, créateur, date, triangles, objets, taille) ; blender_run keep écrit là (local_path = le FBX de la galerie, gallery_id) ; le serveur passe le nom de l'agent (creator) ; commandes Forge blender_galerie / blender_fichier / blender_supprimer ; ForgeBlender : galerie relue toutes les 10 s, fiche avec aperçu 3D three.js (GLTFLoader, chargé à part), import par l'action asset_import ; Forge 0.3.76
Piège : un glTF sans matériau est « métal » par défaut : noir dans three.js sans reflets, l'aperçu le rend mat
Reste : rien ; publication dans la bibliothèque (#955)
```

```
FAIT | #964 Forge : passer Blender à la version 5.2 LTS (installation, isolation, export, exemples) | 02/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : blender.rs en 5.2.5 (zip et .sha256 officiels), 4.5 installé → « Mettre à jour » sur le même disque, ancienne gardée ; enveloppe 5.x (use_nodes, fond du monde) ; banc 5/5 identique ; Forge 0.3.79
Reste : essai sur le vrai Windows (AppContainer + 5.2)
```

```
FAIT | #1029 Relais : UEFN 44.00 a renommé describe_toolset en describe_toolsets | 07/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : outils_decrits (describe_toolsets, un appel) et outils_du_toolset (ancien) ; envelopper_python : print capturé et rendu en dernière expression ; Forge 0.3.82 puis 0.3.83
Piège : UEFN 44.00 refuse import hors premier niveau, time.sleep, subprocess.run ; capture_island n'y produit plus d'image
Reste : capture_island et ordre de rotation d'update_actors à corriger (issues à créer)
```

```
FAIT | #999 UEFN v44.00 : vérifier que le relais POP–UEFN marche toujours | 08/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : USEFUL_TOOLSETS + VerseSourceEditorSubsystem et CreativeDeviceSubsystem ; catalogue par ListDeviceAssets ; test manuel uefn_reel_roles ; Forge 0.3.87
Piège : un toolset renommé est invisible pour Forge s'il manque à USEFUL_TOOLSETS, même si pop-link diagnostic le liste
Reste : réglages @editable des appareils Verse (#1082)
```

```
FAIT | #1184 Forge · Un agent en direct dit « écrivez-moi dans Forge » alors qu'on lui parle déjà dans Forge | 09/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : consigne_direct pour direct_ouvrir ; instructions MCP selon api_tokens.forge ; Forge 0.3.90
Piège : Forge ne compile pas en local sans SDK Vulkan (whisper-rs-sys) : le workflow relais Windows le fait
```

```
FAIT | #1018 Forge · agents en direct : interrompre, écrire pendant qu'il travaille | 10/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : direct.rs : file des messages (en attente → pris), interruption (Claude : control_request interrupt, secours à 5 s par relance --resume ; par tours : processus du tour arrêté) ; terminal : Interrompre, Échap, Ctrl+Entrée ; Forge 0.3.95
Reste : la modification d'un message passe dans #1245 ; essai avec le vrai Claude Code dans Forge (Kl1600)
```

```
FAIT | #1245 Forge · agents en direct : modifier un message envoyé | 10/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : direct.rs : corriger/modifier (message en attente remplacé dans la file ; dernier message pris : interruption #1018 puis version corrigée en tête de file, présentée comme remplaçant la précédente) ; terminal : crayon, « modifié », « remplacé » ; Forge 0.3.96
Constat : resume_session_at (reprise à un message) n'existe que dans le SDK Python ≥ 0.2.137, pas comme option documentée de la CLI : non utilisé
Reste : essai avec le vrai Claude Code dans Forge (Kl1600)
```

```
FAIT | #1246 Forge · agents en direct : choisir le modèle de l'IA | 10/12
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : champ « Modèle de … » (+ Agent et conversation de l'agent), gardé par agent (reprises) ; Claude : --model, relance --resume ; Codex : -c model="…" (exec resume n'a pas --model) ; Cursor, Antigravity : --model ; Forge 0.3.97
Sources : code.claude.com/docs/en/model-config (alias default, opus, sonnet, haiku…) ; learn.chatgpt.com/docs/cli/reference (-c, --model ; codex debug models) et learn.chatgpt.com/docs/config-file/config-sample (clé model) ; cursor.com/docs/cli/reference/parameters (--model, agent models ; copie du 26/06/2026, la page redirige maintenant) ; antigravity.google/docs/cli/reference (--model, agy models)
Reste : aucune liste lue dans l'outil installé (formats non documentés) : alias de Claude proposés + champ libre ; essai avec le vrai Claude dans Forge (Kl1600)
```

```
FAIT | #1252 Relais · import : dossier sous le nom du projet, « slow task » | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : mcpdriver.rs : dossier /<projet>/… ou relatif ramené sous la racine du monde, autre racine ou chemin Windows refusé ; « slow task » : attente et nouvel essai (2 s, 60 s au plus) ; Forge 0.3.99
Constat : vu sur GrassCutter (#98, journal 4515-4518) ; import réel vérifié sur GrassCutter
Reste : slow task pas reproduit avec le vrai UEFN (test simulé)
```

```
FAIT | #1310 Relais · Matériaux : build_material | 13/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : outil MCP build_material (server/src/materiau.rs : forme ; link/src/materiau.py : vérification sur nodes temporaires, construction, compilation, enregistrement dans /<montage>/POP/Materiaux/) ; neuf → annulation asset_delete ; replace → reconstruit sur place après un essai à part, annulation = version d'avant tirée du journal (seulement un matériau créé par POP) ; Forge 0.3.106
Constat : M_Herbe de #98 (38 nodes, 36 liens) reproduit sur GrassCutter, 36/36 fils relus, compile, paramètres dans le digest Verse ; tout retiré ensuite
Reste : capture d'écran du graphe pas faite (fenêtre d'UEFN pas accessible à computer-use) ; compétence et exemples dans #1312
```

```
FAIT | #1311 Relais · Matériaux : create_material_instance et set_mesh_material | 14/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : link/src/instance.py (parent et paramètres vérifiés, couleurs #RRGGBB en linéaire, motifs « Touffe4_* », emplacements par nom ou numéro) ; annulation calculée par server/src/materiau.rs::annulation ; Forge 0.3.107
Constat : 3 instances de l'herbe et pose sur les 16 Touffe4_* vérifiées sur GrassCutter, tout remis comme avant ; UEFN rend False aux set_*_parameter_value (valeur relue)
Reste : passage complet par le journal de POP (Forge) non testé avec UEFN
```

```
FAIT | #1292 Forge hybride · Sessions dans Forge (derrière POP_FORGE_INTERFACE) | 14/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : relais_vps::reprendre (forge-reprise VPS, cookie gardé, jeton tourné rangé, préférences en attente renvoyées, session locale + code de reprise) ; session.rs sert le code local à la page, le fichier DPAPI garde le jeton VPS ; seul un 401 efface le jeton (un 429 le garde) ; Forge 0.3.108
Constat : essai dans le vrai Forge 0.3.108 le 14/12 : jeton du 28/11 refusé → effacé, page de connexion ; connexion → session.jeton recréé et session locale ; relance → « session POP reprise », jeton renouvelé, Réglages montre le compte ; déconnexion → jeton effacé, 0 session locale, page de connexion ; sans l'interrupteur, comme avant
Reste : avec l'interface locale, Forge.tsx compare l'adresse du relais à location.origin (bandeau « ancienne adresse » à tort, projets vus non reliés) : noté sur #1207
```

```
FAIT | #562 #563 Blender à part ; import GLB préparé | 28/11
Owner : Kl1600 | Sur la tâche : Claude Code, pour Kl1600
Fait : blender_run hors boucle (link/src/lib.rs) ; GLB derrière POP_IMPORT_GLB=1, étapes dans KB/UEFN.md
Reste : vérifier GLB dans le vrai UEFN
Bloque : rien
```

```
FAIT | #763 Relais : les acteurs déplacés par une IA ne sont jamais enregistrés | 29/11 18:00
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : modify() sur l'acteur (et son composant racine) avant tout changement dans PY_PATCH, PY_POSER, PY_MESH ; vérifié avec le vrai UEFN (paquet marqué puis réécrit) ; Forge 0.3.54 ; piège noté dans KB/UEFN.md
Reste : refaire un déplacement par Forge 0.3.54 installé puis rouvrir UEFN (étape 2 de la PR #764). GrassCutter : 986 acteurs restaurés à la main le 29/11 ; réglages de l'île de 16:30 (brouillard, lumière) perdus
Bloque : rien
```

```
FAIT | #914 Level design · Kits de props et décoration avec galerie dans le brief | 04/12
Owner : benybens | Sur la tâche : Claude Code, pour Yassine
Fait : 10 kits (server/data/kits_props.json), 116 pièces validées par envoi en session (TestPopHub) et ajoutées au catalogue ; scène témoin capturée puis retirée par kit (web/public/kits/Props_*) ; brief.props_kits (migration 0088, 2 au plus), galerie dans le brief ; list_kits → prop_kits ; scatter_props sans props → pièces du kit (kit ou brief)
Piège : l'ensemble Helios « Farm » est presque entièrement refusé par Epic ; l'envoi échoue tant que la session n'a pas fini de charger (KB/UEFN.md)
Reste : dress_zone ne tire pas encore ses pièces du kit de props du brief (hors périmètre)
Bloque : rien
```

```
FAIT | #1205 Forge hybride · Forge sert le MCP en local et les agents s'y connectent | 10/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : forge/src/mcp_local.rs : 127.0.0.1:47810/mcp relayé au POP choisi ; configs Claude/Codex/Gemini/Cursor dessus ; Forge 0.3.94 testé sur le vrai PC
Reste : #1215 servir des outils en local
Piège : Forge ne compile pas sans les en-têtes C de VS (whisper-rs-sys) ; tester un module à part, compilation complète par « relais Windows »
```

```
FAIT | #1215 Forge hybride · Forge lance le serveur local et recopie les données du VPS | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : forge/src/local.rs : pop-server local sur 127.0.0.1:47811, pop-local.db recopiée toutes les 15 s (jeton du relais) ; Forge 0.3.98 testé sur le vrai PC (105 tâches de GrassCutter)
Reste : #1206 relais vers le serveur local et outils servis en local
Piège : une map en erreur ne doit pas arrêter le tour ; attendre que le serveur local réponde avant d'écrire (database is locked)
```

```
FAIT | #1206 Forge hybride · Les outils de lecture UEFN répondent depuis Forge (relais connecté aussi au serveur local) | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : link Handle::ajouter_miroir ; relais enregistrés dans pop-local.db ; MCP local → serveur local pour list_actors, check_level… (repli VPS) ; testé avec le vrai UEFN
Reste : #1216 ; bugs vus : list_actors coupé à 300 sans le dire, pop-local.db corrompue une fois (cause inconnue)
Piège : rebase sur main : retirer les commits « installateur recompilé (CI) », le workflow les refait
```

```
FAIT | #1267 Bug · La base locale de Forge (pop-local.db) s'est corrompue ; Forge ne s'en remet pas seul | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : au démarrage, quick_check ; base abîmée renommée …corrompue.<date> (rien n'est effacé) et recopiée ; testé sur le vrai fichier abîmé
Reste : cause du 11/12 non trouvée (arrêt brutal et lecture concurrente écartés)
Piège : sous Windows, fermer le pool avant de renommer ; le journal masque les mots de 20+ caractères avec chiffres
```

```
FAIT | #1216 Forge hybride · Les changements faits dans Forge remontent au VPS | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : envoi toutes les 2 s avant la réception ; tâches, plan, pages, tableaux… servis en local ; copie des agents refaite après use_map / prise ; testé avec un agent et pop-uefn.com
Reste : #1256 actions UEFN d'écriture ; une réception écrase encore la valeur locale d'un champ en conflit (gardée dans sync_conflits, pour #1217)
Piège : ne jamais renvoyer les tables remplies par le relais (doublons) ; une base sans sync_base → tout recopier avant d'envoyer
```

```
FAIT | #1256 Forge hybride · Les actions UEFN d'écriture s'exécutent dans Forge, journal copié au VPS | 11/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : cœur des actions UEFN (acteurs, réglages, Verse, session, annulation, journal) servi par Forge, journal envoyé au VPS ; testé avec le vrai UEFN (verrou Lore simulé)
Reste : #1208 hors ligne ; lore_checkin, captures, imports, kits, habillage restent au VPS
Piège : Forge < 0.3.103 ne sait pas écrire les catalogues de #1281 (task_id en uid) : il repasse tout par le VPS jusqu'à la mise à jour
```

```
FAIT | #1302 UEFN : poser et lire les tags Verse (Verse Tag Markup) | 15/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : update_actors verse_tags_add / verse_tags_remove (composant ajouté ou retiré par SubobjectDataSubsystem), verse_tags dans les fiches (get_actor, list_actors, query), components dans get_actor ; testé avec le vrai UEFN (GrassCutter, session : 0 → 1 → 0 bouton trouvé)
Reste : l'Organiseur web pose encore « + tag du projet » en tag d'acteur (tags_add) ; #1323 (avertissements, liens inverses, aide)
Piège : la propriété des tags est internal_tags (VerseTagTypeInfoContainer), pas tags ; voir KB/UEFN.md
```

```
FAIT | #1304 UEFN : duplicate_actors count et offset, options décimales, envoi Verse seul | 15/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : duplicate_actors count (1 à 50) et offset, id en double refusé, une action annulable ; options à valeurs nombreuses lues par GetClassicDeviceOptionValues, nombre réécrit (0.250000 → 0.25), valeurs les plus proches dans le refus ; push_to_session dit qu'il pousse tout, envoi Verse seul averti ; testé avec le vrai UEFN
Reste : rien
Piège : ResetDelay va par quarts de seconde : 0,2 s n'existe pas ; duplicate_actors d'UEFN 44 décale bien la copie (300 cm en X)
```

```
FAIT | #1318 Bug · Forge : create_task avec claim ne réserve pas la tâche pour le serveur local | 15/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : change_l_agent : create_task avec claim: true et set_task_status done, relayés au VPS, déclenchent la recopie des agents comme claim_task ; test recopie_des_agents
Reste : essai dans Forge installé (Forge ne compile pas en local : test dans un crate à part)
Piège : compiler forge/ en local : BINDGEN_EXTRA_CLANG_ARGS ne suffit plus (bindings whisper-rs-sys aux mauvaises tailles) ; tester les fonctions à part
```

```
FAIT | #1319 Bug · Forge : juste après claim_task, les appels MCP partent au VPS | 15/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : local::attendre_recopie (8 s au plus) avant de servir en local un outil pendant la copie des agents ; journal « envoyé à POP, la copie des agents n'est pas finie » sinon ; test attente_de_la_recopie
Reste : essai dans Forge installé
Piège : un claim_task qui échoue (VPS injoignable) ne demande pas de recopie : l'appel suivant n'attend pas
```

```
FAIT | #1335 Bug · Forge : avec le nouveau launcher Epic, UEFN n'est plus trouvé | 17/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : poste::uefn_installe lit d'abord %LOCALAPPDATA%\com.epicgames.eglv2\installations.jsonl (dernière ligne par installationId), puis les anciens manifestes ; tests installations_du_nouveau_launcher et uefn_de_ce_pc (ignoré, à lancer sur un PC avec UEFN)
Reste : essai dans Forge installé 0.3.117
Piège : le nouveau launcher supprime C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests
```

```
FAIT | #1126 Forge · Agents : une nouvelle session Claude pour chaque tâche | 20/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : réglage par agent « Une session par tâche » / « Garder la session » (localStorage pop.forge.session.<agent>, lu par ecrireTache) ; nom « Claude · agent 1 · #N » ; jetons de la tâche à côté de Session
Reste : essai dans Forge installé 0.3.119
Piège : le relevé des jetons de tâche vit dans la page : après un rechargement, toute la conversation compte pour la tâche
```

```
FAIT | #1351 Bug · Forge : un check-in Lore « #n » ne passe pas la tâche en faite (agent de Forge) | 21/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : lore_checkin (relayé au VPS) déclenche la recopie (change_l_agent) ; la recopie n'est « faite » qu'après les données des maps ; la réponse du check-in donne tasks_done
Reste : rien
Piège : un outil relayé au VPS qui change une tâche doit être dans change_l_agent, sinon get_task servi en local montre l'ancien état
```

```
FAIT | #1353 Bug · Forge : « One session per task » garde la conversation | 21/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : direct_nouvelle_conversation déclarée (build.rs) et autorisée (default.json et page distante) ; la page distante reçoit aussi direct_interrompus/reprendre/oublier, dictee_preparer et etat_lancement (refusés jusqu'ici) ; ecrireTache signale l'échec au lieu de l'avaler ; test commandes_declarees_et_autorisees
Reste : rien
Piège : une nouvelle commande Tauri = generate_handler! + build.rs + capabilities/default.json + PERMISSIONS_DISTANTES (main.rs, droits de l'interface chargée depuis une adresse) ; une simulation de __TAURI__ dans le navigateur ne contrôle pas les permissions
```

```
FAIT | #1349 Bug · Forge : après désinstallation, session.jeton reste | 21/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : forge/installateur/hooks.nsh (NSIS_HOOK_POSTUNINSTALL) efface session.jeton et le profil WebView (EBWebView, cookies) à la désinstallation, sauf en mise à jour ($UpdateMode = 1) ; branché par bundle.windows.nsis.installerHooks
Reste : rien ; les créations (blender, creations, terrain) restent après désinstallation, comme les données
Piège : %LOCALAPPDATA%\POP Forge est à la fois le dossier d'installation et celui des données : le désinstalleur ne retire que ce qu'il a posé
```

```
FAIT | #1376 Bug · Forge : « UEFN connected » alors qu'UEFN est sur son écran d'accueil | 23/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : link/src/ouvert.rs reconnaît le projet ouvert à son module monté (bindings.modules) et l'accueil (aucun module, monde /Temp/Untitled) ; état « sans projet » du relais, « UEFN ouvert sans projet » dans Forge, bandeau « double-cliquez sur … » ; Forge 0.3.129
Reste : revoir dans Forge installé après déploiement
Piège : le serveur MCP d'UEFN répond aussi depuis l'accueil ; bindings.projectId n'est pas l'identifiant monté ; POP reçoit toujours « closed » pour ce cas
```

```
FAIT | #1379 Bug · Forge : la map reliée est dite « connectée » alors qu'UEFN est ouvert sur un autre projet, non relié | 30/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : ouvert::Autre (module inconnu monté, aucun de ceux des projets reliés) ; état « autre projet » du relais, relu toutes les 4 s ; champ `other_project` de hello/status ; POP refuse les actions UEFN (uefn::AUTRE_PROJET) au lieu de les mettre en attente ; bandeau et voyant de Forge ; Forge 0.3.130
Reste : revoir avec le vrai UEFN dans la recette #1342
Piège : le projet ouvert est relu toutes les 15 s quand on est connecté : un changement de projet sans fermer UEFN n'est vu qu'au bout de ce délai ; une copie de projet garde les modules de l'original et passe pour lui
```

```
FAIT | #1384 Bug · Forge : un agent « Coupé » continue d'agir dans UEFN jusqu'à 15 s | 31/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : événement direct « mode » du serveur et commande Forge `agents_recopier` : agents recopiés tout de suite après « Coupé », « Lecture seule » ou « Agit » ; `DEMANDE` lue avant le téléchargement des catalogues ; Forge 0.3.131
Reste : revoir avec le vrai UEFN ; Forge ouvert sur une autre map, ou clé révoquée : jusqu'à 15 s
Piège : tout ce qui change un agent sur le VPS doit demander une recopie, sinon le serveur local sert l'ancien état
```

```
FAIT | #1342 Recette bêta : parcours complet d'un nouveau testeur dans Forge installé, avec le vrai UEFN | 31/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : 8 étapes vues dans Forge installé (0.3.121 à 0.3.129) ; #1379, #1383 et #1384 revus avec la 0.3.131 et le vrai UEFN
Reste : #1385, #1386, #1387 ouvertes (P1, P1, P2)
Bloque : rien
```

```
FAIT | #1385 Bug · Forge : create_task avec claim, la prise se perd jusqu'à la synchronisation suivante | 31/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : `copier` (forge/src/local.rs) réécrit les agents juste après la copie des maps quand l'un d'eux tient une tâche toute neuve ; test avec deux vrais serveurs POP ; Forge 0.3.132
Reste : revoir dans Forge installé avec le vrai UEFN
Piège : un serveur POP écrit ses graines au démarrage ; attendre `/api/me` avant d'écrire dans la même base (« database is locked »)
```

```
FAIT | #1387 Forge · recette bêta : fil vide après « Reprendre », bouton « Cancel », save_level ambigu | 31/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : `attendre_libre` (link) avant de relire les changements après save_level ou lore_checkin ; ligne `reprise` dans le fil d'un agent repris (`marquer_reprise`) ; « Annuler l’action » / « Undo » dans ForgeTache ; Forge 0.3.133
Reste : revoir dans Forge installé
Piège : juste après un enregistrement, UEFN répond « slow task » à toute lecture pendant une à trois secondes
```
