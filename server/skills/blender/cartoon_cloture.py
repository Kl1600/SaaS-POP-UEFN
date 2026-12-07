# Kit cartoon de POP (#1021) : clôture en bois, 512 × 20 × 128 cm : trois poteaux arrondis et deux lisses, bout à bout sur la grille.
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=512x20x128 triangles_max=700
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


def pop_verifier_kit(o, grille=5.12, tol=0.001):
    """Vérifie une pièce de kit modulaire (après pop_finaliser) ; lève une erreur avec la liste des défauts.
    Repris de blender:sol_modulaire : emprise multiple de la grille, pivot au centre de la base, pas de trou."""
    sur = lambda x, g: abs(x / g - round(x / g)) * g <= tol
    vs = [o.matrix_world @ v.co for v in o.data.vertices]
    lo = [min(v[i] for v in vs) for i in range(3)]
    hi = [max(v[i] for v in vs) for i in range(3)]
    pb = []
    for i, axe in enumerate("XY"):
        d = hi[i] - lo[i]
        if d >= grille / 4 - tol and not sur(d, grille / 4):
            pb.append("emprise %s de %.1f cm : pas un multiple de %g cm" % (axe, d * 100, grille * 25))
    if abs(lo[2]) > tol or abs(lo[0] + hi[0]) > 2 * tol or abs(lo[1] + hi[1]) > 2 * tol:
        pb.append("pivot pas au centre de la base (z min = 0, centré en X et Y)")
    bm = bmesh.new()
    bm.from_mesh(o.data)
    ouverts = [v for e in bm.edges if e.is_boundary for v in e.verts]
    bm.free()
    if ouverts:
        pb.append("%d sommets de bord ouvert (trous)" % len(ouverts))
    if pb:
        raise ValueError("Kit modulaire, %s : %s" % (o.name, " ; ".join(pb)))

def boite(centre, taille, nom, biseau):
    bpy.ops.mesh.primitive_cube_add(size=1, location=centre)
    o = bpy.context.object
    o.scale = taille
    bpy.ops.object.transform_apply(scale=True)
    o.data.materials.append(kit_mat(nom))
    b = o.modifiers.new("biseau", "BEVEL")
    b.width, b.segments = biseau, 2
    return o


objets = [boite((x, 0, 0.64), (0.2, 0.2, 1.28), "Bois", 0.05) for x in (-2.46, 0.0, 2.46)]
objets += [boite((0, 0, z), (4.92, 0.1, 0.14), "Bois", 0.03) for z in (0.48, 0.98)]
cloture = pop_finaliser("Kit_Cloture", objets=objets, lissage=None)  # faces plates : le lissage coupe les arêtes vives (bords ouverts)
pop_verifier_kit(cloture)
pop_collision(cloture)
