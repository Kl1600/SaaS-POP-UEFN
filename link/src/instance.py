# Instances de matériau et matériau d'un emplacement de mesh (#1311). Envoyé par le relais à `execute_python` d'UEFN,
# précédé de `A = json.loads(...)`. `A['mode']` : 'instance' (create_material_instance) ou 'mesh' (set_mesh_material).
# Tout est vérifié avant de créer ou de modifier un asset. Dernière ligne : `INST={...}` ou `ECHEC=<message>`.
import unreal, json, re, fnmatch, gc

mel = unreal.MaterialEditingLibrary
eal = unreal.EditorAssetLibrary
RACINE = '/' + unreal.EditorLevelLibrary.get_editor_world().get_path_name().split('/')[1]
DOSSIER = RACINE + '/POP/Materiaux'


class Refus(Exception):
    pass


def norm(s):
    return re.sub(r'[^a-z0-9]', '', str(s).lower())


def paquet(o):
    return o.get_path_name().split('.')[0]


def assets_du_projet(classes):
    ar = unreal.AssetRegistryHelpers.get_asset_registry()
    for a in ar.get_assets_by_path(RACINE, True, False):
        if str(a.asset_class_path.asset_name) in classes:
            yield str(a.package_name), str(a.asset_name)


def trouver(nom, classes, quoi):
    """Chemin complet, chemin dans le projet (« POP/T_X ») ou nom seul (cherché dans le projet) → objet chargé."""
    s = str(nom or '').strip()
    m = re.search(r"'([^']+)'", s)
    if m:
        s = m.group(1)
    if '.' in s.rsplit('/', 1)[-1]:
        s = s.rsplit('.', 1)[0]
    if not s:
        raise Refus('%s manquant' % quoi)
    if '/' in s:
        p = s if s.startswith('/') else RACINE + '/' + s
        o = eal.load_asset(p) if eal.does_asset_exist(p) else None
        if o is None:
            raise Refus('%s introuvable : %s' % (quoi, p))
    else:
        trouves = [p for p, n in assets_du_projet(classes) if n == s]
        if len(trouves) != 1:
            raise Refus('%s « %s » : %s dans le projet%s' % (
                quoi, s, 'introuvable' if not trouves else '%d assets de ce nom' % len(trouves),
                ' (' + ', '.join(trouves[:5]) + ') : donnez le chemin' if trouves else ''))
        o = eal.load_asset(trouves[0])
    if o.get_class().get_name() not in classes:
        raise Refus('%s : %s est un %s' % (quoi, paquet(o), o.get_class().get_name()))
    return o


MATERIAUX = ('Material', 'MaterialInstanceConstant')


def lineaire(c):
    """« #RRGGBB » (sRGB, comme un sélecteur de couleur) → linéaire ; [r, g, b, a] : déjà linéaire."""
    if isinstance(c, str) and re.fullmatch(r'#?[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?', c):
        h = c.lstrip('#')
        v = [int(h[i:i + 2], 16) / 255.0 for i in range(0, len(h), 2)]
        f = lambda x: x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4
        return unreal.LinearColor(f(v[0]), f(v[1]), f(v[2]), v[3] if len(v) > 3 else 1.0)
    if isinstance(c, (list, tuple)) and 3 <= len(c) <= 4:
        x = [float(y) for y in c] + [1.0][len(c) - 3:]
        return unreal.LinearColor(*x[:4])
    if isinstance(c, dict):
        g = {norm(k): float(v) for k, v in c.items()}
        return unreal.LinearColor(g.get('r', 0.0), g.get('g', 0.0), g.get('b', 0.0), g.get('a', 1.0))
    raise Refus('couleur attendue : « #RRGGBB » ou [r, g, b, a] en linéaire')


def en_json(v):
    if isinstance(v, unreal.LinearColor):
        return [v.r, v.g, v.b, v.a]
    if isinstance(v, unreal.Object):
        return paquet(v)
    return v


def meme(a, b):
    if isinstance(b, float):
        return a is not None and abs(float(a) - b) < 1e-4
    if isinstance(b, unreal.LinearColor):
        return a is not None and all(abs(getattr(a, c) - getattr(b, c)) < 1e-4 for c in 'rgba')
    return a is not None and b is not None and paquet(a) == paquet(b)


