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
    extract::{FromRequestParts, Path, Query, State},
    http::request::Parts,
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

pub(crate) fn synchronisee(t: &str) -> Option<&'static str> {
    TABLES.iter().map(|(n, _)| *n).find(|n| *n == t)
}

/// Colonnes d'une table, et pour chacune la table synchronisée qu'elle désigne (clé étrangère).
pub(crate) struct Colonnes {
    noms: Vec<String>,
    refs: HashMap<String, &'static str>,
    /// Clés étrangères vers une table qui n'est pas synchronisée (users, api_tokens, maps…), id du VPS.
    autres: HashMap<String, String>,
    /// Colonnes BLOB (aperçu d'un modèle 3D…) : JSON ne les porte pas, elles voyagent en `{"hex": "…"}` (#1231).
    blobs: Vec<String>,
}

pub(crate) async fn colonnes(c: &mut SqliteConnection, t: &str) -> Result<Colonnes, AppError> {
    let types: Vec<(String, String)> =
        sqlx::query_as(sql!("SELECT name, type FROM pragma_table_info('{t}')"))
            .fetch_all(&mut *c)
            .await?;
    let blobs = types
        .iter()
        .filter(|(_, ty)| ty.eq_ignore_ascii_case("BLOB"))
        .map(|(n, _)| n.clone())
        .collect();
    let noms: Vec<String> = types.into_iter().map(|(n, _)| n).collect();
    let fks: Vec<(String, String)> = sqlx::query_as(sql!(
        "SELECT \"from\", \"table\" FROM pragma_foreign_key_list('{t}')"
    ))
    .fetch_all(&mut *c)
    .await?;
    let mut refs = HashMap::new();
    let mut autres = HashMap::new();
    for (col, p) in fks {
        match synchronisee(&p) {
            Some(p) => {
                refs.insert(col, p);
            }
            None => {
                autres.insert(col, p);
            }
        }
    }
    Ok(Colonnes {
        noms,
        refs,
        autres,
        blobs,
    })
}

/// Colonnes qui ne voyagent pas : l'id entier propre à chaque base, et celles que tiennent les triggers.
fn interne(c: &str) -> bool {
    matches!(c, "id" | "sync_uid" | "sync_version" | "sync_at")
}

/// La ligne `uid` de `t` en JSON, clés étrangères en sync_uid ; None si elle n'existe pas.
pub(crate) async fn ligne(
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
            // json_object refuse un BLOB : {"hex": …}, que lier() remet en BLOB à l'arrivée (#1231).
            None if cols.blobs.contains(n) => format!(
                "'{n}', json(CASE WHEN typeof(x.{n}) = 'blob' THEN json_object('hex', hex(x.{n})) ELSE json_quote(x.{n}) END)"
            ),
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

/// Qui appelle la synchronisation (#1227) : une session du site, ou Forge avec le jeton de son relais
/// (`Authorization: Bearer …`, le même que pour `/api/relay/ws`). Le jeton d'un relais ne donne accès qu'à la map de ce
/// relais (et aux catalogues de son compte) : Forge a un relais par projet UEFN relié, donc un jeton par map.
pub struct Appelant {
    pub u: AuthUser,
    relais: Option<i64>,
}

impl FromRequestParts<AppState> for Appelant {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, AppError> {
        let jeton = parts
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|t| !t.is_empty());
        let Some(jeton) = jeton else {
            return Ok(Appelant {
                u: AuthUser::from_request_parts(parts, st).await?,
                relais: None,
            });
        };
        let row: Option<(i64, i64, String, String)> = sqlx::query_as(
            "SELECT d.map_id, u.id, u.email, u.name FROM relay_devices d JOIN users u ON u.id = d.user_id              WHERE d.token_hash = ? AND d.pair_code_hash IS NULL AND u.disabled = 0",
        )
        .bind(crate::auth::sha256_hex(jeton))
        .fetch_optional(&st.db)
        .await?;
        let (map, id, email, name) = row.ok_or(AppError::Unauthorized)?;
        Ok(Appelant {
            u: AuthUser {
                id,
                email,
                name,
                sid: String::new(),
            },
            relais: Some(map),
        })
    }
}

impl Appelant {
    /// Appel avec une session du site (tests, autres modules).
    pub(crate) fn session(u: AuthUser) -> Appelant {
        Appelant { u, relais: None }
    }

    /// Contexte de la map, avec les droits du compte ; refusé pour un relais d'une autre map.
    async fn map(&self, st: &AppState, mid: i64) -> Result<MapCtx, AppError> {
        if self.relais.is_some_and(|m| m != mid) {
            return Err(AppError::Forbidden);
        }
        map_ctx(st, &self.u, mid).await
    }
}

#[derive(Deserialize)]
pub struct Depuis {
    #[serde(default)]
    depuis: i64,
}

