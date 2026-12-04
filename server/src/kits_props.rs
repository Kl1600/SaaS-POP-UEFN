//! Kits de props et décoration (#914) : des ensembles de props Fortnite par thème (désert, forêt, plage, ville…),
//! chacun avec ses pièces (catégorie d'habillage), toutes validées par envoi en session sur le vrai UEFN, et un aperçu
//! (scène témoin capturée de trois quarts et de face, palette tirée des captures). Le brief de style en retient au plus
//! deux (`props_kits`) ; `list_kits` les rend et `scatter_props` tire ses pièces du kit choisi.
use crate::{
    error::{bad, AppError},
    AppState,
};
use serde_json::{json, Value};

/// Kits choisis dans un brief, au plus.
pub const MAX_CHOIX: usize = 2;

/// Catégories dispersées par défaut depuis un kit : ce qui se pose au hasard sans gêner (végétation, rochers, petits
/// objets au sol). Le mobilier, l'éclairage ou les repères se placent avec dress_zone ou à la main.
pub const CATEGORIES_DISPERSION: &[&str] =
    &["vegetation_basse", "vegetation_haute", "rocher", "sol"];

/// Les kits de `server/data/kits_props.json`.
pub fn kits() -> Vec<Value> {
    serde_json::from_str(include_str!("../data/kits_props.json")).unwrap_or_default()
}

/// Nom de kit connu, sans tenir compte de la casse : le nom exact, ou None.
fn nom_connu(kits: &[Value], nom: &str) -> Option<String> {
    kits.iter()
        .filter_map(|k| k["kit"].as_str())
        .find(|k| k.eq_ignore_ascii_case(nom.trim()))
        .map(String::from)
}

