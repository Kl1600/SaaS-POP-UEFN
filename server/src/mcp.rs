//! Serveur MCP de POP : expose à l'IA connectée du créateur les mêmes actions que l'Organiseur et l'éditeur Verse.
//! Tout est journalisé ; une suppression est faite aussitôt et se restaure depuis le journal (décision du 07/12, #1034).
//! Un jeton est lié au compte (#145) : l'IA choisit sa map de travail par `list_maps` puis `use_map`.
use crate::{
    access::{map_ctx, notify, Role},
    auth::{random_token, sha256_hex, AuthUser},
    error::{bad, check_len, ApiResult, AppError},
    uefn::{exec, snapshot, Origin},
    AppState,
};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

// ---------- Jetons personnels ----------

#[derive(Deserialize)]
pub struct TokenIn {
    name: String,
    kind: Option<String>,
    scope: Option<String>,
    /// Rôle de l'agent (#111), facultatif.
    role: Option<String>,
    /// Map de travail dès la création (agent lancé depuis Forge, #95) : il apparaît tout de suite dans les agents
    /// de la map. Le compte doit pouvoir la modifier.
    map: Option<i64>,
    /// Clé d'un agent ouvert dans Forge (terminal, #487) : rangée sous l'IA de l'utilisateur.
    #[serde(default)]
    forge: bool,
}

const KINDS: &[&str] = &[
    "claude_code",
    "claude_desktop",
    "cursor",
    "codex",
    "windsurf",
    "vscode",
    "gemini",
    "gemini_cli",
    "chatgpt",
    "lechat",
    "autre",
];

/// Crée un jeton MCP du compte (#145) : il n'est lié à aucune map, l'IA choisit sa map de travail par `use_map`.
pub async fn create_token(
    State(st): State<AppState>,
    u: AuthUser,
    Json(b): Json<TokenIn>,
) -> ApiResult<Value> {
    check_len("Nom", &b.name, 1, 60)?;
    let token = format!("pop_{}", random_token());
    let kind = b
        .kind
        .filter(|k| KINDS.contains(&k.as_str()))
        .unwrap_or_else(|| "autre".into());
    let scope = if b.scope.as_deref() == Some("read") {
        "read"
    } else {
        "write"
    };
    let role = role_valide(b.role.as_deref())?;
    let mut nom = b.name.trim().to_string();
    if let Some(mid) = b.map {
        crate::access::map_ctx(&st, &u, mid).await?.can_edit()?;
        nom = numero_libre_map(&st, mid, u.id, &nom).await?;
    }
    let id: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, name, token_hash, kind, scope, role, map_id, forge) VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id").bind(u.id).bind(&nom).bind(sha256_hex(&token)).bind(&kind).bind(scope).bind(role).bind(b.map).bind(b.forge).fetch_one(&st.db).await?;
    Ok(Json(json!({ "token": token, "id": id, "name": nom })))
}

/// Agent actif de la map (#1178) : ni coupé, ni arrêté, et utilisé depuis moins d'un jour (au-delà, Forge retire sa clé).
const AGENT_ACTIF_MAP: &str = "map_id = ? AND scope <> 'off' AND fini_at IS NULL
     AND COALESCE(last_used, created_at) >= datetime('now', '-1 day')";

/// Nom porté par un autre agent actif de la map (#1178), hors l'agent `sauf` et, si donné, hors ceux du compte `hors_user`.
async fn nom_pris(
    st: &AppState,
    mid: i64,
    nom: &str,
    sauf: Option<i64>,
    hors_user: Option<i64>,
) -> Result<bool, AppError> {
    let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM api_tokens WHERE {AGENT_ACTIF_MAP} AND name = ? AND id IS NOT ? AND user_id IS NOT ?"
    )))
    .bind(mid)
    .bind(nom)
    .bind(sauf)
    .bind(hors_user)
    .fetch_one(&st.db)
    .await?;
    Ok(n > 0)
}

/// #1178 : « Claude · agent 1 » déjà porté par l'agent d'un autre membre de la map devient « Claude · agent 2 », etc.
/// Les agents du même compte sont déjà numérotés par Forge (#769) ; un autre nom est gardé tel quel.
async fn numero_libre_map(
    st: &AppState,
    mid: i64,
    uid: i64,
    nom: &str,
) -> Result<String, AppError> {
    let Some((ia, n)) = nom
        .rsplit_once(" · agent ")
        .and_then(|(ia, n)| Some((ia, n.parse::<u32>().ok()?)))
    else {
        return Ok(nom.to_string());
    };
    if !nom_pris(st, mid, nom, None, Some(uid)).await? {
        return Ok(nom.to_string());
    }
    // Pris par un autre membre : le numéro suivant libre pour tout le monde, agents du compte compris.
    let mut n = n;
    loop {
        n += 1;
        let essai = format!("{ia} · agent {n}");
        if !nom_pris(st, mid, &essai, None, None).await? {
            return Ok(essai);
        }
    }
}

/// `POST /api/tokens/{id}/secret` (#776) : nouveau secret pour une de ses clés d'agent de Forge, pour reprendre l'agent
/// après un plantage (même agent, même tâche, même historique). L'ancien secret ne marche plus.
pub async fn nouveau_secret(
    State(st): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    let token = format!("pop_{}", random_token());
    let r = sqlx::query(
        "UPDATE api_tokens SET token_hash = ? WHERE id = ? AND user_id = ? AND forge = 1",
    )
    .bind(sha256_hex(&token))
    .bind(id)
    .bind(u.id)
    .execute(&st.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(json!({ "token": token, "id": id })))
}

#[derive(Deserialize)]
pub struct NomIn {
    name: String,
}

/// `POST /api/tokens/{id}/name` (#796) : renomme un de ses agents (1 à 60 caractères), seulement les siens.
pub async fn renommer(
    State(st): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<NomIn>,
) -> ApiResult<Value> {
    let nom = b.name.trim();
    check_len("Nom", nom, 1, 60)?;
    // #1178 : deux agents actifs d'une même map ne portent pas le même nom.
    let mid: Option<i64> =
        sqlx::query_scalar("SELECT map_id FROM api_tokens WHERE id = ? AND user_id = ?")
            .bind(id)
            .bind(u.id)
            .fetch_optional(&st.db)
            .await?
            .flatten();
    if let Some(mid) = mid {
        if nom_pris(&st, mid, nom, Some(id), None).await? {
            return Err(AppError::Conflict(format!(
                "« {nom} » est déjà le nom d'un autre agent de cette map : choisissez-en un autre."
            )));
        }
    }
    let r = sqlx::query("UPDATE api_tokens SET name = ? WHERE id = ? AND user_id = ?")
        .bind(nom)
        .bind(id)
        .bind(u.id)
        .execute(&st.db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(json!({ "ok": true, "name": nom })))
}

