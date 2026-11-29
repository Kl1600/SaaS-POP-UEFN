//! Dictée vocale locale (#356) : on garde le raccourci appuyé, Forge enregistre le micro, puis whisper.cpp
//! (licence MIT) transcrit sur le PC. Aucun son ne quitte le PC. Le modèle « large-v3-turbo q5_0 » (547 Mio) est
//! téléchargé au premier usage, seulement après l'accord de l'utilisateur, et vérifié par son empreinte SHA-1.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use tauri::{AppHandle, Manager};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

const FICHIER: &str = "ggml-large-v3-turbo-q5_0.bin";
const URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin";
/// Taille et empreinte publiées par whisper.cpp (models/README.md).
pub const TAILLE: u64 = 574_041_195;
const SHA1: &str = "e050f7970618a659205450ad97eb95a18d69c9ee";
/// Au-delà, l'enregistrement s'arrête (une consigne, pas une réunion).
const SECONDES_MAX: usize = 120;

#[derive(Default)]
pub struct Dictee {
    recu: AtomicU64,
    en_cours: AtomicBool,
    enregistrement: Mutex<Option<Enregistrement>>,
    modele: Mutex<Option<Arc<WhisperContext>>>,
}

struct Enregistrement {
    arret: mpsc::Sender<()>,
    fil: std::thread::JoinHandle<Result<(Vec<f32>, u32), String>>,
    /// Texte en direct (#477, #685) : phrases finies gardées, phrase en cours retranscrite.
    direct: Arc<Mutex<Direct>>,
    echantillons: Arc<Mutex<Vec<f32>>>,
    en_cours: Arc<AtomicBool>,
    transcripteur: Option<std::thread::JoinHandle<()>>,
    /// Nom du micro utilisé (#488), montré pendant la dictée et dans les erreurs.
    micro: String,
    taux: Arc<AtomicU64>,
}

/// Texte en direct (#685) : les phrases finies (suivies d'une pause) sont gardées et plus jamais retranscrites ;
/// seule la phrase en cours l'est, depuis l'échantillon `debut`.
#[derive(Default, Clone)]
struct Direct {
    version: u64,
    valide: String,
    debut: usize,
    provisoire: String,
    /// Longueur de son (en échantillons, depuis le début) couverte par `valide` + `provisoire`.
    couvert: usize,
}

impl Direct {
    fn texte(&self) -> String {
        joindre(&self.valide, &self.provisoire)
    }
}

fn joindre(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a} {b}"),
    }
}

/// Une phrase vient de finir (#685) : au moins 1 s de son avec de la voix, puis une pause d'une demi-seconde
/// (niveau retombé sous 15 % du plus fort de la phrase).
fn pause(son: &[f32], taux: usize) -> bool {
    let demi = taux / 2;
    if taux == 0 || son.len() < taux + demi {
        return false;
    }
    let (voix, fin) = son.split_at(son.len() - demi);
    let fort = crete(voix);
    fort > SILENCE * 5.0 && crete(fin) < (fort * 0.15).max(SILENCE * 2.0)
}

/// Au-delà, une phrase sans pause est quand même gardée (whisper ne lit que 30 s à la fois).
const SECONDES_PHRASE: usize = 25;

fn chemin(app: &AppHandle) -> Result<PathBuf, String> {
    let d = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("modeles");
    Ok(d.join(FICHIER))
}

#[derive(Serialize)]
pub struct Etat {
    /// Le modèle est sur le PC.
    modele: bool,
    /// Taille à télécharger, en octets (annoncée avant tout téléchargement).
    taille: u64,
    /// Téléchargement en cours : octets reçus.
    recu: Option<u64>,
}

#[tauri::command]
pub fn dictee_etat(app: AppHandle, d: tauri::State<'_, Dictee>) -> Result<Etat, String> {
    let p = chemin(&app)?;
    Ok(Etat {
        modele: p.metadata().map(|m| m.len() == TAILLE).unwrap_or(false),
        taille: TAILLE,
        recu: d
            .en_cours
            .load(Ordering::Relaxed)
            .then(|| d.recu.load(Ordering::Relaxed)),
    })
}

