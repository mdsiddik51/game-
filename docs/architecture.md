# SIGNAL LOST — System Architecture (Zero-Cost Stack)

## 1. High-Level Topology

```
Next.js App Router (TypeScript + Tailwind + Phaser 3 + Web Audio Synth)
   │  REST (HTTPS/JSON + JWT) & Native WebSocket (/ws)
   ▼
Axum Rust Server (Single Authoritative Instance)
   ├── HTTP API Layer (Auth, Rooms, Profile, Leaderboards, Daily)
   ├── Per-Room Tokio Actors (mpsc bounded channel = 256, 1 Hz authoritative timer)
   ├── Deterministic Puzzle Engine (7 templates + cross-role clues)
   ├── Local AI & Fallback Layer
   │     ├── OllamaService (/api/chat, structured JSON Schema, timeout + retries)
   │     └── Procedural Generator (seeded RNG scenarios, events, dialogue, hints)
   └── SQLx PostgreSQL Pool (SSL-enabled Neon PostgreSQL, 12 tables)
```

## 2. Concurrency & Lock Discipline
- `RoomRegistry` stores lightweight `RoomHandle` (`mpsc::Sender<RoomActorCommand>`) in a short-lived `RwLock<HashMap<String, RoomHandle>>`.
- No lock is ever held across Neon database queries or local Ollama inference requests.
- Each room actor owns its mutable state privately inside its Tokio task and processes incoming player commands sequentially.
- Slow WebSocket clients are isolated with bounded per-connection `mpsc::Sender` (`128`) and non-blocking `try_send`.
- When Ollama is unavailable or times out, missions and hints seamlessly fall back to the deterministic procedural generator (`ai_source: "procedural"`), and the UI clearly displays that local AI is unavailable while keeping all gameplay mechanics 100% playable.
