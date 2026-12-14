use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    time::Duration,
};

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use crate::{
    ai::{HintPayload, OllamaService},
    config::AppConfig,
    database::{self, PlayerMissionOutcome},
    errors::AppError,
    missions::{
        build_mission_state, build_role_briefing, daily_seed_for_today, puzzle_kinds_for_mode,
        MissionState,
    },
    models::{
        ChatChannel, ClientCommand, EventSeverity, NarrativeSource, PlayerPosition, PlayerRole,
        PuzzleInteractAction, PuzzleStatus, RoomPlayerView, RoomStateSnapshot, RoomStatus,
        ServerEvent, ServerEventEnvelope, ShipRoomId,
    },
    procedural::{generate_procedural_mission, MissionNarrative},
    rooms::RoomRegistry,
};

pub struct RoomInitConfig {
    pub room_id: Uuid,
    pub room_code: String,
    pub room_name: String,
    pub mode: GameModeAlias,
    pub host_user_id: Uuid,
    pub host_username: String,
    pub host_is_guest: bool,
    pub min_players: usize,
    pub max_players: usize,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

type GameModeAlias = crate::models::GameMode;

pub enum RoomActorCommand {
    GetSnapshot {
        reply: oneshot::Sender<RoomStateSnapshot>,
    },
    JoinPlayer {
        user_id: Uuid,
        username: String,
        is_guest: bool,
        reply: oneshot::Sender<Result<RoomStateSnapshot, AppError>>,
    },
    ConnectSocket {
        user_id: Uuid,
        conn_id: Uuid,
        sink: mpsc::Sender<ServerEventEnvelope>,
        reply: oneshot::Sender<Result<(), AppError>>,
    },
    DisconnectSocket {
        user_id: Uuid,
        conn_id: Uuid,
    },
    ClientWsCommand {
        user_id: Uuid,
        command_id: Option<String>,
        command: ClientCommand,
    },
    ApplyGeneratedMission {
        mode: GameModeAlias,
        difficulty: u8,
        wave: u32,
        narrative: MissionNarrative,
        seed: u64,
        daily_challenge_id: Option<Uuid>,
        roles_assigned: Vec<(Uuid, PlayerRole)>,
    },
    DeliverAiHint {
        puzzle_title: String,
        hint: HintPayload,
    },
    Expire,
}

struct PlayerConnection {
    conn_id: Uuid,
    sink: mpsc::Sender<ServerEventEnvelope>,
}

struct RoomActor {
    room_id: Uuid,
    room_code: String,
    room_name: String,
    mode: GameModeAlias,
    status: RoomStatus,
    host_user_id: Uuid,
    min_players: usize,
    max_players: usize,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    players: Vec<RoomPlayerView>,
    puzzles_solved_by_user: HashMap<Uuid, i32>,
    mission: Option<MissionState>,
    connections: HashMap<Uuid, PlayerConnection>,
    seen_commands: VecDeque<String>,
    seen_command_set: HashSet<String>,
    starting_mission: bool,
    config: Arc<AppConfig>,
    db: PgPool,
    ai: Arc<OllamaService>,
    registry: Arc<RoomRegistry>,
    self_tx: mpsc::Sender<RoomActorCommand>,
}

pub fn spawn_room_actor(
    init: RoomInitConfig,
    config: Arc<AppConfig>,
    db: PgPool,
    ai: Arc<OllamaService>,
    registry: Arc<RoomRegistry>,
) -> mpsc::Sender<RoomActorCommand> {
    let (tx, mut rx) = mpsc::channel::<RoomActorCommand>(256);

    let host = RoomPlayerView {
        user_id: init.host_user_id,
        username: init.host_username,
        is_guest: init.host_is_guest,
        is_host: true,
        is_ready: false,
        connected: false,
        role: None,
        position: PlayerPosition::default(),
        health: 100,
    };

    let mut actor = RoomActor {
        room_id: init.room_id,
        room_code: init.room_code,
        room_name: init.room_name,
        mode: init.mode,
        status: RoomStatus::Waiting,
        host_user_id: init.host_user_id,
        min_players: init.min_players,
        max_players: init.max_players,
        created_at: init.created_at,
        expires_at: init.expires_at,
        players: vec![host],
        puzzles_solved_by_user: HashMap::new(),
        mission: None,
        connections: HashMap::new(),
        seen_commands: VecDeque::with_capacity(512),
        seen_command_set: HashSet::new(),
        starting_mission: false,
        config,
        db,
        ai,
        registry,
        self_tx: tx.clone(),
    };

    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = ticker.tick(), if actor.status == RoomStatus::InProgress => {
                    actor.on_tick();
                }
                maybe_cmd = rx.recv() => {
                    match maybe_cmd {
                        Some(RoomActorCommand::Expire) | None => {
                            actor.status = RoomStatus::Expired;
                            actor.broadcast(ServerEvent::ConnectionError {
                                code: "ROOM_EXPIRED".to_string(),
                                message: "Room session expired".to_string(),
                                command_id: None,
                            });
                            break;
                        }
                        Some(cmd) => {
                            actor.handle_command(cmd);
                        }
                    }
                }
            }
        }
    });

    tx
}

impl RoomActor {
    fn snapshot(&self) -> RoomStateSnapshot {
        RoomStateSnapshot {
            room_code: self.room_code.clone(),
            room_name: self.room_name.clone(),
            mode: self.mode,
            status: self.status,
            host_user_id: self.host_user_id,
            min_players: self.min_players,
            max_players: self.max_players,
            players: self.players.clone(),
            mission: self.mission.as_ref().map(|m| m.to_public_view()),
            created_at: self.created_at,
            expires_at: self.expires_at,
        }
    }

