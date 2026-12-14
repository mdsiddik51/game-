import type {
  GameMode,
  MissionPublicView,
  PlayerPosition,
  PlayerRole,
  PrivateClue,
  PuzzlePublicView,
  RoleBriefing,
  RoomPlayerView,
  RoomStateSnapshot,
  ShipResources,
  ShipRoomId,
} from '../types/index';

export interface ProtocolEnvelopeMetadata {
  version: number;
  event_id: string;
  command_id?: string;
  timestamp: string;
}

// -----------------------------------------------------------------------------
// Client -> Server Commands
// -----------------------------------------------------------------------------

export type ClientCommand =
  | (ProtocolEnvelopeMetadata & {
      type: 'room.join';
      payload: { room_code: string };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'room.leave';
      payload: { room_code: string };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'player.ready';
      payload: { room_code: string; ready: boolean };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'mission.start';
      payload: { room_code: string; mode?: GameMode; difficulty?: number };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'player.move';
      payload: { room_code: string; position: PlayerPosition };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'puzzle.interact';
      payload: {
        room_code: string;
        puzzle_id: string;
        action: 'inspect' | 'sync_hold' | 'sync_release' | 'repair_door';
        door_id?: string;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'puzzle.submit';
      payload: {
        room_code: string;
        puzzle_id: string;
        answer: unknown;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'chat.send';
      payload: {
        room_code: string;
        message: string;
        channel?: 'crew' | 'emergency';
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'game.request_hint';
      payload: {
        room_code: string;
        puzzle_id?: string;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'system.ping';
      payload: { client_time_ms: number };
    });

// -----------------------------------------------------------------------------
// Server -> Client Events
// -----------------------------------------------------------------------------

export type ServerEvent =
  | (ProtocolEnvelopeMetadata & {
      type: 'room.updated';
      payload: { room: RoomStateSnapshot };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'player.joined';
      payload: { room_code: string; player: RoomPlayerView };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'player.left';
      payload: { room_code: string; user_id: string; username: string; reason: string };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'player.role_assigned';
      payload: {
        room_code: string;
        role: PlayerRole;
        briefing: RoleBriefing;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'mission.started';
      payload: { room_code: string; mission: MissionPublicView };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'mission.updated';
      payload: {
        room_code: string;
        resources: ShipResources;
        score: number;
        wave: number;
        objectives: string[];
        players?: RoomPlayerView[];
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'mission.event';
      payload: {
        room_code: string;
        severity: 'info' | 'warning' | 'critical';
        title: string;
        message: string;
        ship_room?: ShipRoomId;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'puzzle.updated';
      payload: {
        room_code: string;
        puzzle: PuzzlePublicView;
        feedback?: string;
        accepted?: boolean;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'player.private_clue';
      payload: {
        room_code: string;
        clues: PrivateClue[];
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'game.timer';
      payload: {
        room_code: string;
        time_remaining_secs: number;
        oxygen: number;
        power: number;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'game.victory';
      payload: {
        room_code: string;
        mission_id: string;
        mode: GameMode;
        score: number;
        completion_time_secs: number;
        wave_reached: number;
        summary: string;
        unlocked_achievements: string[];
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'game.defeat';
      payload: {
        room_code: string;
        mission_id: string;
        mode: GameMode;
        reason: string;
        score: number;
        wave_reached: number;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'chat.message';
      payload: {
        room_code: string;
        user_id: string;
        username: string;
        role: PlayerRole | null;
        message: string;
        channel: 'crew' | 'emergency';
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'connection.error';
      payload: {
        code: string;
        message: string;
        command_id?: string;
      };
    })
  | (ProtocolEnvelopeMetadata & {
      type: 'system.pong';
      payload: {
        client_time_ms: number;
        server_time_ms: number;
      };
    });
