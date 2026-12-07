# Kit cartoon de POP (#1021) : rocher cartoon de 160 × 120 × 90 cm, larges facettes, couleur pierre bleutée.
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=160x120x90 triangles_max=100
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

random.seed(11)  # même rocher à chaque essai ; changez la graine pour une variante
DIM = Vector((1.6, 1.2, 0.9))
bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=2, radius=0.5)
o = bpy.context.object
for v in o.data.vertices:
    v.co *= random.uniform(0.88, 1.1)
for v in o.data.vertices:  # base aplatie : le rocher tient au sol
    v.co.z = max(v.co.z, -0.3)
lo = Vector([min(v.co[i] for v in o.data.vertices) for i in range(3)])
hi = Vector([max(v.co[i] for v in o.data.vertices) for i in range(3)])
for v in o.data.vertices:
    v.co = Vector([(v.co[i] - lo[i]) / (hi[i] - lo[i]) * DIM[i] for i in range(3)])
o.data.materials.append(kit_mat("Pierre"))
rocher = pop_finaliser("Kit_Rocher", lissage=None)
pop_collision(rocher)
