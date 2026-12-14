use std::env;

use rand::Rng;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub server_host: String,
    pub server_port: u16,
    pub database_url: String,
    pub direct_database_url: Option<String>,
    pub db_max_connections: u32,
    pub jwt_secret: String,
    pub jwt_expiration_seconds: i64,
    pub cors_allowed_origins: Vec<String>,
    pub ollama_base_url: String,
    pub ollama_model: String,
    pub ollama_timeout_secs: u64,
    pub ollama_max_concurrent_requests: usize,
    pub room_expiration_secs: i64,
    pub default_mission_duration_secs: u64,
    pub max_active_rooms: usize,
}

pub fn generate_secure_secret() -> String {
    const CHARSET: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!@#$%^&*-_";
    let mut rng = rand::thread_rng();
    (0..48)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let _ = dotenvy::dotenv();

        let server_host = env::var("SERVER_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let server_port = env::var("SERVER_PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()
            .map_err(|e| format!("Invalid SERVER_PORT: {e}"))?;

        let database_url = env::var("DATABASE_URL")
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "DATABASE_URL must be set to your Neon PostgreSQL URL".to_string())?;

        let direct_database_url = env::var("DIRECT_DATABASE_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let db_max_connections = env::var("DB_MAX_CONNECTIONS")
            .unwrap_or_else(|_| "10".to_string())
            .parse::<u32>()
            .map_err(|e| format!("Invalid DB_MAX_CONNECTIONS: {e}"))?;

        let jwt_secret = match env::var("JWT_SECRET") {
            Ok(raw) if !raw.trim().is_empty() => {
                let s = raw.trim().to_string();
                if s.len() < 32 {
                    return Err("JWT_SECRET must be at least 32 characters".to_string());
                }
                s
            }
            _ => {
                tracing::warn!("JWT_SECRET not set; generating ephemeral runtime secret");
                generate_secure_secret()
            }
        };

        let jwt_expiration_seconds = env::var("JWT_EXPIRATION_SECONDS")
            .unwrap_or_else(|_| "86400".to_string())
            .parse::<i64>()
            .map_err(|e| format!("Invalid JWT_EXPIRATION_SECONDS: {e}"))?;

        let cors_raw = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".to_string());
        let cors_allowed_origins = cors_raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();

        let ollama_base_url = env::var("OLLAMA_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:11434".to_string())
            .trim_end_matches('/')
            .to_string();

        let ollama_model = env::var("OLLAMA_MODEL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "gemma4:e2b".to_string());

        let ollama_timeout_secs = env::var("OLLAMA_TIMEOUT_SECS")
            .unwrap_or_else(|_| "20".to_string())
            .parse::<u64>()
            .map_err(|e| format!("Invalid OLLAMA_TIMEOUT_SECS: {e}"))?;

        let ollama_max_concurrent_requests = env::var("OLLAMA_MAX_CONCURRENT_REQUESTS")
            .unwrap_or_else(|_| "2".to_string())
            .parse::<usize>()
            .map_err(|e| format!("Invalid OLLAMA_MAX_CONCURRENT_REQUESTS: {e}"))?;

        let room_expiration_secs = env::var("ROOM_EXPIRATION_SECONDS")
            .or_else(|_| env::var("ROOM_EXPIRATION_SECS"))
            .unwrap_or_else(|_| "1800".to_string())
            .parse::<i64>()
            .map_err(|e| format!("Invalid ROOM_EXPIRATION_SECS: {e}"))?;

        let default_mission_duration_secs = env::var("DEFAULT_MISSION_DURATION_SECS")
            .unwrap_or_else(|_| "300".to_string())
            .parse::<u64>()
            .map_err(|e| format!("Invalid DEFAULT_MISSION_DURATION_SECS: {e}"))?;

        let max_active_rooms = env::var("MAX_ACTIVE_ROOMS")
            .unwrap_or_else(|_| "500".to_string())
            .parse::<usize>()
            .map_err(|e| format!("Invalid MAX_ACTIVE_ROOMS: {e}"))?;

        Ok(Self {
            server_host,
            server_port,
            database_url,
            direct_database_url,
            db_max_connections,
            jwt_secret,
            jwt_expiration_seconds,
            cors_allowed_origins,
            ollama_base_url,
            ollama_model,
            ollama_timeout_secs,
            ollama_max_concurrent_requests,
            room_expiration_secs,
            default_mission_duration_secs,
            max_active_rooms,
        })
    }
}