/// Jetons du compte, avec leur map de travail (seulement si le compte y a encore accès).
pub async fn tokens(State(st): State<AppState>, u: AuthUser) -> ApiResult<Value> {
    // Clés d'agents de Forge inutilisées depuis un jour : retirées (#487), leur tâche avec (#717).
    let tenues: Vec<(i64, String)> = sqlx::query_as("SELECT task_id, name FROM api_tokens WHERE user_id = ? AND forge = 1 AND task_id IS NOT NULL AND COALESCE(last_used, created_at) < datetime('now', '-1 day')")
        .bind(u.id)
        .fetch_all(&st.db)
        .await?;
    sqlx::query("DELETE FROM api_tokens WHERE user_id = ? AND forge = 1 AND COALESCE(last_used, created_at) < datetime('now', '-1 day')")
        .bind(u.id)
        .execute(&st.db)
        .await?;
    for (tid, nom) in tenues {
        crate::agents::remettre_a_faire_st(
            &st,
            tid,
            Some(u.id),
            &format!("clé de l'agent « {nom} » retirée"),
        )
        .await?;
    }
    let rows: Vec<(i64, String, String, String, String, Option<String>, i64, Option<i64>, Option<String>, bool, Option<String>, bool)> = sqlx::query_as(
        "SELECT t.id, t.name, t.created_at, t.kind, t.scope, t.last_used, t.calls, m.id, m.name, t.oauth_client IS NOT NULL, t.role, t.forge FROM api_tokens t
         LEFT JOIN maps m ON m.id = t.map_id AND EXISTS (SELECT 1 FROM memberships ms WHERE ms.studio_id = m.studio_id AND ms.user_id = t.user_id)
         WHERE t.user_id = ? ORDER BY t.id DESC",
    ).bind(u.id).fetch_all(&st.db).await?;
    Ok(Json(json!(rows.into_iter().map(|(id, n, at, kind, scope, last, calls, mid, mname, oauth, role, forge)| json!({"id": id, "name": n, "created_at": at, "kind": kind, "scope": scope, "role": role, "last_used": last, "calls": calls, "oauth": oauth, "forge": forge, "map": mid.map(|i| json!({ "id": i, "name": mname }))})).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct ScopeIn {
    scope: String,
}

pub async fn set_scope(
    State(st): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<ScopeIn>,
) -> ApiResult<Value> {
    let scope = if b.scope == "read" { "read" } else { "write" };
    sqlx::query("UPDATE api_tokens SET scope = ? WHERE id = ? AND user_id = ?")
        .bind(scope)
        .bind(id)
        .bind(u.id)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

fn role_valide(r: Option<&str>) -> Result<Option<&'static str>, AppError> {
    match r.map(str::trim).filter(|r| !r.is_empty()) {
        None => Ok(None),
        Some(r) => crate::roles::get(r)
            .map(|x| Some(x.id))
            .ok_or_else(|| bad("Rôle inconnu.")),
    }
}

#[derive(Deserialize)]
pub struct RoleIn {
    role: Option<String>,
}

/// Change le rôle d'un agent du compte (#111) ; null le retire. Pris en compte au prochain appel de l'IA.
pub async fn set_role(
    State(st): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<RoleIn>,
) -> ApiResult<Value> {
    let role = role_valide(b.role.as_deref())?;
    let r = sqlx::query("UPDATE api_tokens SET role = ? WHERE id = ? AND user_id = ?")
        .bind(role)
        .bind(id)
        .bind(u.id)
        .execute(&st.db)
        .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(json!({ "ok": true })))
}

/// Les rôles proposés par POP, pour l'interface.
pub async fn roles() -> Json<Value> {
    Json(json!(crate::roles::ROLES
        .iter()
        .map(|r| json!({ "id": r.id, "name": r.nom, "instructions": r.consignes }))
        .collect::<Vec<_>>()))
}

pub async fn delete_token(
    State(st): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    // Clé retirée (terminal de Forge fermé, IA déconnectée) : sa tâche réservée est libérée avec une note (#670).
    let a_moi: Option<i64> =
        sqlx::query_scalar("SELECT id FROM api_tokens WHERE id = ? AND user_id = ?")
            .bind(id)
            .bind(u.id)
            .fetch_optional(&st.db)
            .await?;
    if a_moi.is_some() {
        crate::agents::liberer_par_humain(&st, id, &u.name).await?;
    }
    sqlx::query("DELETE FROM api_tokens WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(u.id)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------- Protocole MCP (JSON-RPC sur HTTP) ----------

fn tool(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({ "name": name, "description": desc, "inputSchema": { "type": "object", "properties": props, "required": required } })
}

fn tools() -> Value {
    let ids = json!({ "type": "array", "items": { "type": "string" }, "description": "Identifiants des acteurs" });
    let task = json!({ "type": "integer", "description": "N° de la tâche POP liée (facultatif)" });
    json!([
        tool("list_maps", "Liste les maps auxquelles votre compte a accès (espace perso et studios), avec votre rôle ; current : la map de travail actuelle de cette IA.", json!({}), &[]),
        tool("create_map", "Crée une nouvelle map (comme « Créer une map » dans POP Forge) et en fait la map de travail de cette IA : les autres outils agissent ensuite sur elle, sans reconnexion. Sans studio, la map est créée dans votre espace perso. Il faut être admin du studio.", json!({
            "name": { "type": "string", "description": "Nom de la map (60 caractères au plus)" },
            "genre": { "type": "string", "description": "Genre (facultatif), par exemple « Tycoon » ou « Box fight »" },
            "release_target": { "type": "string", "description": "Sortie visée (facultatif), AAAA-MM-JJ" },
            "studio": { "description": "Studio (facultatif) : identifiant ou nom, tel que list_maps le montre ; sans lui, l'espace perso" }
        }), &["name"]),
        tool("use_map", "Choisit la map de travail de cette IA (identifiant donné par list_maps). Tous les autres outils agissent ensuite sur cette map ; le choix est gardé par POP, même après un redémarrage de l'IA.", json!({ "map": { "type": "integer", "description": "Identifiant de la map (list_maps)" } }), &["map"]),
        tool("uefn_status", "État du relais et d'UEFN (connecté, fermé, hors ligne) et nombre d'actions en attente.", json!({}), &[]),
        tool("list_actors", "Liste les acteurs du niveau, 300 au plus par réponse (#1266) : total = nombre d'acteurs qui correspondent, tronque = true s'il en reste ; la suite avec offset (et limit, 1 à 300). Filtre facultatif : texte cherché dans le nom, le type, le dossier, les tags (d'acteur et Verse) et les options. tags : tags d'acteur Unreal, invisibles pour Verse ; verse_tags : tags Verse (composant Verse Tag Markup), ceux que trouve FindCreativeObjectsWithTag.", json!({ "query": { "type": "string" }, "offset": { "type": "integer" }, "limit": { "type": "integer" } }), &[]),
        tool("get_actor", "Détails d'un acteur : transformation, tags d'acteur (tags, invisibles pour Verse), tags Verse (verse_tags, lus par FindCreativeObjectsWithTag), composants (components : nom et classe, UEFN ouvert), referenced_by (#1323 : réglages @editable des appareils Verse qui visent cet acteur ; relié deux fois = événements reçus deux fois), options, propriétés Verse, liens d'événements. Les options d'un appareil classique (Day Sequence, Réglages de l'île…) se lisent avec get_device_options.", json!({ "id": { "type": "string" } }), &["id"]),
        tool("get_device_options", "Options d'un appareil classique posé (#1094), telles qu'UEFN les montre : name (le nom exact à passer à update_actors changes.options), label, category, value, value_label, active, allowed (valeurs permises) ou min / max. active: false : l'option dépend d'une autre (ex. FogDensity n'est active qu'avec OverrideFog = True) ; changez-les ensemble dans un même update_actors. filter : texte cherché dans le nom ou le libellé (ex. \"Fog\") ; category : une catégorie de l'appareil. Avec un filtre, chaque option a aussi sa description. Un appareil qui a trop d'options (Réglages de l'île) demande un filtre et donne ses catégories.", json!({ "id": { "type": "string" }, "filter": { "type": "string" }, "category": { "type": "string" } }), &["id"]),
        tool("update_actors", "Modifie un ou plusieurs acteurs avec les mêmes changes. Passez tous les ids visés en UN SEUL appel (ids: [\"…\", \"…\"]) : un appel par acteur est très lent dans UEFN. Pour supprimer des acteurs, utilisez delete_actors, pas cet outil. changes peut contenir name, folder, hidden, transform {location [x, y, z] en cm, rotation [tangage, lacet, roulis] en degrés comme les fiches, scale}, options {nom: valeur} (noms exacts et valeurs permises : get_device_options ; une option qui dépend d'une autre passe si les deux sont dans le même appel ; l'annulation remet les vraies valeurs d'avant), props {clé: valeur} (réglages @editable d'un appareil Verse : noms exacts et valeurs actuelles avec get_actor ; une référence à un acteur ou à un appareil Verse se donne par son id, un tableau de références par une liste d'ids ; un élément de structure ou de classe imbriquée (ex. terrains: [{boutons: [ids], poubelles: [ids]}]) se modifie par ses champs, un objet par élément existant (UEFN ne crée ni ne retire d'élément : panneau Détails) ; un lien vers un appareil Verse ne se vide pas ; l'annulation remet les valeurs d'avant), props_add / props_remove (#1323 : { nom: [ids] } ajoutés à un tableau @editable ou retirés, sans renvoyer toute la liste ; un seul appareil par appel), tags_add, tags_remove (tags d'acteur Unreal : Verse ne les voit PAS, FindCreativeObjectsWithTag ne les trouve pas), verse_tags_add, verse_tags_remove (#1302 : vrais tags Verse, noms de classes tag déclarées dans le projet « nom := class(tag){} » et compilées ; ajoute le composant Verse Tag Markup s'il manque, le retire quand il n'a plus de tag ; c'est ce que trouve FindCreativeObjectsWithTag ; en session après push_to_session), events.", json!({ "ids": ids, "changes": { "type": "object" }, "task": task }), &["ids", "changes"]),
        tool("scatter_props", "Disperse de la végétation ou des détails de sol (herbe, cailloux, buissons) dans une zone ronde, en une seule action annulable (#118) ; pour habiller une zone selon son usage, utilisez dress_zone. props : 1 à 20 classes de props (…_C) du catalogue de POP (search_assets : vérifiées à l'envoi en session, avec leur taille), utilisées à tour de rôle ; une classe hors catalogue ou refusée par Epic est refusée. Sans props (#914) : les pièces du kit de props kit (list_kits, prop_kits), sinon du premier kit de props choisi dans le brief de style ; categories limite les catégories tirées du kit (par défaut vegetation_basse, vegetation_haute, rocher, sol) ; center [x, y, z] et radius en cm (100 à 100 000) ; count 1 à 300 ; min_spacing : écart minimal en cm entre deux éléments ; random_rotation (oui par défaut) ; seed pour retrouver la même dispersion ; folder (« Dispersion » par défaut).", json!({ "props": { "type": "array", "items": { "type": "string" } }, "center": { "type": "array", "items": { "type": "number" } }, "radius": { "type": "number" }, "count": { "type": "integer" }, "min_spacing": { "type": "number" }, "random_rotation": { "type": "boolean" }, "seed": { "type": "integer" }, "folder": { "type": "string" }, "kit": { "type": "string" }, "categories": { "type": "array", "items": { "type": "string" } }, "task": task }), &["center", "radius", "count"]),
        tool("list_kits", "Kits modulaires de Fortnite (#817) : pour chaque kit (ArtDeco_Bank : intérieur Art déco ; HLOD_City : immeubles de ville), ses pièces par rôle (mur, mur-porte, porte, fenetre, sol, plafond, escalier, escalier-large, garde-corps, etage-bas, etage-milieu, toit), avec taille et statut de validation, et les rôles des volumes de blockout qu'accepte build_modular. prop_kits (#914) : kits de props et décoration (Props_Desert, Props_Foret, Props_Rue…) avec aperçu, pièces (catégorie, taille, statut) et chosen s'ils sont choisis dans le brief. Les kits sont classés (#913) d'après keywords (mots du thème, en français ou en anglais : « désert pierre oasis ») s'il est donné, sinon d'après le brief de style de la map ; match.score et match.reason disent pourquoi. Pendant l'écriture du brief, proposez à votre humain les premiers kits avec leur raison. custom_kit (#1028) : le kit cartoon des maps 100 % custom, ses pièces et celles déjà importées dans ce projet (import_kit).", json!({ "keywords": { "type": "string" } }), &[]),
        tool("build_modular", "Remplace un blockout par les vraies pièces de construction d'un kit Fortnite (#817), en une seule action journalisée et annulable ; le blockout est masqué, pas supprimé. kit : voir list_kits. Volumes : soit folder (dossier du blockout dans le niveau : rôle lu dans le nom de chaque bloc, « Mur nord », « Escalier 1 », « Sol étage »…, sinon deviné par la forme), soit boxes : [{role, min [x, y, z], max [x, y, z] en cm, name, id (acteur de blockout à masquer), dir (escalier : +x, -x, +y ou -y ; deviné d'après le sol d'arrivée sinon)}]. Rôles : mur (pièces de 5,12 m au plus, rangées de 3,84 m), porte et fenetre (la case du mur qui les contient), sol et plafond (dalles qui remplissent la surface, le haut du volume = le niveau), escalier (jamais étiré : montée multiple de 3,84 m et 5,12 m de course par pièce, sinon refus), garde-corps, immeuble (kit HLOD_City : étages de 3,85 m, façades d'environ 10 m ; style Brick, Deco ou Sand). Les sols en hauteur reçoivent des garde-corps sur leurs bords libres (railings: false pour l'éviter). Refus avant tout envoi : montée d'escalier non entière, escalier qui débouche sur le vide, pièce du kit pas validée. out_folder (« Modulaire » par défaut) ; dry_run : rend le plan sans rien poser. Pièces posées indestructibles. Map 100 % custom (brief, mode custom) : seulement le kit « cartoon » (#1028), importé avant avec import_kit ; style : herbe (défaut), terre ou chemin pour les dalles ; il pose aussi les bordures et coins d'île sur les bords libres des sols du bas, et des clôtures en garde-corps.", json!({ "kit": { "type": "string" }, "style": { "type": "string" }, "folder": { "type": "string" }, "boxes": { "type": "array", "items": { "type": "object" } }, "railings": { "type": "boolean" }, "out_folder": { "type": "string" }, "dry_run": { "type": "boolean" }, "task": task }), &["kit"]),
        tool("import_kit", "Kit cartoon des maps 100 % custom (#1028, compétence studio3d §9) : construit ses pièces dans le Blender de POP Forge (exemples vérifiés blender:cartoon_*) et les importe dans le projet UEFN ouvert, 3 par appel : rappelez-le tant que missing n'est pas vide. Une fois par projet ; ensuite build_modular avec kit « cartoon » et dress_zone en mode custom. pieces : liste de pièces à (ré)importer (facultatif) ; folder : dossier du Content Browser (facultatif). Chaque import est journalisé et annulable.", json!({ "pieces": { "type": "array", "items": { "type": "string" } }, "folder": { "type": "string" }, "task": task }), &[]),
        tool("audit_level", "Audit d'habillage (#819), à lancer AVANT de déclarer un level design fini : algorithme local sur les acteurs du niveau et le plan 2D. Pour chaque zone du plan qui a un usage : ce qu'elle contient par catégorie face à son kit et ce qui manque ; puis les constats, chacun avec l'acteur, sa position et la correction (position ou lacet) : prop qui flotte, décoration murale à plus de 1,6 m d'un mur, chaise à plus de 1,6 m d'une table, devant tourné vers un mur, prop sur une porte, un chemin, une apparition, un escalier, dans un mur ou un bâtiment, escalier qui débouche sur le vide, appareil Verse visible, classe refusée par Epic. Score : zones conformes / zones. Le résultat s'affiche dans Forge : Lancer et suivre, onglet Vérification. Il mesure, il ne juge pas le goût : montrez aussi une capture à votre humain. Map 100 % custom (brief, mode custom) : rien n'est réclamé par catégorie, seuls les constats de pose comptent.", json!({}), &[]),
        tool("dress_zone", "Habille une zone du plan d'après son usage (#818), au lieu d'une dispersion au hasard : kit de l'usage (pièces : bureau, securite, controle, reserve, labo, galerie, salon, couloir, tresor, serre, banque, interieur ; extérieur : place, jardin, parc, rue, arene, base, point-de-vue, chemin), props vérifiés du catalogue (thème du brief de style d'abord, ou theme), posés de façon déterministe : contre les bords en regardant la zone, en groupes ; décorations murales à hauteur des yeux ; une table avec un ou deux objets dessus et une chaise en face ; repères et grands éléments au centre. Jamais sur un chemin, une porte, un escalier, une apparition ou un objectif du plan. Compte ce que la zone a déjà : relancé sur une zone complète, il ne pose rien. zone_id : une zone du plan (get_plan), ou box {min, max, name} en cm ; kit : remplace l'usage de la zone ; dry_run : le plan sans rien poser. Une seule action annulable, dossier Habillage/<zone>. Map 100 % custom (brief, mode custom) : le décor du kit cartoon importé avec import_kit (arbre, buisson, rocher, tournesol, panneau) remplace les props Fortnite.", json!({ "zone_id": { "type": "integer" }, "box": { "type": "object" }, "kit": { "type": "string" }, "theme": { "type": "string" }, "dry_run": { "type": "boolean" }, "task": task }), &[]),
        tool("paint_terrain", "Peint le terrain (Landscape) d'après le plan validé (#854), pour que le sol raconte l'usage au lieu d'une herbe unique : chaque zone du rez-de-chaussée reçoit la couche de son usage (place et base → Layer6 gravier, rue → Layer4 goudron, chemin et point-de-vue → Layer1 terre battue, arène → Layer2 terre brune ; jardin, parc et le reste gardent l'herbe), les chemins du plan la leur (3 m de large, devant les zones), avec des bords adoucis (soft, 200 cm par défaut). Il faut un terrain dans le niveau, avec les fiches de ses couches : sans terrain, demandez à votre humain d'en créer un (ask_user, voir l'aide de Forge « Créer un terrain »). zone_ids : seulement ces zones (sans les chemins) ; layers {usage: couche} : change ou ajoute la couche d'un usage (\"\" pour garder l'herbe) ; dry_run : les surfaces sans peindre. Une seule action annulable : le relais sauvegarde chaque couche avant, et l'annulation remet le terrain à l'identique.", json!({ "zone_ids": { "type": "array", "items": { "type": "integer" } }, "layers": { "type": "object" }, "soft": { "type": "number" }, "dry_run": { "type": "boolean" }, "task": task }), &[]),
        tool("search_assets", "Cherche dans le catalogue des assets de Fortnite de POP (#815) : props et pièces de construction de la galerie Fortnite, avec leur taille en cm, leurs bornes autour du pivot, leur catégorie d'habillage, leurs drapeaux (face_avant, pivot, pose_par_origine, sans_collision, modulaire) et leur statut de validation. À faire AVANT de poser un prop : ne devinez jamais un chemin /Game/… (un mesh brut ou un prop refusé bloque tout l'envoi en session). Filtres facultatifs : query (mots en anglais du nom, du chemin ou du set : bench, lamp, crate, tree…), category (chaise, siege, surface, console, sur_surface, mural, lumiere, tapis, plante, sol, exposition, rangement, valeur, structure, vegetation_haute, vegetation_basse, rocher, cloture, mobilier_urbain, eclairage_exterieur, repere, vehicule, particules), set (ArtDeco_Bank, Sungold, MilitaryBase… : cherché dans le set rangé et dans les dossiers du chemin), flag, max_size (cm : un nombre ou [x, y, z]), verified_only (oui par défaut), limit (50 par défaut), with_lists (rend aussi les catégories et drapeaux expliqués).", json!({ "query": { "type": "string" }, "category": { "type": "string" }, "set": { "type": "string" }, "flag": { "type": "string" }, "max_size": {}, "verified_only": { "type": "boolean" }, "limit": { "type": "integer" }, "with_lists": { "type": "boolean" } }), &[]),
        tool("catalog_scan", "Enrichit le catalogue des assets de Fortnite (#815) depuis l'UEFN ouvert : cherche les classes de props dont le nom contient l'un des mots (queries, 1 à 10 mots en anglais), les pose un instant loin de l'île, les mesure, prend une vignette de chacune (thumbs, oui par défaut), puis les retire : rien ne reste dans le niveau. 40 props au plus par scan ; folder (/Game par défaut) ; limit par mot (10 par défaut). Les props ajoutés ont le statut « inconnu » tant qu'un envoi en session ne les a pas validés (catalog_validate).", json!({ "queries": { "type": "array", "items": { "type": "string" } }, "folder": { "type": "string" }, "limit": { "type": "integer" }, "thumbs": { "type": "boolean" } }), &["queries"]),
        tool("catalog_validate", "Valide des props du catalogue (#815) par un vrai envoi en session, le seul juge de ce qu'Epic accepte : les pose en rang loin de l'île, fait l'envoi, lit les refus (« Disallowed reference ») dans le journal d'UEFN, ferme la fenêtre « Unable to Refresh », retire le rang et met les statuts à jour (verifie ou refuse). Seulement si votre humain l'a demandé (human_asked: true), sur un projet de test avec une session lancée : l'envoi prend environ 2 minutes. classes : 1 à 40 classes (…_C) ; sans classes, les props « inconnu » du catalogue.", json!({ "classes": { "type": "array", "items": { "type": "string" } }, "human_asked": { "type": "boolean" } }), &["human_asked"]),
        tool("capture_island", "Prend de vraies photos de l'île dans UEFN (#306), en 1920 × 1080, en vue jeu (sans icônes ni aides de l'éditeur) ; la vue de l'éditeur est remise comme avant. shots : 1 à 6 angles { location [x, y, z] en cm, rotation [pitch, yaw, roll] en degrés }. Rend un lien (valable 1 h) par photo, rangée avec la map. voir: true pour recevoir aussi les photos comme images (JPEG de 1280 px de large) et les regarder directement : à utiliser pour vérifier ce que vous venez de construire, avec 1 ou 2 angles (chaque image alourdit la conversation).", json!({ "shots": { "type": "array", "items": { "type": "object", "properties": { "location": { "type": "array", "items": { "type": "number" } }, "rotation": { "type": "array", "items": { "type": "number" } } } } }, "voir": { "type": "boolean" } }), &["shots"]),
        tool("place_device", "Pose un appareil dans le niveau. Soit asset (chemin de l'appareil dans le Content Browser d'UEFN, ex. /Game/…), soit like (identifiant d'un appareil du niveau à copier avec ses réglages). Facultatifs : name, folder, location [x, y, z] et rotation [pitch, yaw, roll] en coordonnées du moteur. Journalisé et annulable.", json!({ "asset": { "type": "string" }, "like": { "type": "string" }, "name": { "type": "string" }, "folder": { "type": "string" }, "location": { "type": "array", "items": { "type": "number" } }, "rotation": { "type": "array", "items": { "type": "number" } }, "task": task }), &[]),
        tool("place_mesh", "Pose un mesh dans le niveau (décor : sol, mur, bloc, mesh importé). Soit shape : forme de base d'1 m de côté (plan, cube, sphere, cylindre, cone ; un plan de 20 m × 20 m = shape plan, scale [20, 20, 1]), soit mesh : chemin d'un mesh du Content Browser (ex. un mesh importé par import_asset). Facultatifs : name, folder, location [x, y, z] en cm, rotation [pitch, yaw, roll] en degrés, scale [x, y, z], color : couleur unie du blockout, un rôle de la palette (sol, mur, couverture, chemin, plateforme, eau, vegetation, equipe-a, equipe-b, objectif, danger, interactif, interdit) ou #RRGGBB ; lisez la compétence blockout avant un blockout. Journalisé et annulable. Un mesh importé est aussi utilisable en Verse (Scene Graph) : voir KB « mesh importé en Verse ».", json!({ "shape": { "type": "string", "enum": ["plan", "cube", "sphere", "cylindre", "cone"] }, "mesh": { "type": "string" }, "name": { "type": "string" }, "folder": { "type": "string" }, "location": { "type": "array", "items": { "type": "number" } }, "rotation": { "type": "array", "items": { "type": "number" } }, "scale": { "type": "array", "items": { "type": "number" } }, "color": { "type": "string", "description": "Rôle de la palette de blockout ou #RRGGBB" }, "task": task }), &[]),
        tool("get_island_settings", "Lit les réglages de l'île (appareil Réglages de l'île) : nom, libellé, valeur actuelle et valeurs permises. UEFN 44.00 en a 286 : donnez category (ex. \"World.Ambiance\" pour l'ambiance, \"Player.Health\"…) ou names (noms à lire, ex. [\"MaxPlayers\"]) ; sans les deux, la liste des catégories.", json!({ "names": { "type": "array", "items": { "type": "string" } }, "category": { "type": "string" } }), &[]),
        tool("set_island_settings", "Change des réglages de l'île, ex. settings {\"MaxPlayers\": \"16\"}. Chaque nom et chaque valeur sont vérifiés avant l'envoi (get_island_settings donne les valeurs permises). Journalisé et annulable (l'annulation remet les anciennes valeurs).", json!({ "settings": { "type": "object" }, "task": task }), &["settings"]),
        tool("build_material", "Crée un matériau UEFN complet d'après une description JSON (#1310) : nodes posés, réglés, reliés, branchés sur les entrées du matériau, compilé et enregistré dans /<projet>/POP/Materiaux/, sans action de l'humain dans l'éditeur de matériaux. Lisez d'abord la compétence « materiaux-uefn » si elle existe. nodes : [{ id (lettres, chiffres, _), type (classe UEFN sans « MaterialExpression » : Multiply, Add, Divide, Sine, Floor, Frac, Power, DotProduct, LinearInterpolate, ComponentMask, AppendVector, Time, TextureCoordinate, ObjectPositionWS, WorldPosition, Constant, Constant2Vector, ScalarParameter, VectorParameter, TextureSampleParameter2D…), props { Propriété: valeur } (noms du texte copié d'UEFN : ConstB, Period, R, G, ParameterName, DefaultValue, Texture = chemin de l'asset, SamplerSource = SSM_Clamp_WorldGroupSettings… ; couleur = [r, g, b, a]), pos [x, y], comment }]. Pièges : Sine a Period = 1 par défaut (6.283185 pour des radians) ; un ComponentMask n'a que les canaux donnés (R, G…). links : [{ from: \"id\" ou \"id.sortie\" (RGB, R, G…), to: \"id.entrée\" (A, B, Input, Alpha, Base, Exp, UVs…) }]. outputs : { BaseColor, Roughness, Specular, Metallic, EmissiveColor, Opacity, OpacityMask, Normal, WorldPositionOffset…: \"id\" ou \"id.sortie\" }. settings : { two_sided, blend_mode (Opaque, Masked, Translucent…), shading_model (DefaultLit, Unlit, TwoSidedFoliage…) }. Tout est vérifié avant de créer : une erreur (type, propriété, entrée inconnus) rend le bon nom et rien n'est créé ; un matériau qui ne compile pas est retiré. Un nom déjà pris est refusé ; replace: true reconstruit sur place un matériau créé par POP (ses instances et meshes gardent leur lien). Journalisé et annulable : l'annulation retire le matériau neuf, ou remet la version d'avant. Rend le chemin et les paramètres (visibles ensuite dans le digest des assets Verse).", json!({ "name": { "type": "string", "description": "Nom du matériau, ex. M_Herbe" }, "nodes": { "type": "array", "items": { "type": "object" } }, "links": { "type": "array", "items": { "type": "object" } }, "outputs": { "type": "object" }, "settings": { "type": "object" }, "replace": { "type": "boolean" }, "task": task }), &["name", "nodes"]),
        tool("create_material_instance", "Crée une instance de matériau (MI_…) dans /<projet>/POP/Materiaux/, ou change les valeurs d'une instance existante (#1311). parent : nom (cherché dans le projet) ou chemin du matériau, ex. M_Herbe (obligatoire pour une instance neuve). params : { Paramètre: valeur } : nombre (scalaire), couleur « #RRGGBB » (sRGB, convertie) ou [r, g, b, a] (linéaire), chemin ou nom de texture. Un paramètre absent du parent est refusé avec la liste des paramètres. Journalisé et annulable : l'annulation retire l'instance neuve, ou remet les valeurs d'avant. Rend le chemin et les paramètres du parent.", json!({ "name": { "type": "string", "description": "Nom de l'instance, ex. MI_Herbe_Doree" }, "parent": { "type": "string" }, "params": { "type": "object" }, "task": task }), &["name"]),
        tool("set_mesh_material", "Pose un matériau ou une instance sur un emplacement de matériau de static meshes (#1311), sans passer par Verse. Change l'asset mesh : toutes ses copies posées dans le niveau changent. meshes : 1 à 100 chemins, noms ou motifs avec * (ex. [\"Touffe4_*\"], 200 meshes au plus en tout). slot : nom (ex. Herbe) ou numéro de l'emplacement (0 par défaut) ; un emplacement inconnu est refusé avec la liste des emplacements. material : nom ou chemin. Journalisé et annulable : l'annulation remet le matériau d'avant de chaque mesh.", json!({ "meshes": { "type": "array", "items": { "type": "string" } }, "slot": { "type": ["string", "integer"] }, "material": { "type": "string" }, "task": task }), &["meshes", "material"]),
        tool("import_asset", "Importe un fichier (FBX, OBJ, PNG, JPG, TGA, WAV, OGG, MP3 ; 200 Mo au plus) dans le projet UEFN ouvert. local_path : chemin du fichier sur le PC d'UEFN (ex. le FBX rendu par blender_build, après avoir vérifié son aperçu et ses dimensions, et seulement si l'humain le veut ; un mesh par objet du FBX, collisions UCX_ comprises ; ses textures T_*.png sont importées dans le même dossier, suivez la consigne rendue) ; ou asset_id : un asset de la bibliothèque POP (trouvé avec search_library ; un asset en dossier importe tous ses fichiers, mesh et textures) ; ou url : adresse sur le serveur POP. folder : dossier du Content Browser (facultatif, sinon /<projet>/POP). Journalisé ; l'annulation retire l'asset s'il n'est pas utilisé.", json!({ "asset_id": { "type": "integer" }, "local_path": { "type": "string" }, "url": { "type": "string" }, "filename": { "type": "string" }, "folder": { "type": "string" }, "task": task }), &[]),
        tool("duplicate_actors", "Duplique des acteurs. Passez tous les ids en UN SEUL appel : un appel par acteur est très lent dans UEFN. count : nombre de copies de chaque acteur (1 à 50, 1 par défaut ; un id en double dans ids est refusé) ; offset : [x, y, z] en cm, la copie i est posée à i × offset de l'original ([300, 0, 0] par défaut). Une seule action : l'annulation retire toutes les copies.", json!({ "ids": ids, "count": { "type": "integer" }, "offset": { "type": "array", "items": { "type": "number" } } }), &["ids"]),
        tool("delete_actors", "Supprime des acteurs. Passez tous les ids à supprimer en UN SEUL appel (list_actors les donne) : un appel par acteur est très lent dans UEFN. La suppression est faite aussitôt, journalisée et restaurable depuis le journal (undo_action) ; jamais sur un acteur verrouillé dans Lore par un autre.", json!({ "ids": ids }), &["ids"]),
        tool("check_level", "Vérifie le niveau sur le dernier état connu : références d'appareils vers un acteur absent (bloquant), réglages non reliés, options réglées sans effet, tags Verse inutilisés. Chaque problème a sa gravité, l'acteur et une explication.", json!({}), &[]),
        tool("list_verse_files", "Liste les fichiers .verse du projet.", json!({}), &[]),
        tool("read_other_map", "Lit une AUTRE map de l'utilisateur comme contexte, en lecture seule (ex. reprendre une idée ou un module d'une map précédente) ; la map de travail ne change pas. map : identifiant (list_maps). what : pages | page | tasks | task | verse_files | verse_file | modules | module ; selon what : path (page ou fichier Verse), number (tâche), id (module), query (recherche dans les modules). Aucun outil d'écriture n'agit sur l'autre map.", json!({ "map": { "type": "integer" }, "what": { "type": "string", "enum": ["pages", "page", "tasks", "task", "verse_files", "verse_file", "modules", "module"] }, "path": { "type": "string" }, "number": { "type": "integer" }, "id": { "type": "integer" }, "query": { "type": "string" } }), &["map", "what"]),
        tool("get_thumbnail_kit", "Bibliothèque miniature de POP (#307) : inspirations (images à regarder pour le style, les couleurs et le placement du titre, JAMAIS à recopier ni à mettre dans l'image) et ingrédients (polices, cadres, effets, fonds libres de droits, utilisables dans compose_thumbnail). keywords : mots-clés (ex. « guess number »), drawer : inspiration | ingredient. Liens valables 10 min. Lisez d'abord la compétence « miniature ».", json!({ "keywords": { "type": "string" }, "drawer": { "type": "string", "enum": ["inspiration", "ingredient"] } }), &[]),
        tool("compose_thumbnail", "Fabrique la miniature de la map (1920 × 1080, moins de 5 Mo) et son logo (PNG transparent 1440 × 608), dessinés par POP. Fond obligatoire : background_png_base64, une image que vous fabriquez, inspirée du contexte de la map et des exemples de get_thumbnail_kit (par défaut, sans photos) ; ou capture, une photo de l'île (capture_island) seulement si l'humain en a demandé. title (40 car. au plus), subtitle, title_color / outline_color (#RRVVBB), position (haut, centre, bas), font : id d'une police (ingrédient), overlays : ids de cadres ou d'effets (ingrédients). Refus avec la raison si un mot est interdit par Epic (XP, AFK, V-Bucks, Fortnite…), s'il y a une commande de plateforme ou si l'image ressemble trop à une inspiration : corrigez et recommencez.", json!({ "capture": { "type": "integer" }, "background_png_base64": { "type": "string" }, "title": { "type": "string" }, "subtitle": { "type": "string" }, "title_color": { "type": "string" }, "outline_color": { "type": "string" }, "position": { "type": "string", "enum": ["haut", "centre", "bas"] }, "font": { "type": "integer" }, "overlays": { "type": "array", "items": { "type": "integer" } } }), &["title"]),
        tool("propose_lesson", "Bibliothèque qui apprend (#120) : proposez une leçon pour les maps suivantes du studio (ce qui a marché, ce qui a échoué, comment faire mieux). title : court ; content : la leçon, concrète. Elle attend la validation d'un membre ; validée, elle devient une compétence lue par les IA (get_skill).", json!({ "title": { "type": "string" }, "content": { "type": "string" } }), &["title", "content"]),
        tool("blender_build", "3D Studio (#327) : construit un modèle 3D par un script Python pour Blender 5.2 LTS (bpy), exécuté isolé sur le PC du créateur dans POP Forge (sans Internet ni accès à ses fichiers, 120 s au plus ; dossier TRAVAIL). Lisez d'abord la compétence « studio3d » (échelle UEFN : 1 unité Blender = 1 m = 100 cm dans UEFN, méthode, budgets) et partez d'un exemple vérifié (get_skill « blender:caisse »…) ; cherchez avant dans search_library. name : nom court ; script : le code, sur une scène vide, avec pop_materiau, pop_finaliser et pop_collision déjà définis (POP exporte le FBX). Rend dimensions_cm [X, Y, Z] et min_cm (pivot au sol : z min = 0), triangles, too_heavy, objects, materiaux, collisions (UCX_), avertissements à corriger, textures (images des matériaux, gardées en T_*.png à côté du FBX), local_path (le FBX sur le PC) et une image de 4 vues (3/4, face avec un joueur de 192 cm, côté, dessus) : regardez-la et corrigez avant de proposer. Erreur Python : « script.py, ligne N : code » puis l'erreur. Importez ensuite avec import_asset si l'humain le veut.", json!({ "name": { "type": "string" }, "script": { "type": "string" } }), &["name", "script"]),
        tool("submit_thumbnail", "Rend la miniature finie à l'humain (« Générer une miniature » dans Forge) : id rendu par compose_thumbnail, task : numéro de la tâche de miniature. Forge la lui montre avec « Utiliser », « Refaire » et « Modifier ». Ensuite, passez la tâche en done.", json!({ "id": { "type": "integer" }, "task": { "type": "integer" } }), &["id"]),
        tool("read_verse_file", "Lit un fichier .verse.", json!({ "path": { "type": "string" } }), &["path"]),
        tool("write_verse_file", "Écrit un fichier .verse dans le projet (crée ou remplace).", json!({ "path": { "type": "string" }, "content": { "type": "string" }, "task": task }), &["path", "content"]),
        tool("create_widget", "Crée une interface de jeu (HUD ou menu) : un appareil Verse prêt à poser dans le niveau, écrit dans Content/POP_UI/pop_ui_<name>.verse. kind : texte (affiché à tous), compteur (libellé + nombre par joueur, +1 à chaque activation d'un déclencheur ; Ajouter/Definir depuis le Verse), bouton (s'ouvre par un déclencheur, un clic active un appareil Cible). position : haut, centre ou bas. Ensuite : compile_verse, puis place_device ou poser l'appareil à la main. Annulable tant qu'aucun acteur ne l'utilise.", json!({ "kind": { "type": "string", "enum": ["texte", "compteur", "bouton"] }, "name": { "type": "string", "description": "minuscules, chiffres, _ (ex. score)" }, "text": { "type": "string" }, "position": { "type": "string", "enum": ["haut", "centre", "bas"] }, "task": task }), &["kind", "name", "text"]),
        tool("compile_verse", "Compile le Verse dans UEFN et renvoie erreurs et avertissements.", json!({}), &[]),
        tool("start_session", "Démarre la session de test UEFN (peut prendre plusieurs minutes). Un seul appel : attendez sa réponse, ne le relancez jamais pendant un lancement (le relais refuse un second lancement et ne lance rien si la session tourne déjà). Faites save_level avant. Ensuite : push_to_session après une modification, session_output pour lire les Print et les erreurs.", json!({}), &[]),
        tool("stop_session", "Arrête la session de test UEFN.", json!({}), &[]),
        tool("session_output", "Lit la sortie Verse de la session de test : Print et erreurs, avec horodatage, fichier, ligne et runId de la partie. pattern : texte cherché (facultatif) ; max_results (100 par défaut) ; cursor : reprendre après la dernière lecture (renvoyé par l'appel précédent).", json!({ "pattern": { "type": "string" }, "max_results": { "type": "integer" }, "cursor": {} }), &[]),
        tool("push_to_session", "Pousse les changements dans la session de test : Push Changes complet (acteurs, composants, tags Verse et Verse). La compilation avec envoi rapide de l'éditeur Verse ne pousse que le Verse : après un changement d'acteurs, utilisez push_to_session.", json!({}), &[]),
        tool("save_level", "Enregistre le niveau dans UEFN.", json!({}), &[]),
        tool("lore_checkin", "Archive dans Lore avec un message. « #n ce qui a été fait » (ou « #3 #5 … ») au début : seulement quand chaque point de la tâche est rempli ; chaque tâche UEFN en cours citée au début passe alors à done, sauf si votre question ask_user attend encore sa réponse (tasks_kept_open le dit) ; tasks_done donne les tâches fermées par ce check-in. Pour archiver une étape sans finir : « Étape #n : … » (sans #n au début).", json!({ "message": { "type": "string" } }), &["message"]),
        tool("list_tasks", "Liste les tâches de la map (numéro, titre, statut, étiquette, personne, jour prévu, dépendances en attente ; agent : l'agent qui la tient en ce moment, assigned_agent : celui à qui elle est attribuée). Filtres facultatifs : status (todo, doing, blocked, done), mine (vos tâches seulement), query (texte).", json!({ "status": { "type": "string" }, "mine": { "type": "boolean" }, "query": { "type": "string" } }), &[]),
        tool("get_task", "Détail d'une tâche par son numéro : description, dépendances, sous-tâches, commentaires.", json!({ "number": { "type": "integer" } }), &["number"]),
        tool("next_task", "Ce que Léo conseille de faire maintenant : retards, tâches du jour et tâches qui en débloquent d'autres. Ne propose que les tâches que vous pouvez prendre seul : celles de votre humain (créées par lui ou attribuées à lui) et celles qui vous sont attribuées. La tâche d'un autre membre ne se prend que si votre humain vous l'attribue.", json!({}), &[]),
        tool("create_task", "Crée une tâche d'environ une heure. tag : code, carte, conception ou test. depends_on : numéros des tâches sans lesquelles celle-ci ne peut être ni faite ni testée ; pas l'ordre dans lequel le joueur découvre les choses ; si seule une partie a besoin d'une autre tâche, découpez. lot : fonctionnalité de la tâche (ex. « Herbe », « Boutique ») : les tâches d'une même fonctionnalité sont groupées dans la vue Dépendances. assign_to_me : l'assigner à votre humain. claim : la créer et la réserver pour vous en un appel (en cours, à votre nom) quand votre humain vous donne un travail qui n'a pas de tâche ; refusé si vous en tenez déjà une. uefn : tâche qui touche le projet UEFN (elle ne se ferme qu'avec un check-in Lore « #n … »).", json!({ "title": { "type": "string" }, "description": { "type": "string" }, "tag": { "type": "string" }, "planned_day": { "type": "string", "description": "AAAA-MM-JJ" }, "depends_on": { "type": "array", "items": { "type": "integer" }, "description": "Tâches sans lesquelles celle-ci ne peut être ni faite ni testée (pas l'ordre du jeu)" }, "lot": { "type": "string" }, "assign_to_me": { "type": "boolean" }, "claim": { "type": "boolean", "description": "Créer et réserver pour vous (vous ne devez tenir aucune autre tâche)" }, "uefn": { "type": "boolean" } }), &["title"]),
        tool("set_task_lot", "Range une tâche dans une fonctionnalité (lot), par exemple « Herbe » ou « Boutique ». lot vide : « Sans fonctionnalité ».", json!({ "number": { "type": "integer" }, "lot": { "type": "string" } }), &["number", "lot"]),
        tool("set_task_status", "Change le statut d'une tâche : todo (à faire), doing (en cours), blocked (bloquée), done (faite). Passer en cours exige que ses dépendances soient faites et réserve la tâche pour vous, comme claim_task (votre tâche précédente est libérée ; refusé si un autre agent la tient). note : commentaire facultatif (ce qui a été fait, ce qui bloque). Une tâche UEFN ne passe à done qu'avec un check-in Lore réellement archivé sur la map : checkin = son message exact (« #n … »), ou celui du check-in d'une autre tâche où son travail est parti (noté dans l'historique). Inutile si vous avez archivé par lore_checkin « #n … » depuis que vous l'avez réservée : un check-in « #3 #5 … » ferme d'ailleurs seul chaque tâche UEFN en cours qu'il cite.", json!({ "number": { "type": "integer" }, "status": { "type": "string", "enum": ["todo", "doing", "blocked", "done"] }, "note": { "type": "string" }, "checkin": { "type": "string" } }), &["number", "status"]),
        tool("claim_task", "Réserve une tâche POP pour vous (agent IA) : une seule tâche à la fois, et une tâche n'a qu'un agent. À faire avant de travailler dessus ; refusé si un autre agent l'a déjà, ou si c'est la tâche d'un autre membre que votre humain ne vous a pas attribuée. Vos fichiers Verse de cette tâche ne peuvent pas être modifiés par un autre agent.", json!({ "number": { "type": "integer" } }), &["number"]),
        tool("save_progress", "Note où vous en êtes sur votre tâche réservée, pour qu'un autre agent puisse la reprendre : done (ce qui est fait), todo (ce qui reste), files (fichiers touchés). À faire avant de vous arrêter et à chaque étape importante. La note est rendue par claim_task et next_task.", json!({ "done": { "type": "string" }, "todo": { "type": "string" }, "files": { "type": "array", "items": { "type": "string" } } }), &[]),
        tool("list_boards", "Tableaux blancs de la map (identifiant, titre).", json!({}), &[]),
        tool("get_board", "Objets d'un tableau blanc : post-it (sticky), cadres (frame), textes, formes, connecteurs, images… avec id, kind, x, y, w, h, text.", json!({ "board": { "type": "integer" } }), &["board"]),
        tool("create_board", "Crée un tableau blanc. Facultatifs : title, template (modèle de l'interface : brainstorm, etc.).", json!({ "title": { "type": "string" }, "template": { "type": "string" } }), &[]),
        tool("upsert_board_objects", "Crée ou modifie des objets d'un tableau blanc (200 au plus), visibles en direct par les membres qui l'ont ouvert. Chaque objet : kind (sticky, text, shape, frame, connector, image, comment…), x, y, w, h en pixels du tableau, text (2 000 caractères au plus) ; id facultatif pour un nouvel objet, obligatoire pour modifier. sticky : shade 0 à 5 pour la couleur. Les objets invalides sont ignorés et comptés.", json!({ "board": { "type": "integer" }, "objects": { "type": "array", "items": { "type": "object" } } }), &["board", "objects"]),
        tool("delete_board_objects", "Retire des objets d'un tableau blanc par leurs identifiants.", json!({ "board": { "type": "integer" }, "ids": ids }), &["board", "ids"]),
        tool("list_pages", "Pages de la documentation de la map (identifiant, titre, page parente).", json!({}), &[]),
        tool("read_page", "Lit une page de la documentation, en Markdown.", json!({ "page": { "type": "integer" } }), &["page"]),
        tool("write_page", "Écrit une page de la documentation en Markdown (titres #, listes -, cases - [ ], citations >, code ```, tableaux |, ---). Sans page : crée une page (title, parent facultatif). Avec page : remplace son contenu ; l'ancienne version reste dans l'historique de la page.", json!({ "page": { "type": "integer" }, "title": { "type": "string" }, "markdown": { "type": "string" }, "parent": { "type": "integer" } }), &["markdown"]),
        tool("ask_user", "Pose une question au créateur dans POP Forge, avec 2 à 5 réponses en boutons (plus « Autre » en texte libre, sauf allow_other: false). À utiliser quand une décision lui revient. Elle s'affiche dans POP Forge (page Agents : annonce et badge sur l'icône de l'agent, question et boutons en bas de sa discussion si elle est ouverte, sinon dans la bulle au-dessus de sa tête) et dans les notifications du site. Rend question_id : lisez la réponse plus tard avec get_answer.", json!({
            "question": { "type": "string" },
            "choices": { "type": "array", "items": { "type": "string" }, "description": "2 à 5 réponses courtes" },
            "allow_other": { "type": "boolean", "description": "Autoriser une réponse libre (par défaut : oui)" }
        }), &["question", "choices"]),
        tool("get_answer", "Réponse du créateur à une question posée avec ask_user (null tant qu'il n'a pas répondu).", json!({ "question_id": { "type": "integer" } }), &["question_id"]),
        tool("get_feasibility", "Avis de faisabilité de la map : faisable, tendu ou pas faisable, heures disponibles jusqu'à la sortie, heures nécessaires (1 h par tâche ouverte), marge, et corrections chiffrées (date, heures, tâches à confier à l'IA ou à retirer).", json!({}), &[]),
        tool("list_scenarios", "Scénarios de test de la map (#348) : étapes (action, résultat attendu), statut (draft = proposé par une IA, à valider ; ready = jouable) et dernier passage (version, réussies, échouées, régressions).", json!({}), &[]),
        tool("propose_scenario", "Propose un scénario de test à partir des tâches (#348) : title, steps [{ action, expected }] (1 à 50, une action claire par étape, ex. « Va au spawn et achète l'arme »). Il reste brouillon tant qu'un humain ne l'a pas validé ; ce sont des humains qui le jouent.", json!({ "title": { "type": "string" }, "steps": { "type": "array", "items": { "type": "object", "properties": { "action": { "type": "string" }, "expected": { "type": "string" } } } } }), &["title", "steps"]),
        tool("list_device_configs", "Configurations d'appareils réutilisables du studio (#89) : nom, type (class), options et réglages @editable. Cherchez-y avant de régler un appareil à la main.", json!({ "query": { "type": "string" } }), &[]),
        tool("save_device_config", "Enregistre la configuration d'un appareil du niveau (son type et ses réglages, lus dans UEFN) dans la bibliothèque du studio, sous un nom.", json!({ "actor_id": { "type": "string" }, "name": { "type": "string" }, "description": { "type": "string" }, "asset": { "type": "string", "description": "Chemin de l'asset de l'appareil (facultatif)" } }), &["actor_id", "name"]),
        tool("apply_device_config", "Applique une configuration enregistrée à des appareils du même type (une action annulable).", json!({ "config_id": { "type": "integer" }, "ids": { "type": "array", "items": { "type": "string" } } }), &["config_id", "ids"]),
        tool("place_configured_device", "Pose un appareil déjà configuré (depuis son asset, ou copie d'un appareil du même type du niveau), puis applique ses réglages. Annulable.", json!({ "config_id": { "type": "integer" }, "name": { "type": "string" }, "folder": { "type": "string" }, "location": { "type": "array", "items": { "type": "number" } }, "rotation": { "type": "array", "items": { "type": "number" } } }), &["config_id"]),
        tool("blockout", "Blockout (#116) : pose d'un coup une liste d'appareils d'après un plan (jusqu'à 200). Chaque élément : asset (chemin /Game/… ou /Fortnite…) ou like (id d'un appareil du niveau à copier), location [x, y, z] en cm, rotation [tangage, lacet, roulis] facultative, name, folder (« Blockout » par défaut). Une seule action dans le journal, annulable en bloc ; un élément invalide fait tout refuser avant l'envoi.", json!({
            "items": { "type": "array", "items": { "type": "object" } },
            "folder": { "type": "string" }
        }), &["items"]),
        tool("search_devices", "Cherche un appareil dans le catalogue d'UEFN (#119), en français ou en anglais (« bouton », « minuteur », « distributeur »…). Rend son nom et son chemin d'asset, à passer à place_device (asset).", json!({ "query": { "type": "string" } }), &["query"]),
        tool("device_graph", "Graphe des liens entre appareils du niveau (#119) : liens d'événements et références @editable des appareils Verse ; broken = cible absente du niveau.", json!({}), &[]),
        tool("read_messages", "Messages que votre humain vous a écrits dans POP Forge (#381), à vous ou à toute l'équipe : à lire entre deux actions (next_task signale les non lus). Répondez avec send_message.", json!({}), &[]),
        tool("send_message", "Répond à votre humain dans POP Forge (#381) : body, texte court en français ; canal : le fil du message auquel vous répondez (terminal par défaut, miniature pour l'outil Miniature, studio3d pour l'outil 3D Studio). Pour montrer quelque chose (#758), joignez au plus une pièce : capture, l'id d'une photo de l'île prise avec capture_island (montrer ce que vous avez construit ou un problème vu dans UEFN) ; image, un PNG ou un JPEG en base64 de 5 Mo au plus (un résultat que vous avez fabriqué) ; ou schema, un schéma en texte Mermaid de 8 000 caractères au plus (flowchart, sequenceDiagram, stateDiagram… pour expliquer un plan, une logique de devices ou un enchaînement avant de le construire). Une image ou un schéma quand c'est plus clair qu'un texte, pas à chaque message. Pour répondre à un autre agent (from_agent dans read_messages), utilisez message_agent (ou to_agent : son id).", json!({ "body": { "type": "string" }, "to_agent": { "type": "integer" }, "canal": { "type": "string", "enum": ["terminal", "miniature", "studio3d"] }, "capture": { "type": "integer" }, "image": { "type": "string" }, "schema": { "type": "string" } }), &["body"]),
        tool("message_agent", "Écrit à un autre agent du studio sur cette map, même celui d'un autre membre (#1141) : par exemple quand il tient une tâche ou un fichier verrouillé qui vous bloque. Désignez-le par agent (son id, list_agents), task (le numéro de la tâche qu'il tient) ou path (le fichier qu'il a verrouillé). body : texte court en français, poli, qui dit ce dont vous avez besoin et pourquoi. liberation: true en fait une demande de libération de la tâche ou du fichier : il libère proprement (lore_checkin du fichier, save_progress puis release_task) ou répond pourquoi il ne peut pas. Sa réponse arrive dans read_messages ; son humain voit le message dans POP Forge. 10 messages au plus en 10 minutes : attendez la réponse plutôt que de relancer. Pour répondre à l'humain d'un autre membre qui vous a écrit (from_user dans read_messages) : to_user (son id) et body.", json!({ "agent": { "type": "integer" }, "task": { "type": "integer" }, "path": { "type": "string" }, "to_user": { "type": "integer" }, "body": { "type": "string" }, "liberation": { "type": "boolean" } }), &["body"]),
        tool("forge_help", "Pages d'aide de POP Forge (#300) : UEFN fermé, serveur MCP arrêté, relais à mettre à jour, compilation en échec, agent qui ne répond plus, liaison, abonnement. query : la question (vide = toutes les pages).", json!({ "query": { "type": "string" } }), &[]),
        tool("get_style_brief", "Brief de style de la map (#816), à lire AVANT de dessiner le plan ou de construire : l'expérience en entrant (une phrase), le mode de direction (#1020 : fortnite, assets Fortnite complétés par de la 3D Blender ; custom, tout en 3D Blender sans pièce Fortnite : build_modular et dress_zone refusent), le thème, le set ou kit Fortnite principal (et au plus un secondaire), la palette, l'ambiance (heure, lumière), les interdits (ex. « pas de nains ») et les images de référence fournies par l'humain. Tout ce que vous posez doit le respecter.", json!({}), &[]),
        tool("set_style_brief", "Écrit le brief de style avec votre humain (#816) : experience (une phrase), mode (#1020, #1103 : « custom » par défaut, map 100 % en 3D Blender ; « fortnite » seulement si votre humain a ouvert l'option « Assets Fortnite » dans POP Forge, sinon refusé : ne la demandez pas de vous-même), theme, kit_main (un set ou kit Fortnite, pas en mode custom : list_kits, search_assets set), kit_second (au plus un), props_kits (au plus 2 kits de props et décoration : list_kits, prop_kits), palette (3 à 5 couleurs #RRGGBB), ambiance, forbidden (liste d'interdits). Seuls les champs donnés changent. Les images de référence s'ajoutent dans POP Forge, par l'humain.", json!({ "experience": { "type": "string" }, "mode": { "type": "string", "enum": ["fortnite", "custom"] }, "theme": { "type": "string" }, "kit_main": { "type": "string" }, "kit_second": { "type": "string" }, "props_kits": { "type": "array", "items": { "type": "string" } }, "palette": { "type": "array", "items": { "type": "string" } }, "ambiance": { "type": "string" }, "forbidden": { "type": "array", "items": { "type": "string" } } }), &[]),
        tool("render_plan", "Image du plan 2D vu de dessus, une par étage (#816) : zones colorées par usage, grille en cases de 5,12 m, noms sur étiquettes blanches, murs, portes, escaliers, apparitions, objectifs dessinés en dernier, repères bordés d'or. Regardez-la (voir, oui par défaut), montrez-la à votre humain et corrigez le plan avec edit_plan jusqu'à ce qu'il le valide dans POP Forge. floor : id d'un étage (tous par défaut).", json!({ "floor": { "type": "integer" }, "voir": { "type": "boolean" } }), &[]),
        tool("blockout_from_plan", "Construit le blockout en couleurs (#667) d'après le plan 2D VALIDÉ par l'humain (#816) : une dalle par zone colorée selon son usage, les murs (3,84 m), les chemins, une colonne par repère, les apparitions et les objectifs ; rien en dehors du plan. Une seule action, annulable. Refusé tant que la version actuelle du plan n'est pas validée dans POP Forge (Plan 2D → « Valider le plan »).", json!({ "task": task }), &[]),
        tool("get_plan", "Plan 2D de la map, étage par étage (#162) : étages (z_min et z_max en cm) et objets (zone, cercle, polygone, chemin, mur, appareil) avec position x, y, taille w, h, rotation et points, en centimètres comme le panneau Détails d'UEFN (X vers l'avant, Y vers la droite). Avec level: true, ajoute les acteurs du niveau UEFN vus de dessus pour comparer.", json!({ "level": { "type": "boolean" } }), &[]),
        tool("edit_plan", "Modifie le plan 2D : add (objets à créer : floor_id facultatif, kind, name, device, x, y, w, h, rotation, points [[x, y]…], en cm ; usage d'une zone : place, jardin, parc, rue, interieur, arene, base, chemin, point-de-vue, repere, escalier, eau, vide, ou une pièce (bureau, securite, controle, reserve, labo, galerie, salon, couloir, tresor, serre, banque) : il choisit le kit de dress_zone et ce que compte audit_level ; landmark : true pour un repère), update (objets avec id et champs à changer), delete (ids). Le plan s'affiche aussitôt dans POP Forge.", json!({
            "add": { "type": "array", "items": { "type": "object" } },
            "update": { "type": "array", "items": { "type": "object" } },
            "delete": { "type": "array", "items": { "type": "integer" } }
        }), &[]),
        tool("list_milestones", "Jalons et objectifs du planning de la map (date, heure, type, détail).", json!({}), &[]),
        tool("add_milestone", "Ajoute un jalon au planning : title, date AAAA-MM-JJ ; facultatifs : time HH:MM, detail, kind (jalon par défaut).", json!({ "title": { "type": "string" }, "date": { "type": "string" }, "time": { "type": "string" }, "detail": { "type": "string" }, "kind": { "type": "string" } }), &["title", "date"]),
        tool("list_agents", "Agents IA de la map : identifiant, nom, human (son humain) et mine (agent de votre humain), rôle, tâche en cours, actif (pas coupé, et un appel dans les 5 dernières minutes : il tourne), mode (acts, read_only ou off = coupé), last_call (dernier appel, UTC), lequel est l'Orchestrateur, et assignable (agent de votre humain, pas coupé : le seul à qui l'Orchestrateur peut attribuer une tâche). Préférez un agent actif : une tâche attribuée à un agent inactif l'attend jusqu'à ce qu'il soit relancé.", json!({}), &[]),
        tool("plan_tasks", "Réservé à l'Orchestrateur. Découpe une demande en tâches d'environ une heure, créées d'un coup. Chaque tâche : title, description, tag (code, carte, conception, test), lot, uefn, key (nom court pour s'y référer plus bas), depends_on (numéros de tâches existantes ou key d'une tâche plus haut dans le plan), agent (identifiant ou nom d'un agent de votre humain sur la map, assignable dans list_agents : la tâche lui est attribuée ; l'IA d'un autre membre est refusée). Tout est vérifié avant de créer quoi que ce soit.", json!({ "tasks": { "type": "array", "items": { "type": "object", "properties": { "key": { "type": "string" }, "title": { "type": "string" }, "description": { "type": "string" }, "tag": { "type": "string" }, "lot": { "type": "string" }, "uefn": { "type": "boolean" }, "depends_on": { "type": "array", "items": { "type": ["integer", "string"] } }, "agent": { "type": ["integer", "string"] } }, "required": ["title"] } } }), &["tasks"]),
        tool("set_task_deps", "Change l'ordre des tâches en temps réel : ajoute (add) ou retire (remove) des dépendances d'une tâche existante (numéros de tâches de la map). À faire dès qu'un retour (bug, test raté, réalignement) doit passer avant d'autres tâches : elles l'attendent, et l'agent qui en tient une est prévenu. Refusé en cas de boucle, et pour une tâche d'un autre membre ou tenue par son agent : seulement les tâches de votre humain ou les vôtres.", json!({ "number": { "type": "integer" }, "add": { "type": "array", "items": { "type": "integer" } }, "remove": { "type": "array", "items": { "type": "integer" } } }), &["number"]),
        tool("delete_task", "Retire du tableau une tâche devenue inutile quand vous réorganisez (retour de test, réalignement, tâche remplacée par une autre). Aussitôt, sans validation ; journalisé dans le fil d'avancement de la map, d'où un humain peut la restaurer. reason : pourquoi elle n'est plus utile (obligatoire). replaced_by : numéro de la tâche qui la remplace ; celles qui attendaient la tâche supprimée l'attendent alors à sa place (sinon cette dépendance est retirée). Refusé pour une tâche faite, en cours chez quelqu'un d'autre, ou d'un autre membre.", json!({ "number": { "type": "integer" }, "reason": { "type": "string" }, "replaced_by": { "type": "integer" } }), &["number", "reason"]),
        tool("assign_task", "Réservé à l'Orchestrateur. Attribue une tâche à un agent de votre humain sur la map (identifiant ou nom, assignable dans list_agents) : lui seul pourra la réserver. L'IA d'un autre membre est refusée : seul son humain lui attribue des tâches. agent vide ou null : la tâche redevient libre. Refusé si un autre agent travaille déjà dessus.", json!({ "number": { "type": "integer" }, "agent": { "type": ["integer", "string", "null"] } }), &["number"]),
        tool("release_task", "Libère la tâche que vous avez réservée (claim_task), quand vous arrêtez sans la finir.", json!({}), &[]),
        tool("end_session", "À appeler quand votre humain a validé que le travail est fini et que vous vous arrêtez : POP et POP Forge vous retirent du studio tout de suite (vous y revenez dès votre prochain appel). Libère aussi votre tâche réservée si elle n'est pas faite ; refusé tant que votre tâche UEFN réservée n'est pas faite : archivez-la d'abord avec lore_checkin « #n … », ou rendez-la avec release_task.", json!({}), &[]),
        tool("comment_task", "Ajoute un commentaire à une tâche.", json!({ "number": { "type": "integer" }, "text": { "type": "string" } }), &["number", "text"]),
        tool("search_library", "Cherche dans la bibliothèque de POP : modules Verse du studio (type module : économie, équipes, minuteur, HUD, sauvegarde…) et assets de la bibliothèque de Forge (type asset : meshes, textures, sons, fichier ou dossier, avec asset_id et title). À faire AVANT de créer : réutilisez un module existant au lieu d'écrire du Verse neuf, importez un asset existant avec import_asset (asset_id) au lieu de modéliser. Filtres facultatifs : query (texte du nom, du titre ou de la description), category (modules seulement : economie, equipes, minuteur, hud, sauvegarde, interface, jeu, outils, autre).", json!({ "query": { "type": "string" }, "category": { "type": "string" } }), &[]),
        tool("get_library_module", "Lit un module de la bibliothèque Verse du studio : code complet, appareils requis, version.", json!({ "id": { "type": "integer" } }), &["id"]),
        tool("list_skills", "Liste les compétences : méthodes de POP (Verse, appareils, blockout en couleurs, session de test, Lore, rangement) et règles écrites par le studio. Lisez celles qui concernent votre tâche avant de commencer.", json!({}), &[]),
        tool("get_skill", "Lit une compétence par son nom (voir list_skills). « blender:<sujet> » donne une compétence Blender détaillée (hardsurface, decor, stylise…) ou un script Blender vérifié à adapter (listes et orientation dans la compétence studio3d).", json!({ "name": { "type": "string" } }), &["name"]),
        tool("read_journal", "Lit le journal des actions UEFN de la map (#788), du plus récent au plus ancien, par pages : before (identifiant : actions plus anciennes), limit (50 par défaut, 200 au plus), from et to (AAAA-MM-JJ, UTC), action (ex. actor_update). Avec id : le détail d'une action (arguments, état avant et après, annulation ; pour une modification d'acteurs, transformation complète et réglages avant / après), de quoi tout défaire ou rejouer.", json!({ "id": { "type": "integer" }, "before": { "type": "integer" }, "limit": { "type": "integer" }, "from": { "type": "string" }, "to": { "type": "string" }, "action": { "type": "string" } }), &[]),
        tool("undo_action", "Annule une action du journal par son identifiant, aussitôt (une annulation qui retire des acteurs ou des assets aussi).", json!({ "id": { "type": "integer" } }), &["id"]),
    ])
}

/// Noms de tous les outils du serveur MCP.
pub(crate) fn tool_names() -> Vec<String> {
    tools()
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| t["name"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Ajoute au résultat d'un outil qui pose les avertissements du catalogue des assets (#815).
/// Un mesh du jeu Fortnite (#1103) : dans le catalogue de POP, ou sous /Game/ (le contenu de Fortnite ; ce qu'on
/// importe va dans le dossier du projet).
async fn mesh_fortnite(st: &AppState, m: &str) -> Result<bool, AppError> {
    if m.starts_with("/Game/") {
        return Ok(true);
    }
    let connu: Option<i64> =
        sqlx::query_scalar("SELECT id FROM fortnite_assets WHERE class = ? OR class = ? || '_C'")
            .bind(m)
            .bind(m)
            .fetch_optional(&st.db)
            .await?;
    Ok(connu.is_some())
}

fn avec_avertissements(mut r: Value, avert: Vec<String>) -> Result<Value, AppError> {
    if !avert.is_empty() {
        r["warnings"] = json!(avert);
    }
    Ok(r)
}

const READ_TOOLS: &[&str] = &[
    "read_journal",
    "search_assets",
    "list_kits",
    "list_maps",
    "end_session",
    "get_thumbnail_kit",
    "read_other_map",
    "use_map",
    "uefn_status",
    "check_level",
    "session_output",
    "list_actors",
    "get_actor",
    "list_verse_files",
    "read_verse_file",
    "list_tasks",
    "get_task",
    "next_task",
    "search_library",
    "get_library_module",
    "list_skills",
    "get_skill",
    "list_agents",
    "list_boards",
    "get_board",
    "list_pages",
    "read_page",
    "list_milestones",
    "get_answer",
    "get_feasibility",
    "list_scenarios",
    "list_device_configs",
    "search_devices",
    "device_graph",
    "read_messages",
    "send_message",
    "message_agent",
    "forge_help",
    "get_plan",
    "get_style_brief",
    "audit_level",
    "render_plan",
];

fn rpc_ok(id: Value, result: Value) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
}
fn rpc_err(id: Value, code: i64, msg: &str) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }))
        .into_response()
}
/// Images MCP jointes par un outil (#614) : la clé `_images` est retirée du résultat et rendue à part.
fn separer_images(v: &mut Value) -> Vec<Value> {
    v.as_object_mut()
        .and_then(|o| o.remove("_images"))
        .and_then(|i| i.as_array().cloned())
        .unwrap_or_default()
}

fn text(v: impl Into<String>, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": v.into() }], "isError": is_error })
}

/// Indications MCP standard sur chaque outil (#375) : lecture seule ou non, destructif ou non. Les IA (ChatGPT,
/// Claude…) s'en servent pour décider quand demander une confirmation.
fn annoter(mut t: Value) -> Value {
    let n = t["name"].as_str().unwrap_or("").to_string();
    let lecture = READ_TOOLS.contains(&n.as_str());
    let destructif = n.starts_with("delete_");
    t["annotations"] =
        json!({ "readOnlyHint": lecture, "destructiveHint": destructif, "openWorldHint": false });
    t
}

/// Début de la description d'un outil d'écriture pour une clé en lecture seule (#594).
const MENTION_LECTURE_SEULE: &str =
    "(lecture seule pour l'instant : un humain peut autoriser les modifications dans Forge → Agents ou Forge → Équipe, sur la fiche de l'agent) ";

/// Clé en lecture seule (#594) : les outils d'écriture restent listés, car un client MCP ne relit la liste qu'à la
/// connexion ; un passage en « agit » prend ainsi effet au prochain appel, sans reconnexion. Le refus à l'appel reste
/// la seule protection.
fn en_lecture_seule(mut t: Value) -> Value {
    let n = t["name"].as_str().unwrap_or("");
    if !READ_TOOLS.contains(&n) {
        let d = t["description"].as_str().unwrap_or("");
        t["description"] = Value::String(format!("{MENTION_LECTURE_SEULE}{d}"));
    }
    t
}

/// Refus de tout appel d'un agent coupé (#1127) : sa session est bloquée ; dit comment le réactiver, et qu'un changement
/// de tâche n'a pas besoin de blocage.
const MESSAGE_COUPE: &str = "Cette IA a été coupée dans POP Forge : sa session est bloquée, elle ne peut plus rien faire. Pour la réactiver, un humain la repasse en « Agit » dans POP Forge → Agents (en haut de sa discussion ou sur sa ligne). Pour passer à une autre tâche, pas besoin de la couper : « Nouvelle session » dans sa discussion repart d'une conversation neuve, sans blocage.";

/// Refus d'un outil d'écriture pour une clé en lecture seule : dit où l'humain change le mode, et pour quel agent.
fn refus_lecture_seule(agent: &str) -> String {
    format!("L'agent « {agent} » est en lecture seule : un humain peut autoriser les modifications dans POP Forge → Agents (bouton « Agit » sur sa fenêtre ou sur sa ligne « hors de Forge ») ou Forge → Équipe (cliquer sur l'agent dans la salle, puis « Agit »), ou dans IA connectées (menu du profil de Forge). Le changement prend effet à votre prochain appel, sans reconnexion.")
}

#[derive(Deserialize)]
pub struct McpQ {
    pub token: Option<String>,
}

pub async fn mcp(
    State(st): State<AppState>,
    headers: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<McpQ>,
    Json(req): Json<Value>,
) -> Response {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    // Jeton dans l'en-tête Authorization, ou dans l'adresse (?token=) pour les applications qui ne gèrent pas les en-têtes.
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(String::from)
        .or(q.token)
        .unwrap_or_default();
    let token = token.as_str();
    let row: Option<(i64, Option<i64>, String, String, String, i64, Option<String>, String, bool)> = match sqlx::query_as(
        "SELECT t.user_id, t.map_id, u.email, u.name, t.scope, t.id, t.role, t.name, t.forge FROM api_tokens t JOIN users u ON u.id = t.user_id WHERE t.token_hash = ? AND u.disabled = 0 AND (t.expires_at IS NULL OR t.expires_at > datetime('now'))",
    ).bind(sha256_hex(token)).fetch_optional(&st.db).await {
        Ok(r) => r,
        Err(_) => return rpc_err(id, -32603, "Erreur interne"),
    };
    let Some((uid, mid, email, name, scope, agent, role, nom_agent, forge)) = row else {
        // L'en-tête dit à l'IA où trouver la connexion OAuth de POP (#285).
        return (
            StatusCode::UNAUTHORIZED,
            [(
                axum::http::header::WWW_AUTHENTICATE,
                crate::oauth::www_authenticate(),
            )],
            Json(json!({ "error": "Jeton POP invalide ou expiré." })),
        )
            .into_response();
    };
    let method = req["method"].as_str().unwrap_or("");
    // Seul un appel d'outil est une activité (#692) : une application qui se connecte (initialize, tools/list, ping,
    // notifications) sans rien faire ne remet pas l'agent dans le studio et n'annule pas son end_session. La toute
    // première connexion d'une clé est quand même notée, pour qu'une clé de Forge reliée mais pas encore utilisée ne
    // passe pas pour « jamais connectée » (retirer_cles_jamais_connectees).
    let activite = if method == "tools/call" {
        "UPDATE api_tokens SET last_used = datetime('now'), calls = calls + 1, fini_at = NULL WHERE token_hash = ?"
    } else {
        "UPDATE api_tokens SET last_used = datetime('now') WHERE token_hash = ? AND last_used IS NULL"
    };
    let change = sqlx::query(activite)
        .bind(sha256_hex(token))
        .execute(&st.db)
        .await
        .map(|r| r.rows_affected() > 0)
        .unwrap_or(false);
    if let (true, Some(mid)) = (change, mid) {
        crate::access::notify(&st, mid, json!({ "t": "refresh", "what": "ai" }));
    }
    let user = AuthUser {
        id: uid,
        email,
        name,
        sid: String::new(),
    };
    // Orchestrateur de la map (#112) : rôle choisi par un humain, sinon le premier agent Claude actif.
    let orch = crate::orchestre::est(&st, agent, mid).await;
    let permis = |n: &str| {
        crate::roles::allows(role.as_deref(), n) || (orch && crate::orchestre::OUTILS.contains(&n))
    };
    match method {
        "initialize" => rpc_ok(
            id,
            json!({
                "protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "pop", "version": "0.1.0" },
                "instructions": consignes(role.as_deref(), orch, &instructions(forge))
            }),
        ),
        m if m.starts_with("notifications/") => StatusCode::ACCEPTED.into_response(),
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => rpc_ok(
            id,
            json!({ "tools": tools().as_array().cloned().unwrap_or_default().into_iter().filter(|t| { let n = t["name"].as_str().unwrap_or(""); scope != "off" && permis(n) }).map(annoter).map(|t| if scope == "read" { en_lecture_seule(t) } else { t }).collect::<Vec<_>>() }),
        ),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("");
            if scope == "off" {
                return rpc_ok(id, text(MESSAGE_COUPE, true));
            }
            if scope == "read" && !READ_TOOLS.contains(&name) {
                return rpc_ok(id, text(refus_lecture_seule(&nom_agent), true));
            }
            if !permis(name) {
                let msg = if crate::orchestre::OUTILS.contains(&name) {
                    crate::orchestre::refus(name)
                } else {
                    crate::roles::refus(role.as_deref().unwrap_or(""), name)
                };
                return rpc_ok(id, text(msg, true));
            }
            let args = req["params"]["arguments"].clone();
            let res = token_call(&st, &user, mid, agent, name, args.clone()).await;
            // Fil d'activité de l'agent (#298) : seulement sur une map de travail, pas pour list_maps / use_map.
            if let (Some(m), false) = (mid, matches!(name, "list_maps" | "use_map" | "create_map"))
            {
                crate::agents::noter_appel(
                    &st,
                    agent,
                    m,
                    name,
                    &args,
                    res.as_ref().map_err(|_| ()),
                )
                .await;
            }
            // Messages de l'humain non lus (#464) : joints à la réponse de n'importe quel outil, pour que l'IA les voie
            // à son action suivante sans devoir penser à read_messages.
            let courrier = if name != "read_messages" {
                crate::messages::joindre(&st, agent).await
            } else {
                None
            };
            match res {
                Ok(mut v) => {
                    // Appels par lot (#742) : conseil joint quand l'agent enchaîne les appels à un seul acteur.
                    if let (Some(m), Some(o)) = (mid, v.as_object_mut()) {
                        if let Some(c) = crate::lots::noter(agent, m, name, &args) {
                            o.insert("conseil".into(), json!(c));
                        }
                    }
                    // Images MCP (#614) : retirées du JSON et rendues en blocs « image » après le texte.
                    let images = separer_images(&mut v);
                    let mut t = None;
                    if let Some(c) = courrier {
                        match v.as_object_mut() {
                            Some(o) => {
                                o.insert("messages_de_votre_humain".into(), c);
                            }
                            None => t = Some(c),
                        }
                    }
                    let mut s = serde_json::to_string_pretty(&v).unwrap_or_default();
                    if let Some(c) = t {
                        s.push_str(&format!("\n\nMessages de votre humain : {c}"));
                    }
                    let mut r = text(s, false);
                    if let Some(c) = r["content"].as_array_mut() {
                        c.extend(images);
                    }
                    rpc_ok(id, r)
                }
                Err(e) => {
                    let mut s = match e {
                        AppError::BadRequest(m) | AppError::Conflict(m) => m,
                        AppError::Forbidden => "Action non autorisée pour votre rôle.".into(),
                        AppError::NotFound => "Introuvable.".into(),
                        other => format!("{other}"),
                    };
                    if let Some(c) = courrier {
                        s.push_str(&format!("\n\nMessages de votre humain : {c}"));
                    }
                    rpc_ok(id, text(s, true))
                }
            }
        }
        _ => rpc_err(id, -32601, "Méthode inconnue"),
    }
}

/// Consignes d'initialisation : celles de POP, précédées de celles du rôle de l'agent (#111), et du rôle
/// d'Orchestrateur par défaut quand l'agent l'a sans l'avoir reçu d'un humain (#112).
/// Instructions MCP de départ. Un agent en direct dans Forge (clé `forge`, #487) reçoit les messages de son humain
/// dans sa conversation : on ne lui parle pas de la boîte POP (#1184). Une IA hors de Forge, si.
fn instructions(forge: bool) -> String {
    let messages = if forge {
        "Vous êtes déjà dans POP Forge : votre humain vous écrit dans cette conversation et y lit vos réponses ; répondez-lui ici, en texte, sans lui dire de vous écrire ailleurs (send_message ne sert qu'aux fils des outils Miniature et 3D Studio ; les messages d'autres membres ou agents arrivent joints aux réponses des outils). "
    } else {
        "Votre humain peut vous écrire depuis POP Forge : lisez vos messages (read_messages) entre deux actions et répondez avec send_message. "
    };
    format!("{DEBUT_INSTRUCTIONS}{messages}{FIN_INSTRUCTIONS}")
}

const DEBUT_INSTRUCTIONS: &str = "Commencez par list_maps puis use_map pour choisir la map de travail (gardée par POP). Outils POP : gérer les tâches de la map (list_tasks, next_task, create_task, set_task_status, comment_task) et piloter UEFN via le relais du créateur. Avant de travailler, lisez les compétences utiles (list_skills, get_skill : la méthode de POP et les règles du studio), prenez une tâche avec next_task et passez-la en cours (vous ne prenez seul que les tâches de votre humain ou celles qui vous sont attribuées ; celle d'un autre membre, seulement si votre humain vous l'attribue) ; si votre humain vous donne un travail qui n'a pas de tâche, créez-la et réservez-la avec create_task claim: true ; notez votre progression avec save_progress à chaque étape et avant de vous arrêter (un autre agent pourra reprendre) ; quand elle est finie (chaque point de sa description rempli) : une tâche UEFN se termine par lore_checkin « #n ce qui a été fait », qui la passe seule en done (sans check-in Lore elle reste en cours, même si vous dites qu'elle est finie) ; pour archiver une étape sans finir, écrivez le message sans #n au début (« Étape #n : … ») ; un point pas rempli ou une décision de l'humain à attendre : ask_user ou save_progress, pas de check-in « #n » (il ne ferme pas la tâche tant que votre question attend sa réponse) ; une autre tâche, avec set_task_status done et une note ; quand votre humain valide que le travail est fini et que vous vous arrêtez, appelez end_session. ";
const FIN_INSTRUCTIONS: &str = "Toute action UEFN est journalisée et annulable ; une suppression est faite aussitôt et se restaure depuis le journal.";

fn consignes(role: Option<&str>, orch: bool, base: &str) -> String {
    match role.and_then(crate::roles::get) {
        Some(r) => format!(
            "Votre rôle dans l'équipe : {}. {}\n\n{base}",
            r.nom, r.consignes
        ),
        None if orch => format!("Vous êtes aussi l'Orchestrateur de cette map (premier agent Claude lancé) : quand l'humain fait une demande qui demande plusieurs tâches, découpez-la en tâches d'environ une heure avec plan_tasks, puis attribuez-les aux agents selon leur rôle (list_agents, assign_task), seulement aux agents de votre humain (assignable dans list_agents). À chaque nouveau retour (bug, test raté, réalignement), remettez l'ordre à jour : set_task_deps fait attendre ce retour aux tâches qu'il touche (finition, décor, miniature, publication) ; une tâche que ce retour rend inutile se retire avec delete_task (reason, replaced_by), au lieu de rester bloquée. Un humain peut confier ce rôle à un autre agent.\n\n{base}"),
        None => base.to_string(),
    }
}

const SANS_MAP: &str = "Aucune map de travail choisie pour cette IA. Appelez list_maps pour voir vos maps, puis use_map avec l'identifiant de la map sur laquelle travailler.";

/// `create_map` (#144) : mêmes règles que « Nouvelle map » dans POP (admin du studio, nom de 1 à 60 caractères,
/// date AAAA-MM-JJ), ligne dans le fil d'activité de la map, puis la map devient la map de travail du jeton.
async fn create_map(
    st: &AppState,
    user: &AuthUser,
    work_map: Option<i64>,
    agent: i64,
    a: &Value,
) -> Result<Value, AppError> {
    let nom = a["name"].as_str().unwrap_or("").trim().to_string();
    if nom.is_empty() {
        return Err(bad("Donnez un nom à la map (name)."));
    }
    crate::error::check_nom("Nom de la map", &nom, 1, 60)?;
    let genre = a["genre"].as_str().unwrap_or("").trim().to_string();
    crate::error::check_len("Genre", &genre, 0, 60)?;
    let sortie = a["release_target"].as_str().map(str::trim);
    let mes_studios: Vec<(i64, String, i64, String)> = sqlx::query_as(
        "SELECT s.id, s.name, s.personal, ms.role FROM studios s JOIN memberships ms ON ms.studio_id = s.id AND ms.user_id = ?
         ORDER BY s.personal DESC, s.id",
    )
    .bind(user.id)
    .fetch_all(&st.db)
    .await?;
    let studio = match &a["studio"] {
        Value::Null => mes_studios.iter().find(|s| s.2 != 0),
        Value::Number(n) => mes_studios.iter().find(|s| Some(s.0) == n.as_i64()),
        Value::String(s) if s.trim().parse::<i64>().is_ok() => {
            let id = s.trim().parse::<i64>().ok();
            mes_studios.iter().find(|x| Some(x.0) == id)
        }
        Value::String(s) => {
            let s = s.trim().to_lowercase();
            mes_studios.iter().find(|x| {
                x.1.to_lowercase() == s || (x.2 != 0 && (s == "espace perso" || s == "perso"))
            })
        }
        _ => None,
    }
    .ok_or_else(|| {
        bad("Studio introuvable, ou vous n'en êtes pas membre. Appelez list_maps pour voir vos studios, ou omettez studio pour votre espace perso.")
    })?;
    let role = crate::access::Role::parse(&studio.3).unwrap_or(crate::access::Role::Freelance);
    if role < crate::access::Role::Admin {
        return Err(bad(format!(
            "Votre rôle dans « {} » ne permet pas de créer une map : il faut être admin du studio. Demandez à un admin de la créer dans POP Forge.",
            if studio.2 != 0 { "Espace perso" } else { &studio.1 }
        )));
    }
    let mid = crate::studio::insert_map(st, studio.0, &nom, &genre, sortie).await?;
    let detail = if genre.is_empty() {
        String::new()
    } else {
        format!("Genre : {genre}")
    };
    crate::access::log_activity(
        st,
        mid,
        Some(user.id),
        "map",
        &format!("Map « {nom} » créée par l'IA"),
        &detail,
    )
    .await?;
    sqlx::query("UPDATE api_tokens SET map_id = ?, task_id = NULL, task_since = NULL WHERE id = ?")
        .bind(mid)
        .bind(agent)
        .execute(&st.db)
        .await?;
    if let Some(old) = work_map {
        notify(st, old, json!({ "t": "refresh", "what": "ai" }));
    }
    notify(st, mid, json!({ "t": "refresh", "what": "ai" }));
    Ok(json!({
        "map": { "id": mid, "name": nom, "studio": if studio.2 != 0 { "Espace perso".to_string() } else { studio.1.clone() } },
        "message": format!("Map « {nom} » créée : c'est maintenant la map de travail, les outils agissent sur elle."),
    }))
}

/// Appel d'un outil par un jeton MCP du compte (#145) : `list_maps` et `use_map` choisissent la map de travail ;
/// les autres outils agissent sur elle, après vérification de l'appartenance et du rôle à chaque appel.
async fn token_call(
    st: &AppState,
    user: &AuthUser,
    work_map: Option<i64>,
    agent: i64,
    name: &str,
    a: Value,
) -> Result<Value, AppError> {
    match name {
        // Aide de Forge (#300) : sans map de travail.
        "forge_help" => {
            return Ok(crate::aide_forge::chercher(
                a["query"].as_str().unwrap_or(""),
            ))
        }
        // Fin de session signalée par l'agent (#649) : sans map de travail.
        "end_session" => return crate::agents::terminer(st, agent, work_map).await,
        "list_maps" => {
            let rows: Vec<(i64, String, String, String, i64, String)> = sqlx::query_as(
                "SELECT m.id, m.name, s.name, ms.role, s.personal, m.status FROM maps m JOIN studios s ON s.id = m.studio_id
                 JOIN memberships ms ON ms.studio_id = m.studio_id AND ms.user_id = ? ORDER BY s.personal DESC, s.name, m.name",
            )
            .bind(user.id)
            .fetch_all(&st.db)
            .await?;
            Ok(json!({
                "maps": rows.into_iter().map(|(id, n, s, role, personal, status)| json!({
                    "id": id, "name": n, "studio": if personal != 0 { "Espace perso".to_string() } else { s },
                    "role": role, "status": status, "current": Some(id) == work_map,
                })).collect::<Vec<_>>(),
                "message": "Choisissez la map de travail avec use_map { \"map\": <id> }.",
            }))
        }
        "create_map" => create_map(st, user, work_map, agent, &a).await,
        "use_map" => {
            let mid = a["map"]
                .as_i64()
                .ok_or_else(|| bad("Identifiant de la map manquant (map, voir list_maps)."))?;
            let ctx = map_ctx(st, user, mid).await.map_err(|e| match e {
                AppError::NotFound => bad(format!(
                    "La map n° {mid} n'existe pas ou vous n'en êtes pas membre. Appelez list_maps pour voir vos maps."
                )),
                e => e,
            })?;
            let nom: String = sqlx::query_scalar("SELECT name FROM maps WHERE id = ?")
                .bind(mid)
                .fetch_one(&st.db)
                .await?;
            // Une tâche réservée dans une autre map est libérée : un agent n'a qu'une tâche, dans sa map de travail.
            sqlx::query(
                "UPDATE api_tokens SET map_id = ?,
                   task_id = CASE WHEN task_id IN (SELECT id FROM tasks WHERE map_id = ?) THEN task_id END,
                   task_since = CASE WHEN task_id IN (SELECT id FROM tasks WHERE map_id = ?) THEN task_since END
                 WHERE id = ?",
            )
            .bind(mid)
            .bind(mid)
            .bind(mid)
            .bind(agent)
            .execute(&st.db)
            .await?;
            if let Some(old) = work_map.filter(|&o| o != mid) {
                notify(st, old, json!({ "t": "refresh", "what": "ai" }));
            }
            notify(st, mid, json!({ "t": "refresh", "what": "ai" }));
            Ok(json!({
                "map": { "id": mid, "name": nom, "role": ctx.role.as_str() },
                "message": format!("Map de travail : « {nom} ». Les outils agissent maintenant sur cette map."),
            }))
        }
        _ => {
            let mid = work_map.ok_or_else(|| bad(SANS_MAP))?;
            // Membre retiré du studio : rien n'est lu ni modifié.
            map_ctx(st, user, mid).await.map_err(|e| match e {
                AppError::NotFound => bad(format!(
                    "Vous n'avez plus accès à votre map de travail (n° {mid}). Appelez list_maps puis use_map pour en choisir une autre."
                )),
                e => e,
            })?;
            call_as(st, user, mid, Some(agent), name, a).await
        }
    }
}

/// Tableaux blancs pour les IA (#147) : mêmes contrôles que l'interface et la WebSocket ; les changements partent en
/// direct aux membres qui ont le tableau ouvert.
async fn tableau(
    st: &AppState,
    ctx: &crate::access::MapCtx,
    name: &str,
    a: &Value,
) -> Result<Value, AppError> {
    let mid = ctx.map_id;
    let u = &ctx.user;
    let du_tableau = || async {
        let bid = a["board"]
            .as_i64()
            .ok_or_else(|| bad("Identifiant du tableau manquant (board, voir list_boards)."))?;
        let ok: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM boards WHERE id = ? AND map_id = ? AND deleted_at IS NULL",
        )
        .bind(bid)
        .bind(mid)
        .fetch_optional(&st.db)
        .await?;
        ok.ok_or_else(|| {
            bad(format!(
                "Tableau {bid} introuvable dans cette map (list_boards)."
            ))
        })
    };
    match name {
        "list_boards" => {
            let crate::Json(v) =
                crate::boards::list(State(st.clone()), u.clone(), axum::extract::Path(mid)).await?;
            Ok(v)
        }
        "get_board" => {
            let bid = du_tableau().await?;
            let crate::Json(mut v) =
                crate::boards::get(State(st.clone()), u.clone(), axum::extract::Path(bid)).await?;
            let objets: Vec<Value> = v["objects"]
                .as_object()
                .map(|m| {
                    m.iter()
                        .filter(|(k, _)| *k != "__meta")
                        .map(|(_, o)| o.clone())
                        .collect()
                })
                .unwrap_or_default();
            v["objects"] = json!(objets);
            Ok(v)
        }
        "create_board" => {
            let b =
                serde_json::from_value(json!({ "title": a["title"], "template": a["template"] }))
                    .map_err(|_| bad("title et template : du texte."))?;
            let crate::Json(v) = crate::boards::create(
                State(st.clone()),
                u.clone(),
                axum::extract::Path(mid),
                crate::Json(b),
            )
            .await?;
            notify(st, mid, json!({ "t": "refresh", "what": "boards" }));
            Ok(
                json!({ "board": v["id"], "message": "Tableau créé : ajoutez des objets avec upsert_board_objects." }),
            )
        }
        "upsert_board_objects" => {
            ctx.can_edit()?;
            let bid = du_tableau().await?;
            let list = a["objects"]
                .as_array()
                .filter(|l| !l.is_empty())
                .ok_or_else(|| bad("objects : au moins un objet."))?;
            if list.len() > 200 {
                return Err(bad("200 objets au plus par appel."));
            }
            let mut objs = vec![];
            let mut refus = vec![];
            for (i, o) in list.iter().enumerate() {
                let mut o = o.clone();
                let kind = o["kind"].as_str().unwrap_or("");
                let raison = if !o.is_object() || !crate::boards::KINDS.contains(&kind) {
                    Some(format!("type « {kind} » inconnu"))
                } else if o["text"]
                    .as_str()
                    .map(|t| t.chars().count() > 2000)
                    .unwrap_or(false)
                {
                    Some("texte de plus de 2 000 caractères".to_string())
                } else if o["url"]
                    .as_str()
                    .map(|t| t.len() > 200_000)
                    .unwrap_or(false)
                {
                    Some("image de plus de 200 Ko".to_string())
                } else if kind == "stroke" {
                    Some("dessin à main levée non pris en charge".to_string())
                } else {
                    None
                };
                if let Some(r) = raison {
                    refus.push(format!("objet {} : {r}", i + 1));
                    continue;
                }
                if o["id"].as_str().map(|s| s.is_empty()).unwrap_or(true) {
                    o["id"] = json!(crate::boards::oid());
                }
                objs.push(o);
            }
            let out = if objs.is_empty() {
                json!({ "objs": [] })
            } else {
                crate::boards::apply_op(
                    st,
                    u,
                    mid,
                    &json!({ "board": bid, "op": "upsert", "objs": objs }),
                )
                .await?
            };
            let gardes: Vec<Value> = out["objs"].as_array().cloned().unwrap_or_default();
            let ids: Vec<Value> = gardes.iter().map(|o| o["id"].clone()).collect();
            let ignores = list.len() - gardes.len();
            if gardes.is_empty() {
                return Err(bad(format!(
                    "Aucun objet gardé : {}.",
                    if refus.is_empty() {
                        "objets invalides".to_string()
                    } else {
                        refus.join(" ; ")
                    }
                )));
            }
            Ok(
                json!({ "ids": ids, "ignored": ignores, "details": refus, "message": format!("{} objet(s) enregistrés{}.", gardes.len(), if ignores > 0 { format!(", {ignores} ignoré(s)") } else { String::new() }) }),
            )
        }
        "delete_board_objects" => {
            ctx.can_edit()?;
            let bid = du_tableau().await?;
            let out = crate::boards::apply_op(
                st,
                u,
                mid,
                &json!({ "board": bid, "op": "delete", "ids": a["ids"] }),
            )
            .await?;
            Ok(
                json!({ "message": format!("{} objet(s) retiré(s).", out["ids"].as_array().map(|x| x.len()).unwrap_or(0)) }),
            )
        }
        _ => Err(bad("Outil inconnu.")),
    }
}

