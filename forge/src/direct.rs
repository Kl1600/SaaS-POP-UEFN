//! Terminal en direct dans Forge (#466) : Forge fait tourner Claude Code sur ce PC (avec l'abonnement de
//! l'utilisateur), en mode conversation par flux JSON. Ce qu'on écrit dans le terminal de l'agent part tout de suite
//! dans son entrée ; ce qu'il répond et les outils qu'il appelle s'affichent au fil de l'eau. Aucune fenêtre de
//! console ; la clé POP passe par `POP_TOKEN` (jamais dans un fichier). Fermer le terminal ou Forge arrête l'outil.
use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

/// Lignes gardées par terminal (les plus anciennes partent).
const MAX_LIGNES: usize = 3000;

struct Session {
    entree: ChildStdin,
    process: Child,
    lignes: Arc<Mutex<(usize, Vec<String>)>>,
    /// Pour relancer l'outil à l'identique (#483) : exécutable, arguments, dossier, clé.
    relance: (std::path::PathBuf, Vec<String>, std::path::PathBuf, String),
}

/// Agent Codex en direct (#621) : Codex n'a pas de conversation par flux ; chaque message lance
/// `codex exec --json`, puis `codex exec resume <session>` pour garder le fil.
struct SessionCodex {
    exe: PathBuf,
    /// `-c clé=valeur` de la connexion MCP à POP (la clé passe par POP_TOKEN).
    config: Vec<String>,
    dossier: PathBuf,
    token: String,
    /// Consigne de départ, jointe au premier message.
    consigne: Option<String>,
    session: Arc<Mutex<Option<String>>>,
    tour: Option<Child>,
    lignes: Arc<Mutex<(usize, Vec<String>)>>,
}

#[derive(Default)]
pub struct Directs(
    Mutex<HashMap<i64, Session>>,
    Mutex<HashMap<i64, SessionCodex>>,
);

impl Directs {
    /// Arrête tous les outils (fermeture de Forge).
    pub fn tout_arreter(&self) {
        for (_, mut s) in self.0.lock().unwrap().drain() {
            let _ = s.process.kill();
        }
        for (_, mut s) in self.1.lock().unwrap().drain() {
            if let Some(t) = s.tour.as_mut() {
                let _ = t.kill();
            }
        }
    }
}

/// Arguments de Claude Code en mode conversation par flux : la consigne de départ en invite système, les outils POP
/// autorisés (serveur MCP « pop »), le reste demande l'autorisation habituelle de Claude Code.
pub fn arguments_claude(config: &Path, consigne: &str) -> Vec<String> {
    vec![
        "-p".into(),
        "--input-format".into(),
        "stream-json".into(),
        "--output-format".into(),
        "stream-json".into(),
        "--verbose".into(),
        "--mcp-config".into(),
        config.to_string_lossy().into(),
        "--allowedTools".into(),
        "mcp__pop".into(),
        "--append-system-prompt".into(),
        consigne.into(),
    ]
}

/// Message de l'humain au format d'entrée de Claude Code.
pub fn message(texte: &str) -> String {
    serde_json::json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "text", "text": texte }] } })
        .to_string()
}

fn ajouter(l: &Arc<Mutex<(usize, Vec<String>)>>, ligne: String) {
    let mut g = l.lock().unwrap();
    g.1.push(ligne);
    if g.1.len() > MAX_LIGNES {
        let trop = g.1.len() - MAX_LIGNES;
        g.1.drain(..trop);
        g.0 += trop;
    }
}

/// Commande sans fenêtre de console : un .cmd (installation npm) passe par cmd /c, un .exe se lance directement.
fn commande(exe: &Path, args: &[String], dossier: &Path, token: &str) -> Command {
    let mut c = if exe
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd"))
    {
        let mut c = Command::new("cmd");
        c.arg("/c").arg(exe);
        c
    } else {
        Command::new(exe)
    };
    c.args(args)
        .current_dir(dossier)
        .env("POP_TOKEN", token)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const SANS_FENETRE: u32 = 0x0800_0000;
        c.creation_flags(SANS_FENETRE);
    }
    c
}

