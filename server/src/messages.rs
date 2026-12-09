//! Parler à ses IA depuis Forge (#381) : un fil de messages par agent, et « à toute l'équipe » (copié dans le fil de
//! chacune de ses IA sur la map). L'IA lit ses messages avec `read_messages` (signalés aussi par `next_task`) et
//! répond avec `send_message`. Seul le propriétaire d'une IA lui écrit et lit son fil (#376).
use crate::{
    access::{map_ctx, notify},
    auth::{random_token, AuthUser},
    error::{bad, check_len, ApiResult, AppError},
    s3::S3,
    AppState,
};
use axum::{
    extract::{Path, State},
    response::{IntoResponse, Redirect, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

async fn mon_agent(st: &AppState, mid: i64, aid: i64, uid: i64) -> Result<(), AppError> {
    let ok: Option<i64> =
        sqlx::query_scalar("SELECT id FROM api_tokens WHERE id = ? AND map_id = ? AND user_id = ?")
            .bind(aid)
            .bind(mid)
            .bind(uid)
            .fetch_optional(&st.db)
            .await?;
    ok.map(|_| ()).ok_or(AppError::NotFound)
}

/// Fils de discussion d'un agent (#473) : le terminal (aucun) ou un outil de Forge.
pub const CANAUX: &[&str] = &["miniature", "studio3d"];

/// Fil d'un agent : 100 derniers messages d'un fil (`canal` : None = terminal), du plus ancien au plus récent.
/// `image` (#758) : adresse POP de l'image du message, lisible seulement par le propriétaire de l'agent ;
/// `schema` : le schéma Mermaid montré par l'agent.
pub async fn fil(st: &AppState, aid: i64, canal: Option<&str>) -> Result<Value, AppError> {
    type Ligne = (
        i64,
        i64,
        Option<String>,
        bool,
        bool,
        String,
        String,
        Option<String>,
        bool,
        Option<String>,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<Ligne> = sqlx::query_as(
        "SELECT m.id, m.map_id, u.name, m.de_ia, m.equipe, m.body, m.created_at, m.read_at, m.image_key IS NOT NULL, m.schema_mermaid,
                m.from_agent_id, fa.name, m.kind, m.about
         FROM agent_messages m LEFT JOIN users u ON u.id = m.user_id LEFT JOIN api_tokens fa ON fa.id = m.from_agent_id
         WHERE m.agent_id = ? AND m.canal IS ? ORDER BY m.id DESC LIMIT 100",
    )
    .bind(aid).bind(canal).fetch_all(&st.db).await?;
    // #1141 : `from_agent` : l'autre agent qui a écrit (et `author` son humain), ou celui dont l'humain répond (kind « humain »).
    Ok(json!(rows.into_iter().rev().map(|(id, mid, qui, ia, eq, b, at, lu, img, schema, fa, fa_nom, kind, about)| json!({
        "id": id, "from": if ia { "ia" } else { "humain" }, "author": qui, "team": eq, "body": b, "at": at, "read": lu.is_some(),
        "image": img.then(|| format!("/api/maps/{mid}/agents/{aid}/messages/{id}/image")), "schema": schema,
        "from_agent": fa.map(|i| json!({ "id": i, "name": fa_nom })), "kind": kind, "about": about,
    })).collect::<Vec<_>>()))
}

/// `GET /api/maps/{mid}/agents/{aid}/messages/{id}/image` (#758) : l'image d'un message, pour le propriétaire de
/// l'agent seulement (membre du studio de la map) ; renvoie vers un lien signé de 5 minutes.
pub async fn route_image(
    State(st): State<AppState>,
    u: AuthUser,
    Path((mid, aid, id)): Path<(i64, i64, i64)>,
) -> Result<Response, AppError> {
    image_de(&st, &u, (mid, aid, id), || {
        crate::s3::requis("images des messages")
    })
    .await
}

async fn image_de(
    st: &AppState,
    u: &AuthUser,
    (mid, aid, id): (i64, i64, i64),
    stockage: impl Fn() -> Result<S3, AppError>,
) -> Result<Response, AppError> {
    crate::billing::require_forge(st, u.id).await?;
    map_ctx(st, u, mid).await?;
    mon_agent(st, mid, aid, u.id).await?;
    let key: String = sqlx::query_scalar(
        "SELECT image_key FROM agent_messages WHERE id = ? AND agent_id = ? AND map_id = ? AND image_key IS NOT NULL",
    )
    .bind(id)
    .bind(aid)
    .bind(mid)
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::NotFound)?;
    let s3 = stockage()?;
    Ok(Redirect::temporary(&s3.presign("GET", &key, 300, chrono::Utc::now())).into_response())
}

#[derive(Deserialize)]
pub struct MessageIn {
    body: String,
    /// « Envoyer à toutes » (#801) : seulement les agents affichés sur la page (toujours parmi les siens).
    #[serde(default)]
    agents: Option<Vec<i64>>,
    /// Répondre à l'agent d'un autre membre qui a écrit à cet agent (#1141).
    #[serde(default)]
    to_agent: Option<i64>,
    /// Répondre à l'humain d'un autre membre qui a demandé la libération à cet agent (#1155).
    #[serde(default)]
    to_user: Option<i64>,
}

fn texte(b: &str) -> Result<String, AppError> {
    let b = b.trim().to_string();
    check_len("Message", &b, 1, 4000)?;
    Ok(b)
}

/// `GET /api/maps/{mid}/agents/{aid}/messages`
pub async fn route_fil(
    State(st): State<AppState>,
    u: AuthUser,
    Path((mid, aid)): Path<(i64, i64)>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Value> {
    crate::billing::require_forge(&st, u.id).await?;
    map_ctx(&st, &u, mid).await?;
    mon_agent(&st, mid, aid, u.id).await?;
    let canal = q
        .get("canal")
        .map(String::as_str)
        .filter(|c| CANAUX.contains(c));
    Ok(Json(fil(&st, aid, canal).await?))
}

/// `POST /api/maps/{mid}/agents/{aid}/messages` : écrire à une de ses IA.
pub async fn route_ecrire(
    State(st): State<AppState>,
    u: AuthUser,
    Path((mid, aid)): Path<(i64, i64)>,
    Json(b): Json<MessageIn>,
) -> ApiResult<Value> {
    crate::billing::require_forge(&st, u.id).await?;
    map_ctx(&st, &u, mid).await?;
    mon_agent(&st, mid, aid, u.id).await?;
    let (vers, vers_humain) = (b.to_agent, b.to_user);
    let b = texte(&b.body)?;
    if let Some(t) = vers {
        return Ok(Json(repondre_humain(&st, mid, aid, t, u.id, &b).await?));
    }
    if let Some(h) = vers_humain {
        // #1155 : seulement à l'humain qui a demandé la libération à cet agent. Marqué lu pour l'agent : c'est la
        // réponse de son humain à quelqu'un d'autre, pas une consigne.
        let a_demande: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM agent_messages WHERE agent_id = ? AND user_id = ? AND from_agent_id IS NULL AND kind = 'liberation' LIMIT 1",
        )
        .bind(aid)
        .bind(h)
        .fetch_optional(&st.db)
        .await?;
        if a_demande.is_none() || h == u.id {
            return Err(bad(
                "Vous ne pouvez répondre qu'à un humain qui a écrit à votre agent.",
            ));
        }
        sqlx::query(
            "INSERT INTO agent_messages (map_id, agent_id, user_id, body, kind, to_user_id, read_at) VALUES (?, ?, ?, ?, 'humain', ?, datetime('now'))",
        )
        .bind(mid)
        .bind(aid)
        .bind(u.id)
        .bind(&b)
        .bind(h)
        .execute(&st.db)
        .await?;
        notify(&st, mid, json!({ "t": "refresh", "what": "messages" }));
        return Ok(Json(json!({ "ok": true })));
    }
    sqlx::query("INSERT INTO agent_messages (map_id, agent_id, user_id, body) VALUES (?, ?, ?, ?)")
        .bind(mid)
        .bind(aid)
        .bind(u.id)
        .bind(&b)
        .execute(&st.db)
        .await?;
    // #1162 : répondre à son agent, c'est avoir lu ce qu'il a écrit.
    marquer_vu(&st, aid).await?;
    notify(&st, mid, json!({ "t": "refresh", "what": "messages" }));
    Ok(Json(json!({ "ok": true })))
}

/// Messages d'agents encore à lire (#1162) : pour chaque agent de `uid` sur la map, le dernier message qu'il a écrit à
/// son humain (`send_message`, fil terminal, pas une copie d'un message à un autre agent) que l'humain n'a pas encore vu,
/// écrit depuis le dernier message de l'humain et depuis moins de 2 jours (les anciens messages ne réveillent rien).
pub async fn a_lire(st: &AppState, mid: i64, uid: i64) -> Result<Value, AppError> {
    let rows: Vec<(i64, i64, String, String)> = sqlx::query_as(
        "SELECT m.agent_id, m.id, m.body, m.created_at FROM agent_messages m JOIN api_tokens a ON a.id = m.agent_id
         WHERE m.map_id = ? AND a.user_id = ? AND m.de_ia = 1 AND m.canal IS NULL AND m.kind IS NULL AND m.vu_at IS NULL
           AND m.created_at > datetime('now', '-2 days')
           AND m.id > COALESCE((SELECT MAX(h.id) FROM agent_messages h WHERE h.agent_id = m.agent_id AND h.de_ia = 0 AND h.canal IS NULL), 0)
           AND m.id = (SELECT MAX(d.id) FROM agent_messages d WHERE d.agent_id = m.agent_id AND d.de_ia = 1 AND d.canal IS NULL AND d.kind IS NULL)
         ORDER BY m.id",
    )
    .bind(mid)
    .bind(uid)
    .fetch_all(&st.db)
    .await?;
    Ok(json!(rows
        .into_iter()
        .map(|(aid, id, b, at)| json!({ "agent_id": aid, "id": id, "body": b, "at": at }))
        .collect::<Vec<_>>()))
}

/// L'humain a vu ce que son agent `aid` lui a écrit (#1162).
async fn marquer_vu(st: &AppState, aid: i64) -> Result<u64, AppError> {
    Ok(sqlx::query(
        "UPDATE agent_messages SET vu_at = datetime('now') WHERE agent_id = ? AND de_ia = 1 AND vu_at IS NULL",
    )
    .bind(aid)
    .execute(&st.db)
    .await?
    .rows_affected())
}

/// `GET /api/maps/{mid}/agents/a_lire` (#1162) : ce que mes agents m'ont écrit et que je n'ai pas encore lu.
pub async fn route_a_lire(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    Ok(Json(a_lire(&st, mid, u.id).await?))
}

/// `POST /api/maps/{mid}/agents/{aid}/messages/vu` (#1162) : j'ai ouvert la discussion de mon agent.
pub async fn route_vu(
    State(st): State<AppState>,
    u: AuthUser,
    Path((mid, aid)): Path<(i64, i64)>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    mon_agent(&st, mid, aid, u.id).await?;
    let n = marquer_vu(&st, aid).await?;
    if n > 0 {
        notify(&st, mid, json!({ "t": "refresh", "what": "messages" }));
    }
    Ok(Json(json!({ "ok": true, "seen": n })))
}

/// `POST /api/maps/{mid}/agents/messages` : écrire à toutes ses IA de la map.
pub async fn route_equipe(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Json(b): Json<MessageIn>,
) -> ApiResult<Value> {
    crate::billing::require_forge(&st, u.id).await?;
    map_ctx(&st, &u, mid).await?;
    let choix = b.agents.clone();
    let b = texte(&b.body)?;
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM api_tokens WHERE map_id = ? AND user_id = ? AND scope <> 'off'",
    )
    .bind(mid)
    .bind(u.id)
    .fetch_all(&st.db)
    .await?;
    let ids: Vec<i64> = match &choix {
        Some(choix) => ids.into_iter().filter(|i| choix.contains(i)).collect(),
        None => ids,
    };
    if ids.is_empty() {
        return Err(bad("Aucune de vos IA ne travaille sur cette map."));
    }
    for a in &ids {
        sqlx::query("INSERT INTO agent_messages (map_id, agent_id, user_id, equipe, body) VALUES (?, ?, ?, 1, ?)").bind(mid).bind(a).bind(u.id).bind(&b).execute(&st.db).await?;
    }
    notify(&st, mid, json!({ "t": "refresh", "what": "messages" }));
    Ok(Json(json!({ "ok": true, "agents": ids.len() })))
}

/// MCP `read_messages` : messages non lus de l'humain pour cet agent (marqués lus).
pub async fn lire_pour_agent(st: &AppState, agent: i64) -> Result<Value, AppError> {
    type Ligne = (
        i64,
        Option<String>,
        bool,
        String,
        String,
        Option<String>,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<i64>,
        bool,
    );
    // #1155 : `de_humain` : la demande vient d'un humain d'un autre membre (pas de l'humain de cet agent).
    let rows: Vec<Ligne> = sqlx::query_as(
        "SELECT m.id, u.name, m.equipe, m.body, m.created_at, m.canal, m.from_agent_id, fa.name, m.kind, m.about,
                m.user_id, m.user_id IS NOT (SELECT o.user_id FROM api_tokens o WHERE o.id = m.agent_id)
         FROM agent_messages m LEFT JOIN users u ON u.id = m.user_id LEFT JOIN api_tokens fa ON fa.id = m.from_agent_id
         WHERE m.agent_id = ? AND m.de_ia = 0 AND m.read_at IS NULL ORDER BY m.id",
    )
    .bind(agent).fetch_all(&st.db).await?;
    sqlx::query("UPDATE agent_messages SET read_at = datetime('now') WHERE agent_id = ? AND de_ia = 0 AND read_at IS NULL").bind(agent).execute(&st.db).await?;
    let mid: Option<i64> = sqlx::query_scalar("SELECT map_id FROM api_tokens WHERE id = ?")
        .bind(agent)
        .fetch_optional(&st.db)
        .await?
        .flatten();
    if let (Some(m), false) = (mid, rows.is_empty()) {
        notify(st, m, json!({ "t": "refresh", "what": "messages" }));
    }
    let d_agents = rows.iter().any(|r| r.6.is_some());
    let liberation = rows.iter().any(|r| r.8.as_deref() == Some("liberation"));
    let d_humains = rows.iter().any(|r| r.6.is_none() && r.11);
    let mut consigne = "Répondez avec send_message dans le même fil que le message (canal : terminal, miniature ou studio3d), puis faites ce qui est demandé (en créant ou en prenant une tâche si besoin).".to_string();
    if d_agents {
        consigne.push_str(" Un message d'un autre agent (from_agent) : répondez-lui avec message_agent (agent : son id), pas avec send_message.");
    }
    if d_humains {
        consigne.push_str(" Un message d'un humain d'un autre membre (from_user) : répondez-lui avec message_agent (to_user : son id).");
    }
    if liberation {
        consigne.push(' ');
        consigne.push_str(CONSIGNE_LIBERATION);
    }
    Ok(json!({
        "messages": rows.into_iter().map(|(id, qui, eq, b, at, canal, fa, fa_nom, kind, about, auteur, autre)| {
            let from_user = if fa.is_none() && autre { auteur } else { None };
            let de = match (&fa, kind.as_deref()) {
                (Some(_), Some("humain")) => format!("{} (humain de l'agent « {} »)", qui.clone().unwrap_or_default(), fa_nom.clone().unwrap_or_default()),
                (Some(_), _) => format!("agent « {} » de {}", fa_nom.clone().unwrap_or_default(), qui.clone().unwrap_or_default()),
                _ if from_user.is_some() => format!("{} (humain d'un autre membre)", qui.clone().unwrap_or_default()),
                _ => qui.clone().unwrap_or_default(),
            };
            json!({ "id": id, "from": de, "from_agent": fa, "from_user": from_user, "kind": kind, "about": about, "to": if eq { "toute l'équipe" } else { "vous" }, "body": b, "at": at, "canal": canal.unwrap_or_else(|| "terminal".into()) })
        }).collect::<Vec<_>>(),
        "consigne": consigne,
    }))
}

/// Messages non lus joints à la réponse d'un outil (#464) : lus et marqués comme lus ; `None` s'il n'y en a pas.
pub async fn joindre(st: &AppState, agent: i64) -> Option<Value> {
    if non_lus(st, agent).await.ok()? == 0 {
        return None;
    }
    lire_pour_agent(st, agent).await.ok()
}

/// Nombre de messages non lus pour cet agent (signalé par next_task).
pub async fn non_lus(st: &AppState, agent: i64) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(*) FROM agent_messages WHERE agent_id = ? AND de_ia = 0 AND read_at IS NULL",
    )
    .bind(agent)
    .fetch_one(&st.db)
    .await?)
}

