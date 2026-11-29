# Faire un blockout lisible

Un blockout sert à **se projeter** : en un coup d'œil, l'humain doit voir où l'on marche, où l'on se cache, par où
l'on passe, où sont les équipes et les objectifs. Un blockout tout blanc ne montre rien : **chaque bloc a une couleur
qui dit son rôle**.

## La palette de POP

Posez chaque bloc avec `place_mesh` et `color` : le nom du rôle (de préférence) ou un code `#RRGGBB`.
Le relais crée une fois par couleur un matériau uni `MI_Blockout_<rôle>` dans `/<projet>/POP/Blockout`, réutilisé ensuite.

| Rôle (`color`) | Couleur | Pour |
|---|---|---|
| `sol` | gris `#70767F` | terrain jouable, dalles, toits praticables |
| `mur` | gris foncé `#454B55` | murs, falaises, masses qu'on ne traverse pas |
| `couverture` | brun `#8A5A33` | abris à mi-hauteur, caisses, murets : où l'on se cache |
| `chemin` | sable `#C2A878` | chemins principaux, couloirs, lignes de circulation |
| `plateforme` | vert d'eau `#3FA796` | hauteurs accessibles, rampes, escaliers, ponts |
| `eau` | cyan `#5BC0DE` | eau, rivière, zone à traverser à la nage |
| `vegetation` | vert `#5E9E4A` | arbres, buissons, haies prévus plus tard |
| `equipe-a` | bleu `#2457C5` | base, apparition et zone de l'équipe A |
| `equipe-b` | rouge `#C8322A` | base, apparition et zone de l'équipe B |
| `objectif` | orange `#E0600E` | point à capturer, coffre clé, zone de victoire |
| `danger` | jaune `#F2D200` | vide, lave, zone qui tue ou blesse |
| `interactif` | rose `#E36FA5` | appareils, boutons, butin, tout ce qu'on utilise |
| `interdit` | noir `#141414` | hors limites, murs invisibles, zone non jouable |

Règles :
1. **Un rôle = une couleur, partout dans la map.** Pas de couleur « parce que c'est joli » : si un bloc n'a pas de
   rôle clair, c'est `sol` ou `mur`.
2. Les couleurs vives (`objectif`, `danger`, `interactif`, équipes) restent **rares** : elles attirent l'œil. Le gros
   du volume est gris (`sol`, `mur`).
3. Plus de deux équipes : `equipe-a`, `equipe-b`, puis des codes `#RRGGBB` bien distincts (ex. `#2E9E44`, `#E0A21B`),
   notés dans la description de la tâche.
4. Un code `#RRGGBB` hors palette se justifie dans votre note (`save_progress`), sinon utilisez un rôle.
5. Évitez les couleurs très claires (proches du blanc) : sous le soleil de Fortnite elles ressortent blanches et se
   confondent avec un bloc sans couleur.

## Les mesures de Fortnite

- Case de construction : **5,12 m × 5,12 m** (512 cm). Calez les blocs sur cette grille : chemins de 1 ou 2 cases de
  large, pièces de 2 × 2 cases ou plus.
- Hauteur d'un étage (un mur de construction) : **3,84 m** (384 cm).
- Joueur : environ **1,9 m** de haut. Une couverture de 1,2 à 1,5 m cache un joueur accroupi ; à 2 m et plus elle
  cache un joueur debout.
- Formes de base : 1 m de côté, **pivot au centre**. Un cube de 4 m de haut posé au sol : `scale [x, y, 4]`,
  `location [x, y, 200]` (la moitié de la hauteur). Un sol : `shape plan` ou un cube aplati `scale [x, y, 0.2]`.

## La méthode

1. **Lisez le plan** (`get_plan`, tableau blanc, document de la map) et listez les zones, chemins et objectifs.
2. **Sol** : les grandes surfaces jouables (`sol`), puis l'eau et le vide (`eau`, `danger`).
3. **Masses** : les murs, bâtiments et reliefs (`mur`), les hauteurs accessibles (`plateforme`).
4. **Circulation** : les chemins principaux (`chemin`) ; vérifiez qu'on peut aller de chaque apparition à chaque
   objectif.
5. **Couvertures** le long des chemins et autour des objectifs (`couverture`), jamais plus de 2 ou 3 cases à découvert
   sur un axe de tir.
6. **Gameplay** : bases et apparitions (`equipe-a`, `equipe-b`), objectifs (`objectif`), appareils prévus
   (`interactif`, ou de vrais appareils avec `blockout`), limites (`interdit`).
7. **Vérifiez** avec `capture_island` ou une vue du dessus, corrigez, puis notez ce qui est posé (`save_progress`).

## Ranger

- Un dossier par étape : `Blockout/Sol`, `Blockout/Masses`, `Blockout/Chemins`, `Blockout/Couvertures`,
  `Blockout/Gameplay`.
- Des noms qui disent le rôle et l'endroit : `Mur_Nord_Base_A`, `Couverture_Pont_2`, pas `Cube7`.
- Chaque pose est journalisée et annulable ; les matériaux de `/<projet>/POP/Blockout` sont partagés et restent après
  une annulation.
