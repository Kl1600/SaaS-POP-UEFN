//! `pop-server` : POP sur le VPS. Tout le serveur est dans la bibliothèque (`lib.rs`, #1212), que POP Forge utilise
//! aussi en mode local.
use pop_server::{admin_cli, open_db, run, Config};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "pop_server=info".into()))
        .init();
    let cfg = Config::from_env();
    // `pop-server admin …` : gérer les administrateurs depuis la machine du serveur, puis s'arrêter.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("admin") {
        let db = open_db(&cfg.db_url).await?;
        return admin_cli(&db, &args[1..]).await;
    }
    run(cfg).await
}
