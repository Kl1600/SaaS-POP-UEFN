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

fn texte(v: &Value, max: usize) -> Option<&str> {
    v.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control))
}

/// `create_material_instance` (#1311) : nom, parent (facultatif pour une instance existante), valeurs de paramètres.
pub fn verifier_instance(a: &Value) -> Result<(Value, String), AppError> {
    let nom = a["name"].as_str().unwrap_or("").trim();
    if !mot(nom, 64) {
        return Err(bad(
            "create_material_instance : name = nom de l'instance, lettres, chiffres et _ seulement (ex. MI_Herbe_Doree).",
        ));
    }
    let parent = match &a["parent"] {
        Value::Null => None,
        v => Some(texte(v, 300).ok_or_else(|| {
            bad("create_material_instance : parent = nom ou chemin du matériau (ex. M_Herbe).")
        })?),
    };
    let mut params = Map::new();
    match &a["params"] {
        Value::Null => {}
        Value::Object(o) if o.len() <= 50 => {
            for (k, v) in o {
                let ok = texte(&json!(k), 64).is_some()
                    && match v {
                        Value::Number(_) => true,
                        Value::String(_) => texte(v, 300).is_some(),
                        Value::Array(l) => {
                            (3..=4).contains(&l.len()) && l.iter().all(Value::is_number)
                        }
                        _ => false,
                    };
                if !ok {
                    return Err(bad(format!(
                        "create_material_instance : paramètre « {k} » : nombre, couleur « #RRGGBB » ou [r, g, b, a], ou chemin de texture."
                    )));
                }
                params.insert(k.clone(), v.clone());
            }
        }
        _ => {
            return Err(bad(
                "create_material_instance : params = { Paramètre: valeur } (50 au plus).",
            ))
        }
    }
    let resume = match parent {
        Some(p) => format!(
            "Instance {nom} de {} : {} paramètre(s)",
            p.rsplit('/').next().unwrap_or(p),
            params.len()
        ),
        None => format!("Instance {nom} : {} paramètre(s)", params.len()),
    };
    Ok((
        json!({ "name": nom, "parent": parent, "params": params }),
        resume,
    ))
}