/// Télécharge le modèle (appelé seulement après l'accord de l'utilisateur dans Forge). Vérifie taille et SHA-1
/// avant de le garder ; un fichier incomplet ou altéré est supprimé.
#[tauri::command]
pub async fn dictee_telecharger(app: AppHandle, d: tauri::State<'_, Dictee>) -> Result<(), String> {
    if d.en_cours.swap(true, Ordering::SeqCst) {
        return Err("Téléchargement déjà en cours.".into());
    }
    d.recu.store(0, Ordering::Relaxed);
    let r = telecharger(&app, &d).await;
    d.en_cours.store(false, Ordering::SeqCst);
    r
}

async fn telecharger(app: &AppHandle, d: &Dictee) -> Result<(), String> {
    let dest = chemin(app)?;
    std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    let part = dest.with_extension("part");
    let mut rep = reqwest::get(URL)
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Téléchargement du modèle impossible : {e}"))?;
    let mut f = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut h = Sha1::new();
    let mut n = 0u64;
    while let Some(c) = rep
        .chunk()
        .await
        .map_err(|e| format!("Téléchargement interrompu : {e}"))?
    {
        use std::io::Write;
        f.write_all(&c).map_err(|e| e.to_string())?;
        h.update(&c);
        n += c.len() as u64;
        d.recu.store(n, Ordering::Relaxed);
    }
    drop(f);
    let empreinte: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if n != TAILLE || empreinte != SHA1 {
        let _ = std::fs::remove_file(&part);
        return Err("Le modèle téléchargé est incomplet ou altéré : réessayez.".into());
    }
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())
}

