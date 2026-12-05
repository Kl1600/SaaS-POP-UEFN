//! Game Jam (#1013) : réglages et interrupteur, pour retirer la jam d'un clic sans rien casser.
//!
//! Une seule ligne dans la table `jam`. Éteinte : `/api/jam` répond `active: false`, la page /jam renvoie à l'accueil,
//! le lien du menu de la vitrine disparaît et le code est refusé (#1006). Les comptes déjà créés gardent leur Forge Pro
//! jusqu'à `pro_until` (c'est une date sur le compte, pas un lien avec la jam).

use crate::{
    auth::AuthUser,
    error::{bad, ApiResult, AppError},
    AppState,
};
use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Debug, Clone, sqlx::FromRow)]
pub struct Reglages {
    pub active: bool,
    pub code: String,
    pub jam_start: String,
    pub code_from: String,
    pub code_until: String,
    pub pro_until: String,
    pub max_uses: Option<i64>,
}

pub async fn lire(st: &AppState) -> Result<Reglages, AppError> {
    Ok(sqlx::query_as::<_, Reglages>(
        "SELECT active, code, jam_start, code_from, code_until, pro_until, max_uses FROM jam WHERE id = 1",
    )
    .fetch_one(&st.db)
    .await?)
}

/// Codes déjà utilisés à l'inscription (#1006).
pub async fn utilisations(st: &AppState, code: &str) -> Result<i64, AppError> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE acces_jam = ?")
            .bind(code)
            .fetch_one(&st.db)
            .await?,
    )
}

/// `GET /api/jam` (public) : ce que la vitrine affiche. Éteinte, seulement `active: false`.
pub async fn etat(State(st): State<AppState>) -> ApiResult<Value> {
    let r = lire(&st).await?;
    if !r.active {
        return Ok(Json(json!({ "active": false })));
    }
    Ok(Json(json!({
        "active": true, "code": r.code, "jam_start": r.jam_start,
        "code_until": r.code_until, "pro_until": r.pro_until,
    })))
}

/// `GET /api/admin/jam` : les réglages et le nombre d'utilisations du code.
pub async fn admin_lire(State(st): State<AppState>, u: AuthUser) -> ApiResult<Value> {
    crate::security::require_admin(&st, &u).await?;
    let r = lire(&st).await?;
    let n = utilisations(&st, &r.code).await?;
    Ok(Json(json!({ "reglages": r, "utilisations": n })))
}

/// Date au format de SQLite (`AAAA-MM-JJ HH:MM:SS`) ; une date seule vaut minuit.
fn date(champ: &str, v: &str) -> Result<String, AppError> {
    let v = v.trim().replace('T', " ");
    let v = if v.len() == 10 {
        format!("{v} 00:00:00")
    } else if v.len() == 16 {
        format!("{v}:00")
    } else {
        v
    };
    chrono::NaiveDateTime::parse_from_str(&v, "%Y-%m-%d %H:%M:%S")
        .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
        .map_err(|_| bad(format!("« {champ} » : date invalide (AAAA-MM-JJ HH:MM).")))
}

/// Contrôle des réglages envoyés par un admin. Fonction pure, testée.
pub fn verifier(b: &Reglages) -> Result<Reglages, AppError> {
    let code = b.code.trim().to_uppercase();
    if code.len() < 3
        || code.len() > 30
        || !code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(bad(
            "Le code doit faire 3 à 30 caractères : lettres, chiffres, - et _.",
        ));
    }
    let r = Reglages {
        active: b.active,
        code,
        jam_start: date("Début de la jam", &b.jam_start)?,
        code_from: date("Code valable à partir du", &b.code_from)?,
        code_until: date("Code valable jusqu’au", &b.code_until)?,
        pro_until: date("Forge Pro offert jusqu’au", &b.pro_until)?,
        max_uses: b.max_uses,
    };
    if r.code_from >= r.code_until {
        return Err(bad("Le code doit commencer avant sa date de fin."));
    }
    if r.pro_until < r.code_until {
        return Err(bad(
            "Forge Pro offert doit durer au moins jusqu’à la fin du code.",
        ));
    }
    if r.max_uses.is_some_and(|n| !(1..=100_000).contains(&n)) {
        return Err(bad("Utilisations maximum : entre 1 et 100 000."));
    }
    Ok(r)
}

/// `PUT /api/admin/jam` : allume, éteint et règle la jam.
pub async fn admin_ecrire(
    State(st): State<AppState>,
    u: AuthUser,
    Json(b): Json<Reglages>,
) -> ApiResult<Value> {
    crate::security::require_admin(&st, &u).await?;
    let r = verifier(&b)?;
    sqlx::query(
        "UPDATE jam SET active = ?, code = ?, jam_start = ?, code_from = ?, code_until = ?, pro_until = ?, max_uses = ?, updated_at = datetime('now') WHERE id = 1",
    )
    .bind(r.active)
    .bind(&r.code)
    .bind(&r.jam_start)
    .bind(&r.code_from)
    .bind(&r.code_until)
    .bind(&r.pro_until)
    .bind(r.max_uses)
    .execute(&st.db)
    .await?;
    let quoi = if r.active {
        "jam_allumée"
    } else {
        "jam_éteinte"
    };
    crate::security::audit(&st, Some(u.id), quoi, &r.code, "").await;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Reglages {
        Reglages {
            active: true,
            code: "jam27".into(),
            jam_start: "2027-01-25".into(),
            code_from: "2026-12-05 00:00".into(),
            code_until: "2027-01-31 23:59:59".into(),
            pro_until: "2027-02-07T23:59".into(),
            max_uses: Some(500),
        }
    }

    #[test]
    fn reglages_controles() {
        let r = verifier(&base()).unwrap();
        assert_eq!(
            (r.code.as_str(), r.jam_start.as_str(), r.pro_until.as_str()),
            ("JAM27", "2027-01-25 00:00:00", "2027-02-07 23:59:00")
        );
        let mut b = base();
        b.code = "<b>".into();
        assert!(verifier(&b).is_err());
        let mut b = base();
        b.code_until = "2026-12-01".into();
        assert!(verifier(&b).is_err(), "fin avant début");
        let mut b = base();
        b.pro_until = "2027-01-01".into();
        assert!(verifier(&b).is_err(), "Pro plus court que le code");
        let mut b = base();
        b.jam_start = "demain".into();
        assert!(verifier(&b).is_err());
        let mut b = base();
        b.max_uses = Some(0);
        assert!(verifier(&b).is_err());
    }

    #[tokio::test]
    async fn interrupteur() {
        let st = crate::test_state().await;
        // Par défaut : allumée, avec JAM27.
        let Json(v) = etat(State(st.clone())).await.unwrap();
        assert_eq!(
            (v["active"].as_bool(), v["code"].as_str()),
            (Some(true), Some("JAM27"))
        );
        // Éteinte : plus rien d'autre n'est donné.
        sqlx::query("UPDATE jam SET active = 0")
            .execute(&st.db)
            .await
            .unwrap();
        let Json(v) = etat(State(st.clone())).await.unwrap();
        assert_eq!(v, json!({ "active": false }));
        // Un compte non admin ne lit ni n'écrit les réglages.
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('lea@exemple.fr', 'Léa', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let u = AuthUser {
            id: uid,
            email: "lea@exemple.fr".into(),
            name: "Léa".into(),
            sid: String::new(),
        };
        assert!(admin_lire(State(st.clone()), u.clone()).await.is_err());
        assert!(admin_ecrire(State(st), u, Json(base())).await.is_err());
    }
}
