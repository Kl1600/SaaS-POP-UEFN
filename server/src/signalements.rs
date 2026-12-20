//! Signalements des testeurs (#1343) : « Signaler un problème » dans POP Forge envoie au VPS ce qui s'est passé, une
//! capture facultative, les dernières lignes du journal de Forge si le testeur l'accepte, la version de Forge, l'écran
//! ouvert et la map. Les administrateurs de POP les lisent dans l'administration du site (onglet « Signalements »).
use crate::{
    auth::{hit, AuthUser},
    error::{bad, ApiResult, AppError},
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

/// Texte du signalement, en caractères.
const TEXTE_MAX: usize = 4000;
/// Capture : data URL d'image, réduite par Forge avant l'envoi.
const CAPTURE_MAX: usize = 1_500_000;
/// Journal : dernières lignes du journal de Forge (déjà filtré des jetons par Forge, #597).
const JOURNAL_MAX: usize = 200_000;
/// Signalements par compte et par heure.
const PAR_HEURE: u32 = 10;

#[derive(Deserialize)]
pub struct SignalementIn {
    texte: String,
    #[serde(default)]
    capture: Option<String>,
    #[serde(default)]
    journal: Option<String>,
    #[serde(default)]
    version: String,
    #[serde(default)]
    ecran: String,
    #[serde(default)]
    map_id: Option<i64>,
}

/// Coupe `s` à `n` caractères (version, écran : informations d'appoint, jamais refusées pour leur longueur).
fn couper(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}

/// POST /api/signalements : un compte connecté signale un problème.
pub async fn envoyer(
    State(st): State<AppState>,
    u: AuthUser,
    Json(b): Json<SignalementIn>,
) -> ApiResult<Value> {
    let texte = b.texte.trim();
    if texte.is_empty() {
        return Err(bad("Décrivez le problème en quelques mots."));
    }
    if texte.chars().count() > TEXTE_MAX {
        return Err(bad(format!(
            "Texte trop long : {TEXTE_MAX} caractères au plus."
        )));
    }
    let capture = b.capture.filter(|c| !c.is_empty());
    if let Some(c) = &capture {
        if !c.starts_with("data:image/") {
            return Err(bad("La capture doit être une image."));
        }
        if c.len() > CAPTURE_MAX {
            return Err(bad(
                "Capture trop lourde : réduisez-la ou envoyez-en une plus petite.",
            ));
        }
    }
    let journal = b.journal.filter(|j| !j.trim().is_empty());
    if journal.as_ref().is_some_and(|j| j.len() > JOURNAL_MAX) {
        return Err(bad("Journal trop long."));
    }
    if !hit(
        &st,
        &format!("signalement:{}", u.id),
        PAR_HEURE,
        Duration::from_secs(3600),
    ) {
        return Err(AppError::TooManyMsg(
            "Trop de signalements en une heure : réessayez plus tard.".into(),
        ));
    }
    // La map n'est gardée que si le testeur y a accès : on ne relie jamais un signalement à la map d'un autre studio.
    let map_id = match b.map_id {
        Some(m) => crate::access::map_ctx(&st, &u, m)
            .await
            .ok()
            .map(|c| c.map_id),
        None => None,
    };
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO signalements (user_id, texte, capture, journal, version, ecran, map_id) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(u.id)
    .bind(texte)
    .bind(&capture)
    .bind(&journal)
    .bind(couper(&b.version, 40))
    .bind(couper(&b.ecran, 120))
    .bind(map_id)
    .fetch_one(&st.db)
    .await?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
pub struct ListeQ {
    /// `nouveau`, `traite` ou `tous` (par défaut : `nouveau`).
    etat: Option<String>,
}

/// GET /api/admin/signalements : les signalements, le plus récent d'abord (sans la capture ni le journal).
pub async fn liste(
    State(st): State<AppState>,
    u: AuthUser,
    Query(q): Query<ListeQ>,
) -> ApiResult<Value> {
    crate::security::require_admin(&st, &u).await?;
    let etat = q.etat.unwrap_or_else(|| "nouveau".into());
    let rows: Vec<(i64, String, String, String, String, String, Option<i64>, Option<String>, String, String, i64, i64)> = sqlx::query_as(
        "SELECT s.id, s.texte, s.version, s.ecran, s.etat, s.created_at, s.map_id, m.name, us.email, us.name,
                s.capture IS NOT NULL, s.journal IS NOT NULL
         FROM signalements s JOIN users us ON us.id = s.user_id LEFT JOIN maps m ON m.id = s.map_id
         WHERE (? = 'tous' OR s.etat = ?) ORDER BY s.created_at DESC, s.id DESC LIMIT 500",
    )
    .bind(&etat)
    .bind(&etat)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!(rows
        .into_iter()
        .map(|r| json!({
            "id": r.0, "texte": r.1, "version": r.2, "ecran": r.3, "etat": r.4, "created_at": r.5,
            "map_id": r.6, "map": r.7, "email": r.8, "nom": r.9, "capture": r.10 == 1, "journal": r.11 == 1,
        }))
        .collect::<Vec<_>>())))
}