/// Commence l'enregistrement du micro par défaut (raccourci appuyé).
// Asynchrone : charger le modèle la première fois prend quelques secondes, sans figer la fenêtre.
#[tauri::command]
pub async fn dictee_debut(
    app: AppHandle,
    d: tauri::State<'_, Dictee>,
    langue: Option<String>,
) -> Result<(), String> {
    let mut e = d.enregistrement.lock().unwrap();
    if e.is_some() {
        return Ok(());
    }
    let (arret, attente) = mpsc::channel::<()>();
    let (pret, ok) = mpsc::channel::<Result<String, String>>();
    let echantillons = Arc::new(Mutex::new(Vec::<f32>::new()));
    let taux_partage = Arc::new(AtomicU64::new(0));
    let (ech, tx) = (echantillons.clone(), taux_partage.clone());
    // Le flux du micro n'est pas transférable entre fils : il vit dans son propre fil jusqu'à l'arrêt.
    let fil = std::thread::spawn(move || {
        let echantillons = ech;
        let flux = (|| {
            let micro = cpal::default_host()
                .default_input_device()
                .ok_or("Aucun micro trouvé.")?;
            let nom = micro.name().unwrap_or_else(|_| "micro par défaut".into());
            let cfg = micro
                .default_input_config()
                .map_err(|e| format!("Micro « {nom} » indisponible : {e}"))?;
            let (taux, canaux) = (cfg.sample_rate().0, cfg.channels() as usize);
            let max = taux as usize * SECONDES_MAX;
            let e2 = echantillons.clone();
            let ajouter = move |mono: &mut dyn Iterator<Item = f32>| {
                let mut v = e2.lock().unwrap();
                if v.len() < max {
                    v.extend(mono);
                }
            };
            let err = |e: cpal::StreamError| {
                eprintln!("micro : {e}");
                pop_link::journal::erreur("micro", &e.to_string());
            };
            let flux = match cfg.sample_format() {
                cpal::SampleFormat::F32 => micro.build_input_stream(
                    &cfg.into(),
                    move |x: &[f32], _: &_| {
                        ajouter(
                            &mut x
                                .chunks(canaux)
                                .map(|c| c.iter().sum::<f32>() / c.len() as f32),
                        )
                    },
                    err,
                    None,
                ),
                cpal::SampleFormat::I16 => micro.build_input_stream(
                    &cfg.into(),
                    move |x: &[i16], _: &_| {
                        ajouter(&mut x.chunks(canaux).map(|c| {
                            c.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / c.len() as f32
                        }))
                    },
                    err,
                    None,
                ),
                cpal::SampleFormat::U16 => micro.build_input_stream(
                    &cfg.into(),
                    move |x: &[u16], _: &_| {
                        ajouter(&mut x.chunks(canaux).map(|c| {
                            c.iter()
                                .map(|&s| (s as f32 - 32768.0) / 32768.0)
                                .sum::<f32>()
                                / c.len() as f32
                        }))
                    },
                    err,
                    None,
                ),
                f => return Err(format!("Format de micro non pris en charge : {f}")),
            }
            .map_err(|e| format!("Micro indisponible : {e}"))?;
            flux.play()
                .map_err(|e| format!("Micro indisponible : {e}"))?;
            Ok::<_, String>((flux, taux, nom))
        })();
        match flux {
            Err(e) => {
                let _ = pret.send(Err(e.clone()));
                Err(e)
            }
            Ok((flux, taux, nom)) => {
                tx.store(taux as u64, Ordering::SeqCst);
                let _ = pret.send(Ok(nom));
                let _ = attente.recv();
                drop(flux);
                let v = std::mem::take(&mut *echantillons.lock().unwrap());
                Ok((v, taux))
            }
        }
    });
    let micro = ok.recv().map_err(|e| e.to_string())??;
    // Transcription en temps réel (#477, #685) : tant qu'on parle, on retranscrit la phrase en cours dès que la
    // transcription précédente est finie ; une phrase suivie d'une pause est gardée. La page affiche ce texte.
    let direct = Arc::new(Mutex::new(Direct::default()));
    let en_cours = Arc::new(AtomicBool::new(true));
    let modele = charger(&app, &d).ok();
    let transcripteur = modele.map(|m| {
        let (p, c, ech, tx) = (
            direct.clone(),
            en_cours.clone(),
            echantillons.clone(),
            taux_partage.clone(),
        );
        let langue = langue_sure(langue);
        std::thread::spawn(move || {
            let mut deja = 0usize;
            while c.load(Ordering::SeqCst) {
                let taux = tx.load(Ordering::SeqCst) as usize;
                let debut = p.lock().unwrap().debut;
                let (phrase, total) = {
                    let v = ech.lock().unwrap();
                    (v[debut.min(v.len())..].to_vec(), v.len())
                };
                // Au moins 0,4 s de nouveau son avant de retranscrire.
                if taux == 0 || phrase.len() < taux / 2 || total < deja + taux * 2 / 5 {
                    std::thread::sleep(std::time::Duration::from_millis(80));
                    continue;
                }
                deja = total;
                let finie = phrase.len() >= taux * SECONDES_PHRASE || pause(&phrase, taux);
                if crete(&phrase) < SILENCE {
                    // Que du silence : rien à transcrire ; une longue attente repart de zéro.
                    if finie {
                        p.lock().unwrap().debut = total;
                    }
                    continue;
                }
                if let Ok(t) = transcrire(&m, &a_16k(&phrase, taux as u32), &langue) {
                    let mut g = p.lock().unwrap();
                    g.version += 1;
                    if finie {
                        g.valide = joindre(&g.valide, &t);
                        g.provisoire.clear();
                        g.debut = total;
                    } else {
                        g.provisoire = t;
                    }
                    g.couvert = total;
                }
            }
        })
    });
    *e = Some(Enregistrement {
        arret,
        fil,
        direct,
        echantillons,
        en_cours,
        transcripteur,
        micro,
        taux: taux_partage,
    });
    Ok(())
}

fn langue_sure(langue: Option<String>) -> String {
    langue
        .filter(|l| l.len() == 2 && l.chars().all(|c| c.is_ascii_lowercase()))
        .unwrap_or_else(|| "fr".into())
}

