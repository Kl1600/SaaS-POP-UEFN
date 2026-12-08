//! Brief de style de la map (#816) : l'expérience en entrant, le thème, un set ou kit Fortnite principal (et au plus
//! un secondaire), le mode de direction (#1020 : style Fortnite ou 100 % custom en Blender), au plus deux kits de props et décoration (#914), la palette, l'ambiance, les interdits et 2 à 6 images de référence fournies par l'humain. L'IA le
//! lit avant de dessiner ou de construire (`get_style_brief`), et l'écrit avec l'humain (`set_style_brief`).
use crate::{
    access::{map_ctx, notify, MapCtx},
    auth::AuthUser,
    error::{bad, check_len, ApiResult, AppError},
    AppState,
};
use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};

/// Images de référence par map, au plus.
pub const MAX_REFS: i64 = 6;

/// Modes de direction de la map (#1020) : `fortnite` (assets Fortnite, complétés par de la 3D Blender) ou `custom`
/// (tout en 3D Blender, sans assets Fortnite). Depuis #1103, `custom` est le mode par défaut, et `fortnite` n'existe
/// que si un humain a ouvert l'option « Assets Fortnite » de la map.
pub const MODES: [&str; 2] = ["fortnite", "custom"];

/// Refus des outils qui posent des pièces Fortnite sur une map 100 % custom.
pub const REFUS_CUSTOM: &str = "Map 100 % custom : pas de pièces Fortnite. Utilisez le kit cartoon (import_kit, puis build_modular avec kit « cartoon ») ou modélisez avec Blender (blender_build, compétence studio3d) et importez avec import_asset. Les assets Fortnite sont une option fermée par défaut : seul un humain l'ouvre, dans POP Forge → Réglages → Map, puis choisit le style Fortnite dans le brief.";

/// Refus du mode `fortnite` dans le brief tant que l'option est fermée (#1103).
pub const REFUS_OPTION: &str = "Le style Fortnite est fermé sur cette map : POP Forge travaille en 100 % custom. Seul un humain peut ouvrir l'option, dans POP Forge → Réglages → Map → Assets Fortnite. Ne l'ouvrez pas vous-même et ne le demandez que si votre humain veut des assets Fortnite.";

/// L'option « Assets Fortnite » de la map (#1103), fermée par défaut ; seul un humain la change (PATCH /api/maps/{id}).
pub async fn fortnite_autorise(st: &AppState, mid: i64) -> Result<bool, AppError> {
    let v: Option<i64> = sqlx::query_scalar("SELECT fortnite_assets FROM maps WHERE id = ?")
        .bind(mid)
        .fetch_optional(&st.db)
        .await?;
    Ok(v.unwrap_or(0) != 0)
}

/// Le mode de direction de la map : `custom` sans brief, et toujours `custom` tant que l'option « Assets Fortnite »
/// est fermée (#1103), même si le brief disait `fortnite` avant qu'elle se ferme.
pub async fn mode(st: &AppState, mid: i64) -> Result<String, AppError> {
    if !fortnite_autorise(st, mid).await? {
        return Ok("custom".into());
    }
    let m: Option<String> = sqlx::query_scalar("SELECT mode FROM style_briefs WHERE map_id = ?")
        .bind(mid)
        .fetch_optional(&st.db)
        .await?;
    Ok(m.unwrap_or_else(|| "custom".into()))
}

/// Refuse si la map est en mode 100 % custom.
pub async fn exiger_fortnite(st: &AppState, mid: i64) -> Result<(), AppError> {
    if mode(st, mid).await? == "custom" {
        return Err(bad(REFUS_CUSTOM));
    }
    Ok(())
}

type Ligne = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    String,
);

