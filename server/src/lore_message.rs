//! Message d'archive Lore suggéré (#1044) : résumé, par un algorithme local, des actions UEFN journalisées depuis
//! le dernier check-in Lore réussi de la map. L'humain le relit et le modifie avant d'archiver.
use crate::{
    access::map_ctx,
    auth::AuthUser,
    error::{ApiResult, AppError},
    AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Longueur maximale du message suggéré : Lore en accepte 300, POP peut y ajouter « #n ».
const MAX: usize = 260;

/// Une action du journal faite depuis le dernier check-in.
pub struct Ligne {
    pub action: String,
    pub args: Value,
    pub task: Option<i64>,
    pub who: Option<String>,
}

/// Actions qui ne changent rien dans le projet (lecture, session de test, enregistrement, annulation d'une action
/// déjà retirée du résumé).
fn sans_effet(action: &str) -> bool {
    matches!(
        action,
        "lore_checkin"
            | "save_level"
            | "compile"
            | "push_session"
            | "start_session"
            | "stop_session"
            | "session_output"
            | "refresh_actors"
            | "render_topview"
            | "actor_select"
            | "island_settings"
            | "device_options"
            | "actor_restore"
            | "actor_update_raw"
            | "modular_undo"
    )
}

fn pluriel(n: usize, un: &str, plusieurs: &str) -> String {
    if n == 1 {
        format!("1 {un}")
    } else {
        format!("{n} {plusieurs}")
    }
}

/// Nom court d'un fichier Verse (sans dossier).
fn nom_fichier(p: &str) -> String {
    p.rsplit('/').next().unwrap_or(p).to_string()
}

/// Liste courte : les trois premiers, puis « … ».
fn liste(v: &BTreeSet<String>) -> String {
    let mut s = v.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if v.len() > 3 {
        s.push_str(", …");
    }
    s
}

/// Compose le message à partir des actions (les plus anciennes d'abord). Vide s'il n'y a rien à résumer.
pub fn composer(lignes: &[Ligne]) -> String {
    let ids = |a: &Value| -> Vec<String> {
        a["ids"]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut modifies = BTreeSet::new();
    let mut supprimes = BTreeSet::new();
    let mut dupliques = BTreeSet::new();
    let mut fichiers = BTreeSet::new();
    let mut fichiers_suppr = BTreeSet::new();
    let mut compte: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut auteurs: Vec<String> = vec![];
    for l in lignes.iter().filter(|l| !sans_effet(&l.action)) {
        match l.action.as_str() {
            "actor_update" => modifies.extend(ids(&l.args)),
            "actor_delete" => supprimes.extend(ids(&l.args)),
            "actor_duplicate" => dupliques.extend(ids(&l.args)),
            "write_file" => {
                fichiers.insert(nom_fichier(l.args["path"].as_str().unwrap_or("")));
            }
            "rename_file" => {
                fichiers.insert(nom_fichier(l.args["to"].as_str().unwrap_or("")));
            }
            "delete_file" => {
                fichiers_suppr.insert(nom_fichier(l.args["path"].as_str().unwrap_or("")));
            }
            a => {
                let k = match a {
                    "actor_spawn" | "mesh_spawn" => "pose",
                    "actor_blockout" => "blockout",
                    "modular_build" => "modulaire",
                    "dress_build" => "habillage",
                    "mesh_lot" => "lot",
                    "actor_scatter" => "dispersion",
                    "actor_organize" => "rangement",
                    "terrain_paint" | "terrain_restore" => "terrain",
                    "asset_import" => "import",
                    "material_build" | "material_instance" | "mesh_material" => "materiau",
                    "asset_delete" => "asset_suppr",
                    _ => "autre",
                };
                *compte.entry(k).or_default() += 1;
            }
        }
        if let Some(w) = l.who.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
            if !auteurs.iter().any(|x| x == w) {
                auteurs.push(w.to_string());
            }
        }
    }
    let n = |k: &str| compte.get(k).copied().unwrap_or(0);
    let mut parts: Vec<String> = vec![];
    if n("pose") > 0 {
        parts.push(pluriel(n("pose"), "pose", "poses"));
    }
    if n("blockout") > 0 {
        parts.push("blockout".into());
    }
    if n("modulaire") > 0 {
        parts.push("construction modulaire".into());
    }
    if n("habillage") > 0 {
        parts.push("habillage".into());
    }
    if n("lot") > 0 {
        parts.push(pluriel(n("lot"), "lot de meshes", "lots de meshes"));
    }
    if n("dispersion") > 0 {
        parts.push(pluriel(n("dispersion"), "dispersion", "dispersions"));
    }
    if !modifies.is_empty() {
        parts.push(pluriel(
            modifies.len(),
            "acteur modifié",
            "acteurs modifiés",
        ));
    }
    if !dupliques.is_empty() {
        parts.push(pluriel(
            dupliques.len(),
            "acteur dupliqué",
            "acteurs dupliqués",
        ));
    }
    if !supprimes.is_empty() {
        parts.push(pluriel(
            supprimes.len(),
            "acteur supprimé",
            "acteurs supprimés",
        ));
    }
    if n("rangement") > 0 {
        parts.push("rangement du niveau".into());
    }
    if n("terrain") > 0 {
        parts.push("terrain peint".into());
    }
    if n("import") > 0 {
        parts.push(pluriel(n("import"), "asset importé", "assets importés"));
    }
    if n("materiau") > 0 {
        parts.push(pluriel(
            n("materiau"),
            "matériau modifié",
            "matériaux modifiés",
        ));
    }
    if n("asset_suppr") > 0 {
        parts.push(pluriel(
            n("asset_suppr"),
            "asset supprimé",
            "assets supprimés",
        ));
    }
    fichiers.retain(|f| !f.is_empty());
    fichiers_suppr.retain(|f| !f.is_empty());
    if !fichiers.is_empty() {
        parts.push(format!("Verse : {}", liste(&fichiers)));
    }
    if !fichiers_suppr.is_empty() {
        parts.push(format!("Verse supprimé : {}", liste(&fichiers_suppr)));
    }
    if n("autre") > 0 {
        parts.push(pluriel(
            n("autre"),
            "autre changement",
            "autres changements",
        ));
    }
    if parts.is_empty() {
        return String::new();
    }
    let mut m = parts.join(", ");
    if let Some(c) = m.get(..1) {
        m = c.to_uppercase() + &m[1..];
    }
    if !auteurs.is_empty() {
        let par = format!(" (par {})", auteurs.join(", "));
        if m.chars().count() + par.chars().count() <= MAX {
            m.push_str(&par);
        }
    }
    if m.chars().count() > MAX {
        m = m.chars().take(MAX - 1).collect::<String>() + "…";
    }
    m
}

/// Tâches citées par les actions, sans doublon, dans l'ordre.
fn taches(lignes: &[Ligne]) -> Vec<i64> {
    let mut v: Vec<i64> = vec![];
    for t in lignes
        .iter()
        .filter(|l| !sans_effet(&l.action))
        .filter_map(|l| l.task)
    {
        if !v.contains(&t) {
            v.push(t);
        }
    }
    v
}

/// Actions faites (ni annulées, ni en attente, ni en échec) depuis le dernier check-in Lore réussi de la map.
pub async fn depuis_dernier_checkin(st: &AppState, mid: i64) -> Result<Vec<Ligne>, AppError> {
    let rows: Vec<(String, String, Option<i64>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT a.action, a.args, a.task_number, u.name, t.name FROM uefn_actions a LEFT JOIN users u ON u.id = a.user_id LEFT JOIN api_tokens t ON t.id = a.agent_id WHERE a.map_id = ? AND a.status = 'done' AND a.id > COALESCE((SELECT MAX(id) FROM uefn_actions WHERE map_id = ? AND action = 'lore_checkin' AND status = 'done'), 0) ORDER BY a.id LIMIT 5000",
    ).bind(mid).bind(mid).fetch_all(&st.db).await?;
    Ok(rows
        .into_iter()
        .map(|(action, args, task, user, agent)| Ligne {
            action,
            args: serde_json::from_str(&args).unwrap_or(Value::Null),
            task,
            who: agent.or(user),
        })
        .collect())
}

/// GET /api/maps/{mid}/uefn/checkin-suggestion : le message suggéré, les tâches citées, et si le relais de ce
/// membre signale des changements faits dans UEFN que POP ne connaît pas.
pub async fn suggestion(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    let lignes = depuis_dernier_checkin(&st, mid).await?;
    let ne = st.relays.non_enregistre(mid, u.id);
    let uefn = ne["count"].as_u64().unwrap_or(0) > 0 || ne["pending_checkin"] == json!(true);
    Ok(Json(json!({
        "message": composer(&lignes),
        "tasks": taches(&lignes),
        "uefn_changes": uefn,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(action: &str, args: Value, task: Option<i64>, who: &str) -> Ligne {
        Ligne {
            action: action.into(),
            args,
            task,
            who: Some(who.into()),
        }
    }

    #[test]
    fn resume_groupe_par_type() {
        let v = vec![
            l(
                "actor_update",
                json!({"ids": ["a", "b"]}),
                Some(3),
                "Yassine",
            ),
            l(
                "actor_update",
                json!({"ids": ["b", "c"]}),
                Some(3),
                "Claude",
            ),
            l("actor_spawn", json!({}), None, "Claude"),
            l(
                "write_file",
                json!({"path": "/Plugin/score_manager.verse"}),
                None,
                "Yassine",
            ),
            l("save_level", json!({}), None, "Yassine"),
            l("actor_delete", json!({"ids": ["z"]}), None, "Yassine"),
        ];
        assert_eq!(
            composer(&v),
            "1 pose, 3 acteurs modifiés, 1 acteur supprimé, Verse : score_manager.verse (par Yassine, Claude)"
        );
        assert_eq!(taches(&v), vec![3]);
    }

    #[test]
    fn rien_a_resumer() {
        assert_eq!(composer(&[]), "");
        let v = vec![
            l("save_level", json!({}), Some(2), "Y"),
            l("compile", json!({}), None, "Y"),
        ];
        assert_eq!(composer(&v), "");
        assert!(taches(&v).is_empty());
    }

    #[test]
    fn message_court() {
        let v: Vec<Ligne> = (0..200)
            .map(|i| {
                l(
                    "write_file",
                    json!({"path": format!("f{i}.verse")}),
                    None,
                    &format!("Auteur au nom très long numéro {i}"),
                )
            })
            .collect();
        let m = composer(&v);
        assert!(m.chars().count() <= MAX, "{m}");
        assert!(
            m.starts_with("Verse : f0.verse, f1.verse, f10.verse, …"),
            "{m}"
        );
    }

    /// Critère 2 : seules les actions faites après le dernier check-in réussi comptent.
    #[tokio::test]
    async fn depuis_le_dernier_checkin_reussi() {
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
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('j@a.fr', 'J', 'x') RETURNING id").fetch_one(&st.db).await.unwrap();
        let ajoute = |action: &'static str, args: &'static str, status: &'static str| {
            let st = st.clone();
            async move {
                sqlx::query("INSERT INTO uefn_actions (map_id, user_id, action, args, summary, status) VALUES (?, ?, ?, ?, '', ?)")
                    .bind(mid).bind(uid).bind(action).bind(args).bind(status)
                    .execute(&st.db).await.unwrap();
            }
        };
        ajoute("actor_spawn", "{}", "done").await;
        ajoute("lore_checkin", r#"{"message":"x"}"#, "done").await;
        ajoute("actor_update", r#"{"ids":["a"]}"#, "done").await;
        ajoute("actor_update", r#"{"ids":["b"]}"#, "undone").await;
        ajoute("lore_checkin", r#"{"message":"y"}"#, "failed").await;
        ajoute("actor_delete", r#"{"ids":["c"]}"#, "queued").await;
        ajoute("write_file", r#"{"path":"a.verse"}"#, "done").await;
        let v = depuis_dernier_checkin(&st, mid).await.unwrap();
        assert_eq!(composer(&v), "1 acteur modifié, Verse : a.verse (par J)");
    }
}
