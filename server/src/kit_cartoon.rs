//! Kit cartoon des maps 100 % custom (#1021, #1028) : les pièces sont des exemples Blender vérifiés (`blender:cartoon_*`).
//! `import_kit` les construit dans le Blender de POP Forge et les importe dans le projet UEFN de la map ; leur chemin
//! (propre au projet) et leurs bornes sont gardés par map. `build_modular` (kit « cartoon ») et `dress_zone` (mode custom)
//! posent ensuite ces pièces comme celles d'un kit Fortnite.
use crate::{
    error::{bad, AppError},
    habillage::Prop,
    modulaire::{Kit, Piece},
    uefn::{exec, Origin},
    AppState,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Nom du kit dans `build_modular` et `list_kits`.
pub const NOM: &str = "cartoon";

/// Pièces importées par appel d'`import_kit` (Blender puis import : quelques secondes chacune).
const PAR_APPEL: usize = 3;

/// Pièces du kit : (exemple Blender, rôle dans `build_modular`, style du rôle, catégorie pour `dress_zone`).
pub const PIECES: &[(&str, &str, &str, &str)] = &[
    ("cartoon_sol_herbe", "sol", "herbe", ""),
    ("cartoon_sol_terre", "sol", "terre", ""),
    ("cartoon_chemin", "sol", "chemin", ""),
    ("cartoon_bordure", "bordure", "", ""),
    ("cartoon_coin", "coin", "", ""),
    ("cartoon_cloture", "garde-corps", "", "cloture"),
    ("cartoon_haie", "haie", "", ""),
    ("cartoon_arbre", "", "", "vegetation_haute"),
    ("cartoon_buisson", "", "", "vegetation_basse"),
    ("cartoon_rocher", "", "", "sol"),
    ("cartoon_tournesol", "", "", "plante"),
    ("cartoon_pastille", "", "", ""),
    ("cartoon_panneau", "", "", "repere"),
];

/// Nom du mesh (objet Blender `Kit_…`) d'une pièce, lu dans son script.
fn objet(script: &str) -> Option<String> {
    let i = script.find("pop_finaliser(\"")? + "pop_finaliser(\"".len();
    Some(script[i..].split('"').next()?.to_string())
}

fn script(piece: &str) -> Option<&'static str> {
    crate::skills::EXEMPLES_BLENDER
        .iter()
        .find(|(n, _)| *n == piece)
        .map(|(_, s)| *s)
}

/// Pièces importées dans la map : pièce → (mesh, bornes min, bornes max) en cm, axes d'UEFN.
pub async fn importees(
    st: &AppState,
    mid: i64,
) -> Result<BTreeMap<String, (String, [f64; 3], [f64; 3])>, AppError> {
    let rows: Vec<(String, String, String)> =
        sqlx::query_as("SELECT piece, mesh, bounds FROM kit_cartoon_pieces WHERE map_id = ?")
            .bind(mid)
            .fetch_all(&st.db)
            .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(p, m, b)| {
            let v: Value = serde_json::from_str(&b).ok()?;
            let t = |k: &str| -> Option<[f64; 3]> {
                let a = v[k].as_array()?;
                Some([
                    a.first()?.as_f64()?,
                    a.get(1)?.as_f64()?,
                    a.get(2)?.as_f64()?,
                ])
            };
            Some((p, (m, t("min")?, t("max")?)))
        })
        .collect())
}

/// Bornes de Blender → bornes d'UEFN : l'export inverse Y (vérifié le 07/12, KB/UEFN.md).
pub fn bornes_uefn(min: [f64; 3], max: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    ([min[0], -max[1], min[2]], [max[0], -min[1], max[2]])
}

/// Le mesh parmi ce qu'un import a créé : UEFN ajoute un EntityPrefab `<mesh>1` à côté de chaque mesh (KB/UEFN.md).
pub fn mesh_importe(chemins: &[String], objet: &str) -> Option<String> {
    let nom = |c: &str| {
        c.rsplit('/')
            .next()
            .unwrap_or(c)
            .split('.')
            .next()
            .unwrap_or("")
            .to_string()
    };
    chemins
        .iter()
        .find(|c| chemins.iter().any(|d| nom(d) == format!("{}1", nom(c))))
        .or_else(|| chemins.iter().find(|c| nom(c).starts_with(objet)))
        .cloned()
}