def instance():
    nom = str(A.get('name') or '')
    if not re.fullmatch(r'[A-Za-z0-9_]{1,64}', nom):
        raise Refus('nom d’instance invalide : lettres, chiffres et _ seulement (ex. MI_Herbe_Doree)')
    chemin = DOSSIER + '/' + nom
    existe = eal.does_asset_exist(chemin)
    mi = eal.load_asset(chemin) if existe else None
    if existe and not isinstance(mi, unreal.MaterialInstanceConstant):
        raise Refus('%s existe et n’est pas une instance de matériau' % chemin)
    if A.get('parent'):
        parent = trouver(A['parent'], MATERIAUX, 'matériau parent')
    elif existe:
        parent = mi.get_editor_property('parent')
    else:
        raise Refus('parent manquant (le matériau dont l’instance hérite, ex. M_Herbe)')
    if parent is None:
        raise Refus('%s n’a pas de parent : donnez parent' % chemin)
    # Paramètres du parent, par type.
    noms = {
        'scalaire': [str(x) for x in mel.get_scalar_parameter_names(parent)],
        'couleur': [str(x) for x in mel.get_vector_parameter_names(parent)],
        'texture': [str(x) for x in mel.get_texture_parameter_names(parent)],
    }
    tous = ', '.join('%s (%s)' % (n, t) for t, l in noms.items() for n in l) or 'aucun'
    plan = []
    for k, v in (A.get('params') or {}).items():
        sorte = next((t for t, l in noms.items() if k in l), None)
        if sorte is None:
            proche = [n for l in noms.values() for n in l if norm(n) == norm(k)]
            raise Refus('paramètre « %s » absent de %s%s (paramètres : %s)' % (
                k, parent.get_name(), ' : vouliez-vous « %s » ?' % proche[0] if proche else '', tous))
        try:
            if sorte == 'scalaire':
                val = float(v)
            elif sorte == 'couleur':
                val = lineaire(v)
            else:
                val = trouver(v, ('Texture2D', 'TextureCube', 'TextureRenderTarget2D'), 'texture de %s' % k)
        except (TypeError, ValueError):
            raise Refus('paramètre « %s » : nombre attendu' % k)
        plan.append((k, sorte, val))
    if not plan and existe and not A.get('parent'):
        raise Refus('rien à changer : donnez params')
    # Valeurs d'avant (instance existante), pour l'annulation.
    avant = {}
    if existe:
        lire = {
            'scalaire': mel.get_material_instance_scalar_parameter_value,
            'couleur': mel.get_material_instance_vector_parameter_value,
            'texture': mel.get_material_instance_texture_parameter_value,
        }
        for k, sorte, _ in plan:
            avant[k] = en_json(lire[sorte](mi, k))
        ancien_parent = mi.get_editor_property('parent')
    else:
        mi = unreal.AssetToolsHelpers.get_asset_tools().create_asset(
            nom, DOSSIER, unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew())
        if mi is None:
            raise Exception('UEFN n’a pas créé %s' % chemin)
        ancien_parent = None
    try:
        if not existe or A.get('parent'):
            mel.set_material_instance_parent(mi, parent)
        ecrire = {
            'scalaire': mel.set_material_instance_scalar_parameter_value,
            'couleur': mel.set_material_instance_vector_parameter_value,
            'texture': mel.set_material_instance_texture_parameter_value,
        }
        lire = {
            'scalaire': mel.get_material_instance_scalar_parameter_value,
            'couleur': mel.get_material_instance_vector_parameter_value,
            'texture': mel.get_material_instance_texture_parameter_value,
        }
        for k, sorte, val in plan:
            # UEFN rend « faux » même quand la valeur est prise : on la relit.
            ecrire[sorte](mi, k, val)
            if not meme(lire[sorte](mi, k), val):
                raise Exception('UEFN n’a pas pris la valeur de %s' % k)
        mel.update_material_instance(mi)
        if not eal.save_loaded_asset(mi):
            raise Exception('UEFN n’a pas enregistré l’instance')
    except Exception as x:
        if not existe:
            mi = None
            gc.collect()
            eal.delete_asset(chemin)
            reste = 'rien n’est resté' if not eal.does_asset_exist(chemin) else '%s est resté, supprimez-le dans UEFN' % chemin
        else:
            # Instance existante : on remet les valeurs d'avant.
            for k, sorte, _ in plan:
                try:
                    v = avant.get(k)
                    if v is not None:
                        ecrire[sorte](mi, k, float(v) if sorte == 'scalaire' else lineaire(v) if sorte == 'couleur' else eal.load_asset(v))
                except Exception:
                    pass
            mel.update_material_instance(mi)
            reste = 'valeurs d’avant remises'
        raise Exception('%s ; %s' % (x, reste))
    return {
        'path': chemin, 'created': not existe, 'parent': paquet(parent),
        'set': {k: en_json(v) for k, _, v in plan}, 'before': avant,
        'parent_before': paquet(ancien_parent) if existe and ancien_parent else None,
        'parameters': noms,
    }


