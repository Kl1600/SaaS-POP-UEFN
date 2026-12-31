//! Serveur POP local de Forge (#1215, `KB/ARCHI-FORGE-LOCAL.md` §8 tâche 5) : Forge fait tourner le même
//! `pop-server` (bibliothèque, #1212) en mode local sur `127.0.0.1:47811`, avec sa base
//! `%APPDATA%\app.pop.forge\pop-local.db`, et la remplit depuis le VPS (synchronisation descendante) :
//! - les catalogues (compte, studios, membres, maps, agents du compte, assets…), `GET /api/sync/catalogues` ;
//! - les données de chaque map reliée, `GET /api/sync/maps/{mid}?depuis=…`, toutes les 15 s.
//!
//! Forge s'identifie avec le jeton du relais de chaque projet relié (#1227) : jamais avec la session de la fenêtre.
//! À cette étape, rien n'est servi aux IA depuis cette base : le MCP local (#1205) relaie toujours au VPS.
//! Si le port est pris, Forge le dit et reste sur le mandataire seul.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering},
        OnceLock,
    },
    time::Duration,
};
use tauri::{AppHandle, Manager};

/// Port du serveur local (47810 est le MCP local de #1205).
pub const PORT: u16 = 47811;

/// Délai entre deux synchronisations : une tâche changée sur le site arrive en moins de 30 s.
const TOUR: Duration = Duration::from_secs(15);

const PAS_DEMARRE: u8 = 0;
const ACTIF: u8 = 1;
const PORT_PRIS: u8 = 2;
const ERREUR: u8 = 3;
static ETAT: AtomicU8 = AtomicU8::new(PAS_DEMARRE);
/// Vrai quand la base locale est recopiée et qu'au moins un relais y est relié (#1206) : le MCP local peut alors lui
/// envoyer les outils de lecture.
static PRET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Copie des agents à refaire (#1216) : après un `use_map` ou une prise de tâche relayés au VPS, la base locale ne sait
/// pas encore sur quelle map ou quelle tâche est l'agent ; tout passe par le VPS jusqu'à la prochaine copie des
/// catalogues. `DEMANDE` augmente à chaque demande, `FAIT` prend la valeur vue au début de la copie réussie.
static DEMANDE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static FAIT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Réveille la boucle (envoi tout de suite, ou copie des catalogues).
static REVEIL: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Tables « produites sur le PC » (`KB/ARCHI-FORGE-LOCAL.md` §4) que le relais écrit à la fois dans la base du VPS et
/// dans celle de Forge : chacune a déjà ses lignes ; Forge ne les envoie pas. Le journal UEFN (`uefn_actions`) n'en
/// est plus (#1256) : une action exécutée dans Forge n'est que dans sa base, et remonte au VPS.
const REMPLIES_PAR_LE_RELAIS: &[&str] = &[
    "verse_files",
    "verse_versions",
    "island_captures",
    "studio3d_modeles",
];

/// Délai entre deux envois des changements faits dans Forge (#1216).
const ENVOI: Duration = Duration::from_secs(2);

/// Le serveur local peut répondre aux outils servis en local (#1206, #1216).
pub fn pret() -> bool {
    ETAT.load(Ordering::Relaxed) == ACTIF
        && PRET.load(Ordering::Relaxed)
        && FAIT.load(Ordering::Relaxed) >= DEMANDE.load(Ordering::Relaxed)
}

/// Prêt, sauf peut-être la recopie des agents (#1319) : base locale copiée et relais relié.
pub fn pret_hors_recopie() -> bool {
    ETAT.load(Ordering::Relaxed) == ACTIF && PRET.load(Ordering::Relaxed)
}

/// Attend la fin de la recopie des agents demandée par `agents_a_recopier`, au plus `max` (#1319) : un agent qui
/// prend une tâche puis agit aussitôt est servi en local au lieu de partir au VPS. Vrai si la recopie est faite.
pub async fn attendre_recopie(max: Duration) -> bool {
    let fin = std::time::Instant::now() + max;
    while FAIT.load(Ordering::Relaxed) < DEMANDE.load(Ordering::Relaxed) {
        if std::time::Instant::now() >= fin {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    true
}

/// Un outil qui change la map ou la tâche de l'agent vient d'être relayé au VPS : recopier les catalogues tout de suite,
/// et tout relayer d'ici là.
pub fn agents_a_recopier() {
    DEMANDE.fetch_add(1, Ordering::Relaxed);
    REVEIL.notify_one();
}

/// Un outil vient d'écrire dans la base locale : envoyer au VPS sans attendre le prochain tour.
pub fn envoyer_bientot() {
    REVEIL.notify_one();
}

/// À ajouter au titre de la fenêtre : rien tant que tout va bien.
pub fn suffixe_titre() -> &'static str {
    match ETAT.load(Ordering::Relaxed) {
        PORT_PRIS => " · serveur local indisponible (port 47811 pris)",
        ERREUR => " · serveur local en erreur (voir le journal)",
        _ => "",
    }
}

/// Interface servie par le serveur local (#1292, derrière un interrupteur jusqu'à #1207) : `POP_FORGE_INTERFACE` donne
/// un dossier d'interface (avec `index.html`, par exemple `web/dist` du dépôt). Sans lui, la fenêtre parle au VPS.
pub fn dossier_interface() -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var_os("POP_FORGE_INTERFACE")?);
    d.join("index.html").is_file().then_some(d)
}

