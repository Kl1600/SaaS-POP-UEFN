//! Messages d'agents dans POP Forge (#1142) : ce que les agents des autres membres (ou leurs humains) ont écrit à mes
//! agents, pour la pop-up et l'icône des non lus ; les demandes de libération envoyées par mes agents, et
//! « Forcer la libération » quand une demande reste sans réponse. Forcer n'existe que par cette route, appelée d'un
//! clic de l'humain dans Forge : aucun outil MCP ne le fait.
use crate::{
    access::{log_activity, map_ctx, notify, Role},
    auth::AuthUser,
    error::{bad, ApiResult, AppError},
    AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

/// Délai avant de pouvoir forcer : une demande de libération sans réponse depuis 15 minutes.
pub const DELAI_FORCER_MIN: i64 = 15;
/// Sans délai quand personne ne peut répondre (#1142) : l'humain de l'agent n'est connecté nulle part (Forge ou site)
/// et son agent n'a fait aucun appel depuis 5 minutes.
const AGENT_INACTIF: &str = "-5 minutes";

/// Messages pour l'humain `uid` sur la map : ceux que ses agents ont reçus d'un autre (agent, ou humain d'un autre
/// membre : réponse ou demande de libération, #1155), et les réponses qui lui sont adressées (`to_user_id`, #1155).
/// Paramètres : map, uid, uid.
macro_rules! recus {
    () => {
        "FROM agent_messages m JOIN api_tokens a ON a.id = m.agent_id
     LEFT JOIN api_tokens fa ON fa.id = m.from_agent_id LEFT JOIN users u ON u.id = m.user_id
     WHERE m.map_id = ? AND m.kind IS NOT 'force' AND (
       (a.user_id = ? AND m.de_ia = 0 AND (m.from_agent_id IS NOT NULL OR m.kind = 'liberation')
        AND (m.user_id IS NULL OR m.user_id <> a.user_id))
       OR m.to_user_id = ?)"
    };
}

/// Mes demandes de libération (envoyées par mes agents ou par moi depuis Forge, #1155), la plus récente par agent visé.
async fn demandes(st: &AppState, mid: i64, uid: i64) -> Result<Vec<Value>, AppError> {
    type Ligne = (
        i64,
        i64,
        String,
        String,
        Option<String>,
        String,
        f64,
        bool,
        bool,
        i64,
        bool,
    );
    let rows: Vec<Ligne> = sqlx::query_as(
        "SELECT m.id, m.agent_id, c.name, cu.name, m.about, m.created_at,
                (julianday('now') - julianday(m.created_at)) * 1440,
                EXISTS (SELECT 1 FROM agent_messages r JOIN api_tokens ra ON ra.id = r.agent_id
                        WHERE r.from_agent_id = m.agent_id AND ra.user_id = ? AND r.id > m.id)
                OR EXISTS (SELECT 1 FROM agent_messages r2 WHERE r2.agent_id = m.agent_id AND r2.to_user_id = ? AND r2.id > m.id),
                c.task_id IS NOT NULL AND c.fini_at IS NULL,
                c.user_id, COALESCE(c.last_used > datetime('now', ?), 0)
         FROM agent_messages m LEFT JOIN api_tokens fa ON fa.id = m.from_agent_id
         JOIN api_tokens c ON c.id = m.agent_id JOIN users cu ON cu.id = c.user_id
         WHERE m.map_id = ? AND (fa.user_id = ? OR (m.from_agent_id IS NULL AND m.user_id = ?))
           AND m.kind = 'liberation' AND c.user_id <> ?
           AND m.id = (SELECT MAX(x.id) FROM agent_messages x LEFT JOIN api_tokens xa ON xa.id = x.from_agent_id
                       WHERE x.agent_id = m.agent_id AND x.kind = 'liberation'
                         AND (xa.user_id = ? OR (x.from_agent_id IS NULL AND x.user_id = ?)))
           AND m.created_at > datetime('now', '-1 day')
         ORDER BY m.id DESC LIMIT 20",
    )
    .bind(uid)
    .bind(uid)
    .bind(AGENT_INACTIF)
    .bind(mid)
    .bind(uid)
    .bind(uid)
    .bind(uid)
    .bind(uid)
    .bind(uid)
    .fetch_all(&st.db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, aid, nom, humain, about, at, minutes, repondu, tient, proprio, agent_actif)| {
            // Hors ligne : personne ne peut répondre, inutile d'attendre les 15 minutes.
            let hors_ligne = !agent_actif && !st.hub.en_ligne(proprio);
            let attente = if hors_ligne {
                0
            } else {
                (DELAI_FORCER_MIN - minutes.floor() as i64).max(0)
            };
            json!({
                "id": id, "agent": { "id": aid, "name": nom, "owner": humain }, "about": about, "at": at, "offline": hors_ligne,
                "minutes": minutes.floor() as i64, "answered": repondu, "holds": tient,
                "can_force": tient && !repondu && attente == 0, "wait_min": attente,
            })
        })
        .collect())
}

