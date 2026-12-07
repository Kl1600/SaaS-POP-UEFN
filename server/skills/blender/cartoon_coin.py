# Kit cartoon de POP (#1021) : coin arrondi d'île, 128 × 128 × 384 cm : quart de cylindre dont l'arrondi regarde -X et -Y dans Blender,
# donc -X et +Y dans UEFN (l'export inverse Y). Il ferme l'angle entre deux bordures, à la même hauteur ; lacet dans UEFN :
# 90 pour l'angle (-X, -Y), 180 pour (+X, -Y), 270 pour (+X, +Y), 0 pour (-X, +Y) (vérifié dans UEFN le 07/12).
# Pièce du kit des maps 100 % custom : palette commune, cotes de la grille de Fortnite (compétence studio3d §9).
# ATTENDU dimensions_cm=128x128x384 triangles_max=150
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

H, R, N = 3.84, 1.28, 8
niveaux = [0.0, H - 2.64, H - 1.44, H - 0.24, H]
# Vu de dessus : le coin intérieur (+X, +Y), puis l'arc de rayon 128 cm du point (-64, 64) au point (64, -64).
plan = [(0.64, 0.64)] + [(0.64 + R * math.cos(math.pi * (1 + 0.5 * i / N)), 0.64 + R * math.sin(math.pi * (1 + 0.5 * i / N)))
                         for i in range(N + 1)]
bm = bmesh.new()
anneaux = [[bm.verts.new((x, y, z)) for x, y in plan] for z in niveaux]
k = len(plan)
for a, b in zip(anneaux, anneaux[1:]):
    for i in range(k):
        bm.faces.new((a[i], a[(i + 1) % k], b[(i + 1) % k], b[i]))
for anneau in (anneaux[0], anneaux[-1]):
    for i in range(1, k - 1):  # dessus et dessous en éventail de triangles depuis le coin intérieur : pas de n-gone
        bm.faces.new((anneau[0], anneau[i], anneau[i + 1]))
bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
me = bpy.data.meshes.new("coin")
bm.to_mesh(me)
bm.free()
o = bpy.data.objects.new("coin", me)
bpy.context.collection.objects.link(o)
colorier(o, lambda c, n: strates(c, n, H))
coin = pop_finaliser("Kit_Coin_Ile", lissage=None)
pop_verifier_kit(coin)
pop_collision(coin)