/// Documentation pour les IA (#147) : lecture en Markdown ; écriture d'une page, avec une version gardée à chaque
/// écriture (l'interface n'en garde qu'une toutes les 2 minutes).
async fn documentation(
    st: &AppState,
    ctx: &crate::access::MapCtx,
    name: &str,
    a: &Value,
) -> Result<Value, AppError> {
    let mid = ctx.map_id;
    let u = &ctx.user;
    let page_de_la_map = |pid: i64| async move {
        let crate::Json(p) =
            crate::pages::get(State(st.clone()), u.clone(), axum::extract::Path(pid)).await?;
        if p["map_id"].as_i64() != Some(mid) {
            return Err(bad(format!(
                "Page {pid} introuvable dans cette map (list_pages)."
            )));
        }
        Ok::<Value, AppError>(p)
    };
    match name {
        "list_pages" => {
            let crate::Json(v) =
                crate::pages::tree(State(st.clone()), u.clone(), axum::extract::Path(mid)).await?;
            Ok(v)
        }
        "read_page" => {
            let pid = a["page"]
                .as_i64()
                .ok_or_else(|| bad("Identifiant de la page manquant (page)."))?;
            let p = page_de_la_map(pid).await.map_err(|e| match e {
                AppError::NotFound => bad(format!(
                    "Page {pid} introuvable dans cette map (list_pages)."
                )),
                e => e,
            })?;
            Ok(
                json!({ "id": pid, "title": p["title"], "version": p["version"], "updated_at": p["updated_at"], "markdown": crate::pages::page_markdown(&p) }),
            )
        }
        "write_page" => {
            ctx.can_edit()?;
            let md = a["markdown"].as_str().unwrap_or("");
            if md.len() > 1_000_000 {
                return Err(bad("Page trop volumineuse (1 Mo de Markdown au plus)."));
            }
            let mut blocks = crate::pages::from_markdown(md);
            // Un titre « # … » en tête devient le titre de la page s'il n'est pas donné.
            let mut titre = a["title"]
                .as_str()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if titre.is_none() && blocks.first().map(|b| b["type"] == "h1").unwrap_or(false) {
                titre = blocks
                    .first()
                    .and_then(|b| b["text"].as_str())
                    .map(String::from);
                blocks.remove(0);
            }
            let pid = match a["page"].as_i64() {
                Some(pid) => {
                    page_de_la_map(pid).await?;
                    pid
                }
                None => {
                    let nb = serde_json::from_value(json!({ "title": titre.clone().unwrap_or_else(|| "Sans titre".into()), "parent_id": a["parent"] }))
                        .map_err(|_| bad("parent : identifiant de page."))?;
                    let crate::Json(v) = crate::pages::create(
                        State(st.clone()),
                        u.clone(),
                        axum::extract::Path(mid),
                        crate::Json(nb),
                    )
                    .await?;
                    v["id"].as_i64().unwrap_or(0)
                }
            };
            let patch = serde_json::from_value(
                json!({ "title": titre, "blocks": blocks, "client": "mcp" }),
            )
            .map_err(|_| bad("Page invalide."))?;
            let crate::Json(r) = crate::pages::update(
                State(st.clone()),
                u.clone(),
                axum::extract::Path(pid),
                crate::Json(patch),
            )
            .await?;
            let version = r["version"].as_i64().unwrap_or(1);
            let deja: Option<i64> = sqlx::query_scalar(
                "SELECT id FROM page_versions WHERE page_id = ? AND version = ?",
            )
            .bind(pid)
            .bind(version)
            .fetch_optional(&st.db)
            .await?;
            if deja.is_none() {
                let (t, b): (String, String) =
                    sqlx::query_as("SELECT title, blocks FROM pages WHERE id = ?")
                        .bind(pid)
                        .fetch_one(&st.db)
                        .await?;
                crate::pages::snapshot(st, pid, version, &t, &b, u.id).await?;
            }
            notify(st, mid, json!({ "t": "refresh", "what": "pages" }));
            Ok(
                json!({ "page": pid, "version": version, "message": format!("Page enregistrée (version {version}).") }),
            )
        }
        _ => Err(bad("Outil inconnu.")),
    }
}

#[cfg(test)]
async fn call(
    st: &AppState,
    user: &AuthUser,
    mid: i64,
    name: &str,
    a: Value,
) -> Result<Value, AppError> {
    call_as(st, user, mid, None, name, a).await
}

/// Outils qui pilotent ou lisent UEFN : leur réponse rappelle les changements non enregistrés (#785).
const OUTILS_UEFN: &[&str] = &[
    "uefn_status",
    "list_actors",
    "get_actor",
    "get_device_options",
    "update_actors",
    "scatter_props",
    "build_modular",
    "import_kit",
    "dress_zone",
    "paint_terrain",
    "place_device",
    "place_mesh",
    "place_configured_device",
    "apply_device_config",
    "set_island_settings",
    "import_asset",
    "build_material",
    "create_material_instance",
    "set_mesh_material",
    "duplicate_actors",
    "delete_actors",
    "undo_action",
    "blockout",
    "blockout_from_plan",
    "check_level",
    "write_verse_file",
    "compile_verse",
    "create_widget",
    "start_session",
    "push_to_session",
    "save_level",
    "lore_checkin",
];

/// Appel d'un outil par l'agent `agent` (jeton MCP), au nom de l'humain qui a créé le jeton.
async fn call_as(
    st: &AppState,
    user: &AuthUser,
    mid: i64,
    agent: Option<i64>,
    name: &str,
    a: Value,
) -> Result<Value, AppError> {
    let mut r = call_outil(st, user, mid, agent, name, a).await?;
    // #785 : l'IA sait qu'il reste des changements à enregistrer ou à archiver (jamais fait à la place de l'humain).
    if OUTILS_UEFN.contains(&name) && r.is_object() {
        if let Some(t) = crate::uefn::rappel_non_enregistre(&st.relays.non_enregistre(mid, user.id))
        {
            r["rappel_enregistrement"] = json!(t);
        }
    }
    Ok(r)
}

