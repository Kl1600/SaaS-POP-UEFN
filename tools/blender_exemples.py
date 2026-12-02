"""Vérifie les exemples Blender de POP (#956) : chaque script de server/skills/blender/ tourne dans l'enveloppe de
Forge (link/src/blender.rs) suivie de l'export FBX de 3D Studio (server/src/studio3d.rs), sans erreur ni
avertissement, aux dimensions et sous le budget de triangles annoncés dans son en-tête (« # ATTENDU ... ») ; le glTF
produit est relu dans un Blender neuf et doit avoir les mêmes dimensions.

Il faut un Python où `import bpy` marche (Blender 5.2 LTS en module, #964) :
    python tools/blender_exemples.py --python /tmp/bpy52/bin/python [--apercus dossier] [exemple ...]
Sans ce Python, rien n'est vérifié (code 2).
"""
import argparse, json, os, re, shutil, subprocess, sys, tempfile

RACINE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXEMPLES = os.path.join(RACINE, "server", "skills", "blender")

RELIRE = r'''
import bpy, json, sys
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=sys.argv[-1])
pts = [o.matrix_world @ v.co for o in bpy.context.scene.objects if o.type == "MESH"
       and not o.name.upper().startswith(("UCX_", "UBX_", "USP_", "UCP_")) for v in o.data.vertices]
print("GLTF=" + json.dumps([round((max(p[i] for p in pts) - min(p[i] for p in pts)) * 100, 1) for i in range(3)]))
'''


def lire_rust(fichier, debut, fin):
    s = open(os.path.join(RACINE, fichier), encoding="utf-8").read()
    i = s.index(debut) + len(debut)
    return s[i:s.index(fin, i)]


def attendu(src):
    m = re.search(r"#\s*ATTENDU\s+dimensions_cm=([\d.]+)x([\d.]+)x([\d.]+)\s+triangles_max=(\d+)", src)
    if not m:
        raise ValueError("en-tête « # ATTENDU dimensions_cm=LxPxH triangles_max=N » absent")
    return [float(m.group(i)) for i in (1, 2, 3)], int(m.group(4))


def proche(a, b):
    return all(abs(x - y) <= max(1.0, y * 0.01) for x, y in zip(a, b))


def verifier(py, enveloppe, export, nom, apercus):
    src = open(os.path.join(EXEMPLES, nom), encoding="utf-8").read()
    dims, tri_max = attendu(src)
    t = tempfile.mkdtemp(prefix="pop956-")
    try:
        open(os.path.join(t, "script.py"), "w", encoding="utf-8").write(src + export)
        open(os.path.join(t, "pop_lancer.py"), "w", encoding="utf-8").write(enveloppe)
        p = subprocess.run([py, os.path.join(t, "pop_lancer.py")], cwd=t, timeout=120, capture_output=True, text=True)
        if p.returncode != 0:
            f = os.path.join(t, "erreur.txt" if os.path.exists(os.path.join(t, "erreur.txt")) else "journal.txt")
            err = open(f, encoding="utf-8").read()[-1500:] if os.path.exists(f) else p.stderr[-800:]
            return False, "échec : " + err.strip()
        infos = json.load(open(os.path.join(t, "infos.json"), encoding="utf-8"))
        pb = []
        if not proche(infos["dimensions_cm"], dims):
            pb.append("dimensions %s au lieu de %s" % (infos["dimensions_cm"], dims))
        if infos["triangles"] > tri_max:
            pb.append("%d triangles (budget %d)" % (infos["triangles"], tri_max))
        if infos["avertissements"]:
            pb.append("avertissements : " + " | ".join(infos["avertissements"]))
        if not infos["collisions"]:
            pb.append("aucune collision UCX_")
        for f in ("sortie.fbx", "sortie.glb", "apercu.png"):
            if not os.path.getsize(os.path.join(t, f)):
                pb.append(f + " vide")
        r = subprocess.run([py, "-c", RELIRE, os.path.join(t, "sortie.glb")], timeout=60, capture_output=True, text=True)
        g = [json.loads(l[5:]) for l in r.stdout.splitlines() if l.startswith("GLTF=")]
        if not g or not proche(g[0], dims):
            pb.append("glTF relu : %s" % (g[0] if g else r.stderr[-300:]))
        if apercus:
            os.makedirs(apercus, exist_ok=True)
            shutil.copy(os.path.join(t, "apercu.png"), os.path.join(apercus, nom[:-3] + ".png"))
        resume = "%s cm, %d triangles (budget %d), %d objet, matériaux %s, collisions %d, glTF relu %s cm" % (
            "×".join("%g" % x for x in infos["dimensions_cm"]), infos["triangles"], tri_max, infos["objets"],
            ", ".join(infos["materiaux"]), len(infos["collisions"]), "×".join("%g" % x for x in g[0]) if g else "?")
        return not pb, resume + ("" if not pb else " ; PROBLÈME : " + " ; ".join(pb))
    finally:
        shutil.rmtree(t, ignore_errors=True)


def main():
    a = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    a.add_argument("--python", default=os.environ.get("POP_BPY_PYTHON", ""))
    a.add_argument("--apercus", help="dossier où copier l'aperçu 4 vues de chaque exemple")
    a.add_argument("exemples", nargs="*")
    o = a.parse_args()
    if not o.python or not shutil.which(o.python) or subprocess.run([o.python, "-c", "import bpy"], capture_output=True).returncode != 0:
        print("Pas de Python avec bpy (--python ou POP_BPY_PYTHON) : exemples NON vérifiés.")
        return 2
    enveloppe = lire_rust("link/src/blender.rs", 'pub const ENVELOPPE: &str = r#"', '"#;')
    export = lire_rust("server/src/studio3d.rs", 'const EXPORT_FBX: &str = "', '";').encode().decode("unicode_escape")
    noms = o.exemples or sorted(f for f in os.listdir(EXEMPLES) if f.endswith(".py"))
    ok = True
    for n in noms:
        bon, msg = verifier(o.python, enveloppe, export, n if n.endswith(".py") else n + ".py", o.apercus)
        ok &= bon
        print(("OK    " if bon else "ÉCHEC ") + n + " : " + msg)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
