//! Rester connecté (#536) : jeton de reprise de session de POP, gardé par Forge sur le PC. La WebView de Forge peut
//! perdre son cookie (fermeture brutale, mise à jour) ; au lancement, la page de POP présente ce jeton pour rouvrir la
//! session sans redemander les identifiants. Sous Windows, le fichier est chiffré pour l'utilisateur (DPAPI) ; il est
//! rangé dans « %LOCALAPPDATA%\POP Forge », que l'installateur et ses mises à jour ne touchent pas.
//!
//! Interface locale (#1292, interrupteur `POP_FORGE_INTERFACE`) : le fichier garde le jeton de reprise **du VPS**, que
//! Forge présente lui-même au lancement ([`vps_lire`], [`vps_ecrire`]) ; la page, servie par le serveur local, reçoit à
//! la place le code de reprise de sa session locale, gardé en mémoire seulement ([`jeton_lire`], [`jeton_ecrire`]).
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

/// Vrai quand la page est servie par le serveur local de Forge (#1292).
static INTERFACE_LOCALE: AtomicBool = AtomicBool::new(false);
/// Code de reprise de la session locale, pour la page (jamais écrit sur le disque).
static CODE_LOCAL: Mutex<Option<String>> = Mutex::new(None);

/// Passe la page en interface locale (#1292) : `jeton_lire`/`jeton_ecrire` servent alors le code local.
pub fn interface_locale(code: Option<String>) {
    INTERFACE_LOCALE.store(true, Ordering::Relaxed);
    if let Ok(mut c) = CODE_LOCAL.lock() {
        *c = code;
    }
}

fn fichier() -> PathBuf {
    pop_link::blender::dossier()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(std::env::temp_dir)
        .join("session.jeton")
}

#[cfg(windows)]
fn chiffrer(d: &[u8], proteger: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::*;
    let entree = CRYPT_INTEGER_BLOB {
        cbData: d.len() as u32,
        pbData: d.as_ptr() as *mut u8,
    };
    let mut sortie = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        if proteger {
            CryptProtectData(
                &entree,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut sortie,
            )
        } else {
            CryptUnprotectData(
                &entree,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut sortie,
            )
        }
    };
    if ok == 0 || sortie.pbData.is_null() {
        return None;
    }
    let v = unsafe { std::slice::from_raw_parts(sortie.pbData, sortie.cbData as usize) }.to_vec();
    unsafe { LocalFree(sortie.pbData as _) };
    Some(v)
}

#[cfg(not(windows))]
fn chiffrer(d: &[u8], _proteger: bool) -> Option<Vec<u8>> {
    Some(d.to_vec())
}

/// Le jeton de reprise de la page, s'il y en a un.
#[tauri::command]
pub fn jeton_lire() -> Option<String> {
    if INTERFACE_LOCALE.load(Ordering::Relaxed) {
        return CODE_LOCAL.lock().ok().and_then(|c| c.clone());
    }
    vps_lire()
}

/// Garde le jeton de la page (ou l'efface avec `None`, à la déconnexion).
#[tauri::command]
pub fn jeton_ecrire(jeton: Option<String>) -> Result<(), String> {
    if INTERFACE_LOCALE.load(Ordering::Relaxed) {
        if let Ok(mut c) = CODE_LOCAL.lock() {
            *c = jeton.filter(|j| !j.is_empty());
        }
        return Ok(());
    }
    vps_ecrire(jeton)
}

/// Le jeton de reprise du VPS gardé sur le PC, s'il y en a un.
pub fn vps_lire() -> Option<String> {
    let d = std::fs::read(fichier()).ok()?;
    String::from_utf8(chiffrer(&d, false)?)
        .ok()
        .filter(|s| !s.is_empty())
}

/// Garde le jeton de reprise du VPS (ou l'efface avec `None`).
pub fn vps_ecrire(jeton: Option<String>) -> Result<(), String> {
    let f = fichier();
    match jeton.filter(|j| !j.is_empty()) {
        None => {
            let _ = std::fs::remove_file(&f);
            Ok(())
        }
        Some(j) => {
            if let Some(p) = f.parent() {
                std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let c = chiffrer(j.as_bytes(), true).ok_or("Chiffrement du jeton impossible.")?;
            std::fs::write(&f, c).map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecrire_lire_effacer() {
        std::env::set_var(
            "LOCALAPPDATA",
            std::env::temp_dir().join(format!("pop-jeton-{}", std::process::id())),
        );
        assert_eq!(jeton_lire(), None);
        jeton_ecrire(Some("abc".into())).unwrap();
        assert_eq!(jeton_lire().as_deref(), Some("abc"));
        jeton_ecrire(None).unwrap();
        assert_eq!(jeton_lire(), None);
        // Interface locale (#1292) : la page lit et écrit le code local en mémoire ; le fichier reste celui du VPS.
        vps_ecrire(Some("vps".into())).unwrap();
        interface_locale(Some("local".into()));
        assert_eq!(jeton_lire().as_deref(), Some("local"));
        jeton_ecrire(Some("local-2".into())).unwrap();
        assert_eq!(jeton_lire().as_deref(), Some("local-2"));
        assert_eq!(vps_lire().as_deref(), Some("vps"));
        jeton_ecrire(None).unwrap();
        assert_eq!(jeton_lire(), None);
        assert_eq!(vps_lire().as_deref(), Some("vps"));
        vps_ecrire(None).unwrap();
    }
}