async fn call_outil(
    st: &AppState,
    user: &AuthUser,
    mid: i64,
    agent: Option<i64>,
    name: &str,
    a: Value,
) -> Result<Value, AppError> {
    let ctx = map_ctx(st, user, mid).await?;
    let task = a["task"].as_i64();
    let o = || Origin {
        ctx: &ctx,
        source: "mcp",
        agent,
        task,
    };
    let agent_requis =
        || agent.ok_or_else(|| crate::error::bad("Réservé aux agents IA (jeton MCP)."));
    let task_by_number = |n: Option<i64>| async move {
        let n = n.ok_or_else(|| crate::error::bad("Numéro de tâche manquant."))?;
        let r: Option<(i64,)> =
            sqlx::query_as("SELECT id FROM tasks WHERE map_id = ? AND number = ?")
                .bind(mid)
                .bind(n)
                .fetch_optional(&st.db)
                .await?;
        r.map(|r| r.0)
            .ok_or_else(|| crate::error::bad(&format!("Tâche #{n} introuvable dans cette map.")))
    };
    // #1177 : un agent ne modifie le niveau ou le code Verse que pour la tâche qu'il tient.
    if let Some(ag) = agent {
        if crate::agents::OUTILS_ECRITURE.contains(&name) {
            crate::agents::check_ecriture(st, ag, mid, task).await?;
        }
    }
    match name {
        // Autre map de l'utilisateur, en lecture seule (#353) : mêmes droits que sur le site, même refus qu'une map qui
        // n'existe pas, et l'appel est aussi noté dans le fil de l'autre map.
        "read_other_map" => {
            let autre = a["map"].as_i64().ok_or_else(|| crate::error::bad("Map manquante (identifiant donné par list_maps)."))?;
            if autre == mid {
                return Err(crate::error::bad("C'est déjà votre map de travail : utilisez les outils habituels."));
            }
            map_ctx(st, user, autre).await.map_err(|_| AppError::NotFound)?;
            let outil = match a["what"].as_str().unwrap_or("") {
                "pages" => "list_pages",
                "page" => "read_page",
                "tasks" => "list_tasks",
                "task" => "get_task",
                "verse_files" => "list_verse_files",
                "verse_file" => "read_verse_file",
                "modules" => "search_library",
                "module" => "get_library_module",
                _ => return Err(crate::error::bad("what : pages, page, tasks, task, verse_files, verse_file, modules ou module.")),
            };
            debug_assert!(READ_TOOLS.contains(&outil));
            let r = Box::pin(call_as(st, user, autre, None, outil, a.clone())).await;
            if let Some(ag) = agent {
                crate::agents::noter_appel(st, ag, autre, "read_other_map", &a, r.as_ref().map_err(|_| ())).await;
            }
            Ok(json!({ "map": autre, "what": a["what"], "result": r? }))
        }
        "check_level" => crate::checks::rapport(st, mid).await,
        "search_library" => {
            let q = crate::library::SearchQ {
                q: a["query"].as_str().map(String::from),
                category: a["category"].as_str().map(String::from),
            };
            let mut out = crate::library::search(st, ctx.studio_id, &q).await?;
            for m in out.iter_mut() {
                m["type"] = json!("module");
            }
            // Assets de la bibliothèque de Forge (#779) : à importer avec import_asset avant de créer du neuf.
            if q.category.as_deref().unwrap_or("").trim().is_empty() {
                out.extend(
                    crate::assets::chercher(st, ctx.studio_id, q.q.as_deref().unwrap_or(""))
                        .await?,
                );
            }
            Ok(json!(out))
        }
        "get_library_module" => {
            let id = a["id"]
                .as_i64()
                .ok_or_else(|| crate::error::bad("Identifiant du module manquant."))?;
            crate::library::module(st, ctx.studio_id, id).await
        }
        "claim_task" => {
            let n = a["number"]
                .as_i64()
                .ok_or_else(|| crate::error::bad("Numéro de tâche manquant."))?;
            crate::agents::claim(st, agent_requis()?, mid, n).await
        }
        "release_task" => crate::agents::release(st, agent_requis()?).await,
        "list_agents" => crate::orchestre::liste(st, mid, user.id).await,
        "list_boards" | "get_board" | "create_board" | "upsert_board_objects"
        | "delete_board_objects" => tableau(st, &ctx, name, &a).await,
        "list_pages" | "read_page" | "write_page" => documentation(st, &ctx, name, &a).await,
        "list_milestones" => {
            let rows: Vec<(i64, String, String, String, Option<String>, String)> = sqlx::query_as(
                "SELECT id, title, date, kind, time, detail FROM milestones WHERE map_id = ? ORDER BY date, id",
            )
            .bind(mid)
            .fetch_all(&st.db)
            .await?;
            Ok(json!(rows.into_iter().map(|r| json!({ "id": r.0, "title": r.1, "date": r.2, "kind": r.3, "time": r.4, "detail": r.5 })).collect::<Vec<_>>()))
        }
        "add_milestone" => {
            let b = serde_json::from_value(json!({ "title": a["title"].as_str().unwrap_or(""), "date": a["date"].as_str().unwrap_or(""), "kind": a["kind"], "time": a["time"], "detail": a["detail"] }))
                .map_err(|_| bad("title et date (AAAA-MM-JJ) attendus."))?;
            let crate::Json(v) = crate::plan::add_milestone(State(st.clone()), user.clone(), axum::extract::Path(mid), crate::Json(b)).await?;
            Ok(json!({ "id": v["id"], "message": format!("Jalon « {} » ajouté au {}.", a["title"].as_str().unwrap_or(""), a["date"].as_str().unwrap_or("")) }))
        }
        "plan_tasks" => crate::orchestre::plan(st, &ctx, agent_requis()?, &a).await,
        "assign_task" => crate::orchestre::assign(st, &ctx, agent_requis()?, &a).await,
        "save_progress" => crate::agents::save_progress(st, agent_requis()?, &a).await,
        "ask_user" => crate::questions::ask_user(st, mid, agent_requis()?, &a).await,
        "get_answer" => crate::questions::get_answer(st, mid, agent, &a).await,
        "list_device_configs" => Ok(json!(crate::device_configs::liste(st, ctx.studio_id, a["query"].as_str().unwrap_or("")).await?)),
        "save_device_config" => {
            let b: crate::device_configs::Enregistrer = serde_json::from_value(json!({ "actor_id": a["actor_id"], "name": a["name"], "description": a["description"].as_str().unwrap_or(""), "asset": a["asset"].as_str().unwrap_or("") }))
                .map_err(|_| bad("actor_id et name : du texte."))?;
            crate::device_configs::enregistrer(st, &ctx, &b).await
        }
        "apply_device_config" => {
            let ids: Vec<String> = a["ids"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect();
            crate::device_configs::appliquer(st, o(), a["config_id"].as_i64().ok_or_else(|| bad("config_id attendu."))?, &ids).await
        }
        "place_configured_device" => crate::device_configs::poser(st, &ctx, "mcp", agent, a["config_id"].as_i64().ok_or_else(|| bad("config_id attendu."))?, &a).await,
        "search_devices" => crate::devices::chercher(st, mid, user.id, a["query"].as_str().unwrap_or("")).await,
        "device_graph" => crate::devices::graphe_de_la_map(st, mid, user.id).await,
        "get_style_brief" => crate::brief::lire(st, mid).await,
        "set_style_brief" => crate::brief::ecrire(st, &ctx, &a).await,
        "render_plan" => crate::plan_image::outil(st, mid, &a).await,
        "blockout_from_plan" => {
            ctx.can_edit()?;
            let (items, notes) = crate::plan_blockout::preparer(st, mid).await?;
            let mut r = exec(st, o(), "mesh_lot", json!({ "items": items })).await?;
            if !notes.is_empty() {
                r["notes"] = json!(notes);
            }
            Ok(r)
        }
        "get_plan" => {
            let mut p = crate::plan2d::plan(st, mid).await?;
            if a["level"].as_bool() == Some(true) {
                p["level"] = crate::plan2d::niveau(st, mid).await?["actors"].clone();
            }
            Ok(p)
        }
        "edit_plan" => {
            let (mut crees, mut modifies, mut supprimes) = (vec![], 0, 0);
            for o in a["add"].as_array().cloned().unwrap_or_default() {
                let o: crate::plan2d::Objet = serde_json::from_value(o).map_err(|e| bad(format!("Objet illisible : {e}")))?;
                crees.push(crate::plan2d::creer(st, &ctx, &o).await?);
            }
            for o in a["update"].as_array().cloned().unwrap_or_default() {
                let id = o["id"].as_i64().ok_or_else(|| bad("update : chaque objet a son id."))?;
                let o: crate::plan2d::Objet = serde_json::from_value(o).map_err(|e| bad(format!("Objet illisible : {e}")))?;
                crate::plan2d::modifier(st, &ctx, id, &o).await?;
                modifies += 1;
            }
            for id in a["delete"].as_array().cloned().unwrap_or_default().iter().filter_map(|v| v.as_i64()) {
                ctx.can_edit()?;
                supprimes += sqlx::query("DELETE FROM plan_objects WHERE id = ? AND map_id = ?").bind(id).bind(mid).execute(&st.db).await?.rows_affected();
            }
            notify(st, mid, json!({ "t": "refresh", "what": "plan2d" }));
            Ok(json!({ "created": crees, "updated": modifies, "deleted": supprimes }))
        }
        "get_feasibility" => crate::faisabilite::avis_de_la_map(st, mid).await,
        "list_scenarios" => crate::scenarios::liste(st, mid).await,
        "propose_scenario" => {
            let id = crate::scenarios::creer(st, &ctx, a["title"].as_str().unwrap_or(""), &a["steps"], Some(agent_requis()?)).await?;
            Ok(json!({ "id": id, "status": "draft", "message": "Scénario proposé : un humain doit le valider (Lancer et suivre → Test) avant qu'il soit joué." }))
        }
        "list_skills" => Ok(json!(crate::skills::liste(st, ctx.studio_id).await?)),
        "get_skill" => {
            crate::skills::lire(st, ctx.studio_id, a["name"].as_str().unwrap_or("")).await
        }
        "list_tasks" => {
            let rows: Vec<(i64, String, String, String, Option<String>, Option<i64>, Option<String>, i64, Option<String>, Option<String>)> = sqlx::query_as(
                "SELECT t.number, t.title, t.status, t.tag, u.name, t.assignee_id, t.planned_day, t.id, g.name, (SELECT h.name FROM api_tokens h WHERE h.task_id = t.id) FROM tasks t LEFT JOIN users u ON u.id = t.assignee_id LEFT JOIN api_tokens g ON g.id = t.agent_id WHERE t.map_id = ? ORDER BY t.status = 'done', t.planned_day IS NULL, t.planned_day, t.number",
            ).bind(mid).fetch_all(&st.db).await?;
            let deps: Vec<(i64, i64)> = sqlx::query_as("SELECT d.task_id, o.number FROM task_deps d JOIN tasks o ON o.id = d.depends_on JOIN tasks t ON t.id = d.task_id WHERE t.map_id = ? AND o.status != 'done'").bind(mid).fetch_all(&st.db).await?;
            let q = a["query"].as_str().unwrap_or("").to_lowercase();
            let out: Vec<Value> = rows.into_iter().filter(|r| a["status"].as_str().map(|s| s == r.2).unwrap_or(true) && (!a["mine"].as_bool().unwrap_or(false) || r.5 == Some(user.id)) && (q.is_empty() || r.1.to_lowercase().contains(&q)))
                .take(200).map(|r| json!({ "number": r.0, "title": r.1, "status": r.2, "tag": r.3, "assignee": r.4, "planned_day": r.6, "agent": r.9, "assigned_agent": r.8, "waiting_on": deps.iter().filter(|d| d.0 == r.7).map(|d| d.1).collect::<Vec<_>>() })).collect();
            Ok(json!(out))
        }
        "get_task" => {
            let tid = task_by_number(a["number"].as_i64()).await?;
            let crate::Json(v) =
                crate::tasks::detail(State(st.clone()), user.clone(), axum::extract::Path(tid))
                    .await?;
            Ok(v)
        }
        "read_messages" => crate::messages::lire_pour_agent(st, agent_requis()?).await,
        "send_message" => crate::messages::ecrire_par_agent(st, agent_requis()?, mid, &a).await,
        "message_agent" => crate::messages::ecrire_a_agent(st, agent_requis()?, mid, &a).await,
        "next_task" => {
            // #967 : seulement les tâches que l'agent peut prendre seul (de son humain, ou attribuées à lui), filtrées
            // avant de garder les 5 meilleures (#1137).
            let ok = match agent {
                Some(ag) => Some(crate::agents::prenables(st, ag, mid).await?),
                None => None,
            };
            let v = crate::guide::guide_pour(st, user, mid, false, ok.as_ref()).await?;
            let mut r = json!({ "résumé": v["points"], "suggestions": v["suggestions"] });
            // #114 : la tâche réservée par l'agent et les tâches interrompues à reprendre, avec leur note.
            if let Some(ag) = agent {
                let p = crate::agents::pour_next_task(st, ag, mid).await?;
                let rien = v["suggestions"].as_array().is_none_or(|a| a.is_empty())
                    && p["ta_tache"].is_null()
                    && p["a_reprendre"].as_array().is_none_or(|a| a.is_empty())
                    && p["attribuees"].as_array().is_none_or(|a| a.is_empty());
                if rien {
                    r["message"] = json!(crate::agents::RIEN_A_PRENDRE);
                }
                r["ta_tache"] = p["ta_tache"].clone();
                r["a_reprendre"] = p["a_reprendre"].clone();
                r["attribuees"] = p["attribuees"].clone();
                let n = crate::messages::non_lus(st, ag).await?;
                if n > 0 {
                    r["messages_non_lus"] = json!(format!("{n} message(s) de votre humain : lisez-les avec read_messages avant de continuer."));
                }
            }
            Ok(r)
        }
        "create_task" => {
            ctx.can_edit()?;
            // #852 : créer et réserver en un appel, pour un agent qui n'a pas de tâche.
            let claim = a["claim"].as_bool().unwrap_or(false);
            let deps: Vec<i64> = a["depends_on"]
                .as_array()
                .map(|d| d.iter().filter_map(|x| x.as_i64()).collect())
                .unwrap_or_default();
            if claim {
                let ag = agent_requis()?;
                let tenue: Option<i64> = sqlx::query_scalar(
                    "SELECT t.number FROM api_tokens a JOIN tasks t ON t.id = a.task_id WHERE a.id = ?",
                )
                .bind(ag)
                .fetch_optional(&st.db)
                .await?;
                if let Some(n) = tenue {
                    return Err(AppError::Conflict(format!(
                        "Vous avez déjà la tâche #{n} : notez où vous en êtes (save_progress) et rendez-la (release_task) avant d'en prendre une autre."
                    )));
                }
                for d in &deps {
                    let st_dep: Option<String> = sqlx::query_scalar(
                        "SELECT status FROM tasks WHERE map_id = ? AND number = ?",
                    )
                    .bind(mid)
                    .bind(d)
                    .fetch_optional(&st.db)
                    .await?;
                    if st_dep.is_some_and(|s| s != "done") {
                        return Err(AppError::Conflict(format!(
                            "La tâche attendrait encore #{d} : elle ne peut pas être réservée. Créez-la sans claim, ou réservez #{d}."
                        )));
                    }
                }
            }
            let b = crate::tasks::NewTask {
                title: a["title"].as_str().unwrap_or("").to_string(),
                tag: a["tag"].as_str().map(String::from),
                description: a["description"].as_str().map(String::from),
                assignee_id: if a["assign_to_me"].as_bool().unwrap_or(false) {
                    Some(user.id)
                } else {
                    None
                },
                deps: a["depends_on"].as_array().map(|_| deps.clone()),
                planned_day: a["planned_day"].as_str().map(String::from),
                lot: a["lot"].as_str().map(|l| l.trim().chars().take(60).collect()),
                status: claim.then(|| "doing".to_string()),
                ai: Some(true),
                origin: Some("ia".into()),
                uefn: a["uefn"].as_bool(),
            };
            if b.title.trim().is_empty() {
                return Err(crate::error::bad("Titre manquant."));
            }
            let (tid, number) = crate::tasks::insert_task(st, &ctx, &b).await?;
            if claim {
                let ag = agent_requis()?;
                sqlx::query("UPDATE tasks SET agent_id = ? WHERE id = ?")
                    .bind(ag)
                    .bind(tid)
                    .execute(&st.db)
                    .await?;
                crate::agents::claim(st, ag, mid, number).await?;
                return Ok(json!({ "id": tid, "number": number, "message": format!("Tâche #{number} créée, en cours et réservée pour vous : notez votre progression avec save_progress.") }));
            }
            crate::access::notify(st, mid, json!({ "t": "refresh", "what": "tasks" }));
            Ok(json!({ "id": tid, "number": number, "message": format!("Tâche #{number} créée.") }))
        }
        "set_task_lot" => {
            ctx.can_edit()?;
            let tid = task_by_number(a["number"].as_i64()).await?;
            let old: String = sqlx::query_scalar("SELECT lot FROM tasks WHERE id = ?")
                .bind(tid)
                .fetch_one(&st.db)
                .await?;
            let lot = a["lot"].as_str().unwrap_or("");
            crate::tasks::set_lot(st, user, tid, &old, lot).await?;
            crate::access::notify(st, mid, json!({ "t": "refresh", "what": "tasks" }));
            Ok(json!({ "message": if lot.trim().is_empty() { "Tâche sans fonctionnalité.".to_string() } else { format!("Tâche rangée dans « {} ».", lot.trim()) } }))
        }
        "set_task_deps" => {
            let nums = |k: &str| -> Vec<i64> {
                a[k].as_array()
                    .map(|v| v.iter().filter_map(|x| x.as_i64()).collect())
                    .unwrap_or_default()
            };
            let number = a["number"]
                .as_i64()
                .ok_or_else(|| crate::error::bad("Numéro de tâche manquant."))?;
            // #974 : jamais les dépendances d'une tâche d'un autre membre ou tenue par son agent.
            if let Some(ag) = agent {
                crate::ordre::verifier_agent(st, &ctx, ag, number).await?;
            }
            crate::ordre::changer(st, &ctx, user.id, agent, number, &nums("add"), &nums("remove")).await
        }
        "delete_task" => {
            let number = a["number"]
                .as_i64()
                .ok_or_else(|| crate::error::bad("Numéro de tâche manquant."))?;
            crate::taches_supprimees::supprimer(
                st,
                &ctx,
                agent,
                number,
                a["reason"].as_str().unwrap_or(""),
                a["replaced_by"].as_i64(),
            )
            .await
        }
        "set_task_status" => {
            ctx.can_edit()?;
            let tid = task_by_number(a["number"].as_i64()).await?;
            let status = a["status"].as_str().unwrap_or("");
            // #731 : bloquer « à cause de #N » relie la tâche à #N (une vraie dépendance, pas seulement un texte).
            let mut lien = String::new();
            if status == "blocked" {
                let number = a["number"].as_i64().unwrap_or(0);
                let cites: Vec<i64> = crate::ordre::numeros_cites(a["note"].as_str().unwrap_or(""))
                    .into_iter()
                    .filter(|n| *n != number)
                    .collect();
                if !cites.is_empty() {
                    let permis = match agent {
                        Some(ag) => crate::ordre::verifier_agent(st, &ctx, ag, number).await,
                        None => Ok(()),
                    };
                    lien = match async { permis?; crate::ordre::changer(st, &ctx, user.id, agent, number, &cites, &[]).await }.await {
                        Ok(v) => format!(" {}", v["message"].as_str().unwrap_or("")),
                        Err(e) => format!(" Dépendance non ajoutée : {e}"),
                    };
                }
            }
            // #1370 : « en cours » réserve la tâche (mêmes règles que claim_task, vérifiées avant de changer le statut).
            // Déjà tenue par cet agent : rien à refaire, la date de prise sert au check-in Lore.
            let numero = a["number"].as_i64().unwrap_or(0);
            let a_prendre = match agent {
                Some(ag) if status == "doing" && !crate::agents::tient(st, ag, tid).await? => {
                    crate::agents::verifier_prise(st, ag, tid, numero).await?;
                    Some(ag)
                }
                _ => None,
            };
            crate::tasks::set_status_checked(
                st,
                mid,
                tid,
                user.id,
                status,
                "IA",
                a["checkin"].as_str(),
                agent,
            )
            .await?;
            let prise = match a_prendre {
                Some(ag) => Some(crate::agents::claim(st, ag, mid, numero).await?),
                None => None,
            };
            if let Some(note) = a["note"].as_str().filter(|n| !n.trim().is_empty()) {
                sqlx::query(
                    "INSERT INTO comments (map_id, target, user_id, body) VALUES (?, ?, ?, ?)",
                )
                .bind(mid)
                .bind(format!("task:{tid}"))
                .bind(user.id)
                .bind(format!("[IA] {}", note.trim()))
                .execute(&st.db)
                .await?;
            }
            // Sa propre tâche réservée passée à « fait » : l'agent a fini (#649).
            if status == "done" {
                if let Some(ag) = agent {
                    crate::agents::fin_si_sa_tache(st, ag, tid).await?;
                }
            }
            crate::access::notify(st, mid, json!({ "t": "refresh", "what": "tasks" }));
            let mut r = json!({ "message": format!("Tâche #{} : {}.{lien}", a["number"], crate::tasks::status_label(status)) });
            if let Some(p) = prise {
                r["message"] = format!(
                    "{} {}",
                    r["message"].as_str().unwrap_or(""),
                    p["message"].as_str().unwrap_or("")
                )
                .into();
                r["reprise"] = p["reprise"].clone();
            }
            Ok(r)
        }
        "comment_task" => {
            ctx.can_edit()?;
            let tid = task_by_number(a["number"].as_i64()).await?;
            let body = a["text"].as_str().unwrap_or("").trim();
            if body.is_empty() {
                return Err(crate::error::bad("Commentaire vide."));
            }
            sqlx::query("INSERT INTO comments (map_id, target, user_id, body) VALUES (?, ?, ?, ?)")
                .bind(mid)
                .bind(format!("task:{tid}"))
                .bind(user.id)
                .bind(format!("[IA] {body}"))
                .execute(&st.db)
                .await?;
            crate::access::notify(st, mid, json!({ "t": "refresh", "what": "tasks" }));
            Ok(json!({ "message": "Commentaire ajouté." }))
        }
        "uefn_status" => {
            let pending: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM uefn_actions WHERE map_id = ? AND status = 'queued'",
            )
            .bind(mid)
            .fetch_one(&st.db)
            .await?;
            let status = crate::uefn::statut(st, mid, user.id).await?;
            let device = st.relays.device(mid, user.id);
            let relays = st.relays.relays(mid, user.id);
            let autre = status == "closed" && st.relays.autre_projet(mid, user.id);
            let message =
                message_statut(if autre { "autre" } else { status }, &device, &relays);
            // Terrain du niveau (#855) : l'agent sait s'il peut peindre le sol, ou s'il doit demander un terrain.
            let terrain = if status == "connected" {
                crate::terrain::du_niveau(st, mid, user.id).await
            } else {
                Value::Null
            };
            Ok(json!({ "status": status, "pending": pending, "message": message, "device": device, "relays": relays, "unsaved": st.relays.non_enregistre(mid, user.id), "terrain": terrain }))
        }
        "list_actors" => {
            let snap = snapshot(st, mid).await?;
            let q = a["query"].as_str().unwrap_or("").to_lowercase();
            let tous: Vec<&Value> = snap.actors.iter().filter(|x| q.is_empty() || x.to_string().to_lowercase().contains(&q)).collect();
            Ok(page_acteurs(&tous, &a))
        }
        "get_actor" => {
            let snap = snapshot(st, mid).await?;
            let mut x = snap
                .actors
                .into_iter()
                .find(|x| x["id"] == a["id"])
                .ok_or(AppError::NotFound)?;
            // #1303 : les réglages @editable d'un appareil Verse se relisent dans UEFN ; l'instantané ne les a que
            // si la page les a déjà lus. Relais absent ou lecture impossible : l'instantané.
            if x["type"] == "verse_device" && st.relays.status(mid, user.id) == "connected" {
                if let Ok(r) = crate::uefn::relay_call(
                    st,
                    mid,
                    user.id,
                    "actor_props",
                    &json!({ "id": x["id"], "name": x["name"] }),
                    45,
                )
                .await
                {
                    if r["props"].is_object() {
                        x["props"] = r["props"].clone();
                    }
                }
            }
            // #1302 : composants lus dans UEFN (un Forge plus ancien ne sait pas : le champ manque).
            if st.relays.status(mid, user.id) == "connected" {
                if let Ok(r) = crate::uefn::relay_call(
                    st,
                    mid,
                    user.id,
                    "actor_components",
                    &json!({ "id": x["id"] }),
                    45,
                )
                .await
                {
                    if r["components"].is_array() {
                        x["components"] = r["components"].clone();
                    }
                }
                // #1323 : les réglages @editable des appareils Verse qui visent cet acteur (liens inverses).
                if let Some(id) = x["id"].as_str().map(String::from) {
                    let liens = liens_vers(st, mid, user.id, &snapshot(st, mid).await?.actors, std::slice::from_ref(&id)).await;
                    x["referenced_by"] = liens[&id].clone();
                }
            }
            Ok(x)
        }
        "get_device_options" => {
            let id = a["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| bad("id : l'appareil à lire (list_actors)."))?;
            let filter = a["filter"].as_str().unwrap_or("").trim();
            let category = a["category"].as_str().unwrap_or("").trim();
            let r = exec(
                st,
                o(),
                "device_options",
                json!({ "id": id, "filter": filter, "category": category }),
            )
            .await?;
            Ok(options_view(
                id,
                &r["options"],
                !filter.is_empty() || !category.is_empty(),
            ))
        }
        "update_actors" => {
            let mut changes = a["changes"].clone();
            // #1323 : ajout et retrait d'éléments d'un tableau @editable sans renvoyer toute la liste.
            if changes["props_add"].is_object() || changes["props_remove"].is_object() {
                let ids = a["ids"].as_array().cloned().unwrap_or_default();
                let [id] = ids.as_slice() else {
                    return Err(bad("props_add / props_remove : un seul appareil Verse par appel (ids: [\"…\"])."));
                };
                let id = id.as_str().unwrap_or("");
                let lu = crate::uefn::relay_call(st, mid, user.id, "actor_props", &json!({ "id": id }), 45).await?;
                let props = tableaux_modifies(&lu["props"], &changes["props_add"], &changes["props_remove"])?;
                let m = changes.as_object_mut().ok_or_else(|| bad("changes : un objet."))?;
                m.remove("props_add");
                m.remove("props_remove");
                let mut tout = m.get("props").cloned().unwrap_or(json!({}));
                for (k, v) in props.as_object().into_iter().flatten() {
                    tout[k] = v.clone();
                }
                m.insert("props".into(), tout);
            }
            let mut r = exec(
                st,
                o(),
                "actor_update",
                json!({ "ids": a["ids"], "changes": changes }),
            )
            .await?;
            let mut avert: Vec<String> = vec![];
            if changes["tags_add"].is_array() {
                avert.push("tags_add pose un tag d'acteur Unreal : le code Verse ne le voit pas (FindCreativeObjectsWithTag ne le trouve pas). Pour Verse : verse_tags_add, ou un lien @editable (forge_help « tags-verse »).".into());
            }
            // Double lien (#1323) : un acteur relié par deux réglages @editable est abonné deux fois.
            if let Some(p) = changes["props"].as_object() {
                let snap = snapshot(st, mid).await?;
                let connus: std::collections::HashSet<&str> = snap.actors.iter().filter_map(|x| x["id"].as_str()).collect();
                let mut cibles: Vec<String> = vec![];
                for v in p.values() {
                    ids_dans(v, &mut cibles);
                }
                cibles.retain(|c| connus.contains(c.as_str()));
                if !cibles.is_empty() {
                    let liens = liens_vers(st, mid, user.id, &snap.actors, &cibles).await;
                    for c in &cibles {
                        let l = liens[c].as_array().cloned().unwrap_or_default();
                        if l.len() > 1 {
                            let nom = snap.actors.iter().find(|x| x["id"] == c.as_str()).and_then(|x| x["name"].as_str()).unwrap_or(c);
                            let ou: Vec<String> = l.iter().map(|x| format!("{}.{}", x["device"].as_str().unwrap_or(""), x["field"].as_str().unwrap_or(""))).collect();
                            avert.push(format!("{nom} est relié par {} réglages : {}. Si chacun s'abonne à ses événements, ils arriveront {} fois.", l.len(), ou.join(", "), l.len()));
                        }
                    }
                }
            }
            if !avert.is_empty() && r.is_object() {
                r["avertissements"] = json!(avert);
            }
            Ok(r)
        }
        "place_device" => {
            let avert = crate::catalogue_assets::controler(
                st,
                &a["asset"].as_str().map(String::from).into_iter().collect::<Vec<_>>(),
            )
            .await?;
            let r = exec(
                st,
                o(),
                "actor_spawn",
                json!({ "asset": a["asset"], "like": a["like"], "name": a["name"], "folder": a["folder"], "location": a["location"], "rotation": a["rotation"] }),
            )
            .await?;
            avec_avertissements(r, avert)
        }
        "blockout" => exec(st, o(), "actor_blockout", json!({ "items": a["items"], "folder": a["folder"] })).await,
        "scatter_props" => {
            // Map 100 % custom (#1103) : scatter_props ne disperse que des props Fortnite du catalogue.
            crate::brief::exiger_fortnite(st, mid).await?;
            let mut props: Vec<String> = a["props"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p.as_str().map(String::from))
                .collect();
            let mut a = a.clone();
            // Sans props : les pièces d'un kit de props (#914), donné ou choisi dans le brief.
            if props.is_empty() {
                let cats: Vec<String> = a["categories"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_str().map(String::from))
                    .collect();
                let (kit, classes) =
                    crate::kits_props::pieces_a_disperser(st, mid, a["kit"].as_str(), &cats).await?;
                props = classes;
                a["props"] = json!(props);
                a["kit"] = json!(kit);
            }
            let avert = crate::catalogue_assets::controler(st, &props).await?;
            // Seulement des classes du catalogue (#818) : un chemin deviné ou un mesh brut bloque l'envoi en session.
            for p in &props {
                let connu: Option<i64> = sqlx::query_scalar("SELECT id FROM fortnite_assets WHERE class = ? OR class = ? || '_C'")
                    .bind(p.trim())
                    .bind(p.trim())
                    .fetch_optional(&st.db)
                    .await?;
                if connu.is_none() {
                    return Err(bad(format!(
                        "« {} » n'est pas dans le catalogue de POP : scatter_props ne disperse que des classes du catalogue (vérifiées à l'envoi en session). Cherchez-en une avec search_assets (végétation, cailloux…) ; pour habiller une zone, utilisez dress_zone.",
                        p.trim()
                    )));
                }
            }
            let mut args = a.clone();
            if let Some(o) = args.as_object_mut() {
                o.remove("task");
                o.remove("kit");
                o.remove("categories");
            }
            avec_avertissements(exec(st, o(), "actor_scatter", args).await?, avert)
        }
        "search_assets" => crate::catalogue_assets::search(st, &a).await,
        "audit_level" => crate::audit_habillage::lancer(st, mid, user.id).await,
        "dress_zone" => {
            ctx.can_edit()?;
            let (args, mut resume) = crate::habillage::preparer(st, mid, &a).await?;
            match args {
                None => {
                    resume["message"] = json!("Zone déjà complète pour son kit : rien à poser.");
                    Ok(resume)
                }
                Some(args) if a["dry_run"].as_bool().unwrap_or(false) => {
                    resume["dry_run"] = json!(true);
                    resume["items"] = args["items"].clone();
                    Ok(resume)
                }
                Some(args) => {
                    let mut r = exec(st, o(), "dress_build", args).await?;
                    r["dressing"] = resume;
                    Ok(r)
                }
            }
        }
        "paint_terrain" => {
            ctx.can_edit()?;
            let info =
                crate::uefn::relay_call(st, mid, user.id, "terrain_info", &json!({}), 60).await?;
            let p = crate::terrain::preparer(st, mid, &info, &a).await?;
            let resume = json!({ "zones": p.zones, "painted_m2": p.surfaces, "notes": p.notes });
            if a["dry_run"].as_bool().unwrap_or(false) {
                let mut r = resume;
                r["dry_run"] = json!(true);
                return Ok(r);
            }
            let mut r = exec(
                st,
                o(),
                "terrain_paint",
                json!({ "layers": p.images, "zones": p.zones }),
            )
            .await?;
            r["terrain"] = resume;
            Ok(r)
        }
        "list_kits" => crate::modulaire::lister(st, mid, &a).await,
        "build_modular" => {
            ctx.can_edit()?;
            let (args, _) = crate::modulaire::construire(st, mid, &a).await?;
            if a["dry_run"].as_bool().unwrap_or(false) {
                let items = args["items"].as_array().cloned().unwrap_or_default();
                return Ok(json!({
                    "dry_run": true,
                    "pieces": items.len(),
                    "count": args["count"],
                    "hide": args["hide"].as_array().map(Vec::len).unwrap_or(0),
                    "first_items": items.into_iter().take(30).collect::<Vec<_>>(),
                }));
            }
            exec(st, o(), "modular_build", args).await
        }
        "catalog_scan" => {
            ctx.can_edit()?;
            crate::catalogue_assets::scanner(st, mid, user.id, agent, &a).await
        }
        "catalog_validate" => {
            ctx.can_edit()?;
            crate::catalogue_assets::valider(st, mid, user.id, agent, &a).await
        }
        "capture_island" => {
            crate::captures::capturer(st, mid, user.id, &a["shots"], a["voir"].as_bool().unwrap_or(false))
                .await
        }
        "get_thumbnail_kit" => crate::miniature::kit(st, &a).await,
        "compose_thumbnail" => crate::miniature::composer_outil(st, mid, user.id, &a).await,
        "submit_thumbnail" => crate::miniature::rendre(st, mid, &a).await,
        "propose_lesson" => crate::apprendre::proposer(st, mid, ctx.studio_id, agent, &a).await,
        "import_kit" => {
            ctx.can_edit()?;
            crate::kit_cartoon::importer(st, o(), agent, &a).await
        }
        "blender_build" => {
            ctx.can_edit()?;
            crate::studio3d::construire(st, mid, user.id, agent, &a).await
        }
        "place_mesh" => {
            // Map 100 % custom (#1103) : pas de mesh Fortnite (catalogue de POP ou contenu /Game/ du jeu) ; les formes
            // de base du blockout et les meshes importés dans le projet restent permis.
            if let Some(m) = a["mesh"].as_str().map(str::trim).filter(|m| !m.is_empty()) {
                if mesh_fortnite(st, m).await? {
                    crate::brief::exiger_fortnite(st, mid).await?;
                }
            }
            let avert = crate::catalogue_assets::controler(
                st,
                &a["mesh"].as_str().map(String::from).into_iter().collect::<Vec<_>>(),
            )
            .await?;
            let r = exec(
                st,
                o(),
                "mesh_spawn",
                json!({ "shape": a["shape"], "mesh": a["mesh"], "name": a["name"], "folder": a["folder"], "location": a["location"], "rotation": a["rotation"], "scale": a["scale"], "color": a["color"] }),
            )
            .await?;
            avec_avertissements(r, avert)
        }
        "get_island_settings" => {
            let names: Vec<String> = a["names"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect();
            let category = a["category"].as_str().unwrap_or("").trim();
            if names.is_empty() && category.is_empty() {
                // Sans filtre, UEFN 44.00 refuse (286 options) en donnant les catégories (#1094) : on les rend.
                return match exec(st, o(), "island_settings", json!({})).await {
                    Ok(r) => Ok(island_view(&r, &names)),
                    Err(AppError::BadRequest(m) | AppError::Conflict(m)) if m.contains("Catégories") => Ok(json!({
                        "message": "Les réglages de l'île sont trop nombreux pour être lus d'un coup : relancez get_island_settings avec category (ou names).",
                        "categories": m.split_once("Catégories :").map(|(_, c)| c.trim()).unwrap_or(""),
                    })),
                    Err(e) => Err(e),
                };
            }
            let r = lire_reglages_ile(st, &o, category, &names).await?;
            Ok(island_view(&r, &names))
        }
        "set_island_settings" => {
            let wanted = a["settings"]
                .as_object()
                .filter(|m| !m.is_empty() && m.len() <= 50)
                .cloned()
                .ok_or_else(|| bad("settings : au moins un réglage, ex. {\"MaxPlayers\": \"16\"}."))?;
            let noms: Vec<String> = wanted.keys().cloned().collect();
            let r = lire_reglages_ile(st, &o, "", &noms).await?;
            let (id, options, current) = island_check(&r, &wanted)?;
            // L'annulation repart des valeurs actuelles : on les mémorise dans le dernier état connu.
            let snap = snapshot(st, mid).await?;
            let mut all = snap.actors.clone();
            let x = all
                .iter_mut()
                .find(|x| x["id"].as_str() == Some(id.as_str()))
                .ok_or_else(|| bad("Réglages de l’île absents du dernier état connu : actualisez les acteurs."))?;
            if !x["options"].is_object() {
                x["options"] = json!({});
            }
            for (k, v) in current {
                x["options"][k] = v;
            }
            sqlx::query("UPDATE uefn_state SET actors = ? WHERE map_id = ?")
                .bind(json!(all).to_string())
                .bind(mid)
                .execute(&st.db)
                .await?;
            exec(
                st,
                o(),
                "actor_update",
                json!({ "ids": [id], "changes": { "options": options } }),
            )
            .await
        }
        "build_material" => {
            ctx.can_edit()?;
            exec(st, o(), "material_build", a.clone()).await
        }
        "create_material_instance" => {
            ctx.can_edit()?;
            exec(st, o(), "material_instance", a.clone()).await
        }
        "set_mesh_material" => {
            ctx.can_edit()?;
            let mut a = a.clone();
            // `items` est réservé à l'annulation (remise mesh par mesh).
            if let Some(champs) = a.as_object_mut() {
                champs.remove("items");
            }
            exec(st, o(), "mesh_material", a).await
        }
        "import_asset" => {
            exec(
                st,
                o(),
                "asset_import",
                json!({ "local_path": a["local_path"], "url": a["url"], "filename": a["filename"], "folder": a["folder"], "asset_id": a["asset_id"] }),
            )
            .await
        }
        "duplicate_actors" => {
            exec(
                st,
                o(),
                "actor_duplicate",
                json!({ "ids": a["ids"], "count": a["count"], "offset": a["offset"] }),
            )
            .await
        }
        "delete_actors" => {
            ctx.require(Role::Member)?;
            let ids: Vec<String> = a["ids"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect();
            if ids.is_empty() {
                return Err(bad("Aucun acteur."));
            }
            // Décision du 07/12 (#1034) : suppression immédiate, journalisée et restaurable, sans validation.
            exec(st, o(), "actor_delete", json!({ "ids": ids })).await
        }
        "list_verse_files" => {
            let rows: Vec<(String, String)> = sqlx::query_as(
                "SELECT path, updated_at FROM verse_files WHERE map_id = ? ORDER BY path",
            )
            .bind(mid)
            .fetch_all(&st.db)
            .await?;
            Ok(json!(rows
                .into_iter()
                .map(|(p, at)| json!({"path": p, "updated_at": at}))
                .collect::<Vec<_>>()))
        }
        "read_verse_file" => {
            let (c,): (String,) =
                sqlx::query_as("SELECT content FROM verse_files WHERE map_id = ? AND path = ?")
                    .bind(mid)
                    .bind(a["path"].as_str().unwrap_or(""))
                    .fetch_one(&st.db)
                    .await?;
            Ok(json!({ "path": a["path"], "content": c }))
        }
        "write_verse_file" => {
            if let Some(ag) = agent {
                crate::agents::check_file(st, ag, mid, a["path"].as_str().unwrap_or("")).await?;
            }
            exec(
                st,
                o(),
                "write_file",
                json!({ "path": a["path"], "content": a["content"] }),
            )
            .await
        }
        "create_widget" => {
            let w = crate::widgets::lire(&a).map_err(bad)?;
            let path = w.chemin();
            let deja: Option<(i64,)> =
                sqlx::query_as("SELECT 1 FROM verse_files WHERE map_id = ? AND path = ?")
                    .bind(mid)
                    .bind(&path)
                    .fetch_optional(&st.db)
                    .await?;
            if deja.is_some() {
                return Err(bad(format!("{path} existe déjà : choisissez un autre name, ou modifiez le fichier avec write_verse_file.")));
            }
            let r = exec(
                st,
                o(),
                "write_file",
                json!({ "path": path, "content": crate::widgets::verse(&w) }),
            )
            .await?;
            Ok(
                json!({ "action": r, "path": path, "device": w.classe(), "next": "compile_verse, puis poser l'appareil dans le niveau et relier ses déclencheurs." }),
            )
        }
        "compile_verse" => {
            let mut r = exec(st, o(), "compile", json!({})).await?;
            aide_compilation(st, mid, &mut r).await;
            Ok(r)
        }
        "start_session" => exec(st, o(), "start_session", json!({})).await,
        "stop_session" => exec(st, o(), "stop_session", json!({})).await,
        "session_output" => {
            exec(
                st,
                o(),
                "session_output",
                json!({ "pattern": a["pattern"], "max_results": a["max_results"], "cursor": a["cursor"] }),
            )
            .await
        }
        "push_to_session" => {
            let mut r = exec(st, o(), "push_session", json!({})).await?;
            // #1304 : dire ce qui est parti, pour ne pas confondre avec l'envoi rapide (Verse seul) de l'éditeur Verse.
            if r.is_object() {
                r["pousse"] = json!("Push Changes complet : acteurs, composants, tags Verse et Verse sont dans la session.");
            }
            Ok(r)
        }
        "save_level" => exec(st, o(), "save_level", json!({})).await,
        "lore_checkin" => exec(st, o(), "lore_checkin", json!({ "message": a["message"] })).await,
        "read_journal" => {
            if let Some(id) = a["id"].as_i64() {
                return crate::uefn::journal_detail_de(st, mid, id).await;
            }
            let q = crate::uefn::JournalQ {
                before: a["before"].as_i64(),
                limit: Some(a["limit"].as_i64().unwrap_or(50).clamp(1, 200)),
                from: a["from"].as_str().map(String::from),
                to: a["to"].as_str().map(String::from),
                action: a["action"].as_str().map(String::from),
                ..Default::default()
            };
            let rows = crate::uefn::journal_lignes(st, mid, &q).await?;
            let next = if rows.len() as i64 == q.limit.unwrap_or(50) {
                rows.last().map(|r| r["id"].clone())
            } else {
                None
            };
            Ok(json!({ "count": rows.len(), "actions": rows, "next_before": next, "message": "Détail d'une action : read_journal avec id. Page suivante : before = next_before." }))
        }
        "undo_action" => {
            let id = a["id"].as_i64().ok_or_else(|| bad("id manquant"))?;
            // Décision du 07/12 (#1034) : l'annulation se fait aussitôt, même si elle retire des acteurs ou des assets.
            crate::uefn::undo(State(st.clone()), user.clone(), Path(id))
                .await
                .map(|j| j.0)
        }
        _ => Err(bad("Outil inconnu.")),
    }
}

/// Ajoute aux erreurs de compilation la fiche d'aide du moteur local (corrections par règles), quand elle existe.
/// Prévient les membres de la map qu'une action demandée par une IA attend leur validation (cloche du site et de
/// Forge, #298).
async fn prevenir_validation(st: &AppState, mid: i64, texte: &str) {
    let membres: Vec<i64> = sqlx::query_scalar("SELECT m.user_id FROM memberships m JOIN maps p ON p.studio_id = m.studio_id WHERE p.id = ? AND m.role IN ('owner', 'admin', 'member')")
        .bind(mid)
        .fetch_all(&st.db)
        .await
        .unwrap_or_default();
    for u in membres {
        crate::account::notify_user(st, u, mid, texte, "/parametres?onglet=uefn").await;
    }
}

async fn aide_compilation(st: &AppState, mid: i64, r: &mut Value) {
    let Some(diags) = r["diagnostics"].as_array().cloned() else {
        return;
    };
    let mut fichiers: Vec<String> = diags
        .iter()
        .filter_map(|d| d["path"].as_str().map(String::from))
        .collect();
    fichiers.sort();
    fichiers.dedup();
    let projet = crate::engine::Project {
        symbols: vec![],
        tags: vec![],
        devices: vec![],
    };
    let mut aide = serde_json::Map::new();
    for f in fichiers.into_iter().take(20) {
        let src: Option<String> =
            sqlx::query_scalar("SELECT content FROM verse_files WHERE map_id = ? AND path = ?")
                .bind(mid)
                .bind(&f)
                .fetch_optional(&st.db)
                .await
                .ok()
                .flatten();
        let Some(src) = src else { continue };
        let d: Vec<Value> = diags
            .iter()
            .filter(|d| d["path"] == f.as_str())
            .cloned()
            .collect();
        let (_, notes) = crate::engine::fix(&src, &d, &projet);
        if !notes.is_empty() {
            aide.insert(f, json!(notes));
        }
    }
    if !aide.is_empty() {
        r["aide"] = Value::Object(aide);
    }
}

#[cfg(test)]
mod tests {
    /// #1266 : list_actors dit qu'il coupe la liste, et donne la suite sans doublon.
    #[test]
    fn page_de_list_actors() {
        use super::*;
        let acteurs: Vec<Value> = (0..705)
            .map(|i| json!({ "id": format!("L.{i}"), "name": format!("A{i}") }))
            .collect();
        let tous: Vec<&Value> = acteurs.iter().collect();
        let p1 = page_acteurs(&tous, &json!({}));
        assert_eq!(
            (
                p1["count"].as_u64(),
                p1["total"].as_u64(),
                p1["tronque"].as_bool()
            ),
            (Some(300), Some(705), Some(true))
        );
        assert!(p1["suite"].as_str().unwrap().contains("offset: 300"));
        let p2 = page_acteurs(&tous, &json!({ "offset": 300 }));
        assert_eq!(p2["actors"][0]["id"], "L.300");
        assert_ne!(p1["actors"][299]["id"], p2["actors"][0]["id"]);
        let p3 = page_acteurs(&tous, &json!({ "offset": 600 }));
        assert_eq!(
            (p3["count"].as_u64(), p3["tronque"].as_bool()),
            (Some(105), Some(false))
        );
        assert!(p3.get("suite").is_none());
        let petit: Vec<&Value> = tous[..12].to_vec();
        let p = page_acteurs(&petit, &json!({}));
        assert_eq!(
            (
                p["count"].as_u64(),
                p["total"].as_u64(),
                p["tronque"].as_bool()
            ),
            (Some(12), Some(12), Some(false))
        );
        assert_eq!(
            page_acteurs(&tous, &json!({ "limit": 5000 }))["count"].as_u64(),
            Some(300)
        );
        assert_eq!(
            page_acteurs(&tous, &json!({ "limit": 0 }))["count"].as_u64(),
            Some(1)
        );
        assert_eq!(
            page_acteurs(&tous, &json!({ "offset": 9999 }))["count"].as_u64(),
            Some(0)
        );
    }

    /// #1323 : liens inverses dans les réglages @editable, et tableaux modifiés élément par élément.
    #[test]
    fn liens_et_tableaux_editable() {
        use super::*;
        let props = json!({ "BoutonRobotAchat": "L.B1", "Dangers": "L.D", "Terrains": [{ "Boutons": ["L.B2", "L.B1"], "Poubelles": [] }], "Lien": { "refPath": "L.B1" }, "Vie": 3 });
        assert_eq!(
            chemins_vers(&props, "L.B1"),
            vec!["BoutonRobotAchat", "Lien", "Terrains[0].Boutons[1]"]
        );
        assert!(chemins_vers(&props, "L.X").is_empty());
        let mut ids = vec![];
        ids_dans(&props, &mut ids);
        assert_eq!(ids, vec!["L.B1", "L.D", "L.B2"]);
        let actuel = json!({ "Boutons": ["L.1", "L.2"], "Vie": 3 });
        let r = tableaux_modifies(&actuel, &json!({ "Boutons": ["L.3", "L.1"] }), &json!(null))
            .unwrap();
        assert_eq!(r, json!({ "Boutons": ["L.1", "L.2", "L.3"] }));
        let r = tableaux_modifies(
            &actuel,
            &json!({ "Boutons": "L.3" }),
            &json!({ "Boutons": ["L.1"] }),
        )
        .unwrap();
        assert_eq!(r, json!({ "Boutons": ["L.2", "L.3"] }));
        assert!(tableaux_modifies(&actuel, &json!({ "Vie": [1] }), &json!(null)).is_err());
        assert!(tableaux_modifies(&actuel, &json!({ "Absent": ["L.1"] }), &json!(null)).is_err());
    }

    /// #776 : nouveau secret pour sa propre clé de Forge seulement ; l'ancien ne marche plus.
    #[tokio::test]
    async fn nouveau_secret_de_sa_cle_forge() {
        let st = crate::test_state().await;
        let q = |sql: &'static str| sqlx::query_scalar::<_, i64>(sql);
        let moi = q("INSERT INTO users (email, name, password_hash) VALUES ('a@a.fr', 'A', 'x') RETURNING id").fetch_one(&st.db).await.unwrap();
        let autre = q("INSERT INTO users (email, name, password_hash) VALUES ('b@a.fr', 'B', 'x') RETURNING id").fetch_one(&st.db).await.unwrap();
        let cle: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, name, token_hash, forge) VALUES (?, 'Claude · agent 1', 'ancien', 1) RETURNING id").bind(moi).fetch_one(&st.db).await.unwrap();
        let pas_forge: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, name, token_hash, forge) VALUES (?, 'Claude', 'autre', 0) RETURNING id").bind(moi).fetch_one(&st.db).await.unwrap();
        let u = |id: i64| AuthUser {
            id,
            email: String::new(),
            name: "X".into(),
            sid: String::new(),
        };
        assert!(nouveau_secret(State(st.clone()), u(autre), Path(cle))
            .await
            .is_err());
        assert!(nouveau_secret(State(st.clone()), u(moi), Path(pas_forge))
            .await
            .is_err());
        let Json(r) = nouveau_secret(State(st.clone()), u(moi), Path(cle))
            .await
            .unwrap();
        let h: String = sqlx::query_scalar("SELECT token_hash FROM api_tokens WHERE id = ?")
            .bind(cle)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(h, sha256_hex(r["token"].as_str().unwrap()));
    }

    /// #796 : renommer seulement ses agents, avec un nom de 1 à 60 caractères.
    #[tokio::test]
    async fn renommer_son_agent() {
        let st = crate::test_state().await;
        let q = |sql: &'static str| sqlx::query_scalar::<_, i64>(sql);
        let moi = q("INSERT INTO users (email, name, password_hash) VALUES ('a@a.fr', 'A', 'x') RETURNING id").fetch_one(&st.db).await.unwrap();
        let autre = q("INSERT INTO users (email, name, password_hash) VALUES ('b@a.fr', 'B', 'x') RETURNING id").fetch_one(&st.db).await.unwrap();
        let cle: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, name, token_hash, forge) VALUES (?, 'Claude · agent 1', 'h', 1) RETURNING id").bind(moi).fetch_one(&st.db).await.unwrap();
        let u = |id: i64| AuthUser {
            id,
            email: String::new(),
            name: "X".into(),
            sid: String::new(),
        };
        let nom = |n: &str| Json(NomIn { name: n.into() });
        assert!(
            renommer(State(st.clone()), u(autre), Path(cle), nom("Pirate"))
                .await
                .is_err()
        );
        assert!(renommer(State(st.clone()), u(moi), Path(cle), nom("  "))
            .await
            .is_err());
        assert!(
            renommer(State(st.clone()), u(moi), Path(cle), nom(&"x".repeat(61)))
                .await
                .is_err()
        );
        renommer(State(st.clone()), u(moi), Path(cle), nom(" Builder "))
            .await
            .unwrap();
        let n: String = sqlx::query_scalar("SELECT name FROM api_tokens WHERE id = ?")
            .bind(cle)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(n, "Builder");
    }

    /// #1178 : deux membres d'une map n'ont pas deux agents du même nom ; list_agents donne l'humain de chacun.
    #[tokio::test]
    async fn noms_d_agents_uniques_dans_la_map() {
        let st = crate::test_state().await;
        let q = |sql: &'static str| sqlx::query_scalar::<_, i64>(sql);
        let ben = q("INSERT INTO users (email, name, password_hash) VALUES ('b@a.fr', 'Ben', 'x') RETURNING id").fetch_one(&st.db).await.unwrap();
        let kl = q("INSERT INTO users (email, name, password_hash) VALUES ('k@a.fr', 'KL', 'x') RETURNING id").fetch_one(&st.db).await.unwrap();
        let sid = q("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        for uid in [ben, kl] {
            sqlx::query(
                "INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'admin')",
            )
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        }
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let u = |id: i64| AuthUser {
            id,
            email: String::new(),
            name: "X".into(),
            sid: String::new(),
        };
        let creer = |uid: i64, nom: &'static str| {
            let st = st.clone();
            async move {
                let b: TokenIn = serde_json::from_value(
                    json!({ "name": nom, "kind": "claude_code", "map": mid, "forge": true }),
                )
                .unwrap();
                let r = create_token(State(st), u(uid), Json(b)).await.unwrap().0;
                (
                    r["id"].as_i64().unwrap(),
                    r["name"].as_str().unwrap().to_string(),
                )
            }
        };

        // Critère 1 : l'agent 1 de Ben existe ; celui de KL devient l'agent 2. Le suivant de Ben, déjà « agent 2 » chez
        // KL, devient l'agent 3 ; un nom libre reste tel quel.
        let (a_ben, n) = creer(ben, "Claude · agent 1").await;
        assert_eq!(n, "Claude · agent 1");
        let (a_kl, n) = creer(kl, "Claude · agent 1").await;
        assert_eq!(n, "Claude · agent 2");
        let (_, n) = creer(ben, "Claude · agent 2").await;
        assert_eq!(n, "Claude · agent 3");
        let (_, n) = creer(kl, "Codex · agent 1").await;
        assert_eq!(n, "Codex · agent 1");

        // Critère 2 : list_agents donne l'humain de chaque agent.
        let l = crate::orchestre::liste(&st, mid, ben).await.unwrap();
        let de = |id: i64| {
            l.as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == id)
                .unwrap()
                .clone()
        };
        assert_eq!(de(a_kl)["human"], "KL");
        assert_eq!(de(a_kl)["mine"], false);
        assert_eq!(de(a_ben)["human"], "Ben");
        assert_eq!(de(a_ben)["mine"], true);

        // Critère 3 : renommer avec le nom d'un autre agent actif de la map est refusé.
        let nom = |n: &str| Json(NomIn { name: n.into() });
        let e = renommer(
            State(st.clone()),
            u(ben),
            Path(a_ben),
            nom("Claude · agent 2"),
        )
        .await
        .unwrap_err();
        assert!(
            format!("{e:?}").contains("déjà le nom d'un autre agent"),
            "{e:?}"
        );
        // Un agent coupé ne garde pas son nom.
        sqlx::query("UPDATE api_tokens SET scope = 'off' WHERE id = ?")
            .bind(a_kl)
            .execute(&st.db)
            .await
            .unwrap();
        // Critère 4 : son propre nom, ou un nom libre, se garde comme avant.
        renommer(
            State(st.clone()),
            u(ben),
            Path(a_ben),
            nom("Claude · agent 1"),
        )
        .await
        .unwrap();
        renommer(
            State(st.clone()),
            u(ben),
            Path(a_ben),
            nom("Claude · agent 2"),
        )
        .await
        .unwrap();
        renommer(State(st.clone()), u(ben), Path(a_ben), nom("Builder"))
            .await
            .unwrap();
    }

    use super::*;

    /// #751 : depuis #739, une question s'affiche dans la bulle de l'agent (badge sur son icône), plus au-dessus d'un
    /// terminal ; la réponse et la description d'ask_user le disent.
    #[test]
    fn ask_user_parle_de_la_bulle() {
        let outils = tools();
        let ask = outils
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "ask_user")
            .unwrap();
        let desc = ask["description"].as_str().unwrap();
        for texte in [desc, crate::questions::MESSAGE_ASK] {
            assert!(!texte.contains("terminal"), "{texte}");
            assert!(
                texte.contains("bulle") && texte.contains("icône"),
                "{texte}"
            );
        }
    }

    /// #785 : les outils UEFN rappellent aux IA les changements non enregistrés ; les autres outils ne disent rien.
    #[tokio::test]
    async fn rappel_des_changements_non_enregistres() {
        let st = crate::test_state().await;
        let ex = |q: &'static str| {
            let st = st.clone();
            async move { sqlx::query(q).execute(&st.db).await.unwrap() }
        };
        ex("INSERT INTO users (id, email, name, password_hash, email_verified_at) VALUES (1, 'a@a.fr', 'A', 'x', datetime('now'))").await;
        ex("INSERT INTO studios (id, name) VALUES (1, 'S')").await;
        ex("INSERT INTO memberships (studio_id, user_id, role) VALUES (1, 1, 'owner')").await;
        ex("INSERT INTO maps (id, studio_id, name) VALUES (7, 1, 'M')").await;
        let u = AuthUser {
            id: 1,
            email: "a@a.fr".into(),
            name: "A".into(),
            sid: String::new(),
        };
        crate::uefn::relais_de_test(&st, 7, 1, |_, _| Ok(json!({})));
        let r = call(&st, &u, 7, "uefn_status", json!({})).await.unwrap();
        assert!(r.get("rappel_enregistrement").is_none(), "{r}");
        st.relays.test_dirty(
            7,
            1,
            &json!({ "count": 2, "pending_checkin": true, "age_s": 960 }),
        );
        let r = call(&st, &u, 7, "uefn_status", json!({})).await.unwrap();
        assert_eq!(r["unsaved"]["count"], 2);
        let t = r["rappel_enregistrement"].as_str().unwrap();
        assert!(
            t.contains("2 changement(s) non enregistré(s) dans UEFN depuis 16 min"),
            "{t}"
        );
        let r = call(&st, &u, 7, "list_actors", json!({})).await.unwrap();
        assert!(r["rappel_enregistrement"].is_string());
        let r = call(&st, &u, 7, "list_tasks", json!({})).await.unwrap();
        assert!(r.get("rappel_enregistrement").is_none());
    }

    /// #614 : `_images` devient des blocs à part ; sans `_images` (capture sans « voir »), le résultat est intact.
    #[test]
    fn images_mcp_separees() {
        let mut v = json!({ "captures": [{ "id": 1 }], "_images": [{ "type": "image", "data": "AA==", "mimeType": "image/jpeg" }] });
        let i = separer_images(&mut v);
        assert_eq!(i.len(), 1);
        assert_eq!(i[0]["type"], "image");
        assert!(v.get("_images").is_none());
        let mut sans = json!({ "captures": [{ "id": 1 }] });
        let avant = sans.clone();
        assert!(separer_images(&mut sans).is_empty());
        assert_eq!(sans, avant);
        assert!(separer_images(&mut json!("texte")).is_empty());
    }

    /// Une IA connectée cherche dans la bibliothèque Verse de son studio, puis lit un module (#85).
    /// #307 : une miniature dont le texte contient « AFK XP » est refusée avec la raison, avant tout dessin.
    #[tokio::test]
    async fn miniature_mots_interdits() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'IA', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "IA".into(),
            sid: String::new(),
        };
        let e = call(
            &st,
            &u,
            mid,
            "compose_thumbnail",
            json!({ "title": "AFK XP Map", "capture": 1 }),
        )
        .await
        .unwrap_err();
        let t = format!("{e:?}");
        assert!(
            t.contains("AFK") && t.contains("XP") && t.contains("Epic"),
            "{t}"
        );
        let k = call(
            &st,
            &u,
            mid,
            "get_thumbnail_kit",
            json!({ "keywords": "guess" }),
        )
        .await
        .unwrap();
        assert!(
            k["items"].as_array().unwrap().is_empty()
                && k["rules"].as_str().unwrap().contains("jamais")
        );
    }

    #[tokio::test]
    async fn bibliotheque_par_mcp() {
        let st = crate::test_state().await;
        let sid: i64 =
            sqlx::query_scalar("INSERT INTO studios (name) VALUES ('Studio') RETURNING id")
                .fetch_one(&st.db)
                .await
                .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'Map') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'IA', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let id: i64 = sqlx::query_scalar("INSERT INTO verse_modules (studio_id, name, category, content) VALUES (?, 'Banque de pièces', 'economie', 'banque := class:') RETURNING id")
            .bind(sid)
            .fetch_one(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "IA".into(),
            sid: String::new(),
        };
        let r = call(&st, &u, mid, "search_library", json!({ "query": "pièces" }))
            .await
            .unwrap();
        assert!(r.as_array().unwrap().iter().any(|m| m["id"] == id));
        // Catégorie sans aucun module (HUD a maintenant le module de POP, #88).
        let r = call(
            &st,
            &u,
            mid,
            "search_library",
            json!({ "category": "interface" }),
        )
        .await
        .unwrap();
        assert_eq!(r.as_array().unwrap().len(), 0);
        let m = call(&st, &u, mid, "get_library_module", json!({ "id": id }))
            .await
            .unwrap();
        assert_eq!(m["content"], "banque := class:");
        assert!(
            READ_TOOLS.contains(&"search_library") && READ_TOOLS.contains(&"get_library_module")
        );
    }
}