    fn send_to_user(&self, user_id: Uuid, envelope: ServerEventEnvelope) {
        if let Some(conn) = self.connections.get(&user_id) {
            if let Err(err) = conn.sink.try_send(envelope) {
                tracing::debug!(user_id = %user_id, room = %self.room_code, error = %err, "Dropped WS event due to slow consumer or closed sink");
            }
        }
    }

    fn broadcast(&self, event: ServerEvent) {
        let env = ServerEventEnvelope::new(event);
        for (uid, conn) in &self.connections {
            if let Err(err) = conn.sink.try_send(env.clone()) {
                tracing::debug!(user_id = %uid, room = %self.room_code, error = %err, "Broadcast drop");
            }
        }
    }

    fn send_error(
        &self,
        user_id: Uuid,
        code: &str,
        message: impl Into<String>,
        command_id: Option<String>,
    ) {
        let env = ServerEventEnvelope::new(ServerEvent::ConnectionError {
            code: code.to_string(),
            message: message.into(),
            command_id: command_id.clone(),
        })
        .with_command_id(command_id);
        self.send_to_user(user_id, env);
    }

    fn is_duplicate_command(&mut self, command_id: &Option<String>) -> bool {
        let Some(cid) = command_id else {
            return false;
        };
        if self.seen_command_set.contains(cid) {
            return true;
        }
        if self.seen_commands.len() >= 512 {
            if let Some(oldest) = self.seen_commands.pop_front() {
                self.seen_command_set.remove(&oldest);
            }
        }
        self.seen_commands.push_back(cid.clone());
        self.seen_command_set.insert(cid.clone());
        false
    }

    fn migrate_host_if_needed(&mut self) {
        let host_missing_or_disconnected = self
            .players
            .iter()
            .find(|p| p.user_id == self.host_user_id)
            .is_none_or(|p| !p.connected);

        if host_missing_or_disconnected {
            if let Some(next) = self
                .players
                .iter()
                .find(|p| p.connected && p.user_id != self.host_user_id)
                .map(|p| p.user_id)
                .or_else(|| self.players.first().map(|p| p.user_id))
            {
                self.host_user_id = next;
                for p in &mut self.players {
                    p.is_host = p.user_id == next;
                }
                let db = self.db.clone();
                let room_id = self.room_id;
                let status = self.status;
                tokio::spawn(async move {
                    let _ = database::update_room_status(&db, room_id, status, next).await;
                });
            }
        }
    }

    fn send_private_role_and_clues(&self, user_id: Uuid) {
        let Some(player) = self.players.iter().find(|p| p.user_id == user_id) else {
            return;
        };
        let Some(role) = player.role else {
            return;
        };

        self.send_to_user(
            user_id,
            ServerEventEnvelope::new(ServerEvent::PlayerRoleAssigned {
                room_code: self.room_code.clone(),
                role,
                briefing: build_role_briefing(role),
            }),
        );

        if let Some(mission) = &self.mission {
            let role_clues = mission
                .puzzles
                .iter()
                .flat_map(|p| p.clues.iter())
                .filter(|c| c.target_role == role)
                .cloned()
                .collect::<Vec<_>>();

            self.send_to_user(
                user_id,
                ServerEventEnvelope::new(ServerEvent::PlayerPrivateClue {
                    room_code: self.room_code.clone(),
                    clues: role_clues,
                }),
            );
        }
    }