/// Vrai quand l'interface locale est prête : session VPS reprise (ou absente) et code de la session locale rendu à la
/// page. La fenêtre s'ouvre alors sur le serveur local.
static INTERFACE_PRETE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Adresse de l'interface locale, si elle est prête.
pub fn interface_locale() -> Option<String> {
    INTERFACE_PRETE
        .load(Ordering::Relaxed)
        .then(|| format!("http://127.0.0.1:{PORT}"))
}

/// Attend l'interface locale (30 s au plus) : faux sans interrupteur ou si le serveur local n'a pas démarré (la
/// fenêtre reste alors sur le VPS).
pub async fn attendre_interface() -> bool {
    if dossier_interface().is_none() {
        return false;
    }
    for _ in 0..300 {
        if matches!(ETAT.load(Ordering::Relaxed), PORT_PRIS | ERREUR) {
            return false;
        }
        if INTERFACE_PRETE.load(Ordering::Relaxed) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}

/// Attend que le serveur local réponde (12 s au plus).
async fn attendre_serveur(http: &reqwest::Client) {
    for _ in 0..120 {
        if http
            .get(format!("http://127.0.0.1:{PORT}/api/me"))
            .send()
            .await
            .is_ok()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Au lancement, avec l'interface locale (#1292) : Forge rouvre la session VPS avec le jeton de reprise du PC, puis
/// donne à la page le code de sa session locale. Sans jeton (ou refusé), la page demandera de se connecter.
async fn reprendre_session(
    session: pop_server::relais_vps::SessionVps,
    db: sqlx::SqlitePool,
    vps: String,
) {
    use pop_server::relais_vps::{reprendre, Reprise};
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap_or_default();
    attendre_serveur(&http).await;
    let code = match crate::session::vps_lire() {
        None => {
            pop_link::journal::info(
                "serveur-local",
                "interface locale : pas de session à reprendre",
            );
            None
        }
        Some(jeton) => match reprendre(&http, &vps, &session, &db, &jeton).await {
            Reprise::Ouverte { code } => {
                pop_link::journal::info("serveur-local", "interface locale : session POP reprise");
                Some(code)
            }
            Reprise::Refusee => {
                pop_link::journal::info(
                    "serveur-local",
                    "interface locale : session POP expirée, connexion demandée",
                );
                None
            }
            Reprise::HorsLigne => {
                pop_link::journal::erreur(
                    "serveur-local",
                    "interface locale : POP injoignable, session non reprise",
                );
                None
            }
        },
    };
    crate::session::interface_locale(code);
    INTERFACE_PRETE.store(true, Ordering::Relaxed);
}

/// Ce que Forge garde d'une synchronisation à l'autre, à côté de la base.
#[derive(Default, Serialize, Deserialize)]
struct Curseurs {
    /// Empreinte des derniers catalogues reçus.
    #[serde(default)]
    empreinte: String,
    /// Map de chaque jeton de relais (empreinte du jeton → id de la map), une fois trouvée.
    #[serde(default)]
    maps: HashMap<String, i64>,
    /// Dernier changement reçu, par map.
    #[serde(default)]
    depuis: HashMap<i64, i64>,
    /// Compte du relais, d'après les catalogues (#1255).
    #[serde(default)]
    compte: Option<i64>,
    /// Vrai une fois chaque ligne recopiée avec sa base (`sync_base`, #1270). Une base copiée avant Forge 0.3.102 n'a
    /// pas de base : tout est recopié une fois, et rien n'est envoyé avant (un changement serait perdu).
    #[serde(default)]
    bases: bool,
}

fn lire_curseurs(f: &Path) -> Curseurs {
    std::fs::read_to_string(f)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn ecrire_curseurs(f: &Path, c: &Curseurs) {
    if let Ok(t) = serde_json::to_string_pretty(c) {
        let _ = std::fs::write(f, t);
    }
}

/// Adresse SQLite d'un fichier (barres obliques, comme sqlx les attend sous Windows).
fn url_sqlite(f: &Path) -> String {
    format!("sqlite://{}", f.display()).replace('\\', "/")
}

/// Vérifie que la base est lisible (`PRAGMA quick_check`, #1267) avec une connexion à part, fermée avant de rendre la
/// main (sous Windows, un fichier encore ouvert ne peut pas être renommé), puis l'ouvre. Une erreur si elle est abîmée.
async fn ouvrir_saine(url: &str) -> Result<sqlx::SqlitePool, String> {
    use std::str::FromStr;
    let opts = sqlx::sqlite::SqliteConnectOptions::from_str(url)
        .map_err(|e| e.to_string())?
        .create_if_missing(true);
    let essai = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await
        .map_err(|e| e.to_string())?;
    let r: Result<String, _> = sqlx::query_scalar("PRAGMA quick_check")
        .fetch_one(&essai)
        .await;
    essai.close().await;
    match r {
        Ok(ok) if ok == "ok" => {}
        Ok(autre) => return Err(format!("contrôle : {autre}")),
        Err(e) => return Err(e.to_string()),
    }
    pop_server::open_db(url).await.map_err(|e| e.to_string())
}

/// Date et heure UTC lisibles pour un nom de fichier : `2026-12-11.17h41m06`. Les points coupent le nom en mots courts :
/// le journal masque les mots de 20 caractères ou plus qui ont des chiffres (il les prend pour des jetons).
fn horodatage() -> String {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (jours, sec) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // Jours depuis 1970 → date (algorithme « civil from days » de H. Hinnant).
    let z = jours + 719_468;
    let ere = z.div_euclid(146_097);
    let doe = z - ere * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let jour = doy - (153 * mp + 2) / 5 + 1;
    let mois = if mp < 10 { mp + 3 } else { mp - 9 };
    let an = yoe + ere * 400 + i64::from(mois <= 2);
    format!(
        "{an:04}-{mois:02}-{jour:02}.{:02}h{:02}m{:02}",
        sec / 3600,
        sec % 3600 / 60,
        sec % 60
    )
}

/// Renomme la base abîmée et ses fichiers -wal et -shm en `….corrompue.<date>` (rien n'est effacé, pour pouvoir
/// l'examiner), et oublie les curseurs : tout sera recopié. Rend le nom donné à la base, ou une erreur si le fichier
/// n'a pas pu être renommé (encore ouvert par un autre programme…).
fn mettre_de_cote(base: &Path, curseurs: &Path) -> Result<String, String> {
    let suffixe = format!("corrompue.{}", horodatage());
    let nom = base
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "pop-local.db".into());
    for ext in ["", "-wal", "-shm"] {
        let f = base.with_file_name(format!("{nom}{ext}"));
        if !f.exists() {
            continue;
        }
        let vers = base.with_file_name(format!("{nom}{ext}.{suffixe}"));
        // Windows peut garder le fichier un instant après sa fermeture : quelques essais.
        let mut fait = false;
        for _ in 0..20 {
            if std::fs::rename(&f, &vers).is_ok() {
                fait = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        if !fait && ext.is_empty() {
            return Err(format!("{} n'a pas pu être renommé", f.display()));
        }
    }
    let _ = std::fs::remove_file(curseurs);
    Ok(format!("{nom}.{suffixe}"))
}

/// Démarre le serveur local et sa synchronisation ; rend la main tout de suite.
pub async fn demarrer(app: AppHandle) {
    static UNE_FOIS: OnceLock<()> = OnceLock::new();
    if UNE_FOIS.set(()).is_err() {
        return;
    }
    let Ok(dossier) = app.path().app_config_dir() else {
        echec("dossier de configuration de Forge introuvable");
        return;
    };
    if let Err(e) = lancer(app, dossier).await {
        echec(&e);
    }
}

fn echec(e: &str) {
    ETAT.store(ERREUR, Ordering::Relaxed);
    pop_link::journal::erreur("serveur-local", e);
}

async fn lancer(app: AppHandle, dossier: PathBuf) -> Result<(), String> {
    let interface = dossier_interface();
    let web = match &interface {
        Some(d) => d.clone(),
        None => {
            let w = dossier.join("web-local");
            std::fs::create_dir_all(&w).map_err(|e| format!("{}: {e}", w.display()))?;
            w
        }
    };
    let base = dossier.join("pop-local.db");
    let curseurs = dossier.join("pop-local-sync.json");
    // Base neuve (première fois, ou supprimée) : tout est à recopier.
    if !base.exists() {
        let _ = std::fs::remove_file(&curseurs);
    }
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", PORT)).await {
        Ok(l) => l,
        Err(e) => {
            ETAT.store(PORT_PRIS, Ordering::Relaxed);
            pop_link::journal::erreur(
                "serveur-local",
                &format!("port {PORT} pris ({e}) : Forge reste sur le MCP relayé au VPS"),
            );
            return Ok(());
        }
    };
    let url = url_sqlite(&base);
    // Les migrations passent ici une seule fois : le serveur ouvre ensuite la même base, déjà à jour.
    let db = match ouvrir_saine(&url).await {
        Ok(db) => db,
        // Base abîmée (#1267) : c'est une copie du VPS ; on la met de côté (rien n'est effacé) et on repart d'une
        // base neuve, recopiée au tour suivant.
        Err(e) => {
            let mis_de_cote = mettre_de_cote(&base, &curseurs)
                .map_err(|m| format!("base locale illisible ({e}) et {m} : fermez Forge, puis supprimez ou renommez ce fichier"))?;
            pop_link::journal::erreur(
                "serveur-local",
                &format!(
                    "base locale illisible ({e}) : mise de côté ({mis_de_cote}), nouvelle copie depuis POP"
                ),
            );
            pop_server::open_db(&url)
                .await
                .map_err(|e| format!("base locale {} : {e}", base.display()))?
        }
    };
    let cfg = pop_server::Config::local(url, PORT, web.display().to_string(), crate::serveur(&app));
    if interface.is_some() {
        // La session VPS est à Forge : le jeton de reprise reçu (connexion, reprise) ou effacé (déconnexion) est rangé
        // dans le fichier chiffré du PC.
        cfg.session_vps.quand_reprise(std::sync::Arc::new(|j| {
            if let Err(e) = crate::session::vps_ecrire(j) {
                pop_link::journal::erreur("serveur-local", &format!("jeton de reprise : {e}"));
            }
        }));
        tauri::async_runtime::spawn(reprendre_session(
            cfg.session_vps.clone(),
            db.clone(),
            crate::serveur(&app),
        ));
    }
    tauri::async_runtime::spawn(async move {
        if let Err(e) = pop_server::serve(cfg, listener).await {
            echec(&format!("arrêt du serveur local : {e}"));
        }
    });
    ETAT.store(ACTIF, Ordering::Relaxed);
    pop_link::journal::info(
        "serveur-local",
        &format!(
            "POP local sur http://127.0.0.1:{PORT}, base {}",
            base.display()
        ),
    );
    tauri::async_runtime::spawn(boucle(app, db, curseurs));
    Ok(())
}

/// Synchronisation descendante, tant que Forge tourne. Une erreur est notée une fois (pas à chaque tour).
async fn boucle(app: AppHandle, db: sqlx::SqlitePool, fichier: PathBuf) {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .unwrap_or_default();
    // Le serveur local ouvre la même base au démarrage (graines des catalogues) : on attend qu'il réponde pour ne
    // pas écrire en même temps (« database is locked »).
    for _ in 0..120 {
        if http
            .get(format!("http://127.0.0.1:{PORT}/api/me"))
            .send()
            .await
            .is_ok()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let mut c = lire_curseurs(&fichier);
    if !c.bases {
        c.depuis.clear();
    }
    let mut en_attente: HashMap<i64, Vec<Value>> = HashMap::new();
    let mut derniere_erreur = String::new();
    let mut erreur_envoi = String::new();
    let mut envoyes: HashMap<i64, i64> = HashMap::new();
    let mut prochain = std::time::Instant::now();
    loop {
        // Envoi d'abord (#1216) : un changement fait dans Forge part avant qu'une réception ne puisse l'écraser. Pas
        // d'envoi tant que les bases ne sont pas recopiées.
        let envoi = if c.bases {
            pousser(&app, &db, &http, &c, &mut envoyes).await
        } else {
            Ok(0)
        };
        match envoi {
            Ok(n) => {
                if n > 0 {
                    pop_link::journal::info(
                        "serveur-local",
                        &format!("envoi : {n} changement(s) envoyé(s) à POP"),
                    );
                }
                erreur_envoi.clear();
            }
            Err(e) => {
                if e != erreur_envoi {
                    pop_link::journal::erreur("serveur-local", &format!("envoi : {e}"));
                    erreur_envoi = e;
                }
            }
        }
        let recopier = FAIT.load(Ordering::Relaxed) < DEMANDE.load(Ordering::Relaxed);
        if std::time::Instant::now() < prochain && !recopier {
            attendre().await;
            continue;
        }
        prochain = std::time::Instant::now() + TOUR;
        match tour(&app, &db, &http, &mut c, &mut en_attente).await {
            Ok(n) => {
                c.bases = true;
                if !derniere_erreur.is_empty() || n > 0 {
                    pop_link::journal::info(
                        "serveur-local",
                        &format!("synchronisation : {n} changement(s) reçu(s)"),
                    );
                }
                derniere_erreur.clear();
            }
            Err(e) => {
                if e != derniere_erreur {
                    pop_link::journal::erreur("serveur-local", &format!("synchronisation : {e}"));
                    derniere_erreur = e;
                }
            }
        }
        ecrire_curseurs(&fichier, &c);
        attendre().await;
    }
}

/// Jusqu'au prochain envoi, ou plus tôt si un outil a écrit ou si les catalogues sont à recopier.
async fn attendre() {
    tokio::select! {
        _ = tokio::time::sleep(ENVOI) => {}
        _ = REVEIL.notified() => {}
    }
}

/// Envoie au VPS les changements faits dans Forge sur chaque map reliée (#1216, `pop_server::sync_envoi`), et applique
/// la réponse (version et numéro finaux, conflits). Rend le nombre de changements envoyés.
async fn pousser(
    app: &AppHandle,
    db: &sqlx::SqlitePool,
    http: &reqwest::Client,
    c: &Curseurs,
    envoyes: &mut HashMap<i64, i64>,
) -> Result<usize, String> {
    let cfg = pop_link::load().map_err(|e| format!("configuration du relais : {e}"))?;
    let serveur = crate::serveur(app);
    let serveur = serveur.trim_end_matches('/');
    let mut total = 0;
    let mut erreurs = Vec::new();
    for l in crate::liens_de(&cfg) {
        let Some(mid) = c.maps.get(&empreinte(&l.token)).copied() else {
            continue;
        };
        let (ch, jusqua) = pop_server::sync_envoi::a_envoyer(db, mid)
            .await
            .map_err(|e| format!("map {mid} : {e:?}"))?;
        // Tables que le relais remplit déjà des deux côtés (fichiers et historique Verse, journal UEFN, captures,
        // modèles 3D) : les renvoyer ferait des doublons sur le VPS. Elles remonteront avec #1256.
        let ch: Vec<Value> = ch
            .into_iter()
            .filter(|x| !REMPLIES_PAR_LE_RELAIS.contains(&x["table"].as_str().unwrap_or("")))
            .collect();
        if ch.is_empty() {
            // Rien à envoyer, mais des lignes vues (champ en conflit…) : le curseur avance quand même.
            if jusqua > envoyes.get(&mid).copied().unwrap_or(-1) {
                pop_server::sync_envoi::apres_envoi(db, mid, &[], &serde_json::json!({}), jusqua)
                    .await
                    .map_err(|e| format!("map {mid} : {e:?}"))?;
                envoyes.insert(mid, jusqua);
            }
            continue;
        }
        let r = http
            .post(format!("{serveur}/api/sync/maps/{mid}"))
            .bearer_auth(&l.token)
            .header("x-pop", "1")
            .json(&serde_json::json!({ "changements": ch }))
            .send()
            .await;
        let rep = match r {
            Ok(r) if r.status().is_success() => r.json::<Value>().await.unwrap_or(Value::Null),
            Ok(r) => {
                erreurs.push(format!("map {mid} : HTTP {}", r.status().as_u16()));
                continue;
            }
            Err(e) => {
                erreurs.push(format!("map {mid} : {e}"));
                continue;
            }
        };
        let conflits = pop_server::sync_envoi::apres_envoi(db, mid, &ch, &rep, jusqua)
            .await
            .map_err(|e| format!("map {mid} : {e:?}"))?;
        if conflits > 0 {
            pop_link::journal::erreur(
                "serveur-local",
                &format!("map {mid} : {conflits} conflit(s) avec l'équipe, gardés pour l'écran des conflits"),
            );
        }
        envoyes.insert(mid, jusqua);
        total += ch.len();
    }
    if erreurs.is_empty() {
        Ok(total)
    } else {
        Err(format!("{total} envoyé(s), mais {}", erreurs.join(" ; ")))
    }
}

fn empreinte(jeton: &str) -> String {
    use sha1::{Digest, Sha1};
    let h = Sha1::digest(jeton.as_bytes());
    h.iter().map(|b| format!("{b:02x}")).collect()
}

async fn get(http: &reqwest::Client, url: &str, jeton: &str) -> Result<(u16, Value), String> {
    let r = http
        .get(url)
        .bearer_auth(jeton)
        .send()
        .await
        .map_err(|e| format!("{url} : {e}"))?;
    let code = r.status().as_u16();
    let v = r.json::<Value>().await.unwrap_or(Value::Null);
    Ok((code, v))
}

/// Un tour : copie des catalogues et des maps, puis les relais des maps copiées se relient au serveur local. Rend le
/// nombre de changements reçus.
async fn tour(
    app: &AppHandle,
    db: &sqlx::SqlitePool,
    http: &reqwest::Client,
    c: &mut Curseurs,
    en_attente: &mut HashMap<i64, Vec<Value>>,
) -> Result<usize, String> {
    let cfg = pop_link::load().map_err(|e| format!("configuration du relais : {e}"))?;
    let liens = crate::liens_de(&cfg);
    if liens.is_empty() {
        return Ok(0);
    }
    let serveur = crate::serveur(app);
    // Lue avant le téléchargement (#1384) : un agent coupé pendant la réponse demande une copie de plus, sinon ces
    // agents d'avant la coupure passeraient pour à jour.
    let demande = DEMANDE.load(Ordering::Relaxed);
    let (recus, copiees, mut erreurs) = copier(
        db,
        http,
        serveur.trim_end_matches('/'),
        &liens,
        c,
        en_attente,
    )
    .await?;
    if let Some(compte) = c.compte {
        for (l, mid) in copiees {
            // La map est là : le relais de ce projet se relie aussi au serveur local (#1206).
            match relier(app, db, l, mid, compte).await {
                Ok(()) => PRET.store(true, Ordering::Relaxed),
                Err(e) => erreurs.push(format!("{} : {e}", l.map)),
            }
        }
    }
    // Les agents et les données des maps sont recopiés : le serveur local peut de nouveau servir leurs outils (#1216).
    // Après les maps et pas seulement les catalogues (#1351) : une tâche fermée sur le VPS par un check-in doit être
    // « faite » ici avant que `get_task` soit de nouveau servi en local. Une map en erreur ne bloque pas : elle est
    // dans le journal, et ses outils repartiraient au VPS sinon pour toujours.
    FAIT.fetch_max(demande, Ordering::Relaxed);
    if erreurs.is_empty() {
        Ok(recus)
    } else {
        Err(format!(
            "{recus} changement(s) reçu(s), mais {}",
            erreurs.join(" ; ")
        ))
    }
}

/// Copie les catalogues si besoin, puis les changements de chaque map reliée. Rend le nombre de changements reçus, les
/// maps copiées et les erreurs des autres.
async fn copier<'a>(
    db: &sqlx::SqlitePool,
    http: &reqwest::Client,
    serveur: &str,
    liens: &'a [pop_link::ProjLink],
    c: &mut Curseurs,
    en_attente: &mut HashMap<i64, Vec<Value>>,
) -> Result<(usize, Vec<(&'a pop_link::ProjLink, i64)>, Vec<String>), String> {
    // Catalogues : rien n'est renvoyé si l'empreinte est la bonne. Le jeton d'un relais retiré du VPS ne bloque pas :
    // on essaie ceux des autres projets reliés.
    let mut cat = None;
    let mut code = 0;
    for l in liens {
        let (k, v) = get(
            http,
            &format!("{serveur}/api/sync/catalogues?empreinte={}", c.empreinte),
            &l.token,
        )
        .await?;
        code = k;
        if k == 200 {
            cat = Some(v);
            break;
        }
    }
    let Some(cat) = cat else {
        return Err(format!("catalogues : HTTP {code}"));
    };
    if let Some(id) = cat["compte"].as_i64() {
        c.compte = Some(id);
    }
    let mut complet = true;
    if cat["inchange"] != true {
        complet = pop_server::sync_api::ecrire_catalogues(db, &cat["donnees"])
            .await
            .map_err(|e| format!("écriture des catalogues : {e:?}"))?;
        // Un agent tient une tâche pas encore copiée (#1281) : on garde l'ancienne empreinte, pour réécrire les
        // catalogues au tour suivant si la copie des maps, plus bas, n'apporte pas cette tâche.
        if complet {
            c.empreinte = cat["empreinte"].as_str().unwrap_or("").to_string();
        }
    }
    let maps: Vec<(i64, String)> = sqlx::query_as("SELECT id, name FROM maps")
        .fetch_all(db)
        .await
        .map_err(|e| e.to_string())?;
    let mut recus = 0;
    let mut copiees = Vec::new();
    // Une map en erreur (#1231 : réponse 500 du VPS) n'empêche pas les autres d'être recopiées.
    let mut erreurs = Vec::new();
    for l in liens {
        let cle = empreinte(&l.token);
        let mid = match c.maps.get(&cle) {
            Some(m) => *m,
            None => match map_du_relais(http, serveur, &l.token, &c.empreinte, &l.map, &maps).await
            {
                Ok(Some(m)) => {
                    c.maps.insert(cle, m);
                    m
                }
                // Relais d'une map qu'on ne voit pas (studio quitté…) : on passe.
                Ok(None) => continue,
                Err(e) => {
                    erreurs.push(format!("{} : {e}", l.map));
                    continue;
                }
            },
        };
        match map(db, http, serveur, &l.token, mid, c, en_attente).await {
            Ok(n) => {
                recus += n;
                copiees.push((l, mid));
            }
            Err(e) => erreurs.push(e),
        }
    }
    // Tâche toute neuve (`create_task` avec `claim`, #1385) : elle vient d'arriver avec sa map. Les agents sont réécrits
    // tout de suite : sinon l'agent serait servi en local sans sa tâche, et refusé jusqu'au tour suivant.
    if !complet {
        let agents = serde_json::json!({ "api_tokens": cat["donnees"]["api_tokens"] });
        if pop_server::sync_api::ecrire_catalogues(db, &agents)
            .await
            .map_err(|e| format!("écriture des agents : {e:?}"))?
        {
            c.empreinte = cat["empreinte"].as_str().unwrap_or("").to_string();
        }
    }
    Ok((recus, copiees, erreurs))
}

/// Map d'un jeton de relais : les catalogues la donnent (#1255) ; sinon (ancien POP), on la cherche.
async fn map_du_relais(
    http: &reqwest::Client,
    serveur: &str,
    jeton: &str,
    empreinte: &str,
    nom: &str,
    maps: &[(i64, String)],
) -> Result<Option<i64>, String> {
    let (code, v) = get(
        http,
        &format!("{serveur}/api/sync/catalogues?empreinte={empreinte}"),
        jeton,
    )
    .await?;
    if code == 200 {
        if let Some(m) = v["relais"].as_i64() {
            return Ok(Some(m));
        }
    }
    trouver_map(http, serveur, jeton, nom, maps).await
}

/// Enregistre le relais d'un projet dans la base locale (même empreinte de jeton que sur le VPS) et démarre sa
/// liaison miroir vers le serveur local.
async fn relier(
    app: &AppHandle,
    db: &sqlx::SqlitePool,
    l: &pop_link::ProjLink,
    mid: i64,
    compte: i64,
) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let h: String = Sha256::digest(l.token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    sqlx::query("INSERT OR IGNORE INTO relay_devices (map_id, user_id, name, token_hash) VALUES (?, ?, 'POP Forge', ?)")
        .bind(mid)
        .bind(compte)
        .bind(h)
        .execute(db)
        .await
        .map_err(|e| format!("relais local : {e}"))?;
    crate::relay::miroir(app, l, &format!("http://127.0.0.1:{PORT}"));
    Ok(())
}

/// Map d'un jeton de relais : celle qui porte le nom du lien d'abord, puis les autres (le VPS refuse les maps qui ne
/// sont pas celle du relais).
async fn trouver_map(
    http: &reqwest::Client,
    serveur: &str,
    jeton: &str,
    nom: &str,
    maps: &[(i64, String)],
) -> Result<Option<i64>, String> {
    let mut ordre: Vec<i64> = maps.iter().filter(|m| m.1 == nom).map(|m| m.0).collect();
    ordre.extend(maps.iter().filter(|m| m.1 != nom).map(|m| m.0));
    for mid in ordre {
        let (code, _) = get(
            http,
            &format!("{serveur}/api/sync/maps/{mid}?depuis={}", i64::MAX),
            jeton,
        )
        .await?;
        if code == 200 {
            return Ok(Some(mid));
        }
    }
    Ok(None)
}

/// Reçoit tous les changements d'une map depuis le dernier curseur, par lots.
async fn map(
    db: &sqlx::SqlitePool,
    http: &reqwest::Client,
    serveur: &str,
    jeton: &str,
    mid: i64,
    c: &mut Curseurs,
    en_attente: &mut HashMap<i64, Vec<Value>>,
) -> Result<usize, String> {
    let mut recus = 0;
    loop {
        let depuis = c.depuis.get(&mid).copied().unwrap_or(0);
        let (code, r) = get(
            http,
            &format!("{serveur}/api/sync/maps/{mid}?depuis={depuis}"),
            jeton,
        )
        .await?;
        if code != 200 {
            return Err(format!("map {mid} : HTTP {code}"));
        }
        // Ceux qui attendaient leur parent sont réessayés avec ce lot.
        let mut lot = en_attente.remove(&mid).unwrap_or_default();
        lot.extend(r["changements"].as_array().cloned().unwrap_or_default());
        let (faits, erreurs) = pop_server::sync_api::appliquer_recus(db, &lot)
            .await
            .map_err(|e| format!("map {mid} : {e:?}"))?;
        recus += faits;
        if !erreurs.is_empty() {
            let uids: Vec<&str> = erreurs.iter().map(String::as_str).collect();
            let restants: Vec<Value> = lot
                .into_iter()
                .filter(|ch| {
                    uids.iter()
                        .any(|e| e.contains(ch["uid"].as_str().unwrap_or("\u{0}")))
                })
                .collect();
            en_attente.insert(mid, restants);
        }
        let curseur = r["curseur"].as_i64().unwrap_or(depuis);
        c.depuis.insert(mid, curseur);
        if r["fin"] != false || curseur == depuis {
            return Ok(recus);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1319 : l'attente de la copie des agents rend la main dès qu'elle est faite, et pas après la limite.
    #[tokio::test]
    async fn attente_de_la_recopie() {
        assert!(attendre_recopie(Duration::from_millis(10)).await);
        agents_a_recopier();
        let d = DEMANDE.load(Ordering::Relaxed);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            FAIT.fetch_max(d, Ordering::Relaxed);
        });
        let t0 = std::time::Instant::now();
        assert!(attendre_recopie(Duration::from_secs(5)).await);
        assert!(t0.elapsed() < Duration::from_secs(2));
        agents_a_recopier();
        let t0 = std::time::Instant::now();
        assert!(!attendre_recopie(Duration::from_millis(300)).await);
        assert!(t0.elapsed() < Duration::from_secs(2));
        FAIT.fetch_max(DEMANDE.load(Ordering::Relaxed), Ordering::Relaxed);
    }

    /// Démarre un vrai serveur POP sur une base neuve ; rend sa base et son adresse.
    async fn serveur_pop(dossier: &Path, nom: &str) -> (sqlx::SqlitePool, String) {
        let url = url_sqlite(&dossier.join(format!("{nom}.db")));
        let db = pop_server::open_db(&url).await.unwrap();
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let web = dossier.display().to_string();
        let cfg = pop_server::Config::local(url, port, web, "http://127.0.0.1:1".into());
        tokio::spawn(pop_server::serve(cfg, l));
        // Comme `boucle` : le serveur écrit ses graines dans la même base au démarrage, on attend qu'il réponde.
        let adresse = format!("http://127.0.0.1:{port}");
        reqwest::get(format!("{adresse}/api/me")).await.unwrap();
        (db, adresse)
    }

    /// Appel d'un outil MCP par l'agent de test ; rend le texte de la réponse.
    async fn outil(http: &reqwest::Client, serveur: &str, nom: &str, args: Value) -> String {
        let corps = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": nom, "arguments": args },
        });
        http.post(format!("{serveur}/mcp"))
            .bearer_auth("jeton-agent")
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .body(corps.to_string())
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap()
    }

    /// #1385 : l'agent crée une tâche avec `claim` sur POP ; après une seule copie, le serveur de Forge sait qu'il la
    /// tient, alors que cette tâche n'était pas dans sa base au début du tour.
    #[tokio::test]
    async fn tache_neuve_tenue_apres_un_seul_tour() {
        use sha2::{Digest, Sha256};
        let sha = |j: &str| -> String {
            Sha256::digest(j.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        let d = std::env::temp_dir().join(format!("pop-1385-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (vps, url_vps) = serveur_pop(&d, "vps").await;
        let (forge, url_forge) = serveur_pop(&d, "forge").await;
        for q in [
            "INSERT INTO users (id, email, name, password_hash, plan) VALUES (501, 'a@pop.fr', 'A', 'x', 'pro')",
            "INSERT INTO studios (id, name) VALUES (601, 'S')",
            "INSERT INTO memberships (studio_id, user_id, role) VALUES (601, 501, 'owner')",
            "INSERT INTO maps (id, studio_id, name) VALUES (701, 601, 'M')",
        ] {
            sqlx::query(q).execute(&vps).await.unwrap();
        }
        sqlx::query("INSERT INTO relay_devices (map_id, user_id, name, token_hash) VALUES (701, 501, 'Forge', ?)")
            .bind(sha("jeton-relais"))
            .execute(&vps)
            .await
            .unwrap();
        sqlx::query("INSERT INTO api_tokens (id, user_id, name, token_hash, map_id, scope) VALUES (801, 501, 'Agent', ?, 701, 'write')")
            .bind(sha("jeton-agent"))
            .execute(&vps)
            .await
            .unwrap();
        let liens = [pop_link::ProjLink {
            project: "P".into(),
            map: "M".into(),
            token: "jeton-relais".into(),
        }];
        let http = reqwest::Client::new();
        let (mut c, mut attente) = (Curseurs::default(), HashMap::new());
        let (_, copiees, erreurs) = copier(&forge, &http, &url_vps, &liens, &mut c, &mut attente)
            .await
            .unwrap();
        assert_eq!((copiees.len(), erreurs.len()), (1, 0), "{erreurs:?}");

        let sans_tache = "ne tenez aucune tâche";
        let cube = serde_json::json!({ "mesh": "cube", "location": [0, 0, 50] });
        let r = outil(&http, &url_forge, "place_mesh", cube.clone()).await;
        assert!(r.contains(sans_tache), "avant la prise : {r}");
        let r = outil(
            &http,
            &url_vps,
            "create_task",
            serde_json::json!({ "title": "Poser un cube", "claim": true }),
        )
        .await;
        assert!(r.contains("réservée pour vous"), "{r}");

        let (_, _, erreurs) = copier(&forge, &http, &url_vps, &liens, &mut c, &mut attente)
            .await
            .unwrap();
        assert!(erreurs.is_empty(), "{erreurs:?}");
        let tenue: Option<String> = sqlx::query_scalar(
            "SELECT t.title FROM api_tokens a JOIN tasks t ON t.id = a.task_id WHERE a.id = 801",
        )
        .fetch_optional(&forge)
        .await
        .unwrap();
        assert_eq!(tenue.as_deref(), Some("Poser un cube"));
        // Aucun UEFN dans ce test : l'action n'aboutit pas, mais plus à cause de la tâche.
        let r = outil(&http, &url_forge, "place_mesh", cube).await;
        assert!(!r.contains(sans_tache), "après la prise : {r}");
        println!("place_mesh après la prise : {r}");
        // Copie complète : l'empreinte est gardée, le tour suivant ne réécrit rien.
        assert!(!c.empreinte.is_empty());
        forge.close().await;
        vps.close().await;
        let _ = std::fs::remove_dir_all(&d);
    }

    /// #1267 : une base abîmée est mise de côté (pas effacée), et la suivante s'ouvre neuve et saine.
    #[test]
    fn base_abimee_mise_de_cote() {
        let d = std::env::temp_dir().join(format!("pop-1267-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let base = d.join("pop-local.db");
        let curseurs = d.join("pop-local-sync.json");
        std::fs::write(&base, b"SQLite format 3\0 pas une vraie base").unwrap();
        std::fs::write(d.join("pop-local.db-wal"), b"").unwrap();
        std::fs::write(&curseurs, b"{}").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let url = url_sqlite(&base);
        assert!(rt.block_on(ouvrir_saine(&url)).is_err());
        let nom = mettre_de_cote(&base, &curseurs).unwrap();
        assert!(
            !nom.chars()
                .collect::<Vec<_>>()
                .windows(6)
                .any(|w| w.iter().all(char::is_ascii_digit)),
            "{nom}"
        );
        assert!(!base.exists() && !curseurs.exists());
        assert!(d.join(&nom).exists(), "{nom}");
        assert!(d
            .join(nom.replace("pop-local.db", "pop-local.db-wal"))
            .exists());
        assert!(rt.block_on(ouvrir_saine(&url)).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn horodatage_lisible() {
        let h = horodatage();
        assert_eq!(h.len(), "2026-12-11.17h41m06".len(), "{h}");
        assert!(
            h.starts_with("20") && h.contains('.') && h.contains('h') && h.contains('m'),
            "{h}"
        );
        // Aucun « mot » (lettres, chiffres, - et _) de 20 caractères ou plus : le journal ne le masque pas.
        let nom = format!("pop-local.db.corrompue.{h}");
        assert!(
            nom.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
                .all(|m| m.len() < 20),
            "{nom}"
        );
    }

    #[test]
    fn adresse_de_la_base() {
        assert_eq!(
            url_sqlite(Path::new(
                r"C:\Users\x\AppData\Roaming\app.pop.forge\pop-local.db"
            )),
            "sqlite://C:/Users/x/AppData/Roaming/app.pop.forge/pop-local.db"
        );
    }

    /// #1216 : des curseurs d'avant 0.3.102 (sans « bases ») demandent de tout recopier avant d'envoyer.
    #[test]
    fn vieux_curseurs_sans_bases() {
        let c: Curseurs =
            serde_json::from_str(r#"{"empreinte": "e", "depuis": {"79": 120}}"#).unwrap();
        assert!(!c.bases);
        assert_eq!(c.depuis[&79], 120);
    }

    #[test]
    fn curseurs_illisibles_repartent_de_zero() {
        let f = std::env::temp_dir().join("pop-forge-curseurs-test.json");
        std::fs::write(&f, "pas du json").unwrap();
        assert!(lire_curseurs(&f).depuis.is_empty());
        let mut c = Curseurs::default();
        c.depuis.insert(79, 120);
        ecrire_curseurs(&f, &c);
        assert_eq!(lire_curseurs(&f).depuis[&79], 120);
        let _ = std::fs::remove_file(&f);
    }
}
