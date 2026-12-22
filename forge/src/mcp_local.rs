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

/// Attente maximale de la copie des agents avant de servir un appel en local (#1319).
const ATTENTE_RECOPIE: std::time::Duration = std::time::Duration::from_secs(8);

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

/// Outils des données de la map servis par le serveur local (#1216, « les deux » de `KB/ARCHI-FORGE-LOCAL.md` §3) :
/// ils écrivent dans la base de Forge, et la boucle d'envoi les recopie sur le VPS.
const OUTILS_DE_LA_MAP: &[&str] = &[
    "list_tasks",
    "get_task",
    "create_task",
    "set_task_lot",
    "set_task_status",
    "save_progress",
    "set_task_deps",
    "delete_task",
    "comment_task",
    "get_plan",
    "edit_plan",
    "render_plan",
    "list_pages",
    "read_page",
    "write_page",
    "list_boards",
    "get_board",
    "create_board",
    "upsert_board_objects",
    "delete_board_objects",
    "get_style_brief",
    "set_style_brief",
    "list_milestones",
    "add_milestone",
    "list_scenarios",
    "propose_scenario",
];

/// Actions UEFN d'écriture exécutées par le serveur local (#1256) : journal, annulation et verrous Lore dans Forge, le
/// relais du PC les exécute, et le journal (`uefn_actions`) remonte au VPS. Restent au VPS : `lore_checkin` (il ferme
/// des tâches) et les outils qui passent par S3, Blender ou les catalogues globaux.
const OUTILS_UEFN: &[&str] = &[
    "update_actors",
    "duplicate_actors",
    "delete_actors",
    "place_device",
    "place_mesh",
    "set_island_settings",
    "write_verse_file",
    "create_widget",
    "compile_verse",
    "save_level",
    "push_to_session",
    "start_session",
    "stop_session",
    "undo_action",
    "read_journal",
];

/// Outils relayés au VPS qui changent la map ou la tâche d'un agent : la copie locale des agents est à refaire avant
/// de servir de nouveau en local (#1216).
const CHANGENT_L_AGENT: &[&str] = &[
    "use_map",
    "create_map",
    "claim_task",
    "release_task",
    "assign_task",
    "end_session",
    "next_task",
];

/// L'appel relayé au VPS change la tâche tenue par l'agent : les outils de `CHANGENT_L_AGENT`, une tâche créée et
/// prise d'un coup (`create_task { claim: true }`, #1318), le passage d'une tâche « en cours », qui la réserve (#1370),
/// ou à « faite », qui la libère, et un
/// check-in Lore, qui ferme sur le VPS les tâches qu'il cite (#1351) : sans recopie, `get_task` servi en local les
/// montrerait encore « en cours ».
fn change_l_agent(corps: &[u8]) -> bool {
    appel(corps)
        .map(|(n, a)| {
            CHANGENT_L_AGENT.contains(&n.as_str())
                || n == "lore_checkin"
                || (n == "create_task" && a["claim"] == true)
                || (n == "set_task_status" && (a["status"] == "done" || a["status"] == "doing"))
        })
        .unwrap_or(false)
}

/// Nom de l'outil d'un appel `tools/call` (un seul message), et ses arguments.
fn appel(corps: &[u8]) -> Option<(String, serde_json::Value)> {
    let v: serde_json::Value = serde_json::from_slice(corps).ok()?;
    if v["method"] != "tools/call" {
        return None;
    }
    Some((
        v["params"]["name"].as_str()?.to_string(),
        v["params"]["arguments"].clone(),
    ))
}