    fn handle_command(&mut self, cmd: RoomActorCommand) {
        match cmd {
            RoomActorCommand::GetSnapshot { reply } => {
                let _ = reply.send(self.snapshot());
            }
            RoomActorCommand::JoinPlayer {
                user_id,
                username,
                is_guest,
                reply,
            } => {
                if let Some(existing) = self.players.iter().find(|p| p.user_id == user_id) {
                    let _ = existing;
                    let _ = reply.send(Ok(self.snapshot()));
                    return;
                }
                if self.status != RoomStatus::Waiting {
                    let _ = reply.send(Err(AppError::Forbidden(
                        "Mission already in progress; cannot join new session".to_string(),
                    )));
                    return;
                }
                if self.players.len() >= self.max_players {
                    let _ = reply.send(Err(AppError::Conflict(
                        "Room is full (maximum crew capacity reached)".to_string(),
                    )));
                    return;
                }

                let new_player = RoomPlayerView {
                    user_id,
                    username,
                    is_guest,
                    is_host: false,
                    is_ready: false,
                    connected: false,
                    role: None,
                    position: PlayerPosition::default(),
                    health: 100,
                };
                self.players.push(new_player.clone());
                self.broadcast(ServerEvent::PlayerJoined {
                    room_code: self.room_code.clone(),
                    player: new_player,
                });
                self.broadcast(ServerEvent::RoomUpdated {
                    room: self.snapshot(),
                });
                let _ = reply.send(Ok(self.snapshot()));
            }
            RoomActorCommand::ConnectSocket {
                user_id,
                conn_id,
                sink,
                reply,
            } => {
                let Some(player) = self.players.iter_mut().find(|p| p.user_id == user_id) else {
                    let _ = reply.send(Err(AppError::Forbidden(
                        "You are not a member of this room; join with the room code first"
                            .to_string(),
                    )));
                    return;
                };

                // Replace any older duplicate connection for the same user
                if let Some(old_conn) = self
                    .connections
                    .insert(user_id, PlayerConnection { conn_id, sink })
                {
                    let _ = old_conn.sink.try_send(ServerEventEnvelope::new(
                        ServerEvent::ConnectionError {
                            code: "DUPLICATE_CONNECTION".to_string(),
                            message: "Session opened in another tab; this connection was replaced"
                                .to_string(),
                            command_id: None,
                        },
                    ));
                }

                player.connected = true;
                let _ = reply.send(Ok(()));

                // Send fresh room state + private role/clues exclusively to the reconnecting player
                self.send_to_user(
                    user_id,
                    ServerEventEnvelope::new(ServerEvent::RoomUpdated {
                        room: self.snapshot(),
                    }),
                );
                if self.status == RoomStatus::InProgress {
                    self.send_private_role_and_clues(user_id);
                }

                self.broadcast(ServerEvent::RoomUpdated {
                    room: self.snapshot(),
                });
            }
            RoomActorCommand::DisconnectSocket { user_id, conn_id } => {
                let is_current = self
                    .connections
                    .get(&user_id)
                    .is_some_and(|c| c.conn_id == conn_id);
                if !is_current {
                    return;
                }

                self.connections.remove(&user_id);
                if let Some(p) = self.players.iter_mut().find(|p| p.user_id == user_id) {
                    p.connected = false;
                }
                if let Some(mission) = &mut self.mission {
                    for puz in &mut mission.puzzles {
                        puz.synced_players.retain(|id| *id != user_id);
                    }
                }
                self.migrate_host_if_needed();
                self.broadcast(ServerEvent::RoomUpdated {
                    room: self.snapshot(),
                });
            }
            RoomActorCommand::ClientWsCommand {
                user_id,
                command_id,
                command,
            } => {
                if self.is_duplicate_command(&command_id) {
                    return;
                }
                self.handle_client_command(user_id, command_id, command);
            }
            RoomActorCommand::ApplyGeneratedMission {
                mode,
                difficulty,
                wave,
                narrative,
                seed,
                daily_challenge_id,
                roles_assigned,
            } => {
                self.starting_mission = false;
                let mut active_roles = Vec::new();
                for (uid, role) in &roles_assigned {
                    if let Some(p) = self.players.iter_mut().find(|p| p.user_id == *uid) {
                        p.role = Some(*role);
                        p.position = PlayerPosition::default();
                        p.health = 100;
                        active_roles.push(*role);
                    }
                }
                if active_roles.is_empty() {
                    return;
                }

                let mission = build_mission_state(
                    mode,
                    difficulty,
                    wave,
                    self.config.default_mission_duration_secs,
                    &active_roles,
                    narrative,
                    seed,
                    daily_challenge_id,
                );
                let prev_score = self.mission.as_ref().map_or(0, |m| m.score);
                let mut mission = mission;
                if wave > 1 {
                    mission.score = prev_score;
                }

                let public_mission = mission.to_public_view();
                let mission_id = mission.mission_id;
                let title = mission.title.clone();
                let story = mission.story.clone();
                let ai_generated = mission.ai_source == NarrativeSource::Ollama;

                self.mission = Some(mission);
                self.status = RoomStatus::InProgress;
                self.mode = mode;

                // Persist mission start without blocking actor
                let db = self.db.clone();
                let room_id = self.room_id;
                let host_id = self.host_user_id;
                let pub_cfg = serde_json::to_value(&public_mission).unwrap_or_default();
                tokio::spawn(async move {
                    let _ =
                        database::update_room_status(&db, room_id, RoomStatus::InProgress, host_id)
                            .await;
                    let _ = database::persist_mission_started(
                        &db,
                        mission_id,
                        room_id,
                        mode,
                        &title,
                        &story,
                        difficulty as i32,
                        wave as i32,
                        ai_generated,
                        &pub_cfg,
                    )
                    .await;
                });

                self.broadcast(ServerEvent::MissionStarted {
                    room_code: self.room_code.clone(),
                    mission: public_mission,
                });
                self.broadcast(ServerEvent::RoomUpdated {
                    room: self.snapshot(),
                });

                // Dispatch role assignments & private clues strictly per player
                let player_ids: Vec<Uuid> = self.players.iter().map(|p| p.user_id).collect();
                for uid in player_ids {
                    self.send_private_role_and_clues(uid);
                }
            }
            RoomActorCommand::DeliverAiHint { puzzle_title, hint } => {
                self.broadcast(ServerEvent::MissionEvent {
                    room_code: self.room_code.clone(),
                    severity: EventSeverity::Info,
                    title: format!("AI Tactical Hint: {puzzle_title}"),
                    message: hint.hint,
                    ship_room: None,
                });
            }
            RoomActorCommand::Expire => {
                self.status = RoomStatus::Expired;
            }
        }
    }