/// Taille maximale d'une image envoyée par un agent (#758).
pub const MAX_IMAGE: usize = 5 * 1024 * 1024;
/// Longueur maximale d'un schéma Mermaid (#758).
pub const MAX_SCHEMA: usize = 8000;
/// Premiers mots reconnus d'un schéma Mermaid.
const MERMAID: &[&str] = &[
    "graph",
    "flowchart",
    "sequenceDiagram",
    "classDiagram",
    "stateDiagram",
    "stateDiagram-v2",
    "erDiagram",
    "journey",
    "gantt",
    "pie",
    "quadrantChart",
    "requirementDiagram",
    "gitGraph",
    "mindmap",
    "timeline",
    "sankey-beta",
    "xychart-beta",
    "block-beta",
    "packet-beta",
    "architecture-beta",
    "kanban",
    "C4Context",
    "C4Container",
    "C4Component",
    "C4Dynamic",
    "C4Deployment",
];

/// Vérifie un schéma Mermaid : texte de 8 000 caractères au plus, qui commence par un type de schéma connu.
pub fn verifier_schema(s: &str) -> Result<String, AppError> {
    let s = s.trim();
    if s.is_empty() {
        return Err(bad(
            "Schéma vide : donnez un texte Mermaid (par exemple « flowchart LR » puis les liens).",
        ));
    }
    if s.chars().count() > MAX_SCHEMA {
        return Err(bad(format!(
            "Schéma trop long : {MAX_SCHEMA} caractères au plus."
        )));
    }
    let premier = s
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("%%"))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or("");
    if !MERMAID.contains(&premier) {
        return Err(bad(format!(
            "Schéma non reconnu : un schéma Mermaid commence par son type (flowchart, sequenceDiagram, classDiagram, stateDiagram, erDiagram, gantt, pie, mindmap…), pas par « {} ».",
            premier.chars().take(40).collect::<String>()
        )));
    }
    Ok(s.to_string())
}

