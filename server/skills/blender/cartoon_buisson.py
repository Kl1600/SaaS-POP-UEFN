# Kit cartoon de POP (#1021) : buisson de trois boules, environ 175 × 107 × 94 cm, collision basse.
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=174.9x107.2x93.5 triangles_max=550
import bpy, bmesh, math, random
from mathutils import Vector

# Palette du kit cartoon de POP (#1021), la même pour toutes ses pièces : couleurs saturées, ombres teintées (jamais de
# gris ni de noir), rugosité forte pour un rendu plat, lisible de loin. Pas de contour : le style visé (maps tycoon
# cartoon, Grasscutter) n'en a pas.
PALETTE = {"Herbe": "#5BC236", "Feuillage": "#2F9A3C", "Terre": "#E07A2E", "Terre_ombre": "#A8521F",
           "Bois": "#C98A4B", "Pierre": "#9DB3D6", "Accent": "#FFC83D"}


def kit_mat(nom):
    return pop_materiau(nom, PALETTE[nom], rugosite=0.75)


def colorier(o, regle):
    """Donne à chaque face de `o` le matériau rendu par regle(centre, normale) (noms de la palette)."""
    noms = []
    for p in o.data.polygons:
        n = regle(o.matrix_world @ p.center, p.normal)
        if n not in noms:
            noms.append(n)
            o.data.materials.append(kit_mat(n))
        p.material_index = noms.index(n)

objets = []
for (x, y, z), r, nom in [((0, 0, 0.45), 0.55, "Feuillage"), ((0.5, 0.1, 0.36), 0.42, "Herbe"), ((-0.45, -0.05, 0.34), 0.4, "Feuillage")]:
    bpy.ops.mesh.primitive_uv_sphere_add(segments=12, ring_count=7, radius=r, location=(x, y, z))
    s = bpy.context.object
    s.scale = (1, 1, 0.85)
    s.data.materials.append(kit_mat(nom))
    objets.append(s)
buisson = pop_finaliser("Kit_Buisson", objets=objets, lissage=60)
pop_collision(buisson, [((0, 0, 0.3), (1.4, 0.9, 0.6))])
