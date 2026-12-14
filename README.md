# SIGNAL LOST

> **Your crew. Your mission. Your survival.**

SIGNAL LOST is a zero-budget, real-time cooperative sci-fi multiplayer browser game built with **Rust (Axum + Tokio + SQLx)**, **Neon PostgreSQL**, **Local Ollama AI (`gemma4:e2b`) + Procedural Mission Generator fallback**, and **Next.js App Router + TypeScript + Tailwind CSS + Phaser 3**.

## Zero-Cost Stack
- **Backend:** Rust (`axum`, `tokio`, `sqlx`, `reqwest`, `argon2`, `jsonwebtoken`, native WebSockets)
- **Database:** Existing **Neon PostgreSQL** (SSL-enabled)
- **Local AI:** **Ollama** (`http://localhost:11434/api/chat`, default model `gemma4:e2b`) — zero cloud API keys, zero subscriptions
- **Fallback:** Deterministic seeded **Procedural Mission Generator** (100% playable even when Ollama is offline)
- **Frontend:** Next.js App Router, TypeScript, Tailwind CSS, Phaser 3, Lucide React, Web Audio API sound synth

## Installing Local Ollama & `gemma4:e2b`
1. Install Ollama from [https://ollama.com/](https://ollama.com/) (free, open-source).
2. Pull the lightweight `gemma4:e2b` model (~3.5 GB; compatible with 8–16 GB RAM using `num_ctx: 2048`):
   ```bash
   ollama pull gemma4:e2b
   ```
3. Ensure Ollama is serving on `http://localhost:11434` (starts automatically on Windows, or run `ollama serve`).

## Local Setup & Run
1. Copy `.env.example` to `apps/server/.env` and set your **Neon `DATABASE_URL`** and a strong 32+ character `JWT_SECRET`.
2. Start the Rust server:
   ```bash
   cd apps/server
   cargo run --release
   ```
3. Start the Next.js frontend:
   ```bash
   npm install
   npm run dev:web
   ```
4. Open `http://localhost:3000`.

## Verification Commands
```bash
# Rust
cd apps/server
cargo check
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
cargo test --test load_test -- --ignored --nocapture

# Frontend
npm run typecheck:web
npm run lint:web
npm run build:web
npm run test:e2e
```
