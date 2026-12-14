use std::{collections::HashMap, sync::Arc};

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use tokio::sync::{mpsc, oneshot, RwLock};
use uuid::Uuid;

use crate::{
    ai::OllamaService,
    config::AppConfig,
    database,
    errors::AppError,
    game_engine::{spawn_room_actor, RoomActorCommand, RoomInitConfig},
    models::{GameMode, RoomStateSnapshot},
    utils::generate_room_code,
};

#[derive(Clone)]
pub struct RoomHandle {
    pub room_id: Uuid,
    pub room_code: String,
    pub sender: mpsc::Sender<RoomActorCommand>,
    pub expires_at: DateTime<Utc>,
}

pub struct RoomRegistry {
    rooms: RwLock<HashMap<String, RoomHandle>>,
}

impl Default for RoomRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl RoomRegistry {
    pub fn new() -> Self {
        Self {
            rooms: RwLock::new(HashMap::new()),
        }
    }

    pub async fn active_count(&self) -> usize {
        self.rooms.read().await.len()
    }

    pub async fn get_handle(&self, room_code: &str) -> Option<RoomHandle> {
        let code = room_code.trim().to_ascii_uppercase();
        self.rooms.read().await.get(&code).cloned()
    }

    pub async fn remove_room(&self, room_code: &str) {
        let code = room_code.trim().to_ascii_uppercase();
        self.rooms.write().await.remove(&code);
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_room(
        self: &Arc<Self>,
        config: Arc<AppConfig>,
        db: PgPool,
        ai: Arc<OllamaService>,
        host_user_id: Uuid,
        host_username: String,
        host_is_guest: bool,
        room_name: String,
        mode: GameMode,
        max_players: usize,
    ) -> Result<RoomStateSnapshot, AppError> {
        let clamped_max = max_players.clamp(3, 5);
        let min_players = 3;

        // Allocate unique 6-char room code without holding lock across DB await
        let mut room_code = generate_room_code();
        {
            let guard = self.rooms.read().await;
            if guard.len() >= config.max_active_rooms {
                return Err(AppError::ServiceUnavailable(
                    "Server room capacity reached; try again shortly".to_string(),
                ));
            }
            for _ in 0..10 {
                if !guard.contains_key(&room_code) {
                    break;
                }
                room_code = generate_room_code();
            }
        }

        let room_id = Uuid::new_v4();
        let now = Utc::now();
        let expires_at = now + chrono::Duration::seconds(config.room_expiration_secs);

        database::persist_room_created(
            &db,
            room_id,
            &room_code,
            &room_name,
            mode,
            host_user_id,
            min_players as i32,
            clamped_max as i32,
            expires_at,
        )
        .await?;

        let sender = spawn_room_actor(
            RoomInitConfig {
                room_id,
                room_code: room_code.clone(),
                room_name,
                mode,
                host_user_id,
                host_username,
                host_is_guest,
                min_players,
                max_players: clamped_max,
                created_at: now,
                expires_at,
            },
            config,
            db,
            ai,
            Arc::clone(self),
        );

        let handle = RoomHandle {
            room_id,
            room_code: room_code.clone(),
            sender: sender.clone(),
            expires_at,
        };

        {
            let mut guard = self.rooms.write().await;
            guard.insert(room_code, handle);
        }

        let (tx, rx) = oneshot::channel();
        sender
            .send(RoomActorCommand::GetSnapshot { reply: tx })
            .await
            .map_err(|_| AppError::Internal("Room actor failed to initialize".to_string()))?;

        rx.await
            .map_err(|_| AppError::Internal("Room snapshot channel closed".to_string()))
    }

    pub async fn join_room_http(
        &self,
        db: &PgPool,
        room_code: &str,
        user_id: Uuid,
        username: String,
        is_guest: bool,
    ) -> Result<RoomStateSnapshot, AppError> {
        let handle = self
            .get_handle(room_code)
            .await
            .ok_or_else(|| AppError::NotFound("Room not found or expired".to_string()))?;

        let (tx, rx) = oneshot::channel();
        handle
            .sender
            .send(RoomActorCommand::JoinPlayer {
                user_id,
                username,
                is_guest,
                reply: tx,
            })
            .await
            .map_err(|_| AppError::ServiceUnavailable("Room is shutting down".to_string()))?;

        let snapshot = rx
            .await
            .map_err(|_| AppError::Internal("Room join response dropped".to_string()))??;

        database::persist_room_player_join(db, handle.room_id, user_id).await?;
        Ok(snapshot)
    }

    pub async fn get_room_snapshot(&self, room_code: &str) -> Result<RoomStateSnapshot, AppError> {
        let handle = self
            .get_handle(room_code)
            .await
            .ok_or_else(|| AppError::NotFound("Room not found or expired".to_string()))?;

        let (tx, rx) = oneshot::channel();
        handle
            .sender
            .send(RoomActorCommand::GetSnapshot { reply: tx })
            .await
            .map_err(|_| AppError::ServiceUnavailable("Room is unavailable".to_string()))?;

        rx.await
            .map_err(|_| AppError::Internal("Room snapshot response dropped".to_string()))
    }

    pub async fn list_waiting_rooms(&self) -> Vec<RoomStateSnapshot> {
        let handles: Vec<RoomHandle> = {
            let guard = self.rooms.read().await;
            guard.values().cloned().collect()
        };

        let mut snapshots = Vec::new();
        for handle in handles {
            let (tx, rx) = oneshot::channel();
            if handle
                .sender
                .send(RoomActorCommand::GetSnapshot { reply: tx })
                .await
                .is_ok()
            {
                if let Ok(snap) = rx.await {
                    snapshots.push(snap);
                }
            }
        }
        snapshots.sort_by_key(|a| std::cmp::Reverse(a.created_at));
        snapshots
    }

    pub fn start_expiration_sweeper(self: Arc<Self>) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
            loop {
                interval.tick().await;
                let now = Utc::now();
                let expired: Vec<RoomHandle> = {
                    let guard = self.rooms.read().await;
                    guard
                        .values()
                        .filter(|h| h.expires_at <= now)
                        .cloned()
                        .collect()
                };
                for h in expired {
                    let _ = h.sender.send(RoomActorCommand::Expire).await;
                    self.remove_room(&h.room_code).await;
                }
            }
        });
    }
}
