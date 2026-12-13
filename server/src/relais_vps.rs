//! Relais des routes VPS par le serveur local de POP Forge (#1289, `KB/ARCHI-FORGE-INTERFACE.md` §2, §3, §8).
//!
//! Dans Forge, l'interface appelle `/api/...` sur le serveur local. Chaque route est classée :
//! - [`Classe::Local`] : servie par le serveur local (données copiées dans Forge) ;
//! - [`Classe::Vps`] : relayée au VPS avec la session VPS que tient Forge ; hors ligne, 503 « Hors ligne » ;
//! - [`Classe::Mixte`] : lecture relayée au VPS quand il répond, sinon servie en local avec ce qu'il y a ;
//! - [`Classe::Navigateur`] : pages du site (compte, abonnement, admin, inscription), refusées dans Forge ;
//! - [`Classe::LocalPuisVps`] : préférences du compte (#1290), écrites dans Forge puis envoyées au VPS ; hors ligne,
//!   gardées « en attente » (`compte_local`) jusqu'à leur envoi.
//!
//! Une route relayée demande une session locale valide (sauf la connexion) : un programme du PC ne peut pas se servir
//! de la session VPS de Forge en appelant 127.0.0.1. La réponse du VPS revient telle quelle, sans `Set-Cookie`.
use crate::{auth, AppState};
use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use axum_extra::extract::cookie::CookieJar;
use serde_json::json;
use std::sync::{Arc, RwLock};

/// Cookie de session VPS que tient Forge (#1292), partagé avec le serveur local. Jamais affiché (`Debug` le masque).
#[derive(Clone, Default)]
pub struct SessionVps(pub Arc<RwLock<Option<String>>>);

impl std::fmt::Debug for SessionVps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pleine = self.0.read().map(|s| s.is_some()).unwrap_or(false);
        write!(
            f,
            "SessionVps({})",
            if pleine { "ouverte" } else { "aucune" }
        )
    }
}

impl SessionVps {
    pub fn mettre(&self, jeton: Option<String>) {
        if let Ok(mut s) = self.0.write() {
            *s = jeton;
        }
    }

