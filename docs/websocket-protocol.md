# SIGNAL LOST — WebSocket Event Protocol (v1)

Transport: Native WebSocket via Axum (`GET /ws?token=<JWT>&room_code=<6-CHAR-CODE>`).

Every envelope carries:
```json
{
  "version": 1,
  "event_id": "uuid-v4",
  "command_id": "uuid-v4 (optional, used for idempotency)",
  "timestamp": "2026-12-14T14:00:00Z",
  "type": "<event.name>",
  "payload": {}
}
```

## Client -> Server Commands

| `type` | `payload` | Notes |
| --- | --- | --- |
| `room.join` | `{ room_code }` | Requests fresh room snapshot |
| `room.leave` | `{ room_code }` | Exits room and triggers host migration if host |
| `player.ready` | `{ room_code, ready }` | Updates ready status in staging |
| `mission.start` | `{ room_code, mode?, difficulty? }` | Host-only; requires 3–5 players and crew ready |
| `player.move` | `{ room_code, position: { ship_room, x, y } }` | Server validates coordinates & door state |
| `puzzle.interact` | `{ room_code, puzzle_id, action, door_id? }` | `inspect \| sync_hold \| sync_release \| repair_door` |
| `puzzle.submit` | `{ room_code, puzzle_id, answer }` | Server validates room & deterministic solution |
| `chat.send` | `{ room_code, message, channel? }` | `crew \| emergency` |
| `game.request_hint` | `{ room_code, puzzle_id? }` | Triggers async Gemini AI hint without blocking room |
| `system.ping` | `{ client_time_ms }` | Latency & heartbeat probe |

## Server -> Client Events

| `type` | Recipient | Notes |
| --- | --- | --- |
| `room.updated` | Broadcast / Reconnect | Full `RoomStateSnapshot` (zero private clues/answers) |
| `player.joined` | Broadcast | New player entry |
| `player.left` | Broadcast | Player departure reason |
| `player.role_assigned` | **Single User Only** | Role & `RoleBriefing` |
| `player.private_clue` | **Single User Only** | Filtered strictly by `target_role == user.role` |
| `mission.started` | Broadcast | `MissionPublicView` |
| `mission.updated` | Broadcast | Resources, score, wave, objectives, positions |
| `mission.event` | Broadcast | Alerts, dynamic events, AI tactical hints |
| `puzzle.updated` | Broadcast / User | Updated puzzle status, sync count, feedback |
| `game.timer` | Broadcast | Authoritative 1 Hz countdown + O2/Power |
| `game.victory` | Broadcast | Final score, completion time, achievements |
| `game.defeat` | Broadcast | Authoritative failure reason & stats |
| `chat.message` | Broadcast | Crew chat message |
| `connection.error` | **Single User Only** | Validation/auth/duplicate-connection errors |
| `system.pong` | **Single User Only** | Heartbeat reply |
