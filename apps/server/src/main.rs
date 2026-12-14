use std::{net::SocketAddr, sync::Arc};

use signal_lost_server::{
    ai::OllamaService, build_router, config::AppConfig, database, rooms::RoomRegistry,
    state::AppState,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "signal_lost_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Arc::new(AppConfig::from_env()?);
    let db = database::init_pool(
        &config.database_url,
        config.direct_database_url.as_deref(),
        config.db_max_connections,
    )
    .await?;

    let ai = Arc::new(OllamaService::new(
        config.ollama_base_url.clone(),
        config.ollama_model.clone(),
        config.ollama_timeout_secs,
        config.ollama_max_concurrent_requests,
    ));
    let ollama_ok = ai.is_available().await;
    tracing::info!(
        ollama_url = %ai.base_url(),
        ollama_model = %ai.model_name(),
        ollama_available = ollama_ok,
        "Local AI configuration initialized"
    );

    let rooms = Arc::new(RoomRegistry::new());
    Arc::clone(&rooms).start_expiration_sweeper();

    let addr: SocketAddr = format!("{}:{}", config.server_host, config.server_port).parse()?;
    let state = AppState {
        config,
        db,
        ai,
        rooms,
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("SIGNAL LOST server listening on http://{}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("SIGNAL LOST server shut down gracefully");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
