use anyhow::Result;
use nova_host_studio::{config::Config, database, routes, state::AppState};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,tower_http=info")),
        )
        .init();

    let config = Config::from_env()?;
    let pool = database::connect(&config.database_url, 5).await?;
    database::migrate(&pool).await?;
    tokio::fs::create_dir_all(&config.publish_dir).await?;
    tokio::fs::create_dir_all(&config.upload_dir).await?;

    let addr = config.bind_addr.clone();
    let app = routes::build(AppState::new(config, pool));
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("Nova Host Studio listening on http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = term => {},
    }
}