    fn lire(&self) -> Option<String> {
        self.0.read().ok().and_then(|s| s.clone())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classe {
    Local,
    Vps,
    Mixte,
    Navigateur,
    LocalPuisVps,
}

/// Familles `/api/maps/{mid}/…` qui demandent le VPS (lancement, argent, équipe, messages, agents…).
const MAP_VPS: &[&str] = &[
    "move",
    "ping",
    "faisabilite",
    "checks",
    "tenue",
    "launch-steps",
    "playtests",
    "churn",
    "discover",
    "private-stats",
    "island",
    "revenues",
    "money",
    "share-rules",
    "statements",
    "offers",
    "agents",
    "resumes",
    "miniatures",
    "plan",
];

/// Classe d'une requête (annexe §8 de `KB/ARCHI-FORGE-INTERFACE.md`). Une route non listée est locale.
pub fn classe(m: &Method, chemin: &str) -> Classe {
    use Classe::*;
    let s: Vec<&str> = chemin.split('/').filter(|x| !x.is_empty()).collect();
    let lecture = m == Method::GET || m == Method::HEAD;
    match s.as_slice() {
        ["oauth", ..] | [".well-known", ..] => Navigateur,
        ["api", reste @ ..] => match reste {
            // Connexion : vérifiée par le VPS (pas de mot de passe dans Forge) ; la session locale vient de Forge.
            ["auth", "login"] => Vps,
            ["auth", "logout" | "forge-jeton" | "forge-reprise"] => Local,
            ["auth", ..]
            | ["activation", ..]
            | ["invitations", "info" | "accept"]
            | ["public", ..]
            | ["jam", ..]
            | ["legal", ..]
            | ["waitlist", ..]
            | ["oauth", ..]
            | ["nouveautes", "desabonnement"]
            | ["forge", "download"]
            | ["billing", ..]
            | ["admin", ..]
            | ["hooks", ..] => Navigateur,
            ["me"] if m == Method::DELETE => Navigateur,
            ["me", "profile" | "password" | "security" | "sessions" | "export" | "first-password"
            | "verify-email", ..] => Navigateur,
            // /api/me servi en local, préférences écrites en local puis envoyées (#1290).
            ["me", "ui-prefs" | "current-map"] if m == Method::PUT => LocalPuisVps,
            ["me"] | ["me", "ui-prefs" | "current-map"] => Local,
            ["me", "tokens"] if lecture => Local,
            ["me", ..] | ["tokens", ..] => Vps,
            ["notifications", ..]
            | ["announcement", ..]
            | ["assets", ..]
            | ["analytics", ..]
            | ["ideas", ..]
            | ["img", ..]
            | ["launch-steps", ..]
            | ["playtests", ..]
            | ["scenario-runs", ..]
            | ["invitations", ..] => Vps,
            ["scenarios", _, "runs", ..] => {
                if lecture {
                    Mixte
                } else {
                    Vps
                }
            }
            ["studios"] | ["studios", _] => {
                if lecture {
                    Local
                } else {
                    Vps
                }
            }
            ["studios", _, "link-status" | "device-configs"] => Local,
            ["studios", _, "library"] if lecture => Local,
            ["studios", _, "members" | "maps" | "creator-space"] if lecture => Mixte,
            ["studios", _, ..] => Vps,
            ["maps", _] => {
                if lecture {
                    Local
                } else {
                    Vps
                }
            }
            ["maps", _, "overview" | "search"] => Mixte,
            ["maps", _, "agents"] | ["maps", _, "agents", "activity"] if lecture => Mixte,
            ["maps", _, "resumes"] if lecture => Mixte,
            ["maps", _, "miniatures"] if lecture => Mixte,
            // Plan : seule la proposition (`plan/preview`) lit des données absentes de Forge.
            ["maps", _, "plan", "preview"] => Vps,
            ["maps", _, "plan", ..] => Local,
            ["maps", _, x, ..] if MAP_VPS.contains(x) => Vps,
            ["maps", _, "device-configs"] if !lecture => Vps,
            ["maps", _, "brief", "refs"] if m == Method::POST => Vps,
            _ => Local,
        },
        _ => Local,
    }
}

/// Ce qu'il faut au relais : le client HTTP, l'adresse du VPS, la session VPS de Forge et l'état (sessions locales).
#[derive(Clone)]
pub struct Relais {
    pub http: reqwest::Client,
    pub vps: String,
    pub session: SessionVps,
    pub st: AppState,
}

fn hors_ligne() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({ "error": "Hors ligne : cette partie de POP demande pop-uefn.com ; elle reviendra à la reconnexion." })),
    )
        .into_response()
}

/// Session locale valide (cookie de la page) ?
async fn session_locale(st: &AppState, h: &HeaderMap) -> bool {
    let jar = CookieJar::from_headers(h);
    match auth::session_token(&jar) {
        Some(t) => matches!(auth::user_from_token(st, &t).await, Ok(Some(_))),
        None => false,
    }
}

