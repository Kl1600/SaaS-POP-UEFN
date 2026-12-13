# Matériau UEFN construit d'après une description JSON (#1310). Envoyé par le relais à `execute_python` d'UEFN, précédé
# de `A = json.loads(...)` (la description, déjà vérifiée dans sa forme par le serveur POP).
# Tout est vérifié AVANT de créer ou de toucher un asset (types, propriétés, valeurs, entrées, sorties) ; une erreur
# pendant la construction défait ce qui a été fait. Dernière ligne : `MAT={...}` (réussite) ou `ECHEC=<message>`.
import unreal, json, re, gc

mel = unreal.MaterialEditingLibrary
eal = unreal.EditorAssetLibrary
RACINE = '/' + unreal.EditorLevelLibrary.get_editor_world().get_path_name().split('/')[1]
DOSSIER = RACINE + '/POP/Materiaux'

# Noms courants (Unreal, Blender, shaders) → vrai nom de classe dans UEFN.
ALIAS = {
    'dot': 'DotProduct', 'lerp': 'LinearInterpolate', 'mul': 'Multiply', 'mult': 'Multiply', 'sub': 'Subtract',
    'div': 'Divide', 'sin': 'Sine', 'cos': 'Cosine', 'mask': 'ComponentMask', 'append': 'AppendVector',
    'texcoord': 'TextureCoordinate', 'uv': 'TextureCoordinate', 'uvs': 'TextureCoordinate',
    'objectposition': 'ObjectPositionWS', 'worldposition': 'WorldPosition', 'absoluteworldposition': 'WorldPosition',
    'scalar': 'ScalarParameter', 'scalarparam': 'ScalarParameter', 'vector': 'VectorParameter',
    'vectorparam': 'VectorParameter', 'texture': 'TextureSampleParameter2D', 'textureparameter': 'TextureSampleParameter2D',
    'textureparam': 'TextureSampleParameter2D', 'texturesample': 'TextureSample', 'random': 'PerInstanceRandom',
    'rand': 'PerInstanceRandom', 'const': 'Constant', 'constant1vector': 'Constant', 'float': 'Constant',
    'float2': 'Constant2Vector', 'float3': 'Constant3Vector', 'float4': 'Constant4Vector', 'pow': 'Power',
    'oneminus': 'OneMinus', '1-x': 'OneMinus', 'invert': 'OneMinus', 'switch': 'StaticSwitchParameter',
}
# Entrées : nom de propriété (texte copié d'UEFN) → nom affiché, celui qu'attend le Python d'UEFN.
ALIAS_ENTREE = {'coordinates': 'UVs', 'exponent': 'Exp', 'coordinate': 'Coordinate'}


class Refus(Exception):
    pass


class Echec(Exception):
    pass


def norm(s):
    return re.sub(r'[^a-z0-9]', '', str(s).lower())


def snake(n):
    n = str(n)
    if n.startswith('b') and len(n) > 1 and n[1].isupper():
        n = n[1:]
    return re.sub(r'(?<=[a-z0-9])([A-Z])', r'_\1', n).lower()


def classe(t):
    t = str(t or '')
    nom = t[len('MaterialExpression'):] if t.startswith('MaterialExpression') else t
    c = getattr(unreal, 'MaterialExpression' + nom, None)
    if c is None:
        vrai = ALIAS.get(norm(nom))
        if vrai is None:
            for n in dir(unreal):
                if n.startswith('MaterialExpression') and norm(n[18:]) == norm(nom):
                    vrai = n[18:]
                    break
        if vrai:
            raise Refus('type de node « %s » inconnu dans UEFN : utilisez « %s »' % (t, vrai))
        raise Refus('type de node « %s » inconnu dans UEFN (noms de classe sans « MaterialExpression » : Multiply, Sine, DotProduct, LinearInterpolate, ScalarParameter, TextureSampleParameter2D…)' % t)
    return c, nom


