# Modéliser avec Blender pour UEFN

L'humain vous demande un objet 3D. Vous écrivez un **script Python pour Blender 5.2 LTS** (bpy) et l'envoyez avec
`blender_build` (name : nom court, script : le code). Forge l'exécute sur le PC de l'humain (Blender installé par
Forge → Outils → Blender), garde le FBX (`local_path`) et vous rend de quoi vérifier : dimensions, triangles,
matériaux, avertissements et une **planche de 4 vues**. **N'importez dans UEFN que si l'humain le veut** :
`import_asset` avec `local_path` et `folder` (journalisé, annulable).

Selon la demande, lisez aussi la **compétence détaillée** qui y correspond (`blender:hardsurface`,
`blender:decor`, `blender:stylise`… : tableau du §8).

## 0. La bibliothèque d'abord

Avant de modéliser, cherchez avec `search_library` (query : le nom de l'objet, ex. « caisse », « arbre »). S'il existe
un asset (`type: asset`) qui convient, importez-le avec `import_asset` et `asset_id` (un asset en dossier importe
tous ses fichiers). Ne créez que s'il n'y a rien. Puis partez d'un **exemple vérifié** (§6) plutôt que d'une page
blanche.

## 1. Échelle UEFN (documentation d'Epic, « Fortnite-ready assets » et « Architectural modeling guidelines »)

- Dans UEFN, **1 unité = 1 cm**, axe vertical Z. Dans votre script, **1 unité Blender = 1 m** : l'export FBX de POP
  convertit (un cube de 1 m arrive à 100 cm). `blender_build` rend les dimensions déjà en cm.
- Joueur : **192 cm** de haut. La vue de face de la planche montre un cylindre gris de 192 cm à côté de l'objet.
- Grille de construction de Fortnite : **512 cm**. Mur : 512 × 24 × 384 cm (demi-mur 192 cm de haut, quart 96 cm) ;
  sol et plafond : 512 × 512 × 24 cm ; escalier et toit : 512 × 512 × 384 cm. Une pièce modulaire suit ces cotes.
- Repères (ordres de grandeur, pas des règles d'Epic) : porte de 128 × 256 cm dans un mur de 512 × 384 ; poignée à
  100 cm ; marche de 20 à 25 cm ; table à 75 cm ; caisse de 100 cm ; arbre de 4 à 10 m.

## 2. Méthode, dans l'ordre

1. **Référence** : dimensions en cm de l'objet et de ses parties, couleurs (3 au plus), niveau de détail (§3).
2. **Blockout** : des boîtes et cylindres aux bonnes dimensions ; envoyez-le une première fois et regardez la planche.
3. **Détail** : biseaux légers (Bevel 1 segment), Array, Mirror, Solidify ; **pas de booléen** si des boîtes juxtaposées
   suffisent (un booléen laisse des n-gones et des faces abîmées).
4. **UV** : `pop_finaliser` déplie (Smart UV Project, îlots espacés). Sans UV, UEFN ne pourra pas texturer l'objet.
5. **Matériaux** : `pop_materiau(nom, "#RRGGBB", rugosite, metal)`, un Principled BSDF par couleur ; une texture
   image (cuite ou calculée) branchée dans le matériau part avec le modèle en `T_*.png` (`blender:cuisson`) ;
   le moins de matériaux possible (Epic : idéalement un seul par mesh, surtout pour Switch et mobile).
6. **Finition et export** : `pop_finaliser(nom)` puis `pop_collision(objet)` ; POP exporte le FBX lui-même.

## 3. Budget de triangles (LOD0 maximal, documentation d'Epic)

| Complexité | Petit (≤ demi-joueur) | Moyen (≤ joueur) | Grand (> joueur) |
|---|---|---|---|
| Simple | 400 | 900 | 2 500 |
| Moyen | 700 | 2 000 | 6 000 |
| Complexe | 1 200 | 4 000 | 9 000 |

Epic conseille aussi au plus 1 000 sommets pour un petit objet, 3 000 pour un moyen, 5 000 pour un grand, et de se
méfier au-delà de 20 000 sommets sans LOD. Un mur simple : 700 sommets au plus ; une porte simple : 400. Un modèle
« héros » (objet central de la map) peut aller jusqu'à 9 000. `blender_build` rend `triangles` et `too_heavy`.

## 4. Règles d'un bon asset pour UEFN

- **Un seul objet par asset** (UEFN importe un mesh par objet du FBX) : `pop_finaliser` joint tout, applique
  modificateurs, rotation et échelle, et met le **pivot au centre de la base, au sol** (z min = 0, centré en X et Y),
  objet à l'origine.
- **Normales** : faces plates (`lissage=None`) pour un style low poly ; `lissage=30` pour des formes rondes (arêtes
  vives au-delà de 30°, coupées pour un rendu identique dans UEFN).
- **Pas de faces superposées** (deux faces au même endroit scintillent dans UEFN, et sortent noires sur la planche),
  pas de n-gone (faces de plus de 4 côtés : remplissez les fonds de cylindre et de cône en `TRIFAN`), pas d'objet
  caché ni d'objet inutile (caméra, lampe : POP n'exporte que les meshes).
- **Collision** : Epic demande une collision à chaque mesh, en formes **convexes** nommées `UCX_<nom du mesh>_01`,
  10 au plus. `pop_collision(objet)` fait une boîte autour ; `pop_collision(objet, [(centre, taille), ...])` en mètres
  pour plusieurs boîtes (laisser un passage par une porte, ne bloquer que le tronc d'un arbre). Elles ne sont pas
  comptées dans les triangles ni dessinées sur la planche.
- **Nommage** : nom de l'objet en ASCII, sans espace (`Caisse_bois`, `Mur_porte`) ; matériaux nommés par leur rôle
  (`Bois_clair`, `Metal_peint`).
- **LOD** : le FBX de POP ne contient qu'un LOD0. Restez dans le budget ; les LOD se règlent ensuite dans l'éditeur
  de mesh d'UEFN (Epic : chaque LOD la moitié des polygones du précédent ; pas encore vérifié par POP).
- **Isolation** : ni Internet ni fichiers de l'humain ; seulement le dossier `TRAVAIL`. Arrêt après **120 s**.
- **API de Blender 5** : matériaux et mondes ont toujours leurs nœuds (`use_nodes` est déprécié, retiré en 6.0 :
  ne le posez pas, `pop_materiau` s'en charge) ; `mesh.use_auto_smooth` n'existe plus (`lissage` de `pop_finaliser`) ;
  le moteur temps réel s'appelle `BLENDER_EEVEE` (l'aperçu de POP rend en Cycles).

## 5. Les outils de POP dans le script (déjà définis, sans import)

- `pop_materiau(nom, couleur, rugosite=0.6, metal=0.0)` : matériau PBR ; couleur `"#RRGGBB"` ou `(r, g, b)` de 0 à 1.
- `pop_finaliser(nom, objets=None, lissage=None, uv=True)` : joint (tous les meshes sauf `UCX_` par défaut),
  applique tout, pivot au sol, normales, UV ; rend l'objet final.
- `pop_collision(objet, boites=None)` : boîtes `UCX_<nom>_NN`.

## 6. Exemples vérifiés à adapter

Lisez-les avec `get_skill` et le nom `blender:<exemple>`. Chacun a tourné dans Blender 5.2 avec l'enveloppe de
Forge (dimensions, triangles, glTF relu : `tools/blender_exemples.py`).

- `blender:caisse` : caisse de 100 cm, cadre de poutres biseautées, 2 matériaux.
- `blender:barriere` : barrière de 200 × 100 cm, poteaux et lisses.
- `blender:rocher` : rocher low poly de 120 × 100 × 80 cm, forme aléatoire reproductible, mise à la taille exacte.
- `blender:arbre` : sapin stylisé de 450 cm, collision sur le tronc seulement.
- `blender:mur_modulaire` : mur de 512 × 24 × 384 cm (grille de Fortnite) avec porte, 3 collisions.
- `blender:caisse_munitions` : caisse en métal de 80 cm en mid-poly (biseaux, normales pondérées, poignées par
  booléen), fonction `pile_midpoly`.
- `blender:table_controlee` : table de 160 cm, UV à la main et contrôle qualité qui arrête le script sur un défaut,
  fonctions `pop_uv_coutures`, `pop_densite_texels`, `pop_controle`.
- `blender:amas_rochers` : amas de rochers de 300 cm (tirage de Poisson, nettoyage, allègement au budget),
  fonctions `pop_poisson`, `pop_nettoyer`, `pop_alleger`.
- `blender:sol_modulaire` : dalle de sol de 512 × 512 × 24 cm et vérification d'une pièce de kit, fonction
  `pop_verifier_kit`.
- `blender:champignon_toon` : champignon cartoon avec contour en coque inversée, fonction `pop_contour`.
- Kit cartoon des maps 100 % custom (#1021), voir §9 : `blender:cartoon_sol_herbe`, `blender:cartoon_sol_terre`,
  `blender:cartoon_chemin`, `blender:cartoon_bordure`, `blender:cartoon_coin`, `blender:cartoon_cloture`,
  `blender:cartoon_haie`, `blender:cartoon_arbre`, `blender:cartoon_buisson`, `blender:cartoon_rocher`,
  `blender:cartoon_tournesol`, `blender:cartoon_pastille`, `blender:cartoon_panneau`.

## 7. Vérifier avant de proposer

`blender_build` rend `dimensions_cm` [X, Y, Z], `min_cm`, `triangles`, `objets`, `materiaux`, `collisions`,
`avertissements` et l'image : **3/4 en haut à gauche, face (depuis -Y) en haut à droite, côté (depuis +X) en bas à
gauche, dessus en bas à droite** ; face, côté et dessus sont orthographiques (proportions exactes).

1. **Regardez la planche** : silhouette, proportions face au joueur de 192 cm, pièces qui flottent ou se traversent,
   faces noires (faces superposées ou retournées), couleurs.
2. Comparez `dimensions_cm` à votre référence (à 1 cm près), `triangles` au budget, et corrigez chaque avertissement.
3. Erreur Python : le message commence par `script.py, ligne N : <code>` puis l'erreur ; corrigez et renvoyez.
4. Recommencez jusqu'à une planche propre et zéro avertissement, **puis seulement** décrivez le modèle à l'humain
   (taille en cm, triangles, matériaux) et demandez-lui s'il veut l'importer.

## 8. Compétences détaillées : laquelle lire

Lisez **en plus** de celle-ci la compétence qui correspond à la demande (`get_skill` avec son nom). Elles sont
adaptées de EL4CTEO/blender-skills (MIT, © 2026 EL4CTEO ; licence : `server/skills/blender/LICENSE-blender-skills.md`)
pour POP Forge et UEFN.

| La demande parle de… | Lisez |
|---|---|
| code bpy qui échoue, API de Blender 5.x, opérateurs sans fenêtre, signaler une erreur | `blender:bases` |
| unités, tailles réelles, noms, pivot, objets en trop | `blender:scene` |
| objet dur : caisse, arme, machine, meuble, véhicule ; biseaux, booléens, normales | `blender:hardsurface` |
| mesh trop dense, Decimate, UV, coutures, densité de texels | `blender:retopo-uv` |
| couleurs justes, métal, bois, béton, valeurs PBR | `blender:materiaux` |
| usure, saleté, rouille, décalques, trim sheet | `blender:texturage` |
| cuisson, carte de normales, high poly → low poly | `blender:cuisson` |
| trop de triangles, `too_heavy`, LOD, matériaux en trop, collisions | `blender:optimisation` |
| vérifier un modèle, faces noires, pièces qui flottent, normales retournées | `blender:controle` |
| FBX, import dans UEFN, collisions UCX_, noms | `blender:export` |
| mur, sol, kit modulaire, grille, rochers, buissons, décor | `blender:decor` |
| cartoon, toon, contour noir, couleurs plates | `blender:stylise` |
| un asset de A à Z (prop, nettoyage, kit, amas) | `blender:recettes` |

## 9. Le kit cartoon des maps 100 % custom (#1021)

Une map en mode `custom` (le mode par défaut de POP Forge depuis la décision du 08/12, #1103) n'utilise aucune pièce
Fortnite : tout vient de Blender.
Pour que ses pièces aillent ensemble, partez du **kit cartoon** : 13 scripts vérifiés qui partagent la même palette, les
mêmes outils (`kit_mat`, `colorier`, `dalle`, `pop_verifier_kit`) et les cotes de la grille de Fortnite. Style visé :
un jeu cartoon simple et efficace (maps tycoon, Grasscutter) : couleurs saturées, formes rondes et épaisses, pas de
contour, rien de gris.

**Palette** (la même dans chaque script, `PALETTE`) : Herbe `#5BC236`, Feuillage `#2F9A3C`, Terre `#E07A2E`,
Terre_ombre `#A8521F`, Bois `#C98A4B`, Pierre `#9DB3D6`, Accent `#FFC83D`. Une pièce nouvelle prend ses couleurs
dans cette liste (`kit_mat("Herbe")`), jamais ailleurs ; une ombre est une teinte plus froide ou plus sombre de la
palette, jamais du gris.

| Pièce | Taille (cm) | Rôle |
|---|---|---|
| `cartoon_sol_herbe`, `cartoon_sol_terre` | 512 × 512 × 24 | sols, sur la grille |
| `cartoon_chemin` | 512 × 512 × 24 | terre de 256 cm le long de Y, herbe autour ; 90° pour aller le long de X |
| `cartoon_bordure` | 512 × 128 × 384 | falaise d'île (mêmes faces des deux côtés) |
| `cartoon_coin` | 128 × 128 × 384 | angle arrondi entre deux bordures |
| `cartoon_cloture`, `cartoon_haie` | 512 × 20 × 128, 512 × 96 × 128 | limites de zone, bout à bout |
| `cartoon_arbre`, `cartoon_buisson`, `cartoon_rocher`, `cartoon_tournesol` | 301 × 280 × 480, 175 × 107 × 94, 160 × 120 × 90, 76 × 17 × 190 | décor (fleur vers +Y dans UEFN) |
| `cartoon_pastille` | 256 × 256 × 8 | pastille de prix au sol (le texte et l'appareil se posent à part) |
| `cartoon_panneau` | 384 × 21 × 340 | enseigne de boutique, panneau jaune vers +Y dans UEFN (texte à part) |

**Axes** : l'export inverse Y. Un point (x, y) de Blender arrive en (x, -y) dans UEFN : ce qui regarde -Y dans le
script regarde +Y dans le niveau. Les lacets ci-dessous sont ceux d'UEFN (`place_mesh`, `rotation` [tangage, lacet,
roulis]).

**Assembler** (toutes les cotes en cm, pivots au centre de la base ; vérifié dans UEFN 44.00 le 07/12/2026, île de
3 × 2 dalles, bordures, coins et décor, sans trou ni chevauchement) :
- Les dalles se posent tous les 512 cm ; leur dessus est à base + 24.
- Une bordure se pose à 320 cm du centre de la dalle qu'elle borde (256 + 64), sa base 360 cm sous la base des
  dalles : son dessus est alors au niveau du dessus des dalles. Lacet 0 le long de X (côtés -Y et +Y), 90 le long
  de Y (côtés -X et +X).
- Un coin se pose à l'angle de l'île, centré à 320 cm du centre de la dernière dalle sur chacun des deux axes, à la
  hauteur des bordures. Lacet : 90 pour l'angle (-X, -Y), 180 pour (+X, -Y), 270 pour (+X, +Y), 0 pour (-X, +Y).
- Clôtures et haies se posent bout à bout tous les 512 cm, sur le bord des dalles, le décor sur le dessus des dalles.

**Dans le niveau** (#1028) : `import_kit` construit et importe tout le kit dans le projet (3 pièces par appel,
rappelez-le tant que `missing` n'est pas vide) ; `build_modular` avec `kit: "cartoon"` remplit les volumes de sol en
dalles (`style` : herbe, terre ou chemin) et pose seul les bordures et coins d'île sur les bords libres ; `dress_zone`
puise dans le décor du kit en mode custom. `list_kits` (`custom_kit`) dit ce qui est déjà importé.

**Variante** : changez une forme (`random.seed`, rayons, hauteurs) en gardant la palette, les cotes de la grille
pour les pièces de sol et de bordure, et `pop_verifier_kit` ; vérifiez la planche comme au §7.

Hors périmètre de POP : animation, squelette, cheveux, vêtements, vidéo, météo (assets statiques seulement).
