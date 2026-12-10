//! API de synchronisation entre POP Forge et le VPS (#1214, `KB/ARCHI-FORGE-LOCAL.md` §5.2).
//!
//! - `GET /api/sync/maps/{mid}?depuis=<seq>` : lignes changées depuis le curseur, par lots de [`LOT`].
//! - `POST /api/sync/maps/{mid}` : changements faits dans Forge. Chaque changement donne la version sur laquelle il
//!   a été fait et, pour une modification, l'ancienne valeur de chaque champ changé (`avant`) : un champ que le VPS
//!   n'a pas changé entre-temps est appliqué (fusion) ; un champ changé des deux côtés est un conflit, renvoyé avec
//!   les deux valeurs et non appliqué. Une suppression qui croise une modification est aussi un conflit.
//! - `GET /api/sync/catalogues?empreinte=…` : équipe et catalogues, en lecture seule.
//!
//! Les id entiers sont propres à chaque base : une colonne qui désigne une ligne d'une table synchronisée (clé
//! étrangère, ou `comments.target` « task:12 ») voyage sous la forme du `sync_uid` de cette ligne. Les maps, comptes,
//! agents et studios gardent les id du VPS (Forge les recopie tels quels).
use crate::{
    access::{map_ctx, MapCtx, Role},
    auth::AuthUser,
    error::{bad, ApiResult, AppError},
    sync::TABLES,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, SqliteConnection};
use std::collections::HashMap;

/// Nombre de changements rendus par appel.
pub const LOT: i64 = 500;

/// Tables écrites sur le PC de l'auteur seulement : ajout ou remplacement, jamais de conflit.
const TABLES_PC: &[&str] = &[
    "uefn_actions",
    "verse_files",
    "verse_versions",
    "island_captures",
    "studio3d_modeles",
];

/// `comments.target` : type de la cible → table synchronisée.
const CIBLES: &[(&str, &str)] = &[("task", "tasks"), ("page", "pages"), ("board", "boards")];

fn synchronisee(t: &str) -> Option<&'static str> {
    TABLES.iter().map(|(n, _)| *n).find(|n| *n == t)
}

/// Colonnes d'une table, et pour chacune la table synchronisée qu'elle désigne (clé étrangère).
struct Colonnes {
    noms: Vec<String>,
    refs: HashMap<String, &'static str>,
}

async fn colonnes(c: &mut SqliteConnection, t: &str) -> Result<Colonnes, AppError> {
    let noms: Vec<String> = sqlx::query_scalar(sql!("SELECT name FROM pragma_table_info('{t}')"))
        .fetch_all(&mut *c)
        .await?;
    let fks: Vec<(String, String)> = sqlx::query_as(sql!(
        "SELECT \"from\", \"table\" FROM pragma_foreign_key_list('{t}')"
    ))
    .fetch_all(&mut *c)
    .await?;
    let refs = fks
        .into_iter()
        .filter_map(|(col, p)| synchronisee(&p).map(|p| (col, p)))
        .collect();
    Ok(Colonnes { noms, refs })
}

/// Colonnes qui ne voyagent pas : l'id entier propre à chaque base, et celles que tiennent les triggers.
fn interne(c: &str) -> bool {
    matches!(c, "id" | "sync_uid" | "sync_version" | "sync_at")
}

/// La ligne `uid` de `t` en JSON, clés étrangères en sync_uid ; None si elle n'existe pas.
async fn ligne(
    c: &mut SqliteConnection,
    t: &str,
    cols: &Colonnes,
    uid: &str,
) -> Result<Option<Map<String, Value>>, AppError> {
    let paires: Vec<String> = cols
        .noms
        .iter()
        .filter(|n| !interne(n))
        .map(|n| match cols.refs.get(n) {
            Some(p) => format!("'{n}', (SELECT sync_uid FROM {p} WHERE id = x.{n})"),
            None => format!("'{n}', x.{n}"),
        })
        .collect();
    let j: Option<String> = sqlx::query_scalar(sql!(
        "SELECT json_object({}) FROM {t} x WHERE x.sync_uid = ?",
        paires.join(", ")
    ))
    .bind(uid)
    .fetch_optional(&mut *c)
    .await?;
    let Some(Value::Object(mut m)) = j.and_then(|j| serde_json::from_str(&j).ok()) else {
        return Ok(None);
    };
    if t == "comments" {
        if let Some(Value::String(cible)) = m.get("target").cloned() {
            m.insert(
                "target".into(),
                Value::String(cible_vers_uid(c, &cible).await?),
            );
        }
    }
    Ok(Some(m))
}

