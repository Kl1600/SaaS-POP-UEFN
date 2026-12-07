# Kit cartoon de POP (#1021) : panneau de boutique, 384 × 21 × 340 cm : deux poteaux, un cadre en bois et un panneau jaune face à -Y dans Blender
# (+Y dans UEFN).
# Le nom de la boutique (texte) se pose à part dans UEFN.
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=384x21x340 triangles_max=550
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

def boite(centre, taille, nom, biseau):
    bpy.ops.mesh.primitive_cube_add(size=1, location=centre)
    o = bpy.context.object
    o.scale = taille
    bpy.ops.object.transform_apply(scale=True)
    o.data.materials.append(kit_mat(nom))
    b = o.modifiers.new("biseau", "BEVEL")
    b.width, b.segments = biseau, 2
    return o


objets = [boite((x, 0, 1.7), (0.2, 0.2, 3.4), "Bois", 0.04) for x in (-1.72, 1.72)]
objets.append(boite((0, 0, 2.7), (3.84, 0.16, 1.4), "Bois", 0.05))
objets.append(boite((0, -0.09, 2.7), (3.5, 0.04, 1.12), "Accent", 0.015))
panneau = pop_finaliser("Kit_Panneau_Boutique", objets=objets, lissage=40)
pop_collision(panneau, [((x, 0, 1.0), (0.2, 0.2, 2.0)) for x in (-1.72, 1.72)] + [((0, 0, 2.7), (3.84, 0.2, 1.4))])
