//! Envoi des changements de Forge au VPS (#1270, `KB/ARCHI-FORGE-LOCAL.md` §5), côté base locale de Forge.
//!
//! - [`a_envoyer`] prépare, pour une map, les changements faits dans Forge depuis le dernier envoi, au format de
//!   `POST /api/sync/maps/{mid}` (#1214) : la ligne entière pour une insertion ; pour une modification, seulement
//!   les champs qui diffèrent de la dernière version convenue avec le VPS (`sync_base`), avec leur valeur d'avant et
//!   la version de départ ; une suppression.
//! - [`apres_envoi`] applique la réponse du VPS : version finale (et numéro de tâche final), nouvelle base, et
//!   conflits notés dans `sync_conflits` sans écraser la valeur de Forge. Un champ en conflit n'est plus envoyé tant
//!   que le conflit attend : sinon il écraserait la valeur de l'équipe au tour suivant.
//!
//! Rien de ce que ces fonctions écrivent ne repart dans `sync_log` (`sync_pause`).
use crate::{
    error::AppError,
    sync_api::{colonnes, ligne, synchronisee},
};
use serde_json::{json, Map, Value};
use sqlx::{SqliteConnection, SqlitePool};
use std::collections::HashMap;

/// Changements préparés par appel (comme la limite de `POST /api/sync/maps`).
pub const LOT: i64 = 500;

async fn base(
    c: &mut SqliteConnection,
    t: &str,
    uid: &str,
) -> Result<Option<(i64, Map<String, Value>)>, AppError> {
    let r: Option<(i64, String)> =
        sqlx::query_as("SELECT version, ligne FROM sync_base WHERE tbl = ? AND uid = ?")
            .bind(t)
            .bind(uid)
            .fetch_optional(&mut *c)
            .await?;
    Ok(r.and_then(|(v, l)| match serde_json::from_str(&l) {
        Ok(Value::Object(m)) => Some((v, m)),
        _ => None,
    }))
}

/// Champs d'une ligne en conflit qui attend (`*` : toute la ligne).
async fn en_conflit(c: &mut SqliteConnection, t: &str, uid: &str) -> Result<Vec<String>, AppError> {
    Ok(
        sqlx::query_scalar("SELECT champ FROM sync_conflits WHERE tbl = ? AND uid = ?")
            .bind(t)
            .bind(uid)
            .fetch_all(&mut *c)
            .await?,
    )
}

/// Changements de la map `mid` faits dans cette base depuis le dernier envoi, et le `seq` jusqu'où ils vont. Chaque
/// changement porte son `seq` (ignoré par le VPS) pour [`apres_envoi`].
pub async fn a_envoyer(db: &SqlitePool, mid: i64) -> Result<(Vec<Value>, i64), AppError> {
    let mut c = db.acquire().await?;
    let depuis: i64 = sqlx::query_scalar("SELECT seq FROM sync_envoi WHERE map_id = ?")
        .bind(mid)
        .fetch_optional(&mut *c)
        .await?
        .unwrap_or(0);
    let log: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT seq, tbl, uid, op FROM sync_log WHERE map_id = ? AND seq > ? ORDER BY seq LIMIT ?",
    )
    .bind(mid)
    .bind(depuis)
    .bind(LOT)
    .fetch_all(&mut *c)
    .await?;
    let jusqua = log.last().map(|l| l.0).unwrap_or(depuis);
    // La dernière opération de chaque ligne suffit : c'est son état actuel qui est envoyé.
    let mut derniere: HashMap<(String, String), usize> = HashMap::new();
    for (i, l) in log.iter().enumerate() {
        derniere.insert((l.1.clone(), l.2.clone()), i);
    }
    let mut out = Vec::new();
    for (i, (seq, t, uid, op)) in log.iter().enumerate() {
        let Some(t) = synchronisee(t) else { continue };
        if derniere[&(t.to_string(), uid.clone())] != i {
            continue;
        }
        let conflits = en_conflit(&mut c, t, uid).await?;
        if conflits.iter().any(|x| x == "*") {
            continue;
        }
        let b = base(&mut c, t, uid).await?;
        let cols = colonnes(&mut c, t).await?;
        let actuelle = if op == "delete" {
            None
        } else {
            ligne(&mut c, t, &cols, uid).await?
        };
        match (actuelle, b) {
            // Créée puis supprimée dans Forge sans avoir été envoyée : rien à dire au VPS.
            (None, None) => {}
            (None, Some((v, _))) => out
                .push(json!({ "seq": seq, "table": t, "uid": uid, "op": "delete",
                                                     "version_de_base": v })),
            (Some(l), None) => out
                .push(json!({ "seq": seq, "table": t, "uid": uid, "op": "insert",
                                                "champs": l })),
            (Some(l), Some((v, b))) => {
                let mut champs = Map::new();
                let mut avant = Map::new();
                for (k, x) in &l {
                    let y = b.get(k).cloned().unwrap_or(Value::Null);
                    if *x != y && !conflits.contains(k) {
                        champs.insert(k.clone(), x.clone());
                        avant.insert(k.clone(), y);
                    }
                }
                if !champs.is_empty() {
                    out.push(json!({ "seq": seq, "table": t, "uid": uid, "op": "update",
                                     "version_de_base": v, "champs": champs, "avant": avant }));
                }
            }
        }
    }
    Ok((out, jusqua))
}

