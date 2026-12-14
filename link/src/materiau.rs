//! Matériaux UEFN construits d'après une description JSON (#1310) : nodes, liens, entrées du matériau et réglages.
//! Le script Python (`materiau.py`) vérifie tout sur des nodes temporaires avant de créer un asset, construit le
//! matériau dans `/<montage>/POP/Materiaux/`, le compile et l'enregistre. `replace` le reconstruit sur place (les
//! instances et les meshes gardent leur lien), après un essai à part qui garantit qu'il compile.

use crate::mcpdriver::Mcp;
use anyhow::{anyhow, bail, Result};
use serde_json::Value;

const PY: &str = include_str!("materiau.py");
/// Instances de matériau et matériau d'un emplacement de mesh (#1311).
const PY_INSTANCE: &str = include_str!("instance.py");

/// `material_instance` (create_material_instance) et `mesh_material` (set_mesh_material, aussi son annulation).
pub async fn instance(m: &mut Mcp, mode: &str, a: &Value) -> Result<Value> {
    let mut a = a.clone();
    a["mode"] = Value::from(mode);
    let code = format!(
        "import json
A = json.loads({})
{PY_INSTANCE}",
        serde_json::to_string(&a.to_string())?
    );
    lire_avec(&m.python_patient(&code).await?, "INST=")
}

/// `material_build` : rend le chemin du matériau, `replaced`, le nombre de nodes et de liens et ses paramètres.
pub async fn construire(m: &mut Mcp, a: &Value) -> Result<Value> {
    let code = format!(
        "import json\nA = json.loads({})\n{PY}",
        serde_json::to_string(&a.to_string())?
    );
    // Un matériau précédent peut encore compiler ses shaders (« slow task ») : on attend que l'éditeur soit libre.
    lire(&m.python_patient(&code).await?)
}

/// Dernière ligne `MAT={…}` (réussite) ou `ECHEC="…"` (refus en français) du script.
fn lire(out: &str) -> Result<Value> {
    lire_avec(out, "MAT=")
}

fn lire_avec(out: &str, prefixe: &str) -> Result<Value> {
    for l in out.lines().rev() {
        let l = l.trim();
        if let Some(v) = l.strip_prefix(prefixe) {
            return Ok(serde_json::from_str(v)?);
        }
        if let Some(e) = l.strip_prefix("ECHEC=") {
            let msg: String = serde_json::from_str(e).unwrap_or_else(|_| e.to_string());
            bail!("{msg}");
        }
    }
    Err(anyhow!(
        "UEFN n'a pas confirmé l'action sur le matériau : {}",
        out.trim()
    ))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn lecture_de_la_sortie() {
        let v = super::lire("…\nMAT={\"path\": \"/x/POP/Materiaux/M_A\", \"nodes\": 3}\n").unwrap();
        assert_eq!(v["nodes"], json!(3));
        let e = super::lire("ECHEC=\"Rien n’a été créé ni modifié : type de node « Dot » inconnu dans UEFN : utilisez « DotProduct »\"")
            .unwrap_err()
            .to_string();
        assert!(e.contains("DotProduct"), "{e}");
        assert!(super::lire("Traceback (most recent call last)").is_err());
    }

    /// Sur le vrai UEFN (ignoré) : `POP_MATERIAU` = fichier JSON de build_material ; construit le matériau, puis le
    /// retire comme l'annulation du journal (`asset_delete`), sauf si `POP_GARDER=1`.
    #[tokio::test]
    #[ignore]
    async fn materiau_vrai_uefn() {
        let mut m = crate::mcpdriver::Mcp::new(
            crate::mcpdriver::find_url(None, std::path::Path::new(".")),
            Default::default(),
        );
        m.connect().await.unwrap();
        let a: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(std::env::var("POP_MATERIAU").unwrap()).unwrap(),
        )
        .unwrap();
        let r = super::construire(&mut m, &a).await.unwrap();
        println!("construit : {r}");
        if std::env::var("POP_GARDER").as_deref() != Ok("1") {
            let p = r["path"].as_str().unwrap().to_string();
            m.delete_assets(&[p]).await.unwrap();
            println!("retiré");
        }
    }

    /// Sur le vrai UEFN (ignoré) : `POP_SCENARIO` = fichier JSON [[mode, args], …] (mode : instance ou mesh) ; chaque
    /// réponse (ou erreur) est affichée ; `"items"` ou `"params": "$before"` reprend le `before` de la réponse précédente.
    #[tokio::test]
    #[ignore]
    async fn instances_vrai_uefn() {
        let mut m = crate::mcpdriver::Mcp::new(
            crate::mcpdriver::find_url(None, std::path::Path::new(".")),
            Default::default(),
        );
        m.connect().await.unwrap();
        let etapes: Vec<(String, serde_json::Value)> = serde_json::from_str(
            &std::fs::read_to_string(std::env::var("POP_SCENARIO").unwrap()).unwrap(),
        )
        .unwrap();
        let mut avant = json!(null);
        for (mode, mut a) in etapes {
            for champ in ["items", "params"] {
                if a[champ] == json!("$before") {
                    a[champ] = avant.clone();
                }
            }
            match super::instance(&mut m, &mode, &a).await {
                Ok(r) => {
                    println!("OK {mode} : {r}");
                    avant = r["before"].clone();
                }
                Err(e) => println!("REFUS {mode} : {e:#}"),
            }
        }
    }

    #[test]
    fn script_instance_bien_forme() {
        assert!(super::PY_INSTANCE.contains("\nimport unreal, json, re, fnmatch, gc\n"));
        assert!(super::PY_INSTANCE.contains("print('INST=' + json.dumps("));
        let v = super::lire_avec("INST={\"path\": \"/x/POP/Materiaux/MI_A\"}", "INST=").unwrap();
        assert_eq!(v["path"], json!("/x/POP/Materiaux/MI_A"));
    }

    /// Le script garde ses imports au premier niveau (UEFN refuse les autres) et finit toujours par MAT= ou ECHEC=.
    #[test]
    fn script_bien_forme() {
        assert!(super::PY.starts_with('#'));
        assert!(super::PY.contains("\nimport unreal, json, re, gc\n"));
        assert!(super::PY.contains("print('MAT=' + json.dumps(main()))"));
        assert!(super::PY.contains("print('ECHEC=' + json.dumps("));
    }
}
