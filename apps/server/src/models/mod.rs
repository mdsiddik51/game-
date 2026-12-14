use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PROTOCOL_VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameMode {
    Cooperative,
    Survival,
    Daily,
}

impl GameMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Cooperative => "cooperative",
            Self::Survival => "survival",
            Self::Daily => "daily",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "survival" => Self::Survival,
            "daily" => Self::Daily,
            _ => Self::Cooperative,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomStatus {
    Waiting,
    InProgress,
    Completed,
    Failed,
    Expired,
}

impl RoomStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Expired => "expired",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerRole {
    Captain,
    Engineer,
    Scientist,
    Medic,
    CommsSpecialist,
}

impl PlayerRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Captain => "captain",
            Self::Engineer => "engineer",
            Self::Scientist => "scientist",
            Self::Medic => "medic",
            Self::CommsSpecialist => "comms_specialist",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "captain" => Some(Self::Captain),
            "engineer" => Some(Self::Engineer),
            "scientist" => Some(Self::Scientist),
            "medic" => Some(Self::Medic),
            "comms_specialist" => Some(Self::CommsSpecialist),
            _ => None,
        }
    }

    /// Assigns roles deterministically for 3..=5 players.
    /// 3-player games always receive Captain, Engineer, Scientist.
    pub fn assign_for_count(count: usize) -> Vec<Self> {
        let base = [
            Self::Captain,
            Self::Engineer,
            Self::Scientist,
            Self::Medic,
            Self::CommsSpecialist,
        ];
        base.into_iter().take(count.min(5)).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShipRoomId {
    CommandCenter,
    Engineering,
    OxygenControl,
    Laboratory,
    MedicalBay,
    Communications,
}

impl ShipRoomId {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::CommandCenter => "Command Center",
            Self::Engineering => "Engineering Room",
            Self::OxygenControl => "Oxygen Control Room",
            Self::Laboratory => "Laboratory",
            Self::MedicalBay => "Medical Bay",
            Self::Communications => "Communications Room",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PuzzleKind {
    ElectricalCircuit,
    PasswordDecoding,
    OxygenDistribution,
    SignalFrequency,
    EmergencyPower,
    ScientificPattern,
    PanelSync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PuzzleStatus {
    Locked,
    Active,
    Solved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerPosition {
    pub ship_room: ShipRoomId,
    pub x: f32,
    pub y: f32,
}

impl Default for PlayerPosition {
    fn default() -> Self {
        Self {
            ship_room: ShipRoomId::CommandCenter,
            x: 180.0,
            y: 160.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomPlayerView {
    pub user_id: Uuid,
    pub username: String,
    pub is_guest: bool,
    pub is_host: bool,
    pub is_ready: bool,
    pub connected: bool,
    pub role: Option<PlayerRole>,
    pub position: PlayerPosition,
    pub health: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipResources {
    pub oxygen: i32,
    pub power: i32,
    pub hull_integrity: i32,
    pub signal_strength: i32,
}

impl ShipResources {
    pub fn default_for_difficulty(difficulty: u8) -> Self {
        let penalty = (difficulty.saturating_sub(1) as i32) * 5;
        Self {
            oxygen: (95 - penalty).max(55),
            power: (90 - penalty).max(50),
            hull_integrity: (100 - penalty).max(60),
            signal_strength: 20,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoorState {
    pub id: String,
    pub from_room: ShipRoomId,
    pub to_room: ShipRoomId,
    pub is_locked: bool,
    pub is_damaged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PuzzlePublicView {
    pub id: String,
    pub kind: PuzzleKind,
    pub title: String,
    pub description: String,
    pub ship_room: ShipRoomId,
    pub allowed_roles: Vec<PlayerRole>,
    pub requires_sync: bool,
    pub status: PuzzleStatus,
    pub attempts: u32,
    pub max_attempts: u32,
    pub public_config: serde_json::Value,
    pub synced_players: Vec<Uuid>,
    pub solved_by: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateClue {
    pub id: String,
    pub puzzle_id: String,
    pub target_role: PlayerRole,
    pub title: String,
    pub content: String,
    pub hint_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleBriefing {
    pub role: PlayerRole,
    pub title: String,
    pub capabilities: Vec<String>,
    pub special_intel: String,
    pub map_overview: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NarrativeSource {
    Ollama,
    Procedural,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionPublicView {
    pub mission_id: Uuid,
    pub title: String,
    pub story: String,
    pub npc_dialogue: String,
    pub mode: GameMode,
    pub difficulty: u8,
    pub wave: u32,
    pub ai_source: NarrativeSource,
    pub ai_model: Option<String>,
    pub objectives: Vec<String>,
    pub time_remaining_secs: u64,
    pub total_duration_secs: u64,
    pub resources: ShipResources,
    pub doors: Vec<DoorState>,
    pub puzzles: Vec<PuzzlePublicView>,
    pub hints_remaining: u32,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomStateSnapshot {
    pub room_code: String,
    pub room_name: String,
    pub mode: GameMode,
    pub status: RoomStatus,
    pub host_user_id: Uuid,
    pub min_players: usize,
    pub max_players: usize,
    pub players: Vec<RoomPlayerView>,
    pub mission: Option<MissionPublicView>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUserDto {
    pub id: Uuid,
    pub username: String,
    pub email: Option<String>,
    pub is_guest: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponseDto {
    pub token: String,
    pub user: AuthUserDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerStatsSummary {
    pub games_played: i32,
    pub games_won: i32,
    pub puzzles_solved: i32,
    pub best_score: i32,
    pub fastest_win_secs: Option<i32>,
    pub highest_survival_wave: i32,
    pub xp: i32,
    pub rank_title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementView {
    pub code: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub unlocked: bool,
    pub unlocked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaderboardEntryView {
    pub rank: i64,
    pub user_id: Uuid,
    pub username: String,
    pub mode: GameMode,
    pub score: i32,
    pub completion_time_secs: i32,
    pub wave_reached: i32,
    pub achieved_at: DateTime<Utc>,
}

// =============================================================================
// Typed WebSocket Protocol (Client -> Server & Server -> Client)
// =============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct ClientCommandEnvelope {
    pub version: u8,
    pub event_id: String,
    #[serde(default)]
    pub command_id: Option<String>,
    pub timestamp: String,
    #[serde(flatten)]
    pub command: ClientCommand,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ClientCommand {
    #[serde(rename = "room.join")]
    RoomJoin { room_code: String },

    #[serde(rename = "room.leave")]
    RoomLeave { room_code: String },

    #[serde(rename = "player.ready")]
    PlayerReady { room_code: String, ready: bool },

    #[serde(rename = "mission.start")]
    MissionStart {
        room_code: String,
        #[serde(default)]
        mode: Option<GameMode>,
        #[serde(default)]
        difficulty: Option<u8>,
    },

    #[serde(rename = "player.move")]
    PlayerMove {
        room_code: String,
        position: PlayerPosition,
    },

    #[serde(rename = "puzzle.interact")]
    PuzzleInteract {
        room_code: String,
        puzzle_id: String,
        action: PuzzleInteractAction,
        #[serde(default)]
        door_id: Option<String>,
    },

    #[serde(rename = "puzzle.submit")]
    PuzzleSubmit {
        room_code: String,
        puzzle_id: String,
        answer: serde_json::Value,
    },

    #[serde(rename = "chat.send")]
    ChatSend {
        room_code: String,
        message: String,
        #[serde(default)]
        channel: Option<ChatChannel>,
    },

    #[serde(rename = "game.request_hint")]
    GameRequestHint {
        room_code: String,
        #[serde(default)]
        puzzle_id: Option<String>,
    },

    #[serde(rename = "system.ping")]
    SystemPing { client_time_ms: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PuzzleInteractAction {
    Inspect,
    SyncHold,
    SyncRelease,
    RepairDoor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatChannel {
    Crew,
    Emergency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerEventEnvelope {
    pub version: u8,
    pub event_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command_id: Option<String>,
    pub timestamp: DateTime<Utc>,
    #[serde(flatten)]
    pub event: ServerEvent,
}

impl ServerEventEnvelope {
    pub fn new(event: ServerEvent) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            event_id: Uuid::new_v4().to_string(),
            command_id: None,
            timestamp: Utc::now(),
            event,
        }
    }

    pub fn with_command_id(mut self, command_id: Option<String>) -> Self {
        self.command_id = command_id;
        self
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "payload")]
pub enum ServerEvent {
    #[serde(rename = "room.updated")]
    RoomUpdated { room: RoomStateSnapshot },

    #[serde(rename = "player.joined")]
    PlayerJoined {
        room_code: String,
        player: RoomPlayerView,
    },

    #[serde(rename = "player.left")]
    PlayerLeft {
        room_code: String,
        user_id: Uuid,
        username: String,
        reason: String,
    },

    #[serde(rename = "player.role_assigned")]
    PlayerRoleAssigned {
        room_code: String,
        role: PlayerRole,
        briefing: RoleBriefing,
    },

    #[serde(rename = "mission.started")]
    MissionStarted {
        room_code: String,
        mission: MissionPublicView,
    },

    #[serde(rename = "mission.updated")]
    MissionUpdated {
        room_code: String,
        resources: ShipResources,
        score: i32,
        wave: u32,
        objectives: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        players: Option<Vec<RoomPlayerView>>,
    },

    #[serde(rename = "mission.event")]
    MissionEvent {
        room_code: String,
        severity: EventSeverity,
        title: String,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        ship_room: Option<ShipRoomId>,
    },

    #[serde(rename = "puzzle.updated")]
    PuzzleUpdated {
        room_code: String,
        puzzle: PuzzlePublicView,
        #[serde(skip_serializing_if = "Option::is_none")]
        feedback: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        accepted: Option<bool>,
    },

    #[serde(rename = "player.private_clue")]
    PlayerPrivateClue {
        room_code: String,
        clues: Vec<PrivateClue>,
    },

    #[serde(rename = "game.timer")]
    GameTimer {
        room_code: String,
        time_remaining_secs: u64,
        oxygen: i32,
        power: i32,
    },

    #[serde(rename = "game.victory")]
    GameVictory {
        room_code: String,
        mission_id: Uuid,
        mode: GameMode,
        score: i32,
        completion_time_secs: u64,
        wave_reached: u32,
        summary: String,
        unlocked_achievements: Vec<String>,
    },

    #[serde(rename = "game.defeat")]
    GameDefeat {
        room_code: String,
        mission_id: Uuid,
        mode: GameMode,
        reason: String,
        score: i32,
        wave_reached: u32,
    },

    #[serde(rename = "chat.message")]
    ChatMessage {
        room_code: String,
        user_id: Uuid,
        username: String,
        role: Option<PlayerRole>,
        message: String,
        channel: ChatChannel,
    },

    #[serde(rename = "connection.error")]
    ConnectionError {
        code: String,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        command_id: Option<String>,
    },

    #[serde(rename = "system.pong")]
    SystemPong {
        client_time_ms: i64,
        server_time_ms: i64,
    },
}
