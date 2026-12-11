//! MCP local de Forge (#1205, `KB/ARCHI-FORGE-LOCAL.md` §8 tâche 1) : les IA lancées ou configurées par Forge
//! parlent à `http://127.0.0.1:47810/mcp`, sur le PC, au lieu de `pop-uefn.com/mcp`. À cette étape, chaque appel
//! est relayé tel quel au POP qu'utilise Forge (l'adresse enregistrée, sinon pop-uefn.com) : la connexion de l'IA
//! au démarrage ne dépend plus du VPS. Plus tard (#1215), certains outils seront servis ici sans le VPS.
//!
//! N'écoute que sur 127.0.0.1 ; refuse une requête venue d'une page web (en-tête Origin d'un autre site). Si le port
//! est pris, les IA gardent l'adresse du VPS et le titre de la fenêtre le dit.
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::any,
    Router,
};
use std::sync::{
    atomic::{AtomicU8, Ordering},
    OnceLock,
};
use tauri::AppHandle;

/// Port du MCP local, fixe pour que les configurations des IA ne changent pas.
pub const PORT: u16 = 47810;

const PAS_DEMARRE: u8 = 0;
const ACTIF: u8 = 1;
const PORT_PRIS: u8 = 2;
static ETAT: AtomicU8 = AtomicU8::new(PAS_DEMARRE);

/// En-têtes transmis dans chaque sens (le reste ne sert pas au protocole MCP).
const VERS_POP: &[&str] = &[
    "authorization",
    "content-type",
    "accept",
    "mcp-session-id",
    "mcp-protocol-version",
    "last-event-id",
];
const VERS_IA: &[&str] = &["content-type", "mcp-session-id", "www-authenticate"];

/// Outils de lecture servis par le serveur local de Forge quand il est prêt (#1206, `KB/ARCHI-FORGE-LOCAL.md` §3) :
/// ils ne lisent que le niveau UEFN et les fichiers Verse, que le relais envoie aussi au serveur local.
const OUTILS_LOCAUX: &[&str] = &[
    "uefn_status",
    "list_actors",
    "get_actor",
    "get_device_options",
    "get_island_settings",
    "check_level",
    "list_verse_files",
    "read_verse_file",
    "session_output",
    "search_devices",
    "device_graph",
    "forge_help",
];

/// Nom de l'outil si la requête est un appel d'outil servi en local (`tools/call`, un seul message).
fn outil_local(corps: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(corps).ok()?;
    if v["method"] != "tools/call" {
        return None;
    }
    let nom = v["params"]["name"].as_str()?;
    OUTILS_LOCAUX.contains(&nom).then(|| nom.to_string())
}

/// Adresse MCP à donner aux IA : le MCP local s'il tourne, sinon celle du POP choisi.
pub fn url_mcp(serveur: &str) -> String {
    url_selon(ETAT.load(Ordering::Relaxed) == ACTIF, serveur)
}

fn url_selon(actif: bool, serveur: &str) -> String {
    if actif {
        format!("http://127.0.0.1:{PORT}/mcp")
    } else {
        format!("{}/mcp", serveur.trim_end_matches('/'))
    }
}

/// À ajouter au titre de la fenêtre : rien tant que tout va bien.
pub fn suffixe_titre() -> &'static str {
    if ETAT.load(Ordering::Relaxed) == PORT_PRIS {
        " · MCP local indisponible (port 47810 pris)"
    } else {
        ""
    }
}

#[derive(Clone)]
struct Etat {
    app: AppHandle,
    http: reqwest::Client,
}

/// Démarre le MCP local ; ne rend la main qu'à son arrêt (ou tout de suite si le port est pris).
pub async fn demarrer(app: AppHandle) {
    static UNE_FOIS: OnceLock<()> = OnceLock::new();
    if UNE_FOIS.set(()).is_err() {
        return;
    }
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", PORT)).await {
        Ok(l) => l,
        Err(e) => {
            ETAT.store(PORT_PRIS, Ordering::Relaxed);
            pop_link::journal::erreur(
                "mcp-local",
                &format!(
                    "port {PORT} pris ({e}) : les IA utilisent l'adresse MCP du POP choisi, sans passer par Forge"
                ),
            );
            return;
        }
    };
    let etat = Etat {
        app,
        // Pas de délai maximal : certains outils durent plusieurs minutes (catalog_scan : 900 s).
        http: reqwest::Client::new(),
    };
    ETAT.store(ACTIF, Ordering::Relaxed);
    pop_link::journal::info(
        "mcp-local",
        &format!("MCP local sur http://127.0.0.1:{PORT}/mcp"),
    );
    let routes = Router::new().route("/mcp", any(relayer)).with_state(etat);
    if let Err(e) = axum::serve(listener, routes).await {
        ETAT.store(PORT_PRIS, Ordering::Relaxed);
        pop_link::journal::erreur("mcp-local", &format!("arrêt du MCP local : {e}"));
    }
}

