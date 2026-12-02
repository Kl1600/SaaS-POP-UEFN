# Cuisson de textures (baking)

> Adapté de EL4CTEO/blender-skills (MIT), compétence `blender-texture-baking` ; licence :
> `LICENSE-blender-skills.md` (© 2026 EL4CTEO).

## État dans POP : pas encore utilisable jusqu'à UEFN

La cuisson marche dans Blender sans fenêtre (Cycles sur le processeur), mais **les images produites ne sont pas
gardées** : Forge ne garde que le FBX, le glTF et l'aperçu de `blender_build`, et `import_asset` n'importe que le
FBX. De plus la cuisson est lente sur le processeur (limite de 120 s). Donc :

- **Ne cuisez pas** dans `blender_build` pour l'instant ; faites des matériaux unis (`blender:materiaux`) et du
  mid-poly (`blender:hardsurface`), qui n'ont pas besoin de carte de normales.
- Si l'humain veut un asset « héros » texturé, dites-le-lui : il faudra une évolution de POP (garder les textures
  `T_*.png` avec le FBX et les importer).

## Pour quand ce sera possible

### Préparation (la plupart des défauts viennent d'ici)

1. Low poly : UV dépliées sans chevauchement, marge ≥ 8 px à la résolution de cuisson, échelle appliquée.
2. **Arêtes dures = coutures UV** sur le low poly ; jamais d'arête dure au milieu d'un îlot.
3. Triangulez le low poly comme le fera le moteur (export triangulé) : sinon coutures d'ombrage.
4. Le high poly couvre tout le low et ne dépasse que de peu ; paires nommées `X_low` / `X_high`, pièces écartées
   les unes des autres pendant la cuisson pour qu'elles ne se projettent pas entre elles.
5. Contrôle qualité des deux (`blender:controle`) : normales retournées et morceaux flottants font les déchets.

### Rayons

- `extrusion` (m) : doit dépasser la plus grande distance dont le high sort du low ; trop petit = trous, trop grand
  = détails des pièces voisines.
- **Cage** : copie du low gonflée, quand l'extrusion uniforme échoue (coins creux, pièces fines).

### Cartes

| Carte | Espace | Notes |
|---|---|---|
| normales | Non-Color, tangente ; **DirectX pour Unreal** (vert inversé) | 8 bits suffisent pour un jeu |
| occlusion (AO) | Non-Color | 64 à 256 échantillons |
| couleur de base | sRGB | par surcharge en émission des entrées du Principled |
| rugosité, métal | Non-Color | à ranger dans l'ORM |

ORM = R occlusion, V rugosité, B métal (standard Unreal et glTF). L'image cible doit être le nœud Image **actif**
dans **chaque** matériau du low ; les images ne s'enregistrent pas seules (`img.save()`).

### Défauts fréquents

| Symptôme | Cause | Remède |
|---|---|---|
| Lignes ondulées sur un cylindre | low trop pauvre | plus de segments, ou une cage |
| Détails penchés | normales moyennées du low | arêtes dures + coutures, ou cage |
| Zones noires | rayons qui ratent, normales retournées | plus d'extrusion, contrôle qualité |
| Coutures visibles dans le moteur | marge trop petite, arête dure sans couture | marge ≥ 16 px en 2K |
| Relief inversé dans UEFN | OpenGL au lieu de DirectX | cuire en DirectX, ou inverser le vert à l'import |
