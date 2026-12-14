//! #1289 : le serveur local de Forge relaie au VPS les routes VPS, avec la session VPS de Forge ; hors ligne, 503.
//! Fichier à part : le mode Local vaut pour tout le processus.
use axum::{
    body::Bytes,
    http::{HeaderMap, Method, Uri},
    routing::any,
    Router,
};
use pop_server::{serve, Config};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

type Recus = Arc<Mutex<Vec<(String, String, String, String, String)>>>;

/// Faux VPS : note méthode, chemin, cookie, x-pop et corps, et répond avec un Set-Cookie (qui ne doit pas passer).
async fn faux_vps(recus: Recus) -> String {
    let app = Router::new().fallback(any(move |m: Method, u: Uri, h: HeaderMap, corps: Bytes| {
        let recus = recus.clone();
        async move {
            let g = |n: &str| {
                h.get(n)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string()
            };
            recus.lock().unwrap().push((
                m.to_string(),
                u.to_string(),
                g("cookie"),
                g("x-pop"),
                String::from_utf8_lossy(&corps).to_string(),
            ));
            (
                [
                    ("content-type", "application/json"),
                    ("set-cookie", "pop_session=fuite; Path=/"),
                    ("x-faux-vps", "1"),
                ],
                r#"{"depuis":"vps"}"#,
            )
        }
    }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adr = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    adr
}

#[tokio::test]
async fn relais_des_routes_vps() {
    let recus: Recus = Default::default();
    let vps = faux_vps(recus.clone()).await;
    let dir = std::env::temp_dir().join(format!("pop-relais-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = format!("sqlite://{}", dir.join("pop-local.db").display()).replace('\\', "/");
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let cfg = Config::local(db.clone(), 0, dir.display().to_string(), vps.clone());
    let session_vps = cfg.session_vps.clone();
    session_vps.mettre(Some("jeton-vps".into()));
    tokio::spawn(serve(cfg, l));
    let http = reqwest::Client::new();
    for _ in 0..100 {
        if http.get(format!("{base}/api/me")).send().await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Session locale (comme Forge l'ouvrira, #1292).
    let pool = sqlx::SqlitePool::connect(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, email, name, password_hash) VALUES (7, 'b@pop.fr', 'B', '!')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let jeton = "session-locale";
    let empreinte = {
        use sha2::Digest;
        sha2::Sha256::digest(jeton.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at, remember) VALUES (?, 7, datetime('now', '+1 day'), 1)")
        .bind(&empreinte)
        .execute(&pool)
        .await
        .unwrap();
    let cookie = format!("pop_session={jeton}");

    // Critère 1 : lecture et écriture relayées, avec le cookie VPS et x-pop ; pas de Set-Cookie au retour.
    let r = http
        .get(format!("{base}/api/notifications?page=2"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers().get("set-cookie").is_none());
    assert_eq!(r.text().await.unwrap(), r#"{"depuis":"vps"}"#);
    let r = http
        .post(format!("{base}/api/studios/3/invitations"))
        .header("cookie", &cookie)
        .header("x-pop", "1")
        .header("content-type", "application/json")
        .body(r#"{"email":"c@pop.fr"}"#)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    {
        let v = recus.lock().unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(
            (v[0].0.as_str(), v[0].1.as_str()),
            ("GET", "/api/notifications?page=2")
        );
        assert_eq!(v[0].2, "pop_session=jeton-vps");
        assert_eq!(v[0].3, "1");
        assert_eq!(
            (v[1].0.as_str(), v[1].1.as_str(), v[1].4.as_str()),
            (
                "POST",
                "/api/studios/3/invitations",
                r#"{"email":"c@pop.fr"}"#
            )
        );
    }
    // Sans session locale : rien n'est relayé.
    let r = http
        .get(format!("{base}/api/notifications"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
    assert_eq!(recus.lock().unwrap().len(), 2);

    // Critère 2 : une route LOCAL est servie en local (jamais par le faux VPS).
    let r = http
        .get(format!("{base}/api/maps/79/tasks"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert!(r.headers().get("x-faux-vps").is_none());
    assert_eq!(recus.lock().unwrap().len(), 2);
    // Critère 2 : sans session VPS → 503 « Hors ligne ».
    session_vps.mettre(None);
    let r = http
        .get(format!("{base}/api/notifications"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 503);
    assert!(r.text().await.unwrap().contains("Hors ligne"));
    assert_eq!(recus.lock().unwrap().len(), 2);
    // Une lecture MIXTE sans VPS est servie en local (pas d'erreur « Hors ligne »).
    let r = http
        .get(format!("{base}/api/studios/3/members"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert_ne!(r.status(), 503);
    assert!(r.headers().get("x-faux-vps").is_none());
    // Critère 2 : VPS injoignable (rien n'écoute) → 503 « Hors ligne ». Second serveur local, même base.
    let l2 = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base2 = format!("http://{}", l2.local_addr().unwrap());
    let cfg2 = Config::local(
        db.clone(),
        0,
        dir.display().to_string(),
        "http://127.0.0.1:9".into(),
    );
    cfg2.session_vps.mettre(Some("jeton-vps".into()));
    tokio::spawn(serve(cfg2, l2));
    for _ in 0..100 {
        if http.get(format!("{base2}/api/me")).send().await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let r = http
        .get(format!("{base2}/api/notifications"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 503);
    assert!(r.text().await.unwrap().contains("Hors ligne"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1290, critère 3 : une préférence écrite dans Forge hors ligne est gardée en attente, une copie des catalogues ne
/// la remet pas à l'ancienne, et elle part au VPS dès qu'il y a une session.
#[tokio::test]
async fn preferences_en_attente() {
    let recus: Recus = Default::default();
    let vps = faux_vps(recus.clone()).await;
    let dir = std::env::temp_dir().join(format!("pop-prefs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = format!("sqlite://{}", dir.join("pop-local.db").display()).replace('\\', "/");
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let cfg = Config::local(db.clone(), 0, dir.display().to_string(), vps);
    let session_vps = cfg.session_vps.clone();
    tokio::spawn(serve(cfg, l));
    let http = reqwest::Client::new();
    for _ in 0..100 {
        if http.get(format!("{base}/api/me")).send().await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let pool = sqlx::SqlitePool::connect(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, email, name, password_hash) VALUES (7, 'b@pop.fr', 'B', '!')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let empreinte = {
        use sha2::Digest;
        sha2::Sha256::digest(b"session-prefs")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at, remember) VALUES (?, 7, datetime('now', '+1 day'), 1)")
        .bind(&empreinte)
        .execute(&pool)
        .await
        .unwrap();
    let put = |theme: &'static str| {
        http.put(format!("{base}/api/me/ui-prefs"))
            .header("cookie", "pop_session=session-prefs")
            .header("x-pop", "1")
            .header("content-type", "application/json")
            .body(format!(r#"{{"theme":"{theme}"}}"#))
            .send()
    };
    let prefs = || async {
        sqlx::query_scalar::<_, String>("SELECT ui_prefs FROM users WHERE id = 7")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    // Hors ligne (pas de session VPS) : écrite en local, gardée en attente.
    assert!(put("clair").await.unwrap().status().is_success());
    assert!(prefs().await.contains("clair"));
    let attente = pop_server::relais_vps::en_attente(&pool).await.unwrap();
    assert_eq!(attente.len(), 1);
    assert_eq!(attente[0].0, "/api/me/ui-prefs");
    // Une copie des catalogues avec l'ancienne valeur du VPS ne l'écrase pas.
    pop_server::sync_api::ecrire_catalogues(
        &pool,
        &serde_json::json!({ "moi": { "user": { "id": 7 }, "ui_prefs": { "theme": "ancien" }, "current_map": null } }),
    )
    .await
    .unwrap();
    assert!(prefs().await.contains("clair"));
    // En ligne : envoyée au VPS, plus rien en attente.
    session_vps.mettre(Some("jeton-vps".into()));
    assert!(put("bleu").await.unwrap().status().is_success());
    assert!(prefs().await.contains("bleu"));
    assert!(pop_server::relais_vps::en_attente(&pool)
        .await
        .unwrap()
        .is_empty());
    let v = recus.lock().unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].0.as_str(), v[0].1.as_str(), v[0].4.as_str()),
        ("PUT", "/api/me/ui-prefs", r#"{"theme":"bleu"}"#)
    );
    drop(v);
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1299 : connexion par le serveur local (session VPS gardée pour Forge, jeton de reprise rangé, session locale pour
/// la page), refus, et déconnexion des deux côtés.
#[tokio::test]
async fn connexion_et_deconnexion() {
    use axum::{
        http::StatusCode,
        routing::{get, post},
        Json,
    };
    let recus: Recus = Default::default();
    let r2 = recus.clone();
    let note = move |m: &str, u: &str, h: &HeaderMap, corps: String| {
        let c = h
            .get("cookie")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        r2.lock()
            .unwrap()
            .push((m.into(), u.into(), c, String::new(), corps));
    };
    let (n1, n2, n3) = (note.clone(), note.clone(), note.clone());
    let app = Router::new()
        .route(
            "/api/auth/login",
            post(move |h: HeaderMap, corps: String| async move {
                n1("POST", "/api/auth/login", &h, corps.clone());
                if corps.contains("\"bon\"") {
                    (
                        [("set-cookie", "pop_session=cookie-vps; Path=/; HttpOnly")],
                        Json(serde_json::json!({ "ok": true })),
                    )
                        .into_response()
                } else {
                    (
                        StatusCode::UNAUTHORIZED,
                        Json(serde_json::json!({ "error": "Mot de passe incorrect." })),
                    )
                        .into_response()
                }
            }),
        )
        .route(
            "/api/auth/forge-jeton",
            post(move |h: HeaderMap| async move {
                n2("POST", "/api/auth/forge-jeton", &h, String::new());
                Json(serde_json::json!({ "jeton": "jeton-reprise" }))
            }),
        )
        .route(
            "/api/me",
            get(|| async {
                Json(serde_json::json!({ "user": { "id": 7, "email": "b@pop.fr", "name": "B" } }))
            }),
        )
        .route(
            "/api/auth/logout",
            post(move |h: HeaderMap| async move {
                n3("POST", "/api/auth/logout", &h, String::new());
                Json(serde_json::json!({ "ok": true }))
            }),
        );
    use axum::response::IntoResponse;
    let lv = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let vps = format!("http://{}", lv.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(lv, app).await.unwrap() });
    let dir = std::env::temp_dir().join(format!("pop-connexion-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = format!("sqlite://{}", dir.join("pop-local.db").display()).replace('\\', "/");
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let cfg = Config::local(db.clone(), 0, dir.display().to_string(), vps);
    let session_vps = cfg.session_vps.clone();
    let reprises: Arc<Mutex<Vec<Option<String>>>> = Default::default();
    let rr = reprises.clone();
    session_vps.quand_reprise(Arc::new(move |j| rr.lock().unwrap().push(j)));
    tokio::spawn(serve(cfg, l));
    let http = reqwest::Client::new();
    for _ in 0..100 {
        if http.get(format!("{base}/api/me")).send().await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let login = |mdp: &'static str| {
        http.post(format!("{base}/api/auth/login"))
            .header("x-pop", "1")
            .header("content-type", "application/json")
            .body(format!(
                r#"{{"email":"b@pop.fr","password":"{mdp}","remember":false}}"#
            ))
            .send()
    };
    // Critère 2 : refusée par le VPS → rien n'est gardé.
    let r = login("faux").await.unwrap();
    assert_eq!(r.status(), 401);
    assert!(r.headers().get("set-cookie").is_none());
    assert_eq!(format!("{session_vps:?}"), "SessionVps(aucune)");
    assert!(reprises.lock().unwrap().is_empty());
    // Critère 1 : réussie → session VPS gardée, jeton de reprise rangé, session locale pour la page.
    let r = login("bon").await.unwrap();
    assert_eq!(r.status(), 200);
    let local = r
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        local.starts_with("pop_session=") && !local.contains("cookie-vps"),
        "{local}"
    );
    let cookie = local.split(';').next().unwrap().to_string();
    assert_eq!(format!("{session_vps:?}"), "SessionVps(ouverte)");
    assert_eq!(
        *reprises.lock().unwrap(),
        vec![Some("jeton-reprise".to_string())]
    );
    {
        let v = recus.lock().unwrap();
        let l = v.iter().rfind(|x| x.1 == "/api/auth/login").unwrap();
        assert!(
            l.4.contains("\"remember\":true"),
            "« Rester connecté » forcé : {}",
            l.4
        );
        let j = v.iter().find(|x| x.1 == "/api/auth/forge-jeton").unwrap();
        assert_eq!(j.2, "pop_session=cookie-vps");
    }
    let r = http
        .get(format!("{base}/api/me"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    // Critère 3 : déconnexion → session locale fermée, session VPS fermée et oubliée, jeton effacé.
    let r = http
        .post(format!("{base}/api/auth/logout"))
        .header("cookie", &cookie)
        .header("x-pop", "1")
        .send()
        .await
        .unwrap();
    assert!(r.status().is_success());
    let r = http
        .get(format!("{base}/api/me"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
    assert_eq!(format!("{session_vps:?}"), "SessionVps(aucune)");
    assert_eq!(reprises.lock().unwrap().last().cloned(), Some(None));
    assert!(recus
        .lock()
        .unwrap()
        .iter()
        .any(|x| x.1 == "/api/auth/logout" && x.2 == "pop_session=cookie-vps"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #1292 : au lancement, Forge rouvre la session VPS avec son jeton de reprise (cookie gardé, nouveau jeton rangé),
/// renvoie les préférences en attente et ouvre une session locale que la page reprend sans mot de passe.
#[tokio::test]
async fn reprise_au_lancement() {
    use axum::{
        http::StatusCode,
        response::IntoResponse,
        routing::{get, post, put},
        Json,
    };
    use pop_server::relais_vps::{reprendre, Reprise};
    let puts: Arc<Mutex<Vec<(String, String)>>> = Default::default();
    let p2 = puts.clone();
    let app = Router::new()
        .route(
            "/api/auth/forge-reprise",
            post(|corps: String| async move {
                if corps.contains("\"bon-jeton\"") {
                    (
                        [("set-cookie", "pop_session=cookie-vps; Path=/; HttpOnly")],
                        Json(serde_json::json!({ "jeton": "jeton-2" })),
                    )
                        .into_response()
                } else if corps.contains("\"jeton-limite\"") {
                    (
                        StatusCode::TOO_MANY_REQUESTS,
                        Json(serde_json::json!({ "error": "Trop de tentatives." })),
                    )
                        .into_response()
                } else {
                    (
                        StatusCode::UNAUTHORIZED,
                        Json(serde_json::json!({ "error": "Session expirée." })),
                    )
                        .into_response()
                }
            }),
        )
        .route(
            "/api/me",
            get(|| async {
                Json(serde_json::json!({ "user": { "id": 7, "email": "b@pop.fr", "name": "B" } }))
            }),
        )
        .route(
            "/api/me/ui-prefs",
            put(move |h: HeaderMap, corps: String| async move {
                let c = h
                    .get("cookie")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                p2.lock().unwrap().push((c, corps));
                Json(serde_json::json!({ "ok": true }))
            }),
        );
    let lv = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let vps = format!("http://{}", lv.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(lv, app).await.unwrap() });
    let dir = std::env::temp_dir().join(format!("pop-reprise-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = format!("sqlite://{}", dir.join("pop-local.db").display()).replace('\\', "/");
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let cfg = Config::local(db.clone(), 0, dir.display().to_string(), vps.clone());
    let session_vps = cfg.session_vps.clone();
    let reprises: Arc<Mutex<Vec<Option<String>>>> = Default::default();
    let rr = reprises.clone();
    session_vps.quand_reprise(Arc::new(move |j| rr.lock().unwrap().push(j)));
    tokio::spawn(serve(cfg, l));
    let http = reqwest::Client::new();
    for _ in 0..100 {
        if http.get(format!("{base}/api/me")).send().await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let pool = sqlx::SqlitePool::connect(&db).await.unwrap();
    sqlx::query("INSERT INTO compte_local (cle, valeur) VALUES ('attente:/api/me/ui-prefs', '{\"theme\":\"sombre\"}')")
        .execute(&pool)
        .await
        .unwrap();
    // Limite de débit (429) : pas un refus, le jeton rangé est gardé.
    assert_eq!(
        reprendre(&http, &vps, &session_vps, &pool, "jeton-limite").await,
        Reprise::HorsLigne
    );
    assert!(reprises.lock().unwrap().is_empty());
    // Jeton refusé : rien n'est gardé, le jeton rangé est effacé.
    assert_eq!(
        reprendre(&http, &vps, &session_vps, &pool, "vieux").await,
        Reprise::Refusee
    );
    assert_eq!(format!("{session_vps:?}"), "SessionVps(aucune)");
    assert_eq!(*reprises.lock().unwrap(), vec![None]);
    // VPS injoignable : hors ligne.
    assert_eq!(
        reprendre(
            &http,
            "http://127.0.0.1:9",
            &session_vps,
            &pool,
            "bon-jeton"
        )
        .await,
        Reprise::HorsLigne
    );
    // Critère 1 : jeton valide → cookie gardé, nouveau jeton rangé, préférence en attente envoyée.
    let Reprise::Ouverte { code } = reprendre(&http, &vps, &session_vps, &pool, "bon-jeton").await
    else {
        panic!("reprise refusée")
    };
    assert_eq!(format!("{session_vps:?}"), "SessionVps(ouverte)");
    assert_eq!(
        reprises.lock().unwrap().last().cloned(),
        Some(Some("jeton-2".to_string()))
    );
    assert_eq!(
        *puts.lock().unwrap(),
        vec![(
            "pop_session=cookie-vps".to_string(),
            "{\"theme\":\"sombre\"}".to_string()
        )]
    );
    assert!(pop_server::relais_vps::en_attente(&pool)
        .await
        .unwrap()
        .is_empty());
    // Critère 2 : la page reprend la session locale avec le code, sans mot de passe.
    let r = http
        .post(format!("{base}/api/auth/forge-reprise"))
        .header("x-pop", "1")
        .json(&serde_json::json!({ "jeton": code }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let cookie = r
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let moi: serde_json::Value = http
        .get(format!("{base}/api/me"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(moi["user"]["id"], 7, "{moi}");
    // Un nouveau lancement remplace la session de reprise locale : l'ancien code ne sert plus.
    let Reprise::Ouverte { code: code2 } =
        reprendre(&http, &vps, &session_vps, &pool, "bon-jeton").await
    else {
        panic!("seconde reprise refusée")
    };
    assert_ne!(code, code2);
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE resume_hash IS NOT NULL")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
    drop(pool);
    let _ = std::fs::remove_dir_all(&dir);
}
