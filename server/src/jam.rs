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

pub const CODE_INVALIDE: &str =
    "Ce code n’existe pas ou n’est plus valable. Vérifiez l’orthographe.";

/// Code de jam valable maintenant (#1006) : jam allumée, même code, dans sa période, quota pas atteint.
/// Renvoie le code tel que réglé et la fin de Forge Pro offert.
pub async fn code_valable(st: &AppState, code: &str) -> Result<(String, String), AppError> {
    let r = lire(st).await?;
    let dans_les_dates: bool = sqlx::query_scalar("SELECT datetime('now') BETWEEN ? AND ?")
        .bind(&r.code_from)
        .bind(&r.code_until)
        .fetch_one(&st.db)
        .await?;
    if !r.active || !code.trim().eq_ignore_ascii_case(&r.code) || !dans_les_dates {
        return Err(bad(CODE_INVALIDE));
    }
    if let Some(max) = r.max_uses {
        if utilisations(st, &r.code).await? >= max {
            return Err(bad("Ce code a atteint son nombre d’utilisations."));
        }
    }
    Ok((r.code, r.pro_until))
}

/// Après la création d'un compte avec un code de jam : Forge Pro offert jusqu'à la date réglée (#1006).
/// `trial_until` suffit : passé cette date, le compte est en version gratuite, sans rien perdre.
pub async fn appliquer(
    st: &AppState,
    uid: i64,
    code: &str,
    pro_until: &str,
) -> Result<(), AppError> {
    sqlx::query("UPDATE users SET trial_until = ?, acces_jam = ? WHERE id = ?")
        .bind(pro_until)
        .bind(code)
        .bind(uid)
        .execute(&st.db)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct CodeIn {
    pub code: String,
}

/// `POST /api/jam/code` (public) : vérifie le code sur la page /jam, avant l'inscription.
pub async fn verifier_code(
    State(st): State<AppState>,
    crate::security::ClientIp(ip): crate::security::ClientIp,
    Json(b): Json<CodeIn>,
) -> ApiResult<Value> {
    crate::auth::rate_limit(&st, &format!("ip:jam:{ip}"))?;
    let (code, pro_until) = code_valable(&st, &b.code).await?;
    Ok(Json(
        json!({ "ok": true, "code": code, "pro_until": pro_until }),
    ))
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

    #[tokio::test]
    async fn code_et_forge_pro() {
        let st = crate::test_state().await;
        assert!(
            code_valable(&st, "jam27").await.is_ok(),
            "insensible à la casse"
        );
        assert!(code_valable(&st, "JAM26").await.is_err());
        // Forge Pro offert jusqu'à la date, puis version gratuite sans rien perdre.
        let uid: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ('j@exemple.fr', 'J', 'x') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let pro = |st: AppState| async move {
            let n: i64 = sqlx::query_scalar(crate::sql!(
                "SELECT COUNT(*) FROM users u WHERE u.id = ? AND {}",
                crate::billing::SQL_PRO
            ))
            .bind(uid)
            .fetch_one(&st.db)
            .await
            .unwrap();
            n == 1
        };
        appliquer(&st, uid, "JAM27", "2999-01-01 00:00:00")
            .await
            .unwrap();
        assert!(pro(st.clone()).await);
        sqlx::query("UPDATE users SET trial_until = '2000-01-01 00:00:00' WHERE id = ?")
            .bind(uid)
            .execute(&st.db)
            .await
            .unwrap();
        assert!(!pro(st.clone()).await, "après la date : version gratuite");
        let gardé: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = ?")
            .bind(uid)
            .fetch_one(&st.db)
            .await
            .unwrap();
        assert_eq!(gardé, 1);
        // Quota atteint, période passée, jam éteinte : refusé.
        sqlx::query("UPDATE jam SET max_uses = 1")
            .execute(&st.db)
            .await
            .unwrap();
        assert!(code_valable(&st, "JAM27").await.is_err(), "quota");
        sqlx::query("UPDATE jam SET max_uses = NULL, code_until = '2001-01-01 00:00:00', code_from = '2000-01-01 00:00:00'").execute(&st.db).await.unwrap();
        assert!(code_valable(&st, "JAM27").await.is_err(), "hors dates");
        sqlx::query("UPDATE jam SET code_until = '2999-01-01 00:00:00', active = 0")
            .execute(&st.db)
            .await
            .unwrap();
        assert!(code_valable(&st, "JAM27").await.is_err(), "éteinte");
    }
}