/// « task:12 » → « task@<sync_uid> » (et l'inverse) ; les autres cibles restent telles quelles.
async fn cible_vers_uid(c: &mut SqliteConnection, cible: &str) -> Result<String, AppError> {
    for (k, t) in CIBLES {
        if let Some(id) = cible.strip_prefix(&format!("{k}:")) {
            let uid: Option<String> =
                sqlx::query_scalar(sql!("SELECT sync_uid FROM {t} WHERE id = ?"))
                    .bind(id.parse::<i64>().unwrap_or(-1))
                    .fetch_optional(&mut *c)
                    .await?;
            return Ok(uid
                .map(|u| format!("{k}@{u}"))
                .unwrap_or_else(|| cible.into()));
        }
    }
    Ok(cible.into())
}

async fn cible_vers_id(c: &mut SqliteConnection, cible: &str) -> Result<String, AppError> {
    for (k, t) in CIBLES {
        if let Some(uid) = cible.strip_prefix(&format!("{k}@")) {
            let id: Option<i64> = sqlx::query_scalar(sql!("SELECT id FROM {t} WHERE sync_uid = ?"))
                .bind(uid)
                .fetch_optional(&mut *c)
                .await?;
            return id
                .map(|i| format!("{k}:{i}"))
                .ok_or_else(|| bad("Cible du commentaire inconnue."));
        }
    }
    Ok(cible.into())
}

#[derive(Deserialize)]
pub struct Depuis {
    #[serde(default)]
    depuis: i64,
}

/// Changements de la map depuis le curseur : la dernière opération de chaque ligne, avec la ligne actuelle.
pub async fn tirer(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Query(q): Query<Depuis>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    let mut c = st.db.acquire().await?;
    let log: Vec<(i64, String, String, String, i64)> = sqlx::query_as(
        "SELECT seq, tbl, uid, op, version FROM sync_log WHERE map_id = ? AND seq > ? ORDER BY seq LIMIT ?",
    )
    .bind(mid)
    .bind(q.depuis)
    .bind(LOT)
    .fetch_all(&mut *c)
    .await?;
    let curseur = log.last().map(|l| l.0).unwrap_or(q.depuis);
    let fin = (log.len() as i64) < LOT;
    // Une ligne changée plusieurs fois dans le lot n'est rendue qu'une fois, à sa dernière opération.
    let mut derniere: HashMap<(String, String), usize> = HashMap::new();
    for (i, l) in log.iter().enumerate() {
        derniere.insert((l.1.clone(), l.2.clone()), i);
    }
    let mut cols: HashMap<String, Colonnes> = HashMap::new();
    let mut changements = Vec::new();
    for (i, (seq, t, uid, op, version)) in log.iter().enumerate() {
        if derniere[&(t.clone(), uid.clone())] != i || synchronisee(t).is_none() {
            continue;
        }
        if op == "delete" {
            changements
                .push(json!({ "seq": seq, "table": t, "uid": uid, "op": op, "version": version }));
            continue;
        }
        if !cols.contains_key(t) {
            cols.insert(t.clone(), colonnes(&mut c, t).await?);
        }
        // Ligne supprimée depuis : sa suppression arrive dans un lot suivant.
        if let Some(l) = ligne(&mut c, t, &cols[t], uid).await? {
            changements.push(json!({ "seq": seq, "table": t, "uid": uid, "op": op, "version": version, "ligne": l }));
        }
    }
    Ok(Json(
        json!({ "changements": changements, "curseur": curseur, "fin": fin }),
    ))
}

#[derive(Deserialize)]
pub struct Changement {
    table: String,
    uid: String,
    op: String,
    #[serde(default)]
    version_de_base: i64,
    #[serde(default)]
    champs: Map<String, Value>,
    #[serde(default)]
    avant: Map<String, Value>,
}