/// Modèle chargé une seule fois (le premier chargement prend quelques secondes).
fn charger(app: &AppHandle, d: &Dictee) -> Result<Arc<WhisperContext>, String> {
    let mut m = d.modele.lock().unwrap();
    if let Some(c) = &*m {
        return Ok(c.clone());
    }
    let p = chemin(app)?;
    if !p.exists() {
        return Err("Le modèle de dictée n'est pas installé.".into());
    }
    let c = Arc::new(
        WhisperContext::new_with_params(&p, WhisperContextParameters::default())
            .map_err(|e| format!("Modèle de dictée illisible : {e}"))?,
    );
    *m = Some(c.clone());
    Ok(c)
}

#[derive(Serialize)]
pub struct Partiel {
    version: u64,
    texte: String,
    /// Niveau du micro sur le dernier dixième de seconde, de 0 à 1 (#488).
    niveau: f32,
    /// Plus fort niveau depuis le début.
    pic: f32,
    micro: String,
}

/// Niveau (crête) d'un morceau de son.
fn crete(son: &[f32]) -> f32 {
    son.iter().fold(0f32, |m, x| m.max(x.abs()))
}

/// En dessous, le micro ne capte rien : coupé, muet, ou refusé par Windows (le son reçu est alors du silence pur).
const SILENCE: f32 = 0.002;

fn muet(micro: &str) -> String {
    format!("Le micro « {micro} » ne capte aucun son. Vérifiez qu'il n'est pas coupé, puis dans Windows : Paramètres → Confidentialité et sécurité → Microphone → « Autoriser les applications de bureau à accéder au microphone » activé, et Paramètres → Système → Son → Entrée : le bon micro par défaut.")
}

/// Texte provisoire pendant qu'on parle (#477) : la page le relit et l'écrit dans le champ.
#[tauri::command]
pub fn dictee_partiel(d: tauri::State<'_, Dictee>) -> Option<Partiel> {
    let e = d.enregistrement.lock().unwrap();
    let e = e.as_ref()?;
    let g = e.direct.lock().unwrap().clone();
    let taux = e.taux.load(Ordering::SeqCst) as usize;
    let (niveau, pic) = {
        let v = e.echantillons.lock().unwrap();
        (crete(&v[v.len().saturating_sub(taux / 10)..]), crete(&v))
    };
    Some(Partiel {
        version: g.version,
        texte: g.texte(),
        niveau,
        pic,
        micro: e.micro.clone(),
    })
}

/// Raccourci relâché : arrête le micro et rend le texte transcrit (vide si rien n'a été dit).
#[tauri::command]
pub async fn dictee_fin(
    app: AppHandle,
    d: tauri::State<'_, Dictee>,
    langue: Option<String>,
) -> Result<String, String> {
    let e = d
        .enregistrement
        .lock()
        .unwrap()
        .take()
        .ok_or("Aucune dictée en cours.")?;
    let _ = e.arret.send(());
    e.en_cours.store(false, Ordering::SeqCst);
    let (son, taux) = e.fil.join().map_err(|_| "Erreur du micro.".to_string())??;
    // Plus de transcriptions en parallèle (#685) : on laisse finir le passage en direct en cours (une phrase au plus)
    // au lieu de lancer la transcription finale à côté, ce qui doublait le temps.
    if let Some(t) = e.transcripteur {
        let _ = tokio::task::spawn_blocking(move || t.join()).await;
    }
    let direct = e.direct.lock().unwrap().clone();
    let deja = direct.texte();
    if son.len() < taux as usize / 4 {
        return Ok(deja);
    }
    // Silence pur (#488) : micro coupé ou accès refusé par Windows. On le dit au lieu de « rien entendu ».
    if crete(&son) < SILENCE {
        return Err(muet(&e.micro));
    }
    // La phrase en cours est toujours retranscrite au relâchement (#713) : le texte en direct a pu venir d'un bout de
    // son trop court, où Whisper invente (« Merci. »). Les phrases finies sont déjà là.
    let reste = son[direct.debut.min(son.len())..].to_vec();
    if crete(&reste) < SILENCE {
        return Ok(deja);
    }
    let modele = charger(&app, &d)?;
    let langue = langue_sure(langue);
    let t = tokio::task::spawn_blocking(move || transcrire(&modele, &a_16k(&reste, taux), &langue))
        .await
        .map_err(|e| e.to_string())??;
    // La transcription finale remplace le texte provisoire de la phrase en cours, même vide (#713).
    Ok(joindre(&direct.valide, &t))
}

