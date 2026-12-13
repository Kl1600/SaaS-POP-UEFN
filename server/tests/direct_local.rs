//! #1291, critère 1 : le hub fourni à `serve` est celui des WebSockets de l'interface (`/api/maps/{mid}/ws`) : un
//! message envoyé dessus par l'appelant (Forge, après une réception) arrive au navigateur.
//! Fichier à part : le mode Local vaut pour tout le processus.
use futures::{SinkExt, StreamExt};
use pop_server::{serve, Config};
use std::time::Duration;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message};

#[tokio::test]
async fn hub_partage_avec_l_interface() {
    let dir = std::env::temp_dir().join(format!("pop-direct-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = format!("sqlite://{}", dir.join("pop-local.db").display()).replace('\\', "/");
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adr = l.local_addr().unwrap();
    let cfg = Config::local(
        db.clone(),
        0,
        dir.display().to_string(),
        "http://127.0.0.1:9".into(),
    );
    let hub = cfg.hub.clone();
    tokio::spawn(serve(cfg, l));
    let http = reqwest::Client::new();
    for _ in 0..100 {
        if http
            .get(format!("http://{adr}/api/me"))
            .send()
            .await
            .is_ok()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Compte membre de la map 79, avec une session locale.
    let pool = sqlx::SqlitePool::connect(&db).await.unwrap();
    for q in [
        "INSERT INTO users (id, email, name, password_hash) VALUES (7, 'b@pop.fr', 'B', '!')",
        "INSERT INTO studios (id, name) VALUES (3, 'S')",
        "INSERT INTO memberships (studio_id, user_id, role) VALUES (3, 7, 'owner')",
        "INSERT INTO maps (id, studio_id, name) VALUES (79, 3, 'GrassCutter')",
    ] {
        sqlx::query(q).execute(&pool).await.unwrap();
    }
    let empreinte = {
        use sha2::Digest;
        sha2::Sha256::digest(b"session-direct")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at, remember) VALUES (?, 7, datetime('now', '+1 day'), 1)")
        .bind(&empreinte)
        .execute(&pool)
        .await
        .unwrap();
    let mut req = format!("ws://{adr}/api/maps/79/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("cookie", "pop_session=session-direct".parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    let _ = ws
        .send(Message::Text("{\"t\":\"place\",\"place\":\"test\"}".into()))
        .await;
    // Laisser le serveur s'abonner au canal de la map, puis envoyer comme Forge après une réception.
    tokio::time::sleep(Duration::from_millis(300)).await;
    pop_server::sync_api::notifier_recus(
        &hub.0,
        79,
        &[serde_json::json!({ "table": "tasks", "uid": "u", "op": "update", "version": 2 })],
    );
    let attendu = serde_json::json!({ "t": "refresh", "what": "tasks" });
    let mut vu = false;
    let fin = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::time::Instant::now() < fin {
        match tokio::time::timeout(Duration::from_millis(500), ws.next()).await {
            Ok(Some(Ok(Message::Text(t)))) => {
                if serde_json::from_str::<serde_json::Value>(&t).ok() == Some(attendu.clone()) {
                    vu = true;
                    break;
                }
            }
            Ok(Some(Ok(_))) => {}
            _ => {}
        }
    }
    assert!(
        vu,
        "le message envoyé sur le hub partagé n'est pas arrivé au client WebSocket"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
