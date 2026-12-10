//! POP en mode local, comme dans POP Forge (#1212) : un vrai serveur sur une base temporaire.
//! Fichier à part : le mode vaut pour tout le processus, il ne doit pas toucher les autres tests.
use pop_server::{serve, Config};
use std::time::Duration;

#[tokio::test]
async fn mode_local_sert_la_map_et_refuse_le_vps() {
    let dir = std::env::temp_dir().join(format!("pop-mode-local-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = format!("sqlite://{}", dir.join("pop-local.db").display()).replace('\\', "/");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let cfg = Config::local(
        db,
        port,
        dir.display().to_string(),
        "https://pop-uefn.com".into(),
    );
    tokio::spawn(serve(cfg, listener));
    let base = format!("http://127.0.0.1:{port}");
    let http = reqwest::Client::new();

    // Le serveur répond (sans session : 401), une fois les migrations passées.
    let mut me = None;
    for _ in 0..100 {
        if let Ok(r) = http.get(format!("{base}/api/me")).send().await {
            me = Some(r.status().as_u16());
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(me, Some(401), "/api/me doit répondre 401 sans session");
    assert!(pop_server::mode_local());

    // Routes du VPS : 404 avec un message en français.
    for (m, p) in [
        ("GET", "/api/admin/overview"),
        ("POST", "/api/hooks/stripe"),
        ("POST", "/api/billing/checkout"),
        ("POST", "/api/auth/register"),
        ("GET", "/oauth/authorize"),
    ] {
        let req = if m == "GET" {
            http.get(format!("{base}{p}"))
        } else {
            http.post(format!("{base}{p}"))
        };
        let r = req.header("x-pop", "1").send().await.unwrap();
        assert_eq!(r.status().as_u16(), 404, "{m} {p}");
        let v: serde_json::Value = r.json().await.unwrap();
        assert!(
            v["error"].as_str().unwrap().contains("pop-uefn.com"),
            "{m} {p}"
        );
    }

    // Une route de la map reste servie (refus faute de session, pas 404).
    let r = http
        .get(format!("{base}/api/maps/1/tasks"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status().as_u16(), 401);
    let _ = std::fs::remove_dir_all(&dir);
}