/// GET /api/admin/signalements/{id} : la capture et le journal d'un signalement.
pub async fn detail(
    State(st): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Value> {
    crate::security::require_admin(&st, &u).await?;
    let (capture, journal): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT capture, journal FROM signalements WHERE id = ?")
            .bind(id)
            .fetch_optional(&st.db)
            .await?
            .ok_or(AppError::NotFound)?;
    Ok(Json(
        json!({ "id": id, "capture": capture, "journal": journal }),
    ))
}

#[derive(Deserialize)]
pub struct EtatIn {
    etat: String,
}

/// POST /api/admin/signalements/{id}/etat : « nouveau » ou « traite ».
pub async fn changer_etat(
    State(st): State<AppState>,
    u: AuthUser,
    Path(id): Path<i64>,
    Json(b): Json<EtatIn>,
) -> ApiResult<Value> {
    crate::security::require_admin(&st, &u).await?;
    if b.etat != "nouveau" && b.etat != "traite" {
        return Err(bad("État inconnu."));
    }
    let n = sqlx::query("UPDATE signalements SET etat = ? WHERE id = ?")
        .bind(&b.etat)
        .bind(id)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    crate::security::audit(
        &st,
        Some(u.id),
        "admin_signalement",
        &format!("n° {id} : {}", b.etat),
        "",
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn compte(st: &AppState, email: &str, admin: bool) -> AuthUser {
        let id: i64 = sqlx::query_scalar("INSERT INTO users (email, name, password_hash, is_admin, email_verified_at) VALUES (?, ?, 'x', ?, datetime('now')) RETURNING id")
            .bind(email).bind(email).bind(admin as i64).fetch_one(&st.db).await.unwrap();
        let sid = format!("session-{id}");
        // Session d'admin déverrouillée (mot de passe confirmé il y a peu).
        sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at, sudo_until) VALUES (?, ?, datetime('now', '+1 day'), datetime('now', '+10 minutes'))")
            .bind(&sid).bind(id).execute(&st.db).await.unwrap();
        AuthUser {
            id,
            email: email.into(),
            name: email.into(),
            sid,
        }
    }

    fn corps(v: Value) -> Json<SignalementIn> {
        Json(serde_json::from_value(v).unwrap())
    }

    /// #1343, critères 1 et 3 : un signalement arrive avec sa version, son écran, sa capture et son journal ; seul un
    /// administrateur le voit ; la map d'un autre studio n'est pas reliée.
    #[tokio::test]
    async fn signalement_vu_par_l_admin_seulement() {
        let st = crate::test_state().await;
        let testeur = compte(&st, "testeur@exemple.com", false).await;
        let chef = compte(&st, "chef@exemple.com", true).await;
        let autre = compte(&st, "autre@exemple.com", false).await;
        let studio: i64 =
            sqlx::query_scalar("INSERT INTO studios (name) VALUES ('Studio') RETURNING id")
                .fetch_one(&st.db)
                .await
                .unwrap();
        sqlx::query("INSERT INTO memberships (studio_id, user_id, role) VALUES (?, ?, 'owner')")
            .bind(studio)
            .bind(testeur.id)
            .execute(&st.db)
            .await
            .unwrap();
        let map: i64 = sqlx::query_scalar(
            "INSERT INTO maps (studio_id, name) VALUES (?, 'Map du testeur') RETURNING id",
        )
        .bind(studio)
        .fetch_one(&st.db)
        .await
        .unwrap();

        let Json(r) = envoyer(
            State(st.clone()),
            testeur.clone(),
            corps(json!({
                "texte": "  L'agent ne répond plus après « Nouvelle session ».  ",
                "capture": "data:image/png;base64,iVBORw0KGgo=",
                "journal": "12:00 agent 3 · nouvelle conversation",
                "version": "0.3.121", "ecran": "studio", "map_id": map,
            })),
        )
        .await
        .unwrap();
        let id = r["id"].as_i64().unwrap();
        // Map d'un studio dont l'auteur n'est pas membre : le signalement part, sans la map.
        envoyer(
            State(st.clone()),
            autre.clone(),
            corps(json!({ "texte": "Autre", "map_id": map })),
        )
        .await
        .unwrap();

        assert!(matches!(
            liste(
                State(st.clone()),
                testeur.clone(),
                Query(ListeQ { etat: None })
            )
            .await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            detail(State(st.clone()), testeur.clone(), Path(id)).await,
            Err(AppError::Forbidden)
        ));

        let Json(l) = liste(
            State(st.clone()),
            chef.clone(),
            Query(ListeQ { etat: None }),
        )
        .await
        .unwrap();
        let l = l.as_array().unwrap();
        assert_eq!(l.len(), 2);
        let s = l.iter().find(|s| s["id"] == id).unwrap();
        assert_eq!(
            s["texte"],
            "L'agent ne répond plus après « Nouvelle session »."
        );
        assert_eq!(s["version"], "0.3.121");
        assert_eq!(s["ecran"], "studio");
        assert_eq!(s["map"], "Map du testeur");
        assert_eq!(s["email"], "testeur@exemple.com");
        assert_eq!(
            (s["capture"].as_bool(), s["journal"].as_bool()),
            (Some(true), Some(true))
        );
        let a = l.iter().find(|s| s["id"] != id).unwrap();
        assert!(a["map_id"].is_null(), "map d'un autre studio reliée : {a}");

        let Json(d) = detail(State(st.clone()), chef.clone(), Path(id))
            .await
            .unwrap();
        assert_eq!(d["capture"], "data:image/png;base64,iVBORw0KGgo=");
        assert_eq!(d["journal"], "12:00 agent 3 · nouvelle conversation");

        changer_etat(
            State(st.clone()),
            chef.clone(),
            Path(id),
            Json(EtatIn {
                etat: "traite".into(),
            }),
        )
        .await
        .unwrap();
        let Json(l) = liste(
            State(st.clone()),
            chef.clone(),
            Query(ListeQ { etat: None }),
        )
        .await
        .unwrap();
        assert_eq!(
            l.as_array().unwrap().len(),
            1,
            "un signalement traité ne reste pas dans « nouveau »"
        );
        let Json(l) = liste(
            State(st.clone()),
            chef.clone(),
            Query(ListeQ {
                etat: Some("tous".into()),
            }),
        )
        .await
        .unwrap();
        assert_eq!(l.as_array().unwrap().len(), 2);
        assert!(changer_etat(
            State(st.clone()),
            chef.clone(),
            Path(id),
            Json(EtatIn {
                etat: "supprime".into()
            })
        )
        .await
        .is_err());
    }

    /// #1343, critère 2 : texte vide ou trop long, capture qui n'est pas une image ou trop lourde, trop d'envois.
    #[tokio::test]
    async fn signalement_refuse() {
        let st = crate::test_state().await;
        let u = compte(&st, "refus@exemple.com", false).await;
        let refus = |v: Value| {
            let st = st.clone();
            let u = u.clone();
            async move { envoyer(State(st), u, corps(v)).await.is_err() }
        };
        assert!(refus(json!({ "texte": "   " })).await);
        assert!(refus(json!({ "texte": "x".repeat(TEXTE_MAX + 1) })).await);
        assert!(refus(json!({ "texte": "ok", "capture": "javascript:alert(1)" })).await);
        assert!(refus(json!({ "texte": "ok", "capture": format!("data:image/png;base64,{}", "A".repeat(CAPTURE_MAX)) })).await);
        assert!(refus(json!({ "texte": "ok", "journal": "j".repeat(JOURNAL_MAX + 1) })).await);
        for _ in 0..PAR_HEURE {
            assert!(!refus(json!({ "texte": "ok" })).await);
        }
        assert!(
            refus(json!({ "texte": "un de trop" })).await,
            "limite par heure"
        );
    }
}