#[derive(Deserialize)]
pub struct Envoi {
    changements: Vec<Changement>,
}

/// Valeur reçue → valeur à écrire : une clé étrangère arrive en sync_uid et repart en id de cette base.
async fn valeur(
    c: &mut SqliteConnection,
    t: &str,
    cols: &Colonnes,
    col: &str,
    v: &Value,
) -> Result<Value, AppError> {
    if let (Some(p), Value::String(uid)) = (cols.refs.get(col), v) {
        let id: Option<i64> = sqlx::query_scalar(sql!("SELECT id FROM {p} WHERE sync_uid = ?"))
            .bind(uid)
            .fetch_optional(&mut *c)
            .await?;
        return id
            .map(Value::from)
            .ok_or_else(|| bad(&format!("{t}.{col} : ligne {uid} inconnue.")));
    }
    if t == "comments" && col == "target" {
        if let Value::String(s) = v {
            return Ok(Value::String(cible_vers_id(c, s).await?));
        }
    }
    Ok(v.clone())
}

fn lier<'q>(
    q: sqlx::query::Query<'q, Sqlite, sqlx::sqlite::SqliteArguments>,
    v: Value,
) -> sqlx::query::Query<'q, Sqlite, sqlx::sqlite::SqliteArguments> {
    match v {
        Value::Null => q.bind(None::<String>),
        Value::Bool(b) => q.bind(b as i64),
        Value::Number(n) if n.is_i64() => q.bind(n.as_i64()),
        Value::Number(n) => q.bind(n.as_f64()),
        Value::String(s) => q.bind(s),
        autre => q.bind(autre.to_string()),
    }
}

/// Écrit `champs` dans la ligne `uid` (UPDATE), après traduction des clés étrangères.
async fn ecrire(
    c: &mut SqliteConnection,
    t: &str,
    cols: &Colonnes,
    uid: &str,
    champs: &[(String, Value)],
) -> Result<(), AppError> {
    if champs.is_empty() {
        return Ok(());
    }
    let mut vals = Vec::new();
    for (k, v) in champs {
        vals.push(valeur(c, t, cols, k, v).await?);
    }
    let set: Vec<String> = champs.iter().map(|(k, _)| format!("{k} = ?")).collect();
    let s = sql!("UPDATE {t} SET {} WHERE sync_uid = ?", set.join(", "));
    let mut q = sqlx::query(s);
    for v in vals {
        q = lier(q, v);
    }
    q.bind(uid).execute(&mut *c).await?;
    Ok(())
}

/// Vérifie qu'une colonne reçue existe et peut être écrite.
fn colonne_permise(cols: &Colonnes, k: &str) -> Result<(), AppError> {
    if interne(k) || !cols.noms.iter().any(|n| n == k) {
        return Err(bad(&format!("Colonne « {k} » refusée.")));
    }
    Ok(())
}

async fn version(c: &mut SqliteConnection, t: &str, uid: &str) -> Result<Option<i64>, AppError> {
    Ok(
        sqlx::query_scalar(sql!("SELECT sync_version FROM {t} WHERE sync_uid = ?"))
            .bind(uid)
            .fetch_optional(&mut *c)
            .await?,
    )
}

/// Colonnes qui nomment l'auteur d'une ligne : toujours le compte qui envoie, jamais un autre membre.
const AUTEURS: &[&str] = &[
    "user_id",
    "created_by",
    "updated_by",
    "validated_by",
    "author_id",
];

/// Champs reçus, contrôlés : colonnes permises, auteur = le compte qui envoie, agent = un agent de ce compte.
async fn controles(
    c: &mut SqliteConnection,
    cols: &Colonnes,
    compte: i64,
    champs: &Map<String, Value>,
) -> Result<Map<String, Value>, AppError> {
    let mut m = Map::new();
    for (k, v) in champs {
        colonne_permise(cols, k)?;
        let v = if AUTEURS.contains(&k.as_str()) && !v.is_null() {
            Value::from(compte)
        } else {
            v.clone()
        };
        if k == "agent_id" && !v.is_null() {
            let a: Option<i64> =
                sqlx::query_scalar("SELECT id FROM api_tokens WHERE id = ? AND user_id = ?")
                    .bind(v.as_i64())
                    .bind(compte)
                    .fetch_optional(&mut *c)
                    .await?;
            if a.is_none() {
                return Err(bad("Agent inconnu pour ce compte."));
            }
        }
        m.insert(k.clone(), v);
    }
    Ok(m)
}

