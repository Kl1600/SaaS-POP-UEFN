//! Quel projet est ouvert dans UEFN (#1376) ? Le serveur MCP d'UEFN répond aussi depuis son écran d'accueil : une réponse
//! ne suffit pas à dire « connecté ». Constaté le 23/12/2026 (UEFN 44.10) : un projet ouvert monte la racine
//! `/<module>` (clé de `bindings.modules` dans son `.uefnproject`) ; sur l'accueil il n'y en a aucune et le monde est
//! `/Temp/Untitled_0.Untitled`. Un niveau neuf d'un projet ouvert peut s'appeler pareil : la racine tranche.

use std::path::{Path, PathBuf};

/// Ce que la réponse d'UEFN permet de dire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ouvert {
    /// Ce projet, parmi ceux demandés.
    Projet(PathBuf),
    /// Écran d'accueil d'UEFN : aucun projet ouvert.
    Accueil,
    /// Réponse absente, incomplète, ou projet qui n'est pas dans la liste.
    Inconnu,
}

/// Marque de fin de la lecture des racines : sans elle, on ne conclut pas à l'accueil.
const FIN: &str = "racines lues";

/// Script qui affiche les dossiers d'UEFN, le chemin du monde, et `racine <module>` pour chaque module monté : ceux des
/// projets demandés et tout autre module de projet (identifiant de la forme `xxxxxxxx-xxxx-…`).
pub fn script(projets: &[PathBuf]) -> String {
    let modules: Vec<String> = projets.iter().flat_map(|p| modules(p)).collect();
    format!(
        "import unreal, re
print(unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()))
print(unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_plugins_dir()))
try:
    print('monde ' + unreal.EditorLevelLibrary.get_editor_world().get_path_name())
except Exception: pass
try:
    connus = set({})
    for r in unreal.AssetRegistryHelpers.get_asset_registry().get_sub_paths('/', False):
        r = str(r).strip('/').lower()
        if r in connus or re.match('[0-9a-f]{{8}}-[0-9a-f]{{4}}-', r): print('racine ' + r)
    print('{FIN}')
except Exception: pass",
        serde_json::json!(modules)
    )
}

/// Modules d'un projet (clés de `bindings.modules` de son `.uefnproject`), en minuscules.
fn modules(projet: &Path) -> Vec<String> {
    crate::poste::liaisons_projet(projet)
        .and_then(|b| {
            b["modules"]
                .as_object()
                .map(|m| m.keys().map(|k| k.to_lowercase()).collect())
        })
        .unwrap_or_default()
}

/// Lit la sortie de [`script`].
pub fn lire(sortie: &str, projets: &[PathBuf]) -> Ouvert {
    let s = sortie.to_lowercase();
    let racines: Vec<&str> = s
        .lines()
        .filter_map(|l| l.trim().strip_prefix("racine "))
        .collect();
    let nomme = |p: &&PathBuf| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .is_some_and(|n| !n.is_empty() && s.contains(&n))
    };
    // Une copie d'un projet garde ses modules : le nom de la map départage.
    let montes: Vec<&PathBuf> = projets
        .iter()
        .filter(|p| modules(p).iter().any(|m| racines.contains(&m.as_str())))
        .collect();
    if let Some(p) = montes
        .iter()
        .copied()
        .find(nomme)
        .or(montes.first().copied())
    {
        return Ouvert::Projet(p.clone());
    }
    if let Some(p) = projets.iter().find(nomme) {
        return Ouvert::Projet(p.clone());
    }
    let accueil = racines.is_empty()
        && s.lines().any(|l| l.trim() == FIN)
        && s.lines()
            .any(|l| l.trim().starts_with("monde /temp/untitled"));
    if accueil {
        Ouvert::Accueil
    } else {
        Ouvert::Inconnu
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOSSIERS: &str = "E:/Fortnite/FortniteGame/\nE:/Fortnite/FortniteGame/Plugins/\n";
    const ID: &str = "782ca2ae-baee-4fbc-98f4-9564b8244497";

    fn projet(base: &Path, nom: &str, module: &str) -> PathBuf {
        let d = base.join(nom);
        std::fs::create_dir_all(&d).unwrap();
        let v = serde_json::json!({ "bindings": { "projectId": "f5856f5d", "modules": { module: module } } });
        std::fs::write(d.join(format!("{nom}.uefnproject")), v.to_string()).unwrap();
        d
    }

    /// Réponses relevées sur le vrai UEFN 44.10 (23/12/2026), plus les cas voisins.
    #[test]
    fn accueil_ou_projet() {
        let base = std::env::temp_dir().join(format!("pop-ouvert-{}", std::process::id()));
        let recette = projet(&base, "RecetteBeta1342", ID);
        let autre = projet(&base, "GrassCutter", "11111111-2222-3333-4444-555555555555");
        let tous = [autre.clone(), recette.clone()];
        let sortie = |suite: &str| format!("{DOSSIERS}{suite}");
        let accueil = sortie("monde /Temp/Untitled_0.Untitled\nracines lues\n");
        assert_eq!(lire(&accueil, &tous), Ouvert::Accueil);
        assert_eq!(lire(&accueil, &tous[1..]), Ouvert::Accueil);
        let ouvert = sortie(&format!(
            "monde /{ID}/RecetteBeta1342.RecetteBeta1342\nracine {ID}\nracines lues\n"
        ));
        assert_eq!(lire(&ouvert, &tous), Ouvert::Projet(recette.clone()));
        // Niveau neuf, pas encore enregistré, dans un projet ouvert : pas l'accueil.
        let neuf = sortie(&format!(
            "monde /Temp/Untitled_1.Untitled\nracine {ID}\nracines lues\n"
        ));
        assert_eq!(lire(&neuf, &tous), Ouvert::Projet(recette.clone()));
        // Le même, dans un projet qui n'est pas dans la liste.
        assert_eq!(lire(&neuf, &tous[..1]), Ouvert::Inconnu);
        // Racines illisibles, ou UEFN muet : on ne conclut rien.
        assert_eq!(
            lire(&sortie("monde /Temp/Untitled_0.Untitled\n"), &tous),
            Ouvert::Inconnu
        );
        assert_eq!(lire("", &tous), Ouvert::Inconnu);
        let s = script(&tous);
        assert!(s.contains(ID) && s.contains("{8}-[0-9a-f]{4}-"), "{s}");
        std::fs::remove_dir_all(&base).ok();
    }
}