/// `GET /api/maps/{mid}/agents/courrier` : messages reçus par mes agents (30 derniers, non lus d'abord comptés) et
/// mes demandes de libération.
pub async fn route_courrier(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    type Ligne = (
        i64,
        i64,
        String,
        Option<i64>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        String,
        bool,
        Option<i64>,
        Option<i64>,
    );
    let rows: Vec<Ligne> = sqlx::query_as(concat!(
        "SELECT m.id, a.id, a.name, m.from_agent_id, fa.name, u.name, m.kind, m.about, m.body, m.created_at, m.vu_at IS NOT NULL, m.user_id, m.to_user_id ",
        recus!(),
        " ORDER BY m.id DESC LIMIT 30"
    ))
    .bind(mid)
    .bind(u.id)
    .bind(u.id)
    .fetch_all(&st.db)
    .await?;
    let non_lus: i64 = sqlx::query_scalar(concat!(
        "SELECT COUNT(*) ",
        recus!(),
        " AND m.vu_at IS NULL"
    ))
    .bind(mid)
    .bind(u.id)
    .bind(u.id)
    .fetch_one(&st.db)
    .await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|(id, aid, nom, fa, fa_nom, qui, kind, about, body, at, vu, auteur, vers)| json!({
            "id": id, "agent": { "id": aid, "name": nom }, "from_agent": fa.map(|i| json!({ "id": i, "name": fa_nom })),
            "author": qui, "author_id": auteur, "to_me": vers == Some(u.id),
            "kind": kind, "about": about, "body": body, "at": at, "seen": vu,
        }))
        .collect();
    Ok(Json(json!({
        "unread": non_lus, "items": items, "requests": demandes(&st, mid, u.id).await?, "force_after_min": DELAI_FORCER_MIN,
    })))
}

#[derive(Deserialize)]
pub struct VuIn {
    /// Messages lus ; absent : tous.
    #[serde(default)]
    ids: Option<Vec<i64>>,
}

/// `POST /api/maps/{mid}/agents/courrier/vu` : l'humain a lu (ou répondu à) ces messages.
pub async fn route_vu(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Json(b): Json<VuIn>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    let ids: Vec<i64> =
        sqlx::query_scalar(concat!("SELECT m.id ", recus!(), " AND m.vu_at IS NULL"))
            .bind(mid)
            .bind(u.id)
            .bind(u.id)
            .fetch_all(&st.db)
            .await?;
    let mut n = 0;
    for id in ids
        .into_iter()
        .filter(|i| b.ids.as_ref().is_none_or(|l| l.contains(i)))
    {
        sqlx::query("UPDATE agent_messages SET vu_at = datetime('now') WHERE id = ?")
            .bind(id)
            .execute(&st.db)
            .await?;
        n += 1;
    }
    if n > 0 {
        notify(&st, mid, json!({ "t": "refresh", "what": "messages" }));
    }
    Ok(Json(json!({ "ok": true, "seen": n })))
}

