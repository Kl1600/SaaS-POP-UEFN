# Matériaux UEFN avec POP

Construire un matériau UEFN sans ouvrir l'éditeur de matériaux : `build_material` (le matériau et son graphe),
`create_material_instance` (ses variantes) et `set_mesh_material` (le poser sur un mesh). Tout est journalisé et
annulable. Vérifié avec le vrai UEFN sur GrassCutter (#1310, #1311, #1312).

## Quand en faire un

- Une couleur ou une texture de plus pour un mesh existant : **une instance** (`create_material_instance`) d'un matériau
  qui a déjà le bon paramètre, pas un nouveau matériau.
- Un effet que les matériaux du projet n'ont pas (vent, couleur au hasard par copie, dégradé, émission) : un matériau
  avec `build_material`, dont tout ce qui peut varier est un **paramètre** (`ScalarParameter`, `VectorParameter`,
  `TextureSampleParameter2D`). Ses variantes sont ensuite des instances.
- Un mesh à habiller : `set_mesh_material` change l'asset du mesh, donc **toutes** ses copies posées. Pour un seul acteur,
  `update_actors`.

## Méthode

1. Dessinez le graphe sur papier : chaque node avec un identifiant court (`A1`, `B4`…), ses entrées et sa sortie.
   Gardez les identifiants dans `comment` : c'est la bulle de commentaire du node dans UEFN.
2. `build_material` avec `nodes`, `links`, `outputs` et `settings`. Tout est vérifié avant de créer : une erreur
   (type, propriété, entrée inconnus) donne le bon nom, et rien n'est créé. Corrigez d'après le message et renvoyez.
3. Un matériau qui ne compile pas est retiré, et l'erreur de compilation est rendue avec le node fautif.
4. Les variantes : `create_material_instance { name: "MI_…", parent: "M_…", params: {…} }`.
5. `set_mesh_material { meshes: ["Touffe4_*"], slot: "Herbe", material: "MI_…" }`, puis `push_to_session` pour voir le résultat en session.
6. Pour reconstruire un matériau déjà créé par POP : `replace: true` (ses instances et meshes gardent leur lien).

## Format de `build_material`

- `nodes : [{ id, type, props, pos, comment }]`. `type` = classe UEFN sans « MaterialExpression ». `props` avec les
  noms du texte copié d'UEFN : `ConstA`, `ConstB`, `Period`, `R`, `G`, `B`, `A`, `ParameterName`, `DefaultValue`,
  `Texture` (chemin ou `POP/T_…`), `SamplerSource`. Couleur : `[r, g, b, a]`. `pos` facultatif (le graphe est rangé).
- `links : [{ from, to }]` : `from` = `"id"` ou `"id.sortie"` (`RGB`, `R`, `G`, `XYZ`…), `to` = `"id.entrée"`.
- `outputs : { BaseColor, Roughness, Specular, Metallic, EmissiveColor, Opacity, OpacityMask, Normal,
  WorldPositionOffset… : "id" ou "id.sortie" }`.
- `settings : { two_sided, blend_mode (Opaque, Masked, Translucent…), shading_model (DefaultLit, Unlit,
  TwoSidedFoliage…) }`.

## Nodes courants (noms vérifiés dans UEFN)

| Type | Entrées | Réglages utiles | Sert à |
|---|---|---|---|
| `Constant`, `Constant2Vector`, `Constant3Vector` | — | `R`, `G`, `B` | valeurs fixes |
| `ScalarParameter`, `VectorParameter` | — | `ParameterName`, `DefaultValue` | valeurs réglables par instance |
| `TextureSampleParameter2D` | `UVs` | `ParameterName`, `Texture`, `SamplerSource` | texture réglable |
| `TextureCoordinate` | — | `CoordinateIndex`, `UTiling`, `VTiling` | UV du mesh |
| `Add`, `Subtract`, `Multiply`, `Divide` | `A`, `B` | `ConstA`, `ConstB` (si une entrée est vide) | calcul |
| `DotProduct` (pas `Dot`) | `A`, `B` | — | produit scalaire |
| `LinearInterpolate` (pas `Lerp`) | `A`, `B`, `Alpha` | — | mélange |
| `Power` | `Base`, `Exp` | exposant 2 par défaut | courbe, masque |
| `OneMinus`, `Frac`, `Floor`, `Sine`, `Cosine` | `Input` | `Period` (Sine, Cosine) | — |
| `ComponentMask` | `Input` | `R`, `G`, `B`, `A` (seulement ceux donnés) | garder des canaux |
| `AppendVector` | `A`, `B` | — | assembler (U, V) ou (X, Y, Z) |
| `Time`, `WorldPosition`, `ObjectPositionWS` | — | — | animation, position |

## Pièges

- **V retourné** : un FBX venu de Blender a son V inversé dans UEFN. Un masque « pied → pointe » tiré de
  `TexCoord.G` doit passer par `OneMinus` (dans `M_Herbe`, `B6b` avant `C12`).
- **`Sine` a `Period = 1`** par défaut (un tour par unité) : mettez `Period: 6.283185` pour travailler en radians.
- `Dot` s'appelle `DotProduct`, `Lerp` s'appelle `LinearInterpolate`.
- Un `ComponentMask` n'a que les canaux donnés (POP décoche les autres ; dans UEFN, R et G sont cochés d'office).
- Chemins dans le **montage du projet** (`/<id>/POP/…`, l'id que montrent les chemins des acteurs), pas
  `/<NomDuProjet>/…`. `POP/T_Herbe_Degrade` suffit : POP complète.
- Les paramètres d'un matériau sont visibles dans le digest Verse (`M_X := class(material)` avec `var Vitesse:float`)
  après une compilation Verse : on peut les changer depuis Verse.
- Après la compilation d'un matériau, UEFN compile ses shaders quelques secondes : l'appel suivant peut attendre.
- `set_material_instance_*_parameter_value` rend `False` même quand la valeur est prise : POP relit pour vérifier.

## Exemple complet : `M_Herbe` (GrassCutter, #98)

Touffes d'herbe : une couleur tirée au hasard par copie dans une texture de dégradé (8 colonnes), et du vent plus fort
vers la pointe. 39 nodes, 37 liens, 4 sorties : c'est le graphe relu dans le vrai UEFN le 15/12/2026.

- A1 à A8 : un nombre au hasard par copie, tiré de la position de l'objet (`frac(sin(dot(pos, (12.9898, 78.233))) × 43758.5)`).
- B1 à B8 : la colonne de la texture (U = (floor(rand × 8) + 0,5) / 8), le dégradé suit V.
- C1 à C20 : la vague (temps × vitesse + position + hasard), multipliée par le masque de pointe (V au carré) et
  l'amplitude, dans la direction du vent → `WorldPositionOffset`.

```json
{ "name": "M_Herbe",
  "settings": { "two_sided": true, "blend_mode": "Opaque", "shading_model": "DefaultLit" },
  "nodes": [
    {"id": "A1", "type": "ObjectPositionWS", "comment": "Position objet"},
    {"id": "A2", "type": "ComponentMask", "props": {"R": true, "G": true}, "comment": "Masque RG"},
    {"id": "A3", "type": "Multiply", "props": {"ConstB": 0.0137}, "comment": "x 0.0137"},
    {"id": "A4", "type": "Constant2Vector", "props": {"R": 12.9898, "G": 78.233002}, "comment": "(12.9898, 78.233)"},
    {"id": "A5", "type": "DotProduct", "comment": "Dot (A3, A4)"},
    {"id": "A6", "type": "Sine", "props": {"Period": 6.283185}, "comment": "Sinus"},
    {"id": "A7", "type": "Multiply", "props": {"ConstB": 43758.5}, "comment": "x 43758.5"},
    {"id": "A8", "type": "Frac", "comment": "RAND (sert aussi au vent C8)"},
    {"id": "B1", "type": "Multiply", "props": {"ConstB": 8.0}, "comment": "Rand x 8"},
    {"id": "B2", "type": "Floor", "comment": "Floor"},
    {"id": "B3", "type": "Add", "props": {"ConstB": 0.5}, "comment": "+ 0.5"},
    {"id": "B4", "type": "Divide", "props": {"ConstB": 8.0}, "comment": "/ 8 = U"},
    {"id": "B5", "type": "TextureCoordinate", "comment": "UV du mesh"},
    {"id": "B6", "type": "ComponentMask", "props": {"G": true}, "comment": "Masque G = V (pied->pointe)"},
    {"id": "B6b", "type": "OneMinus", "comment": "V retourné (UV d'un FBX de Blender)"},
    {"id": "B7", "type": "AppendVector", "comment": "Append (U = B4, V = B6)"},
    {"id": "B8", "type": "TextureSampleParameter2D", "props": {"ParameterName": "Degrade", "Texture": "POP/T_Herbe_Degrade", "SamplerSource": "SSM_Clamp_WorldGroupSettings"}, "comment": "Texture Degrade -> RGB vers Base Color"},
    {"id": "B9", "type": "ScalarParameter", "props": {"ParameterName": "Roughness", "DefaultValue": 0.9}, "comment": "Roughness 0.9 -> Roughness"},
    {"id": "B10", "type": "ScalarParameter", "props": {"ParameterName": "Specular", "DefaultValue": 0.2}, "comment": "Specular 0.2 -> Specular"},
    {"id": "C1", "type": "Time", "comment": "Time"},
    {"id": "C2", "type": "ScalarParameter", "props": {"ParameterName": "Vitesse", "DefaultValue": 1.6}, "comment": "Vitesse 1.6"},
    {"id": "C3", "type": "Multiply", "comment": "Time x Vitesse"},
    {"id": "C4", "type": "WorldPosition", "comment": "Position monde"},
    {"id": "C5", "type": "ComponentMask", "props": {"R": true, "G": true}, "comment": "Masque RG"},
    {"id": "C6", "type": "Constant2Vector", "props": {"R": 0.004, "G": 0.003}, "comment": "(0.004, 0.003)"},
    {"id": "C7", "type": "DotProduct", "comment": "Dot (C5, C6)"},
    {"id": "C8", "type": "Multiply", "props": {"ConstB": 6.283185}, "comment": "Rand (A8) x 6.28"},
    {"id": "C9", "type": "Add", "comment": "C3 + C7"},
    {"id": "C10", "type": "Add", "comment": "C9 + C8"},
    {"id": "C11", "type": "Sine", "props": {"Period": 6.283185}, "comment": "Sinus = vague"},
    {"id": "C12", "type": "Power", "comment": "V (B6) au carre = masque pointe"},
    {"id": "C13", "type": "Multiply", "comment": "C11 x C12"},
    {"id": "C14", "type": "ScalarParameter", "props": {"ParameterName": "Amplitude", "DefaultValue": 6.0}, "comment": "Amplitude 6 cm"},
    {"id": "C15", "type": "Multiply", "comment": "C13 x C14"},
    {"id": "C16", "type": "VectorParameter", "props": {"ParameterName": "DirectionVent", "DefaultValue": [1.0, 0.4, 0.0, 0.0]}, "comment": "Direction du vent (1, 0.4)"},
    {"id": "C17", "type": "ComponentMask", "props": {"R": true, "G": true}, "comment": "Masque RG"},
    {"id": "C18", "type": "Multiply", "comment": "C17 x C15"},
    {"id": "C19", "type": "Constant", "props": {"R": 0.0}, "comment": "0 (Z)"},
    {"id": "C20", "type": "AppendVector", "comment": "Append (C18, C19) -> World Position Offset"}
  ],
  "links": [
    {"from": "B6", "to": "B6b.Input"},
    {"from": "B7", "to": "B8.UVs"},
    {"from": "C18", "to": "C20.A"},
    {"from": "C19", "to": "C20.B"},
    {"from": "A1", "to": "A2.Input"},
    {"from": "A2", "to": "A3.A"},
    {"from": "A3", "to": "A5.A"},
    {"from": "A4", "to": "A5.B"},
    {"from": "A5", "to": "A6.Input"},
    {"from": "A6", "to": "A7.A"},
    {"from": "A7", "to": "A8.Input"},
    {"from": "A8", "to": "B1.A"},
    {"from": "B1", "to": "B2.Input"},
    {"from": "B2", "to": "B3.A"},
    {"from": "B3", "to": "B4.A"},
    {"from": "B5", "to": "B6.Input"},
    {"from": "B4", "to": "B7.A"},
    {"from": "B6", "to": "B7.B"},
    {"from": "C1", "to": "C3.A"},
    {"from": "C2", "to": "C3.B"},
    {"from": "C4.XYZ", "to": "C5.Input"},
    {"from": "C5", "to": "C7.A"},
    {"from": "C6", "to": "C7.B"},
    {"from": "A8", "to": "C8.A"},
    {"from": "C3", "to": "C9.A"},
    {"from": "C7", "to": "C9.B"},
    {"from": "C9", "to": "C10.A"},
    {"from": "C8", "to": "C10.B"},
    {"from": "C10", "to": "C11.Input"},
    {"from": "B6b", "to": "C12.Base"},
    {"from": "C11", "to": "C13.A"},
    {"from": "C12", "to": "C13.B"},
    {"from": "C13", "to": "C15.A"},
    {"from": "C14", "to": "C15.B"},
    {"from": "C16.RGB", "to": "C17.Input"},
    {"from": "C17", "to": "C18.A"},
    {"from": "C15", "to": "C18.B"}
  ],
  "outputs": {"BaseColor": "B8.RGB", "Roughness": "B9", "Specular": "B10", "WorldPositionOffset": "C20"} }
```

Ses 3 instances (une texture de dégradé chacune, dans `POP/`) :

```json
{ "name": "MI_Herbe", "parent": "M_Herbe", "params": { "Degrade": "POP/T_Herbe_Degrade" } }
{ "name": "MI_Herbe_Doree", "parent": "M_Herbe", "params": { "Degrade": "POP/T_Herbe_Doree_Degrade", "Amplitude": 8 } }
{ "name": "MI_Herbe_ArcEnCiel", "parent": "M_Herbe", "params": { "Degrade": "POP/T_Herbe_ArcEnCiel_Degrade", "Vitesse": 2.2 } }
```

Puis, sur toutes les touffes d'un coup : `set_mesh_material { meshes: ["Touffe4_*"], slot: "Herbe", material: "MI_Herbe" }`.