def enum_valeur(cls, v, prefixes):
    vn = norm(v)
    for p in prefixes:
        if vn.startswith(norm(p)):
            vn = vn[len(norm(p)):]
    noms = [n for n in dir(cls) if n.isupper() and not n.endswith('_MAX') and n != 'MAX']
    for n in noms:
        nn = norm(n)
        for p in prefixes:
            if nn.startswith(norm(p)):
                nn = nn[len(norm(p)):]
        if nn == vn:
            return getattr(cls, n)
    raise Refus('valeur « %s » inconnue (valeurs : %s)' % (v, ', '.join(noms)))


def chemin_asset(v):
    s = str(v).strip()
    m = re.search(r"'([^']+)'", s)
    if m:
        s = m.group(1)
    if not s.startswith('/'):
        s = RACINE + '/' + s.lstrip('/')
    if '.' in s.rsplit('/', 1)[-1]:
        s = s.rsplit('.', 1)[0]
    return s


def couleur(v):
    if isinstance(v, dict):
        g = {norm(k): float(x) for k, x in v.items()}
        return unreal.LinearColor(g.get('r', 0.0), g.get('g', 0.0), g.get('b', 0.0), g.get('a', 1.0))
    if isinstance(v, (list, tuple)) and 1 <= len(v) <= 4:
        x = [float(y) for y in v] + [0.0, 0.0, 0.0, 1.0][len(v):]
        return unreal.LinearColor(*x)
    raise Refus('couleur attendue : [r, g, b, a] ou {"r": …}')


def convertir(cur, v, prop):
    if isinstance(cur, unreal.EnumBase):
        return enum_valeur(type(cur), v, [])
    if isinstance(cur, bool):
        if not isinstance(v, bool):
            raise Refus('vrai ou faux attendu')
        return v
    if isinstance(cur, int):
        return int(v)
    if isinstance(cur, float):
        return float(v)
    if isinstance(cur, unreal.LinearColor):
        return couleur(v)
    if isinstance(cur, unreal.Vector2D):
        return unreal.Vector2D(float(v[0]), float(v[1]))
    if isinstance(cur, unreal.Vector):
        return unreal.Vector(float(v[0]), float(v[1]), float(v[2]))
    if isinstance(cur, (str, unreal.Name)):
        return str(v)
    if cur is None or isinstance(cur, unreal.Object):
        if not isinstance(v, str):
            raise Refus('chemin d’asset attendu')
        p = chemin_asset(v)
        o = eal.load_asset(p) if eal.does_asset_exist(p) else None
        if o is None:
            raise Refus('asset introuvable : %s (chemin dans le montage du projet, %s/…)' % (p, RACINE))
        return o
    raise Refus('type de valeur non géré (%s)' % type(cur).__name__)


def regler(e, props, nid):
    for k, v in (props or {}).items():
        p = snake(k)
        try:
            cur = e.get_editor_property(p)
        except Exception:
            raise Refus('node « %s » : propriété « %s » inconnue pour %s' % (nid, k, e.get_class().get_name()))
        try:
            e.set_editor_property(p, convertir(cur, v, p))
        except Refus as r:
            raise Refus('node « %s », %s : %s' % (nid, k, r))
        except Exception as x:
            raise Refus('node « %s », %s = %s refusé par UEFN : %s' % (nid, k, json.dumps(v), x))


def bout(s):
    # « id » ou « id.sortie » (l'id ne contient pas de point).
    s = str(s or '')
    return (s.split('.', 1) + [''])[:2]


def propriete_materiau(nom):
    try:
        return enum_valeur(unreal.MaterialProperty, nom, ['MP_'])
    except Refus:
        raise Refus('entrée du matériau « %s » inconnue (BaseColor, Metallic, Specular, Roughness, EmissiveColor, Opacity, OpacityMask, Normal, WorldPositionOffset, AmbientOcclusion, Refraction, PixelDepthOffset, SubsurfaceColor)' % nom)


