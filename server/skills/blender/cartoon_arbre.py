# Kit cartoon de POP (#1021) : arbre rond (sucette) de 301 × 280 × 480 cm : tronc conique et trois boules de feuillage.
# Collision sur le tronc et la couronne.
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=300.6x280x480 triangles_max=800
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

bpy.ops.mesh.primitive_cone_add(vertices=10, radius1=0.3, radius2=0.18, depth=2.3, location=(0, 0, 1.15), end_fill_type="TRIFAN")
tronc = bpy.context.object
tronc.data.materials.append(kit_mat("Bois"))
objets = [tronc]
for (x, y, z), r, nom in [((0, 0, 3.2), 1.4, "Feuillage"), ((0.75, 0.3, 2.75), 0.9, "Feuillage"), ((-0.55, -0.35, 3.95), 0.85, "Herbe")]:
    bpy.ops.mesh.primitive_uv_sphere_add(segments=14, ring_count=8, radius=r, location=(x, y, z))
    s = bpy.context.object
    s.data.materials.append(kit_mat(nom))
    objets.append(s)
arbre = pop_finaliser("Kit_Arbre", objets=objets, lissage=60)
pop_collision(arbre, [((0, 0, 1.0), (0.5, 0.5, 2.0)), ((0, 0, 3.3), (2.6, 2.6, 2.4))])
