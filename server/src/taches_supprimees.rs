//! Suppression d'une tâche par une IA (#1054) : quand un agent réorganise le tableau (retour de test, réalignement),
//! une tâche devenue inutile quitte le tableau aussitôt, sans validation, comme les suppressions UEFN (décision du
//! 07/12, #1034). Une copie complète est gardée dans `deleted_tasks` et se restaure depuis le fil d'avancement.
//! Le numéro d'une tâche supprimée n'est jamais redonné (`prochain_numero`).
use crate::{
    access::{map_ctx, MapCtx},
    auth::AuthUser,
    error::{bad, ApiResult, AppError},
    AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};

/// Numéro de la prochaine tâche de la map : après toutes ses tâches, y compris celles supprimées par une IA, pour
/// qu'une tâche restaurée retrouve toujours son numéro.
pub async fn prochain_numero(st: &AppState, mid: i64) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT MAX(COALESCE((SELECT MAX(number) FROM tasks WHERE map_id = ?1), 0),
                    COALESCE((SELECT MAX(number) FROM deleted_tasks WHERE map_id = ?1), 0)) + 1",
    )
    .bind(mid)
    .fetch_one(&st.db)
    .await?)
}

fn liste(nums: &[i64]) -> String {
    nums.iter()
        .map(|n| format!("#{n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn nums(v: &Value) -> Vec<i64> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_i64()).collect())
        .unwrap_or_default()
}

/// Retire la tâche `number` du tableau. `agent` : l'agent qui le demande. `remplacee_par` : la tâche qui la
/// remplace ; celles qui attendaient la tâche supprimée l'attendent à sa place.
pub async fn supprimer(
    st: &AppState,
    ctx: &MapCtx,
    agent: Option<i64>,
    number: i64,
    raison: &str,
    remplacee_par: Option<i64>,
) -> Result<Value, AppError> {
    ctx.can_edit()?;
    let raison = raison.trim();
    if raison.is_empty() {
        return Err(bad(
            "Raison manquante : dites pourquoi la tâche n'est plus utile (reason).",
        ));
    }
    let raison: String = raison.chars().take(500).collect();
    let t: Option<(i64, String, String, Option<i64>, Option<i64>)> = sqlx::query_as(
        "SELECT id, title, status, agent_id, assignee_id FROM tasks WHERE map_id = ? AND number = ?",
    )
    .bind(ctx.map_id)
    .bind(number)
    .fetch_optional(&st.db)
    .await?;
    let (tid, titre, statut, tenue_par, assignee) =
        t.ok_or_else(|| bad(format!("Tâche #{number} introuvable dans cette map.")))?;
    if statut == "done" {
        return Err(AppError::Conflict(format!(
            "La tâche #{number} est faite : une tâche faite reste dans l'historique, elle ne se supprime pas."
        )));
    }
    // Réservée par un autre agent (claim_task, même encore « à faire »), ou en cours chez quelqu'un d'autre.
    let reservee_par: Option<i64> =
        sqlx::query_scalar("SELECT id FROM api_tokens WHERE task_id = ? AND id IS NOT ?")
            .bind(tid)
            .bind(agent)
            .fetch_optional(&st.db)
            .await?;
    let en_cours_ailleurs = statut == "doing"
        && match (tenue_par, agent) {
            (Some(t), Some(a)) => t != a,
            (Some(_), None) => true,
            (None, _) => assignee.is_some_and(|u| u != ctx.user.id),
        };
    {
        if reservee_par.is_some() || en_cours_ailleurs {
            return Err(AppError::Conflict(format!(
                "La tâche #{number} est en cours chez quelqu'un d'autre : elle ne se supprime pas. Écrivez-lui (comment_task) ou demandez à votre humain."
            )));
        }
    }
    // Comme pour les dépendances (#974) : un agent ne touche qu'aux tâches de son humain ou aux siennes.
    if let Some(ag) = agent {
        crate::ordre::verifier_agent(st, ctx, ag, number)
            .await
            .map_err(|e| match e {
                AppError::BadRequest(m) => bad(m.replace(
                    "un agent ne change que les dépendances des tâches de son humain ou des siennes",
                    "un agent ne supprime que les tâches de son humain ou les siennes",
                )),
                e => e,
            })?;
    }
    if let Some(r) = remplacee_par {
        if r == number {
            return Err(bad("Une tâche ne peut pas se remplacer elle-même."));
        }
        let existe: Option<i64> =
            sqlx::query_scalar("SELECT id FROM tasks WHERE map_id = ? AND number = ?")
                .bind(ctx.map_id)
                .bind(r)
                .fetch_optional(&st.db)
                .await?;
        if existe.is_none() {
            return Err(bad(format!(
                "La tâche de remplacement #{r} n'existe pas dans cette map."
            )));
        }
    }

    // Copie complète, prise avant la suppression (les cascades effacent le reste).
    let snapshot: String = sqlx::query_scalar(
        "SELECT json_object(
            'task', json((SELECT json_object('title', title, 'description', description, 'tag', tag, 'status', status,
                'assignee_id', assignee_id, 'minutes', minutes, 'planned_day', planned_day, 'lot', lot, 'ai', ai,
                'origin', origin, 'done_at', done_at, 'created_at', created_at, 'github_issue', github_issue,
                'uefn', uefn) FROM tasks WHERE id = ?1)),
            'depends_on', json((SELECT json_group_array(d.number) FROM task_deps x JOIN tasks d ON d.id = x.depends_on WHERE x.task_id = ?1)),
            'dependents', json((SELECT json_group_array(t.number) FROM task_deps x JOIN tasks t ON t.id = x.task_id WHERE x.depends_on = ?1)),
            'subtasks', json((SELECT json_group_array(json_object('title', title, 'done', done)) FROM (SELECT * FROM subtasks WHERE task_id = ?1 ORDER BY id))),
            'events', json((SELECT json_group_array(json_object('user_id', user_id, 'what', what, 'via', via, 'at', at)) FROM (SELECT * FROM task_events WHERE task_id = ?1 ORDER BY id))),
            'progress', json((SELECT json_group_array(json_object('agent_id', agent_id, 'agent_name', agent_name, 'done', done, 'todo', todo,
                'files', files, 'auto', auto, 'created_at', created_at)) FROM (SELECT * FROM task_progress WHERE task_id = ?1 ORDER BY id))))",
    )
    .bind(tid)
    .fetch_one(&st.db)
    .await?;
    let snap: Value = serde_json::from_str(&snapshot).map_err(|e| AppError::Internal(e.into()))?;
    let dependantes = nums(&snap["dependents"]);

    let mut tx = st.db.begin().await?;
    let did: i64 = sqlx::query_scalar(
        "INSERT INTO deleted_tasks (map_id, number, title, reason, replaced_by, snapshot, deleted_by, agent_id)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(ctx.map_id)
    .bind(number)
    .bind(&titre)
    .bind(&raison)
    .bind(remplacee_par)
    .bind(&snapshot)
    .bind(ctx.user.id)
    .bind(agent)
    .fetch_one(&mut *tx)
    .await?;
    // Les commentaires visent la tâche par son identifiant : rangés avec la copie, ils reviennent à la restauration
    // (et ne s'affichent pas sur une autre tâche entre-temps).
    sqlx::query("UPDATE comments SET target = ? WHERE map_id = ? AND target = ?")
        .bind(format!("deleted-task:{did}"))
        .bind(ctx.map_id)
        .bind(format!("task:{tid}"))
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM tasks WHERE id = ?")
        .bind(tid)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    // Celles qui attendaient la tâche supprimée attendent maintenant sa remplaçante.
    let mut ajouts: Vec<i64> = vec![];
    let mut echecs: Vec<String> = vec![];
    if let Some(r) = remplacee_par {
        for d in dependantes.iter().copied().filter(|d| *d != r) {
            match crate::ordre::changer(st, ctx, ctx.user.id, agent, d, &[r], &[]).await {
                Ok(_) => ajouts.push(d),
                Err(e) => echecs.push(format!("#{d} : {e}")),
            }
        }
        if !ajouts.is_empty() {
            sqlx::query("UPDATE deleted_tasks SET snapshot = json_set(snapshot, '$.added', json(?)) WHERE id = ?")
                .bind(json!(ajouts).to_string())
                .bind(did)
                .execute(&st.db)
                .await?;
        }
    }
    crate::access::notify(st, ctx.map_id, json!({ "t": "refresh", "what": "tasks" }));

    let mut message = format!("Tâche #{number} « {titre} » supprimée du tableau (restaurable depuis le fil d'avancement de la map).");
    match remplacee_par {
        Some(r) if !ajouts.is_empty() => {
            message.push_str(&format!(" {} attend(ent) maintenant #{r}.", liste(&ajouts)))
        }
        None if !dependantes.is_empty() => {
            message.push_str(&format!(" {} ne l'attend(ent) plus.", liste(&dependantes)))
        }
        _ => {}
    }
    if !echecs.is_empty() {
        message.push_str(&format!(
            " Dépendance vers la remplaçante non ajoutée : {}.",
            echecs.join(" ; ")
        ));
    }
    Ok(
        json!({ "number": number, "deleted": did, "dependents": dependantes, "now_wait_for_replacement": ajouts, "message": message }),
    )
}

/// Remet une tâche supprimée sur le tableau, avec son numéro, son contenu, son historique, ses commentaires et ses
/// dépendances d'origine (celles qui existent encore). Les liens posés vers la remplaçante à la suppression sont
/// retirés.
pub async fn restaurer(st: &AppState, ctx: &MapCtx, did: i64) -> Result<Value, AppError> {
    ctx.can_edit()?;
    let r: Option<(i64, String, String, Option<i64>, Option<String>)> = sqlx::query_as(
        "SELECT number, title, snapshot, replaced_by, restored_at FROM deleted_tasks WHERE id = ? AND map_id = ?",
    )
    .bind(did)
    .bind(ctx.map_id)
    .fetch_optional(&st.db)
    .await?;
    let (number, titre, snapshot, remplacee_par, deja) = r.ok_or(AppError::NotFound)?;
    if deja.is_some() {
        return Err(AppError::Conflict(format!(
            "La tâche #{number} est déjà restaurée."
        )));
    }
    let s: Value = serde_json::from_str(&snapshot).map_err(|e| AppError::Internal(e.into()))?;
    let t = &s["task"];
    // Une tâche « en cours » perd son agent à la suppression : elle revient à faire.
    let statut = match t["status"].as_str() {
        Some("doing") | None => "todo",
        Some(x) => x,
    };
    let mut tx = st.db.begin().await?;
    let tid: i64 = sqlx::query_scalar(
        "INSERT INTO tasks (map_id, number, title, description, tag, status, assignee_id, minutes, planned_day, lot, ai,
            origin, done_at, created_at, github_issue, uefn)
         VALUES (?, ?, ?, ?, ?, ?, (SELECT id FROM users WHERE id = ?), ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(ctx.map_id)
    .bind(number)
    .bind(&titre)
    .bind(t["description"].as_str().unwrap_or(""))
    .bind(t["tag"].as_str().unwrap_or("code"))
    .bind(statut)
    .bind(t["assignee_id"].as_i64())
    .bind(t["minutes"].as_i64().unwrap_or(60))
    .bind(t["planned_day"].as_str())
    .bind(t["lot"].as_str().unwrap_or(""))
    .bind(t["ai"].as_i64().unwrap_or(0))
    .bind(t["origin"].as_str().unwrap_or(""))
    .bind(t["done_at"].as_str())
    .bind(t["created_at"].as_str())
    .bind(t["github_issue"].as_i64())
    .bind(t["uefn"].as_i64().unwrap_or(0))
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(d) if d.message().contains("UNIQUE") => AppError::Conflict(format!(
            "Le numéro #{number} est déjà pris par une autre tâche : restauration impossible."
        )),
        e => e.into(),
    })?;
    for x in s["subtasks"].as_array().into_iter().flatten() {
        sqlx::query("INSERT INTO subtasks (task_id, title, done) VALUES (?, ?, ?)")
            .bind(tid)
            .bind(x["title"].as_str().unwrap_or(""))
            .bind(x["done"].as_i64().unwrap_or(0))
            .execute(&mut *tx)
            .await?;
    }
    for x in s["events"].as_array().into_iter().flatten() {
        sqlx::query("INSERT INTO task_events (task_id, user_id, what, via, at) VALUES (?, (SELECT id FROM users WHERE id = ?), ?, ?, ?)")
            .bind(tid)
            .bind(x["user_id"].as_i64())
            .bind(x["what"].as_str().unwrap_or(""))
            .bind(x["via"].as_str().unwrap_or("Bouton"))
            .bind(x["at"].as_str())
            .execute(&mut *tx)
            .await?;
    }
    for x in s["progress"].as_array().into_iter().flatten() {
        sqlx::query("INSERT INTO task_progress (task_id, agent_id, agent_name, done, todo, files, auto, created_at) VALUES (?, (SELECT id FROM api_tokens WHERE id = ?), ?, ?, ?, ?, ?, ?)")
            .bind(tid)
            .bind(x["agent_id"].as_i64())
            .bind(x["agent_name"].as_str().unwrap_or(""))
            .bind(x["done"].as_str().unwrap_or(""))
            .bind(x["todo"].as_str().unwrap_or(""))
            .bind(x["files"].as_str().unwrap_or("[]"))
            .bind(x["auto"].as_i64().unwrap_or(0))
            .bind(x["created_at"].as_str())
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE comments SET target = ? WHERE map_id = ? AND target = ?")
        .bind(format!("task:{tid}"))
        .bind(ctx.map_id)
        .bind(format!("deleted-task:{did}"))
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO task_events (task_id, user_id, what, via) VALUES (?, ?, 'Tâche restaurée', 'Bouton')")
        .bind(tid)
        .bind(ctx.user.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE deleted_tasks SET restored_at = datetime('now'), restored_by = ? WHERE id = ?",
    )
    .bind(ctx.user.id)
    .bind(did)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    // Dépendances d'origine, celles qui sont encore possibles (tâche toujours là, pas de boucle).
    let mut non_remises: Vec<i64> = vec![];
    let avant: Vec<i64> = nums(&s["depends_on"]);
    let mut gardees: Vec<i64> = vec![];
    for n in avant {
        let mut essai = gardees.clone();
        essai.push(n);
        if crate::tasks::set_deps(st, ctx.map_id, tid, &essai)
            .await
            .is_ok()
        {
            gardees = essai;
        } else {
            non_remises.push(n);
        }
    }
    let ajouts = nums(&s["added"]);
    for d in nums(&s["dependents"]) {
        let Some(did_d): Option<i64> =
            sqlx::query_scalar("SELECT id FROM tasks WHERE map_id = ? AND number = ?")
                .bind(ctx.map_id)
                .bind(d)
                .fetch_optional(&st.db)
                .await?
        else {
            continue;
        };
        let mut deps: Vec<i64> = sqlx::query_scalar(
            "SELECT t.number FROM task_deps x JOIN tasks t ON t.id = x.depends_on WHERE x.task_id = ? ORDER BY t.number",
        )
        .bind(did_d)
        .fetch_all(&st.db)
        .await?;
        if let Some(r) = remplacee_par.filter(|_| ajouts.contains(&d)) {
            deps.retain(|n| *n != r);
        }
        if !deps.contains(&number) {
            deps.push(number);
        }
        if crate::tasks::set_deps(st, ctx.map_id, did_d, &deps)
            .await
            .is_err()
        {
            non_remises.push(d);
        }
    }
    crate::access::notify(st, ctx.map_id, json!({ "t": "refresh", "what": "tasks" }));
    let mut message = format!("Tâche #{number} restaurée.");
    if !non_remises.is_empty() {
        message.push_str(&format!(
            " Liens non remis (tâche disparue ou boucle) : {}.",
            liste(&non_remises)
        ));
    }
    Ok(json!({ "number": number, "id": tid, "message": message }))
}

/// `POST /api/deleted-tasks/{id}/restore` : bouton « Restaurer » du fil d'avancement.
pub async fn route_restaurer(
    State(st): State<AppState>,
    u: AuthUser,
    Path(did): Path<i64>,
) -> ApiResult<Value> {
    let mid: i64 = sqlx::query_scalar("SELECT map_id FROM deleted_tasks WHERE id = ?")
        .bind(did)
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound)?;
    let ctx = map_ctx(&st, &u, mid).await?;
    Ok(Json(restaurer(&st, &ctx, did).await?))
}