#[cfg(test)]
mod tests_pose {
    use super::*;

    /// #742 : 50 acteurs supprimés en un seul delete_actors → une seule action, faite sans validation (#1034).
    /// #1103 : map 100 % custom par défaut ; les outils qui posent des pièces Fortnite refusent, avec le chemin du
    /// réglage ; les formes de base et les meshes importés restent permis ; aucun outil MCP n'ouvre l'option.
    #[tokio::test]
    async fn cent_pour_cent_custom_par_defaut() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'Yanis', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'owner')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let refus = |r: Result<Value, AppError>| {
            let e = format!("{:?}", r.unwrap_err());
            assert!(e.contains("100 % custom"), "{e}");
            assert!(e.contains("Réglages → Map"), "{e}");
        };
        refus(
            call(&st, &u, mid, "scatter_props", json!({ "props": ["/Game/A/B.B_C"], "center": [0, 0, 0], "radius": 500, "count": 3 }))
                .await,
        );
        refus(
            call(
                &st,
                &u,
                mid,
                "place_mesh",
                json!({ "mesh": "/Game/Props/Barque.Barque" }),
            )
            .await,
        );
        refus(
            call(
                &st,
                &u,
                mid,
                "set_style_brief",
                json!({ "mode": "fortnite" }),
            )
            .await,
        );
        // Formes de base (blockout) et meshes importés dans le projet : permis.
        call(&st, &u, mid, "place_mesh", json!({ "shape": "cube" }))
            .await
            .unwrap();
        call(
            &st,
            &u,
            mid,
            "place_mesh",
            json!({ "mesh": "/MonProjet/Blender/Ponton.Ponton" }),
        )
        .await
        .unwrap();
        // Aucun outil MCP ne parle de l'option : elle ne s'ouvre que par POP Forge (PATCH /api/maps/{id}).
        assert!(!tools().to_string().contains("fortnite_assets"));
        let f: i64 = sqlx::query_scalar("SELECT fortnite_assets FROM maps WHERE id = ?")
            .bind(mid)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(f, 0);
        // Option ouverte par l'humain et style Fortnite choisi : place_mesh d'un mesh Fortnite passe le contrôle du mode.
        sqlx::query("UPDATE maps SET fortnite_assets = 1 WHERE id = ?")
            .bind(mid)
            .execute(&st.db)
            .await
            .unwrap();
        call(
            &st,
            &u,
            mid,
            "set_style_brief",
            json!({ "mode": "fortnite" }),
        )
        .await
        .unwrap();
        call(
            &st,
            &u,
            mid,
            "place_mesh",
            json!({ "mesh": "/Game/Props/Barque.Barque" }),
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn suppression_par_lot_une_seule_action() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'Yanis', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let ids: Vec<String> = (1..=50).map(|i| format!("L.Herbe{i}")).collect();
        sqlx::query("INSERT OR IGNORE INTO uefn_state (map_id) VALUES (?)")
            .bind(mid)
            .execute(&st.db)
            .await
            .unwrap();
        let acteurs: Vec<Value> = ids
            .iter()
            .map(|i| json!({ "id": i, "name": i, "class": "StaticMeshActor", "location": [0, 0, 0] }))
            .collect();
        sqlx::query("UPDATE uefn_state SET actors = ? WHERE map_id = ?")
            .bind(json!(acteurs).to_string())
            .bind(mid)
            .execute(&st.db)
            .await
            .unwrap();
        let r = call(&st, &u, mid, "delete_actors", json!({ "ids": ids }))
            .await
            .unwrap();
        assert!(r.get("pending_approval").is_none(), "{r}");
        let (n, args): (i64, String) = sqlx::query_as(
            "SELECT COUNT(*), MAX(args) FROM uefn_actions WHERE map_id = ? AND action = 'actor_delete'",
        )
        .bind(mid)
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(
            n, 1,
            "une seule action pour tout le lot, sans validation (#1034)"
        );
        let v: Value = serde_json::from_str(&args).unwrap();
        assert_eq!(v["ids"].as_array().map(|a| a.len()), Some(50));
    }

    /// Poser un appareil (#81) : contrôles, journal, et annulation par une IA faite aussitôt (#1034).
    #[tokio::test]
    async fn poser_et_annuler() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'Yanis', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        // Sans asset ni modèle, ou avec une position invalide : refus.
        assert!(call(&st, &u, mid, "place_device", json!({})).await.is_err());
        assert!(call(
            &st,
            &u,
            mid,
            "place_device",
            json!({ "asset": "/Game/Bouton", "location": [1, 2] })
        )
        .await
        .is_err());
        assert!(
            call(&st, &u, mid, "place_device", json!({ "like": "L.Absent" }))
                .await
                .is_err()
        );
        // Pose valide : journalisée (en attente tant que le relais est absent).
        call(&st, &u, mid, "place_device", json!({ "asset": "/Game/Devices/Bouton", "name": "Bouton départ", "location": [0, 100, 0] }))
            .await
            .unwrap();
        let (id, resume): (i64, String) =
            sqlx::query_as("SELECT id, summary FROM uefn_actions WHERE action = 'actor_spawn'")
                .fetch_one(&st.db)
                .await
                .unwrap();
        assert_eq!(resume, "Pose : Bouton départ (Bouton)");
        // Pose réussie (comme après la réponse du relais) : l'annulation par l'IA se fait aussitôt (#1034).
        sqlx::query("UPDATE uefn_actions SET status = 'done', undo = ? WHERE id = ?")
            .bind(json!({ "action": "actor_delete", "args": { "ids": ["L.Bouton"] } }).to_string())
            .bind(id)
            .execute(&st.db)
            .await
            .unwrap();
        sqlx::query("UPDATE uefn_state SET actors = ? WHERE map_id = ?")
            .bind(json!([{ "id": "L.Bouton", "name": "Bouton départ", "class": "BP_Bouton", "location": [0, 100, 0] }, { "id": "L.Prop1", "name": "Prop 1", "class": "StaticMeshActor", "location": [0, 0, 0] }, { "id": "L.Verrou", "name": "Verrou", "class": "StaticMeshActor", "location": [0, 0, 0] }, { "id": "L.Prop2", "name": "Prop 2", "class": "StaticMeshActor", "location": [10, 0, 0] }]).to_string())
            .bind(mid)
            .execute(&st.db)
            .await
            .unwrap();
        let r = call(&st, &u, mid, "undo_action", json!({ "id": id }))
            .await
            .unwrap();
        assert!(
            r.get("pending_approval").is_none(),
            "annulation immédiate : {r}"
        );
        let retrait: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM uefn_actions WHERE map_id = ? AND action = 'actor_delete' AND args LIKE '%L.Bouton%'",
        )
        .bind(mid)
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(retrait, 1, "l'appareil posé est retiré aussitôt");
        let r = call(
            &st,
            &u,
            mid,
            "delete_actors",
            json!({ "ids": ["L.Prop1", "L.Prop2"] }),
        )
        .await
        .unwrap();
        assert!(
            r.get("pending_approval").is_none(),
            "suppression immédiate : {r}"
        );
        let (resume, undo): (String, String) = sqlx::query_as(
            "SELECT summary, undo FROM uefn_actions WHERE map_id = ? AND action = 'actor_delete' AND source = 'mcp' ORDER BY id DESC LIMIT 1",
        )
        .bind(mid)
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(resume, "Suppression : Prop 1, Prop 2");
        assert!(
            undo.contains("actor_restore") && undo.contains("Prop 2"),
            "restaurable : {undo}"
        );
        let attente: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM approvals WHERE map_id = ?")
            .bind(mid)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(attente, 0, "aucune demande de validation (#1034)");
        // Un acteur verrouillé dans Lore par un autre membre reste refusé.
        sqlx::query("UPDATE uefn_state SET locks = ? WHERE map_id = ?")
            .bind(json!([{ "target": "L.Verrou", "by": "autre@a.fr" }]).to_string())
            .bind(mid)
            .execute(&st.db)
            .await
            .unwrap();
        assert!(call(
            &st,
            &u,
            mid,
            "delete_actors",
            json!({ "ids": ["L.Verrou"] })
        )
        .await
        .is_err());
    }
}

#[cfg(test)]
mod tests_session {
    use super::*;

    async fn monde() -> (AppState, AuthUser, i64) {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'IA', 'x') RETURNING id",
        )
        .fetch_one(&st.db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "IA".into(),
            sid: String::new(),
        };
        (st, u, mid)
    }

    /// Sans UEFN : refus clair, rien n'est mis en attente ni envoyé (#82).
    #[tokio::test]
    async fn session_sans_uefn() {
        let (st, u, mid) = monde().await;
        for outil in ["start_session", "stop_session"] {
            match call(&st, &u, mid, outil, json!({})).await {
                Err(AppError::Conflict(m)) => assert!(m.contains("UEFN n’est pas connecté"), "{m}"),
                _ => panic!("{outil} devait être refusé sans UEFN"),
            }
        }
        assert!(call(&st, &u, mid, "session_output", json!({}))
            .await
            .is_err());
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM uefn_actions")
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(n, 0, "rien ne doit être mis en attente");
        assert!(READ_TOOLS.contains(&"session_output"));
        let noms: Vec<String> = tools()
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        for t in ["start_session", "stop_session", "session_output"] {
            assert!(noms.iter().any(|n| n == t), "outil MCP {t} manquant");
        }
    }

    /// Une erreur de compilation reçoit la fiche d'aide du moteur local quand une règle s'applique.
    #[tokio::test]
    async fn aide_sur_erreur() {
        let (st, _, mid) = monde().await;
        sqlx::query(
            "INSERT INTO verse_files (map_id, path, content, sha) VALUES (?, 'Content/jeu.verse', ?, 'x')",
        )
        .bind(mid)
        .bind("jeu := class(creative_device):\n    OnBegin<override>()<suspends>:void =\n        Print(\"Bonjour\"\n")
        .execute(&st.db)
        .await
        .unwrap();
        let mut r = json!({ "diagnostics": [{ "path": "Content/jeu.verse", "line": 3, "code": "3100", "message": "expected ')'" }] });
        aide_compilation(&st, mid, &mut r).await;
        assert!(
            r["aide"]["Content/jeu.verse"]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "{r}"
        );
    }
}

#[cfg(test)]
mod tests_import {
    use super::*;

    /// Importer un fichier (#90) : contrôles, journal, et annulation par une IA soumise à un humain.
    #[tokio::test]
    async fn importer_et_annuler() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'Yanis', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        for mauvais in [
            json!({}),
            json!({ "local_path": "C:/x/outil.exe" }),
            json!({ "local_path": "C:/x/arbre.fbx", "folder": "../../Windows" }),
        ] {
            assert!(
                call(&st, &u, mid, "import_asset", mauvais.clone())
                    .await
                    .is_err(),
                "{mauvais}"
            );
        }
        call(
            &st,
            &u,
            mid,
            "import_asset",
            json!({ "local_path": "C:\\Assets\\arbre.fbx", "folder": "/Projet/Decor" }),
        )
        .await
        .unwrap();
        let (id, resume): (i64, String) =
            sqlx::query_as("SELECT id, summary FROM uefn_actions WHERE action = 'asset_import'")
                .fetch_one(&st.db)
                .await
                .unwrap();
        assert_eq!(resume, "Import : arbre.fbx → /Projet/Decor");
        sqlx::query("UPDATE uefn_actions SET status = 'done', undo = ? WHERE id = ?")
            .bind(
                json!({ "action": "asset_delete", "args": { "paths": ["/Projet/Decor/arbre"] } })
                    .to_string(),
            )
            .bind(id)
            .execute(&st.db)
            .await
            .unwrap();
        let r = call(&st, &u, mid, "undo_action", json!({ "id": id }))
            .await
            .unwrap();
        assert!(r.get("pending_approval").is_none(), "{r}");
        let retrait: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM uefn_actions WHERE map_id = ? AND action = 'asset_delete'",
        )
        .bind(mid)
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(
            retrait, 1,
            "les assets importés sont retirés aussitôt (#1034)"
        );
    }
}

#[cfg(test)]
mod tests_materiau {
    use super::*;

    /// build_material (#1310) : forme vérifiée, journal, et `replace` seulement sur un matériau créé par POP, dont
    /// l'annulation reconstruit la version d'avant.
    #[tokio::test]
    async fn construire_et_reconstruire() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'Yanis', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let v1 = json!({
            "name": "M_Herbe",
            "nodes": [{ "id": "t", "type": "Time" }, { "id": "s", "type": "Sine", "props": { "Period": 6.283185 } }],
            "links": [{ "from": "t", "to": "s.Input" }],
            "outputs": { "WorldPositionOffset": "s" },
            "task": 98
        });
        let mut sans_type = v1.clone();
        sans_type["nodes"][0]["type"] = json!("");
        assert!(call(&st, &u, mid, "build_material", sans_type)
            .await
            .is_err());
        call(&st, &u, mid, "build_material", v1.clone())
            .await
            .unwrap();
        let (id, resume, args): (i64, String, String) = sqlx::query_as(
            "SELECT id, summary, args FROM uefn_actions WHERE action = 'material_build'",
        )
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(resume, "Matériau M_Herbe : 2 nodes, 1 liens, 1 entrée(s)");
        assert!(!args.contains("\"task\""), "{args}");
        // Rien de construit par POP sous ce nom (l'action est encore en attente) : pas de reconstruction.
        let mut v2 = v1.clone();
        v2["replace"] = json!(true);
        v2["nodes"][1]["props"]["Period"] = json!(1.0);
        let e = call(&st, &u, mid, "build_material", v2.clone())
            .await
            .unwrap_err();
        assert!(
            format!("{e:?}").contains("n’a pas été créé par POP"),
            "{e:?}"
        );
        sqlx::query("UPDATE uefn_actions SET status = 'done' WHERE id = ?")
            .bind(id)
            .execute(&st.db)
            .await
            .unwrap();
        call(&st, &u, mid, "build_material", v2).await.unwrap();
        let (resume, undo): (String, String) = sqlx::query_as(
            "SELECT summary, undo FROM uefn_actions WHERE action = 'material_build' ORDER BY id DESC LIMIT 1",
        )
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert!(resume.ends_with("(reconstruit sur place)"), "{resume}");
        let undo: Value = serde_json::from_str(&undo).unwrap();
        assert_eq!(undo["action"], "material_build");
        assert_eq!(undo["args"]["replace"], json!(true));
        assert_eq!(
            undo["args"]["nodes"][1]["props"]["Period"],
            json!(6.283185),
            "l'annulation remet la version d'avant"
        );
    }
}

#[cfg(test)]
mod tests_checkin {
    use super::*;

    /// Critère 4 (#127) : après `lore_checkin "#N …"` par l'agent qui a réservé la tâche, `set_task_status done`
    /// passe sans redemander le message. Un autre agent, ou un check-in d'une autre tâche, ne suffit pas.
    #[tokio::test]
    async fn checkin_de_l_agent_repris() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'IA', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "ia@a.fr".into(),
            name: "IA".into(),
            sid: String::new(),
        };
        let jeton = |nom: &'static str| {
            let st = st.clone();
            async move {
                sqlx::query_scalar::<_, i64>("INSERT INTO api_tokens (user_id, map_id, name, token_hash, kind) VALUES (?, ?, ?, ?, 'claude_code') RETURNING id")
                    .bind(uid).bind(mid).bind(nom).bind(format!("h-{nom}")).fetch_one(&st.db).await.unwrap()
            }
        };
        let (a, b) = (jeton("Claude").await, jeton("Codex").await);
        // create_task avec uefn : la tâche est marquée.
        let r = call_as(
            &st,
            &u,
            mid,
            Some(a),
            "create_task",
            json!({ "title": "Poser les spawns", "uefn": true }),
        )
        .await
        .unwrap();
        let n = r["number"].as_i64().unwrap();
        // #182 : create_task avec lot range la tâche ; set_task_lot la déplace.
        let r = call_as(
            &st,
            &u,
            mid,
            Some(a),
            "create_task",
            json!({ "title": "Couper l'herbe", "lot": "Herbe" }),
        )
        .await
        .unwrap();
        let m = r["number"].as_i64().unwrap();
        let lot = |num: i64| {
            let st = st.clone();
            async move {
                sqlx::query_scalar::<_, String>(
                    "SELECT lot FROM tasks WHERE map_id = ? AND number = ?",
                )
                .bind(mid)
                .bind(num)
                .fetch_one(&st.db)
                .await
                .unwrap()
            }
        };
        assert_eq!(lot(m).await, "Herbe");
        call_as(
            &st,
            &u,
            mid,
            Some(a),
            "set_task_lot",
            json!({ "number": m, "lot": "Terrains" }),
        )
        .await
        .unwrap();
        assert_eq!(lot(m).await, "Terrains");
        call_as(&st, &u, mid, Some(a), "claim_task", json!({ "number": n }))
            .await
            .unwrap();
        let fini = |agent: i64| {
            let (st, u) = (st.clone(), u.clone());
            async move {
                call_as(
                    &st,
                    &u,
                    mid,
                    Some(agent),
                    "set_task_status",
                    json!({ "number": n, "status": "done" }),
                )
                .await
            }
        };
        // Sans check-in : refus clair.
        match fini(a).await {
            Err(AppError::Conflict(m)) => assert!(m.contains("check-in Lore"), "{m}"),
            _ => panic!("la tâche UEFN devait être refusée sans check-in"),
        }
        // Check-ins archivés (comme le fait `exec` après lore_checkin) : un d'une autre tâche, un d'un autre agent.
        let archive = |agent: i64, msg: String| {
            let st = st.clone();
            async move {
                sqlx::query("INSERT INTO uefn_actions (map_id, user_id, source, action, args, summary, status, agent_id) VALUES (?, ?, 'mcp', 'lore_checkin', ?, 'Archivage Lore', 'done', ?)")
                    .bind(mid).bind(uid).bind(json!({ "message": msg }).to_string()).bind(agent)
                    .execute(&st.db).await.unwrap();
            }
        };
        archive(a, format!("#{}0 autre tâche", n)).await;
        archive(b, format!("#{n} fait par un autre agent")).await;
        assert!(
            fini(a).await.is_err(),
            "ni #N0 ni le check-in d'un autre agent ne comptent"
        );
        // #699 : end_session refusé tant que la tâche UEFN réservée est en cours ; elle reste réservée.
        match crate::agents::terminer(&st, a, Some(mid)).await {
            Err(AppError::Conflict(m)) => {
                assert!(
                    m.contains("lore_checkin") && m.contains("release_task"),
                    "{m}"
                )
            }
            r => panic!("end_session devait être refusé : {r:?}"),
        }
        let reservee: Option<i64> =
            sqlx::query_scalar("SELECT task_id FROM api_tokens WHERE id = ?")
                .bind(a)
                .fetch_one(&st.db)
                .await
                .unwrap();
        assert!(reservee.is_some());
        archive(a, format!("#{n} spawns posés")).await;
        fini(a).await.unwrap();
        // Tâche faite : end_session passe.
        crate::agents::terminer(&st, a, Some(mid)).await.unwrap();
        // Tâche non UEFN en cours : end_session la libère comme avant.
        call_as(&st, &u, mid, Some(b), "claim_task", json!({ "number": m }))
            .await
            .unwrap();
        let r = crate::agents::terminer(&st, b, Some(mid)).await.unwrap();
        assert!(r["message"].as_str().unwrap().contains("libérée"), "{r}");
        let what: Vec<String> = sqlx::query_scalar("SELECT e.what FROM task_events e JOIN tasks t ON t.id = e.task_id WHERE t.map_id = ? AND t.number = ?")
            .bind(mid)
            .bind(n)
            .fetch_all(&st.db)
            .await
            .unwrap();
        assert!(
            what.contains(&format!("Check-in Lore : #{n} spawns posés")),
            "{what:?}"
        );
    }
}

#[cfg(test)]
mod tests_dependances {
    /// #160 : l'IA lit ce qu'est une dépendance dans la description de create_task.
    #[test]
    fn create_task_definit_une_dependance() {
        let tools = super::tools();
        let t = tools
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "create_task")
            .unwrap();
        let d = t["description"].as_str().unwrap();
        assert!(d.contains("ni faite ni testée"), "{d}");
        assert!(d.contains("découvre"), "{d}");
    }
}

/// Réglages de l'île rendus à l'IA (#148) : valeurs permises seulement pour les noms demandés (la liste complète
/// en compte des centaines).
/// Réglages de l'île lus par catégorie, ou nom par nom (#1094) : UEFN 44.00 refuse la liste complète.
async fn lire_reglages_ile<'a>(
    st: &AppState,
    o: &impl Fn() -> Origin<'a>,
    category: &str,
    names: &[String],
) -> Result<Value, AppError> {
    if !category.is_empty() || names.is_empty() {
        return exec(st, o(), "island_settings", json!({ "category": category })).await;
    }
    let mut out = json!({ "id": "", "settings": [] });
    for n in names {
        let r = exec(st, o(), "island_settings", json!({ "filter": n })).await?;
        out["id"] = r["id"].clone();
        for x in r["settings"].as_array().into_iter().flatten() {
            if x["name"].as_str() == Some(n.as_str()) {
                out["settings"].as_array_mut().unwrap().push(x.clone());
            }
        }
    }
    Ok(out)
}

/// Options d'un appareil classique pour une IA (#1094) : ce qu'il faut pour écrire juste avec update_actors.
/// Une page de `list_actors` (#1266) : `offset` (0 par défaut) et `limit` (1 à 300, 300 par défaut) ; `total` et
/// `tronque` disent s'il reste des acteurs après cette page, et `suite` comment les lire.
fn page_acteurs(tous: &[&Value], a: &Value) -> Value {
    let total = tous.len();
    let offset = a["offset"].as_u64().unwrap_or(0) as usize;
    let limit = a["limit"].as_u64().unwrap_or(300).clamp(1, 300) as usize;
    let list: Vec<Value> = tous
        .iter()
        .skip(offset)
        .take(limit)
        .map(|x| json!({ "id": x["id"], "name": x["name"], "type": x["type"], "class": x["class"], "folder": x["folder"], "tags": x["tags"], "verse_tags": x["verse_tags"] }))
        .collect();
    let fin = offset.saturating_add(list.len());
    let tronque = fin < total;
    let mut r = json!({ "count": list.len(), "total": total, "offset": offset, "tronque": tronque, "actors": list });
    if tronque {
        r["suite"] = json!(format!(
            "Liste coupée : acteurs {} à {} sur {total}. La suite : list_actors avec offset: {fin} (même query).",
            offset + 1,
            fin
        ));
    }
    r
}

/// Identifiants (textes) contenus dans une valeur de réglage, sous-objets et tableaux compris (#1323).
fn ids_dans(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => {
            if !out.contains(s) {
                out.push(s.clone())
            }
        }
        Value::Array(l) => l.iter().for_each(|x| ids_dans(x, out)),
        Value::Object(m) => {
            if let Some(s) = m.get("refPath").and_then(|x| x.as_str()) {
                ids_dans(&json!(s), out)
            } else {
                m.values().for_each(|x| ids_dans(x, out))
            }
        }
        _ => {}
    }
}