def emplacement(sm, slot):
    mats = list(sm.get_editor_property('static_materials'))
    noms = [str(m.get_editor_property('material_slot_name')) for m in mats]
    if isinstance(slot, int) or (isinstance(slot, str) and slot.isdigit()):
        i = int(slot)
        if 0 <= i < len(mats):
            return i, noms
    else:
        for i, n in enumerate(noms):
            if norm(n) == norm(slot):
                return i, noms
    raise Refus('%s n’a pas d’emplacement « %s » (emplacements : %s)' % (sm.get_name(), slot, ', '.join(noms) or 'aucun'))


def meshes(motifs):
    """Chemins, noms, ou motifs avec * (« Touffe4_* »), cherchés parmi les static meshes du projet."""
    tous = None
    vus = []
    for m in motifs:
        if '*' in m or '?' in m:
            if tous is None:
                tous = list(assets_du_projet(('StaticMesh',)))
            cle = m.rsplit('/', 1)[-1]
            hors = [p for p, n in tous if fnmatch.fnmatchcase(n, cle) and ('/' not in m or fnmatch.fnmatchcase(p, (m if m.startswith('/') else RACINE + '/' + m)))]
            if not hors:
                raise Refus('aucun static mesh du projet ne correspond à « %s »' % m)
            objs = [eal.load_asset(p) for p in sorted(hors)]
        else:
            objs = [trouver(m, ('StaticMesh',), 'mesh')]
        for o in objs:
            if paquet(o) not in [paquet(v) for v in vus]:
                vus.append(o)
    if len(vus) > 200:
        raise Refus('%d meshes : 200 au plus par appel' % len(vus))
    return vus


def mesh():
    # Annulation : items = [{mesh, slot (indice), material (chemin ou null)}], tels que rendus dans `before`.
    if A.get('items') is not None:
        plan = []
        for it in A['items']:
            sm = trouver(it['mesh'], ('StaticMesh',), 'mesh')
            i, _ = emplacement(sm, it['slot'])
            mat = trouver(it['material'], MATERIAUX, 'matériau') if it.get('material') else None
            plan.append((sm, i, mat))
    else:
        mat = trouver(A.get('material'), MATERIAUX, 'matériau')
        plan = []
        for sm in meshes([str(m) for m in (A.get('meshes') or [])]):
            i, _ = emplacement(sm, A.get('slot', 0))
            plan.append((sm, i, mat))
    if not plan:
        raise Refus('aucun mesh : meshes = chemins, noms ou motifs (« Touffe4_* »)')
    avant = []
    try:
        for sm, i, mat in plan:
            ancien = sm.get_material(i)
            avant.append({'mesh': paquet(sm), 'slot': i, 'material': paquet(ancien) if ancien else None})
            sm.set_material(i, mat)
            if not eal.save_loaded_asset(sm):
                raise Exception('UEFN n’a pas enregistré %s' % sm.get_name())
    except Exception as x:
        # Remet les meshes déjà touchés (`avant` n'a que ceux-là).
        for (sm, _, _), b in zip(plan, avant):
            try:
                sm.set_material(b['slot'], eal.load_asset(b['material']) if b['material'] else None)
                eal.save_loaded_asset(sm)
            except Exception:
                pass
        raise Exception('%s ; meshes remis comme avant' % x)
    return {
        'changed': [{'mesh': b['mesh'], 'slot': b['slot'], 'material': paquet(m) if m else None} for b, (_, _, m) in zip(avant, plan)],
        'before': avant,
    }


try:
    print('INST=' + json.dumps({'instance': instance, 'mesh': mesh}[A.get('mode')]()))
except Refus as r:
    print('ECHEC=' + json.dumps('Rien n’a été créé ni modifié : ' + str(r)))
except Exception as x:
    print('ECHEC=' + json.dumps('Échec dans UEFN : ' + str(x)))
gc.collect()