/// La liste choisie dans un brief : au plus 2 kits connus, sans doublon.
pub fn valider_choix(v: &Value) -> Result<Vec<String>, AppError> {
    let kits = kits();
    let mut out: Vec<String> = Vec::new();
    for n in v.as_array().into_iter().flatten() {
        let n = n.as_str().unwrap_or("").trim();
        if n.is_empty() {
            continue;
        }
        let Some(k) = nom_connu(&kits, n) else {
            return Err(bad(format!(
                "Kit de props inconnu : « {n} ». Kits : {}.",
                kits.iter()
                    .filter_map(|k| k["kit"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        };
        if !out.contains(&k) {
            out.push(k);
        }
    }
    if out.len() > MAX_CHOIX {
        return Err(bad("Kits de props : 2 au plus."));
    }
    Ok(out)
}

/// Aperçus pour la galerie (sans les pièces), images servies par le site.
pub fn apercus(site: &str) -> Vec<Value> {
    kits()
        .into_iter()
        .map(|mut k| {
            if let Some(o) = k.as_object_mut() {
                o.remove("pieces");
                if let Some(im) = o.get_mut("images").and_then(|i| i.as_array_mut()) {
                    for i in im.iter_mut() {
                        *i = json!(format!("{site}{}", i.as_str().unwrap_or("")));
                    }
                }
            }
            k
        })
        .collect()
}

/// Les kits de props choisis dans le brief de la map.
pub async fn choisis(st: &AppState, mid: i64) -> Result<Vec<String>, AppError> {
    let s: Option<String> =
        sqlx::query_scalar("SELECT props_kits FROM style_briefs WHERE map_id = ?")
            .bind(mid)
            .fetch_optional(&st.db)
            .await?;
    Ok(s.and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

/// Statut de validation de chaque classe dans le catalogue de cette base.
async fn statuts(st: &AppState, classes: &[String]) -> Result<Vec<String>, AppError> {
    let mut out = Vec::with_capacity(classes.len());
    for c in classes {
        let s: Option<String> =
            sqlx::query_scalar("SELECT status FROM fortnite_assets WHERE class = ?")
                .bind(c)
                .fetch_optional(&st.db)
                .await?;
        out.push(s.unwrap_or_else(|| "inconnu".into()));
    }
    Ok(out)
}

/// Pour `list_kits` : les kits de props classés d'après `texte` (brief ou mots-clés), les choisis d'abord, avec leurs
/// pièces (classe, catégorie, taille, statut).
pub async fn lister(st: &AppState, mid: i64, texte: &str) -> Result<Value, AppError> {
    let site = crate::mail::public_url();
    let choisis = choisis(st, mid).await?;
    let tous = kits();
    let mut classes = crate::modulaire::classer(apercus(&site), texte);
    classes.sort_by_key(|a| !choisis.iter().any(|c| a["kit"] == c.as_str()));
    let mut out = Vec::new();
    for a in classes {
        let nom = a["kit"].as_str().unwrap_or("").to_string();
        let def = tous.iter().find(|k| k["kit"] == nom.as_str());
        let pieces: Vec<Value> = def
            .and_then(|k| k["pieces"].as_array())
            .cloned()
            .unwrap_or_default();
        let cl: Vec<String> = pieces
            .iter()
            .map(|p| p["class"].as_str().unwrap_or("").to_string())
            .collect();
        let st_ = statuts(st, &cl).await?;
        let pieces: Vec<Value> = pieces
            .iter()
            .zip(st_)
            .map(|(p, s)| {
                let t = |i: usize| {
                    p["max"][i].as_f64().unwrap_or(0.0) - p["min"][i].as_f64().unwrap_or(0.0)
                };
                json!({
                    "class": p["class"], "category": p["category"], "status": s,
                    "size": [t(0).round(), t(1).round(), t(2).round()],
                })
            })
            .collect();
        let mut preview = a.clone();
        if let Some(o) = preview.as_object_mut() {
            o.remove("kit");
            o.remove("match");
            o.remove("keywords");
        }
        out.push(json!({
            "kit": nom,
            "chosen": choisis.contains(&nom),
            "match": a["match"],
            "preview": preview,
            "pieces": pieces,
        }));
    }
    Ok(json!(out))
}

/// Pour `scatter_props` sans `props` : les classes du kit donné, sinon du premier kit de props du brief, limitées aux
/// catégories demandées (par défaut celles qui se dispersent, `CATEGORIES_DISPERSION`). Rend (kit, classes).
pub async fn pieces_a_disperser(
    st: &AppState,
    mid: i64,
    kit: Option<&str>,
    categories: &[String],
) -> Result<(String, Vec<String>), AppError> {
    let tous = kits();
    let nom = match kit.map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) => nom_connu(&tous, k).ok_or_else(|| {
            bad(format!(
                "Kit de props inconnu : « {k} » (voir list_kits, prop_kits)."
            ))
        })?,
        None => choisis(st, mid).await?.into_iter().next().ok_or_else(|| {
            bad("Aucune pièce à disperser : donnez props (classes du catalogue) ou kit, ou choisissez un kit de props dans le brief de style (galerie « Kits de props et décoration »).")
        })?,
    };
    let def = tous
        .iter()
        .find(|k| k["kit"] == nom.as_str())
        .cloned()
        .unwrap_or_default();
    let voulues: Vec<String> = if categories.is_empty() {
        CATEGORIES_DISPERSION
            .iter()
            .map(|c| c.to_string())
            .collect()
    } else {
        categories.to_vec()
    };
    let classes: Vec<String> = def["pieces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| voulues.iter().any(|c| p["category"] == c.as_str()))
        .filter_map(|p| p["class"].as_str().map(String::from))
        .take(20)
        .collect();
    if classes.is_empty() {
        return Err(bad(format!(
            "Le kit {nom} n'a aucune pièce des catégories {} : voir list_kits.",
            voulues.join(", ")
        )));
    }
    Ok((nom, classes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donnees_completes() {
        let k = kits();
        assert!(k.len() >= 8, "au moins 8 kits");
        let cats: Vec<&str> = crate::catalogue_assets::CATEGORIES
            .iter()
            .map(|(c, _)| *c)
            .collect();
        let catalogue: Vec<Value> =
            serde_json::from_str(include_str!("../data/catalogue_escape.json")).unwrap();
        for kit in &k {
            let p = kit["pieces"].as_array().unwrap();
            assert!(p.len() >= 8, "{} : au moins 8 pièces", kit["kit"]);
            assert_eq!(kit["images"].as_array().unwrap().len(), 2);
            assert!(kit["palette"].as_array().unwrap().len() >= 3);
            for x in p {
                let c = x["class"].as_str().unwrap();
                assert!(cats.contains(&x["category"].as_str().unwrap()), "{c}");
                // Chaque pièce est au catalogue, validée par envoi en session.
                let e = catalogue.iter().find(|e| e["class"] == c).expect(c);
                assert_eq!(e["status"], "verifie", "{c}");
            }
        }
        // Le désert a de la végétation et des rochers (critère de #914).
        let d = k.iter().find(|k| k["kit"] == "Props_Desert").unwrap();
        let a = |cat: &str| {
            d["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["category"].as_str().unwrap_or("").starts_with(cat))
        };
        assert!(a("vegetation") && a("rocher"));
    }

    /// Le kit choisi dans le brief est rendu par list_kits (chosen, en tête, pièces vérifiées) et fournit les pièces
    /// de scatter_props quand props n'est pas donné.
    #[tokio::test]
    async fn brief_list_kits_et_dispersion() {
        let st = crate::test_state().await;
        crate::catalogue_assets::seed(&st.db).await.unwrap();
        crate::modulaire::seed(&st.db).await.unwrap();
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        // Sans brief : rien à disperser sans props ni kit, avec un message qui renvoie à la galerie.
        assert!(pieces_a_disperser(&st, mid, None, &[]).await.is_err());
        sqlx::query("INSERT INTO style_briefs (map_id, theme, props_kits) VALUES (?, 'ville', ?)")
            .bind(mid)
            .bind(json!(["Props_Desert"]).to_string())
            .execute(&st.db)
            .await
            .unwrap();
        let r = crate::modulaire::lister(&st, mid, &json!({}))
            .await
            .unwrap();
        let pk = r["prop_kits"].as_array().unwrap();
        assert_eq!(pk.len(), kits().len());
        assert_eq!(pk[0]["kit"], "Props_Desert");
        assert_eq!(pk[0]["chosen"], true);
        assert!(pk[1..].iter().all(|k| k["chosen"] == false));
        assert_eq!(pk[0]["preview"]["images"].as_array().unwrap().len(), 2);
        assert!(pk[0]["pieces"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["status"] == "verifie"));
        // Le thème « ville » fait remonter la rue juste après les kits choisis.
        assert_eq!(pk[1]["kit"], "Props_Rue");
        // scatter_props sans props : les pièces naturelles du kit du brief.
        let (kit, classes) = pieces_a_disperser(&st, mid, None, &[]).await.unwrap();
        assert_eq!(kit, "Props_Desert");
        assert!(classes.iter().any(|c| c.contains("Cactus")));
        assert!(classes.iter().any(|c| c.contains("Rock")));
        // Un autre kit ou des catégories données.
        let (kit, classes) =
            pieces_a_disperser(&st, mid, Some("props_rue"), &["eclairage_exterieur".into()])
                .await
                .unwrap();
        assert_eq!(kit, "Props_Rue");
        assert!(!classes.is_empty() && classes.iter().all(|c| c.contains("Lamp")));
        assert!(pieces_a_disperser(&st, mid, Some("Inconnu"), &[])
            .await
            .is_err());
    }

    #[test]
    fn choix_du_brief() {
        assert_eq!(
            valider_choix(&json!(["props_desert", "Props_Desert", ""])).unwrap(),
            vec!["Props_Desert".to_string()]
        );
        assert!(valider_choix(&json!(["Props_Desert", "Props_Foret", "Props_Rue"])).is_err());
        assert!(valider_choix(&json!(["Inconnu"])).is_err());
    }
}
