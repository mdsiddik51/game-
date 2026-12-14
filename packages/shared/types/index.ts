export const PROTOCOL_VERSION = 1 as const;

export type GameMode = 'cooperative' | 'survival' | 'daily';

export type RoomStatus = 'waiting' | 'in_progress' | 'completed' | 'failed' | 'expired';

export type PlayerRole =
  | 'captain'
  | 'engineer'
  | 'scientist'
  | 'medic'
  | 'comms_specialist';

export type ShipRoomId =
  | 'command_center'
  | 'engineering'
  | 'oxygen_control'
  | 'laboratory'
  | 'medical_bay'
  | 'communications';

export type PuzzleKind =
  | 'electrical_circuit'
  | 'password_decoding'
  | 'oxygen_distribution'
  | 'signal_frequency'
  | 'emergency_power'
  | 'scientific_pattern'
  | 'panel_sync';

export type PuzzleStatus = 'locked' | 'active' | 'solved';

export interface PlayerPosition {
  ship_room: ShipRoomId;
  x: number;
  y: number;
}

export interface RoomPlayerView {
  user_id: string;
  username: string;
  is_guest: boolean;
  is_host: boolean;
  is_ready: boolean;
  connected: boolean;
  role: PlayerRole | null;
  position: PlayerPosition;
  health: number;
}

export interface ShipResources {
  oxygen: number; // 0..=100
  power: number; // 0..=100
  hull_integrity: number; // 0..=100
  signal_strength: number; // 0..=100
}

export interface DoorState {
  id: string;
  from_room: ShipRoomId;
  to_room: ShipRoomId;
  is_locked: boolean;
  is_damaged: boolean;
}

export interface PuzzlePublicView {
  id: string;
  kind: PuzzleKind;
  title: string;
  description: string;
  ship_room: ShipRoomId;
  allowed_roles: PlayerRole[];
  requires_sync: boolean;
  status: PuzzleStatus;
  attempts: number;
  max_attempts: number;
  /** Safe public prompt/config without the authoritative solution */
  public_config: Record<string, unknown>;
  /** For multi-player panel_sync, lists user_ids currently holding their node */
  synced_players: string[];
  solved_by: string | null;
}

export interface PrivateClue {
  id: string;
  puzzle_id: string;
  target_role: PlayerRole;
  title: string;
  content: string;
  hint_code: string;
}

export interface RoleBriefing {
  role: PlayerRole;
  title: string;
  capabilities: string[];
  special_intel: string;
  map_overview: string | null;
}

export type NarrativeSource = 'ollama' | 'procedural';

export interface MissionPublicView {
  mission_id: string;
  title: string;
  story: string;
  npc_dialogue: string;
  mode: GameMode;
  difficulty: number;
  wave: number;
  ai_source: NarrativeSource;
  ai_model?: string | null;
  objectives: string[];
  time_remaining_secs: number;
  total_duration_secs: number;
  resources: ShipResources;
  doors: DoorState[];
  puzzles: PuzzlePublicView[];
  hints_remaining: number;
  score: number;
}

export interface RoomStateSnapshot {
  room_code: string;
  room_name: string;
  mode: GameMode;
  status: RoomStatus;
  host_user_id: string;
  min_players: number;
  max_players: number;
  players: RoomPlayerView[];
  mission: MissionPublicView | null;
  created_at: string;
  expires_at: string;
}

export interface AuthUser {
  id: string;
  username: string;
  email: string | null;
  is_guest: boolean;
  created_at: string;
}

export interface AuthResponse {
  token: string;
  user: AuthUser;
}

export interface PlayerStatsSummary {
  games_played: number;
  games_won: number;
  puzzles_solved: number;
  best_score: number;
  fastest_win_secs: number | null;
  highest_survival_wave: number;
  xp: number;
  rank_title: string;
}

export interface AchievementView {
  code: string;
  name: string;
  description: string;
  icon: string;
  unlocked: boolean;
  unlocked_at: string | null;
}

export interface LeaderboardEntryView {
  rank: number;
  user_id: string;
  username: string;
  mode: GameMode;
  score: number;
  completion_time_secs: number;
  wave_reached: number;
  achieved_at: string;
}
