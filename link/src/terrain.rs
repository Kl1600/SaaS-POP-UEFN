//! Terrain (Landscape) peint et sculpté d'après le plan (#854) : le serveur calcule une image par couche (et, en
//! option, une carte de hauteur) ; le relais les charge dans UEFN comme textures, les dessine dans des cibles de rendu
//! et les importe dans le terrain (`landscape_import_weightmap_from_render_target`). UEFN ne sait pas créer de terrain
//! par script : l'humain le crée en mode Landscape.

#[cfg(test)]
mod tests {
    use crate::mcpdriver::Mcp;
    use serde_json::json;

    /// Capture seule sur le vrai UEFN (ignorée) : `POP_VUE` = « x,y,z,tangage,lacet » → `POP_CAPTURE`.
    #[tokio::test]
    #[ignore]
    async fn capture_vrai_uefn() {
        let mut m = Mcp::new(
            crate::mcpdriver::find_url(None, std::path::Path::new(".")),
            Default::default(),
        );
        m.connect_with(true).await.unwrap();
        let v: Vec<f64> = std::env::var("POP_VUE")
            .unwrap()
            .split(',')
            .map(|x| x.trim().parse().unwrap())
            .collect();
        let png = m
            .capture(
                &json!([v[0], v[1], v[2]]),
                &json!([v[3], v[4], 0.0]),
                1280,
                1280,
            )
            .await
            .unwrap();
        std::fs::write(std::env::var("POP_CAPTURE").unwrap(), png).unwrap();
    }
}