/// Le brief de la map (vide s'il n'est pas encore écrit), avec ses images de référence (liens de lecture signés).
pub async fn lire(st: &AppState, mid: i64) -> Result<Value, AppError> {
    let b: Option<Ligne> = sqlx::query_as(
        "SELECT b.experience, b.theme, b.kit_main, b.kit_second, b.palette, b.ambiance, b.forbidden, u.name, b.updated_at, b.props_kits, b.mode FROM style_briefs b LEFT JOIN users u ON u.id = b.updated_by WHERE b.map_id = ?",
    )
    .bind(mid)
    .fetch_optional(&st.db)
    .await?;
    let refs: Vec<(i64, String, String)> =
        sqlx::query_as("SELECT id, key, name FROM style_refs WHERE map_id = ? ORDER BY id")
            .bind(mid)
            .fetch_all(&st.db)
            .await?;
    let s3 = crate::s3::S3::from_env();
    let refs: Vec<Value> = refs
        .into_iter()
        .map(|(id, key, name)| {
            let url = s3
                .as_ref()
                .map(|s| s.presign("GET", &key, 3600, chrono::Utc::now()));
            json!({ "id": id, "name": name, "url": url })
        })
        .collect();
    let lj = |s: &str| serde_json::from_str::<Value>(s).unwrap_or(json!([]));
    let (mode, fortnite) = (mode(st, mid).await?, fortnite_autorise(st, mid).await?);
    Ok(match b {
        Some(b) => json!({
            "written": true,
            "experience": b.0, "theme": b.1, "kit_main": b.2, "kit_second": b.3, "palette": lj(&b.4),
            "ambiance": b.5, "forbidden": lj(&b.6), "updated_by": b.7, "updated_at": b.8, "props_kits": lj(&b.9),
            "mode": mode, "fortnite_assets": fortnite, "refs": refs,
        }),
        None => json!({
            "written": false,
            "experience": "", "theme": "", "kit_main": "", "kit_second": "", "palette": [], "ambiance": "",
            "forbidden": [], "props_kits": [], "mode": mode, "fortnite_assets": fortnite, "refs": refs,
            "help": "Pas encore de brief : écrivez-le avec votre humain (set_style_brief) avant de dessiner le plan.",
        }),
    })
}

/// Couleur `#RRGGBB`.
fn couleur(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

/// Écrit le brief : seuls les champs donnés changent.
pub async fn ecrire(st: &AppState, ctx: &MapCtx, b: &Value) -> Result<Value, AppError> {
    ctx.can_edit()?;
    let texte = |k: &str, max: usize| -> Result<Option<String>, AppError> {
        match b.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => {
                let s = v.as_str().unwrap_or("").trim().to_string();
                check_len(k, &s, 0, max)?;
                Ok(Some(s))
            }
        }
    };
    let experience = texte("experience", 240)?;
    let theme = texte("theme", 120)?;
    let kit_main = texte("kit_main", 80)?;
    let kit_second = texte("kit_second", 80)?;
    let ambiance = texte("ambiance", 160)?;
    let mode = texte("mode", 20)?;
    if let Some(m) = &mode {
        if !MODES.contains(&m.as_str()) {
            return Err(bad(
                "Mode : « fortnite » (assets Fortnite, complétés par de la 3D Blender) ou « custom » (tout en 3D Blender).",
            ));
        }
        if m == "fortnite" && !fortnite_autorise(st, ctx.map_id).await? {
            return Err(bad(REFUS_OPTION));
        }
    }
    let palette = match b.get("palette").filter(|v| !v.is_null()) {
        None => None,
        Some(p) => {
            let p: Vec<String> = p
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c.as_str().map(|s| s.trim().to_uppercase()))
                .collect();
            if p.len() > 5 || p.iter().any(|c| !couleur(c)) {
                return Err(bad("Palette : 5 couleurs au plus, au format #RRGGBB."));
            }
            Some(json!(p).to_string())
        }
    };
    let interdits = match b.get("forbidden").filter(|v| !v.is_null()) {
        None => None,
        Some(f) => {
            let f: Vec<String> = f
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect();
            if f.len() > 12 || f.iter().any(|s| s.chars().count() > 100) {
                return Err(bad("Interdits : 12 au plus, de 100 caractères au plus."));
            }
            Some(json!(f).to_string())
        }
    };
    // Kits de props et décoration (#914) : au plus 2, parmi ceux de la galerie.
    let props_kits = match b.get("props_kits").filter(|v| !v.is_null()) {
        None => None,
        Some(v) => Some(json!(crate::kits_props::valider_choix(v)?).to_string()),
    };
    sqlx::query("INSERT OR IGNORE INTO style_briefs (map_id, mode) VALUES (?, 'custom')")
        .bind(ctx.map_id)
        .execute(&st.db)
        .await?;
    sqlx::query(
        "UPDATE style_briefs SET experience = COALESCE(?, experience), theme = COALESCE(?, theme), kit_main = COALESCE(?, kit_main),
           kit_second = COALESCE(?, kit_second), palette = COALESCE(?, palette), ambiance = COALESCE(?, ambiance),
           forbidden = COALESCE(?, forbidden), props_kits = COALESCE(?, props_kits), mode = COALESCE(?, mode), updated_by = ?, updated_at = datetime('now') WHERE map_id = ?",
    )
    .bind(experience)
    .bind(theme)
    .bind(kit_main)
    .bind(kit_second)
    .bind(palette)
    .bind(ambiance)
    .bind(interdits)
    .bind(props_kits)
    .bind(mode)
    .bind(ctx.user.id)
    .bind(ctx.map_id)
    .execute(&st.db)
    .await?;
    notify(st, ctx.map_id, json!({ "t": "refresh", "what": "brief" }));
    lire(st, ctx.map_id).await
}