/// Envoie la requête au VPS ; `None` s'il ne répond pas.
async fn transmettre(
    r: &Relais,
    m: &Method,
    chemin: &str,
    h: &HeaderMap,
    corps: &[u8],
) -> Option<Response> {
    let url = format!("{}{chemin}", r.vps.trim_end_matches('/'));
    let mut req = r
        .http
        .request(m.clone(), url)
        .header("x-pop", "1")
        .body(corps.to_vec());
    for n in ["content-type", "accept"] {
        if let Some(v) = h.get(n) {
            req = req.header(n, v.as_bytes());
        }
    }
    if let Some(jeton) = r.session.lire() {
        let nom = auth::cookie_name(r.vps.starts_with("https://"));
        req = req.header("cookie", format!("{nom}={jeton}"));
    }
    let rep = req.send().await.ok()?;
    let code = StatusCode::from_u16(rep.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut entetes = HeaderMap::new();
    // Jamais de Set-Cookie : le cookie du VPS reste à Forge.
    for n in ["content-type", "content-disposition", "cache-control"] {
        if let Some(v) = rep.headers().get(n) {
            if let Ok(v) = HeaderValue::from_bytes(v.as_bytes()) {
                entetes.insert(n, v);
            }
        }
    }
    let corps = rep.bytes().await.ok()?;
    Some((code, entetes, corps).into_response())
}

/// Couche du mode `Local` : sert, relaie ou refuse chaque requête selon sa [`Classe`].
pub async fn relayer(State(r): State<Relais>, req: Request, next: Next) -> Response {
    let m = req.method().clone();
    let chemin = req
        .uri()
        .path_and_query()
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| req.uri().path().to_string());
    match classe(&m, req.uri().path()) {
        Classe::Local => next.run(req).await,
        Classe::LocalPuisVps => local_puis_vps(&r, req, next).await,
        Classe::Navigateur => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Cette page est sur pop-uefn.com, pas dans POP Forge." })),
        )
            .into_response(),
        c @ (Classe::Vps | Classe::Mixte) => {
            let connexion = req.uri().path() == "/api/auth/login";
            if !connexion && !session_locale(&r.st, req.headers()).await {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": "Non connecté." })),
                )
                    .into_response();
            }
            let (parts, corps) = req.into_parts();
            let Ok(corps) = to_bytes(corps, 16 * 1024 * 1024).await else {
                return (
                    StatusCode::PAYLOAD_TOO_LARGE,
                    Json(json!({ "error": "Requête trop grosse." })),
                )
                    .into_response();
            };
            let relayee = if connexion || r.session.lire().is_some() {
                transmettre(&r, &m, &chemin, &parts.headers, &corps).await
            } else {
                None
            };
            match (relayee, c) {
                (Some(rep), _) => rep,
                // Lecture mixte sans VPS : ce que la copie locale sait.
                (None, Classe::Mixte) => {
                    next.run(Request::from_parts(parts, Body::from(corps)))
                        .await
                }
                (None, _) => hors_ligne(),
            }
        }
    }
}

/// Préférence du compte (#1290) : écrite dans Forge, puis envoyée au VPS ; si l'envoi échoue, gardée en attente
/// (`compte_local`, clé `attente:<chemin>`), et les catalogues ne l'écrasent pas.
async fn local_puis_vps(r: &Relais, req: Request, next: Next) -> Response {
    let m = req.method().clone();
    let chemin = req.uri().path().to_string();
    let (parts, corps) = req.into_parts();
    let Ok(corps) = to_bytes(corps, 1024 * 1024).await else {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({ "error": "Requête trop grosse." })),
        )
            .into_response();
    };
    let h = parts.headers.clone();
    let rep = next
        .run(Request::from_parts(parts, Body::from(corps.clone())))
        .await;
    if !rep.status().is_success() {
        return rep;
    }
    let envoyee = match r.session.lire() {
        Some(_) => transmettre(r, &m, &chemin, &h, &corps)
            .await
            .is_some_and(|x| x.status().is_success()),
        None => false,
    };
    let cle = format!("attente:{chemin}");
    let _ = if envoyee {
        sqlx::query("DELETE FROM compte_local WHERE cle = ?")
            .bind(&cle)
            .execute(&r.st.db)
            .await
    } else {
        sqlx::query("INSERT OR REPLACE INTO compte_local (cle, valeur) VALUES (?, ?)")
            .bind(&cle)
            .bind(String::from_utf8_lossy(&corps).to_string())
            .execute(&r.st.db)
            .await
    };
    rep
}