    fn handle_client_command(
        &mut self,
        user_id: Uuid,
        command_id: Option<String>,
        command: ClientCommand,
    ) {
        if !self.players.iter().any(|p| p.user_id == user_id) {
            self.send_error(
                user_id,
                "UNAUTHORIZED",
                "Not a member of this room",
                command_id,
            );
            return;
        }

        match command {
            ClientCommand::RoomJoin { .. } => {
                self.send_to_user(
                    user_id,
                    ServerEventEnvelope::new(ServerEvent::RoomUpdated {
                        room: self.snapshot(),
                    })
                    .with_command_id(command_id),
                );
            }
            ClientCommand::RoomLeave { .. } => {
                let removed = self
                    .players
                    .iter()
                    .find(|p| p.user_id == user_id)
                    .map(|p| p.username.clone());
                self.players.retain(|p| p.user_id != user_id);
                self.connections.remove(&user_id);
                if let Some(username) = removed {
                    self.broadcast(ServerEvent::PlayerLeft {
                        room_code: self.room_code.clone(),
                        user_id,
                        username,
                        reason: "left_room".to_string(),
                    });
                }
                if self.players.is_empty() {
                    let registry = Arc::clone(&self.registry);
                    let code = self.room_code.clone();
                    tokio::spawn(async move {
                        registry.remove_room(&code).await;
                    });
                    return;
                }
                self.migrate_host_if_needed();
                self.broadcast(ServerEvent::RoomUpdated {
                    room: self.snapshot(),
                });
            }
            ClientCommand::PlayerReady { ready, .. } => {
                if self.status != RoomStatus::Waiting {
                    self.send_error(
                        user_id,
                        "INVALID_STATE",
                        "Cannot toggle ready state after mission launch",
                        command_id,
                    );
                    return;
                }
                if let Some(p) = self.players.iter_mut().find(|p| p.user_id == user_id) {
                    p.is_ready = ready;
                }
                self.broadcast(ServerEvent::RoomUpdated {
                    room: self.snapshot(),
                });
            }
            ClientCommand::MissionStart {
                mode, difficulty, ..
            } => {
                if user_id != self.host_user_id {
                    self.send_error(
                        user_id,
                        "FORBIDDEN",
                        "Only the room host can launch the mission",
                        command_id,
                    );
                    return;
                }
                if self.status != RoomStatus::Waiting
                    && self.status != RoomStatus::Completed
                    && self.status != RoomStatus::Failed
                {
                    self.send_error(
                        user_id,
                        "ALREADY_RUNNING",
                        "A mission is already in progress",
                        command_id,
                    );
                    return;
                }
                if self.starting_mission {
                    return;
                }
                if self.players.len() < self.min_players {
                    self.send_error(
                        user_id,
                        "CREW_TOO_SMALL",
                        format!(
                            "At least {} crew members are required to launch (currently {})",
                            self.min_players,
                            self.players.len()
                        ),
                        command_id,
                    );
                    return;
                }
                let unready: Vec<String> = self
                    .players
                    .iter()
                    .filter(|p| p.user_id != self.host_user_id && !p.is_ready)
                    .map(|p| p.username.clone())
                    .collect();
                if !unready.is_empty() {
                    self.send_error(
                        user_id,
                        "CREW_NOT_READY",
                        format!("Waiting on crew ready status: {}", unready.join(", ")),
                        command_id,
                    );
                    return;
                }

                self.starting_mission = true;
                let chosen_mode = mode.unwrap_or(self.mode);
                let chosen_diff = difficulty.unwrap_or(1).clamp(1, 5);
                self.trigger_mission_generation(chosen_mode, chosen_diff, 1);
            }
            ClientCommand::PlayerMove { position, .. } => {
                if self.status != RoomStatus::InProgress {
                    return;
                }
                let x = position.x.clamp(24.0, 936.0);
                let y = position.y.clamp(24.0, 616.0);

                // Validate door status when moving between ship rooms
                let current_room = self
                    .players
                    .iter()
                    .find(|p| p.user_id == user_id)
                    .map(|p| p.position.ship_room);

                if let (Some(from_r), Some(mission)) = (current_room, &self.mission) {
                    if from_r != position.ship_room {
                        let blocked = mission.doors.iter().any(|d| {
                            ((d.from_room == from_r && d.to_room == position.ship_room)
                                || (d.to_room == from_r && d.from_room == position.ship_room))
                                && (d.is_locked || d.is_damaged)
                        });
                        if blocked {
                            self.send_error(
                                user_id,
                                "DOOR_BLOCKED",
                                "Bulkhead door is damaged or locked — repair it before crossing",
                                command_id,
                            );
                            return;
                        }
                    }
                }

                if let Some(p) = self.players.iter_mut().find(|p| p.user_id == user_id) {
                    p.position = PlayerPosition {
                        ship_room: position.ship_room,
                        x,
                        y,
                    };
                }

                if let Some(mission) = &self.mission {
                    self.broadcast(ServerEvent::MissionUpdated {
                        room_code: self.room_code.clone(),
                        resources: mission.resources.clone(),
                        score: mission.score,
                        wave: mission.wave,
                        objectives: mission.objectives.clone(),
                        players: Some(self.players.clone()),
                    });
                }
            }
            ClientCommand::PuzzleInteract {
                puzzle_id,
                action,
                door_id,
                ..
            } => {
                self.handle_puzzle_interact(user_id, command_id, &puzzle_id, action, door_id);
            }
            ClientCommand::PuzzleSubmit {
                puzzle_id, answer, ..
            } => {
                self.handle_puzzle_submit(user_id, command_id, &puzzle_id, answer);
            }
            ClientCommand::ChatSend {
                message, channel, ..
            } => {
                let clean = message.trim();
                if clean.is_empty() || clean.len() > 300 {
                    self.send_error(
                        user_id,
                        "INVALID_CHAT",
                        "Message must be between 1 and 300 characters",
                        command_id,
                    );
                    return;
                }
                let player = self.players.iter().find(|p| p.user_id == user_id);
                let username = player.map_or_else(|| "Unknown".to_string(), |p| p.username.clone());
                let role = player.and_then(|p| p.role);
                self.broadcast(ServerEvent::ChatMessage {
                    room_code: self.room_code.clone(),
                    user_id,
                    username,
                    role,
                    message: clean.to_string(),
                    channel: channel.unwrap_or(ChatChannel::Crew),
                });
            }
            ClientCommand::GameRequestHint { puzzle_id, .. } => {
                self.handle_request_hint(user_id, command_id, puzzle_id);
            }
            ClientCommand::SystemPing { client_time_ms } => {
                self.send_to_user(
                    user_id,
                    ServerEventEnvelope::new(ServerEvent::SystemPong {
                        client_time_ms,
                        server_time_ms: Utc::now().timestamp_millis(),
                    })
                    .with_command_id(command_id),
                );
            }
        }
    }