def verifier():
    """Tout ce qui peut être vérifié sans créer d'asset, sur des nodes temporaires."""
    nodes = A.get('nodes') or []
    plan, vus = [], {}
    for n in nodes:
        nid = str(n.get('id') or '')
        if not nid or '.' in nid or nid in vus:
            raise Refus('node sans id, id avec un point, ou id en double : « %s »' % nid)
        c, t = classe(n.get('type'))
        e = c()
        regler(e, n.get('props'), nid)
        ins = list(mel.get_material_expression_input_names(e))
        outs = list(mel.get_material_expression_output_names(e))
        vus[nid] = (c, ins, outs)
        plan.append((nid, c, n))

    def sortie(nid, s, ou):
        if nid not in vus:
            raise Refus('%s : node « %s » inconnu' % (ou, nid))
        outs = vus[nid][2]
        if s == '' or norm(s) in ('', 'out', 'output', 'result'):
            return ''
        for o in outs:
            if norm(o) == norm(s):
                return o
        raise Refus('%s : « %s » n’a pas de sortie « %s » (sorties : %s)' % (ou, nid, s, ', '.join(o or '(principale)' for o in outs)))

    liens, pris = [], set()
    for l in A.get('links') or []:
        (fid, fs), (tid, ti) = bout(l.get('from')), bout(l.get('to'))
        ou = 'lien %s → %s' % (l.get('from'), l.get('to'))
        fs = sortie(fid, fs, ou)
        if tid not in vus:
            raise Refus('%s : node « %s » inconnu' % (ou, tid))
        ins = vus[tid][1]
        voulu = ALIAS_ENTREE.get(norm(ti), ti)
        vrai = next((i for i in ins if norm(i) == norm(voulu)), None)
        if vrai is None:
            raise Refus('%s : « %s » n’a pas d’entrée « %s » (entrées : %s)' % (ou, tid, ti, ', '.join(ins) or 'aucune'))
        if (tid, vrai) in pris:
            raise Refus('%s : l’entrée %s.%s est déjà reliée' % (ou, tid, vrai))
        pris.add((tid, vrai))
        liens.append((fid, fs, tid, vrai))

    sorties = []
    for k, src in (A.get('outputs') or {}).items():
        mp = propriete_materiau(k)
        fid, fs = bout(src)
        sorties.append((k, mp, fid, sortie(fid, fs, 'entrée du matériau %s' % k)))

    reglages = []
    s = A.get('settings') or {}
    if 'two_sided' in s:
        reglages.append(('two_sided', bool(s['two_sided'])))
    if 'blend_mode' in s:
        reglages.append(('blend_mode', enum_valeur(unreal.BlendMode, s['blend_mode'], ['BLEND_'])))
    if 'shading_model' in s:
        reglages.append(('shading_model', enum_valeur(unreal.MaterialShadingModel, s['shading_model'], ['MSM_'])))
    return plan, liens, sorties, reglages


def construire(m, plan, liens, sorties, reglages):
    expr = {}
    auto = not any(n.get('pos') for _, _, n in plan)
    for i, (nid, c, n) in enumerate(plan):
        x, y = (n.get('pos') or [-300 * (len(plan) - i), 0])[:2]
        e = mel.create_material_expression(m, c, int(x), int(y))
        if e is None:
            raise Exception('UEFN n’a pas créé le node « %s »' % nid)
        if c is unreal.MaterialExpressionComponentMask:
            # Posé dans un matériau, un masque a R et G cochés d'office : les canaux non donnés passent à faux.
            donnes = {norm(k) for k in (n.get('props') or {})}
            for canal in 'rgba':
                if canal not in donnes:
                    e.set_editor_property(canal, False)
        regler(e, n.get('props'), nid)
        if n.get('comment'):
            e.set_editor_property('desc', str(n['comment']))
        expr[nid] = e
    for fid, fs, tid, ti in liens:
        if not mel.connect_material_expressions(expr[fid], fs, expr[tid], ti):
            raise Exception('UEFN a refusé le lien %s.%s → %s.%s' % (fid, fs, tid, ti))
    for k, mp, fid, fs in sorties:
        if not mel.connect_material_property(expr[fid], fs, mp):
            raise Exception('UEFN a refusé de relier %s à l’entrée %s du matériau' % (fid, k))
    for p, v in reglages:
        m.set_editor_property(p, v)
    if auto:
        mel.layout_material_expressions(m)
    mel.recompile_material(m)
    fautes = mel.get_material_error_expressions(m)
    if fautes:
        noms = [k for k, e in expr.items() if any(e == f for f in fautes)] or [f.get_name() for f in fautes]
        raise Exception('le matériau ne compile pas : erreur sur %s (ouvrez-le dans UEFN pour lire le message)' % ', '.join(noms))
    if not eal.save_loaded_asset(m):
        raise Exception('UEFN n’a pas enregistré le matériau')
    return expr