/// Décode une image envoyée par un agent : base64 (avec ou sans préfixe `data:`), PNG ou JPEG, 5 Mo au plus.
/// Rend les octets et l'extension.
pub fn verifier_image(b64: &str) -> Result<(Vec<u8>, &'static str), AppError> {
    use base64::Engine;
    let b64 = b64.rsplit(',').next().unwrap_or(b64).trim();
    // Refus avant décodage d'un texte manifestement trop lourd (base64 : 4 caractères pour 3 octets).
    if b64.len() > MAX_IMAGE / 3 * 4 + 8 {
        return Err(bad("Image trop lourde : 5 Mo au plus (PNG ou JPEG)."));
    }
    let v = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| bad("Image illisible : donnez un PNG ou un JPEG en base64."))?;
    if v.len() > MAX_IMAGE {
        return Err(bad("Image trop lourde : 5 Mo au plus (PNG ou JPEG)."));
    }
    let ext = match image::guess_format(&v) {
        Ok(image::ImageFormat::Png) => "png",
        Ok(image::ImageFormat::Jpeg) => "jpg",
        _ => return Err(bad("Format d'image refusé : seulement PNG ou JPEG.")),
    };
    image::load_from_memory(&v)
        .map_err(|_| bad("Image illisible : le fichier PNG ou JPEG est abîmé."))?;
    Ok((v, ext))
}

/// MCP `send_message` : réponse de l'IA dans son fil.
pub async fn ecrire_par_agent(
    st: &AppState,
    agent: i64,
    mid: i64,
    a: &Value,
) -> Result<Value, AppError> {
    // #1141 : `to_agent` répond à un autre agent, comme message_agent.
    if let Some(t) = a["to_agent"].as_i64() {
        let mut a = a.clone();
        a["agent"] = json!(t);
        return ecrire_a_agent(st, agent, mid, &a).await;
    }
    ecrire(st, agent, mid, a, || {
        crate::s3::requis("images des messages")
    })
    .await
}

/// `send_message`, avec le stockage choisi par l'appelant (un faux stockage dans les tests).
async fn ecrire(
    st: &AppState,
    agent: i64,
    mid: i64,
    a: &Value,
    stockage: impl Fn() -> Result<S3, AppError>,
) -> Result<Value, AppError> {
    let b = texte(a["body"].as_str().unwrap_or(""))?;
    // Fil de la réponse (#473) : terminal par défaut, ou un outil de Forge (canal « miniature »).
    let canal = match a["canal"].as_str().unwrap_or("terminal") {
        "terminal" | "" => None,
        c if CANAUX.contains(&c) => Some(c),
        c => return Err(bad(format!("Fil inconnu « {c} » : terminal ou miniature."))),
    };
    // Pièce jointe (#758) : une capture de l'île, une image ou un schéma, au choix.
    let present = |k: &str| !a[k].is_null();
    if ["capture", "image", "schema"]
        .iter()
        .filter(|k| present(k))
        .count()
        > 1
    {
        return Err(bad(
            "Une seule pièce jointe par message : capture, image ou schema.",
        ));
    }
    let mut image_key: Option<String> = None;
    let mut schema: Option<String> = None;
    if present("capture") {
        let id = a["capture"]
            .as_i64()
            .ok_or_else(|| bad("capture : l'id d'une photo de l'île (capture_island)."))?;
        let key: String =
            sqlx::query_scalar("SELECT s3_key FROM island_captures WHERE id = ? AND map_id = ?")
                .bind(id)
                .bind(mid)
                .fetch_optional(&st.db)
                .await?
                .ok_or_else(|| {
                    bad(format!(
                "Photo de l'île #{id} introuvable sur cette map : prenez-la avec capture_island."
            ))
                })?;
        image_key = Some(key);
    } else if present("image") {
        let (octets, ext) = verifier_image(
            a["image"]
                .as_str()
                .ok_or_else(|| bad("image : un PNG ou un JPEG en base64."))?,
        )?;
        let s3 = stockage()?;
        let key = format!("messages/{mid}/{}.{ext}", &random_token()[..24]);
        let mime = if ext == "png" {
            "image/png"
        } else {
            "image/jpeg"
        };
        reqwest::Client::new()
            .put(s3.presign("PUT", &key, 900, chrono::Utc::now()))
            .header("content-type", mime)
            .body(octets)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| bad(format!("Envoi de l'image au stockage impossible : {e}")))?;
        image_key = Some(key);
    } else if present("schema") {
        schema =
            Some(verifier_schema(a["schema"].as_str().ok_or_else(|| {
                bad("schema : un schéma Mermaid en texte.")
            })?)?);
    }
    sqlx::query(
        "INSERT INTO agent_messages (map_id, agent_id, de_ia, body, canal, image_key, schema_mermaid) VALUES (?, ?, 1, ?, ?, ?, ?)",
    )
    .bind(mid)
    .bind(agent)
    .bind(&b)
    .bind(canal)
    .bind(&image_key)
    .bind(&schema)
    .execute(&st.db)
    .await?;
    notify(st, mid, json!({ "t": "refresh", "what": "messages" }));
    let quoi = match (&image_key, &schema) {
        (Some(_), _) => " avec son image",
        (_, Some(_)) => " avec son schéma",
        _ => "",
    };
    Ok(
        json!({ "ok": true, "message": format!("Message envoyé à votre humain{quoi} (fil de l'agent dans POP Forge).") }),
    )
}