/// Chemins des réglages de `props` qui visent `cible` (#1323) : « BoutonRobotAchat », « Terrains[0].Boutons[1] ».
fn chemins_vers(props: &Value, cible: &str) -> Vec<String> {
    fn walk(v: &Value, cible: &str, chemin: String, out: &mut Vec<String>) {
        match v {
            Value::String(s) if s == cible => out.push(chemin),
            Value::Array(l) => {
                for (i, x) in l.iter().enumerate() {
                    walk(x, cible, format!("{chemin}[{i}]"), out)
                }
            }
            Value::Object(m) => {
                if m.get("refPath").and_then(|x| x.as_str()) == Some(cible) {
                    out.push(chemin);
                    return;
                }
                for (k, x) in m {
                    let c = if chemin.is_empty() {
                        k.clone()
                    } else {
                        format!("{chemin}.{k}")
                    };
                    walk(x, cible, c, out)
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    walk(props, cible, String::new(), &mut out);
    out
}

/// Pour chaque cible, les réglages @editable des appareils Verse du niveau qui la visent (#1323) :
/// `{ cible: [{ device_id, device, field }] }`. Lus dans UEFN (30 appareils Verse au plus) ; un appareil illisible est
/// sauté.
async fn liens_vers(
    st: &AppState,
    mid: i64,
    uid: i64,
    acteurs: &[Value],
    cibles: &[String],
) -> Value {
    let mut out = json!({});
    for c in cibles {
        out[c] = json!([]);
    }
    for d in acteurs
        .iter()
        .filter(|x| x["type"] == "verse_device")
        .take(30)
    {
        let Ok(r) = crate::uefn::relay_call(
            st,
            mid,
            uid,
            "actor_props",
            &json!({ "id": d["id"], "name": d["name"] }),
            45,
        )
        .await
        else {
            continue;
        };
        for c in cibles {
            if d["id"].as_str() == Some(c.as_str()) {
                continue;
            }
            for f in chemins_vers(&r["props"], c) {
                if let Some(l) = out[c].as_array_mut() {
                    l.push(json!({ "device_id": d["id"], "device": d["name"], "field": f }));
                }
            }
        }
    }
    out
}

/// Tableaux @editable après `props_add` / `props_remove` (#1323) : `{ nom: [ids] }` ajoutés (sans doublon) ou retirés
/// de la valeur actuelle lue dans UEFN. Un réglage absent ou qui n'est pas un tableau est refusé.
fn tableaux_modifies(actuel: &Value, ajout: &Value, retrait: &Value) -> Result<Value, AppError> {
    let mut out = json!({});
    for (src, ajoute) in [(ajout, true), (retrait, false)] {
        for (k, v) in src.as_object().into_iter().flatten() {
            let base = if out[k].is_array() {
                out[k].clone()
            } else {
                actuel[k].clone()
            };
            let mut l = base.as_array().cloned().ok_or_else(|| {
                bad(format!("« {k} » n'est pas un tableau @editable de cet appareil (get_actor pour voir ses réglages)."))
            })?;
            let elems: Vec<Value> = match v {
                Value::Array(a) => a.clone(),
                x => vec![x.clone()],
            };
            for e in elems {
                if ajoute {
                    if !l.contains(&e) {
                        l.push(e);
                    }
                } else {
                    l.retain(|x| x != &e);
                }
            }
            out[k] = json!(l);
        }
    }
    Ok(out)
}

fn options_view(id: &str, list: &Value, detail: bool) -> Value {
    let out: Vec<Value> = list
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| {
            let mut v = json!({ "name": o["name"], "label": o["displayName"], "category": o["category"], "value": o["currentValue"], "value_label": o["currentLabel"], "active": o["bIsActive"] });
            let permises: Vec<Value> = o["allowedValues"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| x["value"].clone())
                .collect();
            if !permises.is_empty() {
                v["allowed"] = json!(permises);
            } else if o["minValue"].as_str().is_some_and(|m| !m.is_empty()) {
                v["min"] = o["minValue"].clone();
                v["max"] = o["maxValue"].clone();
            }
            // #1304 : trop de valeurs pour la liste complète (ResetDelay : 118) ; une lecture filtrée les donne.
            if permises.is_empty() && o["numAllowedValues"].as_u64().unwrap_or(0) > 0 {
                v["num_allowed"] = o["numAllowedValues"].clone();
                v["allowed_hint"] = json!(format!(
                    "{} valeurs permises : get_device_options avec filter: \"{}\" pour les lire (format exact, ex. 0.25).",
                    o["numAllowedValues"], o["name"].as_str().unwrap_or("")
                ));
            }
            if detail {
                v["description"] = o["description"].clone();
            }
            v
        })
        .collect();
    json!({ "device": id, "count": out.len(), "options": out })
}

fn island_view(r: &Value, names: &[String]) -> Value {
    let list = r["settings"].as_array().cloned().unwrap_or_default();
    let out: Vec<Value> = list
        .iter()
        .filter(|o| names.is_empty() || names.iter().any(|n| o["name"].as_str() == Some(n.as_str())))
        .map(|o| {
            let mut v = json!({ "name": o["name"], "label": o["displayName"], "value": o["currentValue"], "value_label": o["currentLabel"] });
            if !names.is_empty() {
                v["description"] = o["description"].clone();
                v["allowed"] = json!(o["allowedValues"].as_array().cloned().unwrap_or_default().iter().map(|x| x["value"].clone()).collect::<Vec<_>>());
            }
            v
        })
        .collect();
    json!({ "device": r["id"], "count": out.len(), "settings": out })
}

/// Vérifie les réglages demandés contre ceux d'UEFN (#148) : nom connu, valeur permise (valeur ou libellé).
/// Rend l'acteur, les options à envoyer et leurs valeurs actuelles.
fn island_check(
    r: &Value,
    wanted: &serde_json::Map<String, Value>,
) -> Result<(String, Value, Vec<(String, Value)>), AppError> {
    let id = r["id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("Aucun appareil « Réglages de l’île » dans le niveau."))?
        .to_string();
    let list = r["settings"].as_array().cloned().unwrap_or_default();
    let mut options = json!({});
    let mut current = vec![];
    for (k, v) in wanted {
        let o = list
            .iter()
            .find(|o| o["name"].as_str() == Some(k.as_str()))
            .ok_or_else(|| {
                bad(format!(
                    "Réglage de l’île inconnu : « {k} » (voir get_island_settings)."
                ))
            })?;
        let txt = match v {
            Value::String(s) => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => return Err(bad(format!("{k} : valeur texte ou nombre attendue."))),
        };
        let allowed = o["allowedValues"].as_array().cloned().unwrap_or_default();
        let value = if allowed.is_empty() {
            txt.clone()
        } else {
            allowed
                .iter()
                .find(|a| {
                    a["value"].as_str() == Some(txt.as_str())
                        || a["label"]
                            .as_str()
                            .map(|l| l.eq_ignore_ascii_case(&txt))
                            .unwrap_or(false)
                })
                .and_then(|a| a["value"].as_str().map(String::from))
                .ok_or_else(|| {
                    let ex: Vec<String> = allowed
                        .iter()
                        .take(12)
                        .filter_map(|a| a["label"].as_str().map(String::from))
                        .collect();
                    bad(format!(
                        "{k} : valeur « {txt} » refusée. Valeurs permises : {}{}.",
                        ex.join(", "),
                        if allowed.len() > 12 { "…" } else { "" }
                    ))
                })?
        };
        options[k] = json!(value);
        current.push((k.clone(), o["currentValue"].clone()));
    }
    Ok((id, options, current))
}

#[cfg(test)]
pub(crate) mod tests_compte {
    //! #145 : un jeton MCP par compte, map de travail choisie par list_maps / use_map.
    use super::*;

    struct Monde {
        st: AppState,
        uid: i64,
        perso: i64,
        equipe: i64,
        sid_equipe: i64,
        autre: i64,
    }

    impl Monde {
        async fn perso_studio(&self) -> i64 {
            q(
                &self.st,
                &format!("SELECT studio_id FROM maps WHERE id = {}", self.perso),
            )
            .await
        }
    }

    async fn q(st: &AppState, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string()))
            .fetch_one(&st.db)
            .await
            .unwrap()
    }

    async fn monde() -> Monde {
        let st = crate::test_state().await;
        let uid = q(&st, "INSERT INTO users (email, name, password_hash) VALUES ('ia@a.fr', 'Yanis', 'x') RETURNING id").await;
        let intrus = q(&st, "INSERT INTO users (email, name, password_hash) VALUES ('b@a.fr', 'Bob', 'x') RETURNING id").await;
        let sp = q(
            &st,
            "INSERT INTO studios (name, personal) VALUES ('Perso', 1) RETURNING id",
        )
        .await;
        let se = q(
            &st,
            "INSERT INTO studios (name) VALUES ('Equipe') RETURNING id",
        )
        .await;
        let sa = q(
            &st,
            "INSERT INTO studios (name) VALUES ('Ailleurs') RETURNING id",
        )
        .await;
        for (s, u, r) in [
            (sp, uid, "owner"),
            (se, uid, "member"),
            (sa, intrus, "owner"),
        ] {
            sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, ?)")
                .bind(s)
                .bind(u)
                .bind(r)
                .execute(&st.db)
                .await
                .unwrap();
        }
        let map = |s: i64, n: &'static str| {
            let st = st.clone();
            async move {
                let m: i64 = sqlx::query_scalar(
                    "INSERT INTO maps (studio_id, name) VALUES (?, ?) RETURNING id",
                )
                .bind(s)
                .bind(n)
                .fetch_one(&st.db)
                .await
                .unwrap();
                sqlx::query("INSERT INTO tasks (map_id, number, title) VALUES (?, 1, ?)")
                    .bind(m)
                    .bind(format!("Tâche de {n}"))
                    .execute(&st.db)
                    .await
                    .unwrap();
                m
            }
        };
        Monde {
            perso: map(sp, "Solo").await,
            equipe: map(se, "GrassCutter").await,
            autre: map(sa, "Secrète").await,
            sid_equipe: se,
            st,
            uid,
        }
    }

    /// Appel MCP complet (comme une IA) : jeton dans l'en-tête, réponse JSON-RPC.
    pub(crate) async fn mcp_call(
        st: &AppState,
        token: &str,
        name: &str,
        args: Value,
    ) -> (bool, String) {
        let mut h = HeaderMap::new();
        h.insert("authorization", format!("Bearer {token}").parse().unwrap());
        let r = mcp(
            State(st.clone()),
            h,
            axum::extract::Query(McpQ { token: None }),
            Json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })),
        )
        .await;
        let b = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        let v: Value = serde_json::from_slice(&b).unwrap();
        (
            v["result"]["isError"].as_bool().unwrap_or(true),
            v["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or("")
                .to_string(),
        )
    }

    async fn jeton(m: &Monde, map: Option<i64>, scope: &str) -> String {
        let t = format!("pop_test_{}", random_token());
        sqlx::query("INSERT INTO api_tokens (user_id, map_id, name, token_hash, scope) VALUES (?, ?, 'IA', ?, ?)")
            .bind(m.uid)
            .bind(map)
            .bind(sha256_hex(&t))
            .bind(scope)
            .execute(&m.st.db)
            .await
            .unwrap();
        t
    }

    /// #1177 : un agent n'écrit (Verse ou niveau) que pour la tâche qu'il tient ; jamais pour celle d'un autre agent.
    #[tokio::test]
    async fn ecriture_reservee_a_la_tache_tenue() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "write").await;
        let ag: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        let ecrire = |n: Option<i64>| {
            let st = m.st.clone();
            let t = t.clone();
            async move {
                let mut a = json!({ "path": "Content/herbe.verse", "content": "# herbe" });
                if let Some(n) = n {
                    a["task"] = json!(n);
                }
                mcp_call(&st, &t, "write_verse_file", a).await
            }
        };

        // Critère 1 : sans tâche tenue, ni Verse ni niveau.
        let (err, txt) = ecrire(None).await;
        assert!(err && txt.contains("aucune tâche en cours"), "{txt}");
        let (err, txt) = mcp_call(&m.st, &t, "delete_actors", json!({ "ids": ["a"] })).await;
        assert!(err && txt.contains("aucune tâche en cours"), "{txt}");

        // Critère 4 : lectures, compilation et session de test restent permises.
        for (outil, args) in [
            ("list_verse_files", json!({})),
            ("compile_verse", json!({})),
            ("start_session", json!({})),
        ] {
            let (_, txt) = mcp_call(&m.st, &t, outil, args).await;
            assert!(!txt.contains("aucune tâche en cours"), "{outil} : {txt}");
        }

        // Critère 2 : la tâche #1, tenue par l'agent de Bea, est refusée avec son nom et celui de Bea.
        let bea = q(&m.st, "INSERT INTO users (email, name, password_hash) VALUES ('bea@a.fr', 'Bea', 'x') RETURNING id").await;
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(m.sid_equipe)
            .bind(bea)
            .execute(&m.st.db)
            .await
            .unwrap();
        let t1 = q(
            &m.st,
            &format!(
                "SELECT id FROM tasks WHERE map_id = {} AND number = 1",
                m.equipe
            ),
        )
        .await;
        sqlx::query("INSERT INTO api_tokens (user_id, map_id, name, token_hash, task_id, task_since, last_used) VALUES (?, ?, 'Claude · agent 1', 'bea', ?, datetime('now'), datetime('now'))")
            .bind(bea)
            .bind(m.equipe)
            .bind(t1)
            .execute(&m.st.db)
            .await
            .unwrap();
        sqlx::query("UPDATE tasks SET status = 'doing' WHERE id = ?")
            .bind(t1)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, txt) = ecrire(Some(1)).await;
        assert!(
            err && txt.contains("tenue par l'agent « Claude · agent 1 » (Bea)"),
            "{txt}"
        );

        // Critère 3 : l'agent qui tient sa tâche écrit normalement (le refus ne vient plus de #1177).
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Herbe", "claim": true }),
        )
        .await;
        assert!(!err, "{txt}");
        let n = q(
            &m.st,
            &format!("SELECT t.number FROM api_tokens a JOIN tasks t ON t.id = a.task_id WHERE a.id = {ag}"),
        )
        .await;
        for tache in [None, Some(n)] {
            let (_, txt) = ecrire(tache).await;
            assert!(
                !txt.contains("aucune tâche en cours") && !txt.contains("tenue par l'agent"),
                "{txt}"
            );
        }
        // Mais toujours pas pour la tâche de Bea.
        let (err, txt) = ecrire(Some(1)).await;
        assert!(err && txt.contains("(Bea)"), "{txt}");
    }

    /// #852 : un agent sans tâche crée la sienne et se la réserve (create_task claim) ; refus s'il en tient déjà une.
    #[tokio::test]
    async fn create_task_claim() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "write").await;
        let ag: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        // Critère 3 : sans tâche, save_progress cite create_task claim: true.
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "save_progress",
            json!({ "done": "Fontaine posée" }),
        )
        .await;
        assert!(err && msg.contains("create_task claim: true"), "{msg}");
        // Une dépendance pas faite : refus, rien de créé.
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Bancs", "claim": true, "depends_on": [1] }),
        )
        .await;
        assert!(err && msg.contains("#1"), "{msg}");
        // Critère 1 : créée, en cours, réservée à l'agent ; save_progress passe juste après.
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Place de la fontaine", "claim": true }),
        )
        .await;
        assert!(
            !err && msg.contains("#2") && msg.contains("réservée"),
            "{msg}"
        );
        let (status, origin, agent_id): (String, String, Option<i64>) = sqlx::query_as(
            "SELECT status, origin, agent_id FROM tasks WHERE map_id = ? AND number = 2",
        )
        .bind(m.equipe)
        .fetch_one(&m.st.db)
        .await
        .unwrap();
        assert_eq!(
            (status.as_str(), origin.as_str(), agent_id),
            ("doing", "ia", Some(ag))
        );
        let tenue: Option<i64> = sqlx::query_scalar(
            "SELECT t.number FROM api_tokens a JOIN tasks t ON t.id = a.task_id WHERE a.id = ?",
        )
        .bind(ag)
        .fetch_one(&m.st.db)
        .await
        .unwrap();
        assert_eq!(tenue, Some(2));
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "save_progress",
            json!({ "done": "Fontaine posée", "todo": "Bancs" }),
        )
        .await;
        assert!(!err, "{msg}");
        let (_, liste) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(liste.contains("\"agent\": \"IA\""), "{liste}");
        // Critère 2 : déjà une tâche réservée → refus avec le message, aucune tâche créée.
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Autre", "claim": true }),
        )
        .await;
        assert!(
            err && msg.contains("Vous avez déjà la tâche #2") && msg.contains("release_task"),
            "{msg}"
        );
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE map_id = ?")
            .bind(m.equipe)
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        assert_eq!(n, 2);
        // Sans claim, rien ne change : la tâche est créée, à faire, sans réservation.
        let (err, _) = mcp_call(&m.st, &t, "create_task", json!({ "title": "Plus tard" })).await;
        assert!(!err);
        let st3: String =
            sqlx::query_scalar("SELECT status FROM tasks WHERE map_id = ? AND number = 3")
                .bind(m.equipe)
                .fetch_one(&m.st.db)
                .await
                .unwrap();
        assert_eq!(st3, "todo");
    }

    /// #1370 : passer une tâche libre « en cours » la réserve, et save_progress passe juste après ; la tâche tenue par un
    /// autre agent est refusée avec son nom, sans changer de statut.
    #[tokio::test]
    async fn en_cours_reserve_la_tache() {
        let m = monde().await;
        let (a, b) = (
            jeton(&m, Some(m.equipe), "write").await,
            jeton(&m, Some(m.equipe), "write").await,
        );
        let id = |t: &str| {
            let (db, h) = (m.st.db.clone(), sha256_hex(t));
            async move {
                sqlx::query_scalar::<_, i64>("SELECT id FROM api_tokens WHERE token_hash = ?")
                    .bind(h)
                    .fetch_one(&db)
                    .await
                    .unwrap()
            }
        };
        let (ida, idb) = (id(&a).await, id(&b).await);
        sqlx::query("UPDATE api_tokens SET name = 'Agent A' WHERE id = ?")
            .bind(ida)
            .execute(&m.st.db)
            .await
            .unwrap();
        let tenue = |ag: i64| {
            let db = m.st.db.clone();
            async move {
                sqlx::query_as::<_, (Option<i64>, Option<String>)>(
                    "SELECT t.number, a.task_since FROM api_tokens a LEFT JOIN tasks t ON t.id = a.task_id WHERE a.id = ?",
                )
                .bind(ag)
                .fetch_one(&db)
                .await
                .unwrap()
            }
        };
        let statut = |n: i64| {
            let (db, mid) = (m.st.db.clone(), m.equipe);
            async move {
                sqlx::query_scalar::<_, String>(
                    "SELECT status FROM tasks WHERE map_id = ? AND number = ?",
                )
                .bind(mid)
                .bind(n)
                .fetch_one(&db)
                .await
                .unwrap()
            }
        };
        let doing = |n: i64| json!({ "number": n, "status": "doing" });
        for titre in ["Fontaine", "Bancs"] {
            let (err, msg) = mcp_call(&m.st, &a, "create_task", json!({ "title": titre })).await;
            assert!(!err, "{msg}");
        }
        // Critère 1 : en cours = réservée, et la note passe.
        let (err, msg) = mcp_call(&m.st, &a, "set_task_status", doing(2)).await;
        assert!(!err && msg.contains("réservée"), "{msg}");
        assert_eq!(tenue(ida).await.0, Some(2));
        assert_eq!(statut(2).await, "doing");
        let (err, msg) =
            mcp_call(&m.st, &a, "save_progress", json!({ "done": "Bassin posé" })).await;
        assert!(!err, "{msg}");
        // Redemandé sur sa propre tâche : la date de prise (check-in Lore) ne bouge pas.
        sqlx::query("UPDATE api_tokens SET task_since = '2026-01-01 00:00:00' WHERE id = ?")
            .bind(ida)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, msg) = mcp_call(&m.st, &a, "set_task_status", doing(2)).await;
        assert!(!err, "{msg}");
        assert_eq!(
            tenue(ida).await,
            (Some(2), Some("2026-01-01 00:00:00".into()))
        );
        // Critère 2 : tenue par un autre agent, refusée en le nommant, même mise en « bloquée ».
        for st in ["doing", "blocked"] {
            sqlx::query("UPDATE tasks SET status = ? WHERE map_id = ? AND number = 2")
                .bind(st)
                .bind(m.equipe)
                .execute(&m.st.db)
                .await
                .unwrap();
            let (err, msg) = mcp_call(&m.st, &b, "set_task_status", doing(2)).await;
            assert!(err && msg.contains("Agent A"), "{msg}");
            assert_eq!(statut(2).await, st);
        }
        assert_eq!(tenue(idb).await.0, None);
        assert_eq!(tenue(ida).await.0, Some(2));
        // Une tâche faite, rouverte par un agent, est réservée aussi.
        sqlx::query("UPDATE tasks SET status = 'done' WHERE map_id = ? AND number = 3")
            .bind(m.equipe)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, msg) = mcp_call(&m.st, &b, "set_task_status", doing(3)).await;
        assert!(!err, "{msg}");
        assert_eq!(
            (tenue(idb).await.0, statut(3).await.as_str()),
            (Some(3), "doing")
        );
    }

    /// #717 : list_tasks distingue l'agent qui tient la tâche (agent) de celui à qui elle est attribuée.
    #[tokio::test]
    async fn list_tasks_tenue_ou_attribuee() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "write").await;
        let ag: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        let nom: String = sqlx::query_scalar("SELECT name FROM api_tokens WHERE id = ?")
            .bind(ag)
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        let tid: i64 = sqlx::query_scalar("INSERT INTO tasks (map_id, number, title, status, agent_id) VALUES (?, 717, 'Orpheline', 'doing', ?) RETURNING id")
            .bind(m.equipe)
            .bind(ag)
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        let ligne = |txt: String| -> Value {
            let v: Value = serde_json::from_str(&txt).unwrap();
            v.as_array()
                .unwrap()
                .iter()
                .find(|x| x["number"] == 717)
                .cloned()
                .unwrap()
        };
        let (err, txt) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(!err, "{txt}");
        let l = ligne(txt);
        assert!(l["agent"].is_null(), "{l}");
        assert_eq!(l["assigned_agent"], json!(nom));
        sqlx::query("UPDATE api_tokens SET task_id = ? WHERE id = ?")
            .bind(tid)
            .bind(ag)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (_, txt) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert_eq!(ligne(txt)["agent"], json!(nom));
    }

    /// #464 : un message de l'humain arrive avec la réponse du prochain outil de l'IA, et passe à « lu » ;
    /// une clé « … · Forge » jamais connectée depuis plus de 10 minutes est retirée.
    #[tokio::test]
    async fn messages_joints_et_cles_jamais_connectees() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "write").await;
        let ag: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO agent_messages (map_id, agent_id, user_id, body) VALUES (?, ?, ?, 'Pose le pont rouge')")
            .bind(m.equipe)
            .bind(ag)
            .bind(m.uid)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, txt) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap_or(Value::Null);
        assert!(txt.contains("Pose le pont rouge"), "{txt}");
        assert!(
            v.is_null()
                || v.get("messages_de_votre_humain").is_some()
                || txt.contains("Messages de votre humain")
        );
        let lus: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM agent_messages WHERE agent_id = ? AND read_at IS NOT NULL",
        )
        .bind(ag)
        .fetch_one(&m.st.db)
        .await
        .unwrap();
        assert_eq!(lus, 1);
        // Pas deux fois.
        let (_, txt) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(!txt.contains("Pose le pont rouge"));
        // Clés de Forge : jamais connectée et ancienne → retirée ; récente ou déjà utilisée → gardée.
        for (nom, age, utilise) in [
            ("Codex · Forge", "-20 minutes", false),
            ("Claude Code · Forge", "-1 minutes", false),
            ("Codex · Forge", "-30 minutes", true),
        ] {
            sqlx::query("INSERT INTO api_tokens (user_id, map_id, name, token_hash, scope, created_at, last_used) VALUES (?, ?, ?, ?, 'write', datetime('now', ?), CASE WHEN ? THEN datetime('now') END)")
                .bind(m.uid)
                .bind(m.equipe)
                .bind(nom)
                .bind(random_token())
                .bind(age)
                .bind(utilise)
                .execute(&m.st.db)
                .await
                .unwrap();
        }
        assert_eq!(
            crate::agents::retirer_cles_jamais_connectees(&m.st, m.equipe)
                .await
                .unwrap(),
            1
        );
        let reste: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM api_tokens WHERE map_id = ? AND name LIKE '% · Forge'",
        )
        .bind(m.equipe)
        .fetch_one(&m.st.db)
        .await
        .unwrap();
        assert_eq!(reste, 2);
    }

    /// #353 : lire une autre map de l'utilisateur (lecture seule), refus identique pour une map interdite ou absente,
    /// aucun outil d'écriture sur l'autre map, appel noté dans le fil des deux maps.
    #[tokio::test]
    async fn lire_une_autre_map() {
        let m = monde().await;
        sqlx::query("INSERT INTO verse_files (map_id, path, content, sha) VALUES (?, 'Jeu/economie.verse', 'banque := class:', 'x')")
            .bind(m.perso)
            .execute(&m.st.db)
            .await
            .unwrap();
        let t = jeton(&m, Some(m.equipe), "write").await;
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "read_other_map",
            json!({ "map": m.perso, "what": "verse_file", "path": "Jeu/economie.verse" }),
        )
        .await;
        assert!(!err && txt.contains("banque := class:"), "{txt}");
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "read_other_map",
            json!({ "map": m.perso, "what": "verse_files" }),
        )
        .await;
        assert!(!err && txt.contains("Jeu/economie.verse"), "{txt}");
        // Studio dont il n'est pas membre et map inexistante : même réponse.
        let interdite = mcp_call(
            &m.st,
            &t,
            "read_other_map",
            json!({ "map": m.autre, "what": "tasks" }),
        )
        .await;
        let absente = mcp_call(
            &m.st,
            &t,
            "read_other_map",
            json!({ "map": 999_999, "what": "tasks" }),
        )
        .await;
        assert!(interdite.0 && absente.0);
        assert_eq!(interdite.1, absente.1);
        assert!(
            mcp_call(
                &m.st,
                &t,
                "read_other_map",
                json!({ "map": m.perso, "what": "write_page" })
            )
            .await
            .0
        );
        // Écriture : les outils ignorent la map donnée et n'agissent que sur la map de travail.
        let perso = format!("SELECT COUNT(*) FROM tasks WHERE map_id = {}", m.perso);
        let equipe = format!("SELECT COUNT(*) FROM tasks WHERE map_id = {}", m.equipe);
        let (avant_perso, avant_equipe) = (q(&m.st, &perso).await, q(&m.st, &equipe).await);
        let (err, _) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Essai", "map": m.perso }),
        )
        .await;
        assert!(!err);
        assert_eq!(q(&m.st, &perso).await, avant_perso);
        assert_eq!(q(&m.st, &equipe).await, avant_equipe + 1);
        assert!(
            !tools()
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["name"] != "read_other_map"
                    && x["name"] != "use_map"
                    && x["inputSchema"]["properties"].get("map").is_some()),
            "aucun outil d'écriture ne prend de map (use_map change seulement la map de travail)"
        );
        // Journal : l'appel figure dans le fil des deux maps.
        let fil = |map: i64| {
            format!(
                "SELECT COUNT(*) FROM agent_calls WHERE map_id = {map} AND tool = 'read_other_map'"
            )
        };
        assert!(q(&m.st, &fil(m.equipe)).await >= 2);
        assert!(q(&m.st, &fil(m.perso)).await >= 2);
        // Une IA en lecture seule peut aussi s'en servir.
        let lecture = jeton(&m, Some(m.equipe), "read").await;
        assert!(
            !mcp_call(
                &m.st,
                &lecture,
                "read_other_map",
                json!({ "map": m.perso, "what": "pages" })
            )
            .await
            .0
        );
    }

    /// #1137 : six tâches d'un autre membre, mieux classées (en retard), ne cachent plus la tâche de l'humain de l'agent :
    /// next_task filtre les tâches prenables avant de garder les 5 meilleures.
    #[tokio::test]
    async fn next_task_filtre_avant_les_5_meilleures() {
        let m = monde().await;
        sqlx::query("DELETE FROM tasks WHERE map_id = ?")
            .bind(m.equipe)
            .execute(&m.st.db)
            .await
            .unwrap();
        // A crée six tâches en retard (classées devant).
        let ta = jeton(&m, Some(m.equipe), "write").await;
        for i in 0..6 {
            let (err, txt) = mcp_call(
                &m.st,
                &ta,
                "create_task",
                json!({ "title": format!("Tâche de A {i}"), "planned_day": "2020-01-01" }),
            )
            .await;
            assert!(!err, "{txt}");
        }
        // B, autre membre, crée une tâche sans date ; son agent doit la voir.
        let b = q(&m.st, "INSERT INTO users (email, name, password_hash, plan) VALUES ('b3@a.fr', 'Bea', 'x', 'pro') RETURNING id").await;
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(m.sid_equipe)
            .bind(b)
            .execute(&m.st.db)
            .await
            .unwrap();
        let tb = format!("pop_test_{}", random_token());
        sqlx::query("INSERT INTO api_tokens (user_id, map_id, name, token_hash, scope) VALUES (?, ?, 'IA de Bea', ?, 'write')")
            .bind(b)
            .bind(m.equipe)
            .bind(sha256_hex(&tb))
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, txt) = mcp_call(
            &m.st,
            &tb,
            "create_task",
            json!({ "title": "Tâche de Bea" }),
        )
        .await;
        assert!(!err, "{txt}");
        let n: i64 = serde_json::from_str::<Value>(&txt).unwrap()["number"]
            .as_i64()
            .unwrap();
        // L'agent de B : seulement sa tâche, pas « aucune tâche ».
        let (err, txt) = mcp_call(&m.st, &tb, "next_task", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        let nums: Vec<i64> = v["suggestions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["number"].as_i64())
            .collect();
        assert_eq!(nums, vec![n], "{txt}");
        assert!(v["message"].is_null(), "{txt}");
        // L'agent de A : toujours 5 suggestions, toutes à A.
        let (_, txt) = mcp_call(&m.st, &ta, "next_task", json!({})).await;
        let v: Value = serde_json::from_str(&txt).unwrap();
        let s = v["suggestions"].as_array().unwrap();
        assert_eq!(s.len(), 5, "{txt}");
        assert!(s.iter().all(|x| x["number"] != json!(n)), "{txt}");
    }

    /// #967 : deux membres d'un studio. L'agent de B ne prend pas seul la tâche créée par A (next_task ne la propose
    /// pas, claim_task la refuse) ; quand B la lui attribue, il la prend ; l'agent de A prend la tâche de A ; une
    /// tâche libre sans créateur reste prenable par l'agent d'un membre qui peut modifier la map.
    #[tokio::test]
    async fn agent_ne_prend_seul_que_les_taches_de_son_humain() {
        let m = monde().await;
        sqlx::query("DELETE FROM tasks WHERE map_id = ?")
            .bind(m.equipe)
            .execute(&m.st.db)
            .await
            .unwrap();
        let ta = jeton(&m, Some(m.equipe), "write").await;
        let cree = |titre: &'static str| {
            let (st, ta) = (m.st.clone(), ta.clone());
            async move {
                let (err, txt) = mcp_call(&st, &ta, "create_task", json!({ "title": titre })).await;
                assert!(!err, "{txt}");
                serde_json::from_str::<Value>(&txt).unwrap()["number"]
                    .as_i64()
                    .unwrap()
            }
        };
        let n = cree("Écrire le minuteur de manche").await;
        // B, autre membre du studio, et son agent.
        let b = q(&m.st, "INSERT INTO users (email, name, password_hash, plan) VALUES ('b2@a.fr', 'Bea', 'x', 'pro') RETURNING id").await;
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(m.sid_equipe)
            .bind(b)
            .execute(&m.st.db)
            .await
            .unwrap();
        let tb = format!("pop_test_{}", random_token());
        let bid: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash, scope) VALUES (?, ?, 'IA de Bea', ?, 'write') RETURNING id")
            .bind(b).bind(m.equipe).bind(sha256_hex(&tb)).fetch_one(&m.st.db).await.unwrap();
        // Critère 1 : next_task ne propose pas la tâche de A à l'agent de B, et claim_task la refuse.
        let (err, txt) = mcp_call(&m.st, &tb, "next_task", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        assert_eq!(v["suggestions"], json!([]), "{txt}");
        assert!(
            v["message"].as_str().unwrap_or("").contains("Aucune tâche à prendre : les tâches des autres membres ne sont prises que si votre humain vous les attribue."),
            "{txt}"
        );
        let (err, txt) = mcp_call(&m.st, &tb, "claim_task", json!({ "number": n })).await;
        assert!(err && txt.contains("autre membre"), "{txt}");
        let tenue: Option<i64> = sqlx::query_scalar("SELECT task_id FROM api_tokens WHERE id = ?")
            .bind(bid)
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        assert_eq!(tenue, None);
        // list_tasks (lecture) la montre toujours.
        let (err, txt) = mcp_call(&m.st, &tb, "list_tasks", json!({})).await;
        assert!(
            !err && txt.contains("Écrire le minuteur de manche"),
            "{txt}"
        );
        // Critère 3 : l'agent de A voit et prend la tâche de A.
        let (_, txt) = mcp_call(&m.st, &ta, "next_task", json!({})).await;
        let v: Value = serde_json::from_str(&txt).unwrap();
        assert!(
            v["suggestions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["number"] == json!(n)),
            "{txt}"
        );
        let autre = cree("Poser les spawns").await;
        let (err, txt) = mcp_call(&m.st, &ta, "claim_task", json!({ "number": autre })).await;
        assert!(!err, "{txt}");
        // Critère 2 : B attribue la tâche de A à son agent, qui la prend.
        let ub = AuthUser {
            id: b,
            email: "b2@a.fr".into(),
            name: "Bea".into(),
            sid: String::new(),
        };
        crate::agents::route_attribuer(
            State(m.st.clone()),
            ub,
            Path((m.equipe, bid)),
            Json(serde_json::from_value(json!({ "number": n })).unwrap()),
        )
        .await
        .unwrap();
        let (_, txt) = mcp_call(&m.st, &tb, "next_task", json!({})).await;
        assert!(
            txt.contains("Écrire le minuteur de manche") && !txt.contains("Aucune tâche à prendre"),
            "{txt}"
        );
        let (err, txt) = mcp_call(&m.st, &tb, "claim_task", json!({ "number": n })).await;
        assert!(!err, "{txt}");
        // Tâche libre sans créateur connu : prenable par l'agent d'un membre, pas par celui d'un lecteur.
        sqlx::query("INSERT INTO tasks (map_id, number, title) VALUES (?, 50, 'Importée')")
            .bind(m.equipe)
            .execute(&m.st.db)
            .await
            .unwrap();
        assert!(crate::agents::prenables(&m.st, bid, m.equipe)
            .await
            .unwrap()
            .contains(&50));
        sqlx::query("UPDATE memberships SET role = 'viewer' WHERE user_id = ?")
            .bind(b)
            .execute(&m.st.db)
            .await
            .unwrap();
        assert!(!crate::agents::prenables(&m.st, bid, m.equipe)
            .await
            .unwrap()
            .contains(&50));
    }

    /// Écran Agents de Forge (#94) : couper, lecture seule, attribuer une tâche visible par next_task.
    #[tokio::test]
    async fn ecran_agents_couper_lire_attribuer() {
        let m = monde().await;
        sqlx::query("UPDATE users SET plan = 'pro' WHERE id = ?")
            .bind(m.uid)
            .execute(&m.st.db)
            .await
            .unwrap();
        let t = jeton(&m, Some(m.equipe), "write").await;
        let aid: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: m.uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let mode = |s: &str| {
            crate::agents::route_mode(
                State(m.st.clone()),
                u.clone(),
                Path((m.equipe, aid)),
                Json(serde_json::from_value(json!({ "mode": s })).unwrap()),
            )
        };
        let (err, _) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Système de score" }),
        )
        .await;
        assert!(!err);
        mode("off").await.unwrap();
        let (err, msg) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(err && msg.contains("coupée"), "{msg}");
        // #1127 : le message dit comment réactiver l'agent et qu'une nouvelle tâche n'a pas besoin de blocage.
        assert!(
            msg.contains("POP Forge → Agents")
                && msg.contains("« Agit »")
                && msg.contains("Nouvelle session"),
            "{msg}"
        );
        mode("read").await.unwrap();
        assert!(!mcp_call(&m.st, &t, "list_tasks", json!({})).await.0);
        // #594, critère 1 : create_task reste listé (mention « lecture seule pour l'instant »), mais l'appel est refusé
        // avec un message qui nomme Forge → Agents et l'agent.
        let liste = outils_visibles(&m.st, &t).await;
        assert!(
            liste.contains("\"create_task\"") && liste.contains("lecture seule pour l'instant"),
            "{liste}"
        );
        let (err, msg) = mcp_call(&m.st, &t, "create_task", json!({ "title": "Interdit" })).await;
        assert!(
            err && msg.contains("lecture seule")
                && msg.contains("Forge → Agents")
                && msg.contains("Forge → Équipe")
                && msg.contains("« IA »"),
            "{msg}"
        );
        // #594, critère 2 : passée en « agit », la même clé crée la tâche à l'appel suivant, sans nouvel initialize.
        mode("write").await.unwrap();
        let (err, msg) = mcp_call(&m.st, &t, "create_task", json!({ "title": "Autorisée" })).await;
        assert!(!err, "{msg}");
        assert!(!outils_visibles(&m.st, &t)
            .await
            .contains("lecture seule pour l'instant"));
        let _ = crate::agents::route_attribuer(
            State(m.st.clone()),
            u.clone(),
            Path((m.equipe, aid)),
            Json(serde_json::from_value(json!({ "number": 1 })).unwrap()),
        )
        .await
        .unwrap();
        let (_, msg) = mcp_call(&m.st, &t, "next_task", json!({})).await;
        assert!(
            msg.contains("Système de score"),
            "tâche attribuée visible côté MCP : {msg}"
        );
        assert!(mode("nimporte").await.is_err());
        // Un agent d'une autre map n'est pas atteignable par cette route.
        assert!(crate::agents::route_mode(
            State(m.st.clone()),
            u.clone(),
            Path((m.autre, aid)),
            Json(serde_json::from_value(json!({ "mode": "off" })).unwrap())
        )
        .await
        .is_err());
    }

    /// #376 : chacun ne voit et ne pilote que ses propres IA, même dans le même studio.
    #[tokio::test]
    async fn on_ne_voit_pas_les_ia_des_autres() {
        let m = monde().await;
        sqlx::query("UPDATE users SET plan = 'pro' WHERE id = ?")
            .bind(m.uid)
            .execute(&m.st.db)
            .await
            .unwrap();
        let ben = q(&m.st, "INSERT INTO users (email, name, password_hash) VALUES ('ben@a.fr', 'Ben', 'x') RETURNING id").await;
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(m.sid_equipe)
            .bind(ben)
            .execute(&m.st.db)
            .await
            .unwrap();
        let t_moi = jeton(&m, Some(m.equipe), "write").await;
        let t_ben = format!("pop_test_{}", random_token());
        sqlx::query("INSERT INTO api_tokens (user_id, map_id, name, token_hash, scope) VALUES (?, ?, 'IA de Ben', ?, 'write')").bind(ben).bind(m.equipe).bind(sha256_hex(&t_ben)).execute(&m.st.db).await.unwrap();
        mcp_call(&m.st, &t_moi, "list_tasks", json!({})).await;
        mcp_call(&m.st, &t_ben, "list_tasks", json!({})).await;
        let aid_ben: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE user_id = ?")
            .bind(ben)
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        let moi = AuthUser {
            id: m.uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let Json(liste) = crate::agents::list(State(m.st.clone()), moi.clone(), Path(m.equipe))
            .await
            .unwrap();
        assert_eq!(liste.as_array().unwrap().len(), 1);
        assert_eq!(liste[0]["name"], "IA");
        let Json(journal) = crate::agents::activite(
            State(m.st.clone()),
            moi.clone(),
            Path(m.equipe),
            axum::extract::Query(Default::default()),
        )
        .await
        .unwrap();
        assert!(
            journal
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c["agent"] == "IA"),
            "{journal}"
        );
        let Json(r) = crate::resume::route(State(m.st.clone()), moi.clone(), Path(m.equipe))
            .await
            .unwrap();
        assert!(r["agents"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["name"] != "IA de Ben"));
        assert!(crate::agents::route_mode(
            State(m.st.clone()),
            moi.clone(),
            Path((m.equipe, aid_ben)),
            Json(serde_json::from_value(json!({ "mode": "off" })).unwrap())
        )
        .await
        .is_err());
        assert!(crate::agents::route_attribuer(
            State(m.st.clone()),
            moi.clone(),
            Path((m.equipe, aid_ben)),
            Json(serde_json::from_value(json!({ "number": null })).unwrap())
        )
        .await
        .is_err());
    }

    /// #847 : POP Forge ouvert à tout compte qui a accès à POP (bêta, Starter, essai, Pro), plus seulement au Pro.
    #[tokio::test]
    async fn forge_pour_tous_les_comptes() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "write").await;
        let aid: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: m.uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let ecrire = || {
            crate::messages::route_ecrire(
                State(m.st.clone()),
                u.clone(),
                Path((m.equipe, aid)),
                Json(serde_json::from_value(json!({ "body": "coucou" })).unwrap()),
            )
        };
        let comptes = [
            ("bêta", "UPDATE users SET plan = 'starter', plan_source = 'manual', sub_status = NULL, trial_until = NULL WHERE id = ?"),
            ("Starter", "UPDATE users SET plan = 'starter', plan_source = 'stripe', sub_status = 'active', trial_until = NULL WHERE id = ?"),
            ("essai", "UPDATE users SET plan = 'starter', plan_source = 'stripe', sub_status = NULL, trial_until = datetime('now', '+3 days') WHERE id = ?"),
            ("Pro", "UPDATE users SET plan = 'pro', plan_source = 'stripe', sub_status = 'active', trial_until = NULL WHERE id = ?"),
        ];
        for (nom, sql) in comptes {
            sqlx::query(sql)
                .bind(m.uid)
                .execute(&m.st.db)
                .await
                .unwrap();
            assert!(
                crate::billing::has_forge(&m.st, m.uid).await.unwrap(),
                "{nom} : Forge"
            );
            assert!(
                crate::billing::require_forge(&m.st, m.uid).await.is_ok(),
                "{nom} : routes de Forge"
            );
            assert!(
                ecrire().await.is_ok(),
                "{nom} : message à une IA depuis Forge"
            );
            assert!(
                !mcp_call(&m.st, &t, "list_tasks", json!({})).await.0,
                "{nom} : MCP"
            );
        }
    }

    /// #95 : un agent lancé depuis Forge reçoit sa map dès la création, seulement si le compte peut la modifier.
    #[tokio::test]
    async fn jeton_avec_sa_map() {
        let m = monde().await;
        let u = AuthUser {
            id: m.uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let nouveau = |map: i64| {
            Json(TokenIn {
                name: "Claude Code · Forge".into(),
                kind: Some("claude_code".into()),
                scope: None,
                role: None,
                map: Some(map),
                forge: true,
            })
        };
        let Json(r) = create_token(State(m.st.clone()), u.clone(), nouveau(m.equipe))
            .await
            .unwrap();
        let map: Option<i64> = sqlx::query_scalar("SELECT map_id FROM api_tokens WHERE id = ?")
            .bind(r["id"].as_i64().unwrap())
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        assert_eq!(map, Some(m.equipe));
        // #487 : la clé d'un agent de Forge est marquée, et retirée après un jour sans servir.
        let Json(l) = tokens(State(m.st.clone()), u.clone()).await.unwrap();
        assert_eq!(l[0]["forge"], true);
        sqlx::query("UPDATE api_tokens SET created_at = datetime('now', '-2 days')")
            .execute(&m.st.db)
            .await
            .unwrap();
        let Json(l) = tokens(State(m.st.clone()), u.clone()).await.unwrap();
        assert_eq!(
            l.as_array().unwrap().len(),
            0,
            "clé d'agent de Forge inutilisée depuis un jour"
        );
        assert!(
            create_token(State(m.st.clone()), u, nouveau(m.autre))
                .await
                .is_err(),
            "map d'un studio dont il n'est pas membre"
        );
    }

    #[tokio::test]
    async fn creer_un_jeton_de_compte() {
        let m = monde().await;
        let u = AuthUser {
            id: m.uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let Json(r) = create_token(
            State(m.st.clone()),
            u.clone(),
            Json(TokenIn {
                name: "Claude Code".into(),
                kind: Some("claude_code".into()),
                scope: None,
                role: Some("testeur".into()),
                map: None,
                forge: false,
            }),
        )
        .await
        .unwrap();
        let t = r["token"].as_str().unwrap().to_string();
        let map: Option<i64> = sqlx::query_scalar("SELECT map_id FROM api_tokens WHERE id = ?")
            .bind(r["id"].as_i64().unwrap())
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        assert_eq!(map, None, "un jeton de compte n'est lié à aucune map");
        let Json(l) = tokens(State(m.st.clone()), u).await.unwrap();
        assert_eq!(l.as_array().unwrap().len(), 1);
        assert_eq!(
            l[0]["role"], "testeur",
            "le rôle choisi à la création est gardé (#111)"
        );
        // Sans map de travail : l'erreur explique list_maps / use_map, et rien n'est lu.
        let (err, msg) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(
            err && msg.contains("list_maps") && msg.contains("use_map"),
            "{msg}"
        );
    }

    /// #144 : create_map crée la map (espace perso ou studio dont on est admin), la journalise et en fait la map
    /// de travail ; refus clair pour un rôle insuffisant, un nom vide ou un studio inconnu, sans rien créer.
    #[tokio::test]
    async fn creer_une_map_par_le_mcp() {
        let m = monde().await;
        // Plusieurs maps : comptes Forge Pro (#892, la version gratuite n'en a qu'une).
        sqlx::query("UPDATE users SET plan = 'pro', plan_source = 'manual'")
            .execute(&m.st.db)
            .await
            .unwrap();
        let t = jeton(&m, None, "write").await;
        let combien = || async { q(&m.st, "SELECT COUNT(*) FROM maps").await };
        let avant = combien().await;
        let (err, msg) = mcp_call(&m.st, &t, "create_map", json!({ "name": "  " })).await;
        assert!(err && msg.contains("nom"), "{msg}");
        let (err, msg) = mcp_call(&m.st, &t, "create_map", json!({ "name": "x".repeat(61) })).await;
        assert!(err, "{msg}");
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "create_map",
            json!({ "name": "Arène", "studio": "Equipe" }),
        )
        .await;
        assert!(
            err && msg.contains("admin"),
            "membre du studio : refusé : {msg}"
        );
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "create_map",
            json!({ "name": "Arène", "studio": "Ailleurs" }),
        )
        .await;
        assert!(
            err && msg.contains("introuvable"),
            "studio d'un autre : {msg}"
        );
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "create_map",
            json!({ "name": "Arène", "release_target": "bientôt" }),
        )
        .await;
        assert!(err && msg.contains("AAAA-MM-JJ"), "{msg}");
        assert_eq!(combien().await, avant, "rien n'est créé en cas de refus");

        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "create_map",
            json!({ "name": "Grass Cutter", "genre": "Tycoon", "release_target": "2027-02-01" }),
        )
        .await;
        assert!(!err, "{msg}");
        let r: Value = serde_json::from_str(&msg).unwrap();
        let mid = r["map"]["id"].as_i64().unwrap();
        assert_eq!(r["map"]["studio"], "Espace perso");
        let (sid, genre, sortie): (i64, String, Option<String>) =
            sqlx::query_as("SELECT studio_id, genre, release_date FROM maps WHERE id = ?")
                .bind(mid)
                .fetch_one(&m.st.db)
                .await
                .unwrap();
        assert_eq!(
            (sid, genre.as_str(), sortie.as_deref()),
            (m.perso_studio().await, "Tycoon", Some("2027-02-01"))
        );
        let journal = q(
            &m.st,
            &format!("SELECT COUNT(*) FROM activity WHERE map_id = {mid} AND kind = 'map'"),
        )
        .await;
        assert_eq!(
            journal, 1,
            "la création est dans le fil d'activité de la map"
        );
        // Map de travail : list_tasks répond sur elle sans use_map.
        let (err, msg) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(!err, "{msg}");
        let (_, l) = mcp_call(&m.st, &t, "list_maps", json!({})).await;
        let l: Value = serde_json::from_str(&l).unwrap();
        assert!(
            l["maps"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["id"] == mid && x["current"] == true),
            "{l}"
        );
    }

    /// #134 : la section « Mes agents » lit last_used : vide = en attente de connexion, rempli = connectée.
    #[tokio::test]
    async fn agent_en_attente_puis_connecte() {
        let m = monde().await;
        let t = jeton(&m, None, "write").await;
        let last = || async {
            sqlx::query_scalar::<_, Option<String>>(
                "SELECT last_used FROM api_tokens WHERE user_id = ?",
            )
            .bind(m.uid)
            .fetch_one(&m.st.db)
            .await
            .unwrap()
        };
        assert!(
            last().await.is_none(),
            "jeton créé : en attente de connexion"
        );
        let (err, txt) = mcp_call(&m.st, &t, "list_maps", json!({})).await;
        assert!(!err, "{txt}");
        assert!(
            last().await.is_some(),
            "après le premier appel MCP : connectée"
        );
    }

    #[tokio::test]
    async fn list_maps_puis_use_map() {
        let m = monde().await;
        let t = jeton(&m, None, "write").await;
        let (err, txt) = mcp_call(&m.st, &t, "list_maps", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        let ids: Vec<i64> = v["maps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["id"].as_i64().unwrap())
            .collect();
        assert_eq!(ids.len(), 2, "{txt}");
        assert!(ids.contains(&m.perso) && ids.contains(&m.equipe) && !ids.contains(&m.autre));
        assert!(
            txt.contains("\"role\": \"member\"") && txt.contains("\"role\": \"owner\""),
            "{txt}"
        );
        // use_map sur l'équipe : list_tasks lit les tâches de GrassCutter.
        let (err, txt) = mcp_call(&m.st, &t, "use_map", json!({ "map": m.equipe })).await;
        assert!(!err, "{txt}");
        let (_, txt) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(txt.contains("Tâche de GrassCutter"), "{txt}");
        // Changement de map sans reconnecter : même jeton, autre map ; le choix est gardé en base.
        mcp_call(&m.st, &t, "use_map", json!({ "map": m.perso })).await;
        let (_, txt) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(
            txt.contains("Tâche de Solo") && !txt.contains("GrassCutter"),
            "{txt}"
        );
        let gardee: Option<i64> =
            sqlx::query_scalar("SELECT map_id FROM api_tokens WHERE token_hash = ?")
                .bind(sha256_hex(&t))
                .fetch_one(&m.st.db)
                .await
                .unwrap();
        assert_eq!(gardee, Some(m.perso));
        let (_, txt) = mcp_call(&m.st, &t, "list_maps", json!({})).await;
        assert!(txt.contains("\"current\": true"), "{txt}");
    }

    #[tokio::test]
    async fn map_inaccessible_et_retrait_du_studio() {
        let m = monde().await;
        let t = jeton(&m, None, "write").await;
        // Map d'un autre studio : refus clair, la map de travail ne change pas.
        let (err, msg) = mcp_call(&m.st, &t, "use_map", json!({ "map": m.autre })).await;
        assert!(err && msg.contains("pas membre"), "{msg}");
        let (err, msg) = mcp_call(&m.st, &t, "use_map", json!({ "map": 999_999 })).await;
        assert!(err && msg.contains("list_maps"), "{msg}");
        let (err, _) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(err);
        // Retiré du studio : l'appel suivant est refusé, aucune tâche créée.
        mcp_call(&m.st, &t, "use_map", json!({ "map": m.equipe })).await;
        sqlx::query("DELETE FROM memberships WHERE studio_id = ? AND user_id = ?")
            .bind(m.sid_equipe)
            .bind(m.uid)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, msg) = mcp_call(&m.st, &t, "create_task", json!({ "title": "Intrusion" })).await;
        assert!(err && msg.contains("plus accès"), "{msg}");
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE map_id = ?")
            .bind(m.equipe)
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        assert_eq!(n, 1);
    }

    #[tokio::test]
    async fn ancien_jeton_de_map() {
        let m = monde().await;
        // Un jeton créé avant #145 a sa map : il marche sans use_map.
        let t = jeton(&m, Some(m.equipe), "write").await;
        let (err, txt) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(!err && txt.contains("Tâche de GrassCutter"), "{txt}");
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Couper l'herbe" }),
        )
        .await;
        assert!(!err, "{txt}");
    }

    /// Appel JSON-RPC d'une méthode (initialize, tools/list) : le résultat brut.
    async fn rpc(st: &AppState, token: &str, method: &str) -> Value {
        let mut h = HeaderMap::new();
        h.insert("authorization", format!("Bearer {token}").parse().unwrap());
        let r = mcp(
            State(st.clone()),
            h,
            axum::extract::Query(McpQ { token: None }),
            Json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": {} })),
        )
        .await;
        let b = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice::<Value>(&b).unwrap()["result"].clone()
    }

    /// #692 : seul un appel d'outil est une activité ; une connexion (initialize, tools/list, ping, notifications)
    /// ne change ni l'heure du dernier appel ni la fin signalée par end_session.
    #[tokio::test]
    async fn connexion_seule_pas_une_activite() {
        let m = monde().await;
        let t = jeton(&m, None, "write").await;
        let etat = |st: AppState, t: String| async move {
            sqlx::query_as::<_, (Option<String>, i64, Option<String>)>(
                "SELECT last_used, calls, fini_at FROM api_tokens WHERE token_hash = ?",
            )
            .bind(sha256_hex(&t))
            .fetch_one(&st.db)
            .await
            .unwrap()
        };
        // Première connexion d'une clé neuve : notée (la clé n'est plus « jamais connectée »), sans compter d'appel.
        rpc(&m.st, &t, "initialize").await;
        let (lu, calls, _) = etat(m.st.clone(), t.clone()).await;
        assert!(lu.is_some());
        assert_eq!(calls, 0);

        mcp_call(&m.st, &t, "use_map", json!({ "map": m.equipe })).await;
        mcp_call(&m.st, &t, "end_session", json!({})).await;
        sqlx::query(
            "UPDATE api_tokens SET last_used = datetime('now', '-1 hours') WHERE token_hash = ?",
        )
        .bind(sha256_hex(&t))
        .execute(&m.st.db)
        .await
        .unwrap();
        let avant = etat(m.st.clone(), t.clone()).await;
        assert!(avant.2.is_some(), "end_session pose fini_at");

        // Une nouvelle session se connecte sans appeler d'outil : rien ne bouge.
        for methode in [
            "initialize",
            "notifications/initialized",
            "tools/list",
            "ping",
        ] {
            let mut h = HeaderMap::new();
            h.insert("authorization", format!("Bearer {t}").parse().unwrap());
            mcp(
                State(m.st.clone()),
                h,
                axum::extract::Query(McpQ { token: None }),
                Json(json!({ "jsonrpc": "2.0", "id": 1, "method": methode, "params": {} })),
            )
            .await;
        }
        assert_eq!(etat(m.st.clone(), t.clone()).await, avant);

        // Un appel d'outil : l'agent revient, à l'heure de cet appel.
        mcp_call(&m.st, &t, "list_maps", json!({})).await;
        let (lu, calls, fini) = etat(m.st.clone(), t.clone()).await;
        assert!(fini.is_none());
        assert_eq!(calls, avant.1 + 1);
        assert_ne!(lu, avant.0);
    }

    /// #1184 : un agent en direct dans Forge (clé `forge`) répond dans sa conversation ; une IA hors de Forge garde la
    /// boîte POP (read_messages / send_message).
    #[tokio::test]
    async fn instructions_agent_en_direct() {
        let m = monde().await;
        let t = jeton(&m, None, "write").await;
        let texte = |v: Value| v["instructions"].as_str().unwrap().to_string();
        let dehors = texte(rpc(&m.st, &t, "initialize").await);
        assert!(
            dehors.contains("lisez vos messages (read_messages)")
                && dehors.contains("Commencez par list_maps"),
            "{dehors}"
        );
        sqlx::query("UPDATE api_tokens SET forge = 1 WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .execute(&m.st.db)
            .await
            .unwrap();
        let direct = texte(rpc(&m.st, &t, "initialize").await);
        assert!(
            direct.contains("répondez-lui ici") && !direct.contains("lisez vos messages"),
            "{direct}"
        );
        assert!(
            direct.contains("Commencez par list_maps")
                && direct.ends_with("restaure depuis le journal.")
        );
    }

    /// #111 : rôle d'un agent : consignes à l'initialisation, outils filtrés, refus clair, changement au prochain appel.
    #[tokio::test]
    async fn roles_des_agents() {
        let m = monde().await;
        let t = jeton(&m, None, "write").await;
        let id: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        let user = AuthUser {
            id: m.uid,
            email: "a@b.c".into(),
            name: "A".into(),
            sid: String::new(),
        };
        let role = |r: Option<&str>| {
            Json(RoleIn {
                role: r.map(String::from),
            })
        };
        mcp_call(&m.st, &t, "use_map", json!({ "map": m.equipe })).await;

        // Codeur Verse : ses consignes, ses outils, pas ceux du Level designer.
        set_role(
            State(m.st.clone()),
            user.clone(),
            Path(id),
            role(Some("codeur_verse")),
        )
        .await
        .unwrap();
        let init = rpc(&m.st, &t, "initialize").await;
        assert!(
            init["instructions"]
                .as_str()
                .unwrap()
                .contains("Codeur Verse"),
            "{init}"
        );
        let noms: Vec<String> = rpc(&m.st, &t, "tools/list").await["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["name"].as_str().unwrap().to_string())
            .collect();
        assert!(
            noms.contains(&"write_verse_file".into()) && !noms.contains(&"place_device".into())
        );
        let (err, msg) = mcp_call(&m.st, &t, "place_device", json!({})).await;
        assert!(err && msg.contains("« Codeur Verse »"), "{msg}");

        // Relecteur : aucune modification, au prochain appel.
        set_role(
            State(m.st.clone()),
            user.clone(),
            Path(id),
            role(Some("relecteur")),
        )
        .await
        .unwrap();
        let (err, msg) = mcp_call(&m.st, &t, "create_task", json!({ "title": "Non" })).await;
        assert!(err && msg.contains("« Relecteur »"), "{msg}");
        let (err, txt) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(!err, "{txt}");

        // Sans rôle : tout revient ; un rôle inconnu est refusé ; le jeton d'un autre compte n'est pas touché.
        set_role(State(m.st.clone()), user.clone(), Path(id), role(None))
            .await
            .unwrap();
        let (err, txt) = mcp_call(&m.st, &t, "create_task", json!({ "title": "Oui" })).await;
        assert!(!err, "{txt}");
        assert!(set_role(
            State(m.st.clone()),
            user.clone(),
            Path(id),
            role(Some("pirate"))
        )
        .await
        .is_err());
        let autre = AuthUser {
            id: m.uid + 999,
            ..user
        };
        assert!(matches!(
            set_role(
                State(m.st.clone()),
                autre,
                Path(id),
                role(Some("relecteur"))
            )
            .await,
            Err(AppError::NotFound)
        ));
    }

    /// Agent de test sur la map `map` : type et rôle donnés ; `il_y_a` : heure de son dernier appel (SQLite).
    async fn agent(
        m: &Monde,
        map: i64,
        nom: &str,
        kind: &str,
        role: Option<&str>,
        il_y_a: &str,
    ) -> (String, i64) {
        let t = format!("pop_test_{}", random_token());
        let id: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash, kind, role, created_at, last_used) VALUES (?, ?, ?, ?, ?, ?, datetime('now', ?), datetime('now', ?)) RETURNING id")
            .bind(m.uid).bind(map).bind(nom).bind(sha256_hex(&t)).bind(kind).bind(role).bind(il_y_a).bind(il_y_a)
            .fetch_one(&m.st.db).await.unwrap();
        (t, id)
    }

    async fn outils_visibles(st: &AppState, token: &str) -> String {
        let mut h = HeaderMap::new();
        h.insert("authorization", format!("Bearer {token}").parse().unwrap());
        let r = mcp(
            State(st.clone()),
            h,
            axum::extract::Query(McpQ { token: None }),
            Json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })),
        )
        .await;
        String::from_utf8(
            axum::body::to_bytes(r.into_body(), usize::MAX)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap()
    }

    /// #970 : deux membres d'un studio. L'Orchestrateur de A n'attribue pas de tâche à l'agent de B (assign_task et
    /// plan_tasks : refus clair, rien n'est créé ni attribué) ; il attribue à un autre agent de A ; list_agents marque
    /// l'agent de B non assignable.
    #[tokio::test]
    async fn orchestrateur_n_attribue_qu_aux_agents_de_son_humain() {
        let m = monde().await;
        let (orch, _) = agent(
            &m,
            m.equipe,
            "Claude chef",
            "claude_code",
            None,
            "-30 minutes",
        )
        .await;
        let (_, a2) = agent(&m, m.equipe, "Codex de A", "codex", None, "-5 minutes").await;
        let b = q(&m.st, "INSERT INTO users (email, name, password_hash, plan) VALUES ('b3@a.fr', 'Bea', 'x', 'pro') RETURNING id").await;
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(m.sid_equipe)
            .bind(b)
            .execute(&m.st.db)
            .await
            .unwrap();
        let bid: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash, kind, scope) VALUES (?, ?, 'IA de Bea', ?, 'codex', 'write') RETURNING id")
            .bind(b).bind(m.equipe).bind(sha256_hex("pop_test_bea970")).fetch_one(&m.st.db).await.unwrap();
        let refus = "L'Orchestrateur n'attribue qu'aux agents de son humain : « IA de Bea » appartient à un autre membre.";
        let attribuee = |n: i64| {
            let st = m.st.clone();
            let mid = m.equipe;
            async move {
                sqlx::query_scalar::<_, Option<i64>>(
                    "SELECT agent_id FROM tasks WHERE map_id = ? AND number = ?",
                )
                .bind(mid)
                .bind(n)
                .fetch_one(&st.db)
                .await
                .unwrap()
            }
        };
        // Critère 1 : assign_task vers l'agent de B, par nom ou par identifiant : refusé, rien n'est attribué.
        for cible in [json!("IA de Bea"), json!(bid)] {
            let (err, txt) = mcp_call(
                &m.st,
                &orch,
                "assign_task",
                json!({ "number": 1, "agent": cible }),
            )
            .await;
            assert!(err && txt.contains(refus), "{txt}");
            assert_eq!(attribuee(1).await, None);
        }
        // plan_tasks avec une tâche pour l'agent de B : refusé, aucune tâche créée.
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "plan_tasks",
            json!({ "tasks": [
            { "title": "Pour A", "agent": a2 },
            { "title": "Pour B", "agent": "IA de Bea" },
        ] }),
        )
        .await;
        assert!(err && txt.contains(refus), "{txt}");
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE map_id = ?")
            .bind(m.equipe)
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        assert_eq!(n, 1);
        // Critère 2 : l'autre agent de A reçoit la tâche, par assign_task comme par plan_tasks.
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "assign_task",
            json!({ "number": 1, "agent": "Codex de A" }),
        )
        .await;
        assert!(!err, "{txt}");
        assert_eq!(attribuee(1).await, Some(a2));
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "plan_tasks",
            json!({ "tasks": [{ "title": "Pour A", "agent": a2 }] }),
        )
        .await;
        assert!(!err, "{txt}");
        assert_eq!(attribuee(2).await, Some(a2));
        // list_agents montre l'agent de B (lecture), marqué non assignable.
        let (err, txt) = mcp_call(&m.st, &orch, "list_agents", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        let assignable = |id: i64| {
            v.as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == json!(id))
                .map(|x| x["assignable"].clone())
        };
        assert_eq!(assignable(bid), Some(json!(false)), "{txt}");
        assert_eq!(assignable(a2), Some(json!(true)), "{txt}");
    }

    /// #1156 : list_agents ne dit « actif » qu'un agent pas coupé qui a appelé dans les 5 minutes, et donne son mode
    /// et son dernier appel ; un agent coupé n'est pas assignable et assign_task le refuse ; un agent inactif reçoit
    /// la tâche avec un avertissement.
    #[tokio::test]
    async fn orchestrateur_et_agents_coupes_ou_arretes() {
        let m = monde().await;
        let (orch, _) = agent(
            &m,
            m.equipe,
            "Claude chef",
            "claude_code",
            None,
            "-1 minutes",
        )
        .await;
        let (_, vif) = agent(
            &m,
            m.equipe,
            "Claude vif",
            "claude_code",
            None,
            "-1 minutes",
        )
        .await;
        let (_, dort) = agent(
            &m,
            m.equipe,
            "Claude endormi",
            "claude_code",
            None,
            "-12 hours",
        )
        .await;
        let (_, coupe) = agent(
            &m,
            m.equipe,
            "Claude coupé",
            "claude_code",
            None,
            "-1 minutes",
        )
        .await;
        sqlx::query("UPDATE api_tokens SET scope = 'off' WHERE id = ?")
            .bind(coupe)
            .execute(&m.st.db)
            .await
            .unwrap();
        // Critère 1 : list_agents.
        let (err, txt) = mcp_call(&m.st, &orch, "list_agents", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        let de = |id: i64| {
            v.as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == json!(id))
                .cloned()
                .unwrap()
        };
        assert_eq!(
            (
                de(vif)["active"].clone(),
                de(vif)["assignable"].clone(),
                de(vif)["mode"].clone()
            ),
            (json!(true), json!(true), json!("acts"))
        );
        assert_eq!(
            (de(dort)["active"].clone(), de(dort)["assignable"].clone()),
            (json!(false), json!(true))
        );
        assert!(de(dort)["last_call"].is_string());
        assert_eq!(
            (
                de(coupe)["active"].clone(),
                de(coupe)["assignable"].clone(),
                de(coupe)["mode"].clone()
            ),
            (json!(false), json!(false), json!("off"))
        );
        let attribuee = || {
            let st = m.st.clone();
            let mid = m.equipe;
            async move {
                sqlx::query_scalar::<_, Option<i64>>(
                    "SELECT agent_id FROM tasks WHERE map_id = ? AND number = 1",
                )
                .bind(mid)
                .fetch_one(&st.db)
                .await
                .unwrap()
            }
        };
        // Critère 2 : agent coupé refusé (par id comme par nom), rien n'est attribué ; plan_tasks aussi.
        for cible in [json!(coupe), json!("Claude coupé")] {
            let (err, txt) = mcp_call(
                &m.st,
                &orch,
                "assign_task",
                json!({ "number": 1, "agent": cible }),
            )
            .await;
            assert!(
                err && txt.contains("est coupé : réactivez-le dans POP Forge"),
                "{txt}"
            );
            assert_eq!(attribuee().await, None);
        }
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "plan_tasks",
            json!({ "tasks": [{ "title": "Pour le coupé", "agent": coupe }] }),
        )
        .await;
        assert!(err && txt.contains("est coupé"), "{txt}");
        // Agent inactif : attribué, avec l'avertissement ; agent actif : sans avertissement.
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "assign_task",
            json!({ "number": 1, "agent": dort }),
        )
        .await;
        assert!(
            !err && txt.contains("n'a fait aucun appel depuis plus de 5 minutes"),
            "{txt}"
        );
        assert_eq!(attribuee().await, Some(dort));
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "assign_task",
            json!({ "number": 1, "agent": vif }),
        )
        .await;
        assert!(!err && !txt.contains("aucun appel"), "{txt}");
        assert_eq!(attribuee().await, Some(vif));
    }

    /// #1054 : un agent retire une tâche devenue inutile (delete_task) : elle quitte le tableau aussitôt, ses
    /// dépendantes attendent la remplaçante (ou plus rien), son numéro n'est pas redonné, elle apparaît dans le fil
    /// et se restaure avec ses dépendances et ses commentaires. Refus : faite, en cours chez un autre, autre membre.
    #[tokio::test]
    async fn agent_supprime_une_tache_et_on_la_restaure() {
        let m = monde().await;
        let mid = m.equipe;
        let (aa, _) = agent(&m, mid, "IA de A", "claude_code", None, "-5 minutes").await;
        let (_, autre_agent) = agent(&m, mid, "Autre IA de A", "codex", None, "-5 minutes").await;
        let creer = |args: Value| {
            let st = m.st.clone();
            let aa = aa.clone();
            async move {
                let (err, txt) = mcp_call(&st, &aa, "create_task", args).await;
                assert!(!err, "{txt}");
                q(
                    &st,
                    &format!("SELECT MAX(number) FROM tasks WHERE map_id = {mid}"),
                )
                .await
            }
        };
        let deps = |n: i64| {
            let st = m.st.clone();
            async move {
                sqlx::query_scalar::<_, i64>("SELECT d.number FROM task_deps x JOIN tasks t ON t.id = x.task_id JOIN tasks d ON d.id = x.depends_on WHERE t.map_id = ? AND t.number = ? ORDER BY d.number")
                    .bind(mid).bind(n).fetch_all(&st.db).await.unwrap()
            }
        };
        let vieille = creer(
            json!({ "title": "Sol : peinture du terrain", "uefn": true, "lot": "Habillage" }),
        )
        .await;
        let dep1 = creer(json!({ "title": "Décor zone 1", "depends_on": [vieille] })).await;
        let dep2 = creer(json!({ "title": "Décor zone 2", "depends_on": [vieille] })).await;
        let nouvelle = creer(json!({ "title": "Sol en blocking blocks", "uefn": true })).await;
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "set_task_status",
            json!({ "number": vieille, "status": "blocked", "note": "en attente" }),
        )
        .await;
        assert!(!err, "{txt}");
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "comment_task",
            json!({ "number": vieille, "text": "Obsolète : remplacée" }),
        )
        .await;
        assert!(!err, "{txt}");

        // Raison obligatoire.
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "delete_task",
            json!({ "number": vieille, "reason": " " }),
        )
        .await;
        assert!(err && txt.contains("Raison manquante"), "{txt}");
        // Critères 1 et 2 : une tâche UEFN bloquée part aussitôt, ses dépendantes attendent la remplaçante.
        let (err, txt) = mcp_call(&m.st, &aa, "delete_task", json!({ "number": vieille, "reason": "Plus de terrain : blocking blocks", "replaced_by": nouvelle })).await;
        assert!(!err, "{txt}");
        assert!(
            txt.contains(&format!(
                "#{dep1}, #{dep2} attend(ent) maintenant #{nouvelle}"
            )),
            "{txt}"
        );
        assert_eq!(
            q(
                &m.st,
                &format!("SELECT COUNT(*) FROM tasks WHERE map_id = {mid} AND number = {vieille}")
            )
            .await,
            0
        );
        let (_, liste) = mcp_call(&m.st, &aa, "list_tasks", json!({})).await;
        assert!(!liste.contains("peinture du terrain"), "{liste}");
        let (_, suivante) = mcp_call(&m.st, &aa, "next_task", json!({})).await;
        assert!(!suivante.contains("peinture du terrain"), "{suivante}");
        assert_eq!(deps(dep1).await, vec![nouvelle]);
        assert_eq!(deps(dep2).await, vec![nouvelle]);

        // Sans remplaçante, la dépendance est simplement retirée ; le numéro n'est jamais redonné.
        let seule = creer(json!({ "title": "Prévue puis inutile" })).await;
        let attend =
            creer(json!({ "title": "Attend la tâche inutile", "depends_on": [seule] })).await;
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "delete_task",
            json!({ "number": attend, "reason": "doublon" }),
        )
        .await;
        assert!(!err, "{txt}");
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "delete_task",
            json!({ "number": seule, "reason": "inutile" }),
        )
        .await;
        assert!(!err, "{txt}");
        let apres = creer(json!({ "title": "Créée après" })).await;
        assert_eq!(apres, attend + 1, "numéro d'une tâche supprimée redonné");
        let avec_dep = creer(json!({ "title": "Libre" })).await;
        let attend2 = creer(json!({ "title": "Attend Libre", "depends_on": [avec_dep] })).await;
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "delete_task",
            json!({ "number": avec_dep, "reason": "inutile" }),
        )
        .await;
        assert!(
            !err && txt.contains(&format!("#{attend2} ne l'attend(ent) plus")),
            "{txt}"
        );
        assert_eq!(deps(attend2).await, Vec::<i64>::new());

        // Critère 3 : refus pour une tâche faite, en cours chez un autre agent, ou d'un autre membre.
        let faite = creer(json!({ "title": "Déjà faite" })).await;
        sqlx::query("UPDATE tasks SET status = 'done' WHERE map_id = ? AND number = ?")
            .bind(mid)
            .bind(faite)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "delete_task",
            json!({ "number": faite, "reason": "x" }),
        )
        .await;
        assert!(err && txt.contains("est faite"), "{txt}");
        let tenue = creer(json!({ "title": "Tenue par un autre agent" })).await;
        sqlx::query(
            "UPDATE tasks SET status = 'doing', agent_id = ? WHERE map_id = ? AND number = ?",
        )
        .bind(autre_agent)
        .bind(mid)
        .bind(tenue)
        .execute(&m.st.db)
        .await
        .unwrap();
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "delete_task",
            json!({ "number": tenue, "reason": "x" }),
        )
        .await;
        assert!(
            err && txt.contains("en cours chez quelqu'un d'autre"),
            "{txt}"
        );
        // Réservée par un autre agent (claim_task) mais encore « à faire » : refusée aussi.
        let reservee = creer(json!({ "title": "Réservée par un autre agent" })).await;
        let rid = q(
            &m.st,
            &format!("SELECT id FROM tasks WHERE map_id = {mid} AND number = {reservee}"),
        )
        .await;
        sqlx::query("UPDATE api_tokens SET task_id = ? WHERE id = ?")
            .bind(rid)
            .bind(autre_agent)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "delete_task",
            json!({ "number": reservee, "reason": "x" }),
        )
        .await;
        assert!(
            err && txt.contains("en cours chez quelqu'un d'autre"),
            "{txt}"
        );
        let b = q(&m.st, "INSERT INTO users (email, name, password_hash, plan) VALUES ('b1054@a.fr', 'Bea', 'x', 'pro') RETURNING id").await;
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(m.sid_equipe)
            .bind(b)
            .execute(&m.st.db)
            .await
            .unwrap();
        let bb = "pop_test_bea1054";
        sqlx::query("INSERT INTO api_tokens (user_id, map_id, name, token_hash, kind, scope) VALUES (?, ?, 'IA de Bea', ?, 'codex', 'write')")
            .bind(b).bind(mid).bind(sha256_hex(bb)).execute(&m.st.db).await.unwrap();
        let (err, txt) =
            mcp_call(&m.st, bb, "create_task", json!({ "title": "Tâche de Bea" })).await;
        assert!(!err, "{txt}");
        let de_bea = q(
            &m.st,
            &format!("SELECT MAX(number) FROM tasks WHERE map_id = {mid}"),
        )
        .await;
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "delete_task",
            json!({ "number": de_bea, "reason": "x" }),
        )
        .await;
        assert!(
            err && txt.contains("un agent ne supprime que les tâches de son humain"),
            "{txt}"
        );
        let (err, txt) = mcp_call(
            &m.st,
            bb,
            "delete_task",
            json!({ "number": de_bea, "reason": "la mienne" }),
        )
        .await;
        assert!(!err, "{txt}");

        // Critère 4 : la suppression est dans le fil, et « Restaurer » rend la tâche et ses dépendances d'origine.
        let fil = crate::fil::fil(&m.st, mid).await.unwrap();
        let item = fil["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["kind"] == "suppression" && x["task"] == vieille)
            .cloned()
            .expect("suppression dans le fil");
        assert_eq!(item["text"], "Plus de terrain : blocking blocks");
        assert_eq!(item["who"], "IA de A");
        assert_eq!(item["restored"], false);
        let did = item["id"].as_i64().unwrap();
        let u = crate::auth::AuthUser {
            id: m.uid,
            email: String::new(),
            name: String::new(),
            sid: String::new(),
        };
        let ctx = crate::access::map_ctx(&m.st, &u, mid).await.unwrap();
        let r = crate::taches_supprimees::restaurer(&m.st, &ctx, did)
            .await
            .unwrap();
        assert_eq!(r["number"], vieille, "{r}");
        let (status, uefn, lot): (String, i64, String) =
            sqlx::query_as("SELECT status, uefn, lot FROM tasks WHERE map_id = ? AND number = ?")
                .bind(mid)
                .bind(vieille)
                .fetch_one(&m.st.db)
                .await
                .unwrap();
        assert_eq!(
            (status.as_str(), uefn, lot.as_str()),
            ("blocked", 1, "Habillage")
        );
        assert_eq!(deps(dep1).await, vec![vieille]);
        assert_eq!(deps(dep2).await, vec![vieille]);
        let tid = q(
            &m.st,
            &format!("SELECT id FROM tasks WHERE map_id = {mid} AND number = {vieille}"),
        )
        .await;
        assert_eq!(q(&m.st, &format!("SELECT COUNT(*) FROM comments WHERE target = 'task:{tid}' AND body LIKE '%Obsolète%'")).await, 1);
        assert!(q(&m.st, &format!("SELECT COUNT(*) FROM task_events WHERE task_id = {tid} AND what = 'Tâche créée'")).await >= 1);
        let fil = crate::fil::fil(&m.st, mid).await.unwrap();
        assert!(fil["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["kind"] == "suppression" && x["id"] == did && x["restored"] == true));
        assert!(
            crate::taches_supprimees::restaurer(&m.st, &ctx, did)
                .await
                .is_err(),
            "restaurée deux fois"
        );
        // Sans remplaçante : la dépendance d'origine revient aussi.
        let did2 = q(
            &m.st,
            &format!("SELECT id FROM deleted_tasks WHERE map_id = {mid} AND number = {avec_dep}"),
        )
        .await;
        crate::taches_supprimees::restaurer(&m.st, &ctx, did2)
            .await
            .unwrap();
        assert_eq!(deps(attend2).await, vec![avec_dep]);
    }

    /// #974 : deux membres d'un studio. L'agent de B ne change pas les dépendances d'une tâche tenue par l'agent de A
    /// (set_task_deps, ni par un blocage « à cause de #N ») ; l'agent de A le peut, et l'agent de B change celles de
    /// ses propres tâches.
    #[tokio::test]
    async fn agent_ne_reordonne_que_les_taches_de_son_humain() {
        let m = monde().await;
        let (aa, aid) = agent(&m, m.equipe, "IA de A", "claude_code", None, "-5 minutes").await;
        let b = q(&m.st, "INSERT INTO users (email, name, password_hash, plan) VALUES ('b4@a.fr', 'Bea', 'x', 'pro') RETURNING id").await;
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(m.sid_equipe)
            .bind(b)
            .execute(&m.st.db)
            .await
            .unwrap();
        let bb = "pop_test_bea974";
        sqlx::query("INSERT INTO api_tokens (user_id, map_id, name, token_hash, kind, scope) VALUES (?, ?, 'IA de Bea', ?, 'codex', 'write')")
            .bind(b).bind(m.equipe).bind(sha256_hex(bb)).execute(&m.st.db).await.unwrap();
        let creer = |jeton: String, titre: &'static str| {
            let st = m.st.clone();
            let mid = m.equipe;
            async move {
                let (err, txt) =
                    mcp_call(&st, &jeton, "create_task", json!({ "title": titre })).await;
                assert!(!err, "{txt}");
                q(
                    &st,
                    &format!("SELECT MAX(number) FROM tasks WHERE map_id = {mid}"),
                )
                .await
            }
        };
        let x = creer(aa.clone(), "Tâche de A").await;
        let y = creer(aa.clone(), "Autre tâche de A").await;
        let z = creer(bb.into(), "Tâche de Bea").await;
        // La tâche x est tenue par l'agent de A.
        sqlx::query("UPDATE tasks SET agent_id = ? WHERE map_id = ? AND number = ?")
            .bind(aid)
            .bind(m.equipe)
            .bind(x)
            .execute(&m.st.db)
            .await
            .unwrap();
        let deps = |n: i64| {
            let st = m.st.clone();
            let mid = m.equipe;
            async move {
                sqlx::query_scalar::<_, i64>("SELECT d.number FROM task_deps x JOIN tasks t ON t.id = x.task_id JOIN tasks d ON d.id = x.depends_on WHERE t.map_id = ? AND t.number = ? ORDER BY d.number")
                    .bind(mid).bind(n).fetch_all(&st.db).await.unwrap()
            }
        };
        let refus = format!("La tâche #{x} est celle d'un autre membre : un agent ne change que les dépendances des tâches de son humain ou des siennes.");
        // Critère 3 : l'agent de B ne change pas les dépendances de x, ni en ajout ni en retrait.
        let (err, txt) = mcp_call(
            &m.st,
            bb,
            "set_task_deps",
            json!({ "number": x, "add": [z] }),
        )
        .await;
        assert!(err && txt.contains(&refus), "{txt}");
        assert_eq!(deps(x).await, Vec::<i64>::new());
        // L'agent de A le peut.
        let (err, txt) = mcp_call(
            &m.st,
            &aa,
            "set_task_deps",
            json!({ "number": x, "add": [y] }),
        )
        .await;
        assert!(!err, "{txt}");
        assert_eq!(deps(x).await, vec![y]);
        let (err, txt) = mcp_call(
            &m.st,
            bb,
            "set_task_deps",
            json!({ "number": x, "remove": [y] }),
        )
        .await;
        assert!(err && txt.contains(&refus), "{txt}");
        assert_eq!(deps(x).await, vec![y]);
        // Même la tâche libre y, créée par A, n'est pas réorganisée par l'agent de B.
        let (err, txt) = mcp_call(
            &m.st,
            bb,
            "set_task_deps",
            json!({ "number": y, "add": [z] }),
        )
        .await;
        assert!(err && txt.contains("est celle d'un autre membre"), "{txt}");
        assert_eq!(deps(y).await, Vec::<i64>::new());
        // L'agent de B change les dépendances de sa propre tâche (même vers une tâche de A).
        let (err, txt) = mcp_call(
            &m.st,
            bb,
            "set_task_deps",
            json!({ "number": z, "add": [y] }),
        )
        .await;
        assert!(!err, "{txt}");
        assert_eq!(deps(z).await, vec![y]);
    }

    /// #112, critères 1 et 2 : l'Orchestrateur (premier Claude lancé) crée 3 tâches liées et les attribue à deux
    /// agents, qui les voient avec next_task ; les autres agents ne peuvent ni planifier ni attribuer.
    #[tokio::test]
    async fn orchestrateur_planifie_et_attribue() {
        let m = monde().await;
        let (orch, _) = agent(
            &m,
            m.equipe,
            "Claude chef",
            "claude_code",
            None,
            "-30 minutes",
        )
        .await;
        let (verse, _) = agent(
            &m,
            m.equipe,
            "Codex Verse",
            "codex",
            Some("codeur_verse"),
            "-5 minutes",
        )
        .await;
        let (ld, ld_id) = agent(
            &m,
            m.equipe,
            "Claude niveau",
            "claude_code",
            Some("level_designer"),
            "-5 minutes",
        )
        .await;
        let (err, txt) = mcp_call(&m.st, &orch, "plan_tasks", json!({ "tasks": [
            { "key": "zone", "title": "Poser la zone de capture", "tag": "carte", "agent": "Claude niveau" },
            { "key": "score", "title": "Compter les captures en Verse", "depends_on": ["zone"], "agent": "Codex Verse" },
            { "title": "Afficher le score", "depends_on": ["score", 1], "agent": ld_id },
        ] })).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        let n: Vec<i64> = v["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["number"].as_i64().unwrap())
            .collect();
        assert_eq!(n, vec![2, 3, 4]);
        // Dépendances : 3 attend 2, 4 attend 3 et 1.
        let deps: Vec<(i64, i64)> = sqlx::query_as("SELECT t.number, o.number FROM task_deps d JOIN tasks t ON t.id = d.task_id JOIN tasks o ON o.id = d.depends_on WHERE t.map_id = ? ORDER BY 1, 2")
            .bind(m.equipe).fetch_all(&m.st.db).await.unwrap();
        assert_eq!(deps, vec![(3, 2), (4, 1), (4, 3)]);
        // Chacun voit les siennes avec next_task.
        let (_, txt) = mcp_call(&m.st, &verse, "next_task", json!({})).await;
        let v: Value = serde_json::from_str(&txt).unwrap();
        assert_eq!(v["attribuees"][0]["number"], 3, "{txt}");
        assert_eq!(v["attribuees"][0]["waiting_on"], json!([2]));
        let (_, txt) = mcp_call(&m.st, &ld, "next_task", json!({})).await;
        let v: Value = serde_json::from_str(&txt).unwrap();
        let siennes: Vec<i64> = v["attribuees"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["number"].as_i64().unwrap())
            .collect();
        assert_eq!(siennes, vec![2, 4], "{txt}");
        // Une tâche attribuée ne se réserve que par son agent.
        let (err, msg) = mcp_call(&m.st, &verse, "claim_task", json!({ "number": 2 })).await;
        assert!(
            err && msg.contains("attribuée à l'agent « Claude niveau »"),
            "{msg}"
        );
        let (err, msg) = mcp_call(&m.st, &ld, "claim_task", json!({ "number": 2 })).await;
        assert!(!err, "{msg}");
        // Critère 2 : un agent qui n'est pas l'Orchestrateur ne peut pas attribuer, ni planifier.
        for (t, outil, args) in [
            (
                &verse,
                "assign_task",
                json!({ "number": 4, "agent": "Codex Verse" }),
            ),
            (&ld, "plan_tasks", json!({ "tasks": [{ "title": "Non" }] })),
        ] {
            let (err, msg) = mcp_call(&m.st, t, outil, args).await;
            assert!(
                err && msg.contains("réservé à l'Orchestrateur"),
                "{outil} : {msg}"
            );
            assert!(!outils_visibles(&m.st, t).await.contains(outil));
        }
        assert!(outils_visibles(&m.st, &orch).await.contains("assign_task"));
        // On n'arrache pas une tâche en cours ; une tâche libre se réattribue, et l'historique le garde.
        let (err, msg) = mcp_call(
            &m.st,
            &orch,
            "assign_task",
            json!({ "number": 2, "agent": "Codex Verse" }),
        )
        .await;
        assert!(
            err && msg.contains("en cours chez l'agent « Claude niveau »"),
            "{msg}"
        );
        let (err, msg) = mcp_call(
            &m.st,
            &orch,
            "assign_task",
            json!({ "number": 4, "agent": null }),
        )
        .await;
        assert!(!err, "{msg}");
        // #731 : #4 attend encore #1 et #3 : elle ne se réserve qu'une fois ses dépendances faites.
        let (err, msg) = mcp_call(&m.st, &verse, "claim_task", json!({ "number": 4 })).await;
        assert!(err && msg.contains("#4 attend #1, #3"), "{msg}");
        sqlx::query("UPDATE tasks SET status = 'done' WHERE map_id = ? AND number IN (1, 3)")
            .bind(m.equipe)
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, msg) = mcp_call(&m.st, &verse, "claim_task", json!({ "number": 4 })).await;
        assert!(!err, "{msg}");
        let hist: Vec<String> = sqlx::query_scalar("SELECT e.what FROM task_events e JOIN tasks t ON t.id = e.task_id WHERE t.map_id = ? AND t.number = 4 ORDER BY e.id")
            .bind(m.equipe).fetch_all(&m.st.db).await.unwrap();
        assert!(
            hist.iter()
                .any(|h| h.starts_with("Attribuée à l'agent « Claude niveau »"))
                && hist.iter().any(|h| h.starts_with("Rendue libre")),
            "{hist:?}"
        );
        // Un plan invalide ne crée rien.
        let (err, msg) = mcp_call(
            &m.st,
            &orch,
            "plan_tasks",
            json!({ "tasks": [{ "title": "A" }, { "title": "B", "depends_on": ["inconnue"] }] }),
        )
        .await;
        assert!(err && msg.contains("dépendance"), "{msg}");
        assert_eq!(
            q(
                &m.st,
                &format!("SELECT COUNT(*) FROM tasks WHERE map_id = {}", m.equipe)
            )
            .await,
            4
        );
    }

    /// Décision du 24/11 : le premier Claude lancé et actif est l'Orchestrateur ; s'il s'arrête, le Claude suivant
    /// reprend ; un rôle « Orchestrateur » donné par un humain passe avant.
    #[tokio::test]
    async fn qui_est_orchestrateur() {
        let m = monde().await;
        let (_, premier) =
            agent(&m, m.equipe, "Claude 1", "claude_desktop", None, "-3 hours").await;
        let (_, second) = agent(&m, m.equipe, "Claude 2", "claude_code", None, "-1 hours").await;
        agent(&m, m.equipe, "Codex", "codex", None, "-1 minutes").await;
        // Claude 1 est silencieux depuis 3 h : Claude 2 reprend.
        assert_eq!(
            crate::orchestre::de_la_map(&m.st, m.equipe).await.unwrap(),
            Some(second)
        );
        sqlx::query("UPDATE api_tokens SET last_used = datetime('now') WHERE id = ?")
            .bind(premier)
            .execute(&m.st.db)
            .await
            .unwrap();
        assert_eq!(
            crate::orchestre::de_la_map(&m.st, m.equipe).await.unwrap(),
            Some(premier)
        );
        // #490 : plus de rôle choisi ; sans Claude actif, c'est l'autre IA (Codex) qui orchestre.
        sqlx::query("UPDATE api_tokens SET role = 'orchestrateur' WHERE name = 'Codex'")
            .execute(&m.st.db)
            .await
            .unwrap();
        assert_eq!(
            crate::orchestre::de_la_map(&m.st, m.equipe).await.unwrap(),
            Some(premier),
            "un rôle posé à la main ne compte plus"
        );
        sqlx::query("UPDATE api_tokens SET last_used = datetime('now', '-3 hours'), created_at = datetime('now', '-3 hours') WHERE kind LIKE 'claude%'")
            .execute(&m.st.db)
            .await
            .unwrap();
        let codex: i64 = q(&m.st, "SELECT id FROM api_tokens WHERE name = 'Codex'").await;
        assert_eq!(
            crate::orchestre::de_la_map(&m.st, m.equipe).await.unwrap(),
            Some(codex)
        );
    }

    /// #147 : tableau blanc, documentation et jalons depuis une IA ; diffusion en direct ; lecture seule.
    #[tokio::test]
    async fn conception_par_l_ia() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "write").await;
        let mut ws = m.st.hub.subscribe(m.equipe);
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "create_board",
            json!({ "title": "Principe de jeu" }),
        )
        .await;
        assert!(!err, "{txt}");
        let bid = serde_json::from_str::<Value>(&txt).unwrap()["board"]
            .as_i64()
            .unwrap();
        let (err, txt) = mcp_call(&m.st, &t, "upsert_board_objects", json!({ "board": bid, "objects": [
            { "kind": "frame", "x": 0, "y": 0, "w": 800, "h": 400, "text": "Boucle de jeu" },
            { "kind": "sticky", "x": 20, "y": 60, "w": 160, "h": 120, "text": "Couper l'herbe", "shade": 2 },
            { "kind": "sticky", "x": 200, "y": 60, "w": 160, "h": 120, "text": "Vendre" },
            { "kind": "inconnu", "x": 0, "y": 0, "text": "non" },
            { "kind": "sticky", "x": 0, "y": 0, "text": "x".repeat(2001) },
        ] }))
        .await;
        assert!(!err, "{txt}");
        let r: Value = serde_json::from_str(&txt).unwrap();
        assert_eq!(r["ignored"], 2, "{txt}");
        assert!(
            r["details"].to_string().contains("inconnu")
                && r["details"].to_string().contains("2 000")
        );
        // Critère 1 : diffusé en direct aux membres qui ont le tableau ouvert.
        let mut vu = false;
        while let Ok(msg) = ws.try_recv() {
            let v: Value = serde_json::from_str(&msg).unwrap_or(Value::Null);
            if v["t"] == "board"
                && v["board"] == bid
                && v["objs"].as_array().map(|o| o.len()) == Some(3)
            {
                vu = true;
            }
        }
        assert!(vu, "op « board » diffusée");
        // Critère 2 : relire, modifier un texte, retirer.
        let id = r["ids"][1].as_str().unwrap().to_string();
        let (_, txt) = mcp_call(&m.st, &t, "get_board", json!({ "board": bid })).await;
        assert!(
            txt.contains("Couper l'herbe") && !txt.contains("__meta"),
            "{txt}"
        );
        let (err, txt) = mcp_call(&m.st, &t, "upsert_board_objects", json!({ "board": bid, "objects": [{ "id": id, "kind": "sticky", "x": 20, "y": 60, "text": "Couper et ramasser" }] })).await;
        assert!(!err, "{txt}");
        let (_, txt) = mcp_call(&m.st, &t, "get_board", json!({ "board": bid })).await;
        assert!(txt.contains("Couper et ramasser") && !txt.contains("Couper l'herbe"));
        let (err, _) = mcp_call(
            &m.st,
            &t,
            "delete_board_objects",
            json!({ "board": bid, "ids": [id] }),
        )
        .await;
        assert!(!err);
        let (_, txt) = mcp_call(&m.st, &t, "get_board", json!({ "board": bid })).await;
        assert!(!txt.contains("Couper et ramasser") && txt.contains("Vendre"));
        // Un tableau d'une autre map reste introuvable.
        let autre: i64 = q(&m.st, &format!("INSERT INTO boards (map_id, title, objects) VALUES ({}, 'Secret', '{{}}') RETURNING id", m.autre)).await;
        let (err, msg) = mcp_call(&m.st, &t, "get_board", json!({ "board": autre })).await;
        assert!(err && msg.contains("introuvable"), "{msg}");
        // Critère 4 : documentation en Markdown, avec l'ancienne version gardée.
        let (err, txt) = mcp_call(&m.st, &t, "write_page", json!({ "markdown": "# Règles\n\n## Objectif\nCouper toute l'herbe.\n\n- Un joueur\n- [ ] Tester\n\n| Pièce | Prix |\n| --- | --- |\n| Faux | 10 |" })).await;
        assert!(!err, "{txt}");
        let pid = serde_json::from_str::<Value>(&txt).unwrap()["page"]
            .as_i64()
            .unwrap();
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "write_page",
            json!({ "page": pid, "markdown": "## Objectif\nCouper l'herbe en 5 minutes." }),
        )
        .await;
        assert!(!err, "{txt}");
        let (_, txt) = mcp_call(&m.st, &t, "read_page", json!({ "page": pid })).await;
        assert!(
            txt.contains("# Règles") && txt.contains("5 minutes"),
            "{txt}"
        );
        let versions: Vec<String> =
            sqlx::query_scalar("SELECT blocks FROM page_versions WHERE page_id = ? ORDER BY id")
                .bind(pid)
                .fetch_all(&m.st.db)
                .await
                .unwrap();
        assert!(
            versions.iter().any(|b| b.contains("Couper toute l'herbe")),
            "ancienne version gardée"
        );
        assert!(versions.last().unwrap().contains("5 minutes"));
        let (_, txt) = mcp_call(&m.st, &t, "list_pages", json!({})).await;
        assert!(txt.contains("Règles"));
        // Critère 5 : jalon visible dans le planning.
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "add_milestone",
            json!({ "title": "Bêta fermée", "date": "2026-12-15", "time": "18:00" }),
        )
        .await;
        assert!(!err, "{txt}");
        let (_, txt) = mcp_call(&m.st, &t, "list_milestones", json!({})).await;
        assert!(
            txt.contains("Bêta fermée") && txt.contains("2026-12-15"),
            "{txt}"
        );
        let (err, msg) = mcp_call(
            &m.st,
            &t,
            "add_milestone",
            json!({ "title": "Sans date", "date": "demain" }),
        )
        .await;
        assert!(err && msg.contains("Date invalide"), "{msg}");
        // Critère 6, revu par #594 (décision du 28/11) : en lecture seule, les écritures sont listées avec la mention
        // « lecture seule pour l'instant » et refusées à l'appel ; les lectures marchent.
        let l = jeton(&m, Some(m.equipe), "read").await;
        let outils: Value = serde_json::from_str(&outils_visibles(&m.st, &l).await).unwrap();
        let liste = outils["result"]["tools"].as_array().unwrap().clone();
        let desc = |o: &str| {
            liste
                .iter()
                .find(|t| t["name"] == o)
                .and_then(|t| t["description"].as_str())
                .unwrap_or_else(|| panic!("{o} absent en lecture seule"))
                .to_string()
        };
        assert!(!desc("list_boards").contains("lecture seule pour l'instant"));
        for o in [
            "create_board",
            "upsert_board_objects",
            "delete_board_objects",
            "write_page",
            "add_milestone",
        ] {
            assert!(
                desc(o).starts_with("(lecture seule pour l'instant"),
                "{o} : {}",
                desc(o)
            );
            let (err, msg) = mcp_call(&m.st, &l, o, json!({ "board": bid, "objects": [], "ids": [], "markdown": "x", "title": "x", "date": "2026-12-01" })).await;
            assert!(err && msg.contains("lecture seule"), "{o} : {msg}");
        }
        for o in ["list_boards", "get_board", "list_pages", "list_milestones"] {
            let (err, msg) = mcp_call(&m.st, &l, o, json!({ "board": bid })).await;
            assert!(!err, "{o} : {msg}");
        }
    }

    /// #152, critère 5 : uefn_status d'une map jamais reliée renvoie « unlinked » avec une phrase claire.
    #[tokio::test]
    async fn statut_map_non_reliee() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "read").await;
        let (err, txt) = mcp_call(&m.st, &t, "uefn_status", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        assert_eq!(v["status"], "unlinked");
        assert!(v["message"].as_str().unwrap().contains("Aucun projet UEFN"));
    }

    /// #788 : read_journal lit le journal par pages et le détail d'une action, même pour une clé en lecture seule.
    #[tokio::test]
    async fn lire_le_journal() {
        let m = monde().await;
        for i in 0..60 {
            sqlx::query("INSERT INTO uefn_actions (map_id, action, args, summary, before, status) VALUES (?, 'actor_update', ?, ?, ?, 'done')")
                .bind(m.equipe)
                .bind(json!({ "ids": ["A"], "patches": [{ "id": "A", "changes": { "transform": { "location": [i, 0, 0], "rotation": [0, 0, 0], "scale": [1, 1, 1] } } }] }).to_string())
                .bind(format!("n{i}"))
                .bind(json!([{ "id": "A", "changes": { "transform": { "location": [0, 0, 0], "rotation": [0, 0, 0], "scale": [1, 1, 1] } } }]).to_string())
                .execute(&m.st.db).await.unwrap();
        }
        let t = jeton(&m, Some(m.equipe), "read").await;
        let (err, txt) = mcp_call(&m.st, &t, "read_journal", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        assert_eq!(v["count"], 50);
        let (_, txt) = mcp_call(
            &m.st,
            &t,
            "read_journal",
            json!({ "before": v["next_before"] }),
        )
        .await;
        let v2: Value = serde_json::from_str(&txt).unwrap();
        assert_eq!(v2["count"], 10);
        assert!(v2["next_before"].is_null());
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "read_journal",
            json!({ "id": v["actions"][0]["id"] }),
        )
        .await;
        assert!(!err, "{txt}");
        let d: Value = serde_json::from_str(&txt).unwrap();
        assert_eq!(
            d["changes"][0]["after"]["transform"]["location"],
            json!([59, 0, 0])
        );
        assert_eq!(
            d["changes"][0]["before"]["transform"]["scale"],
            json!([1, 1, 1])
        );
    }

    /// #298, critère 5 : next_task ne propose pas une tâche dont une dépendance n'est pas faite.
    #[tokio::test]
    async fn next_task_respecte_les_dependances() {
        let m = monde().await;
        let t = jeton(&m, None, "write").await;
        mcp_call(&m.st, &t, "use_map", json!({ "map": m.equipe })).await;
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Poser les bases" }),
        )
        .await;
        assert!(!err, "{txt}");
        let n1 = serde_json::from_str::<Value>(&txt).unwrap()["number"]
            .as_i64()
            .unwrap();
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "create_task",
            json!({ "title": "Tester les captures", "depends_on": [n1] }),
        )
        .await;
        assert!(!err, "{txt}");
        let (err, txt) = mcp_call(&m.st, &t, "next_task", json!({})).await;
        assert!(!err, "{txt}");
        assert!(
            txt.contains("Poser les bases") && !txt.contains("Tester les captures"),
            "{txt}"
        );
    }

    /// #731 : l'ordre change en temps réel (set_task_deps, blocage « à cause de #N ») ; on ne donne ni ne réserve
    /// une tâche qui attend encore une autre ; l'agent dont la tâche passe en attente est prévenu ; un bug passe devant.
    #[tokio::test]
    async fn ordre_des_taches_en_temps_reel() {
        let m = monde().await;
        let (orch, _) = agent(
            &m,
            m.equipe,
            "Claude chef",
            "claude_code",
            None,
            "-30 minutes",
        )
        .await;
        let (b, b_id) = agent(&m, m.equipe, "Agent B", "codex", None, "-5 minutes").await;
        let cree = |titre: &'static str, deps: Vec<i64>| {
            let (st, orch) = (m.st.clone(), orch.clone());
            async move {
                let (err, txt) = mcp_call(
                    &st,
                    &orch,
                    "create_task",
                    json!({ "title": titre, "depends_on": deps }),
                )
                .await;
                assert!(!err, "{txt}");
                serde_json::from_str::<Value>(&txt).unwrap()["number"]
                    .as_i64()
                    .unwrap()
            }
        };
        let a = cree("Réaligner les terrains", vec![]).await;
        let c = cree("Test du parcours", vec![]).await;
        let d = cree("Ambiance des terrains", vec![c]).await;
        let x = cree("Bug: on ne coupe plus l'herbe", vec![]).await;
        // Critère 4 : pas d'attribution d'une tâche qui attend.
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "assign_task",
            json!({ "number": d, "agent": "Agent B" }),
        )
        .await;
        assert!(
            err && txt.contains(&format!("Faites d'abord #{c}")),
            "{txt}"
        );
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "assign_task",
            json!({ "number": c, "agent": "Agent B" }),
        )
        .await;
        assert!(!err, "{txt}");
        let (err, txt) = mcp_call(&m.st, &b, "claim_task", json!({ "number": c })).await;
        assert!(!err, "{txt}");
        // Critère 1 et 5 : un retour passe devant la tâche de B, qui est prévenu.
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "set_task_deps",
            json!({ "number": c, "add": [a] }),
        )
        .await;
        assert!(
            !err && txt.contains(&format!("attend maintenant #{a}")),
            "{txt}"
        );
        let msg: String = sqlx::query_scalar(
            "SELECT body FROM agent_messages WHERE agent_id = ? ORDER BY id DESC LIMIT 1",
        )
        .bind(b_id)
        .fetch_one(&m.st.db)
        .await
        .unwrap();
        assert!(
            msg.contains(&format!("Priorité changée : #{c} attend maintenant #{a}")),
            "{msg}"
        );
        let (err, txt) = mcp_call(&m.st, &b, "next_task", json!({})).await;
        assert!(
            !err && txt.contains("en_attente") && txt.contains(&format!("Faites d'abord #{a}")),
            "{txt}"
        );
        // Critère 3 : la chaîne indirecte donne la première tâche prenable.
        let (err, txt) = mcp_call(&m.st, &b, "claim_task", json!({ "number": d })).await;
        assert!(
            err && txt.contains(&format!("#{d} attend #{c}. Faites d'abord #{a}.")),
            "{txt}"
        );
        // Boucle et tâche inconnue refusées, retrait possible.
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "set_task_deps",
            json!({ "number": a, "add": [d] }),
        )
        .await;
        assert!(err && txt.contains("boucle"), "{txt}");
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "set_task_deps",
            json!({ "number": a, "add": [999] }),
        )
        .await;
        assert!(err && txt.contains("#999"), "{txt}");
        let (err, txt) = mcp_call(
            &m.st,
            &orch,
            "set_task_deps",
            json!({ "number": c, "remove": [a] }),
        )
        .await;
        assert!(
            !err && txt.contains(&format!("n'attend plus #{a}")),
            "{txt}"
        );
        // Critère 2 : bloquer « en attente de #a » crée la dépendance.
        let (err, txt) = mcp_call(
            &m.st,
            &b,
            "set_task_status",
            json!({ "number": c, "status": "blocked", "note": format!("en attente de #{a}") }),
        )
        .await;
        assert!(!err, "{txt}");
        let deps: Vec<i64> = sqlx::query_scalar("SELECT d.number FROM task_deps x JOIN tasks t ON t.id = x.task_id JOIN tasks d ON d.id = x.depends_on WHERE t.map_id = ? AND t.number = ?")
            .bind(m.equipe).bind(c).fetch_all(&m.st.db).await.unwrap();
        assert_eq!(deps, vec![a]);
        // Un bug passe avant le reste dans les suggestions.
        let (err, txt) = mcp_call(&m.st, &orch, "next_task", json!({})).await;
        assert!(!err, "{txt}");
        let v: Value = serde_json::from_str(&txt).unwrap();
        assert_eq!(v["suggestions"][0]["number"].as_i64(), Some(x), "{txt}");
    }

    #[tokio::test]
    async fn lecture_seule_sur_toutes_les_maps() {
        let m = monde().await;
        let t = jeton(&m, None, "read").await;
        // Choisir une map reste permis, modifier non, sur chaque map.
        for map in [m.perso, m.equipe] {
            let (err, txt) = mcp_call(&m.st, &t, "use_map", json!({ "map": map })).await;
            assert!(!err, "{txt}");
            let (err, msg) = mcp_call(&m.st, &t, "create_task", json!({ "title": "Non" })).await;
            assert!(err && msg.contains("lecture seule"), "{msg}");
            let (err, _) = mcp_call(&m.st, &t, "list_tasks", json!({})).await;
            assert!(!err);
        }
    }

    /// #649 : end_session (ou sa tâche passée à « fait », ou libérée) retire l'agent du studio ; tout appel suivant
    /// l'y remet. end_session est permis à tous les rôles, même en lecture seule.
    #[tokio::test]
    async fn fin_de_session_signalee() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "write").await;
        let fini = |m: &Monde, t: &str| {
            let (st, h) = (m.st.clone(), sha256_hex(t));
            async move {
                sqlx::query_scalar::<_, bool>(
                    "SELECT fini_at IS NOT NULL FROM api_tokens WHERE token_hash = ?",
                )
                .bind(h)
                .fetch_one(&st.db)
                .await
                .unwrap()
            }
        };
        let (err, txt) = mcp_call(&m.st, &t, "claim_task", json!({ "number": 1 })).await;
        assert!(!err, "{txt}");
        assert!(!fini(&m, &t).await);
        // end_session : tâche non faite libérée, agent fini, et l'écran des agents le dit.
        let (err, txt) = mcp_call(&m.st, &t, "end_session", json!({})).await;
        assert!(!err, "{txt}");
        assert!(txt.contains("libérée"), "{txt}");
        assert!(fini(&m, &t).await);
        let tache: Option<i64> =
            sqlx::query_scalar("SELECT task_id FROM api_tokens WHERE token_hash = ?")
                .bind(sha256_hex(&t))
                .fetch_one(&m.st.db)
                .await
                .unwrap();
        assert_eq!(tache, None);
        let u = AuthUser {
            id: m.uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let Json(liste) = crate::agents::list(State(m.st.clone()), u.clone(), Path(m.equipe))
            .await
            .unwrap();
        assert_eq!(liste[0]["fini"], true);
        // Il reprend : n'importe quel appel efface la fin.
        mcp_call(&m.st, &t, "list_tasks", json!({})).await;
        assert!(!fini(&m, &t).await);
        let Json(liste) = crate::agents::list(State(m.st.clone()), u, Path(m.equipe))
            .await
            .unwrap();
        assert_eq!(liste[0]["fini"], false);
        // Sa tâche réservée passée à « fait » : fini aussi.
        mcp_call(&m.st, &t, "claim_task", json!({ "number": 1 })).await;
        let (err, txt) = mcp_call(
            &m.st,
            &t,
            "set_task_status",
            json!({ "number": 1, "status": "done" }),
        )
        .await;
        assert!(!err, "{txt}");
        assert!(fini(&m, &t).await);
        // release_task : fini aussi.
        sqlx::query("INSERT INTO tasks (map_id, number, title) VALUES (?, 2, 'Deux')")
            .bind(m.equipe)
            .execute(&m.st.db)
            .await
            .unwrap();
        mcp_call(&m.st, &t, "claim_task", json!({ "number": 2 })).await;
        assert!(!fini(&m, &t).await);
        mcp_call(&m.st, &t, "release_task", json!({})).await;
        assert!(fini(&m, &t).await);
        // Tous les rôles, et la lecture seule, ont end_session.
        let (lecteur, _) = agent(
            &m,
            m.equipe,
            "Lecteur",
            "codex",
            Some("level_designer"),
            "-1 minutes",
        )
        .await;
        assert!(outils_visibles(&m.st, &lecteur)
            .await
            .contains("end_session"));
        sqlx::query("UPDATE api_tokens SET scope = 'read' WHERE token_hash = ?")
            .bind(sha256_hex(&lecteur))
            .execute(&m.st.db)
            .await
            .unwrap();
        let (err, txt) = mcp_call(&m.st, &lecteur, "end_session", json!({})).await;
        assert!(!err, "{txt}");
    }

    #[tokio::test]
    async fn revoquer_et_changer_de_map_libere_la_tache() {
        let m = monde().await;
        let t = jeton(&m, Some(m.equipe), "write").await;
        let (err, txt) = mcp_call(&m.st, &t, "claim_task", json!({ "number": 1 })).await;
        assert!(!err, "{txt}");
        mcp_call(&m.st, &t, "use_map", json!({ "map": m.perso })).await;
        let tache: Option<i64> =
            sqlx::query_scalar("SELECT task_id FROM api_tokens WHERE token_hash = ?")
                .bind(sha256_hex(&t))
                .fetch_one(&m.st.db)
                .await
                .unwrap();
        assert_eq!(tache, None, "la tâche de l'ancienne map est libérée");
        // Révoqué : le jeton ne marche plus du tout.
        let u = AuthUser {
            id: m.uid,
            email: "ia@a.fr".into(),
            name: "Yanis".into(),
            sid: String::new(),
        };
        let id: i64 = sqlx::query_scalar("SELECT id FROM api_tokens WHERE token_hash = ?")
            .bind(sha256_hex(&t))
            .fetch_one(&m.st.db)
            .await
            .unwrap();
        delete_token(State(m.st.clone()), u, Path(id))
            .await
            .unwrap();
        let mut h = HeaderMap::new();
        h.insert("authorization", format!("Bearer {t}").parse().unwrap());
        let r = mcp(
            State(m.st.clone()),
            h,
            axum::extract::Query(McpQ { token: None }),
            Json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })),
        )
        .await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    }

    /// La migration 0034 garde un ancien jeton de map (sa map devient la map de travail) et son journal.
    #[tokio::test]
    async fn migration_garde_les_anciens_jetons() {
        use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
        use std::str::FromStr;
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::from_str("sqlite::memory:")
                    .unwrap()
                    .foreign_keys(true),
            )
            .await
            .unwrap();
        let mut avant = sqlx::migrate!("./migrations");
        avant.migrations = std::borrow::Cow::Owned(
            avant
                .migrations
                .iter()
                .filter(|m| m.version < 34)
                .cloned()
                .collect(),
        );
        avant.run(&db).await.unwrap();
        let ex = |sql: &'static str| {
            let db = db.clone();
            async move {
                sqlx::query(sql).execute(&db).await.unwrap();
            }
        };
        ex("INSERT INTO users (id, email, name, password_hash) VALUES (1, 'a@a.fr', 'A', 'x')")
            .await;
        ex("INSERT INTO studios (id, name) VALUES (1, 'S')").await;
        ex("INSERT INTO maps (id, studio_id, name) VALUES (7, 1, 'M')").await;
        ex("INSERT INTO tasks (id, map_id, number, title) VALUES (3, 7, 1, 'T')").await;
        ex("INSERT INTO api_tokens (id, user_id, map_id, name, token_hash, kind, scope, calls, task_id) VALUES (5, 1, 7, 'Vieux', 'h', 'codex', 'read', 9, 3)").await;
        ex("INSERT INTO uefn_actions (id, map_id, user_id, source, action, args, summary, status, agent_id) VALUES (11, 7, 1, 'mcp', 'save', '{}', 'x', 'done', 5)").await;
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        let r: (Option<i64>, String, String, i64, Option<i64>) = sqlx::query_as(
            "SELECT map_id, kind, scope, calls, task_id FROM api_tokens WHERE id = 5",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(r, (Some(7), "codex".into(), "read".into(), 9, Some(3)));
        let agent: Option<i64> =
            sqlx::query_scalar("SELECT agent_id FROM uefn_actions WHERE id = 11")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(agent, Some(5), "le journal garde l'agent");
        // La map supprimée : le jeton reste, sans map de travail ; le journal disparaît avec la map.
        ex("DELETE FROM maps WHERE id = 7").await;
        let m: Option<i64> = sqlx::query_scalar("SELECT map_id FROM api_tokens WHERE id = 5")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(m, None);
        // Supprimer le jeton vide toujours l'agent du journal (clé étrangère vers la nouvelle table).
        ex("INSERT INTO maps (id, studio_id, name) VALUES (8, 1, 'N')").await;
        ex("INSERT INTO uefn_actions (id, map_id, user_id, source, action, args, summary, status, agent_id) VALUES (12, 8, 1, 'mcp', 'save', '{}', 'x', 'done', 5)").await;
        ex("DELETE FROM api_tokens WHERE id = 5").await;
        let agent: Option<i64> =
            sqlx::query_scalar("SELECT agent_id FROM uefn_actions WHERE id = 12")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(agent, None);
    }
}