/// Une requête avec un en-tête Origin vient d'une page web : seule une page de cette machine est acceptée.
fn origine_permise(h: &HeaderMap) -> bool {
    match h.get("origin").and_then(|v| v.to_str().ok()) {
        None => true,
        Some(o) => {
            let o = o.trim_end_matches('/');
            ["http://127.0.0.1", "http://localhost"]
                .iter()
                .any(|p| o == *p || o.starts_with(&format!("{p}:")))
        }
    }
}

fn json_erreur(code: StatusCode, message: &str) -> Response {
    (
        code,
        [("content-type", "application/json")],
        serde_json::json!({ "error": message }).to_string(),
    )
        .into_response()
}

async fn relayer(State(e): State<Etat>, methode: Method, h: HeaderMap, corps: Bytes) -> Response {
    if !origine_permise(&h) {
        return json_erreur(
            StatusCode::FORBIDDEN,
            "Le MCP local de POP Forge n'accepte pas les requêtes d'une page web.",
        );
    }
    // Outil de lecture et serveur local prêt : réponse depuis le PC (#1206). Au moindre problème (connexion,
    // agent ou map pas encore recopiés, erreur), l'appel part au VPS comme avant.
    if methode == Method::POST && crate::local::pret() {
        if let Some(outil) = outil_local(&corps) {
            let mut req = e
                .http
                .post(format!("http://127.0.0.1:{}/mcp", crate::local::PORT))
                .body(corps.clone());
            for n in VERS_POP {
                if let Some(v) = h.get(*n) {
                    req = req.header(*n, v.as_bytes());
                }
            }
            if let Ok(rep) = req.send().await {
                if rep.status().is_success() {
                    let mut entetes = HeaderMap::new();
                    for n in VERS_IA {
                        if let Some(v) = rep.headers().get(*n) {
                            if let Ok(v) = axum::http::HeaderValue::from_bytes(v.as_bytes()) {
                                entetes.insert(*n, v);
                            }
                        }
                    }
                    if let Ok(b) = rep.bytes().await {
                        pop_link::journal::info(
                            "mcp-local",
                            &format!("{outil} : servi par le serveur local"),
                        );
                        return (StatusCode::OK, entetes, b).into_response();
                    }
                }
            }
        }
    }
    let cible = url_selon(false, &crate::serveur(&e.app));
    let mut req = e.http.request(methode, &cible).body(corps);
    for n in VERS_POP {
        if let Some(v) = h.get(*n) {
            req = req.header(*n, v.as_bytes());
        }
    }
    let rep = match req.send().await {
        Ok(r) => r,
        Err(err) => {
            pop_link::journal::erreur("mcp-local", &format!("{cible} injoignable : {err}"));
            return json_erreur(
                StatusCode::BAD_GATEWAY,
                &format!("POP est injoignable ({cible}) : vérifiez la connexion Internet, puis réessayez."),
            );
        }
    };
    let code = StatusCode::from_u16(rep.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut entetes = HeaderMap::new();
    for n in VERS_IA {
        if let Some(v) = rep.headers().get(*n) {
            if let Ok(v) = axum::http::HeaderValue::from_bytes(v.as_bytes()) {
                entetes.insert(*n, v);
            }
        }
    }
    match rep.bytes().await {
        Ok(b) => (code, entetes, b).into_response(),
        Err(err) => json_erreur(
            StatusCode::BAD_GATEWAY,
            &format!("Réponse de POP interrompue : {err}"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresse_selon_l_etat() {
        assert_eq!(
            url_selon(true, "https://pop-uefn.com/"),
            "http://127.0.0.1:47810/mcp"
        );
        assert_eq!(
            url_selon(false, "https://pop-uefn.com/"),
            "https://pop-uefn.com/mcp"
        );
    }

    #[test]
    fn outils_servis_en_local() {
        let appel = |n: &str| {
            serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": n } })
                .to_string()
        };
        assert_eq!(
            outil_local(appel("list_actors").as_bytes()).as_deref(),
            Some("list_actors")
        );
        assert_eq!(
            outil_local(appel("check_level").as_bytes()).as_deref(),
            Some("check_level")
        );
        assert_eq!(outil_local(appel("update_actors").as_bytes()), None);
        assert_eq!(outil_local(appel("list_tasks").as_bytes()), None);
        assert_eq!(outil_local(br#"{"method":"tools/list"}"#), None);
        assert_eq!(outil_local(b"pas du json"), None);
    }

    #[test]
    fn origine() {
        let mut h = HeaderMap::new();
        assert!(origine_permise(&h));
        h.insert("origin", "http://localhost:5173".parse().unwrap());
        assert!(origine_permise(&h));
        h.insert(
            "origin",
            "https://site-malveillant.example".parse().unwrap(),
        );
        assert!(!origine_permise(&h));
        h.insert("origin", "http://localhost.example.com".parse().unwrap());
        assert!(!origine_permise(&h));
    }
}