/// Une ligne du journal du PC (uefn_actions…) ne se change que par son auteur.
async fn auteur_du_pc(
    c: &mut SqliteConnection,
    t: &str,
    cols: &Colonnes,
    uid: &str,
    compte: i64,
) -> Result<(), AppError> {
    if !TABLES_PC.contains(&t) || !cols.noms.iter().any(|n| n == "user_id") {
        return Ok(());
    }
    let auteur: Option<Option<i64>> =
        sqlx::query_scalar(sql!("SELECT user_id FROM {t} WHERE sync_uid = ?"))
            .bind(uid)
            .fetch_optional(&mut *c)
            .await?;
    match auteur {
        Some(Some(a)) if a != compte => Err(bad("Ligne écrite par un autre membre.")),
        _ => Ok(()),
    }
}

/// Map d'une ligne, par l'expression de [`TABLES`].
async fn map_de(c: &mut SqliteConnection, t: &str, uid: &str) -> Result<Option<i64>, AppError> {
    let expr = TABLES
        .iter()
        .find(|(n, _)| *n == t)
        .map(|(_, e)| *e)
        .unwrap_or("NULL");
    Ok(sqlx::query_scalar(sql!(
        "SELECT {} FROM {t} WHERE sync_uid = ?",
        expr.replace("{r}.", "")
    ))
    .bind(uid)
    .fetch_optional(&mut *c)
    .await?
    .flatten())
}