pub async fn route_lire(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
) -> ApiResult<Value> {
    map_ctx(&st, &u, mid).await?;
    Ok(Json(lire(&st, mid).await?))
}

pub async fn route_ecrire(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Json(b): Json<Value>,
) -> ApiResult<Value> {
    let ctx = map_ctx(&st, &u, mid).await?;
    Ok(Json(ecrire(&st, &ctx, &b).await?))
}

/// `POST /api/maps/{mid}/brief/refs` {name, type} : réserve une image de référence et rend le lien d'envoi signé.
pub async fn route_ajouter_ref(
    State(st): State<AppState>,
    u: AuthUser,
    Path(mid): Path<i64>,
    Json(b): Json<Value>,
) -> ApiResult<Value> {
    let ctx = map_ctx(&st, &u, mid).await?;
    ctx.can_edit()?;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM style_refs WHERE map_id = ?")
        .bind(mid)
        .fetch_one(&st.db)
        .await?;
    if n >= MAX_REFS {
        return Err(bad(
            "6 images de référence au plus : retirez-en une avant d’en ajouter.",
        ));
    }
    let ext = match b["type"].as_str().unwrap_or("") {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => return Err(bad("Image PNG, JPEG ou WebP seulement.")),
    };
    let nom = b["name"].as_str().unwrap_or("").trim();
    check_len("Nom", nom, 0, 120)?;
    let s3 = crate::s3::requis("images de référence")?;
    let key = format!("briefs/{mid}/{}.{ext}", &crate::auth::random_token()[..16]);
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO style_refs (map_id, key, name, created_by) VALUES (?, ?, ?, ?) RETURNING id",
    )
    .bind(mid)
    .bind(&key)
    .bind(nom)
    .bind(u.id)
    .fetch_one(&st.db)
    .await?;
    notify(&st, mid, json!({ "t": "refresh", "what": "brief" }));
    Ok(Json(json!({
        "id": id,
        "url": s3.presign("PUT", &key, 600, chrono::Utc::now()),
        "content_type": b["type"],
    })))
}