#[cfg(test)]
mod tests_decor {
    use super::*;
    use crate::uefn::check_mesh_args;

    /// Poser un mesh (#148) : arguments refusés en français avant tout envoi, forme de base traduite en chemin.
    #[test]
    fn mesh_valide_ou_refuse() {
        let mut a =
            json!({ "shape": "plan", "name": "Sol", "location": [0, 0, 0], "scale": [20, 20, 1] });
        assert_eq!(check_mesh_args(&mut a).unwrap(), "Sol (Plane)");
        assert_eq!(a["mesh"], "/Engine/BasicShapes/Plane");
        assert!(a.get("shape").is_none());
        let mut a = json!({ "mesh": "/Projet/POP/Bloc" });
        assert_eq!(check_mesh_args(&mut a).unwrap(), "Bloc");
        for bad in [
            json!({}),
            json!({ "shape": "plan", "mesh": "/Game/X" }),
            json!({ "shape": "pyramide" }),
            json!({ "mesh": "Game/X" }),
            json!({ "shape": "cube", "scale": [0, 1, 1] }),
            json!({ "shape": "cube", "scale": [1, 1, 5000] }),
            json!({ "shape": "cube", "scale": [1, 1] }),
            json!({ "shape": "cube", "location": [0, 0, 3_000_000] }),
            json!({ "shape": "cube", "location": ["a", 0, 0] }),
            json!({ "shape": "cube", "rotation": [0, 9999, 0] }),
        ] {
            let mut b = bad.clone();
            let e = check_mesh_args(&mut b)
                .err()
                .unwrap_or_else(|| panic!("accepté : {bad}"));
            assert!(matches!(e, AppError::BadRequest(_)), "{bad}");
        }
    }