    fn trigger_mission_generation(&self, mode: GameModeAlias, difficulty: u8, wave: u32) {
        let role_pool = PlayerRole::assign_for_count(self.players.len());
        let roles_assigned: Vec<(Uuid, PlayerRole)> = self
            .players
            .iter()
            .zip(role_pool)
            .map(|(p, r)| (p.user_id, r))
            .collect();

        let kinds = puzzle_kinds_for_mode(mode, wave);
        let player_count = self.players.len();
        let ai = Arc::clone(&self.ai);
        let db = self.db.clone();
        let tx = self.self_tx.clone();
        let room_code = self.room_code.clone();

        tokio::spawn(async move {
            let (seed, daily_id, cache_key) = if mode == GameModeAlias::Daily {
                let today = Utc::now().date_naive();
                let seed = daily_seed_for_today();
                let fallback =
                    generate_procedural_mission(GameModeAlias::Daily, difficulty, 1, &kinds, seed);
                let daily_rec = database::get_or_create_daily_challenge(
                    &db,
                    today,
                    &fallback.title,
                    &fallback.story,
                    serde_json::json!({ "seed": seed }),
                    false,
                )
                .await
                .ok();
                (seed, daily_rec.map(|d| d.id), format!("daily-{}", today))
            } else {
                let seed: u64 = rand::random();
                (
                    seed,
                    None,
                    format!("{:?}-d{}-w{}-{}", mode, difficulty, wave, room_code),
                )
            };

            let narrative = ai
                .generate_mission_narrative(
                    mode,
                    difficulty,
                    wave,
                    player_count,
                    &kinds,
                    seed,
                    &cache_key,
                )
                .await;

            let _ = tx
                .send(RoomActorCommand::ApplyGeneratedMission {
                    mode,
                    difficulty,
                    wave,
                    narrative,
                    seed,
                    daily_challenge_id: daily_id,
                    roles_assigned,
                })
                .await;
        });
    }

    fn handle_puzzle_interact(
        &mut self,
        user_id: Uuid,
        command_id: Option<String>,
        puzzle_id: &str,
        action: PuzzleInteractAction,
        door_id: Option<String>,
    ) {
        if self.status != RoomStatus::InProgress {
            return;
        }

        let player_role = self
            .players
            .iter()
            .find(|p| p.user_id == user_id)
            .and_then(|p| p.role);
        let mut repaired_room: Option<ShipRoomId> = None;
        let mut inspect_puzzle: Option<crate::models::PuzzlePublicView> = None;
        let mut sync_broadcast: Option<(crate::models::PuzzlePublicView, Option<String>)> = None;
        let mut not_found = false;

        {
            let Some(mission) = &mut self.mission else {
                return;
            };

            if action == PuzzleInteractAction::RepairDoor {
                if let Some(did) = door_id.as_deref() {
                    if let Some(door) = mission.doors.iter_mut().find(|d| d.id == did) {
                        door.is_damaged = false;
                        door.is_locked = false;
                        let bonus = if player_role == Some(PlayerRole::Engineer) {
                            50
                        } else {
                            25
                        };
                        mission.score += bonus;
                        repaired_room = Some(door.to_room);
                    }
                }
            } else if let Some(puzzle) = mission.puzzles.iter_mut().find(|p| p.id == puzzle_id) {
                match action {
                    PuzzleInteractAction::Inspect => {
                        inspect_puzzle = Some(puzzle.to_public_view());
                    }
                    PuzzleInteractAction::SyncHold => {
                        if !puzzle.synced_players.contains(&user_id) {
                            puzzle.synced_players.push(user_id);
                        }
                        sync_broadcast = Some((
                            puzzle.to_public_view(),
                            Some("Crew member holding Panel Sync lock".to_string()),
                        ));
                    }
                    PuzzleInteractAction::SyncRelease => {
                        puzzle.synced_players.retain(|id| *id != user_id);
                        sync_broadcast = Some((puzzle.to_public_view(), None));
                    }
                    PuzzleInteractAction::RepairDoor => {}
                }
            } else {
                not_found = true;
            }
        }

        if let Some(ship_room) = repaired_room {
            let did = door_id.unwrap_or_default();
            self.broadcast(ServerEvent::MissionEvent {
                room_code: self.room_code.clone(),
                severity: EventSeverity::Info,
                title: "Bulkhead Repaired".to_string(),
                message: format!("Door {did} restored to operational status."),
                ship_room: Some(ship_room),
            });
            self.broadcast(ServerEvent::RoomUpdated {
                room: self.snapshot(),
            });
            return;
        }

        if not_found {
            self.send_error(
                user_id,
                "NOT_FOUND",
                "Puzzle terminal not found",
                command_id,
            );
            return;
        }

        if let Some(puzzle) = inspect_puzzle {
            self.send_to_user(
                user_id,
                ServerEventEnvelope::new(ServerEvent::PuzzleUpdated {
                    room_code: self.room_code.clone(),
                    puzzle,
                    feedback: None,
                    accepted: None,
                })
                .with_command_id(command_id),
            );
        } else if let Some((puzzle, feedback)) = sync_broadcast {
            self.broadcast(ServerEvent::PuzzleUpdated {
                room_code: self.room_code.clone(),
                puzzle,
                feedback,
                accepted: None,
            });
        }
    }