pub async fn route_retirer_ref(
    State(st): State<AppState>,
    u: AuthUser,
    Path((mid, id)): Path<(i64, i64)>,
) -> ApiResult<Value> {
    let ctx = map_ctx(&st, &u, mid).await?;
    ctx.can_edit()?;
    let n = sqlx::query("DELETE FROM style_refs WHERE id = ? AND map_id = ?")
        .bind(id)
        .bind(mid)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    notify(&st, mid, json!({ "t": "refresh", "what": "brief" }));
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Role;

    /// #1020, #1103 : le mode de direction est rendu, validé, gardé ; `custom` par défaut, et `fortnite` seulement avec
    /// l'option « Assets Fortnite » ouverte par un humain ; en mode custom, build_modular, dress_zone, scatter_props
    /// et place_mesh (mesh Fortnite) refusent.
    #[tokio::test]
    async fn mode_de_direction() {
        let st = crate::test_state().await;
        for q in [
            "INSERT INTO users (id, email, name, password_hash, email_verified_at) VALUES (1, 'a@a.fr', 'Ben', 'x', datetime('now'))",
            "INSERT INTO studios (id, name) VALUES (1, 'S')",
            "INSERT INTO memberships (studio_id, user_id, role) VALUES (1, 1, 'owner')",
            "INSERT INTO maps (id, studio_id, name) VALUES (7, 1, 'GrassCutter')",
            "INSERT INTO maps (id, studio_id, name) VALUES (8, 1, 'Ancienne')",
            "INSERT INTO style_briefs (map_id, theme, kit_main, mode) VALUES (8, 'ville', 'HLOD_City', 'fortnite')",
        ] {
            sqlx::query(q).execute(&st.db).await.unwrap();
        }
        let ctx = MapCtx {
            map_id: 7,
            studio_id: 1,
            role: Role::Owner,
            user: AuthUser {
                id: 1,
                email: "a@a.fr".into(),
                name: "Ben".into(),
                sid: String::new(),
            },
        };
        // Nouvelle map : mode custom, option fermée.
        let b = lire(&st, 7).await.unwrap();
        assert_eq!(b["mode"], "custom");
        assert_eq!(b["fortnite_assets"], false);
        // Brief en mode fortnite mais option fermée : custom quand même.
        assert_eq!(lire(&st, 8).await.unwrap()["mode"], "custom");
        assert_eq!(mode(&st, 8).await.unwrap(), "custom");
        // Un mode inconnu est refusé.
        assert!(ecrire(&st, &ctx, &json!({ "mode": "lego" })).await.is_err());
        // Option fermée : le style Fortnite est refusé, avec le chemin du réglage.
        let e = ecrire(&st, &ctx, &json!({ "mode": "fortnite" }))
            .await
            .unwrap_err();
        assert!(format!("{e:?}").contains("Réglages → Map"), "{e:?}");
        // Écrire le brief sans mode : custom par défaut, et le reste est gardé.
        let b = ecrire(&st, &ctx, &json!({ "theme": "jardin cartoon" }))
            .await
            .unwrap();
        assert_eq!(b["mode"], "custom");
        assert_eq!(b["theme"], "jardin cartoon");
        // Mode custom : pas de pièces Fortnite.
        let e = crate::modulaire::construire(&st, 7, &json!({ "kit": "HLOD_City" }))
            .await
            .unwrap_err();
        assert!(format!("{e:?}").contains("100 % custom"), "{e:?}");
        assert!(format!("{e:?}").contains("Réglages → Map"), "{e:?}");
        let e = crate::habillage::preparer(&st, 7, &json!({ "zone_id": 1 }))
            .await
            .unwrap_err();
        assert!(format!("{e:?}").contains("100 % custom"), "{e:?}");
        // L'humain ouvre l'option (PATCH /api/maps/7, seule route qui l'écrit) : le style Fortnite s'accepte.
        sqlx::query("UPDATE maps SET fortnite_assets = 1 WHERE id IN (7, 8)")
            .execute(&st.db)
            .await
            .unwrap();
        assert_eq!(mode(&st, 7).await.unwrap(), "custom");
        assert_eq!(mode(&st, 8).await.unwrap(), "fortnite");
        let b = ecrire(&st, &ctx, &json!({ "mode": "fortnite" }))
            .await
            .unwrap();
        assert_eq!(b["mode"], "fortnite");
        assert_eq!(b["fortnite_assets"], true);
        // build_modular ne refuse plus pour le mode (kit inconnu ici, faute de graine).
        let e = crate::modulaire::construire(&st, 7, &json!({ "kit": "HLOD_City" }))
            .await
            .unwrap_err();
        assert!(!format!("{e:?}").contains("100 % custom"), "{e:?}");
        // L'option refermée : retour au 100 % custom, sans toucher au brief.
        sqlx::query("UPDATE maps SET fortnite_assets = 0 WHERE id = 7")
            .execute(&st.db)
            .await
            .unwrap();
        assert_eq!(lire(&st, 7).await.unwrap()["mode"], "custom");
    }
}
