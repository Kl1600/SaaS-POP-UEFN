# Kit cartoon de POP (#1021) : dalle de chemin, 512 × 512 × 24 cm : bande de terre de 256 cm le long de Y, herbe de chaque côté.
# Deux dalles bout à bout en Y continuent le chemin ; une rotation de 90° le fait aller le long de X.
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=512x512x24 triangles_max=100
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


def dalle(lx, ly, h, coupes=()):
    """Pavé de lx × ly × h m, pivot au centre de la base, coupé par les plans `coupes` [(axe 0/1/2, valeur)] pour
    colorier des bandes ; ses faces restent des quadrilatères, sans face cachée."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=(lx, ly, h), verts=bm.verts)
    bmesh.ops.translate(bm, vec=(0, 0, h / 2), verts=bm.verts)
    for axe, v in coupes:
        co, no = [0, 0, 0], [0, 0, 0]
        co[axe], no[axe] = v, 1
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=co, plane_no=no)
    me = bpy.data.meshes.new("dalle")
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new("dalle", me)
    bpy.context.collection.objects.link(o)
    return o


def strates(c, n, haut):
    """Côtés d'une falaise d'île : liseré d'herbe en haut, puis bandes de terre claire et sombre."""
    if n.z > 0.5:
        return "Herbe"
    if n.z < -0.5:
        return "Terre_ombre"
    z = haut - c.z
    return "Herbe" if z < 0.24 else "Terre" if z < 1.44 else "Terre_ombre" if z < 2.64 else "Terre"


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

o = dalle(5.12, 5.12, 0.24, coupes=[(0, -1.28), (0, 1.28)])
colorier(o, lambda c, n: ("Terre" if abs(c.x) < 1.28 else "Herbe") if n.z > 0.5 else "Terre")
sol = pop_finaliser("Kit_Chemin", lissage=None)
pop_verifier_kit(sol)
pop_collision(sol)