pub fn ouvrir(
    d: &Directs,
    agent: i64,
    exe: &Path,
    args: &[String],
    dossier: &Path,
    token: &str,
) -> Result<(), String> {
    let mut sessions = d.0.lock().unwrap();
    if let Some(s) = sessions.get_mut(&agent) {
        if s.process.try_wait().ok().flatten().is_none() {
            return Ok(());
        }
    }
    let mut c = commande(exe, args, dossier, token);
    c.stdin(Stdio::piped());
    let outil = exe
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut p = c.spawn().map_err(|e| {
        let m = format!("Lancement impossible : {e}");
        pop_link::journal::erreur("terminal", &format!("agent {agent} · {outil} : {m}"));
        m
    })?;
    pop_link::journal::info("terminal", &format!("agent {agent} · {outil} lancé"));
    let lignes = Arc::new(Mutex::new((0usize, Vec::new())));
    let sortie = p.stdout.take().ok_or("Sortie indisponible.")?;
    let erreurs = p.stderr.take().ok_or("Sortie d'erreur indisponible.")?;
    let l1 = lignes.clone();
    std::thread::spawn(move || {
        for l in BufReader::new(sortie).lines().map_while(Result::ok) {
            if !l.trim().is_empty() {
                ajouter(&l1, l);
            }
        }
        pop_link::journal::info("terminal", &format!("agent {agent} · outil arrêté"));
        ajouter(&l1, serde_json::json!({ "type": "fin" }).to_string());
    });
    let l2 = lignes.clone();
    std::thread::spawn(move || {
        for l in BufReader::new(erreurs).lines().map_while(Result::ok) {
            if !l.trim().is_empty() {
                pop_link::journal::erreur("terminal", &format!("agent {agent} · {l}"));
                ajouter(
                    &l2,
                    serde_json::json!({ "type": "erreur", "text": l }).to_string(),
                );
            }
        }
    });
    let entree = p.stdin.take().ok_or("Entrée indisponible.")?;
    // Une relance garde les lignes déjà affichées.
    if let Some(ancienne) = sessions.remove(&agent) {
        let (debut, l) = ancienne.lignes.lock().unwrap().clone();
        let mut g = lignes.lock().unwrap();
        g.0 = debut;
        g.1 = [l, std::mem::take(&mut g.1)].concat();
    }
    let relance = (
        exe.to_path_buf(),
        args.to_vec(),
        dossier.to_path_buf(),
        token.to_string(),
    );
    sessions.insert(
        agent,
        Session {
            entree,
            process: p,
            lignes,
            relance,
        },
    );
    Ok(())
}

/// Relance l'outil d'un terminal à l'identique (après une connexion à Claude Code, #483).
pub fn relancer(d: &Directs, agent: i64) -> Result<(), String> {
    // Codex relit sa connexion à chaque message : rien à relancer.
    if d.1.lock().unwrap().contains_key(&agent) {
        return Ok(());
    }
    let r = {
        let mut sessions = d.0.lock().unwrap();
        let s = sessions
            .get_mut(&agent)
            .ok_or("Ce terminal n'est plus ouvert : rouvrez-le avec « + Terminal ».")?;
        let _ = s.process.kill();
        let _ = s.process.wait();
        s.relance.clone()
    };
    ouvrir(d, agent, &r.0, &r.1, &r.2, &r.3)
}

pub fn ecrire(d: &Directs, agent: i64, texte: &str) -> Result<(), String> {
    if d.1.lock().unwrap().contains_key(&agent) {
        return ecrire_codex(d, agent, texte);
    }
    let mut sessions = d.0.lock().unwrap();
    let s = sessions
        .get_mut(&agent)
        .ok_or("Ce terminal n'est plus ouvert : rouvrez-le avec « + Terminal ».")?;
    let ligne = message(texte);
    writeln!(s.entree, "{ligne}")
        .and_then(|_| s.entree.flush())
        .map_err(|_| "L'outil s'est arrêté : rouvrez-le avec « + Terminal ».".to_string())?;
    ajouter(
        &s.lignes,
        serde_json::json!({ "type": "moi", "text": texte }).to_string(),
    );
    Ok(())
}

#[derive(Serialize)]
pub struct Lecture {
    lignes: Vec<String>,
    /// Position à redonner au prochain appel.
    suite: usize,
    vivant: bool,
}

/// Lignes reçues depuis `depuis` (position absolue).
pub fn lire(d: &Directs, agent: i64, depuis: usize) -> Option<Lecture> {
    if let Some(s) = d.1.lock().unwrap().get(&agent) {
        return Some(lecture(&s.lignes, depuis, true));
    }
    let mut sessions = d.0.lock().unwrap();
    let s = sessions.get_mut(&agent)?;
    let vivant = s.process.try_wait().ok().flatten().is_none();
    Some(lecture(&s.lignes, depuis, vivant))
}