/// `import_kit` : construit et importe les pièces qui manquent à la map (au plus `PAR_APPEL` par appel).
pub async fn importer(
    st: &AppState,
    o: Origin<'_>,
    agent: Option<i64>,
    a: &Value,
) -> Result<Value, AppError> {
    let mid = o.ctx.map_id;
    let uid = o.ctx.user.id;
    let deja = importees(st, mid).await?;
    let demandees: Vec<String> = a["pieces"]
        .as_array()
        .map(|v| {
            v.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    if let Some(p) = demandees
        .iter()
        .find(|p| !PIECES.iter().any(|x| x.0 == p.as_str()))
    {
        return Err(bad(format!(
            "Pièce inconnue « {p} » ; pièces du kit : {}.",
            PIECES.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")
        )));
    }
    let a_faire: Vec<&str> = PIECES
        .iter()
        .map(|x| x.0)
        .filter(|p| !deja.contains_key(*p) || demandees.iter().any(|d| d == p))
        .filter(|p| demandees.is_empty() || demandees.iter().any(|d| d == p))
        .collect();
    let mut faites = vec![];
    for piece in a_faire.iter().take(PAR_APPEL) {
        let src =
            script(piece).ok_or_else(|| bad(format!("Exemple blender:{piece} introuvable.")))?;
        let nom = objet(src).unwrap_or_else(|| piece.to_string());
        let modele = crate::studio3d::construire(
            st,
            mid,
            uid,
            agent,
            &json!({ "name": nom, "script": src }),
        )
        .await?;
        let lire = |k: &str| -> Option<[f64; 3]> {
            let v = modele[k].as_array()?;
            Some([
                v.first()?.as_f64()?,
                v.get(1)?.as_f64()?,
                v.get(2)?.as_f64()?,
            ])
        };
        let (Some(bmin), Some(bmax)) = (lire("min_cm"), lire("max_cm")) else {
            return Err(bad(
                "POP Forge n'a pas rendu les bornes du modèle : mettez Forge à jour.",
            ));
        };
        let r = exec(
            st,
            Origin {
                ctx: o.ctx,
                source: o.source,
                agent: o.agent,
                task: o.task,
            },
            "asset_import",
            json!({ "local_path": modele["local_path"], "folder": a["folder"] }),
        )
        .await?;
        let chemins: Vec<String> = r["imported"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        let mesh = mesh_importe(&chemins, &nom).ok_or_else(|| {
            bad(format!(
                "UEFN n'a pas rendu le mesh de {piece} à l'import ({chemins:?})."
            ))
        })?;
        let (min, max) = bornes_uefn(bmin, bmax);
        sqlx::query("INSERT OR REPLACE INTO kit_cartoon_pieces (map_id, piece, mesh, bounds) VALUES (?, ?, ?, ?)")
            .bind(mid)
            .bind(piece)
            .bind(&mesh)
            .bind(json!({ "min": min, "max": max }).to_string())
            .execute(&st.db)
            .await?;
        faites.push(json!({ "piece": piece, "mesh": mesh, "min": min, "max": max }));
    }
    let manquent: Vec<&str> = {
        let deja = importees(st, mid).await?;
        PIECES
            .iter()
            .map(|x| x.0)
            .filter(|p| !deja.contains_key(*p))
            .collect()
    };
    Ok(json!({
        "imported": faites,
        "missing": manquent,
        "message": if manquent.is_empty() {
            "Kit cartoon complet dans le projet : build_modular avec kit « cartoon », et dress_zone en mode custom.".to_string()
        } else {
            format!("Encore {} pièce(s) à importer : rappelez import_kit.", manquent.len())
        },
    }))
}

/// Le kit cartoon de la map pour `build_modular` : dalles (le `style` herbe, terre ou chemin d'abord), bordures et
/// coins d'île, clôture en garde-corps, haie. `None` si aucune pièce n'est importée.
pub async fn kit(st: &AppState, mid: i64, style: &str) -> Result<Option<Kit>, AppError> {
    let imp = importees(st, mid).await?;
    if imp.is_empty() {
        return Ok(None);
    }
    Ok(Some(construire_kit(&imp, style)))
}

pub fn construire_kit(imp: &BTreeMap<String, (String, [f64; 3], [f64; 3])>, style: &str) -> Kit {
    let mut k = Kit {
        nom: NOM.into(),
        ..Default::default()
    };
    let style = style.trim().to_lowercase();
    let mut pieces: Vec<&(&str, &str, &str, &str)> =
        PIECES.iter().filter(|x| !x.1.is_empty()).collect();
    // Le style demandé passe devant : c'est la première pièce d'un rôle qui est posée.
    pieces.sort_by_key(|x| x.2 != style);
    for (piece, role, _, _) in pieces {
        if let Some((mesh, min, max)) = imp.get(*piece) {
            k.pieces.entry(role.to_string()).or_default().push(Piece {
                class: mesh.clone(),
                min: *min,
                max: *max,
                status: "verifie".into(),
            });
        }
    }
    k
}

/// Le décor importé pour `dress_zone` en mode custom, par catégorie.
pub async fn decor(st: &AppState, mid: i64) -> Result<BTreeMap<String, Vec<Prop>>, AppError> {
    let imp = importees(st, mid).await?;
    let mut out: BTreeMap<String, Vec<Prop>> = BTreeMap::new();
    for (piece, _, _, cat) in PIECES.iter().filter(|x| !x.3.is_empty()) {
        if let Some((mesh, min, max)) = imp.get(*piece) {
            out.entry(cat.to_string()).or_default().push(Prop {
                class: mesh.clone(),
                nom: nom_mesh(mesh),
                set: NOM.into(),
                categorie: cat.to_string(),
                flags: vec![],
                min: *min,
                max: *max,
            });
        }
    }
    Ok(out)
}

/// `Kit_Arbre` pour `/…/Kit_Arbre.Kit_Arbre`.
pub fn nom_mesh(mesh: &str) -> String {
    mesh.rsplit('/')
        .next()
        .unwrap_or(mesh)
        .split('.')
        .next()
        .unwrap_or("")
        .to_string()
}

/// Le kit dans `list_kits` : pièces importées et celles qui manquent.
pub async fn lister(st: &AppState, mid: i64) -> Result<Value, AppError> {
    let imp = importees(st, mid).await?;
    let pieces: Vec<Value> = PIECES
        .iter()
        .map(|(p, role, style, cat)| {
            let i = imp.get(*p);
            json!({
                "piece": p, "role": role, "style": style, "decor": cat,
                "imported": i.is_some(), "mesh": i.map(|x| x.0.clone()),
                "size_cm": i.map(|x| [0, 1, 2].map(|k| ((x.2[k] - x.1[k]) * 10.0).round() / 10.0)),
            })
        })
        .collect();
    Ok(json!({
        "kit": NOM,
        "title": "Kit cartoon (100 % custom, Blender)",
        "pieces": pieces,
        "complete": imp.len() == PIECES.len(),
        "help": "Importez-le dans le projet avec import_kit (une fois par projet), puis build_modular avec kit « cartoon » (style : herbe, terre ou chemin) et dress_zone en mode custom. Compétence studio3d §9.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_piece_a_son_exemple_et_son_objet() {
        for (p, _, _, _) in PIECES {
            let s = script(p).unwrap_or_else(|| panic!("blender:{p}"));
            assert!(objet(s).is_some_and(|o| o.starts_with("Kit_")), "{p}");
        }
    }

    #[test]
    fn mesh_et_prefab() {
        let c = vec![
            "/P/POP/Herbe.Herbe".to_string(),
            "/P/POP/Kit_Sol_Herbe_17.Kit_Sol_Herbe_17".to_string(),
            "/P/POP/Kit_Sol_Herbe_171.Kit_Sol_Herbe_171".to_string(),
        ];
        assert_eq!(
            mesh_importe(&c, "Kit_Sol_Herbe").as_deref(),
            Some("/P/POP/Kit_Sol_Herbe_17.Kit_Sol_Herbe_17")
        );
        assert_eq!(
            bornes_uefn([-50.0, -10.0, 0.0], [50.0, 30.0, 20.0]),
            ([-50.0, -30.0, 0.0], [50.0, 10.0, 20.0])
        );
    }

    #[test]
    fn style_passe_devant() {
        let mut imp = BTreeMap::new();
        for (p, _, _, _) in PIECES {
            imp.insert(
                p.to_string(),
                (
                    format!("/P/{p}"),
                    [-256.0, -256.0, 0.0],
                    [256.0, 256.0, 24.0],
                ),
            );
        }
        let k = construire_kit(&imp, "chemin");
        assert_eq!(k.pieces["sol"][0].class, "/P/cartoon_chemin");
        let k = construire_kit(&imp, "");
        assert_eq!(k.pieces["sol"][0].class, "/P/cartoon_sol_herbe");
        assert!(k.pieces.contains_key("bordure") && k.pieces.contains_key("coin"));
        assert_eq!(k.pieces["garde-corps"][0].class, "/P/cartoon_cloture");
    }
}