/// `POST /api/maps/{mid}/agents/{aid}/forcer` : un membre force la libération de la tâche de l'agent `aid` d'un autre
/// membre, quand la demande de libération d'un de ses agents est restée 15 minutes sans réponse, ou tout de suite
/// quand son humain est hors ligne et son agent inactif. La tâche est
/// libérée avec une note de reprise, l'agent sort de la salle et reçoit l'ordre de s'arrêter. Le verrou Lore d'un
/// fichier reste à son propriétaire (POP n'en a que le reflet). Son humain n'a qu'une ligne de journal.
pub async fn route_forcer(
    State(st): State<AppState>,
    u: AuthUser,
    Path((mid, aid)): Path<(i64, i64)>,
) -> ApiResult<Value> {
    let ctx = map_ctx(&st, &u, mid).await?;
    ctx.require(Role::Member)?;
    let cible: Option<(String, i64, String, Option<i64>)> = sqlx::query_as(
        "SELECT a.name, a.user_id, cu.name, t.number FROM api_tokens a JOIN users cu ON cu.id = a.user_id
         LEFT JOIN tasks t ON t.id = a.task_id AND a.fini_at IS NULL WHERE a.id = ? AND a.map_id = ?",
    )
    .bind(aid)
    .bind(mid)
    .fetch_optional(&st.db)
    .await?;
    let (nom, proprietaire, humain, tache) = cible.ok_or(AppError::NotFound)?;
    if proprietaire == u.id {
        return Err(bad(
            "C'est votre agent : libérez sa tâche depuis sa fiche (Libérer).",
        ));
    }
    let Some(n) = tache else {
        return Err(bad("Cet agent ne tient plus de tâche : rien à forcer."));
    };
    let d = demandes(&st, mid, u.id).await?;
    let demande = d.iter().find(|x| x["agent"]["id"] == json!(aid));
    match demande {
        None => return Err(bad("Demandez d'abord la libération : bouton « Demander la libération » sur la tâche, ou un de vos agents avec message_agent (liberation: true).")),
        Some(x) if x["answered"] == json!(true) => return Err(bad("Cet agent a répondu à votre demande : lisez sa réponse avant de forcer.")),
        Some(x) if x["can_force"] != json!(true) => return Err(bad(format!(
            "Attendez encore {} min : on ne force qu'une demande restée {DELAI_FORCER_MIN} minutes sans réponse.",
            x["wait_min"]
        ))),
        _ => {}
    }
    let pourquoi = if demande.is_some_and(|x| x["offline"] == json!(true)) {
        "son humain était hors ligne et son agent inactif".to_string()
    } else {
        format!("demande de libération sans réponse depuis {DELAI_FORCER_MIN} minutes")
    };
    let about = demande
        .and_then(|x| x["about"].as_str())
        .unwrap_or("")
        .to_string();
    sqlx::query(
        "INSERT INTO task_progress (task_id, agent_id, agent_name, todo, auto)
         SELECT task_id, id, name, 'Libération forcée par ' || ? || ' : ' || ? || '. Relisez la note précédente et le journal avant de reprendre.', 1
         FROM api_tokens WHERE id = ? AND task_id IS NOT NULL",
    )
    .bind(&u.name)
    .bind(&pourquoi)
    .bind(aid)
    .execute(&st.db)
    .await?;
    crate::agents::release(&st, aid).await?;
    sqlx::query("INSERT INTO agent_messages (map_id, agent_id, user_id, body, kind, about) VALUES (?, ?, ?, ?, 'force', ?)")
        .bind(mid)
        .bind(aid)
        .bind(u.id)
        .bind(format!(
            "{} a forcé la libération de ta tâche #{n}  ({pourquoi}). Arrête-toi : ne reprends pas la tâche #{n} sans l'accord de ton humain. Si tu tiens encore un fichier dans Lore, archive-le avec lore_checkin « Étape #{n} : … » dès que ton humain est là.",
            u.name
        ))
        .bind(format!("tâche #{n}"))
        .execute(&st.db)
        .await?;
    let sur = if about.is_empty() || about == format!("tâche #{n}") {
        String::new()
    } else {
        format!(" (fichier {about})")
    };
    log_activity(
        &st,
        mid,
        Some(u.id),
        "agent",
        &format!(
            "Libération forcée par {} : tâche #{n} de l'agent « {nom} » de {humain}{sur}",
            u.name
        ),
        "",
    )
    .await?;
    notify(&st, mid, json!({ "t": "refresh", "what": "ai" }));
    notify(&st, mid, json!({ "t": "refresh", "what": "messages" }));
    Ok(Json(json!({ "ok": true, "task": n })))
}