fn lecture(l: &Arc<Mutex<(usize, Vec<String>)>>, depuis: usize, vivant: bool) -> Lecture {
    let g = l.lock().unwrap();
    let debut = depuis.max(g.0) - g.0;
    Lecture {
        lignes: g.1.get(debut.min(g.1.len())..).unwrap_or_default().to_vec(),
        suite: g.0 + g.1.len(),
        vivant,
    }
}

pub fn fermer(d: &Directs, agent: i64) {
    if let Some(mut s) = d.0.lock().unwrap().remove(&agent) {
        let _ = s.process.kill();
    }
    if let Some(mut s) = d.1.lock().unwrap().remove(&agent) {
        if let Some(t) = s.tour.as_mut() {
            let _ = t.kill();
        }
    }
}

pub fn actifs(d: &Directs) -> Vec<i64> {
    let mut sessions = d.0.lock().unwrap();
    let mut v = vec![];
    for (a, s) in sessions.iter_mut() {
        if s.process.try_wait().ok().flatten().is_none() {
            v.push(*a);
        }
    }
    v.extend(d.1.lock().unwrap().keys().copied());
    v
}

/// Connexion de Codex au serveur MCP de POP : l'adresse, et la clé lue dans POP_TOKEN (jamais écrite).
pub fn config_codex(serveur: &str) -> Vec<String> {
    let mcp = format!("{}/mcp", serveur.trim_end_matches('/'));
    vec![
        "-c".into(),
        format!("mcp_servers.pop.url={mcp}"),
        "-c".into(),
        "mcp_servers.pop.bearer_token_env_var=POP_TOKEN".into(),
    ]
}

/// Arguments d'un tour de Codex : nouvelle session, ou reprise de la session `session`.
pub fn arguments_codex(config: &[String], session: Option<&str>, message: &str) -> Vec<String> {
    let mut a = config.to_vec();
    a.extend([
        "exec".into(),
        "--json".into(),
        "--skip-git-repo-check".into(),
    ]);
    if let Some(id) = session {
        a.extend(["resume".into(), id.into()]);
    }
    a.push(message.into());
    a
}

pub fn ouvrir_codex(
    d: &Directs,
    agent: i64,
    exe: &Path,
    config: Vec<String>,
    dossier: &Path,
    token: &str,
    consigne: &str,
) {
    let mut sessions = d.1.lock().unwrap();
    if sessions.contains_key(&agent) {
        return;
    }
    let lignes = Arc::new(Mutex::new((0usize, Vec::new())));
    ajouter(
        &lignes,
        serde_json::json!({ "type": "system", "subtype": "init", "model": "codex" }).to_string(),
    );
    pop_link::journal::info("terminal", &format!("agent {agent} · codex prêt"));
    sessions.insert(
        agent,
        SessionCodex {
            exe: exe.to_path_buf(),
            config,
            dossier: dossier.to_path_buf(),
            token: token.to_string(),
            consigne: Some(consigne.to_string()),
            session: Arc::new(Mutex::new(None)),
            tour: None,
            lignes,
        },
    );
}

fn ecrire_codex(d: &Directs, agent: i64, texte: &str) -> Result<(), String> {
    let mut sessions = d.1.lock().unwrap();
    let s = sessions
        .get_mut(&agent)
        .ok_or("Ce terminal n'est plus ouvert : rouvrez-le avec « + Terminal ».")?;
    if let Some(t) = s.tour.as_mut() {
        if t.try_wait().ok().flatten().is_none() {
            return Err("Codex répond encore : attendez la fin de sa réponse.".into());
        }
    }
    let message = match s.consigne.take() {
        Some(c) => format!("{c}\n\n{texte}"),
        None => texte.to_string(),
    };
    let id = s.session.lock().unwrap().clone();
    let args = arguments_codex(&s.config, id.as_deref(), &message);
    let mut p = commande(&s.exe, &args, &s.dossier, &s.token)
        .spawn()
        .map_err(|e| {
            let m = format!("Lancement de Codex impossible : {e}");
            pop_link::journal::erreur("terminal", &format!("agent {agent} · {m}"));
            m
        })?;
    ajouter(
        &s.lignes,
        serde_json::json!({ "type": "moi", "text": texte }).to_string(),
    );
    let sortie = p.stdout.take().ok_or("Sortie indisponible.")?;
    let erreurs = p.stderr.take().ok_or("Sortie d'erreur indisponible.")?;
    // Codex écrit sa progression sur la sortie d'erreur : gardée pour le journal et montrée seulement en cas d'échec.
    let derniers = Arc::new(Mutex::new(Vec::<String>::new()));
    let d2 = derniers.clone();
    let err = std::thread::spawn(move || {
        for l in BufReader::new(erreurs).lines().map_while(Result::ok) {
            if !l.trim().is_empty() {
                pop_link::journal::info("terminal", &format!("agent {agent} · codex : {l}"));
                let mut g = d2.lock().unwrap();
                g.push(l);
                if g.len() > 5 {
                    g.remove(0);
                }
            }
        }
    });
    let (lignes, session) = (s.lignes.clone(), s.session.clone());
    let debut = std::time::Instant::now();
    std::thread::spawn(move || {
        let mut fini = false;
        for l in BufReader::new(sortie).lines().map_while(Result::ok) {
            let ms = debut.elapsed().as_millis() as u64;
            let t = traduire_codex(&l, ms);
            if let Some(id) = t.session {
                *session.lock().unwrap() = Some(id);
            }
            fini |= t.fin;
            for x in t.lignes {
                ajouter(&lignes, x);
            }
        }
        let _ = err.join();
        if !fini {
            let detail = derniers.lock().unwrap().join(" · ");
            let texte = if detail.is_empty() {
                "Codex s'est arrêté sans répondre.".to_string()
            } else {
                detail
            };
            ajouter(
                &lignes,
                serde_json::json!({ "type": "erreur", "text": texte }).to_string(),
            );
            ajouter(
                &lignes,
                serde_json::json!({ "type": "result", "is_error": true }).to_string(),
            );
        }
    });
    s.tour = Some(p);
    Ok(())
}

