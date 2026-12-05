use crate::{
    access::{log_activity, map_ctx, notify, Role},
    auth::AuthUser,
    error::{bad, check_len, ApiResult, AppError},
    studio::DEFAULT_CHECKS,
    AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

pub async fn checks(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT key, status, note FROM publish_checks WHERE map_id = ?")
            .bind(mid)
            .fetch_all(&st.db)
            .await?;
    Ok(Json(json!(DEFAULT_CHECKS.iter().map(|(k, title, rule)| {
        let r = rows.iter().find(|r| r.0 == *k);
        json!({ "key": k, "title": title, "rule": rule, "status": r.map(|r| r.1.as_str()).unwrap_or("todo"), "note": r.map(|r| r.2.as_str()).unwrap_or("") })
    }).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct CheckIn {
    status: String,
    note: Option<String>,
}

pub async fn set_check(
    State(st): State<AppState>,
    u: AuthUser,
    Path((mid, key)): Path<(i64, String)>,
    Json(b): Json<CheckIn>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?.require(Role::Freelance)?;
    if !DEFAULT_CHECKS.iter().any(|(k, _, _)| *k == key) {
        return Err(AppError::NotFound);
    }
    if !["ok", "warn", "block", "todo"].contains(&b.status.as_str()) {
        return Err(bad("Statut inconnu."));
    }
    let note = b.note.unwrap_or_default();
    check_len("Note", &note, 0, 400)?;
    sqlx::query("INSERT INTO publish_checks (map_id, key, status, note) VALUES (?, ?, ?, ?) ON CONFLICT(map_id, key) DO UPDATE SET status = excluded.status, note = excluded.note")
        .bind(mid).bind(&key).bind(&b.status).bind(note).execute(&st.db).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn steps(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    let rows: Vec<(i64, String, String, String, i64)> = sqlx::query_as(
        "SELECT id, time, title, owner, done FROM launch_steps WHERE map_id = ? ORDER BY time, id",
    )
    .bind(mid)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!(rows.into_iter().map(|(id, t, title, owner, done)| json!({"id": id, "time": t, "title": title, "owner": owner, "done": done == 1})).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
pub struct StepIn {
    time: String,
    title: String,
    owner: Option<String>,
}

pub async fn add_step(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Json(b): Json<StepIn>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?.require(Role::Member)?;
    check_len("Heure", &b.time, 4, 5)?;
    check_len("Étape", &b.title, 1, 140)?;
    sqlx::query("INSERT INTO launch_steps (map_id, time, title, owner) VALUES (?, ?, ?, ?)")
        .bind(mid)
        .bind(&b.time)
        .bind(b.title.trim())
        .bind(b.owner.unwrap_or_default())
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct DoneIn {
    done: bool,
}

pub async fn toggle_step(
    State(st): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<DoneIn>,
) -> ApiResult<Value> {
    let (mid,): (i64,) = sqlx::query_as("SELECT map_id FROM launch_steps WHERE id = ?")
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    map_ctx(&st, &u, mid).await?.require(Role::Freelance)?;
    sqlx::query("UPDATE launch_steps SET done = ? WHERE id = ?")
        .bind(b.done as i64)
        .bind(id)
        .execute(&st.db)
        .await?;
    notify(&st, mid, json!({ "t": "refresh", "what": "launch" }));
    Ok(Json(json!({ "ok": true })))
}

// ---------- Échange de playtests à crédits ----------

pub async fn exchange(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    let ctx = map_ctx(&st, &u, mid).await?;
    let credits: i64 = sqlx::query_scalar("SELECT credits FROM users WHERE id = ?")
        .bind(u.id)
        .fetch_one(&st.db)
        .await?;
    // Maps des autres studios encore ouvertes au test.
    let open: Vec<(i64, String, String, String, i64, i64, i64, String, i64)> = sqlx::query_as(
        "SELECT l.id, m.name, m.genre, s.name, l.minutes, l.reward, l.slots, l.island_code,
                EXISTS (SELECT 1 FROM playtest_feedback f WHERE f.listing_id = l.id AND f.tester_id = ?)
         FROM playtest_listings l JOIN maps m ON m.id = l.map_id JOIN studios s ON s.id = m.studio_id
         WHERE l.slots > 0 AND m.studio_id NOT IN (SELECT studio_id FROM memberships WHERE user_id = ?) ORDER BY l.id DESC LIMIT 30",
    )
    .bind(u.id)
    .bind(u.id)
    .fetch_all(&st.db)
    .await?;
    let mine: Vec<(i64, i64, i64, i64, String, i64)> = sqlx::query_as("SELECT l.id, l.minutes, l.reward, l.slots, l.created_at, (SELECT COUNT(*) FROM playtest_feedback f WHERE f.listing_id = l.id) FROM playtest_listings l WHERE l.map_id = ? ORDER BY l.id DESC").bind(mid).fetch_all(&st.db).await?;
    let fb: Vec<(String, i64, String, String, String, i64, String)> = sqlx::query_as(
        "SELECT u.name, f.left_minute, f.reason, f.understood, f.comeback, f.score, f.at FROM playtest_feedback f JOIN playtest_listings l ON l.id = f.listing_id JOIN users u ON u.id = f.tester_id WHERE l.map_id = ? ORDER BY f.id DESC LIMIT 50",
    )
    .bind(mid)
    .fetch_all(&st.db)
    .await?;
    let _ = ctx;
    // Scénarios de chaque demande (#349) : le playtesteur ne voit que ceux de la demande, avec leurs étapes.
    let mut open_json = vec![];
    for (id, map, genre, studio, min, reward, slots, code, done) in open {
        let sc = crate::scenarios::pour_playtest(&st, id).await?;
        open_json.push(json!({"id": id, "map": map, "genre": genre, "studio": studio, "minutes": min, "reward": reward, "slots": slots, "island_code": code, "done": done == 1, "scenarios": sc}));
    }
    let mut mine_json = vec![];
    for (id, min, reward, slots, at, received) in mine {
        let sc: Vec<String> = sqlx::query_scalar("SELECT s.title FROM playtest_scenarios p JOIN scenarios s ON s.id = p.scenario_id WHERE p.listing_id = ? ORDER BY s.id")
            .bind(id)
            .fetch_all(&st.db)
            .await?;
        mine_json.push(json!({"id": id, "minutes": min, "reward": reward, "slots": slots, "created_at": at, "received": received, "scenarios": sc}));
    }
    Ok(Json(json!({
        "credits": credits,
        "open": open_json,
        "mine": mine_json,
        "feedback": fb.into_iter().map(|(who, m, reason, und, cb, score, at)| json!({"who": who, "left_minute": m, "reason": reason, "understood": und, "comeback": cb, "score": score, "at": at})).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct ListingIn {
    slots: i64,
    reward: i64,
    minutes: i64,
    island_code: Option<String>,
    /// Scénarios validés de la map à faire jouer aux playtesteurs (#349), 5 au plus.
    scenarios: Option<Vec<i64>>,
}

pub async fn create_listing(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Json(b): Json<ListingIn>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?.require(Role::Member)?;
    if !(1..=20).contains(&b.slots)
        || !(5..=100).contains(&b.reward)
        || !(5..=60).contains(&b.minutes)
    {
        return Err(bad("Valeurs hors limites."));
    }
    let scenarios = b.scenarios.unwrap_or_default();
    if scenarios.len() > 5 {
        return Err(bad("Cinq scénarios au plus par demande."));
    }
    for sid in &scenarios {
        let ok: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM scenarios WHERE id = ? AND map_id = ? AND status = 'ready'",
        )
        .bind(sid)
        .bind(mid)
        .fetch_optional(&st.db)
        .await?;
        if ok.is_none() {
            return Err(bad("Choisissez des scénarios validés de cette map."));
        }
    }
    let cost = b.slots * b.reward;
    let mut tx = st.db.begin().await?;
    let r = sqlx::query("UPDATE users SET credits = credits - ? WHERE id = ? AND credits >= ?")
        .bind(cost)
        .bind(u.id)
        .bind(cost)
        .execute(&mut *tx)
        .await?;
    if r.rows_affected() == 0 {
        return Err(bad(format!("Il faut {cost} crédits.")));
    }
    let lid: i64 = sqlx::query_scalar("INSERT INTO playtest_listings (map_id, owner_id, minutes, reward, slots, island_code) VALUES (?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(mid).bind(u.id).bind(b.minutes).bind(b.reward).bind(b.slots).bind(b.island_code.unwrap_or_default().chars().take(20).collect::<String>())
        .fetch_one(&mut *tx).await?;
    for sid in &scenarios {
        sqlx::query(
            "INSERT OR IGNORE INTO playtest_scenarios (listing_id, scenario_id) VALUES (?, ?)",
        )
        .bind(lid)
        .bind(sid)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    log_activity(
        &st,
        mid,
        Some(u.id),
        "playtest",
        "Demande de playtest",
        &format!("{} testeurs, {} crédits", b.slots, cost),
    )
    .await?;
    Ok(Json(json!({ "ok": true, "cost": cost })))
}

#[derive(Deserialize)]
pub struct FeedbackIn {
    understood: String,
    left_minute: i64,
    reason: String,
    comeback: Option<String>,
    score: i64,
}

/// Le testeur répond au questionnaire guidé et gagne les crédits de la demande.
pub async fn give_feedback(
    State(st): State<AppState>,
    u: AuthUser,
    Path(lid): Path<i64>,
    Json(b): Json<FeedbackIn>,
) -> ApiResult<Value> {
    let (map_id, studio_id, reward): (i64, i64, i64) = sqlx::query_as(
        "SELECT l.map_id, m.studio_id, l.reward FROM playtest_listings l JOIN maps m ON m.id = l.map_id WHERE l.id = ? AND l.slots > 0",
    )
    .bind(lid)
    .fetch_one(&st.db)
    .await?;
    let member: Option<(i64,)> =
        sqlx::query_as("SELECT user_id FROM memberships WHERE studio_id = ? AND user_id = ?")
            .bind(studio_id)
            .bind(u.id)
            .fetch_optional(&st.db)
            .await?;
    if member.is_some() {
        return Err(bad(
            "Vous ne pouvez pas tester une map de votre propre studio.",
        ));
    }
    if !(0..=180).contains(&b.left_minute) || !(1..=5).contains(&b.score) {
        return Err(bad("Valeurs hors limites."));
    }
    check_len("Raison", &b.reason, 1, 200)?;
    let mut tx = st.db.begin().await?;
    let ins = sqlx::query("INSERT OR IGNORE INTO playtest_feedback (listing_id, tester_id, understood, left_minute, reason, comeback, score) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(lid).bind(u.id).bind(&b.understood).bind(b.left_minute).bind(&b.reason).bind(b.comeback.unwrap_or_default().chars().take(1000).collect::<String>()).bind(b.score)
        .execute(&mut *tx).await?;
    if ins.rows_affected() == 0 {
        return Err(AppError::Conflict("Vous avez déjà testé cette map.".into()));
    }
    sqlx::query("UPDATE playtest_listings SET slots = slots - 1 WHERE id = ?")
        .bind(lid)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE users SET credits = credits + ? WHERE id = ?")
        .bind(reward)
        .bind(u.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    log_activity(
        &st,
        map_id,
        None,
        "playtest",
        "Nouveau retour de playtest",
        &format!("Décrochage à {} min : {}", b.left_minute, b.reason),
    )
    .await?;
    Ok(Json(json!({ "ok": true, "earned": reward })))
}

/// « Pourquoi ils partent » : départs par minute de jeu et raisons citées.
pub async fn churn(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    let rows: Vec<(i64, String)> = sqlx::query_as("SELECT f.left_minute, f.reason FROM playtest_feedback f JOIN playtest_listings l ON l.id = f.listing_id WHERE l.map_id = ?").bind(mid).fetch_all(&st.db).await?;
    let mut per = vec![0i64; 16];
    let mut reasons: std::collections::BTreeMap<String, i64> = Default::default();
    for (m, r) in &rows {
        per[(*m).clamp(0, 15) as usize] += 1;
        *reasons.entry(r.clone()).or_default() += 1;
    }
    let mut rs: Vec<(String, i64)> = reasons.into_iter().collect();
    rs.sort_by(|a, b| b.1.cmp(&a.1));
    Ok(Json(
        json!({ "testers": rows.len(), "per_minute": per, "reasons": rs.into_iter().map(|(r, n)| json!({"reason": r, "count": n})).collect::<Vec<_>>() }),
    ))
}

/// Tenue des joueurs (#992) : l'île remplace-t-elle la tenue équipée des joueurs (tenues personnalisées, UEFN
/// v44.00) ? Gardé dans `publish_checks` sous la clé `tenue`, hors de la liste générale : `warn` = oui,
/// `ok` = non, pas de ligne ou `todo` = pas encore répondu. Oui = plus de revenus d'engagement (voir KB/UEFN.md).
const TENUE: &str = "tenue";

fn tenue_json(status: Option<&str>) -> Value {
    json!({ "reponse": match status { Some("warn") => json!("oui"), Some("ok") => json!("non"), _ => Value::Null } })
}

pub async fn tenue(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    let s: Option<String> =
        sqlx::query_scalar("SELECT status FROM publish_checks WHERE map_id = ? AND key = ?")
            .bind(mid)
            .bind(TENUE)
            .fetch_optional(&st.db)
            .await?;
    Ok(Json(tenue_json(s.as_deref())))
}

#[derive(Deserialize)]
pub struct TenueIn {
    reponse: Option<String>,
}

pub async fn set_tenue(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Json(b): Json<TenueIn>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?.require(Role::Freelance)?;
    let status = match b.reponse.as_deref() {
        Some("oui") => "warn",
        Some("non") => "ok",
        None => "todo",
        _ => return Err(bad("Réponse inconnue : oui ou non.")),
    };
    sqlx::query("INSERT INTO publish_checks (map_id, key, status) VALUES (?, ?, ?) ON CONFLICT(map_id, key) DO UPDATE SET status = excluded.status")
        .bind(mid).bind(TENUE).bind(status).execute(&st.db).await?;
    Ok(Json(tenue_json(Some(status))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UEFN v44.00 (#1001) : caméras Scene Graph, modificateurs de caméra et santé/dégâts sont publiables. Aucune
    /// vérification de « Lancer et suivre » ne doit les signaler comme expérimentales ou non publiables.
    #[tokio::test]
    async fn verifications_sans_fonction_experimentale() {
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
        crate::studio::seed_map_defaults(&st, mid).await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM publish_checks WHERE map_id = ?")
            .bind(mid)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(n as usize, DEFAULT_CHECKS.len());
        for (k, titre, regle) in DEFAULT_CHECKS {
            let t = format!("{k} {titre} {regle}").to_lowercase();
            for mot in [
                "expériment",
                "experimental",
                "caméra",
                "camera",
                "santé",
                "dégâts",
                "health",
                "damage",
                "scene graph",
            ] {
                assert!(!t.contains(mot), "vérification {k} : « {mot} »");
            }
        }
    }

    #[tokio::test]
    async fn tenue_gardee_par_map() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mut maps = vec![];
        for n in ["A", "B"] {
            let id: i64 =
                sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, ?) RETURNING id")
                    .bind(sid)
                    .bind(n)
                    .fetch_one(&st.db)
                    .await
                    .unwrap();
            maps.push(id);
        }
        let mut us = vec![];
        for (e, role) in [("moi@a.fr", "member"), ("vue@a.fr", "viewer")] {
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
        let lire = |m: i64| tenue(State(st.clone()), us[0].clone(), Path(m));
        let ecrire = |u: &AuthUser, m: i64, r: Option<&str>| {
            set_tenue(
                State(st.clone()),
                u.clone(),
                Path(m),
                Json(TenueIn {
                    reponse: r.map(String::from),
                }),
            )
        };
        // Pas encore répondu.
        assert!(lire(maps[0]).await.unwrap().0["reponse"].is_null());
        // Oui sur A : gardé pour A seulement.
        ecrire(&us[0], maps[0], Some("oui")).await.unwrap();
        assert_eq!(lire(maps[0]).await.unwrap().0["reponse"], "oui");
        assert!(lire(maps[1]).await.unwrap().0["reponse"].is_null());
        // Non, puis effacer.
        ecrire(&us[0], maps[0], Some("non")).await.unwrap();
        assert_eq!(lire(maps[0]).await.unwrap().0["reponse"], "non");
        ecrire(&us[0], maps[0], None).await.unwrap();
        assert!(lire(maps[0]).await.unwrap().0["reponse"].is_null());
        // Réponse inconnue et lecteur seul : refusés.
        assert!(ecrire(&us[0], maps[0], Some("peut-être")).await.is_err());
        assert!(ecrire(&us[1], maps[0], Some("oui")).await.is_err());
        // La liste générale de vérification ne montre pas ce point.
        let l = checks(State(st.clone()), us[0].clone(), Path(maps[0]))
            .await
            .unwrap()
            .0;
        assert!(!l.as_array().unwrap().iter().any(|c| c["key"] == TENUE));
    }
}