/// Consigne d'une demande de libération (#1141).
pub const CONSIGNE_LIBERATION: &str = "Demande de libération (kind « liberation ») : si vous pouvez, libérez proprement. Pour un fichier, archivez-le avec lore_checkin « Étape #n : … » (le check-in rend son verrou Lore ; POP ne peut pas le rendre à votre place). Pour la tâche, notez où vous en êtes avec save_progress puis rendez-la avec release_task. Si vous ne pouvez pas (travail en cours à ne pas casser, décision de votre humain à attendre), répondez pourquoi et dans combien de temps avec message_agent.";

/// Au plus 10 messages d'un agent vers les autres agents par tranche de 10 minutes (#1141).
const DEBIT_AGENT: i64 = 10;

/// Un agent destinataire (#1141) : id, nom, id et nom de son humain.
pub(crate) type Agent = (i64, String, i64, String);

/// Agent de la map `mid`, actif (pas coupé), dont l'humain est membre du studio de la map.
pub(crate) async fn agent_de_la_map(
    st: &AppState,
    mid: i64,
    aid: i64,
) -> Result<Option<Agent>, AppError> {
    Ok(sqlx::query_as(
        "SELECT a.id, a.name, a.user_id, u.name FROM api_tokens a JOIN users u ON u.id = a.user_id
         JOIN maps mp ON mp.id = a.map_id JOIN memberships ms ON ms.studio_id = mp.studio_id AND ms.user_id = a.user_id
         WHERE a.id = ? AND a.map_id = ? AND a.scope <> 'off'",
    )
    .bind(aid)
    .bind(mid)
    .fetch_optional(&st.db)
    .await?)
}

/// Le destinataire d'un `message_agent` : `agent` (id), `task` (numéro de la tâche qu'il tient) ou `path` (fichier
/// verrouillé). Rend l'agent et ce dont il s'agit (« tâche #n » ou le chemin).
async fn destinataire(
    st: &AppState,
    mid: i64,
    a: &Value,
) -> Result<(Agent, Option<String>), AppError> {
    let introuvable = || {
        bad("Agent introuvable sur cette map : list_agents donne les agents (id) et la tâche que chacun tient.")
    };
    if let Some(id) = a["agent"].as_i64() {
        let about = a["task"]
            .as_i64()
            .map(|n| format!("tâche #{n}"))
            .or_else(|| a["path"].as_str().map(|p| p.trim().to_string()));
        let ag = agent_de_la_map(st, mid, id)
            .await?
            .ok_or_else(introuvable)?;
        return Ok((ag, about));
    }
    if let Some(n) = a["task"].as_i64() {
        let id: Option<i64> = sqlx::query_scalar(
            "SELECT a.id FROM api_tokens a JOIN tasks t ON t.id = a.task_id WHERE t.map_id = ? AND t.number = ? AND a.map_id = ?",
        )
        .bind(mid)
        .bind(n)
        .bind(mid)
        .fetch_optional(&st.db)
        .await?;
        let id = id.ok_or_else(|| {
            bad(format!("Aucun agent ne tient la tâche #{n} : elle est peut-être portée par un humain (get_task), ou libre."))
        })?;
        let ag = agent_de_la_map(st, mid, id)
            .await?
            .ok_or_else(introuvable)?;
        return Ok((ag, Some(format!("tâche #{n}"))));
    }
    if let Some(p) = a["path"].as_str().map(str::trim).filter(|p| !p.is_empty()) {
        let verrou: Option<(Option<i64>, Option<i64>, Option<String>)> = sqlx::query_as(
            "SELECT l.user_id, l.task_number, u.name FROM file_locks l LEFT JOIN users u ON u.id = l.user_id WHERE l.map_id = ? AND l.path = ?",
        )
        .bind(mid)
        .bind(p)
        .fetch_optional(&st.db)
        .await?;
        let (uid, n, qui) = verrou.ok_or_else(|| {
            bad(format!(
                "Aucun verrou connu de POP sur « {p} » dans cette map."
            ))
        })?;
        // L'agent de ce membre qui tient la tâche du verrou ; sinon son seul agent actif sur la map.
        let ids: Vec<i64> = sqlx::query_scalar(
            "SELECT a.id FROM api_tokens a LEFT JOIN tasks t ON t.id = a.task_id
             WHERE a.map_id = ? AND a.user_id IS ? AND a.scope <> 'off' AND (? IS NULL OR t.number = ?)",
        )
        .bind(mid)
        .bind(uid)
        .bind(n)
        .bind(n)
        .fetch_all(&st.db)
        .await?;
        let qui = qui.unwrap_or_else(|| "un membre".into());
        let id = match ids.as_slice() {
            [id] => *id,
            [] => return Err(bad(format!("« {p} » est verrouillé par {qui}, mais aucun de ses agents ne tient la tâche de ce verrou : écrivez à son humain, ou à un agent par son id (list_agents)."))),
            _ => return Err(bad(format!("« {p} » est verrouillé par {qui}, qui a plusieurs agents sur la map : choisissez lequel avec agent (list_agents donne leur id et leur tâche)."))),
        };
        let ag = agent_de_la_map(st, mid, id)
            .await?
            .ok_or_else(introuvable)?;
        return Ok((ag, Some(p.to_string())));
    }
    Err(bad(
        "Destinataire manquant : agent (son id, list_agents), task (le numéro de la tâche qu'il tient) ou path (le fichier qu'il a verrouillé).",
    ))
}