/// Nom de l'outil si l'appel est servi en local. Restent au VPS : une tâche créée et prise d'un coup (la prise se
/// décide sur le VPS), le passage d'une tâche « en cours » (il la réserve, #1370) et à « faite » (le check-in Lore se
/// vérifie avec la prise de l'agent).
fn outil_local(corps: &[u8]) -> Option<String> {
    let (nom, args) = appel(corps)?;
    let local = OUTILS_LOCAUX.contains(&nom.as_str())
        || OUTILS_UEFN.contains(&nom.as_str())
        || (OUTILS_DE_LA_MAP.contains(&nom.as_str())
            && !(nom == "create_task" && args["claim"] == true)
            && !(nom == "set_task_status"
                && (args["status"] == "done" || args["status"] == "doing")));
    local.then_some(nom)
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
    // Juste après une prise de tâche ou un use_map relayés au VPS, la copie des agents est en cours : on l'attend
    // (au plus ATTENTE_RECOPIE, #1319) au lieu d'envoyer l'appel au VPS ; sinon, il y part et le journal le dit.
    if methode == Method::POST && crate::local::pret_hors_recopie() && !crate::local::pret() {
        if let Some(outil) = outil_local(&corps) {
            if !crate::local::attendre_recopie(ATTENTE_RECOPIE).await {
                pop_link::journal::info(
                    "mcp-local",
                    &format!(
                        "{outil} : envoyé à POP, la copie des agents n'est pas finie (après {} s)",
                        ATTENTE_RECOPIE.as_secs()
                    ),
                );
            }
        }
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
                        // Une écriture part au VPS sans attendre le prochain envoi (#1216).
                        if OUTILS_DE_LA_MAP.contains(&outil.as_str())
                            || OUTILS_UEFN.contains(&outil.as_str())
                        {
                            crate::local::envoyer_bientot();
                        }
                        return (StatusCode::OK, entetes, b).into_response();
                    }
                }
            }
        }
    }
    let change_l_agent = change_l_agent(&corps);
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
    // Map ou tâche de l'agent changée sur le VPS : la copie locale des agents est à refaire (#1216).
    if change_l_agent {
        crate::local::agents_a_recopier();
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
        assert_eq!(outil_local(appel("lore_checkin").as_bytes()), None);
        assert_eq!(outil_local(appel("claim_task").as_bytes()), None);
        assert_eq!(outil_local(br#"{"method":"tools/list"}"#), None);
        assert_eq!(outil_local(b"pas du json"), None);
    }

    /// #1216 : les données de la map en local, sauf la création avec prise et le passage à « faite ».
    #[test]
    fn donnees_de_la_map_en_local() {
        let appel = |n: &str, a: serde_json::Value| {
            serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": n, "arguments": a } })
                .to_string()
        };
        let v = serde_json::json!({});
        for n in [
            "list_tasks",
            "edit_plan",
            "write_page",
            "comment_task",
            "upsert_board_objects",
        ] {
            assert_eq!(
                outil_local(appel(n, v.clone()).as_bytes()).as_deref(),
                Some(n)
            );
        }
        let statut = |s: &str| {
            outil_local(
                appel(
                    "set_task_status",
                    serde_json::json!({ "number": 3, "status": s }),
                )
                .as_bytes(),
            )
        };
        assert_eq!(statut("blocked").as_deref(), Some("set_task_status"));
        assert_eq!(statut("doing"), None);
        assert_eq!(statut("done"), None);
        let creer = |c: bool| {
            outil_local(
                appel(
                    "create_task",
                    serde_json::json!({ "title": "t", "claim": c }),
                )
                .as_bytes(),
            )
        };
        assert_eq!(creer(false).as_deref(), Some("create_task"));
        assert_eq!(creer(true), None);
        // #1256 : le cœur des actions UEFN en local ; lore_checkin et les outils S3 / Blender / catalogues au VPS.
        for n in [
            "update_actors",
            "delete_actors",
            "write_verse_file",
            "undo_action",
            "start_session",
        ] {
            assert_eq!(
                outil_local(appel(n, v.clone()).as_bytes()).as_deref(),
                Some(n)
            );
        }
        for n in [
            "lore_checkin",
            "capture_island",
            "import_asset",
            "catalog_scan",
            "dress_zone",
            "blender_build",
        ] {
            assert_eq!(outil_local(appel(n, v.clone()).as_bytes()), None, "{n}");
        }
        for n in ["claim_task", "use_map", "read_messages", "next_task"] {
            assert_eq!(outil_local(appel(n, v.clone()).as_bytes()), None, "{n}");
        }
    }

    /// #1318 : après une création avec prise (ou une tâche passée à « faite ») relayée au VPS, Forge recopie ses agents.
    #[test]
    fn recopie_des_agents() {
        let appel = |n: &str, a: serde_json::Value| {
            serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": n, "arguments": a } })
                .to_string()
        };
        let oui = |n: &str, a: serde_json::Value| change_l_agent(appel(n, a).as_bytes());
        assert!(oui(
            "create_task",
            serde_json::json!({ "title": "t", "claim": true })
        ));
        assert!(!oui("create_task", serde_json::json!({ "title": "t" })));
        assert!(!oui(
            "create_task",
            serde_json::json!({ "title": "t", "claim": false })
        ));
        assert!(oui(
            "set_task_status",
            serde_json::json!({ "number": 3, "status": "done" })
        ));
        assert!(oui(
            "set_task_status",
            serde_json::json!({ "number": 3, "status": "doing" })
        ));
        assert!(!oui(
            "set_task_status",
            serde_json::json!({ "number": 3, "status": "blocked" })
        ));
        for n in ["claim_task", "use_map", "release_task", "next_task"] {
            assert!(oui(n, serde_json::json!({})), "{n}");
        }
        // #1351 : un check-in ferme des tâches sur le VPS ; leur état local est à recopier.
        assert!(oui(
            "lore_checkin",
            serde_json::json!({ "message": "#1 Cube posé" })
        ));
        assert!(!oui("update_actors", serde_json::json!({})));
        assert!(!change_l_agent(b"pas du json"));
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