def retirer(chemin):
    """Supprime un asset ; UEFN refuse tant que Python en tient une référence : on les lâche d'abord."""
    gc.collect()
    if eal.does_asset_exist(chemin):
        eal.delete_asset(chemin)
    return not eal.does_asset_exist(chemin)


def essai_neuf(nom, plan, liens, sorties, reglages):
    """Crée DOSSIER/nom et le construit ; en cas d'échec, l'asset est retiré. Rend le matériau."""
    chemin = DOSSIER + '/' + nom
    m = unreal.AssetToolsHelpers.get_asset_tools().create_asset(nom, DOSSIER, unreal.Material, unreal.MaterialFactoryNew())
    if m is None:
        raise Exception('UEFN n’a pas créé %s' % chemin)
    erreur = None
    try:
        construire(m, plan, liens, sorties, reglages)
    except Exception as x:
        erreur = str(x)
    if erreur is None:
        return m
    m = None
    if retirer(chemin):
        raise Echec(erreur + ' ; rien n’est resté dans le projet')
    raise Echec(erreur + ' ; %s est resté dans le projet, supprimez-le dans UEFN' % chemin)


def main():
    nom = str(A.get('name') or '')
    if not re.fullmatch(r'[A-Za-z0-9_]{1,64}', nom):
        raise Refus('nom de matériau invalide : lettres, chiffres et _ seulement (ex. M_Herbe)')
    plan, liens, sorties, reglages = verifier()
    chemin = DOSSIER + '/' + nom
    remplace = eal.does_asset_exist(chemin)
    if remplace:
        if not A.get('replace'):
            raise Refus('le matériau %s existe déjà : replace: true pour le reconstruire sur place, ou un autre nom' % chemin)
        m = eal.load_asset(chemin)
        if not isinstance(m, unreal.Material):
            raise Refus('%s existe et n’est pas un matériau' % chemin)
        # Le nouveau graphe est d'abord construit à part : une erreur ne laisse jamais le matériau à moitié refait.
        essai = nom[:52] + '_EssaiPOP'
        if eal.does_asset_exist(DOSSIER + '/' + essai):
            retirer(DOSSIER + '/' + essai)
        e = essai_neuf(essai, plan, liens, sorties, reglages)
        e = None
        if not retirer(DOSSIER + '/' + essai):
            raise Echec('essai %s/%s pas retiré, supprimez-le dans UEFN ; le matériau n’a pas été modifié' % (DOSSIER, essai))
        # Sur place : les instances et les meshes qui l'utilisent gardent leur lien.
        mel.delete_all_material_expressions(m)
        try:
            construire(m, plan, liens, sorties, reglages)
        except Exception as x:
            raise Echec('%s : reconstruction interrompue (%s) ; annulez cette action depuis le journal pour remettre la version d’avant' % (chemin, x))
    else:
        m = essai_neuf(nom, plan, liens, sorties, reglages)
    return {
        'path': chemin, 'replaced': remplace, 'nodes': len(plan), 'links': len(liens), 'outputs': [k for k, _, _, _ in sorties],
        'parameters': {
            'scalar': [str(x) for x in mel.get_scalar_parameter_names(m)],
            'vector': [str(x) for x in mel.get_vector_parameter_names(m)],
            'texture': [str(x) for x in mel.get_texture_parameter_names(m)],
        },
    }


try:
    print('MAT=' + json.dumps(main()))
except Refus as r:
    print('ECHEC=' + json.dumps('Rien n’a été créé ni modifié : ' + str(r)))
except Exception as x:
    print('ECHEC=' + json.dumps('Échec dans UEFN : ' + str(x)))
# Lâche les objets d'UEFN encore tenus : sinon l'annulation juste après ne peut pas supprimer le matériau.
gc.collect()