/// Préférences du compte écrites dans Forge et pas encore envoyées (chemin, corps JSON), pour les renvoyer au VPS à la
/// reconnexion (#1292).
pub async fn en_attente(db: &sqlx::SqlitePool) -> Result<Vec<(String, String)>, sqlx::Error> {
    let l: Vec<(String, String)> =
        sqlx::query_as("SELECT cle, valeur FROM compte_local WHERE cle LIKE 'attente:%'")
            .fetch_all(db)
            .await?;
    Ok(l.into_iter()
        .map(|(c, v)| (c.trim_start_matches("attente:").to_string(), v))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Classe::*;

    fn c(m: &str, p: &str) -> Classe {
        classe(&Method::from_bytes(m.as_bytes()).unwrap(), p)
    }

    /// #1289, critère 3 : chaque famille de l'annexe §8 a la classe de l'étude.
    #[test]
    fn classement_de_l_annexe() {
        let attendu = [
            // NAVIGATEUR
            ("POST", "/api/auth/register", Navigateur),
            ("GET", "/api/auth/google/start", Navigateur),
            ("POST", "/api/auth/forgot", Navigateur),
            ("POST", "/api/activation", Navigateur),
            ("POST", "/api/invitations/accept", Navigateur),
            ("GET", "/api/public/pages/abc", Navigateur),
            ("GET", "/api/jam", Navigateur),
            ("GET", "/api/legal", Navigateur),
            ("POST", "/api/waitlist", Navigateur),
            ("GET", "/api/oauth/authorize", Navigateur),
            ("POST", "/api/nouveautes/desabonnement", Navigateur),
            ("GET", "/api/forge/download", Navigateur),
            ("POST", "/api/billing/checkout", Navigateur),
            ("GET", "/api/admin/overview", Navigateur),
            ("POST", "/api/hooks/stripe", Navigateur),
            ("DELETE", "/api/me", Navigateur),
            ("POST", "/api/me/password", Navigateur),
            ("GET", "/api/me/security", Navigateur),
            ("GET", "/api/me/export", Navigateur),
            ("GET", "/oauth/authorize", Navigateur),
            // LOCAL
            ("POST", "/api/auth/forge-reprise", Local),
            ("POST", "/api/auth/logout", Local),
            ("GET", "/api/me", Local),
            ("PUT", "/api/me/ui-prefs", LocalPuisVps),
            ("PUT", "/api/me/current-map", LocalPuisVps),
            ("GET", "/api/me/tokens", Local),
            ("GET", "/api/maps/79", Local),
            ("GET", "/api/maps/79/tasks", Local),
            ("POST", "/api/maps/79/tasks", Local),
            ("PATCH", "/api/tasks/12", Local),
            ("POST", "/api/tasks/12/status", Local),
            ("PATCH", "/api/subtasks/3", Local),
            ("POST", "/api/deleted-tasks/3/restore", Local),
            ("GET", "/api/maps/79/pages", Local),
            ("PATCH", "/api/pages/4", Local),
            ("POST", "/api/comments/5/resolve", Local),
            ("GET", "/api/page-templates", Local),
            ("GET", "/api/maps/79/boards", Local),
            ("PATCH", "/api/boards/2", Local),
            ("POST", "/api/maps/79/milestones", Local),
            ("PATCH", "/api/milestones/2", Local),
            ("POST", "/api/maps/79/plan/apply", Local),
            ("GET", "/api/maps/79/plan/timeline", Local),
            ("GET", "/api/maps/79/seasons", Local),
            ("GET", "/api/maps/79/lancement", Local),
            ("GET", "/api/maps/79/fil", Local),
            ("GET", "/api/maps/79/scenarios", Local),
            ("PUT", "/api/scenarios/4", Local),
            ("GET", "/api/maps/79/questions", Local),
            ("GET", "/api/maps/79/guide", Local),
            ("GET", "/api/maps/79/diagnostic", Local),
            ("GET", "/api/maps/79/build", Local),
            ("GET", "/api/maps/79/uefn", Local),
            ("POST", "/api/maps/79/uefn/action", Local),
            ("POST", "/api/uefn-actions/9/undo", Local),
            ("POST", "/api/approvals/9/ok", Local),
            ("GET", "/api/maps/79/plan2d", Local),
            ("GET", "/api/maps/79/verse/files", Local),
            ("GET", "/api/maps/79/brief", Local),
            ("DELETE", "/api/maps/79/brief/refs/3", Local),
            ("GET", "/api/kits", Local),
            ("GET", "/api/library/3", Local),
            ("GET", "/api/studios/3/library", Local),
            ("GET", "/api/studios/3/link-status", Local),
            ("GET", "/api/studios/3/device-configs", Local),
            ("GET", "/api/maps/79/relay", Local),
            ("DELETE", "/api/relay-devices/2", Local),
            ("GET", "/api/maps/79/ws", Local),
            ("GET", "/api/maps/79/audit", Local),
            ("GET", "/api/maps/79/level-checks", Local),
            ("GET", "/api/maps/79/people", Local),
            ("GET", "/api/maps/79/report", Local),
            ("POST", "/api/maps/79/retours/analyse", Local),
            ("GET", "/api/sync/catalogues", Local),
            ("POST", "/mcp", Local),
            // VPS
            ("POST", "/api/auth/login", Vps),
            ("POST", "/api/me/tokens", Vps),
            ("GET", "/api/me/a-ranger", Vps),
            ("PUT", "/api/me/creator-space", Vps),
            ("GET", "/api/me/assets", Vps),
            ("DELETE", "/api/tokens/4", Vps),
            ("GET", "/api/notifications", Vps),
            ("POST", "/api/announcement/2/dismiss", Vps),
            ("GET", "/api/assets/3/download", Vps),
            ("GET", "/api/analytics/market", Vps),
            ("GET", "/api/ideas", Vps),
            ("GET", "/api/img", Vps),
            ("PATCH", "/api/launch-steps/2", Vps),
            ("POST", "/api/playtests/2/feedback", Vps),
            ("POST", "/api/scenario-runs/2/finish", Vps),
            ("DELETE", "/api/invitations/4", Vps),
            ("POST", "/api/studios", Vps),
            ("PATCH", "/api/studios/3", Vps),
            ("PATCH", "/api/studios/3/members/7", Vps),
            ("POST", "/api/studios/3/invitations", Vps),
            ("POST", "/api/studios/3/leave", Vps),
            ("POST", "/api/studios/3/maps", Vps),
            ("GET", "/api/studios/3/integrations", Vps),
            ("POST", "/api/studios/3/relay/code", Vps),
            ("POST", "/api/studios/3/library", Vps),
            ("PUT", "/api/studios/3/creator-space", Vps),
            ("GET", "/api/studios/3/tiktok", Vps),
            ("PATCH", "/api/maps/79", Vps),
            ("DELETE", "/api/maps/79", Vps),
            ("POST", "/api/maps/79/move", Vps),
            ("POST", "/api/maps/79/ping", Vps),
            ("GET", "/api/maps/79/faisabilite", Vps),
            ("GET", "/api/maps/79/checks", Vps),
            ("GET", "/api/maps/79/tenue", Vps),
            ("GET", "/api/maps/79/launch-steps", Vps),
            ("GET", "/api/maps/79/playtests", Vps),
            ("GET", "/api/maps/79/discover", Vps),
            ("GET", "/api/maps/79/private-stats", Vps),
            ("PUT", "/api/maps/79/island", Vps),
            ("GET", "/api/maps/79/revenues", Vps),
            ("GET", "/api/maps/79/money/estimate", Vps),
            ("GET", "/api/maps/79/share-rules", Vps),
            ("GET", "/api/maps/79/statements", Vps),
            ("POST", "/api/maps/79/agents/5/mode", Vps),
            ("GET", "/api/maps/79/agents/5/messages", Vps),
            ("GET", "/api/maps/79/agents/courrier", Vps),
            ("POST", "/api/maps/79/agents/5/assign", Vps),
            ("POST", "/api/maps/79/plan/preview", Vps),
            ("POST", "/api/maps/79/device-configs", Vps),
            ("POST", "/api/maps/79/brief/refs", Vps),
            ("POST", "/api/maps/79/miniatures/demandes", Vps),
            ("POST", "/api/scenarios/4/runs", Vps),
            // MIXTE (lectures)
            ("GET", "/api/studios/3/members", Mixte),
            ("GET", "/api/studios/3/maps", Mixte),
            ("GET", "/api/studios/3/creator-space", Mixte),
            ("GET", "/api/maps/79/overview", Mixte),
            ("GET", "/api/maps/79/search", Mixte),
            ("GET", "/api/maps/79/agents", Mixte),
            ("GET", "/api/maps/79/agents/activity", Mixte),
            ("GET", "/api/maps/79/resumes", Mixte),
            ("GET", "/api/maps/79/miniatures", Mixte),
            ("GET", "/api/scenarios/4/runs", Mixte),
        ];
        for (m, p, cl) in attendu {
            assert_eq!(c(m, p), cl, "{m} {p}");
        }
    }

    #[test]
    fn session_vps_jamais_affichee() {
        let s = SessionVps::default();
        s.mettre(Some("jeton-secret".into()));
        assert_eq!(format!("{s:?}"), "SessionVps(ouverte)");
    }
}