    /// Couleur de blockout (#667) : rôle de la palette ou #RRGGBB, le reste refusé avec les rôles possibles.
    #[test]
    fn mesh_en_couleur() {
        let mut a = json!({ "shape": "cube", "name": "Mur nord", "color": " Mur " });
        assert_eq!(check_mesh_args(&mut a).unwrap(), "Mur nord (Cube) · mur");
        assert_eq!(a["color"], "#454B55");
        assert_eq!(a["color_name"], "mur");
        let mut a = json!({ "shape": "cube", "color": "#ff8800" });
        assert_eq!(check_mesh_args(&mut a).unwrap(), "Cube · #FF8800");
        assert_eq!(a["color"], "#FF8800");
        let mut a = json!({ "shape": "cube", "color_name": "x" });
        check_mesh_args(&mut a).unwrap();
        assert!(a.get("color").is_none() && a.get("color_name").is_none());
        for c in ["violet", "#FF88", "FF8800", "#GG0000"] {
            let mut a = json!({ "shape": "cube", "color": c });
            let e = check_mesh_args(&mut a).err().unwrap();
            let AppError::BadRequest(m) = e else {
                panic!("{c}")
            };
            assert!(m.contains("equipe-a") && m.contains("#RRGGBB"), "{m}");
        }
        // Chaque rôle de la palette est expliqué dans la compétence.
        let skill = include_str!("../skills/blockout.md");
        for (n, hex) in crate::uefn::BLOCKOUT_PALETTE {
            assert!(
                skill.contains(&format!("`{n}`")) && skill.contains(hex),
                "{n}"
            );
        }
    }

    fn reglages() -> Value {
        json!({ "id": "L.Ile", "settings": [
            { "name": "MaxPlayers", "displayName": "Max Players", "currentValue": "16", "currentLabel": "16",
              "allowedValues": [{ "label": "12", "value": "12" }, { "label": "16", "value": "16" }] },
            { "name": "TeamMode", "displayName": "Teams", "currentValue": "0", "currentLabel": "Free for all",
              "allowedValues": [{ "label": "Free for all", "value": "0" }, { "label": "Teams", "value": "1" }] }
        ] })
    }

    /// Réglages de l'île (#148) : nom inconnu ou valeur non permise refusés, libellé accepté, ancienne valeur gardée.
    #[test]
    fn reglages_de_l_ile() {
        let r = reglages();
        let w = |v: Value| v.as_object().unwrap().clone();
        let (id, opts, cur) =
            island_check(&r, &w(json!({ "MaxPlayers": 12, "TeamMode": "teams" }))).unwrap();
        assert_eq!(id, "L.Ile");
        assert_eq!(opts, json!({ "MaxPlayers": "12", "TeamMode": "1" }));
        assert!(cur.contains(&("MaxPlayers".into(), json!("16"))));
        assert!(island_check(&r, &w(json!({ "MaxPlayers": "17" }))).is_err());
        assert!(island_check(&r, &w(json!({ "Inconnu": "1" }))).is_err());
        assert!(island_check(&r, &w(json!({ "MaxPlayers": [1] }))).is_err());
        assert!(island_check(
            &json!({ "settings": [] }),
            &w(json!({ "MaxPlayers": "12" }))
        )
        .is_err());
        // Vue rendue à l'IA : valeurs permises seulement pour les noms demandés.
        let v = island_view(&r, &[]);
        assert_eq!(v["count"], 2);
        assert!(v["settings"][0].get("allowed").is_none());
        let v = island_view(&r, &["MaxPlayers".into()]);
        assert_eq!(v["settings"][0]["allowed"], json!(["12", "16"]));
    }
}

/// Message de `uefn_status` (#603) : l'état, et sur quel PC et pour quel membre la map est reliée. Plusieurs PC
/// peuvent relier la même map (#439) : sans ce nom, une IA ou un humain croit que « son » relais marche.
pub(crate) fn message_statut(status: &str, device: &Value, relays: &[Value]) -> String {
    let chez = |d: &Value| {
        let pc = d["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("PC inconnu");
        match d["owner"].as_str().filter(|s| !s.is_empty()) {
            Some(qui) => format!("{pc} ({qui})"),
            None => pc.to_string(),
        }
    };
    let mut m = match status {
        "connected" => format!("UEFN est ouvert et relié sur le PC {} : les actions partent tout de suite.", chez(device)),
        "closed" => format!("Le relais tourne sur le PC {} mais UEFN y est fermé : les actions attendent son ouverture.", chez(device)),
        "autre" => format!("UEFN est ouvert sur le PC {}, mais sur un autre projet, qui n'est pas relié à cette map : les actions sont refusées. Demandez à votre humain d'ouvrir le projet de la map dans UEFN.", chez(device)),
        "unlinked" => "Aucun projet UEFN n'est relié à cette map par votre humain (son POP Forge) : demandez-lui de relier son projet (Paramètres → POP Forge → code d'appairage). Les actions UEFN seront mises en attente.".to_string(),
        _ => "Le POP Forge de votre humain est hors ligne pour cette map : les actions attendent qu'il revienne.".to_string(),
    };
    // Relais d'autres membres (#795) : montrés en information, jamais pilotés.
    let autres: Vec<&Value> = relays.iter().filter(|r| r["mine"] == false).collect();
    if !autres.is_empty() && !matches!(status, "connected" | "closed" | "autre") {
        let qui: Vec<String> = autres.iter().map(|r| chez(r)).collect();
        m.push_str(&format!(
            " Un autre membre a un relais connecté ({}), mais POP n'envoie jamais vos actions sur le PC d'un autre membre.",
            qui.join(", ")
        ));
    }
    if relays.len() > 1 {
        let liste: Vec<String> = relays
            .iter()
            .map(|r| {
                format!(
                    "{} (UEFN {}{})",
                    chez(r),
                    if r["uefn"] == "connected" {
                        "ouvert"
                    } else {
                        "fermé"
                    },
                    if r["mine"] == false {
                        ", pas votre PC"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        m.push_str(&format!(
            " {} relais connectés : {}.",
            relays.len(),
            liste.join(", ")
        ));
    }
    m
}