/// Lignes du terminal tirées d'un événement de `codex exec --json`, au format du terminal de Claude Code.
pub struct Traduction {
    pub lignes: Vec<String>,
    pub session: Option<String>,
    /// Fin du tour (réussi ou non).
    pub fin: bool,
}

pub fn traduire_codex(ligne: &str, ms: u64) -> Traduction {
    use serde_json::{json, Value};
    let mut t = Traduction {
        lignes: vec![],
        session: None,
        fin: false,
    };
    let Ok(v) = serde_json::from_str::<Value>(ligne) else {
        if !ligne.trim().is_empty() {
            t.lignes.push(ligne.to_string());
        }
        return t;
    };
    let texte = |x: &Value| x.as_str().unwrap_or_default().to_string();
    let item = &v["item"];
    let genre = item["type"]
        .as_str()
        .or(item["item_type"].as_str())
        .unwrap_or("");
    match v["type"].as_str().unwrap_or("") {
        "thread.started" | "thread.resumed" => t.session = v["thread_id"].as_str().map(String::from),
        "item.started" => match genre {
            "mcp_tool_call" => t.lignes.push(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use",
                "name": format!("mcp__{}__{}", texte(&item["server"]), texte(&item["tool"])), "input": item["arguments"].clone() }] } }).to_string()),
            "command_execution" => t.lignes.push(json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use",
                "name": "commande", "input": texte(&item["command"]) }] } }).to_string()),
            _ => {}
        },
        "item.completed" => match genre {
            "agent_message" | "assistant_message" => t.lignes.push(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": texte(&item["text"]) }] } }).to_string()),
            "mcp_tool_call" | "command_execution" => {
                let erreur = item["status"].as_str() == Some("failed") || !item["error"].is_null();
                let contenu = if !item["error"].is_null() {
                    item["error"]["message"].as_str().map(String::from).unwrap_or_else(|| item["error"].to_string())
                } else if genre == "command_execution" {
                    texte(&item["aggregated_output"])
                } else {
                    item["result"]["content"][0]["text"].as_str().map(String::from).unwrap_or_else(|| texte(&item["status"]))
                };
                t.lignes.push(json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "is_error": erreur, "content": contenu }] } }).to_string());
            }
            "error" => t.lignes.push(json!({ "type": "erreur", "text": texte(&item["message"]) }).to_string()),
            _ => {}
        },
        "turn.completed" => {
            t.fin = true;
            t.lignes.push(json!({ "type": "result", "is_error": false, "duration_ms": ms }).to_string());
        }
        "turn.failed" | "error" => {
            t.fin = true;
            let m = v["error"]["message"].as_str().or(v["message"].as_str()).unwrap_or("Codex a échoué.");
            t.lignes.push(json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": m }] } }).to_string());
            t.lignes.push(json!({ "type": "result", "is_error": true, "duration_ms": ms }).to_string());
        }
        _ => {}
    }
    t
}