    fn handle_puzzle_submit(
        &mut self,
        user_id: Uuid,
        command_id: Option<String>,
        puzzle_id: &str,
        answer: serde_json::Value,
    ) {
        if self.status != RoomStatus::InProgress {
            self.send_error(user_id, "INVALID_STATE", "No active mission", command_id);
            return;
        }

        let Some(player) = self.players.iter().find(|p| p.user_id == user_id).cloned() else {
            return;
        };

        enum SubmitOutcome {
            Error(&'static str, String),
            Accepted {
                puz_title: String,
                puz_view: crate::models::PuzzlePublicView,
                resources: crate::models::ShipResources,
                score: i32,
                wave: u32,
                objectives: Vec<String>,
                all_solved: bool,
            },
            Rejected {
                puz_view: crate::models::PuzzlePublicView,
                reason: String,
                resources: crate::models::ShipResources,
                score: i32,
                wave: u32,
                objectives: Vec<String>,
                hull_collapsed: bool,
            },
        }

        let outcome = {
            let Some(mission) = &mut self.mission else {
                return;
            };
            let Some(puzzle) = mission.puzzles.iter_mut().find(|p| p.id == puzzle_id) else {
                self.send_error(user_id, "NOT_FOUND", "Puzzle not found", command_id);
                return;
            };

            if puzzle.status == PuzzleStatus::Solved {
                SubmitOutcome::Error("ALREADY_SOLVED", "Puzzle is already solved".to_string())
            } else if player.position.ship_room != puzzle.ship_room {
                SubmitOutcome::Error(
                    "WRONG_ROOM",
                    format!(
                        "Move to {} to operate this console",
                        puzzle.ship_room.display_name()
                    ),
                )
            } else {
                match puzzle.validate_answer(&answer) {
                    Ok(()) => {
                        puzzle.status = PuzzleStatus::Solved;
                        puzzle.solved_by = Some(user_id);
                        let puz_title = puzzle.title.clone();
                        let puz_view = puzzle.to_public_view();

                        let role_bonus = match player.role {
                            Some(r) if puz_view.allowed_roles.contains(&r) => 50,
                            _ => 0,
                        };
                        mission.score += 250 * (mission.difficulty as i32) + role_bonus;
                        mission.resources.signal_strength =
                            (mission.resources.signal_strength + 20).min(100);
                        mission.resources.oxygen = (mission.resources.oxygen + 5).min(100);
                        mission.resources.power = (mission.resources.power + 6).min(100);

                        let all_solved = mission
                            .puzzles
                            .iter()
                            .all(|p| p.status == PuzzleStatus::Solved);

                        SubmitOutcome::Accepted {
                            puz_title,
                            puz_view,
                            resources: mission.resources.clone(),
                            score: mission.score,
                            wave: mission.wave,
                            objectives: mission.objectives.clone(),
                            all_solved,
                        }
                    }
                    Err(reason) => {
                        puzzle.attempts += 1;
                        let max_att = puzzle.max_attempts;
                        let attempts = puzzle.attempts;
                        let puz_view = puzzle.to_public_view();

                        mission.resources.power = (mission.resources.power - 4).max(0);
                        if attempts >= max_att {
                            mission.resources.hull_integrity =
                                (mission.resources.hull_integrity - 10).max(0);
                        }

                        SubmitOutcome::Rejected {
                            puz_view,
                            reason,
                            resources: mission.resources.clone(),
                            score: mission.score,
                            wave: mission.wave,
                            objectives: mission.objectives.clone(),
                            hull_collapsed: mission.resources.hull_integrity <= 0,
                        }
                    }
                }
            }
        };

        match outcome {
            SubmitOutcome::Error(code, msg) => {
                self.send_error(user_id, code, msg, command_id);
            }
            SubmitOutcome::Accepted {
                puz_title,
                puz_view,
                resources,
                score,
                wave,
                objectives,
                all_solved,
            } => {
                *self.puzzles_solved_by_user.entry(user_id).or_insert(0) += 1;
                self.broadcast(ServerEvent::PuzzleUpdated {
                    room_code: self.room_code.clone(),
                    puzzle: puz_view,
                    feedback: Some(format!("{} stabilized by {}!", puz_title, player.username)),
                    accepted: Some(true),
                });
                self.broadcast(ServerEvent::MissionUpdated {
                    room_code: self.room_code.clone(),
                    resources,
                    score,
                    wave,
                    objectives,
                    players: None,
                });
                if all_solved {
                    self.handle_all_puzzles_solved();
                }
            }
            SubmitOutcome::Rejected {
                puz_view,
                reason,
                resources,
                score,
                wave,
                objectives,
                hull_collapsed,
            } => {
                self.broadcast(ServerEvent::PuzzleUpdated {
                    room_code: self.room_code.clone(),
                    puzzle: puz_view,
                    feedback: Some(reason),
                    accepted: Some(false),
                });
                self.broadcast(ServerEvent::MissionUpdated {
                    room_code: self.room_code.clone(),
                    resources,
                    score,
                    wave,
                    objectives,
                    players: None,
                });
                if hull_collapsed {
                    self.finish_defeat("Hull integrity collapsed after repeated overload faults");
                }
            }
        }
    }

    fn handle_request_hint(
        &mut self,
        user_id: Uuid,
        command_id: Option<String>,
        puzzle_id: Option<String>,
    ) {
        if self.status != RoomStatus::InProgress {
            return;
        }

        let extracted = {
            let Some(mission) = &mut self.mission else {
                return;
            };
            if mission.hints_remaining == 0 {
                Err((
                    "NO_HINTS",
                    "No AI tactical hints remaining for this mission",
                ))
            } else {
                let target_puzzle = match puzzle_id {
                    Some(pid) => mission.puzzles.iter().find(|p| p.id == pid),
                    None => mission
                        .puzzles
                        .iter()
                        .find(|p| p.status == PuzzleStatus::Active),
                };
                if let Some(puz) = target_puzzle {
                    let puzzle_title = puz.title.clone();
                    let puzzle_desc = puz.description.clone();
                    let clue_summary = puz
                        .clues
                        .iter()
                        .map(|c| format!("{:?} holds intel '{}'", c.target_role, c.title))
                        .collect::<Vec<_>>()
                        .join("; ");
                    mission.hints_remaining -= 1;
                    mission.score = (mission.score - 40).max(0);
                    Ok((
                        puzzle_title,
                        puzzle_desc,
                        clue_summary,
                        mission.resources.clone(),
                        mission.score,
                        mission.wave,
                        mission.objectives.clone(),
                    ))
                } else {
                    Err(("NOT_FOUND", "No active puzzle found"))
                }
            }
        };

        let (puzzle_title, puzzle_desc, clue_summary, resources, score, wave, objectives) =
            match extracted {
                Ok(v) => v,
                Err((code, msg)) => {
                    self.send_error(user_id, code, msg, command_id);
                    return;
                }
            };

        self.broadcast(ServerEvent::MissionUpdated {
            room_code: self.room_code.clone(),
            resources,
            score,
            wave,
            objectives,
            players: None,
        });

        let ai = Arc::clone(&self.ai);
        let tx = self.self_tx.clone();
        tokio::spawn(async move {
            let hint = ai
                .generate_contextual_hint(&puzzle_title, &puzzle_desc, &clue_summary)
                .await;
            let _ = tx
                .send(RoomActorCommand::DeliverAiHint { puzzle_title, hint })
                .await;
        });
    }

    fn on_tick(&mut self) {
        let (time_rem, oxygen, power, hull, dyn_event) = {
            let Some(mission) = &mut self.mission else {
                return;
            };

            if mission.time_remaining_secs > 0 {
                mission.time_remaining_secs -= 1;
            }

            if mission.time_remaining_secs % 5 == 0 {
                let unsolved_count = mission
                    .puzzles
                    .iter()
                    .filter(|p| p.status != PuzzleStatus::Solved)
                    .count() as i32;
                let oxy_drain = if unsolved_count >= 3 { 2 } else { 1 };
                mission.resources.oxygen = (mission.resources.oxygen - oxy_drain).max(0);
                mission.resources.power = (mission.resources.power - 1).max(0);

                if mission.resources.power <= 15 {
                    mission.resources.hull_integrity =
                        (mission.resources.hull_integrity - 2).max(0);
                }
            }

            let dyn_event = if !mission.dynamic_event_triggered
                && mission.time_remaining_secs <= mission.total_duration_secs / 2
            {
                mission.dynamic_event_triggered = true;
                if let Some(door) = mission.doors.first_mut() {
                    door.is_damaged = true;
                }
                mission.resources.hull_integrity = (mission.resources.hull_integrity - 8).max(0);
                Some((
                    mission.dynamic_event_title.clone(),
                    mission.dynamic_event_message.clone(),
                ))
            } else {
                None
            };

            (
                mission.time_remaining_secs,
                mission.resources.oxygen,
                mission.resources.power,
                mission.resources.hull_integrity,
                dyn_event,
            )
        };

        if let Some((title, msg)) = dyn_event {
            self.broadcast(ServerEvent::MissionEvent {
                room_code: self.room_code.clone(),
                severity: EventSeverity::Critical,
                title,
                message: format!("{msg} Bulkhead door to Engineering damaged!"),
                ship_room: Some(ShipRoomId::Engineering),
            });
            self.broadcast(ServerEvent::RoomUpdated {
                room: self.snapshot(),
            });
        }

        self.broadcast(ServerEvent::GameTimer {
            room_code: self.room_code.clone(),
            time_remaining_secs: time_rem,
            oxygen,
            power,
        });

        if time_rem == 0 {
            self.finish_defeat("Mission timer expired before emergency signal restoration");
        } else if oxygen <= 0 {
            self.finish_defeat("Crew oxygen reserves depleted");
        } else if hull <= 0 {
            self.finish_defeat("Critical hull failure — USCSS Aetheris lost");
        }
    }

    fn handle_all_puzzles_solved(&mut self) {
        enum VictoryAction {
            NextWave {
                prev_wave: u32,
                next_wave: u32,
                next_diff: u8,
            },
            Victory {
                mission_id: Uuid,
                mode: GameModeAlias,
                final_score: i32,
                completion_secs: u64,
                remaining_secs: u64,
                hull: i32,
                wave: u32,
                daily_id: Option<Uuid>,
            },
        }

        let action = {
            let Some(mission) = &mut self.mission else {
                return;
            };
            if mission.mode == GameModeAlias::Survival {
                let prev_wave = mission.wave;
                let next_wave = mission.wave + 1;
                let next_diff = ((mission.difficulty as u32 + 1).min(5)) as u8;
                mission.score += 500 + (mission.time_remaining_secs as i32) * 3;
                VictoryAction::NextWave {
                    prev_wave,
                    next_wave,
                    next_diff,
                }
            } else {
                let time_bonus = (mission.time_remaining_secs as i32) * 5;
                let hull_bonus = mission.resources.hull_integrity * 3;
                mission.score += time_bonus + hull_bonus;
                VictoryAction::Victory {
                    mission_id: mission.mission_id,
                    mode: mission.mode,
                    final_score: mission.score,
                    completion_secs: mission
                        .total_duration_secs
                        .saturating_sub(mission.time_remaining_secs),
                    remaining_secs: mission.time_remaining_secs,
                    hull: mission.resources.hull_integrity,
                    wave: mission.wave,
                    daily_id: mission.daily_challenge_id,
                }
            }
        };

        match action {
            VictoryAction::NextWave {
                prev_wave,
                next_wave,
                next_diff,
            } => {
                self.broadcast(ServerEvent::MissionEvent {
                    room_code: self.room_code.clone(),
                    severity: EventSeverity::Info,
                    title: format!("Wave {prev_wave} Cleared!"),
                    message: format!("Preparing Wave {next_wave} anomalies..."),
                    ship_room: None,
                });
                self.trigger_mission_generation(GameModeAlias::Survival, next_diff, next_wave);
            }
            VictoryAction::Victory {
                mission_id,
                mode,
                final_score,
                completion_secs,
                remaining_secs,
                hull,
                wave,
                daily_id,
            } => {
                self.status = RoomStatus::Completed;

                let outcomes: Vec<PlayerMissionOutcome> = self
                    .players
                    .iter()
                    .map(|p| PlayerMissionOutcome {
                        user_id: p.user_id,
                        role: p
                            .role
                            .map_or_else(|| "crew".to_string(), |r| r.as_str().to_string()),
                        puzzles_solved: *self.puzzles_solved_by_user.get(&p.user_id).unwrap_or(&0),
                    })
                    .collect();

                let db = self.db.clone();
                let room_id = self.room_id;
                let conns: Vec<mpsc::Sender<ServerEventEnvelope>> =
                    self.connections.values().map(|c| c.sink.clone()).collect();
                let room_code = self.room_code.clone();

                tokio::spawn(async move {
                    let unlocked = database::persist_mission_completion(
                        &db,
                        mission_id,
                        room_id,
                        mode,
                        true,
                        final_score,
                        completion_secs as i32,
                        wave as i32,
                        hull,
                        remaining_secs,
                        daily_id,
                        &outcomes,
                    )
                    .await
                    .unwrap_or_default();

                    let env = ServerEventEnvelope::new(ServerEvent::GameVictory {
                        room_code,
                        mission_id,
                        mode,
                        score: final_score,
                        completion_time_secs: completion_secs,
                        wave_reached: wave,
                        summary: format!(
                            "Signal restored in {completion_secs}s with {hull}% hull integrity!"
                        ),
                        unlocked_achievements: unlocked,
                    });
                    for sink in conns {
                        let _ = sink.try_send(env.clone());
                    }
                });

                self.broadcast(ServerEvent::RoomUpdated {
                    room: self.snapshot(),
                });
            }
        }
    }

    fn finish_defeat(&mut self, reason: &str) {
        let Some(mission) = &self.mission else {
            return;
        };
        let mission_id = mission.mission_id;
        let mode = mission.mode;
        let final_score = mission.score;
        let elapsed_secs = mission
            .total_duration_secs
            .saturating_sub(mission.time_remaining_secs);
        let remaining_secs = mission.time_remaining_secs;
        let hull = mission.resources.hull_integrity;
        let wave = mission.wave;
        let daily_id = mission.daily_challenge_id;

        self.status = RoomStatus::Failed;

        let outcomes: Vec<PlayerMissionOutcome> = self
            .players
            .iter()
            .map(|p| PlayerMissionOutcome {
                user_id: p.user_id,
                role: p
                    .role
                    .map_or_else(|| "crew".to_string(), |r| r.as_str().to_string()),
                puzzles_solved: *self.puzzles_solved_by_user.get(&p.user_id).unwrap_or(&0),
            })
            .collect();

        let db = self.db.clone();
        let room_id = self.room_id;
        let conns: Vec<mpsc::Sender<ServerEventEnvelope>> =
            self.connections.values().map(|c| c.sink.clone()).collect();
        let room_code = self.room_code.clone();
        let reason_owned = reason.to_string();
        tokio::spawn(async move {
            let _ = database::persist_mission_completion(
                &db,
                mission_id,
                room_id,
                mode,
                false,
                final_score,
                elapsed_secs as i32,
                wave as i32,
                hull,
                remaining_secs,
                daily_id,
                &outcomes,
            )
            .await;

            let env = ServerEventEnvelope::new(ServerEvent::GameDefeat {
                room_code,
                mission_id,
                mode,
                reason: reason_owned,
                score: final_score,
                wave_reached: wave,
            });
            for sink in conns {
                let _ = sink.try_send(env.clone());
            }
        });

        self.broadcast(ServerEvent::RoomUpdated {
            room: self.snapshot(),
        });
    }
}