/// Changements de la map depuis le curseur : la dernière opération de chaque ligne, avec la ligne actuelle.
pub async fn tirer(
    State(st): State<AppState>,
    a: Appelant,
    Path(mid): Path<i64>,
    Query(q): Query<Depuis>,
) -> ApiResult<Value> {
    a.map(&st, mid).await?;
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

pub(crate) fn lier<'q>(
    q: sqlx::query::Query<'q, Sqlite, sqlx::sqlite::SqliteArguments>,
    v: Value,
) -> sqlx::query::Query<'q, Sqlite, sqlx::sqlite::SqliteArguments> {
    match v {
        Value::Null => q.bind(None::<String>),
        Value::Bool(b) => q.bind(b as i64),
        Value::Number(n) if n.is_i64() => q.bind(n.as_i64()),
        Value::Number(n) => q.bind(n.as_f64()),
        Value::String(s) => q.bind(s),
        // BLOB reçu en {"hex": …} (#1231).
        Value::Object(o) if o.len() == 1 && o.get("hex").is_some_and(Value::is_string) => {
            match hex::decode(o["hex"].as_str().unwrap_or("")) {
                Ok(b) => q.bind(b),
                Err(_) => q.bind(Value::Object(o).to_string()),
            }
        }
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
    a: Appelant,
    Path(mid): Path<i64>,
    Json(e): Json<Envoi>,
) -> ApiResult<Value> {
    let ctx = a.map(&st, mid).await?;
    ctx.can_edit()?;
    if e.changements.len() as i64 > LOT {
        return Err(bad(&format!("Au plus {LOT} changements par envoi.")));
    }
    let mut tx = st.db.begin().await?;
    let mut resultats = Vec::new();
    let mut ecrits = Vec::new();
    for ch in &e.changements {
        sqlx::query("SAVEPOINT changement")
            .execute(&mut *tx)
            .await?;
        match appliquer(&mut tx, &ctx, ch).await {
            Ok(r) => {
                sqlx::query("RELEASE changement").execute(&mut *tx).await?;
                ecrits.push(json!({ "table": ch.table }));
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
    // Les pages ouvertes sur la map (Forge compris, dont l'interface vient du site) se rafraîchissent (#1365).
    notifier_recus(&st.hub, mid, &ecrits);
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
    a: Appelant,
    Query(q): Query<Empreinte>,
) -> ApiResult<Value> {
    // Qui appelle, et la map du relais (#1255) : hors de l'empreinte, qui ne dépend que des catalogues.
    let relais = a.relais;
    let u = a.u;
    // Le /api/me du VPS, pour que Forge le serve tel quel (#1290) ; calculé avant de prendre une connexion.
    let Json(moi) = crate::auth::me_json(&st, u.clone()).await?;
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
    // Agents du compte (#1227) : l'empreinte de leur clé, pour que le serveur local de Forge les reconnaisse ; jamais
    // la clé elle-même (POP ne la garde pas).
    let agents: String = sqlx::query_scalar(
        "SELECT COALESCE(json_group_array(json_object('id', id, 'user_id', user_id, 'map_id', map_id, 'name', name,          'token_hash', token_hash, 'kind', kind, 'scope', scope, 'role', role, 'forge', forge, 'expires_at', expires_at,          'created_at', created_at, 'task_id', (SELECT sync_uid FROM tasks WHERE id = api_tokens.task_id),          'task_since', task_since, 'fini_at', fini_at)), '[]') FROM api_tokens WHERE user_id = ?",
    )
    .bind(u.id)
    .fetch_one(&mut *c)
    .await?;
    donnees["api_tokens"] = serde_json::from_str(&agents).unwrap_or(Value::Null);
    // Verrous Lore des maps du compte (#1281), posés sur le VPS par le webhook Lore : Forge les respecte aussi.
    donnees["file_locks"] = tableau(
        &mut c,
        "file_locks",
        &["id"],
        &format!("WHERE map_id IN (SELECT id FROM maps WHERE studio_id {mes})"),
        &id,
    )
    .await?;
    donnees["moi"] = moi;
    let empreinte = hex::encode(Sha256::digest(donnees.to_string().as_bytes()));
    if q.empreinte == empreinte {
        return Ok(Json(
            json!({ "inchange": true, "empreinte": empreinte, "compte": u.id, "relais": relais }),
        ));
    }
    Ok(Json(
        json!({ "inchange": false, "empreinte": empreinte, "donnees": donnees, "compte": u.id, "relais": relais }),
    ))
}

/// Catalogues écrits par [`ecrire_catalogues`], dans l'ordre (les parents avant leurs enfants).
const CATALOGUES: &[&str] = &[
    "users",
    "studios",
    "memberships",
    "maps",
    "api_tokens",
    "fortnite_assets",
    "fortnite_kit_pieces",
    "skills",
    "device_configs",
    "verse_modules",
];

/// Écrit dans cette base les catalogues rendus par `GET /api/sync/catalogues` (#1227, pour le serveur local de Forge) :
/// mêmes id que le VPS ; une ligne qui existe déjà est mise à jour, jamais remplacée (un REPLACE la supprimerait,
/// et avec elle, en cascade, tout ce qui en dépend). Un compte copié n'a pas de mot de passe dans Forge.
///
/// La tâche que tient un agent (#1281) arrive en `sync_uid` : si cette tâche n'est pas encore dans la base, l'agent
/// est écrit sans tâche et la fonction rend `false` (catalogues incomplets : à réécrire après la copie des maps).
pub async fn ecrire_catalogues(db: &sqlx::SqlitePool, donnees: &Value) -> Result<bool, AppError> {
    let mut complet = true;
    let mut tx = db.begin().await?;
    for t in CATALOGUES {
        let Some(lignes) = donnees[*t].as_array() else {
            continue;
        };
        let infos: Vec<(String, i64)> =
            sqlx::query_as(sql!("SELECT name, pk FROM pragma_table_info('{t}')"))
                .fetch_all(&mut *tx)
                .await?;
        let cles: Vec<&str> = infos
            .iter()
            .filter(|(_, pk)| *pk > 0)
            .map(|(n, _)| n.as_str())
            .collect();
        for l in lignes {
            let Some(o) = l.as_object() else { continue };
            let mut o = o.clone();
            if *t == "api_tokens" {
                if let Some(Value::String(uid)) = o.get("task_id").cloned() {
                    let id: Option<i64> =
                        sqlx::query_scalar("SELECT id FROM tasks WHERE sync_uid = ?")
                            .bind(&uid)
                            .fetch_optional(&mut *tx)
                            .await?;
                    complet &= id.is_some();
                    o.insert("task_id".into(), id.map(Value::from).unwrap_or(Value::Null));
                }
            }
            let mut cols: Vec<String> = o
                .keys()
                .filter(|k| infos.iter().any(|(n, _)| n == *k) && k.as_str() != "password_hash")
                .cloned()
                .collect();
            let mut vals: Vec<Value> = cols.iter().map(|k| o[k].clone()).collect();
            if *t == "users" {
                cols.push("password_hash".into());
                vals.push("!".into());
            }
            let maj: Vec<String> = cols
                .iter()
                .filter(|c| !cles.contains(&c.as_str()) && c.as_str() != "password_hash")
                .map(|c| format!("{c} = excluded.{c}"))
                .collect();
            let fin = if maj.is_empty() {
                "DO NOTHING".to_string()
            } else {
                format!("DO UPDATE SET {}", maj.join(", "))
            };
            let s = sql!(
                "INSERT INTO {t} ({}) VALUES ({}) ON CONFLICT({}) {fin}",
                cols.join(", "),
                vec!["?"; cols.len()].join(", "),
                cles.join(", ")
            );
            let mut q = sqlx::query(s);
            for v in vals {
                q = lier(q, v);
            }
            q.execute(&mut *tx).await?;
        }
    }
    // /api/me du VPS (#1290) : gardé tel quel, et ses préférences recopiées sur le compte local, sauf celles écrites
    // dans Forge et pas encore envoyées (« attente:… »).
    if let Some(moi) = donnees["moi"].as_object() {
        sqlx::query("INSERT OR REPLACE INTO compte_local (cle, valeur) VALUES ('me_vps', ?)")
            .bind(Value::Object(moi.clone()).to_string())
            .execute(&mut *tx)
            .await?;
        if let Some(id) = moi.get("user").and_then(|u| u["id"].as_i64()) {
            let attente: Vec<String> =
                sqlx::query_scalar("SELECT cle FROM compte_local WHERE cle LIKE 'attente:%'")
                    .fetch_all(&mut *tx)
                    .await?;
            if !attente.iter().any(|c| c.ends_with("/ui-prefs")) {
                sqlx::query("UPDATE users SET ui_prefs = ? WHERE id = ?")
                    .bind(
                        moi.get("ui_prefs")
                            .cloned()
                            .unwrap_or(json!({}))
                            .to_string(),
                    )
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
            if !attente.iter().any(|c| c.ends_with("/current-map")) {
                sqlx::query("UPDATE users SET current_map_id = ? WHERE id = ?")
                    .bind(moi.get("current_map").and_then(Value::as_i64))
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    // Verrous Lore (#1281) : ceux des maps reçues sont remplacés par la liste du VPS (un verrou levé disparaît).
    if let (Some(verrous), Some(maps)) =
        (donnees["file_locks"].as_array(), donnees["maps"].as_array())
    {
        for m in maps.iter().filter_map(|m| m["id"].as_i64()) {
            sqlx::query("DELETE FROM file_locks WHERE map_id = ?")
                .bind(m)
                .execute(&mut *tx)
                .await?;
        }
        for v in verrous {
            // Membre absent de cette base (ancien membre…) : le verrou reste, sans nom.
            let membre: Option<i64> = match v["user_id"].as_i64() {
                Some(u) => {
                    sqlx::query_scalar("SELECT id FROM users WHERE id = ?")
                        .bind(u)
                        .fetch_optional(&mut *tx)
                        .await?
                }
                None => None,
            };
            sqlx::query("INSERT OR REPLACE INTO file_locks (map_id, path, user_id, task_number, since) VALUES (?, ?, ?, ?, COALESCE(?, datetime('now')))")
                .bind(v["map_id"].as_i64())
                .bind(v["path"].as_str())
                .bind(membre)
                .bind(v["task_number"].as_i64())
                .bind(v["since"].as_str())
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(complet)
}

/// Applique un changement reçu de `GET /api/sync/maps` (voir [`appliquer_recus`]).
async fn recevoir(c: &mut SqliteConnection, ch: &Value) -> Result<(), AppError> {
    let t = synchronisee(ch["table"].as_str().unwrap_or(""))
        .ok_or_else(|| bad("Table non synchronisée."))?;
    let uid = ch["uid"]
        .as_str()
        .ok_or_else(|| bad("Changement sans uid."))?;
    if ch["op"] == "delete" {
        sqlx::query(sql!("DELETE FROM {t} WHERE sync_uid = ?"))
            .bind(uid)
            .execute(&mut *c)
            .await?;
        // Plus de base pour une ligne supprimée (#1270).
        sqlx::query("DELETE FROM sync_base WHERE tbl = ? AND uid = ?")
            .bind(t)
            .bind(uid)
            .execute(&mut *c)
            .await?;
        return Ok(());
    }
    let Some(ligne) = ch["ligne"].as_object() else {
        return Err(bad("Changement sans ligne."));
    };
    let cols = colonnes(c, t).await?;
    let mut noms = Vec::new();
    let mut vals = Vec::new();
    for (k, v) in ligne {
        if interne(k) || !cols.noms.iter().any(|n| n == k) {
            continue;
        }
        let mut v = valeur(c, t, &cols, k, v).await?;
        // Référence à un compte ou un agent qui n'est pas dans cette base (ancien membre…).
        if let (Some(p), Some(id)) = (cols.autres.get(k), v.as_i64()) {
            let existe: Option<i64> = sqlx::query_scalar(sql!("SELECT 1 FROM {p} WHERE id = ?"))
                .bind(id)
                .fetch_optional(&mut *c)
                .await?;
            if existe.is_none() {
                match p.as_str() {
                    "users" => {
                        sqlx::query("INSERT OR IGNORE INTO users (id, email, name, password_hash) VALUES (?, 'membre-' || ? || '@forge.local', 'Membre', '!')")
                            .bind(id)
                            .bind(id)
                            .execute(&mut *c)
                            .await?;
                    }
                    "maps" | "studios" => return Err(bad("Map inconnue dans cette base.")),
                    _ => v = Value::Null,
                }
            }
        }
        noms.push(k.clone());
        vals.push(v);
    }
    let version = ch["version"].as_i64().unwrap_or(1);
    let existe: Option<i64> = sqlx::query_scalar(sql!("SELECT 1 FROM {t} WHERE sync_uid = ?"))
        .bind(uid)
        .fetch_optional(&mut *c)
        .await?;
    let s = if existe.is_some() {
        let set: Vec<String> = noms.iter().map(|k| format!("{k} = ?")).collect();
        sql!(
            "UPDATE {t} SET {}{}sync_version = ? WHERE sync_uid = ?",
            set.join(", "),
            if set.is_empty() { "" } else { ", " }
        )
    } else {
        sql!(
            "INSERT INTO {t} ({}{}sync_version, sync_uid) VALUES ({}?, ?)",
            noms.join(", "),
            if noms.is_empty() { "" } else { ", " },
            "?, ".repeat(noms.len())
        )
    };
    let mut q = sqlx::query(s);
    for v in vals {
        q = lier(q, v);
    }
    q.bind(version).bind(uid).execute(&mut *c).await?;
    // Base de la ligne (#1270) : la version du VPS, pour savoir plus tard ce que Forge a changé.
    sqlx::query("INSERT OR REPLACE INTO sync_base (tbl, uid, version, ligne) VALUES (?, ?, ?, ?)")
        .bind(t)
        .bind(uid)
        .bind(version)
        .bind(Value::Object(ligne.clone()).to_string())
        .execute(&mut *c)
        .await?;
    Ok(())
}

/// Applique dans cette base les changements rendus par `GET /api/sync/maps/{mid}` (#1227, pour le serveur local de
/// Forge). Les `sync_uid` deviennent les id de cette base, la version reçue est gardée, et rien n'est noté dans
/// `sync_log` (pause) : ces changements ne repartent pas vers le VPS. Une ligne dont le parent n'est pas encore là
/// (il arrive plus loin dans le même lot) est réessayée après les autres. Rend le nombre de changements appliqués et
/// les erreurs de ceux qui n'ont pas pu l'être.
pub async fn appliquer_recus(
    db: &sqlx::SqlitePool,
    changements: &[Value],
) -> Result<(usize, Vec<String>), AppError> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE sync_pause SET pause = 1")
        .execute(&mut *tx)
        .await?;
    let mut restants: Vec<&Value> = changements.iter().collect();
    let mut faits = 0;
    let mut erreurs = Vec::new();
    loop {
        let mut suivants = Vec::new();
        let mut progres = false;
        erreurs.clear();
        for ch in restants {
            sqlx::query("SAVEPOINT recu").execute(&mut *tx).await?;
            match recevoir(&mut tx, ch).await {
                Ok(()) => {
                    sqlx::query("RELEASE recu").execute(&mut *tx).await?;
                    faits += 1;
                    progres = true;
                }
                Err(e) => {
                    sqlx::query("ROLLBACK TO recu").execute(&mut *tx).await?;
                    sqlx::query("RELEASE recu").execute(&mut *tx).await?;
                    erreurs.push(format!("{} {} : {e:?}", ch["table"], ch["uid"]));
                    suivants.push(ch);
                }
            }
        }
        restants = suivants;
        // Tout est passé, ou un tour entier sans progrès : les restants attendront le prochain lot.
        if restants.is_empty() || !progres {
            break;
        }
    }
    sqlx::query("UPDATE sync_pause SET pause = 0")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((faits, erreurs))
}

/// Message temps réel attendu par l'interface (`useLive`, `web/src/state.tsx`) quand une table change (#1291).
fn message_de(table: &str) -> Option<Value> {
    let what = match table {
        "tasks" | "task_deps" | "subtasks" | "comments" | "task_events" | "task_progress"
        | "deleted_tasks" => "tasks",
        "pages" | "page_versions" => "pages",
        "boards" => "boards",
        "plan_floors" | "plan_objects" | "plan_validations" => "plan2d",
        "milestones" => "plan",
        "style_briefs" | "style_refs" => "brief",
        "scenarios" | "scenario_steps" => "scenarios",
        "map_questions" => "questions",
        "map_thumbnails" => "miniatures",
        "level_audits" => "audit",
        "uefn_actions" => return Some(json!({ "t": "uefn", "what": "journal" })),
        _ => return None,
    };
    Some(json!({ "t": "refresh", "what": what }))
}

/// Prévient l'interface de la map `mid` des changements reçus du VPS (#1291) ou d'un Forge (#1365) : un message par sorte de table, sans
/// doublon. Rend les messages envoyés.
pub fn notifier_recus(hub: &crate::ws::Hub, mid: i64, changements: &[Value]) -> Vec<Value> {
    let mut envoyes: Vec<Value> = Vec::new();
    for ch in changements {
        let Some(m) = message_de(ch["table"].as_str().unwrap_or("")) else {
            continue;
        };
        if !envoyes.contains(&m) {
            hub.send(mid, m.clone());
            envoyes.push(m);
        }
    }
    envoyes
}

/// Prévient l'interface que le compte a changé (catalogues recopiés, #1291) : `refresh me` sur chaque map.
pub fn notifier_compte(hub: &crate::ws::Hub, maps: &[i64]) {
    for m in maps {
        hub.send(*m, json!({ "t": "refresh", "what": "me" }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(u: &AuthUser) -> Appelant {
        Appelant {
            u: u.clone(),
            relais: None,
        }
    }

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
            session(u),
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
            session(&a),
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
            session(&b),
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
            session(&a),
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
        let Json(r) = catalogues(
            State(st.clone()),
            session(&a),
            Query(Empreinte { empreinte: e }),
        )
        .await
        .unwrap();
        assert_eq!(r["inchange"], true);
        assert!(r.get("donnees").is_none());
    }

    /// #1231 : un modèle 3D avec son aperçu (BLOB) se lit en {"hex": …} et redevient le même BLOB à l'arrivée.
    #[tokio::test]
    async fn apercu_blob_d_un_modele_3d() {
        let (st, a, _, mid) = monde().await;
        let apercu: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0, 255, 10];
        sqlx::query("INSERT INTO studio3d_modeles (map_id, nom, script, apercu, chemin, fichier) VALUES (?, 'caisse', 'import bpy', ?, 'c', 'caisse.fbx')")
            .bind(mid).bind(&apercu).execute(&st.db).await.unwrap();
        sqlx::query("INSERT INTO studio3d_modeles (map_id, nom, script, chemin, fichier) VALUES (?, 'sans aperçu', 'import bpy', 'c', 'b.fbx')")
            .bind(mid).execute(&st.db).await.unwrap();
        let Json(r) = tirer(
            State(st.clone()),
            session(&a),
            Path(mid),
            Query(Depuis { depuis: 0 }),
        )
        .await
        .unwrap();
        let ch = r["changements"].as_array().unwrap();
        let caisse = ch.iter().find(|c| c["ligne"]["nom"] == "caisse").unwrap();
        assert_eq!(
            caisse["ligne"]["apercu"],
            json!({ "hex": "89504E4700FF0A" })
        );
        assert_eq!(
            ch.iter()
                .find(|c| c["ligne"]["nom"] == "sans aperçu")
                .unwrap()["ligne"]["apercu"],
            Value::Null
        );
        let Json(cat) = catalogues(
            State(st.clone()),
            session(&a),
            Query(Empreinte {
                empreinte: String::new(),
            }),
        )
        .await
        .unwrap();
        let local = crate::test_state().await;
        ecrire_catalogues(&local.db, &cat["donnees"]).await.unwrap();
        let (faits, erreurs) = appliquer_recus(&local.db, ch).await.unwrap();
        assert!(erreurs.is_empty(), "{erreurs:?}");
        assert_eq!(faits, 2);
        let recu: Vec<u8> =
            sqlx::query_scalar("SELECT apercu FROM studio3d_modeles WHERE nom = 'caisse'")
                .fetch_one(&local.db)
                .await
                .unwrap();
        assert_eq!(recu, apercu);
        let vide: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT apercu FROM studio3d_modeles WHERE nom = 'sans aperçu'")
                .fetch_one(&local.db)
                .await
                .unwrap();
        assert_eq!(vide, None);
    }

    /// #1227, critère 1 : les lignes d'avant 0098 (absentes de sync_log) y entrent avec la migration 0099.
    #[tokio::test]
    async fn copie_initiale_des_lignes_existantes() {
        let (st, a, _, mid) = monde().await;
        let t = tache(&st, mid, 1).await;
        let tid: i64 = sqlx::query_scalar("SELECT id FROM tasks WHERE sync_uid = ?")
            .bind(&t)
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO subtasks (task_id, title) VALUES (?, 'Tester')")
            .bind(tid)
            .execute(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO pages (map_id, title) VALUES (?, 'Doc')")
            .bind(mid)
            .execute(&st.db)
            .await
            .unwrap();
        // Comme une base d'avant 0098 : les lignes existent, sync_log est vide.
        sqlx::query("DELETE FROM sync_log")
            .execute(&st.db)
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../migrations/0099_sync_log_existant.sql"))
            .execute(&st.db)
            .await
            .unwrap();
        let Json(r) = tirer(
            State(st.clone()),
            session(&a),
            Path(mid),
            Query(Depuis { depuis: 0 }),
        )
        .await
        .unwrap();
        let tables: Vec<&str> = r["changements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["table"].as_str().unwrap())
            .collect();
        assert_eq!(tables, ["tasks", "subtasks", "pages"]);
        // Rejouée, elle n'ajoute rien.
        sqlx::raw_sql(include_str!("../migrations/0099_sync_log_existant.sql"))
            .execute(&st.db)
            .await
            .unwrap();
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sync_log")
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(n, 3);
    }

    /// #1227, critères 2 et 3, par HTTP : le jeton du relais ouvre sa map et les catalogues, pas une autre map ;
    /// les catalogues donnent l'empreinte des clés des agents, jamais une clé.
    #[tokio::test]
    async fn acces_par_le_jeton_du_relais() {
        let (st, a, _, mid) = monde().await;
        let sid: i64 = sqlx::query_scalar("SELECT studio_id FROM maps WHERE id = ?")
            .bind(mid)
            .fetch_one(&st.db)
            .await
            .unwrap();
        let autre: i64 = sqlx::query_scalar(
            "INSERT INTO maps (studio_id, name) VALUES (?, 'Autre') RETURNING id",
        )
        .bind(sid)
        .fetch_one(&st.db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO relay_devices (map_id, user_id, token_hash) VALUES (?, ?, ?)")
            .bind(mid)
            .bind(a.id)
            .bind(crate::auth::sha256_hex("jeton-relais"))
            .execute(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO api_tokens (user_id, name, token_hash) VALUES (?, 'Agent 1', 'empreinte-agent')")
            .bind(a.id).execute(&st.db).await.unwrap();
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let app = crate::api().with_state(st.clone());
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        let http = reqwest::Client::new();
        let get = |p: String, jeton: &'static str| {
            http.get(format!("{base}{p}"))
                .header("authorization", format!("Bearer {jeton}"))
                .send()
        };
        assert_eq!(
            get(format!("/api/sync/maps/{mid}?depuis=0"), "jeton-relais")
                .await
                .unwrap()
                .status(),
            200
        );
        assert_eq!(
            get(format!("/api/sync/maps/{autre}?depuis=0"), "jeton-relais")
                .await
                .unwrap()
                .status(),
            403
        );
        assert_eq!(
            get(format!("/api/sync/maps/{mid}?depuis=0"), "inconnu")
                .await
                .unwrap()
                .status(),
            401
        );
        let r = get("/api/sync/catalogues".into(), "jeton-relais")
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        let v: Value = serde_json::from_str(&r.text().await.unwrap()).unwrap();
        // #1255 : par le jeton du relais, le compte et la map de ce relais.
        assert_eq!(
            (v["compte"].clone(), v["relais"].clone()),
            (json!(a.id), json!(mid))
        );
        let agents = v["donnees"]["api_tokens"].as_array().unwrap();
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0]["token_hash"], "empreinte-agent");
        assert!(agents[0].get("token").is_none());
        assert!(!v.to_string().contains("jeton-relais"));
    }

    /// #1255 : les catalogues disent qui appelle et, avec le jeton d'un relais, sa map ; l'empreinte n'en dépend pas.
    #[tokio::test]
    async fn compte_et_map_du_relais() {
        let (st, a, _, mid) = monde().await;
        let Json(r) = catalogues(
            State(st.clone()),
            session(&a),
            Query(Empreinte {
                empreinte: String::new(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(r["compte"], a.id);
        assert_eq!(r["relais"], Value::Null);
        let e = r["empreinte"].clone();
        let par_relais = Appelant {
            u: a.clone(),
            relais: Some(mid),
        };
        let Json(r) = catalogues(
            State(st.clone()),
            par_relais,
            Query(Empreinte {
                empreinte: String::new(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(r["compte"], a.id);
        assert_eq!(r["relais"], mid);
        assert_eq!(r["empreinte"], e);
        let par_relais = Appelant {
            u: a.clone(),
            relais: Some(mid),
        };
        let Json(r) = catalogues(
            State(st.clone()),
            par_relais,
            Query(Empreinte {
                empreinte: e.as_str().unwrap().into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(r["inchange"], true);
        assert_eq!(
            (r["compte"].clone(), r["relais"].clone()),
            (json!(a.id), json!(mid))
        );
    }

    /// #1281, critères 1 à 3 : la tâche tenue par chaque agent et les verrous Lore arrivent dans la base de Forge, où
    /// check_ecriture et snapshot les voient ; une prise ou un verrou levé change l'empreinte.
    #[tokio::test]
    async fn prises_et_verrous_dans_forge() {
        let (st, a, b, mid) = monde().await;
        let sid: i64 = sqlx::query_scalar("SELECT studio_id FROM maps WHERE id = ?")
            .bind(mid)
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'member')")
            .bind(sid)
            .bind(b.id)
            .execute(&st.db)
            .await
            .unwrap();
        let t5 = tache(&st, mid, 5).await;
        tache(&st, mid, 6).await;
        let moi: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, name, token_hash, map_id) VALUES (?, 'Agent A', 'ha', ?) RETURNING id")
            .bind(a.id).bind(mid).fetch_one(&st.db).await.unwrap();
        let autre: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, name, token_hash, map_id) VALUES (?, 'Agent A2', 'hb', ?) RETURNING id")
            .bind(a.id).bind(mid).fetch_one(&st.db).await.unwrap();
        let cat = |st: AppState, e: String| {
            let a = a.clone();
            async move {
                let Json(r) = catalogues(State(st), session(&a), Query(Empreinte { empreinte: e }))
                    .await
                    .unwrap();
                r
            }
        };
        let e0 = cat(st.clone(), String::new()).await["empreinte"]
            .as_str()
            .unwrap()
            .to_string();
        // Critère 3 : une prise change l'empreinte.
        for (ag, n) in [(moi, 5), (autre, 6)] {
            sqlx::query("UPDATE api_tokens SET task_id = (SELECT id FROM tasks WHERE map_id = ? AND number = ?), task_since = datetime('now') WHERE id = ?")
                .bind(mid).bind(n).bind(ag).execute(&st.db).await.unwrap();
        }
        let r = cat(st.clone(), e0.clone()).await;
        assert_eq!(r["inchange"], false);
        let agents = r["donnees"]["api_tokens"].as_array().unwrap();
        let mien = agents.iter().find(|x| x["id"] == moi).unwrap();
        assert_eq!(mien["task_id"], json!(t5));
        assert!(mien["task_since"].is_string());
        // Critère 1 : écrit dans la base de Forge (après la copie de la map), check_ecriture voit les prises.
        let local = crate::test_state().await;
        assert!(
            !ecrire_catalogues(&local.db, &r["donnees"]).await.unwrap(),
            "tâches pas encore copiées : incomplet"
        );
        let Json(ch) = tirer(
            State(st.clone()),
            session(&a),
            Path(mid),
            Query(Depuis { depuis: 0 }),
        )
        .await
        .unwrap();
        appliquer_recus(&local.db, ch["changements"].as_array().unwrap())
            .await
            .unwrap();
        assert!(ecrire_catalogues(&local.db, &r["donnees"]).await.unwrap());
        crate::agents::check_ecriture(&local, moi, mid, Some(5))
            .await
            .unwrap();
        assert!(
            crate::agents::check_ecriture(&local, moi, mid, Some(6))
                .await
                .is_err(),
            "tâche 6 tenue par un autre agent"
        );
        // Critère 2 : un verrou Lore posé sur le VPS par un autre membre arrive dans Forge, puis disparaît quand il est levé.
        sqlx::query("INSERT INTO file_locks (map_id, path, user_id, task_number) VALUES (?, 'Content/Decor.umap', ?, 6)")
            .bind(mid).bind(b.id).execute(&st.db).await.unwrap();
        let e1 = r["empreinte"].as_str().unwrap().to_string();
        let r = cat(st.clone(), e1.clone()).await;
        assert_eq!(r["inchange"], false, "un verrou change l'empreinte");
        ecrire_catalogues(&local.db, &r["donnees"]).await.unwrap();
        let snap = crate::uefn::snapshot(&local, mid).await.unwrap();
        assert!(
            snap.locks
                .iter()
                .any(|l| l["target"] == "Content/Decor.umap" && l["by"] == b.email),
            "{:?}",
            snap.locks
        );
        sqlx::query("DELETE FROM file_locks")
            .execute(&st.db)
            .await
            .unwrap();
        let e2 = r["empreinte"].as_str().unwrap().to_string();
        let r = cat(st.clone(), e2).await;
        assert_eq!(r["inchange"], false, "un verrou levé change l'empreinte");
        ecrire_catalogues(&local.db, &r["donnees"]).await.unwrap();
        assert!(crate::uefn::snapshot(&local, mid)
            .await
            .unwrap()
            .locks
            .is_empty());
    }

    /// #1384 : l'agent coupé (ou en lecture seule) sur POP prévient Forge ; une fois les agents recopiés, son appel servi
    /// en local est refusé, et « Agit » lui rend la main.
    #[tokio::test]
    async fn mode_applique_dans_forge() {
        let (st, a, _, mid) = monde().await;
        sqlx::query("UPDATE users SET plan = 'pro' WHERE id = ?")
            .bind(a.id)
            .execute(&st.db)
            .await
            .unwrap();
        let aid: i64 = sqlx::query_scalar("INSERT INTO api_tokens (user_id, name, token_hash, map_id, scope) VALUES (?, 'Agent', ?, ?, 'write') RETURNING id")
            .bind(a.id).bind(crate::auth::sha256_hex("jeton-1384")).bind(mid)
            .fetch_one(&st.db).await.unwrap();
        let local = crate::test_state().await;
        let mut empreinte = String::new();
        let mut direct = st.hub.subscribe(mid);
        for (mode, lire, ecrire) in [
            ("write", true, true),
            ("off", false, false),
            ("read", true, false),
            ("write", true, true),
        ] {
            crate::agents::route_mode(
                State(st.clone()),
                a.clone(),
                Path((mid, aid)),
                Json(serde_json::from_value(json!({ "mode": mode })).unwrap()),
            )
            .await
            .unwrap();
            let mut prevenu = false;
            while let Ok(m) = direct.try_recv() {
                prevenu |= m.to_string().contains("\"mode\"");
            }
            assert!(prevenu, "{mode} : Forge doit être prévenu");
            // Ce que fait Forge à cet événement : recopier les agents.
            let Json(r) = catalogues(
                State(st.clone()),
                session(&a),
                Query(Empreinte { empreinte }),
            )
            .await
            .unwrap();
            empreinte = r["empreinte"].as_str().unwrap().to_string();
            assert_eq!(r["inchange"], false, "{mode} change l'empreinte");
            ecrire_catalogues(&local.db, &r["donnees"]).await.unwrap();
            for (outil, args, permis) in [
                ("list_tasks", json!({}), lire),
                ("create_task", json!({ "title": "Essai" }), ecrire),
            ] {
                let (err, msg) =
                    crate::mcp::tests_compte::mcp_call(&local, "jeton-1384", outil, args).await;
                assert_eq!(!err, permis, "{mode} / {outil} : {msg}");
            }
        }
    }

    /// #1290, critères 1 et 2 : le /api/me de Forge (catalogues écrits dans une autre base) rend les mêmes studios,
    /// maps, plan, préférences et map courante que le VPS ; et il ne crée pas d'espace perso.
    #[tokio::test]
    async fn api_me_dans_forge() {
        let (st, a, _, mid) = monde().await;
        sqlx::query(
            "UPDATE users SET ui_prefs = '{\"theme\":\"sombre\"}', current_map_id = ? WHERE id = ?",
        )
        .bind(mid)
        .bind(a.id)
        .execute(&st.db)
        .await
        .unwrap();
        let Json(vps) = crate::auth::me_json(&st, a.clone()).await.unwrap();
        let Json(cat) = catalogues(
            State(st.clone()),
            session(&a),
            Query(Empreinte {
                empreinte: String::new(),
            }),
        )
        .await
        .unwrap();
        let local = crate::test_state().await;
        ecrire_catalogues(&local.db, &cat["donnees"]).await.unwrap();
        let studios_avant: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM studios")
            .fetch_one(&local.db)
            .await
            .unwrap();
        let Json(forge) = crate::auth::me_local(&local, a.clone()).await.unwrap();
        for champ in [
            "studios",
            "plan",
            "ui_prefs",
            "current_map",
            "trial_until",
            "forge",
            "limite_maps",
        ] {
            assert_eq!(forge[champ], vps[champ], "{champ}");
        }
        assert_eq!(forge["ui_prefs"]["theme"], "sombre");
        assert_eq!(forge["current_map"], mid);
        let studios_apres: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM studios")
            .fetch_one(&local.db)
            .await
            .unwrap();
        assert_eq!(
            studios_avant, studios_apres,
            "aucun espace perso créé en local"
        );
        // Sans copie du VPS (base qui n'a jamais reçu de catalogues) : rien n'est créé non plus.
        let vide = crate::test_state().await;
        sqlx::query(
            "INSERT INTO users (id, email, name, password_hash) VALUES (?, 'a@pop.fr', 'A', '!')",
        )
        .bind(a.id)
        .execute(&vide.db)
        .await
        .unwrap();
        let Json(m) = crate::auth::me_local(&vide, a.clone()).await.unwrap();
        assert_eq!(m["studios"], json!([]));
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM studios")
            .fetch_one(&vide.db)
            .await
            .unwrap();
        assert_eq!(n, 0);
    }

    /// #1291, critère 2 : des changements reçus sur des tâches et une page de la map 79 donnent exactement
    /// « refresh tasks » et « refresh pages » sur la map 79, rien sur les autres.
    #[tokio::test]
    async fn direct_apres_reception() {
        let hub = crate::ws::Hub::default();
        let mut m79 = hub.subscribe(79);
        let mut m80 = hub.subscribe(80);
        let ch = |t: &str| json!({ "table": t, "uid": "u", "op": "update", "version": 2 });
        let envoyes = notifier_recus(
            &hub,
            79,
            &[
                ch("tasks"),
                ch("subtasks"),
                ch("pages"),
                ch("tasks"),
                ch("api_tokens"),
            ],
        );
        assert_eq!(
            envoyes,
            vec![
                json!({ "t": "refresh", "what": "tasks" }),
                json!({ "t": "refresh", "what": "pages" })
            ]
        );
        let mut recus = vec![];
        while let Ok(m) = m79.try_recv() {
            recus.push(serde_json::from_str::<Value>(&m).unwrap());
        }
        assert_eq!(recus, envoyes);
        assert!(m80.try_recv().is_err(), "rien sur une autre map");
        // Journal UEFN et compte.
        assert_eq!(
            notifier_recus(&hub, 79, &[ch("uefn_actions")]),
            vec![json!({ "t": "uefn", "what": "journal" })]
        );
        notifier_compte(&hub, &[80]);
        let m: Value = serde_json::from_str(&m80.try_recv().unwrap()).unwrap();
        assert_eq!(m, json!({ "t": "refresh", "what": "me" }));
    }

    /// #1365 : des changements envoyés par un Forge préviennent les pages ouvertes sur la map (une tâche créée par un
    /// agent apparaît sans F5) ; un envoi entièrement refusé ne prévient personne.
    #[tokio::test]
    async fn direct_apres_envoi() {
        let (st, a, _, mid) = monde().await;
        let mut page = st.hub.subscribe(mid);
        let mut autre = st.hub.subscribe(mid + 1000);
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "tasks", "uid": "t-1365", "op": "insert", "version_de_base": 0,
                     "champs": { "number": 1, "title": "Poser le sol", "status": "todo" } }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "applique", "{r:?}");
        let m: Value = serde_json::from_str(&page.try_recv().expect("page prévenue")).unwrap();
        assert_eq!(m, json!({ "t": "refresh", "what": "tasks" }));
        assert!(page.try_recv().is_err(), "un seul message");
        assert!(autre.try_recv().is_err(), "rien sur une autre map");
        let r = envoi(
            &st,
            &a,
            mid,
            json!({ "table": "tasks", "uid": "t-1365", "op": "bidon", "version_de_base": 0, "champs": {} }),
        )
        .await
        .unwrap();
        assert_eq!(r[0]["statut"], "erreur", "{r:?}");
        assert!(page.try_recv().is_err(), "rien n'a changé");
    }

    /// #1227, critère 4 : une base vide qui reçoit catalogues et changements a la map, ses tâches, leurs sous-tâches
    /// et les agents ; rien n'est noté dans son sync_log.
    #[tokio::test]
    async fn copie_dans_une_base_vide() {
        let (st, a, _, mid) = monde().await;
        let t = tache(&st, mid, 7).await;
        let tid: i64 = sqlx::query_scalar("SELECT id FROM tasks WHERE sync_uid = ?")
            .bind(&t)
            .fetch_one(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO subtasks (task_id, title) VALUES (?, 'Tester')")
            .bind(tid)
            .execute(&st.db)
            .await
            .unwrap();
        // La tâche change après sa sous-tâche : dans le lot, le parent arrive après l'enfant.
        sqlx::query("UPDATE tasks SET title = 'Spawns posés' WHERE id = ?")
            .bind(tid)
            .execute(&st.db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO api_tokens (user_id, name, token_hash) VALUES (?, 'Agent 1', 'empreinte-agent')")
            .bind(a.id).execute(&st.db).await.unwrap();
        let Json(cat) = catalogues(
            State(st.clone()),
            session(&a),
            Query(Empreinte {
                empreinte: String::new(),
            }),
        )
        .await
        .unwrap();
        let Json(r) = tirer(
            State(st.clone()),
            session(&a),
            Path(mid),
            Query(Depuis { depuis: 0 }),
        )
        .await
        .unwrap();
        let local = crate::test_state().await;
        ecrire_catalogues(&local.db, &cat["donnees"]).await.unwrap();
        let (faits, erreurs) = appliquer_recus(&local.db, r["changements"].as_array().unwrap())
            .await
            .unwrap();
        assert!(erreurs.is_empty(), "{erreurs:?}");
        assert_eq!(faits, 2);
        let (n, titre, v): (i64, String, i64) = sqlx::query_as(
            "SELECT number, title, sync_version FROM tasks WHERE map_id = ? AND sync_uid = ?",
        )
        .bind(mid)
        .bind(&t)
        .fetch_one(&local.db)
        .await
        .unwrap();
        assert_eq!((n, titre.as_str(), v), (7, "Spawns posés", 2));
        let parent: String = sqlx::query_scalar(
            "SELECT t.sync_uid FROM subtasks s JOIN tasks t ON t.id = s.task_id",
        )
        .fetch_one(&local.db)
        .await
        .unwrap();
        assert_eq!(parent, t);
        let agent: String =
            sqlx::query_scalar("SELECT token_hash FROM api_tokens WHERE user_id = ?")
                .bind(a.id)
                .fetch_one(&local.db)
                .await
                .unwrap();
        assert_eq!(agent, "empreinte-agent");
        let pw: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
            .bind(a.id)
            .fetch_one(&local.db)
            .await
            .unwrap();
        assert_eq!(pw, "!");
        let log: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sync_log")
            .fetch_one(&local.db)
            .await
            .unwrap();
        assert_eq!(log, 0);
        // Reçu une deuxième fois : rien ne change (mise à jour, pas de doublon).
        appliquer_recus(&local.db, r["changements"].as_array().unwrap())
            .await
            .unwrap();
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM subtasks")
            .fetch_one(&local.db)
            .await
            .unwrap();
        assert_eq!(n, 1);
    }
}