fn transcrire(modele: &WhisperContext, son: &[f32], langue: &str) -> Result<String, String> {
    let mut etat = modele.create_state().map_err(|e| e.to_string())?;
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some(langue));
    p.set_n_threads(
        std::thread::available_parallelism()
            .map(|n| n.get().min(16) as i32)
            .unwrap_or(4),
    );
    p.set_print_special(false);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    p.set_no_context(true);
    // Rapide (#484) : pas d'horodatage, un seul segment, pas de nouvel essai à plus haute température, et une fenêtre
    // audio à la taille du son (whisper calcule sinon toujours 30 s : jusqu'à 10 fois plus lent pour 3 s de voix).
    p.set_no_timestamps(true);
    p.set_single_segment(true);
    p.set_temperature_inc(0.0);
    // Pas de jetons hors parole (« [musique] », « ♪ ») : une des sources des phrases inventées (#713).
    p.set_suppress_nst(true);
    // Pas de fenêtre audio réduite (#488) : avec large-v3-turbo, elle rendait souvent un texte vide. Et whisper
    // ignore un son de moins d'une seconde : on le complète par du silence.
    let mut son = son.to_vec();
    if son.len() < 17_600 {
        son.resize(17_600, 0.0);
    }
    etat.full(p, &son)
        .map_err(|e| format!("Transcription impossible : {e}"))?;
    let mut texte = String::new();
    for s in etat.as_iter() {
        if let Ok(t) = s.to_str_lossy() {
            texte.push_str(&t);
        }
    }
    let texte = nettoyer(&texte);
    Ok(if inventee(&texte) {
        String::new()
    } else {
        texte
    })
}

/// Phrases que Whisper invente sur un son court ou calme (#713) : elles viennent des sous-titres de son entraînement.
/// Écartées seulement quand elles sont tout le texte.
fn inventee(t: &str) -> bool {
    let n: String = t
        .to_lowercase()
        .replace('’', "'")
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '\'' | '-' | '.'))
        .collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = n
        .trim_end_matches(|c: char| c == '.' || c == ' ')
        .to_string();
    const CONNUES: &[&str] = &[
        "merci",
        "merci beaucoup",
        "merci à tous",
        "merci d'avoir regardé",
        "merci d'avoir regardé cette vidéo",
        "merci de votre attention",
        "sous-titrage st' 501",
        "sous-titrage st 501",
        "sous-titrage société radio-canada",
        "sous-titrage societe radio-canada",
        "thank you",
        "thanks for watching",
        "you",
        "bye",
    ];
    !n.is_empty()
        && (CONNUES.contains(&n.as_str())
            || n.starts_with("sous-titres réalisés")
            || n.starts_with("sous-titres par")
            || n.starts_with("sous-titrage")
            || n.contains("amara.org")
            || n.contains("amaraorg"))
}

