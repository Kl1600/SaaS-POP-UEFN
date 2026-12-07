# Kit cartoon de POP (#1021) : tournesol de 76 × 17 × 190 cm, fleur tournée vers -Y dans Blender (+Y dans UEFN) : tige, deux feuilles, cœur et douze pétales.
# Collision sur la tige seulement.
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=75.7x17.1x190 triangles_max=400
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

bpy.ops.mesh.primitive_cylinder_add(vertices=8, radius=0.04, depth=1.45, location=(0, 0, 0.725), end_fill_type="TRIFAN")
tige = bpy.context.object
tige.data.materials.append(kit_mat("Feuillage"))
objets = [tige]
for z, cote in ((0.55, 1), (0.85, -1)):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=8, ring_count=5, radius=0.2, location=(0.2 * cote, 0, z))
    f = bpy.context.object
    f.scale = (1, 0.45, 0.14)
    f.rotation_euler = (0, -0.4 * cote, 0)
    f.data.materials.append(kit_mat("Herbe"))
    objets.append(f)
Z = 1.55  # centre de la fleur
bpy.ops.mesh.primitive_cylinder_add(vertices=14, radius=0.17, depth=0.08, location=(0, -0.02, Z), rotation=(math.pi / 2, 0, 0),
                                    end_fill_type="TRIFAN")
coeur = bpy.context.object
coeur.data.materials.append(kit_mat("Terre_ombre"))
objets.append(coeur)
for i in range(12):
    a = 2 * math.pi * i / 12
    bpy.ops.mesh.primitive_cone_add(vertices=4, radius1=0.07, depth=0.2, location=(0.25 * math.cos(a), 0, Z + 0.25 * math.sin(a)),
                                    end_fill_type="TRIFAN")
    p = bpy.context.object
    p.rotation_euler = (0, math.pi / 2 - a, 0)  # pointe vers l'extérieur, dans le plan de la fleur
    p.scale = (1, 0.35, 1)
    p.data.materials.append(kit_mat("Accent"))
    objets.append(p)
tournesol = pop_finaliser("Kit_Tournesol", objets=objets, lissage=45)
pop_collision(tournesol, [((0, 0, 0.7), (0.12, 0.12, 1.4))])