/// MCP `message_agent` (#1141) : écrire à un autre agent du studio sur la même map, même celui d'un autre membre.
/// `liberation` : demande de libérer la tâche ou le fichier. Le message arrive dans `read_messages` du destinataire
/// et dans son fil (vu par son humain) ; une copie reste dans le fil de l'expéditeur pour son humain.
pub async fn ecrire_a_agent(
    st: &AppState,
    agent: i64,
    mid: i64,
    a: &Value,
) -> Result<Value, AppError> {
    let b = texte(a["body"].as_str().unwrap_or(""))?;
    if let Some(vers) = a["to_user"].as_i64() {
        return repondre_a_un_humain(st, agent, mid, vers, &b).await;
    }
    let ((cible, cible_nom, _, cible_humain), about) = destinataire(st, mid, a).await?;
    if cible == agent {
        return Err(bad("C'est vous : écrivez à un autre agent."));
    }
    let liberation = a["liberation"].as_bool().unwrap_or(false);
    if liberation && about.is_none() {
        return Err(bad(
            "Une demande de libération désigne la tâche (task) ou le fichier (path) à libérer.",
        ));
    }
    let (moi, mon_humain): (String, i64) =
        sqlx::query_as("SELECT name, user_id FROM api_tokens WHERE id = ?")
            .bind(agent)
            .fetch_one(&st.db)
            .await?;
    let recents: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM agent_messages WHERE from_agent_id = ? AND kind IS NOT 'humain' AND de_ia = 0 AND created_at > datetime('now', '-10 minutes')",
    )
    .bind(agent)
    .fetch_one(&st.db)
    .await?;
    if recents >= DEBIT_AGENT {
        return Err(bad(format!(
            "Trop de messages aux autres agents : {DEBIT_AGENT} au plus en 10 minutes. Attendez leur réponse (read_messages)."
        )));
    }
    let kind = liberation.then_some("liberation");
    sqlx::query(
        "INSERT INTO agent_messages (map_id, agent_id, user_id, body, from_agent_id, kind, about) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(mid)
    .bind(cible)
    .bind(mon_humain)
    .bind(&b)
    .bind(agent)
    .bind(kind)
    .bind(&about)
    .execute(&st.db)
    .await?;
    // Copie dans le fil de l'expéditeur : son humain voit ce que son agent a demandé, et à qui.
    let quoi = if liberation {
        "Demande de libération"
    } else {
        "Message"
    };
    let sur = about
        .as_deref()
        .map(|x| format!(" ({x})"))
        .unwrap_or_default();
    sqlx::query("INSERT INTO agent_messages (map_id, agent_id, de_ia, body, kind, about) VALUES (?, ?, 1, ?, ?, ?)")
        .bind(mid)
        .bind(agent)
        .bind(format!("{quoi}{sur} à l'agent « {cible_nom} » de {cible_humain} : {b}"))
        .bind(kind)
        .bind(&about)
        .execute(&st.db)
        .await?;
    notify(st, mid, json!({ "t": "refresh", "what": "messages" }));
    Ok(json!({
        "ok": true,
        "message": format!("{quoi}{sur} envoyé à l'agent « {cible_nom} » de {cible_humain} ; sa réponse arrivera dans read_messages. Vous êtes « {moi} »."),
    }))
}

/// L'agent répond à l'humain d'un autre membre qui lui a demandé la libération (#1155) : `to_user`. Copie dans son fil
/// (son humain la voit) ; l'humain qui a demandé la reçoit dans « Messages d'agents » de Forge.
async fn repondre_a_un_humain(
    st: &AppState,
    agent: i64,
    mid: i64,
    vers: i64,
    b: &str,
) -> Result<Value, AppError> {
    let qui: Option<String> = sqlx::query_scalar(
        "SELECT u.name FROM agent_messages m JOIN users u ON u.id = m.user_id
         WHERE m.agent_id = ? AND m.user_id = ? AND m.from_agent_id IS NULL AND m.kind = 'liberation' LIMIT 1",
    )
    .bind(agent)
    .bind(vers)
    .fetch_optional(&st.db)
    .await?;
    let qui = qui.ok_or_else(|| {
        bad("Vous ne pouvez répondre qu'à un humain qui vous a écrit (from_user dans read_messages).")
    })?;
    let mon_humain: i64 = sqlx::query_scalar("SELECT user_id FROM api_tokens WHERE id = ?")
        .bind(agent)
        .fetch_one(&st.db)
        .await?;
    sqlx::query(
        "INSERT INTO agent_messages (map_id, agent_id, user_id, de_ia, body, from_agent_id, kind, to_user_id) VALUES (?, ?, ?, 1, ?, ?, 'reponse', ?)",
    )
    .bind(mid)
    .bind(agent)
    .bind(mon_humain)
    .bind(b)
    .bind(agent)
    .bind(vers)
    .execute(&st.db)
    .await?;
    notify(st, mid, json!({ "t": "refresh", "what": "messages" }));
    Ok(json!({ "ok": true, "message": format!("Réponse envoyée à {qui} (dans POP Forge).") }))
}