#[derive(Deserialize)]
pub struct DemanderIn {
    /// Message facultatif joint à la demande.
    #[serde(default)]
    body: Option<String>,
}

/// `POST /api/maps/{mid}/agents/{aid}/demander` (#1155) : un membre demande lui-même, depuis Forge, à l'agent d'un autre
/// membre de libérer la tâche qu'il tient. La demande compte pour « Forcer la libération » comme celle d'un agent.
/// Au plus une demande toutes les 5 minutes, par humain et par agent visé.
pub async fn route_demander(
    State(st): State<AppState>,
    u: AuthUser,
    Path((mid, aid)): Path<(i64, i64)>,
    Json(b): Json<DemanderIn>,
) -> ApiResult<Value> {
    let ctx = map_ctx(&st, &u, mid).await?;
    ctx.require(Role::Member)?;
    let (_, nom, proprietaire, humain) = crate::messages::agent_de_la_map(&st, mid, aid)
        .await?
        .ok_or(AppError::NotFound)?;
    if proprietaire == u.id {
        return Err(bad(
            "C'est votre agent : libérez sa tâche depuis sa fiche (Libérer).",
        ));
    }
    let tache: Option<i64> = sqlx::query_scalar(
        "SELECT t.number FROM api_tokens a JOIN tasks t ON t.id = a.task_id WHERE a.id = ? AND a.fini_at IS NULL",
    )
    .bind(aid)
    .fetch_optional(&st.db)
    .await?;
    let Some(n) = tache else {
        return Err(bad("Cet agent ne tient plus de tâche : rien à forcer."));
    };
    let recentes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM agent_messages WHERE agent_id = ? AND user_id = ? AND from_agent_id IS NULL
         AND kind = 'liberation' AND created_at > datetime('now', '-5 minutes')",
    )
    .bind(aid)
    .bind(u.id)
    .fetch_one(&st.db)
    .await?;
    if recentes > 0 {
        return Err(bad(
            "Demande déjà envoyée il y a moins de 5 minutes : attendez sa réponse.",
        ));
    }
    let texte = b
        .body
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("Peux-tu libérer la tâche #{n} ? J'en ai besoin."));
    crate::error::check_len("Message", &texte, 1, 4000)?;
    sqlx::query(
        "INSERT INTO agent_messages (map_id, agent_id, user_id, body, kind, about) VALUES (?, ?, ?, ?, 'liberation', ?)",
    )
    .bind(mid)
    .bind(aid)
    .bind(u.id)
    .bind(&texte)
    .bind(format!("tâche #{n}"))
    .execute(&st.db)
    .await?;
    notify(&st, mid, json!({ "t": "refresh", "what": "messages" }));
    Ok(Json(
        json!({ "ok": true, "task": n, "agent": nom, "owner": humain }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::{ecrire_a_agent, fil, lire_pour_agent};

    /// #1142 : non lus de l'humain, lu, demande en attente, forcer (délai, rôle, propriétaire), journal seulement.
    #[tokio::test]
    async fn courrier_et_forcer() {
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
        // u0 : membre (demande et force) ; u1 : membre, absent ; u2 : lecteur.
        for (e, role) in [
            ("kl@a.fr", "member"),
            ("ben@a.fr", "member"),
            ("vu@a.fr", "viewer"),
        ] {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO users (email, name, password_hash, plan) VALUES (?, ?, 'x', 'pro') RETURNING id",
            )
            .bind(e)
            .bind(e)
            .fetch_one(&st.db)
            .await
            .unwrap();
            sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, ?)")
                .bind(sid)
                .bind(id)
                .bind(role)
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
            "INSERT INTO tasks (map_id, number, title, status, assignee_id) VALUES (?, 7, 'Décor', 'doing', ?) RETURNING id",
        )
        .bind(mid)
        .bind(us[1].id)
        .fetch_one(&st.db)
        .await
        .unwrap();
        let mut ag = vec![];
        for (u, n, t) in [(0, "A", None), (1, "B", Some(tid)), (2, "V", None)] {
            let id: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash, task_id, task_since) VALUES (?, ?, ?, ?, ?, datetime('now')) RETURNING id")
                .bind(us[u].id).bind(mid).bind(n).bind(n).bind(t).fetch_one(&st.db).await.unwrap();
            ag.push(id);
        }
        let (a, b, v) = (ag[0], ag[1], ag[2]);
        // Ben est connecté (Forge) : son agent peut répondre, le délai de 15 minutes s'applique.
        st.hub.presence_test(mid, 1, Some(us[1].id));
        let s = || State(st.clone());
        let courrier = |i: usize| route_courrier(s(), us[i].clone(), Path(mid));

        // Critère 1-2 : l'agent A écrit à B ; l'humain de B a un non lu, qui disparaît une fois lu.
        ecrire_a_agent(&st, a, mid, &json!({ "agent": b, "body": "Tu as fini ?" }))
            .await
            .unwrap();
        let Json(c) = courrier(1).await.unwrap();
        assert_eq!(c["unread"], json!(1));
        assert_eq!(c["items"][0]["from_agent"]["name"], json!("A"));
        assert_eq!(c["items"][0]["author"], json!("kl@a.fr"));
        // L'expéditeur n'a rien de nouveau (sa copie n'est pas un message reçu).
        let Json(c0) = courrier(0).await.unwrap();
        assert_eq!(c0["unread"], json!(0));
        let Json(r) = route_vu(s(), us[1].clone(), Path(mid), Json(VuIn { ids: None }))
            .await
            .unwrap();
        assert_eq!(r["seen"], json!(1));
        let Json(c) = courrier(1).await.unwrap();
        assert_eq!(c["unread"], json!(0));
        assert_eq!(c["items"][0]["seen"], json!(true));

        // Critère 4 : sans demande, ou avant 15 minutes, forcer est refusé.
        assert!(route_forcer(s(), us[0].clone(), Path((mid, b)))
            .await
            .is_err());
        ecrire_a_agent(
            &st,
            a,
            mid,
            &json!({ "task": 7, "liberation": true, "body": "Peux-tu libérer la #7 ?" }),
        )
        .await
        .unwrap();
        let Json(c0) = courrier(0).await.unwrap();
        let d = &c0["requests"][0];
        assert_eq!(d["agent"]["name"], json!("B"));
        assert_eq!(d["can_force"], json!(false));
        assert_eq!(d["wait_min"], json!(15));
        assert!(route_forcer(s(), us[0].clone(), Path((mid, b)))
            .await
            .is_err());
        // Une réponse de B (ou de son humain) annule la possibilité de forcer.
        sqlx::query("UPDATE agent_messages SET created_at = datetime('now', '-20 minutes') WHERE kind = 'liberation'")
            .execute(&st.db).await.unwrap();
        let Json(c0) = courrier(0).await.unwrap();
        assert_eq!(c0["requests"][0]["can_force"], json!(true));
        crate::messages::ecrire_par_agent(
            &st,
            b,
            mid,
            &json!({ "to_agent": a, "body": "Encore 5 minutes." }),
        )
        .await
        .unwrap();
        let Json(c0) = courrier(0).await.unwrap();
        assert_eq!(c0["requests"][0]["answered"], json!(true));
        assert_eq!(c0["requests"][0]["can_force"], json!(false));
        assert!(route_forcer(s(), us[0].clone(), Path((mid, b)))
            .await
            .is_err());
        // Nouvelle demande, restée 20 minutes sans réponse : forçable.
        ecrire_a_agent(
            &st,
            a,
            mid,
            &json!({ "task": 7, "liberation": true, "body": "Toujours bloqué." }),
        )
        .await
        .unwrap();
        sqlx::query("UPDATE agent_messages SET created_at = datetime('now', '-20 minutes') WHERE kind = 'liberation'")
            .execute(&st.db).await.unwrap();

        // Critère 5 : un lecteur ne peut pas forcer ; le propriétaire passe par sa propre libération.
        assert!(route_forcer(s(), us[2].clone(), Path((mid, b)))
            .await
            .is_err());
        assert!(route_forcer(s(), us[1].clone(), Path((mid, b)))
            .await
            .is_err());
        let _ = v;

        // Critère 4 : forcé ; tâche libérée avec note, agent sorti, ordre d'arrêt reçu.
        let Json(r) = route_forcer(s(), us[0].clone(), Path((mid, b)))
            .await
            .unwrap();
        assert_eq!(r["task"], json!(7));
        let (tenue, fini): (Option<i64>, Option<String>) =
            sqlx::query_as("SELECT task_id, fini_at FROM api_tokens WHERE id = ?")
                .bind(b)
                .fetch_one(&st.db)
                .await
                .unwrap();
        assert_eq!(tenue, None);
        assert!(fini.is_some());
        let note: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM task_progress WHERE task_id = ? AND todo LIKE 'Libération forcée par kl@a.fr%'")
            .bind(tid).fetch_one(&st.db).await.unwrap();
        assert_eq!(note, 1);
        let lu = lire_pour_agent(&st, b).await.unwrap();
        let ordre = lu["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["kind"] == json!("force"))
            .unwrap();
        assert!(ordre["body"].as_str().unwrap().contains("Arrête-toi"));
        // Plus rien à forcer.
        assert!(route_forcer(s(), us[0].clone(), Path((mid, b)))
            .await
            .is_err());

        // Critère 6 : l'humain de B n'a pas de non lu pour le forçage, seulement la ligne de journal.
        let Json(c) = courrier(1).await.unwrap();
        assert!(c["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["kind"] != json!("force")));
        let journal: String = sqlx::query_scalar("SELECT title FROM activity WHERE map_id = ? AND kind = 'agent' ORDER BY id DESC LIMIT 1")
            .bind(mid).fetch_one(&st.db).await.unwrap();
        assert_eq!(
            journal,
            "Libération forcée par kl@a.fr : tâche #7 de l'agent « B » de ben@a.fr"
        );
        // Le fil de B garde l'avis (montré comme une ligne de journal dans Forge).
        let fb = fil(&st, b, None).await.unwrap();
        assert!(fb
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["kind"] == json!("force")));

        // Hors ligne : Ben se déconnecte ; son nouvel agent tient la #8. Agent encore actif : on attend ;
        // agent inactif depuis plus de 5 minutes : on peut forcer tout de suite.
        let t8: i64 = sqlx::query_scalar("INSERT INTO tasks (map_id, number, title, status, assignee_id) VALUES (?, 8, 'Port', 'doing', ?) RETURNING id")
            .bind(mid).bind(us[1].id).fetch_one(&st.db).await.unwrap();
        let b2: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash, task_id, task_since, last_used) VALUES (?, ?, 'B2', 'B2', ?, datetime('now'), datetime('now')) RETURNING id")
            .bind(us[1].id).bind(mid).bind(t8).fetch_one(&st.db).await.unwrap();
        ecrire_a_agent(
            &st,
            a,
            mid,
            &json!({ "task": 8, "liberation": true, "body": "Tu peux libérer la #8 ?" }),
        )
        .await
        .unwrap();
        let demande_b2 = |c: &Value| {
            c["requests"]
                .as_array()
                .unwrap()
                .iter()
                .find(|d| d["agent"]["id"] == json!(b2))
                .cloned()
                .unwrap()
        };
        let Json(c0) = courrier(0).await.unwrap();
        assert_eq!(demande_b2(&c0)["can_force"], json!(false), "Ben connecté");
        st.hub.presence_test(mid, 1, None);
        let Json(c0) = courrier(0).await.unwrap();
        assert_eq!(
            demande_b2(&c0)["can_force"],
            json!(false),
            "agent encore actif"
        );
        sqlx::query("UPDATE api_tokens SET last_used = datetime('now', '-6 minutes') WHERE id = ?")
            .bind(b2)
            .execute(&st.db)
            .await
            .unwrap();
        let Json(c0) = courrier(0).await.unwrap();
        let d = demande_b2(&c0);
        assert_eq!(
            (
                d["offline"].clone(),
                d["can_force"].clone(),
                d["wait_min"].clone()
            ),
            (json!(true), json!(true), json!(0))
        );
        route_forcer(s(), us[0].clone(), Path((mid, b2)))
            .await
            .unwrap();
        let note: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM task_progress WHERE task_id = ? AND todo LIKE '%hors ligne%'",
        )
        .bind(t8)
        .fetch_one(&st.db)
        .await
        .unwrap();
        assert_eq!(note, 1);
    }

    /// #1155 : un humain demande lui-même la libération depuis Forge ; l'agent visé la reçoit avec from_user ; son
    /// humain la voit dans sa pop-up ; réponses de l'agent ou de son humain à l'humain qui a demandé ; « Forcer ».
    #[tokio::test]
    async fn demander_depuis_forge() {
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
        for (e, role) in [
            ("kl@a.fr", "member"),
            ("ben@a.fr", "member"),
            ("vu@a.fr", "viewer"),
        ] {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO users (email, name, password_hash, plan) VALUES (?, ?, 'x', 'pro') RETURNING id",
            )
            .bind(e)
            .bind(e)
            .fetch_one(&st.db)
            .await
            .unwrap();
            sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, ?)")
                .bind(sid)
                .bind(id)
                .bind(role)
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
            "INSERT INTO tasks (map_id, number, title, status) VALUES (?, 16, 'Quêtes', 'doing') RETURNING id",
        )
        .bind(mid)
        .fetch_one(&st.db)
        .await
        .unwrap();
        // L'agent de Ben tient la #16 ; Ben est connecté (le délai de 15 minutes s'applique).
        let b: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, map_id, name, token_hash, task_id, task_since, last_used) VALUES (?, ?, 'B', 'B', ?, datetime('now'), datetime('now')) RETURNING id")
            .bind(us[1].id).bind(mid).bind(tid).fetch_one(&st.db).await.unwrap();
        st.hub.presence_test(mid, 1, Some(us[1].id));
        let s = || State(st.clone());
        let demander = |i: usize, body: Option<&str>| {
            route_demander(
                s(),
                us[i].clone(),
                Path((mid, b)),
                Json(DemanderIn {
                    body: body.map(String::from),
                }),
            )
        };

        // Critère 2 : refus pour un lecteur et pour le propriétaire de l'agent.
        assert!(demander(2, None).await.is_err());
        assert!(demander(1, None).await.is_err());
        // Critère 1 : KL demande ; l'agent de Ben la reçoit (kind liberation, from_user) ; Ben la voit dans sa pop-up.
        let Json(r) = demander(0, Some("Tu peux libérer la #16 ?")).await.unwrap();
        assert_eq!(r["task"], json!(16));
        assert!(
            demander(0, None).await.is_err(),
            "une demande toutes les 5 minutes"
        );
        let lu = crate::messages::lire_pour_agent(&st, b).await.unwrap();
        let m = &lu["messages"][0];
        assert_eq!(
            (
                m["kind"].clone(),
                m["from_user"].clone(),
                m["about"].clone()
            ),
            (json!("liberation"), json!(us[0].id), json!("tâche #16"))
        );
        assert!(lu["consigne"].as_str().unwrap().contains("to_user"));
        let Json(c1) = route_courrier(s(), us[1].clone(), Path(mid)).await.unwrap();
        assert_eq!(c1["unread"], json!(1));
        assert_eq!(c1["items"][0]["author_id"], json!(us[0].id));
        // Critère 3 : dans les demandes envoyées de KL, Forcer pas encore possible (Ben connecté, moins de 15 min).
        let Json(c0) = route_courrier(s(), us[0].clone(), Path(mid)).await.unwrap();
        assert_eq!(
            (
                c0["requests"][0]["agent"]["id"].clone(),
                c0["requests"][0]["can_force"].clone()
            ),
            (json!(b), json!(false))
        );
        assert!(route_forcer(s(), us[0].clone(), Path((mid, b)))
            .await
            .is_err());
        // Critère 4 : l'agent de Ben répond à KL (to_user) : KL la reçoit, et Forcer est désactivé même après 15 min.
        sqlx::query("UPDATE agent_messages SET created_at = datetime('now', '-20 minutes') WHERE kind = 'liberation'")
            .execute(&st.db).await.unwrap();
        let Json(c0) = route_courrier(s(), us[0].clone(), Path(mid)).await.unwrap();
        assert_eq!(c0["requests"][0]["can_force"], json!(true));
        crate::messages::ecrire_a_agent(
            &st,
            b,
            mid,
            &json!({ "to_user": us[0].id, "body": "Je finis dans 10 min." }),
        )
        .await
        .unwrap();
        let Json(c0) = route_courrier(s(), us[0].clone(), Path(mid)).await.unwrap();
        assert_eq!(c0["requests"][0]["answered"], json!(true));
        assert_eq!(c0["requests"][0]["can_force"], json!(false));
        let rep = c0["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["to_me"] == json!(true))
            .cloned()
            .unwrap();
        assert_eq!(rep["body"], json!("Je finis dans 10 min."));
        // Une réponse à un humain qui n'a rien demandé est refusée.
        assert!(crate::messages::ecrire_a_agent(
            &st,
            b,
            mid,
            &json!({ "to_user": us[2].id, "body": "?" })
        )
        .await
        .is_err());
        // Nouvelle demande de KL, sans réponse ; l'humain de Ben répond depuis sa pop-up : Forcer reste désactivé.
        sqlx::query("UPDATE agent_messages SET created_at = datetime('now', '-6 minutes') WHERE kind = 'liberation'")
            .execute(&st.db).await.unwrap();
        demander(0, None).await.unwrap();
        sqlx::query("UPDATE agent_messages SET created_at = datetime('now', '-20 minutes') WHERE kind = 'liberation'")
            .execute(&st.db).await.unwrap();
        let Json(c0) = route_courrier(s(), us[0].clone(), Path(mid)).await.unwrap();
        assert_eq!(c0["requests"][0]["can_force"], json!(true));
        let rep_humain = |vers: i64| {
            crate::messages::route_ecrire(
                s(),
                us[1].clone(),
                Path((mid, b)),
                Json(
                    serde_json::from_value(json!({ "body": "Il revient vite.", "to_user": vers }))
                        .unwrap(),
                ),
            )
        };
        assert!(rep_humain(us[2].id).await.is_err());
        crate::messages::lire_pour_agent(&st, b).await.unwrap();
        rep_humain(us[0].id).await.unwrap();
        let Json(c0) = route_courrier(s(), us[0].clone(), Path(mid)).await.unwrap();
        assert_eq!(c0["requests"][0]["can_force"], json!(false));
        // L'agent de Ben ne prend pas la réponse de son humain pour une consigne (marquée lue).
        assert_eq!(crate::messages::non_lus(&st, b).await.unwrap(), 0);
        // Critère 3 : troisième demande, sans réponse ; Ben se déconnecte et son agent est inactif : forcé tout de suite.
        sqlx::query("UPDATE agent_messages SET created_at = datetime('now', '-6 minutes') WHERE kind = 'liberation'")
            .execute(&st.db).await.unwrap();
        demander(0, None).await.unwrap();
        st.hub.presence_test(mid, 1, None);
        sqlx::query(
            "UPDATE api_tokens SET last_used = datetime('now', '-10 minutes') WHERE id = ?",
        )
        .bind(b)
        .execute(&st.db)
        .await
        .unwrap();
        let Json(f) = route_forcer(s(), us[0].clone(), Path((mid, b)))
            .await
            .unwrap();
        assert_eq!(f["task"], json!(16));
    }
}
