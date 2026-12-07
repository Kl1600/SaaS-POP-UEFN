# Kit cartoon de POP (#1021) : pastille de prix au sol, 256 × 256 × 8 cm : anneau vert et disque jaune où s'affiche le prix.
# Le texte et l'appareil d'achat se posent à part dans UEFN.
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=256x256x8 triangles_max=650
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

bpy.ops.mesh.primitive_cylinder_add(vertices=32, radius=1.28, depth=0.05, location=(0, 0, 0.025), end_fill_type="TRIFAN")
anneau = bpy.context.object
anneau.data.materials.append(kit_mat("Herbe"))
bpy.ops.mesh.primitive_cylinder_add(vertices=32, radius=1.0, depth=0.08, location=(0, 0, 0.04), end_fill_type="TRIFAN")
disque = bpy.context.object
disque.data.materials.append(kit_mat("Accent"))
for o in (anneau, disque):
    b = o.modifiers.new("biseau", "BEVEL")
    b.width, b.segments = 0.015, 1
pastille = pop_finaliser("Kit_Pastille_Prix", objets=[anneau, disque], lissage=30)
pop_collision(pastille)