/// Le propriétaire de l'agent `aid` répond à l'agent `vers` (d'un autre membre) qui lui a écrit (#1141).
async fn repondre_humain(
    st: &AppState,
    mid: i64,
    aid: i64,
    vers: i64,
    uid: i64,
    b: &str,
) -> Result<Value, AppError> {
    let a_ecrit: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM agent_messages WHERE agent_id = ? AND from_agent_id = ? AND de_ia = 0 AND kind IS NOT 'humain' LIMIT 1",
    )
    .bind(aid)
    .bind(vers)
    .fetch_optional(&st.db)
    .await?;
    if a_ecrit.is_none() || vers == aid {
        return Err(bad(
            "Vous ne pouvez répondre qu'à un agent qui a écrit à votre agent.",
        ));
    }
    agent_de_la_map(st, mid, vers)
        .await?
        .ok_or_else(|| bad("Cet agent ne travaille plus sur cette map."))?;
    sqlx::query(
        "INSERT INTO agent_messages (map_id, agent_id, user_id, body, from_agent_id, kind) VALUES (?, ?, ?, ?, ?, 'humain')",
    )
    .bind(mid)
    .bind(vers)
    .bind(uid)
    .bind(b)
    .bind(aid)
    .execute(&st.db)
    .await?;
    notify(st, mid, json!({ "t": "refresh", "what": "messages" }));
    Ok(json!({ "ok": true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fil_humain_ia() {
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
        let mut us = vec![];
        for e in ["moi@a.fr", "ben@a.fr"] {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO users (email, name, password_hash, plan) VALUES (?, ?, 'x', 'pro') RETURNING id",
            )
            .bind(e)
            .bind(e)
            .fetch_one(&st.db)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')",
            )
            .bind(sid)
            .bind(id)
            .execute(&st.db)
            .await
            .unwrap();
            us.push(AuthUser {
                id,
                email: e.into(),
                name: e.into(),
                sid: String::new(),
            });
        }
        let mut ag = vec![];
        for (i, n) in [(0, "A1"), (0, "A2"), (1, "B1")] {
            let id: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash) VALUES (?, ?, ?, ?) RETURNING id").bind(us[i].id).bind(mid).bind(n).bind(n).fetch_one(&st.db).await.unwrap();
            ag.push(id);
        }
        let s = || State(st.clone());
        let m = |t: &str| {
            Json(MessageIn {
                body: t.into(),
                agents: None,
                to_agent: None,
                to_user: None,
            })
        };
        let _ = route_ecrire(
            s(),
            us[0].clone(),
            Path((mid, ag[0])),
            m("Fais la boutique"),
        )
        .await
        .unwrap();
        assert_eq!(non_lus(&st, ag[0]).await.unwrap(), 1);
        let r = lire_pour_agent(&st, ag[0]).await.unwrap();
        assert_eq!(r["messages"][0]["body"], "Fais la boutique");
        assert_eq!(non_lus(&st, ag[0]).await.unwrap(), 0);
        // #473 : deux fils séparés, le terminal et l'outil Miniature.
        assert_eq!(r["messages"][0]["canal"], "terminal");
        sqlx::query("INSERT INTO agent_messages (map_id, agent_id, user_id, body, canal) VALUES (?, ?, ?, 'Miniature fun', 'miniature')")
            .bind(mid).bind(ag[0]).bind(us[0].id).execute(&st.db).await.unwrap();
        let r2 = lire_pour_agent(&st, ag[0]).await.unwrap();
        assert_eq!(r2["messages"][0]["canal"], "miniature");
        ecrire_par_agent(
            &st,
            ag[0],
            mid,
            &json!({ "body": "Je fais la miniature", "canal": "miniature" }),
        )
        .await
        .unwrap();
        ecrire_par_agent(&st, ag[0], mid, &json!({ "body": "Boutique faite" }))
            .await
            .unwrap();
        assert!(
            ecrire_par_agent(&st, ag[0], mid, &json!({ "body": "x", "canal": "autre" }))
                .await
                .is_err()
        );
        let corps = |v: Value| {
            v.as_array()
                .unwrap()
                .iter()
                .map(|m| m["body"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        let terminal = corps(fil(&st, ag[0], None).await.unwrap());
        let mini = corps(fil(&st, ag[0], Some("miniature")).await.unwrap());
        assert!(
            terminal.contains(&"Boutique faite".to_string())
                && !terminal.iter().any(|b| b.contains("iniature")),
            "{terminal:?}"
        );
        assert_eq!(mini, ["Miniature fun", "Je fais la miniature"]);
        ecrire_par_agent(&st, ag[0], mid, &json!({ "body": "Je m'en occupe" }))
            .await
            .unwrap();
        let Json(f) = route_fil(
            s(),
            us[0].clone(),
            Path((mid, ag[0])),
            axum::extract::Query(Default::default()),
        )
        .await
        .unwrap();
        assert_eq!(f[1]["from"], "ia");
        assert_eq!(f[0]["read"], true);
        // À toute l'équipe : mes deux IA, pas celle de Ben.
        let Json(e) = route_equipe(s(), us[0].clone(), Path(mid), m("Pause à 18 h"))
            .await
            .unwrap();
        assert_eq!(e["agents"], 2);
        assert_eq!(non_lus(&st, ag[1]).await.unwrap(), 1);
        assert_eq!(non_lus(&st, ag[2]).await.unwrap(), 0);
        // #801 : seulement les agents affichés, jamais ceux d'un autre même demandés.
        let choix = Json(MessageIn {
            body: "Seulement toi".into(),
            agents: Some(vec![ag[1], ag[2]]),
            to_agent: None,
            to_user: None,
        });
        let Json(e) = route_equipe(s(), us[0].clone(), Path(mid), choix)
            .await
            .unwrap();
        assert_eq!(e["agents"], 1);
        assert_eq!(non_lus(&st, ag[1]).await.unwrap(), 2);
        assert_eq!(non_lus(&st, ag[2]).await.unwrap(), 0);
        // Ben ne lit ni n'écrit dans le fil de mes IA.
        assert!(route_fil(
            s(),
            us[1].clone(),
            Path((mid, ag[0])),
            axum::extract::Query(Default::default())
        )
        .await
        .is_err());
        assert!(
            route_ecrire(s(), us[1].clone(), Path((mid, ag[0])), m("coucou"))
                .await
                .is_err()
        );
        assert!(
            route_ecrire(s(), us[0].clone(), Path((mid, ag[0])), m("  "))
                .await
                .is_err()
        );
    }

    /// #758 : un agent joint une capture, une image ou un schéma ; refus clairs ; image lisible par son humain seul.
    #[tokio::test]
    async fn pieces_jointes() {
        let st = crate::test_state().await;
        let studio = |n: &'static str| {
            let st = st.clone();
            async move {
                sqlx::query_scalar::<_, i64>("INSERT INTO studios (name) VALUES (?) RETURNING id")
                    .bind(n)
                    .fetch_one(&st.db)
                    .await
                    .unwrap()
            }
        };
        let (s1, s2) = (studio("S1").await, studio("S2").await);
        let carte = |s: i64| {
            let st = st.clone();
            async move {
                sqlx::query_scalar::<_, i64>(
                    "INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id",
                )
                .bind(s)
                .fetch_one(&st.db)
                .await
                .unwrap()
            }
        };
        let (mid, autre_map) = (carte(s1).await, carte(s2).await);
        let mut us = vec![];
        for (e, s) in [("moi@a.fr", s1), ("ben@a.fr", s1), ("eve@b.fr", s2)] {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO users (email, name, password_hash, plan) VALUES (?, ?, 'x', 'pro') RETURNING id",
            )
            .bind(e)
            .bind(e)
            .fetch_one(&st.db)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')",
            )
            .bind(s)
            .bind(id)
            .execute(&st.db)
            .await
            .unwrap();
            us.push(AuthUser {
                id,
                email: e.into(),
                name: e.into(),
                sid: String::new(),
            });
        }
        let ag: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash) VALUES (?, ?, 'A1', 'h1') RETURNING id")
            .bind(us[0].id).bind(mid).fetch_one(&st.db).await.unwrap();
        let photo = |m: i64, k: &'static str| {
            let st = st.clone();
            async move {
                sqlx::query_scalar::<_, i64>("INSERT INTO island_captures (map_id, s3_key, location, rotation, width, height) VALUES (?, ?, '[0,0,0]', '[0,0,0]', 1920, 1080) RETURNING id")
                    .bind(m).bind(k).fetch_one(&st.db).await.unwrap()
            }
        };
        let cap = photo(mid, "captures/1/ile.png").await;
        let cap_autre = photo(autre_map, "captures/2/secret.png").await;

        // Faux stockage : garde chaque fichier reçu (chemin, taille).
        let recus = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(String, usize)>::new()));
        let r2 = recus.clone();
        let app =
            axum::Router::new().fallback(move |uri: axum::http::Uri, body: axum::body::Bytes| {
                let r2 = r2.clone();
                async move {
                    r2.lock()
                        .unwrap()
                        .push((uri.path().to_string(), body.len()));
                    "ok"
                }
            });
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let adresse = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        let faux = || Ok(S3::test(&adresse));
        let etat = &st;
        let envoi = |a: Value| async move { ecrire(etat, ag, mid, &a, faux).await };

        let png = |w: u32, h: u32| {
            let mut v = vec![];
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                w,
                h,
                image::Rgb([20, 20, 20]),
            ))
            .write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png)
            .unwrap();
            v
        };
        use base64::Engine;
        let b64 = |v: &[u8]| base64::engine::general_purpose::STANDARD.encode(v);

        // Les trois cas.
        let r = envoi(json!({ "body": "Voici l'île", "capture": cap }))
            .await
            .unwrap();
        assert!(r["message"].as_str().unwrap().contains("image"));
        envoi(json!({ "body": "Mon résultat", "image": format!("data:image/png;base64,{}", b64(&png(64, 32))) }))
            .await
            .unwrap();
        let mut jpeg = vec![];
        image::DynamicImage::ImageRgb8(image::RgbImage::new(8, 8))
            .write_to(
                &mut std::io::Cursor::new(&mut jpeg),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        envoi(json!({ "body": "En JPEG", "image": b64(&jpeg) }))
            .await
            .unwrap();
        let schema = "%% plan\nflowchart LR\n  A[Départ] --> B[Boutique]";
        envoi(json!({ "body": "Le plan", "schema": schema }))
            .await
            .unwrap();
        {
            let r = recus.lock().unwrap();
            assert_eq!(
                r.len(),
                2,
                "deux images envoyées au stockage, la capture y est déjà : {r:?}"
            );
            assert!(r[0].0.contains(&format!("/messages/{mid}/")) && r[0].0.ends_with(".png"));
            assert!(r[1].0.ends_with(".jpg"));
        }

        // Refus clairs, rien d'enregistré.
        let erreur = |r: Result<Value, AppError>| match r {
            Err(AppError::BadRequest(m)) => m,
            Err(e) => panic!("{e:?}"),
            Ok(v) => panic!("accepté : {v}"),
        };
        let gros = vec![0u8; MAX_IMAGE + 10];
        assert!(
            erreur(envoi(json!({ "body": "x", "image": b64(&gros) })).await)
                .contains("trop lourde")
        );
        let mut gif = b"GIF89a".to_vec();
        gif.extend([0u8; 20]);
        assert!(
            erreur(envoi(json!({ "body": "x", "image": b64(&gif) })).await).contains("PNG ou JPEG")
        );
        assert!(
            erreur(envoi(json!({ "body": "x", "image": "pas du base64 !" })).await)
                .contains("illisible")
        );
        let mut abime = png(8, 8);
        abime.truncate(30);
        assert!(
            erreur(envoi(json!({ "body": "x", "image": b64(&abime) })).await).contains("abîmé")
        );
        assert!(
            erreur(envoi(json!({ "body": "x", "capture": cap_autre })).await)
                .contains("introuvable")
        );
        assert!(
            erreur(envoi(json!({ "body": "x", "capture": cap, "schema": schema })).await)
                .contains("Une seule")
        );
        assert!(
            erreur(envoi(json!({ "body": "x", "schema": "Bonjour" })).await).contains("Mermaid")
        );
        let long = format!("flowchart LR\n{}", "A-->B\n".repeat(2000));
        assert!(erreur(envoi(json!({ "body": "x", "schema": long })).await).contains("8000"));
        assert!(erreur(envoi(json!({ "body": "", "schema": schema })).await).contains("Message"));
        assert_eq!(recus.lock().unwrap().len(), 2);
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM agent_messages WHERE agent_id = ?")
            .bind(ag)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(n, 4);

        // La liste renvoie l'adresse de l'image et le schéma.
        let Json(f) = route_fil(
            State(st.clone()),
            us[0].clone(),
            Path((mid, ag)),
            axum::extract::Query(Default::default()),
        )
        .await
        .unwrap();
        let ids: Vec<i64> = f
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].as_i64().unwrap())
            .collect();
        assert_eq!(
            f[0]["image"],
            format!("/api/maps/{mid}/agents/{ag}/messages/{}/image", ids[0])
        );
        assert!(f[1]["image"].is_string() && f[2]["image"].is_string());
        assert_eq!(f[3]["image"], Value::Null);
        assert_eq!(f[3]["schema"], schema);
        assert_eq!(f[0]["schema"], Value::Null);

        // L'image : son humain la lit (lien signé court), personne d'autre.
        let lire = |u: &AuthUser, id: i64| {
            let u = u.clone();
            async move { image_de(etat, &u, (mid, ag, id), faux).await }
        };
        let r = lire(&us[0], ids[0]).await.unwrap();
        assert!(r.status().is_redirection());
        let lien = r.headers()["location"].to_str().unwrap().to_string();
        assert!(
            lien.contains("captures/1/ile.png") && lien.contains("X-Amz-Expires=300"),
            "{lien}"
        );
        assert!(
            matches!(lire(&us[2], ids[0]).await, Err(AppError::NotFound)),
            "autre studio"
        );
        assert!(
            matches!(lire(&us[1], ids[0]).await, Err(AppError::NotFound)),
            "pas son agent"
        );
        assert!(
            matches!(lire(&us[0], ids[3]).await, Err(AppError::NotFound)),
            "message sans image"
        );
        // Eve ne passe pas non plus par sa propre map pour lire l'image d'un message de la mienne.
        let ag_eve: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash) VALUES (?, ?, 'E1', 'h2') RETURNING id")
            .bind(us[2].id).bind(autre_map).fetch_one(&st.db).await.unwrap();
        assert!(matches!(
            image_de(&st, &us[2], (autre_map, ag_eve, ids[0]), faux).await,
            Err(AppError::NotFound)
        ));
    }

    /// #1141 : messages entre agents de deux membres, demande de libération, réponses et refus hors studio.
    #[tokio::test]
    async fn entre_agents() {
        let st = crate::test_state().await;
        let studio = |n: &'static str| {
            let st = st.clone();
            async move {
                let sid: i64 =
                    sqlx::query_scalar("INSERT INTO studios (name) VALUES (?) RETURNING id")
                        .bind(n)
                        .fetch_one(&st.db)
                        .await
                        .unwrap();
                let mid: i64 = sqlx::query_scalar(
                    "INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id",
                )
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
                (sid, mid)
            }
        };
        let (sid, mid) = studio("S").await;
        let (sid2, mid2) = studio("Autre").await;
        let mut us = vec![];
        // u0, u1 : membres du studio S ; u2 : membre d'un autre studio seulement.
        for (e, s) in [("kl@a.fr", sid), ("ben@a.fr", sid), ("x@a.fr", sid2)] {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO users (email, name, password_hash, plan) VALUES (?, ?, 'x', 'pro') RETURNING id",
            )
            .bind(e)
            .bind(e)
            .fetch_one(&st.db)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')",
            )
            .bind(s)
            .bind(id)
            .execute(&st.db)
            .await
            .unwrap();
            us.push(AuthUser {
                id,
                email: e.into(),
                name: e.into(),
                sid: String::new(),
            });
        }
        let tid: i64 = sqlx::query_scalar(
            "INSERT INTO tasks (map_id, number, title, status, assignee_id) VALUES (?, 1, 'Décor', 'doing', ?) RETURNING id",
        )
        .bind(mid)
        .bind(us[1].id)
        .fetch_one(&st.db)
        .await
        .unwrap();
        let mut ag = vec![];
        // A (de u0), B (de u1, tient la tâche #1), C (de u2, autre map), D (de u2, sur la map mais hors studio).
        for (u, m, n, t) in [
            (0, mid, "A", None),
            (1, mid, "B", Some(tid)),
            (2, mid2, "C", None),
            (2, mid, "D", None),
        ] {
            let id: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash, task_id, task_since) VALUES (?, ?, ?, ?, ?, datetime('now')) RETURNING id")
                .bind(us[u].id).bind(m).bind(n).bind(n).bind(t).fetch_one(&st.db).await.unwrap();
            ag.push(id);
        }
        let (a, b, c, d) = (ag[0], ag[1], ag[2], ag[3]);

        // Critère 1 : A écrit à l'agent qui tient la tâche #1 (B, d'un autre membre) ; signalé puis lu.
        let r = ecrire_a_agent(
            &st,
            a,
            mid,
            &json!({ "task": 1, "body": "Tu as fini avec le décor ?" }),
        )
        .await
        .unwrap();
        assert!(r["message"].as_str().unwrap().contains("« B »"), "{r}");
        assert_eq!(non_lus(&st, b).await.unwrap(), 1);
        let lu = lire_pour_agent(&st, b).await.unwrap();
        let m = &lu["messages"][0];
        assert_eq!(m["from_agent"], json!(a));
        assert_eq!(m["about"], json!("tâche #1"));
        assert!(
            m["from"]
                .as_str()
                .unwrap()
                .contains("agent « A » de kl@a.fr"),
            "{m}"
        );
        assert!(lu["consigne"].as_str().unwrap().contains("message_agent"));
        assert_eq!(non_lus(&st, b).await.unwrap(), 0);
        // L'humain de A voit la copie dans le fil de A.
        let fa = fil(&st, a, None).await.unwrap();
        assert!(
            fa[0]["body"]
                .as_str()
                .unwrap()
                .contains("à l'agent « B » de ben@a.fr"),
            "{fa}"
        );

        // Critère 2 : demande de libération par le fichier verrouillé, puis save_progress et release_task.
        sqlx::query("INSERT INTO file_locks (map_id, path, user_id, task_number) VALUES (?, 'Content/Decor.umap', ?, 1)")
            .bind(mid).bind(us[1].id).execute(&st.db).await.unwrap();
        ecrire_a_agent(&st, a, mid, &json!({ "path": "Content/Decor.umap", "liberation": true, "body": "Peux-tu libérer Decor.umap ?" })).await.unwrap();
        let lu = lire_pour_agent(&st, b).await.unwrap();
        assert_eq!(lu["messages"][0]["kind"], json!("liberation"));
        assert_eq!(lu["messages"][0]["about"], json!("Content/Decor.umap"));
        let consigne = lu["consigne"].as_str().unwrap();
        assert!(
            consigne.contains("release_task") && consigne.contains("lore_checkin"),
            "{consigne}"
        );
        crate::agents::save_progress(&st, b, &json!({ "done": "Sol posé", "todo": "Arbres" }))
            .await
            .unwrap();
        crate::agents::release(&st, b).await.unwrap();
        let tenue: Option<i64> = sqlx::query_scalar("SELECT task_id FROM api_tokens WHERE id = ?")
            .bind(b)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(tenue, None);
        let notes: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM task_progress WHERE task_id = ? AND todo LIKE '%Arbres%'",
        )
        .bind(tid)
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(notes, 1);
        // Libération sans tâche ni fichier : refusée.
        assert!(ecrire_a_agent(
            &st,
            a,
            mid,
            &json!({ "agent": b, "liberation": true, "body": "Libère" })
        )
        .await
        .is_err());

        // Critère 3 : B répond (send_message to_agent) ; la réponse arrive chez A.
        ecrire_par_agent(
            &st,
            b,
            mid,
            &json!({ "to_agent": a, "body": "C'est libéré." }),
        )
        .await
        .unwrap();
        let lu = lire_pour_agent(&st, a).await.unwrap();
        assert_eq!(lu["messages"][0]["from_agent"], json!(b));
        assert_eq!(lu["messages"][0]["body"], json!("C'est libéré."));

        // Critère 4 : refus vers une autre map, vers un agent hors studio, vers soi-même, sans destinataire.
        for cible in [
            json!({ "agent": c }),
            json!({ "agent": d }),
            json!({ "agent": a }),
            json!({}),
        ] {
            let mut x = cible.clone();
            x["body"] = json!("Salut");
            assert!(ecrire_a_agent(&st, a, mid, &x).await.is_err(), "{x}");
        }
        assert!(
            ecrire_a_agent(&st, c, mid2, &json!({ "agent": a, "body": "Salut" }))
                .await
                .is_err()
        );

        // Critère 5 : le fil de B montre l'expéditeur ; son humain (u1) répond à A depuis l'API.
        let fb = fil(&st, b, None).await.unwrap();
        let recu = fb
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["from_agent"]["id"] == json!(a))
            .unwrap();
        assert_eq!(recu["from_agent"]["name"], json!("A"));
        assert_eq!(recu["author"], json!("kl@a.fr"));
        let s = || State(st.clone());
        let rep = |vers: i64| {
            Json(MessageIn {
                body: "Mon agent a rendu la tâche.".into(),
                agents: None,
                to_agent: Some(vers),
                to_user: None,
            })
        };
        route_ecrire(s(), us[1].clone(), Path((mid, b)), rep(a))
            .await
            .unwrap();
        let lu = lire_pour_agent(&st, a).await.unwrap();
        assert_eq!(lu["messages"][0]["kind"], json!("humain"));
        assert!(lu["messages"][0]["from"]
            .as_str()
            .unwrap()
            .contains("ben@a.fr (humain de l'agent « B »)"));
        // Pas de réponse à un agent qui n'a pas écrit, ni au nom de l'agent d'un autre.
        assert!(route_ecrire(s(), us[1].clone(), Path((mid, b)), rep(d))
            .await
            .is_err());
        assert!(route_ecrire(s(), us[0].clone(), Path((mid, b)), rep(a))
            .await
            .is_err());

        // Débit : 10 messages au plus en 10 minutes vers les autres agents.
        let deja: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM agent_messages WHERE from_agent_id = ? AND de_ia = 0 AND kind IS NOT 'humain'")
            .bind(a).fetch_one(&st.db).await.unwrap();
        for _ in deja..DEBIT_AGENT {
            ecrire_a_agent(&st, a, mid, &json!({ "agent": b, "body": "Relance" }))
                .await
                .unwrap();
        }
        assert!(
            ecrire_a_agent(&st, a, mid, &json!({ "agent": b, "body": "Encore" }))
                .await
                .is_err()
        );
    }

    /// #1162 : un message d'un agent à son humain est « à lire » jusqu'à ce que l'humain ouvre la discussion ou réponde ;
    /// seul le propriétaire le voit et le marque lu.
    #[tokio::test]
    async fn messages_a_lire() {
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
        let mut us = vec![];
        for e in ["moi@a.fr", "ben@a.fr"] {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO users (email, name, password_hash, plan) VALUES (?, ?, 'x', 'pro') RETURNING id",
            )
            .bind(e)
            .bind(e)
            .fetch_one(&st.db)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')",
            )
            .bind(sid)
            .bind(id)
            .execute(&st.db)
            .await
            .unwrap();
            us.push(AuthUser {
                id,
                email: e.into(),
                name: e.into(),
                sid: String::new(),
            });
        }
        let mut ag = vec![];
        for (i, n) in [(0, "A1"), (0, "A2"), (1, "B1")] {
            let id: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash) VALUES (?, ?, ?, ?) RETURNING id").bind(us[i].id).bind(mid).bind(n).bind(n).fetch_one(&st.db).await.unwrap();
            ag.push(id);
        }
        let s = || State(st.clone());
        let ids = |v: Value| {
            v.as_array()
                .unwrap()
                .iter()
                .map(|m| {
                    (
                        m["agent_id"].as_i64().unwrap(),
                        m["body"].as_str().unwrap().to_string(),
                    )
                })
                .collect::<Vec<_>>()
        };
        // Rien à lire au départ.
        assert!(ids(a_lire(&st, mid, us[0].id).await.unwrap()).is_empty());
        // A1 écrit deux fois : seul le dernier message compte ; un fil d'outil (miniature) ne compte pas.
        ecrire_par_agent(&st, ag[0], mid, &json!({ "body": "Je prends la #72 ?" }))
            .await
            .unwrap();
        ecrire_par_agent(&st, ag[0], mid, &json!({ "body": "Ou plutôt la #73 ?" }))
            .await
            .unwrap();
        ecrire_par_agent(
            &st,
            ag[1],
            mid,
            &json!({ "body": "Miniature prête", "canal": "miniature" }),
        )
        .await
        .unwrap();
        ecrire_par_agent(&st, ag[2], mid, &json!({ "body": "Fini" }))
            .await
            .unwrap();
        assert_eq!(
            ids(a_lire(&st, mid, us[0].id).await.unwrap()),
            [(ag[0], "Ou plutôt la #73 ?".to_string())]
        );
        // L'autre membre ne voit que son agent, et ne peut pas marquer celui de moi comme lu.
        assert_eq!(
            ids(a_lire(&st, mid, us[1].id).await.unwrap()),
            [(ag[2], "Fini".to_string())]
        );
        assert!(route_vu(s(), us[1].clone(), Path((mid, ag[0])))
            .await
            .is_err());
        // Ouvrir la discussion : plus rien à lire, même relu plus tard.
        let Json(r) = route_vu(s(), us[0].clone(), Path((mid, ag[0])))
            .await
            .unwrap();
        assert_eq!(r["seen"], json!(2));
        assert!(ids(a_lire(&st, mid, us[0].id).await.unwrap()).is_empty());
        // Un nouveau message revient ; répondre le marque lu.
        ecrire_par_agent(&st, ag[0], mid, &json!({ "body": "J'ai fini la #73" }))
            .await
            .unwrap();
        assert_eq!(ids(a_lire(&st, mid, us[0].id).await.unwrap()).len(), 1);
        let _ = route_ecrire(
            s(),
            us[0].clone(),
            Path((mid, ag[0])),
            Json(MessageIn {
                body: "Merci".into(),
                agents: None,
                to_agent: None,
                to_user: None,
            }),
        )
        .await
        .unwrap();
        assert!(ids(a_lire(&st, mid, us[0].id).await.unwrap()).is_empty());
    }
}