/// Applique un changement ; rend son résultat (appliqué, conflit) ou une erreur propre à ce changement.
async fn appliquer(
    c: &mut SqliteConnection,
    ctx: &MapCtx,
    ch: &Changement,
) -> Result<Value, AppError> {
    let mid = ctx.map_id;
    let compte = ctx.user.id;
    let t = synchronisee(&ch.table).ok_or_else(|| bad("Table non synchronisée."))?;
    let cols = colonnes(c, t).await?;
    let champs = controles(c, &cols, compte, &ch.champs).await?;
    let pc = TABLES_PC.contains(&t);
    let actuelle = version(c, t, &ch.uid).await?;
    if actuelle.is_some() {
        if map_de(c, t, &ch.uid).await? != Some(mid) {
            return Err(AppError::Forbidden);
        }
        auteur_du_pc(c, t, &cols, &ch.uid, compte).await?;
    }
    let mut res = json!({ "uid": ch.uid, "statut": "applique" });
    match (ch.op.as_str(), actuelle) {
        // Déjà reçue (nouvel essai après une coupure) : rien à refaire.
        ("insert", Some(v)) => res["version"] = v.into(),
        ("insert", None) => {
            let mut noms = vec!["sync_uid".to_string()];
            let mut vals = vec![Value::String(ch.uid.clone())];
            for (k, v) in &champs {
                if k == "map_id" || AUTEURS.contains(&k.as_str()) {
                    continue;
                }
                noms.push(k.clone());
                vals.push(valeur(c, t, &cols, k, v).await?);
            }
            for a in AUTEURS {
                if cols.noms.iter().any(|n| n == a) && champs.contains_key(*a) {
                    noms.push(a.to_string());
                    vals.push(compte.into());
                }
            }
            if cols.noms.iter().any(|n| n == "map_id") {
                noms.push("map_id".into());
                vals.push(mid.into());
            }
            // Numéro de tâche déjà pris sur le VPS (tâche créée hors ligne) : le suivant libre.
            if t == "tasks" {
                if let Some(i) = noms.iter().position(|n| n == "number") {
                    let pris: Option<i64> =
                        sqlx::query_scalar("SELECT id FROM tasks WHERE map_id = ? AND number = ?")
                            .bind(mid)
                            .bind(vals[i].as_i64())
                            .fetch_optional(&mut *c)
                            .await?;
                    if pris.is_some() {
                        let n: i64 = sqlx::query_scalar(
                            "SELECT COALESCE(MAX(number), 0) + 1 FROM tasks WHERE map_id = ?",
                        )
                        .bind(mid)
                        .fetch_one(&mut *c)
                        .await?;
                        vals[i] = n.into();
                    }
                    res["number"] = vals[i].clone();
                }
            }
            let marques = vec!["?"; noms.len()].join(", ");
            let s = sql!("INSERT INTO {t} ({}) VALUES ({marques})", noms.join(", "));
            let mut q = sqlx::query(s);
            for v in vals {
                q = lier(q, v);
            }
            q.execute(&mut *c).await?;
            if map_de(c, t, &ch.uid).await? != Some(mid) {
                return Err(AppError::Forbidden);
            }
            res["version"] = version(c, t, &ch.uid).await?.into();
        }
        ("update", None) => {
            res = json!({ "uid": ch.uid, "statut": "conflit", "supprimee": true,
                          "conflits": champs.iter().map(|(k, v)| json!({ "champ": k, "mienne": v, "equipe": Value::Null })).collect::<Vec<_>>() });
        }
        ("update", Some(v)) => {
            let cur = ligne(c, t, &cols, &ch.uid).await?.unwrap_or_default();
            let mut a_ecrire = Vec::new();
            let mut conflits = Vec::new();
            for (k, mienne) in &champs {
                let equipe = cur.get(k).cloned().unwrap_or(Value::Null);
                let base = ch.avant.get(k).cloned().unwrap_or(Value::Null);
                if pc || v == ch.version_de_base || equipe == base {
                    a_ecrire.push((k.clone(), mienne.clone()));
                } else if equipe != *mienne {
                    conflits.push(json!({ "champ": k, "mienne": mienne, "equipe": equipe }));
                }
            }
            ecrire(c, t, &cols, &ch.uid, &a_ecrire).await?;
            // Une clé étrangère changée ne doit pas faire passer la ligne dans une autre map.
            if map_de(c, t, &ch.uid).await? != Some(mid) {
                return Err(AppError::Forbidden);
            }
            if !conflits.is_empty() {
                res["statut"] = "conflit".into();
                res["conflits"] = conflits.into();
            }
            res["version"] = version(c, t, &ch.uid).await?.into();
        }
        ("delete", None) => {}
        ("delete", Some(v)) => {
            // Comme la route de suppression d'une tâche (tasks::delete) : admin du studio.
            if t == "tasks" {
                ctx.require(Role::Admin)
                    .map_err(|_| bad("Supprimer une tâche demande le rôle admin du studio."))?;
            }
            if pc || v == ch.version_de_base {
                sqlx::query(sql!("DELETE FROM {t} WHERE sync_uid = ?"))
                    .bind(&ch.uid)
                    .execute(&mut *c)
                    .await?;
            } else {
                res = json!({ "uid": ch.uid, "statut": "conflit", "supprimee_par_moi": true,
                              "version": v, "equipe": ligne(c, t, &cols, &ch.uid).await? });
            }
        }
        _ => return Err(bad("Opération inconnue (insert, update ou delete).")),
    }
    Ok(res)
}

/// Reçoit les changements faits dans Forge, dans l'ordre. Chacun est appliqué à part : une erreur sur l'un
/// n'empêche pas les autres ; une ligne d'une autre map fait tout refuser.
pub async fn envoyer(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Json(e): Json<Envoi>,
) -> ApiResult<Value> {
    let ctx = map_ctx(&st, &u, mid).await?;
    ctx.can_edit()?;
    if e.changements.len() as i64 > LOT {
        return Err(bad(&format!("Au plus {LOT} changements par envoi.")));
    }
    let mut tx = st.db.begin().await?;
    let mut resultats = Vec::new();
    for ch in &e.changements {
        sqlx::query("SAVEPOINT changement")
            .execute(&mut *tx)
            .await?;
        match appliquer(&mut tx, &ctx, ch).await {
            Ok(r) => {
                sqlx::query("RELEASE changement").execute(&mut *tx).await?;
                resultats.push(r);
            }
            Err(AppError::Forbidden) => return Err(AppError::Forbidden),
            Err(err) => {
                sqlx::query("ROLLBACK TO changement")
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("RELEASE changement").execute(&mut *tx).await?;
                let message = match err {
                    AppError::BadRequest(m) | AppError::Conflict(m) => m,
                    autre => format!("{autre:?}"),
                };
                resultats.push(json!({ "uid": ch.uid, "statut": "erreur", "message": message }));
            }
        }
    }
    tx.commit().await?;
    Ok(Json(json!({ "resultats": resultats })))
}

