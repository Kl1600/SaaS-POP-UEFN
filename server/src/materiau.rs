//! `build_material` (#1310) : forme de la description d'un matériau UEFN (nodes, liens, entrées du matériau,
//! réglages). Le serveur vérifie la forme et les renvois entre nodes ; le relais vérifie le reste contre UEFN lui-même
//! (types de nodes, propriétés, entrées et sorties) avant de créer quoi que ce soit (`link/src/materiau.py`).

use crate::error::{bad, AppError};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const MAX_NODES: usize = 400;
const MAX_LIENS: usize = 800;

fn mot(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.chars().count() <= max
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// « id » ou « id.sortie » → id.
fn id_de(bout: &str) -> &str {
    bout.split('.').next().unwrap_or("")
}

/// Rend la description nettoyée (seulement les champs connus) et le résumé du journal.
pub fn verifier(a: &Value) -> Result<(Value, String), AppError> {
    let nom = a["name"].as_str().unwrap_or("").trim();
    if !mot(nom, 64) {
        return Err(bad(
            "build_material : name = nom du matériau, lettres, chiffres et _ seulement (ex. M_Herbe).",
        ));
    }
    let nodes = a["nodes"].as_array().cloned().unwrap_or_default();
    if nodes.is_empty() || nodes.len() > MAX_NODES {
        return Err(bad(format!(
            "build_material : nodes = 1 à {MAX_NODES} nodes {{ id, type, props, pos, comment }}."
        )));
    }
    let mut ids = HashSet::new();
    let mut propres = vec![];
    for n in &nodes {
        let id = n["id"].as_str().unwrap_or("");
        if !mot(id, 64) || !ids.insert(id.to_string()) {
            return Err(bad(format!(
                "build_material : id de node « {id} » vide, en double, ou avec autre chose que lettres, chiffres et _."
            )));
        }
        let t = n["type"].as_str().unwrap_or("");
        if !mot(t, 80) {
            return Err(bad(format!(
                "build_material : node « {id} » sans type (nom de classe UEFN sans « MaterialExpression » : Multiply, Sine, ScalarParameter…)."
            )));
        }
        let mut p = json!({ "id": id, "type": t });
        match &n["props"] {
            Value::Null => {}
            Value::Object(o) if o.len() <= 50 && o.keys().all(|k| mot(k, 64)) => {
                p["props"] = Value::Object(o.clone())
            }
            _ => {
                return Err(bad(format!(
                "build_material : node « {id} » : props = {{ Propriété: valeur }} (50 au plus, ex. {{\"ConstB\": 8}})."
            )))
            }
        }
        match &n["pos"] {
            Value::Null => {}
            Value::Array(xy)
                if xy.len() == 2
                    && xy.iter().all(|v| v.as_f64().is_some_and(|f| f.abs() < 1e6)) =>
            {
                p["pos"] = json!(xy)
            }
            _ => {
                return Err(bad(format!(
                    "build_material : node « {id} » : pos = [x, y]."
                )))
            }
        }
        if let Some(c) = n["comment"].as_str().filter(|c| !c.trim().is_empty()) {
            if c.chars().count() > 300 {
                return Err(bad(format!(
                    "build_material : node « {id} » : commentaire de 300 caractères au plus."
                )));
            }
            p["comment"] = json!(c);
        }
        propres.push(p);
    }
    let liens = a["links"].as_array().cloned().unwrap_or_default();
    if liens.len() > MAX_LIENS {
        return Err(bad(format!("build_material : {MAX_LIENS} liens au plus.")));
    }
    let mut liens_propres = vec![];
    for l in &liens {
        let (de, vers) = (
            l["from"].as_str().unwrap_or(""),
            l["to"].as_str().unwrap_or(""),
        );
        if !vers.contains('.') || de.is_empty() {
            return Err(bad(format!(
                "build_material : lien {l} : {{ \"from\": \"id\" ou \"id.sortie\", \"to\": \"id.entrée\" }}."
            )));
        }
        for b in [de, vers] {
            if !ids.contains(id_de(b)) || b.chars().count() > 130 {
                return Err(bad(format!(
                    "build_material : lien {de} → {vers} : node « {} » absent de nodes.",
                    id_de(b)
                )));
            }
        }
        liens_propres.push(json!({ "from": de, "to": vers }));
    }
    let mut sorties = Map::new();
    match &a["outputs"] {
        Value::Null => {}
        Value::Object(o) if o.len() <= 30 => {
            for (k, v) in o {
                let src = v.as_str().unwrap_or("");
                if !mot(&k.replace(' ', ""), 40) || !ids.contains(id_de(src)) {
                    return Err(bad(format!(
                        "build_material : outputs.{k} = \"id\" ou \"id.sortie\" d'un node de nodes."
                    )));
                }
                sorties.insert(k.clone(), json!(src));
            }
        }
        _ => {
            return Err(bad(
            "build_material : outputs = { \"BaseColor\": \"id\", \"WorldPositionOffset\": \"id\"… }.",
        ))
        }
    }
    let mut reglages = Map::new();
    if let Some(s) = a["settings"].as_object() {
        for (k, v) in s {
            let ok = match k.as_str() {
                "two_sided" => v.is_boolean(),
                "blend_mode" | "shading_model" => v.as_str().is_some_and(|x| mot(x, 40)),
                _ => false,
            };
            if !ok {
                return Err(bad(format!(
                    "build_material : réglage « {k} » inconnu ou invalide (two_sided: vrai/faux, blend_mode: Opaque, Masked, Translucent…, shading_model: DefaultLit, Unlit, TwoSidedFoliage…)."
                )));
            }
            reglages.insert(k.clone(), v.clone());
        }
    } else if !a["settings"].is_null() {
        return Err(bad(
            "build_material : settings = { two_sided, blend_mode, shading_model }.",
        ));
    }
    let replace = a["replace"].as_bool().unwrap_or(false);
    let resume = format!(
        "Matériau {nom} : {} nodes, {} liens, {} entrée(s){}",
        propres.len(),
        liens_propres.len(),
        sorties.len(),
        if replace {
            " (reconstruit sur place)"
        } else {
            ""
        }
    );
    Ok((
        json!({ "name": nom, "nodes": propres, "links": liens_propres, "outputs": sorties, "settings": reglages, "replace": replace }),
        resume,
    ))
}

#[cfg(test)]
mod tests {
    use super::verifier;
    use serde_json::json;

    fn exemple() -> serde_json::Value {
        json!({
            "name": "M_Test",
            "nodes": [
                { "id": "t", "type": "Time", "pos": [-400, 0], "comment": "1. temps" },
                { "id": "s", "type": "Sine", "props": { "Period": 6.283185 } },
                { "id": "c", "type": "VectorParameter", "props": { "ParameterName": "Teinte", "DefaultValue": [0.2, 0.6, 0.1, 1] } }
            ],
            "links": [{ "from": "t", "to": "s.Input" }],
            "outputs": { "WorldPositionOffset": "s", "BaseColor": "c.RGB" },
            "settings": { "two_sided": true, "shading_model": "TwoSidedFoliage" },
            "inconnu": 1
        })
    }

    #[test]
    fn description_valide() {
        let (a, r) = verifier(&exemple()).unwrap();
        assert_eq!(r, "Matériau M_Test : 3 nodes, 1 liens, 2 entrée(s)");
        assert!(a.get("inconnu").is_none());
        assert_eq!(a["replace"], json!(false));
        assert_eq!(a["nodes"][1]["props"]["Period"], json!(6.283185));
        assert_eq!(a["outputs"]["BaseColor"], json!("c.RGB"));
    }

    #[test]
    fn refus() {
        let cas: Vec<(&str, serde_json::Value)> = vec![
            ("name", json!("M Herbe!")),
            ("nodes", json!([])),
            ("links", json!([{ "from": "t", "to": "x.A" }])),
            ("links", json!([{ "from": "t", "to": "s" }])),
            ("outputs", json!({ "BaseColor": "absent" })),
            ("settings", json!({ "lumineux": true })),
        ];
        for (champ, v) in cas {
            let mut a = exemple();
            a[champ] = v.clone();
            assert!(verifier(&a).is_err(), "{champ} = {v} accepté");
        }
        let mut a = exemple();
        a["nodes"][1]["id"] = json!("t");
        assert!(verifier(&a).is_err(), "id en double accepté");
    }
}
