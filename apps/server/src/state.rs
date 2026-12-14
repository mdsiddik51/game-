use std::sync::Arc;

use sqlx::PgPool;

use crate::{ai::OllamaService, config::AppConfig, rooms::RoomRegistry};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: PgPool,
    pub ai: Arc<OllamaService>,
    pub rooms: Arc<RoomRegistry>,
}