/// Retire les marques de whisper qui ne sont pas des mots : « [BLANK_AUDIO] », « (musique) »…
fn nettoyer(t: &str) -> String {
    let mut out = String::new();
    let mut prof = 0i32;
    for c in t.chars() {
        match c {
            '[' | '(' => prof += 1,
            ']' | ')' if prof > 0 => prof -= 1,
            _ if prof == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Rééchantillonne en 16 kHz (format attendu par whisper), par interpolation linéaire.
fn a_16k(son: &[f32], taux: u32) -> Vec<f32> {
    if taux == 16_000 || son.is_empty() {
        return son.to_vec();
    }
    let ratio = taux as f64 / 16_000.0;
    // Passe-bas avant de réduire (#713) : moyenne glissante sur la largeur d'un échantillon de sortie, sinon les aigus
    // se replient dans la voix et la brouillent.
    let largeur = ratio.round().max(1.0) as usize;
    let filtre: Vec<f32>;
    let son: &[f32] = if largeur > 1 {
        // Fenêtre centrée (pas de décalage) : sommes cumulées.
        let mut cumul = Vec::with_capacity(son.len() + 1);
        cumul.push(0.0f64);
        for &x in son {
            cumul.push(cumul.last().unwrap() + x as f64);
        }
        let demi = largeur / 2;
        filtre = (0..son.len())
            .map(|i| {
                let (lo, hi) = (i.saturating_sub(demi), (i + demi + 1).min(son.len()));
                ((cumul[hi] - cumul[lo]) / (hi - lo) as f64) as f32
            })
            .collect();
        &filtre
    } else {
        son
    };
    let n = (son.len() as f64 / ratio) as usize;
    (0..n)
        .map(|i| {
            let x = i as f64 * ratio;
            let j = x as usize;
            let f = (x - j as f64) as f32;
            let a = son[j];
            let b = *son.get(j + 1).unwrap_or(&a);
            a + (b - a) * f
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrases_inventees_ecartees() {
        for t in [
            "Merci.",
            "merci !",
            "Merci beaucoup.",
            "Sous-titrage ST' 501",
            "Sous-titres réalisés par la communauté d'Amara.org",
            "Merci d’avoir regardé.",
        ] {
            assert!(inventee(t), "{t}");
        }
        for t in ["Test", "Merci pour le blockout, ajoute un arbre.", ""] {
            assert!(!inventee(t), "{t}");
        }
    }

    #[test]
    fn reechantillonnage_filtre() {
        // Un son à 20 kHz (au-dessus de ce que garde le 16 kHz) disparaît presque, une voix à 300 Hz reste.
        let aigu: Vec<f32> = (0..48_000)
            .map(|i| ((i as f32) * std::f32::consts::PI * 2.0 * 20_000.0 / 48_000.0).sin())
            .collect();
        let grave: Vec<f32> = (0..48_000)
            .map(|i| ((i as f32) * std::f32::consts::PI * 2.0 * 300.0 / 48_000.0).sin())
            .collect();
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        assert!(rms(&a_16k(&aigu, 48_000)) < 0.35);
        assert!(rms(&a_16k(&grave, 48_000)) > 0.6);
        assert_eq!(a_16k(&grave, 48_000).len(), 16_000);
    }

    #[test]
    fn marques_retirees() {
        assert_eq!(nettoyer(" [BLANK_AUDIO]"), "");
        assert_eq!(nettoyer(" Bonjour (musique) à tous "), "Bonjour à tous");
        assert!(crete(&[0.0, -0.5, 0.2]) == 0.5);
        assert!(muet("Micro").contains("Confidentialité"));
    }

    #[test]
    fn phrases_coupees_aux_pauses() {
        let taux = 16_000;
        let voix: Vec<f32> = (0..taux * 2)
            .map(|i| (i as f32 / 7.0).sin() * 0.3)
            .collect();
        let mut avec_pause = voix.clone();
        avec_pause.extend(std::iter::repeat(0.001).take(taux / 2 + 10));
        assert!(pause(&avec_pause, taux), "voix puis demi-seconde de calme");
        assert!(!pause(&voix, taux), "on parle encore");
        assert!(
            !pause(&vec![0.0; taux * 3], taux),
            "silence seul : pas une phrase"
        );
        assert!(!pause(&avec_pause[taux * 2 - 100..], taux), "trop court");
        assert_eq!(joindre("Bonjour", "à tous"), "Bonjour à tous");
        assert_eq!(joindre("", "à tous"), "à tous");
        let d = Direct {
            valide: "Une phrase.".into(),
            provisoire: "Et la".into(),
            ..Default::default()
        };
        assert_eq!(d.texte(), "Une phrase. Et la");
    }

    #[test]
    fn reechantillonnage() {
        let s: Vec<f32> = (0..48_000).map(|i| (i as f32 / 48.0).sin()).collect();
        let r = a_16k(&s, 48_000);
        assert_eq!(r.len(), 16_000);
        assert!((r[100] - s[300]).abs() < 1e-3);
        assert_eq!(a_16k(&s[..10], 16_000).len(), 10);
    }
}