/// Applique dans cette base la réponse de `POST /api/sync/maps/{mid}` aux `envoyes` (même ordre), puis avance le
/// curseur d'envoi jusqu'à `jusqua`. Un changement refusé (« erreur ») sera renvoyé : le curseur s'arrête juste avant
/// lui. Rend le nombre de conflits notés.
pub async fn apres_envoi(
    db: &SqlitePool,
    mid: i64,
    envoyes: &[Value],
    reponse: &Value,
    jusqua: i64,
) -> Result<usize, AppError> {
    let resultats = reponse["resultats"].as_array().cloned().unwrap_or_default();
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE sync_pause SET pause = 1")
        .execute(&mut *tx)
        .await?;
    let mut curseur = jusqua;
    let mut conflits = 0;
    for (ch, r) in envoyes.iter().zip(resultats.iter()) {
        let Some(t) = synchronisee(ch["table"].as_str().unwrap_or("")) else {
            continue;
        };
        let uid = ch["uid"].as_str().unwrap_or("");
        let op = ch["op"].as_str().unwrap_or("");
        match r["statut"].as_str().unwrap_or("") {
            "erreur" => {
                curseur = curseur.min(ch["seq"].as_i64().unwrap_or(0) - 1);
                continue;
            }
            "conflit" => {
                conflits += noter_conflits(&mut tx, mid, t, uid, ch, r).await?;
            }
            _ => {}
        }
        if op == "delete" || r["supprimee"] == true {
            sqlx::query("DELETE FROM sync_base WHERE tbl = ? AND uid = ?")
                .bind(t)
                .bind(uid)
                .execute(&mut *tx)
                .await?;
            continue;
        }
        let Some(version) = r["version"].as_i64() else {
            continue;
        };
        // Numéro de tâche remplacé par le VPS (déjà pris là-bas).
        if t == "tasks" {
            if let Some(n) = r["number"].as_i64() {
                sqlx::query("UPDATE tasks SET number = ? WHERE sync_uid = ? AND number <> ?")
                    .bind(n)
                    .bind(uid)
                    .bind(n)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        sqlx::query(sql!("UPDATE {t} SET sync_version = ? WHERE sync_uid = ?"))
            .bind(version)
            .bind(uid)
            .execute(&mut *tx)
            .await?;
        // Nouvelle base : la ligne telle que Forge l'a, sauf les champs en conflit, qui gardent la valeur de l'équipe.
        let cols = colonnes(&mut tx, t).await?;
        if let Some(mut l) = ligne(&mut tx, t, &cols, uid).await? {
            for x in r["conflits"].as_array().into_iter().flatten() {
                if let Some(k) = x["champ"].as_str() {
                    l.insert(k.to_string(), x["equipe"].clone());
                }
            }
            sqlx::query(
                "INSERT OR REPLACE INTO sync_base (tbl, uid, version, ligne) VALUES (?, ?, ?, ?)",
            )
            .bind(t)
            .bind(uid)
            .bind(version)
            .bind(Value::Object(l).to_string())
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query(
        "INSERT INTO sync_envoi (map_id, seq) VALUES (?, ?) ON CONFLICT(map_id) DO UPDATE SET seq = excluded.seq",
    )
    .bind(mid)
    .bind(curseur)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE sync_pause SET pause = 0")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(conflits)
}

/// Note les conflits d'un résultat ; rend leur nombre.
async fn noter_conflits(
    c: &mut SqliteConnection,
    mid: i64,
    t: &str,
    uid: &str,
    ch: &Value,
    r: &Value,
) -> Result<usize, AppError> {
    let mut lignes: Vec<(String, Value, Value)> = r["conflits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            Some((
                x["champ"].as_str()?.to_string(),
                x["mienne"].clone(),
                x["equipe"].clone(),
            ))
        })
        .collect();
    // Toute la ligne : supprimée d'un côté, modifiée de l'autre.
    if r["supprimee"] == true {
        lignes = vec![("*".into(), ch["champs"].clone(), Value::Null)];
    } else if r["supprimee_par_moi"] == true {
        lignes = vec![("*".into(), Value::Null, r["equipe"].clone())];
    }
    for (champ, mienne, equipe) in &lignes {
        sqlx::query("INSERT OR REPLACE INTO sync_conflits (map_id, tbl, uid, champ, mienne, equipe) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(mid)
            .bind(t)
            .bind(uid)
            .bind(champ)
            .bind(mienne.to_string())
            .bind(equipe.to_string())
            .execute(&mut *c)
            .await?;
    }
    Ok(lignes.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        auth::AuthUser,
        sync_api::{appliquer_recus, catalogues, ecrire_catalogues, envoyer, tirer, Appelant},
        AppState,
    };
    use axum::{
        extract::{Path, Query, State},
        Json,
    };

    /// Un VPS avec une map, un compte et deux tâches, et une base Forge qui en a la copie.
    async fn deux_bases() -> (AppState, AppState, AuthUser, i64) {
        let vps = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&vps.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&vps.db)
                .await
                .unwrap();
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO users (email, name, password_hash) VALUES ('a@pop.fr', 'A', 'x') RETURNING id",
        )
        .fetch_one(&vps.db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'owner')")
            .bind(sid)
            .bind(id)
            .execute(&vps.db)
            .await
            .unwrap();
        for (n, t) in [(1, "Spawns"), (2, "Boutons")] {
            sqlx::query(
                "INSERT INTO tasks (map_id, number, title, description) VALUES (?, ?, ?, 'd0')",
            )
            .bind(mid)
            .bind(n)
            .bind(t)
            .execute(&vps.db)
            .await
            .unwrap();
        }
        let u = AuthUser {
            id,
            email: "a@pop.fr".into(),
            name: "A".into(),
            sid: String::new(),
        };
        let forge = crate::test_state().await;
        tirer_dans(&vps, &forge, &u, mid).await;
        (vps, forge, u, mid)
    }

    async fn tirer_dans(vps: &AppState, forge: &AppState, u: &AuthUser, mid: i64) {
        let Json(cat) = catalogues(
            State(vps.clone()),
            Appelant::session(u.clone()),
            Query(serde_json::from_value(json!({})).unwrap()),
        )
        .await
        .unwrap();
        ecrire_catalogues(&forge.db, &cat["donnees"]).await.unwrap();
        let Json(r) = tirer(
            State(vps.clone()),
            Appelant::session(u.clone()),
            Path(mid),
            Query(serde_json::from_value(json!({ "depuis": 0 })).unwrap()),
        )
        .await
        .unwrap();
        appliquer_recus(&forge.db, r["changements"].as_array().unwrap())
            .await
            .unwrap();
    }

    /// Un tour d'envoi complet : préparer, envoyer au VPS, appliquer la réponse. Rend les changements envoyés.
    async fn pousser(vps: &AppState, forge: &AppState, u: &AuthUser, mid: i64) -> Vec<Value> {
        let (ch, jusqua) = a_envoyer(&forge.db, mid).await.unwrap();
        let Json(rep) = envoyer(
            State(vps.clone()),
            Appelant::session(u.clone()),
            Path(mid),
            Json(serde_json::from_value(json!({ "changements": ch })).unwrap()),
        )
        .await
        .unwrap();
        apres_envoi(&forge.db, mid, &ch, &rep, jusqua)
            .await
            .unwrap();
        ch
    }

    async fn titre(st: &AppState, n: i64) -> String {
        sqlx::query_scalar("SELECT title FROM tasks WHERE number = ?")
            .bind(n)
            .fetch_one(&st.db)
            .await
            .unwrap()
    }

    /// Critère 1 : une tâche changée dans Forge a la même valeur des deux côtés ; plus rien à envoyer ensuite.
    #[tokio::test]
    async fn aller_retour() {
        let (vps, forge, u, mid) = deux_bases().await;
        assert!(
            a_envoyer(&forge.db, mid).await.unwrap().0.is_empty(),
            "rien après la copie"
        );
        sqlx::query("UPDATE tasks SET title = 'Spawns posés', status = 'doing' WHERE number = 1")
            .execute(&forge.db)
            .await
            .unwrap();
        let ch = pousser(&vps, &forge, &u, mid).await;
        assert_eq!(ch.len(), 1);
        assert_eq!(ch[0]["op"], "update");
        assert_eq!(
            ch[0]["champs"],
            json!({ "title": "Spawns posés", "status": "doing" })
        );
        assert_eq!(titre(&vps, 1).await, "Spawns posés");
        assert!(a_envoyer(&forge.db, mid).await.unwrap().0.is_empty());
        let v = |st: &AppState| {
            let db = st.db.clone();
            async move {
                sqlx::query_scalar::<_, i64>("SELECT sync_version FROM tasks WHERE number = 1")
                    .fetch_one(&db)
                    .await
                    .unwrap()
            }
        };
        assert_eq!(v(&vps).await, v(&forge).await);
    }

    /// Critère 2 : un champ changé dans Forge, un autre sur le VPS : les deux sont gardés.
    #[tokio::test]
    async fn fusion() {
        let (vps, forge, u, mid) = deux_bases().await;
        sqlx::query("UPDATE tasks SET description = 'd équipe' WHERE number = 1")
            .execute(&vps.db)
            .await
            .unwrap();
        sqlx::query("UPDATE tasks SET title = 'Titre Forge' WHERE number = 1")
            .execute(&forge.db)
            .await
            .unwrap();
        pousser(&vps, &forge, &u, mid).await;
        let (t, d): (String, String) =
            sqlx::query_as("SELECT title, description FROM tasks WHERE number = 1")
                .fetch_one(&vps.db)
                .await
                .unwrap();
        assert_eq!((t.as_str(), d.as_str()), ("Titre Forge", "d équipe"));
    }

    /// Critère 3 : le même champ changé des deux côtés : conflit noté, valeur du VPS gardée, champ plus envoyé.
    #[tokio::test]
    async fn conflit_note() {
        let (vps, forge, u, mid) = deux_bases().await;
        sqlx::query("UPDATE tasks SET title = 'Titre équipe' WHERE number = 2")
            .execute(&vps.db)
            .await
            .unwrap();
        sqlx::query("UPDATE tasks SET title = 'Titre Forge' WHERE number = 2")
            .execute(&forge.db)
            .await
            .unwrap();
        pousser(&vps, &forge, &u, mid).await;
        assert_eq!(titre(&vps, 2).await, "Titre équipe");
        assert_eq!(titre(&forge, 2).await, "Titre Forge");
        let c: (String, String, String) =
            sqlx::query_as("SELECT champ, mienne, equipe FROM sync_conflits")
                .fetch_one(&forge.db)
                .await
                .unwrap();
        assert_eq!(
            c,
            (
                "title".into(),
                "\"Titre Forge\"".into(),
                "\"Titre équipe\"".into()
            )
        );
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sync_log")
            .fetch_one(&forge.db)
            .await
            .unwrap();
        assert!(n > 0);
        // Tour suivant : le champ en conflit ne repart pas (il écraserait la valeur de l'équipe).
        sqlx::query("UPDATE tasks SET status = 'doing' WHERE number = 2")
            .execute(&forge.db)
            .await
            .unwrap();
        let ch = pousser(&vps, &forge, &u, mid).await;
        assert_eq!(ch[0]["champs"], json!({ "status": "doing" }));
        assert_eq!(titre(&vps, 2).await, "Titre équipe");
    }

    /// Critère 4 : une tâche créée dans Forge avec un numéro déjà pris sur le VPS reçoit le numéro final.
    #[tokio::test]
    async fn numero_final() {
        let (vps, forge, u, mid) = deux_bases().await;
        sqlx::query("INSERT INTO tasks (map_id, number, title) VALUES (?, 3, 'Créée sur le site')")
            .bind(mid)
            .execute(&vps.db)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO tasks (map_id, number, title) VALUES (?, 3, 'Créée par un agent')",
        )
        .bind(mid)
        .execute(&forge.db)
        .await
        .unwrap();
        pousser(&vps, &forge, &u, mid).await;
        let n: i64 =
            sqlx::query_scalar("SELECT number FROM tasks WHERE title = 'Créée par un agent'")
                .fetch_one(&forge.db)
                .await
                .unwrap();
        assert_eq!(n, 4);
        assert_eq!(titre(&vps, 4).await, "Créée par un agent");
        // La correction du numéro ne repart pas vers le VPS.
        assert!(a_envoyer(&forge.db, mid).await.unwrap().0.is_empty());
    }
}