#[derive(Deserialize)]
pub struct Empreinte {
    #[serde(default)]
    empreinte: String,
}

/// Toutes les lignes d'une requête en JSON (tableau), colonnes de `t` sauf celles exclues.
async fn tableau(
    c: &mut SqliteConnection,
    t: &str,
    exclues: &[&str],
    filtre: &str,
    binds: &[i64],
) -> Result<Value, AppError> {
    let noms: Vec<String> = sqlx::query_scalar(sql!("SELECT name FROM pragma_table_info('{t}')"))
        .fetch_all(&mut *c)
        .await?;
    let paires: Vec<String> = noms
        .iter()
        .filter(|n| !exclues.contains(&n.as_str()))
        .map(|n| format!("'{n}', {n}"))
        .collect();
    let s = sql!(
        "SELECT COALESCE(json_group_array(json_object({})), '[]') FROM {t} {filtre}",
        paires.join(", ")
    );
    let mut q = sqlx::query_scalar::<_, String>(s);
    for b in binds {
        q = q.bind(*b);
    }
    Ok(serde_json::from_str(&q.fetch_one(&mut *c).await?).unwrap_or(Value::Null))
}

/// Équipe (studios du compte, membres, maps) et catalogues (assets Fortnite, kits, règles et configurations des
/// studios), en lecture seule. Rien n'est renvoyé si l'empreinte donnée est déjà la bonne.
pub async fn catalogues(
    State(st): State<AppState>,
    u: AuthUser,
    Query(q): Query<Empreinte>,
) -> ApiResult<Value> {
    let mut c = st.db.acquire().await?;
    let mes = "IN (SELECT studio_id FROM memberships WHERE user_id = ?)";
    let id = [u.id];
    let mut donnees = json!({
        "studios": tableau(&mut c, "studios", &[], &format!("WHERE id {mes}"), &id).await?,
        "memberships": tableau(&mut c, "memberships", &[], &format!("WHERE studio_id {mes}"), &id).await?,
        "maps": tableau(&mut c, "maps", &[], &format!("WHERE studio_id {mes}"), &id).await?,
        "fortnite_assets": tableau(&mut c, "fortnite_assets", &[], "", &[]).await?,
        "fortnite_kit_pieces": tableau(&mut c, "fortnite_kit_pieces", &[], "", &[]).await?,
        "skills": tableau(&mut c, "skills", &[], &format!("WHERE studio_id {mes}"), &id).await?,
        "device_configs": tableau(&mut c, "device_configs", &[], &format!("WHERE studio_id {mes}"), &id).await?,
        "verse_modules": tableau(&mut c, "verse_modules", &[], &format!("WHERE studio_id {mes}"), &id).await?,
    });
    // Membres des studios du compte : nom et e-mail seulement (jamais le mot de passe ni les réglages du compte).
    let membres: String = sqlx::query_scalar(sql!(
        "SELECT COALESCE(json_group_array(json_object('id', id, 'name', name, 'email', email)), '[]') FROM users \
         WHERE id IN (SELECT user_id FROM memberships WHERE studio_id {mes})"
    ))
    .bind(u.id)
    .fetch_one(&mut *c)
    .await?;
    donnees["users"] = serde_json::from_str(&membres).unwrap_or(Value::Null);
    let empreinte = hex::encode(Sha256::digest(donnees.to_string().as_bytes()));
    if q.empreinte == empreinte {
        return Ok(Json(json!({ "inchange": true, "empreinte": empreinte })));
    }
    Ok(Json(
        json!({ "inchange": false, "empreinte": empreinte, "donnees": donnees }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn monde() -> (AppState, AuthUser, AuthUser, i64) {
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
        let mut gens = Vec::new();
        for (e, membre) in [("a@pop.fr", true), ("b@pop.fr", false)] {
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO users (email, name, password_hash) VALUES (?, ?, 'x') RETURNING id",
            )
            .bind(e)
            .bind(e)
            .fetch_one(&st.db)
            .await
            .unwrap();
            if membre {
                sqlx::query(
                    "INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'owner')",
                )
                .bind(sid)
                .bind(id)
                .execute(&st.db)
                .await
                .unwrap();
            }
            gens.push(AuthUser {
                id,
                email: e.into(),
                name: e.into(),
                sid: String::new(),
            });
        }
        let b = gens.pop().unwrap();
        (st, gens.pop().unwrap(), b, mid)
    }

    async fn tache(st: &AppState, mid: i64, n: i64) -> String {
        // RETURNING ne voit pas le sync_uid donné par le trigger (il passe après) : on le relit.
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO tasks (map_id, number, title, description) VALUES (?, ?, 'Spawns', 'd0') RETURNING id",
        )
        .bind(mid)
        .bind(n)
        .fetch_one(&st.db)
        .await
        .unwrap();
        sqlx::query_scalar("SELECT sync_uid FROM tasks WHERE id = ?")
            .bind(id)
            .fetch_one(&st.db)
            .await
            .unwrap()
    }

    async fn envoi(
        st: &AppState,
        u: &AuthUser,
        mid: i64,
        ch: Value,
    ) -> Result<Vec<Value>, AppError> {
        let Json(r) = envoyer(
            State(st.clone()),
            u.clone(),
            Path(mid),
            Json(serde_json::from_value(json!({ "changements": [ch] })).unwrap()),
        )
        .await?;
        Ok(r["resultats"].as_array().unwrap().clone())
    }

    async fn champ(st: &AppState, uid: &str, c: &str) -> String {
        sqlx::query_scalar(sql!("SELECT {c} FROM tasks WHERE sync_uid = ?"))
            .bind(uid)
            .fetch_one(&st.db)
            .await
            .unwrap()
    }

    /// Critère 1 : version égale → appliqué ; champs différents changés des deux côtés → fusion ;
    /// même champ → conflit avec les deux valeurs.
    #[tokio::test]
    async fn application_fusion_et_conflit() {
        let (st, a, _, mid) = monde().await;
        let uid = tache(&st, mid, 1).await;
        // Version égale.
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "tasks", "uid": uid, "op": "update", "version_de_base": 1,
            "champs": { "title": "Spawns posés" }, "avant": { "title": "Spawns" } }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "applique");
        assert_eq!(r[0]["version"], 2);
        // L'équipe change la description ; Forge change le titre sur la version 2 : fusion.
        sqlx::query("UPDATE tasks SET description = 'd1' WHERE sync_uid = ?")
            .bind(&uid)
            .execute(&st.db)
            .await
            .unwrap();
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "tasks", "uid": uid, "op": "update", "version_de_base": 2,
            "champs": { "title": "Spawns finis" }, "avant": { "title": "Spawns posés" } }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "applique");
        assert_eq!(champ(&st, &uid, "title").await, "Spawns finis");
        assert_eq!(champ(&st, &uid, "description").await, "d1");
        // Les deux côtés changent le titre : conflit, la version de l'équipe reste.
        sqlx::query("UPDATE tasks SET title = 'Titre équipe' WHERE sync_uid = ?")
            .bind(&uid)
            .execute(&st.db)
            .await
            .unwrap();
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "tasks", "uid": uid, "op": "update", "version_de_base": 4,
            "champs": { "title": "Titre Forge" }, "avant": { "title": "Spawns finis" } }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "conflit");
        assert_eq!(
            r[0]["conflits"],
            json!([{ "champ": "title", "mienne": "Titre Forge", "equipe": "Titre équipe" }])
        );
        assert_eq!(champ(&st, &uid, "title").await, "Titre équipe");
        // Suppression qui croise une modification : conflit, rien n'est supprimé.
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "tasks", "uid": uid, "op": "delete", "version_de_base": 1 }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "conflit");
        assert_eq!(champ(&st, &uid, "title").await, "Titre équipe");
    }

    /// Les clés étrangères voyagent en sync_uid, dans les deux sens.
    #[tokio::test]
    async fn cles_etrangeres_en_uid() {
        let (st, a, _, mid) = monde().await;
        let tuid = tache(&st, mid, 1).await;
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "subtasks", "uid": "sous-1", "op": "insert",
            "champs": { "task_id": tuid, "title": "Tester" } }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "applique", "{r:?}");
        let Json(t) = tirer(
            State(st.clone()),
            a.clone(),
            Path(mid),
            Query(Depuis { depuis: 0 }),
        )
        .await
        .unwrap();
        let sous = t["changements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["uid"] == "sous-1")
            .unwrap()
            .clone();
        assert_eq!(sous["ligne"]["task_id"], json!(tuid));
        assert!(t["fin"].as_bool().unwrap());
        assert!(t["curseur"].as_i64().unwrap() > 0);
    }

    /// Contrôles : l'auteur est toujours le compte qui envoie ; un membre ne supprime pas une tâche.
    #[tokio::test]
    async fn auteur_et_role() {
        let (st, a, b, mid) = monde().await;
        let tuid = tache(&st, mid, 1).await;
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "comments", "uid": "c-1", "op": "insert",
            "champs": { "target": format!("task@{tuid}"), "user_id": b.id, "body": "Vu" } }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "applique", "{r:?}");
        let (auteur, cible): (i64, String) =
            sqlx::query_as("SELECT user_id, target FROM comments WHERE sync_uid = 'c-1'")
                .fetch_one(&st.db)
                .await
                .unwrap();
        assert_eq!(auteur, a.id);
        let tid: i64 = sqlx::query_scalar("SELECT id FROM tasks WHERE sync_uid = ?")
            .bind(&tuid)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(cible, format!("task:{tid}"));
        sqlx::query("UPDATE memberships SET role = 'member' WHERE user_id = ?")
            .bind(a.id)
            .execute(&st.db)
            .await
            .unwrap();
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "tasks", "uid": tuid, "op": "delete", "version_de_base": 1 }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "erreur");
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks")
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(n, 1);
    }

    /// Critère 2 : un compte sans accès à la map est refusé sur les deux routes.
    #[tokio::test]
    async fn refus_sans_acces() {
        let (st, _, b, mid) = monde().await;
        assert!(tirer(
            State(st.clone()),
            b.clone(),
            Path(mid),
            Query(Depuis { depuis: 0 })
        )
        .await
        .is_err());
        assert!(envoi(&st, &b, mid, json!({ "table": "tasks", "uid": "x", "op": "insert", "champs": { "number": 9, "title": "t" } })).await.is_err());
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks")
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(n, 0);
    }

    /// Critère 3 : une tâche envoyée avec un numéro déjà pris reçoit le suivant libre, rendu dans la réponse.
    #[tokio::test]
    async fn numero_deja_pris() {
        let (st, a, _, mid) = monde().await;
        tache(&st, mid, 1).await;
        tache(&st, mid, 2).await;
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "tasks", "uid": "hors-ligne-1", "op": "insert",
            "champs": { "number": 1, "title": "Créée hors ligne" } }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "applique", "{r:?}");
        assert_eq!(r[0]["number"], 3);
        let n: i64 = sqlx::query_scalar("SELECT number FROM tasks WHERE sync_uid = 'hors-ligne-1'")
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(n, 3);
    }

    /// Catalogues : équipe du compte, sans le mot de passe ; rien si l'empreinte est la bonne.
    #[tokio::test]
    async fn catalogues_et_empreinte() {
        let (st, a, _, _) = monde().await;
        let Json(r) = catalogues(
            State(st.clone()),
            a.clone(),
            Query(Empreinte {
                empreinte: String::new(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(r["inchange"], false);
        let users = r["donnees"]["users"].as_array().unwrap();
        assert_eq!(users.len(), 1);
        assert!(users[0].get("password_hash").is_none());
        let e = r["empreinte"].as_str().unwrap().to_string();
        let Json(r) = catalogues(State(st.clone()), a, Query(Empreinte { empreinte: e }))
            .await
            .unwrap();
        assert_eq!(r["inchange"], true);
        assert!(r.get("donnees").is_none());
    }
}