#[cfg(test)]
mod tests {
    #[test]
    fn codex_arguments() {
        let c = super::config_codex("https://pop-uefn.com/");
        assert_eq!(c[1], "mcp_servers.pop.url=https://pop-uefn.com/mcp");
        let a = super::arguments_codex(&c, None, "Bonjour");
        assert_eq!(
            &a[4..],
            ["exec", "--json", "--skip-git-repo-check", "Bonjour"]
        );
        let b = super::arguments_codex(&c, Some("th_1"), "Suite");
        assert_eq!(
            &b[4..],
            [
                "exec",
                "--json",
                "--skip-git-repo-check",
                "resume",
                "th_1",
                "Suite"
            ]
        );
    }

    #[test]
    fn codex_traduction() {
        let t = super::traduire_codex(r#"{"type":"thread.started","thread_id":"th_9"}"#, 0);
        assert_eq!(t.session.as_deref(), Some("th_9"));
        let t = super::traduire_codex(
            r#"{"type":"item.completed","item":{"id":"i3","type":"agent_message","text":"Prêt."}}"#,
            0,
        );
        assert!(
            t.lignes[0].contains(r#""text":"Prêt.""#)
                && t.lignes[0].contains(r#""type":"assistant""#)
        );
        let t = super::traduire_codex(
            r#"{"type":"item.started","item":{"id":"i1","type":"mcp_tool_call","server":"pop","tool":"list_tasks","arguments":{}}}"#,
            0,
        );
        assert!(t.lignes[0].contains("mcp__pop__list_tasks"));
        let t = super::traduire_codex(
            r#"{"type":"item.completed","item":{"id":"i1","type":"mcp_tool_call","server":"pop","tool":"list_tasks","status":"completed","result":{"content":[{"type":"text","text":"3 tâches"}]}}}"#,
            0,
        );
        assert!(t.lignes[0].contains("3 tâches") && t.lignes[0].contains(r#""is_error":false"#));
        let t = super::traduire_codex(r#"{"type":"turn.completed","usage":{}}"#, 1200);
        assert!(t.fin && t.lignes[0].contains(r#""duration_ms":1200"#));
        let t = super::traduire_codex(
            r#"{"type":"turn.failed","error":{"message":"Not logged in"}}"#,
            5,
        );
        assert!(
            t.fin
                && t.lignes[0].contains("Not logged in")
                && t.lignes[1].contains(r#""is_error":true"#)
        );
    }

    use super::*;

    #[test]
    fn message_et_arguments() {
        let m: serde_json::Value = serde_json::from_str(&message("dis \"bonjour\"")).unwrap();
        assert_eq!(m["type"], "user");
        assert_eq!(m["message"]["content"][0]["text"], "dis \"bonjour\"");
        let a = arguments_claude(Path::new("c.json"), "Consigne");
        let pos = |x: &str| a.iter().position(|y| y == x).unwrap();
        assert_eq!(a[pos("--input-format") + 1], "stream-json");
        assert_eq!(a[pos("--output-format") + 1], "stream-json");
        assert_eq!(a[pos("--mcp-config") + 1], "c.json");
        assert_eq!(a[pos("--append-system-prompt") + 1], "Consigne");
    }

    /// Un faux outil (cat sous Unix) : ce qu'on écrit ressort, dans l'ordre, et la session s'arrête à la fermeture.
    #[cfg(unix)]
    #[test]
    fn aller_retour() {
        let d = Directs::default();
        ouvrir(
            &d,
            7,
            Path::new("/bin/cat"),
            &[],
            Path::new("/tmp"),
            "pop_x",
        )
        .unwrap();
        ecrire(&d, 7, "bonjour").unwrap();
        let mut l = vec![];
        for _ in 0..50 {
            l = lire(&d, 7, 0).unwrap().lignes;
            if l.len() >= 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(l.iter().any(|x| x.contains("\"moi\"")), "{l:?}");
        assert!(
            l.iter()
                .any(|x| x.contains("\"user\"") && x.contains("bonjour")),
            "{l:?}"
        );
        let r = lire(&d, 7, 0).unwrap();
        assert!(r.vivant && lire(&d, 7, r.suite).unwrap().lignes.is_empty());
        assert_eq!(actifs(&d), [7]);
        // Relance : même outil, lignes gardées, de nouveau vivant.
        let avant = lire(&d, 7, 0).unwrap().lignes.len();
        relancer(&d, 7).unwrap();
        let r = lire(&d, 7, 0).unwrap();
        assert!(r.vivant && r.lignes.len() >= avant, "{:?}", r.lignes);
        fermer(&d, 7);
        assert!(lire(&d, 7, 0).is_none() && actifs(&d).is_empty());
    }
}