/// `set_mesh_material` (#1311) : meshes (chemins, noms ou motifs « Touffe4_* »), emplacement, matériau. `items` : la
/// forme de l'annulation (un matériau par mesh, tel que le relais l'a rendu).
pub fn verifier_mesh(a: &Value) -> Result<(Value, String), AppError> {
    if let Some(items) = a["items"].as_array() {
        if items.is_empty() || items.len() > 200 {
            return Err(bad("set_mesh_material : 1 à 200 meshes."));
        }
        for it in items {
            if texte(&it["mesh"], 300).is_none()
                || !it["slot"].is_u64()
                || !(it["material"].is_null() || texte(&it["material"], 300).is_some())
            {
                return Err(bad("set_mesh_material : élément à remettre invalide."));
            }
        }
        return Ok((
            json!({ "items": items }),
            format!("Matériaux remis sur {} mesh(es)", items.len()),
        ));
    }
    let meshes: Vec<&str> = a["meshes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| texte(m, 300))
        .collect();
    if meshes.is_empty()
        || meshes.len() > 100
        || meshes.len() != a["meshes"].as_array().map(Vec::len).unwrap_or(0)
    {
        return Err(bad(
            "set_mesh_material : meshes = 1 à 100 chemins, noms ou motifs de static meshes (ex. [\"Touffe4_*\"]).",
        ));
    }
    let slot = match &a["slot"] {
        Value::Null => json!(0),
        Value::Number(n) if n.is_u64() => a["slot"].clone(),
        v if texte(v, 64).is_some() => v.clone(),
        _ => {
            return Err(bad(
                "set_mesh_material : slot = nom ou numéro de l'emplacement de matériau.",
            ))
        }
    };
    let materiau = texte(&a["material"], 300).ok_or_else(|| {
        bad("set_mesh_material : material = nom ou chemin du matériau ou de l'instance.")
    })?;
    let resume = format!(
        "{} sur l'emplacement {} de {}",
        materiau.rsplit('/').next().unwrap_or(materiau),
        match &slot {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        },
        meshes.join(", ")
    );
    Ok((
        json!({ "meshes": meshes, "slot": slot, "material": materiau }),
        resume,
    ))
}

/// Annulation d'une instance ou d'un matériau de mesh (#1311), d'après la réponse du relais : instance neuve → retirée ;
/// existante → valeurs (et parent, s'il a changé) d'avant ; meshes → matériau d'avant, mesh par mesh.
pub fn annulation(action: &str, args: &Value, data: &Value) -> Option<Value> {
    match action {
        "material_instance" if data["created"] == json!(true) => {
            Some(json!({ "action": "asset_delete", "args": { "paths": [data["path"]] } }))
        }
        "material_instance" => {
            let params: Map<String, Value> = data["before"]
                .as_object()?
                .iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let parent = if args["parent"].is_null() {
                Value::Null
            } else {
                data["parent_before"].clone()
            };
            Some(
                json!({ "action": "material_instance", "args": { "name": args["name"], "parent": parent, "params": params } }),
            )
        }
        "mesh_material" => {
            let avant = data["before"].as_array().filter(|a| !a.is_empty())?;
            Some(json!({ "action": "mesh_material", "args": { "items": avant } }))
        }
        _ => None,
    }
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

    /// #1312 : l'exemple M_Herbe de la compétence « materiaux-uefn » (graphe relu dans le vrai UEFN) est accepté tel quel.
    #[test]
    fn exemple_de_la_competence() {
        let md = include_str!("../skills/materiaux-uefn.md");
        let debut = md
            .find(
                "```json
{ \"name\": \"M_Herbe\"",
            )
            .expect("exemple M_Herbe")
            + 8;
        let fin = debut
            + md[debut..]
                .find(
                    "
```",
                )
                .unwrap();
        let a: serde_json::Value =
            serde_json::from_str(&md[debut..fin]).expect("JSON de l'exemple");
        let (_, resume) = verifier(&a).expect("exemple accepté");
        assert_eq!(resume, "Matériau M_Herbe : 39 nodes, 37 liens, 4 entrée(s)");
        for l in md.lines().filter(|l| l.starts_with("{ \"name\": \"MI_")) {
            let i: serde_json::Value = serde_json::from_str(l).unwrap();
            super::verifier_instance(&i).expect("instance acceptée");
        }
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

    #[test]
    fn instance_et_mesh() {
        use super::{verifier_instance, verifier_mesh};
        let (a, r) = verifier_instance(&json!({ "name": "MI_Herbe_Doree", "parent": "M_Herbe", "params": { "Amplitude": 8, "Degrade": "POP/T_Herbe_Doree", "Teinte": "#FFCC00" } })).unwrap();
        assert_eq!(r, "Instance MI_Herbe_Doree de M_Herbe : 3 paramètre(s)");
        assert_eq!(a["params"]["Amplitude"], json!(8));
        assert!(verifier_instance(&json!({ "name": "MI X" })).is_err());
        assert!(verifier_instance(&json!({ "name": "MI_X", "params": { "A": true } })).is_err());
        let (a, r) = verifier_mesh(
            &json!({ "meshes": ["Touffe4_*"], "slot": "Herbe", "material": "MI_Herbe" }),
        )
        .unwrap();
        assert_eq!(r, "MI_Herbe sur l'emplacement Herbe de Touffe4_*");
        assert_eq!(a["slot"], json!("Herbe"));
        assert!(verifier_mesh(&json!({ "meshes": [], "material": "M" })).is_err());
        assert!(verifier_mesh(&json!({ "meshes": ["A"] })).is_err());
        let (_, r) =
            verifier_mesh(&json!({ "items": [{ "mesh": "/p/A", "slot": 0, "material": null }] }))
                .unwrap();
        assert_eq!(r, "Matériaux remis sur 1 mesh(es)");
    }

    #[test]
    fn annulations() {
        use super::annulation;
        let u = annulation(
            "material_instance",
            &json!({ "name": "MI_A" }),
            &json!({ "created": true, "path": "/p/POP/Materiaux/MI_A" }),
        )
        .unwrap();
        assert_eq!(
            u,
            json!({ "action": "asset_delete", "args": { "paths": ["/p/POP/Materiaux/MI_A"] } })
        );
        let u = annulation(
            "material_instance",
            &json!({ "name": "MI_A", "parent": "M_B" }),
            &json!({ "created": false, "before": { "Amplitude": 6.0, "Degrade": null }, "parent_before": "/p/M_A" }),
        )
        .unwrap();
        assert_eq!(u["args"]["params"], json!({ "Amplitude": 6.0 }));
        assert_eq!(u["args"]["parent"], json!("/p/M_A"));
        let u = annulation(
            "mesh_material",
            &json!({}),
            &json!({ "before": [{ "mesh": "/p/T", "slot": 1, "material": null }] }),
        )
        .unwrap();
        assert_eq!(u["args"]["items"][0]["slot"], json!(1));
        assert!(annulation("mesh_material", &json!({}), &json!({ "before": [] })).is_none());
    }
}
