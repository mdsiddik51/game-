# SIGNAL LOST — Zero-Cost Deployment Guide

## Policy
- **Budget:** \$0 (zero paid subscriptions, zero billing accounts, zero paid AI APIs).
- **Database:** Existing **Neon PostgreSQL** free tier (SSL required).
- **AI:** Local **Ollama** (`gemma4:e2b`) when available, with full **Procedural Mission Generator** fallback whenever Ollama is offline or unreachable in public deployments. Do **NOT** expose your home Ollama port (`11434`) to the public internet without an authenticated reverse proxy/tunnel.

## 1. Neon PostgreSQL Setup
1. Use your existing Neon database (`DATABASE_URL` pooled endpoint for app runtime, optional `DIRECT_DATABASE_URL` direct endpoint for migrations).
2. Always include `sslmode=require`.
3. The Rust backend runs safe `CREATE TABLE IF NOT EXISTS` migrations (`apps/server/migrations/0001_init.sql`) automatically on startup without dropping existing tables or data.

## 2. Frontend Hosting (Free Tier — Vercel Hobby or Cloudflare Pages)
1. Deploy `apps/web` to **Vercel Hobby (Free)** or **Cloudflare Pages (Free)**.
2. Set environment variables:
   - `NEXT_PUBLIC_API_URL=https://your-rust-backend-url`
   - `NEXT_PUBLIC_WS_URL=wss://your-rust-backend-url/ws`

## 3. Rust Backend Hosting & Persistent WebSocket Reality Check
> **Important Free-Tier Limitation:** Serverless functions (Vercel Functions, AWS Lambda, Cloudflare Workers free CPU limits) do **NOT** support stateful long-lived Rust Tokio room actors + native WebSockets cleanly. Real-time multiplayer requires a persistent container/VM process.

### Free / No-Card Options & Limitations
- **Self-Hosted Local / LAN / Free Tunnel (100% Free, Zero Sleep, Full Ollama Support):**
  - Run `signal-lost-server` (`cargo run --release`) + local Ollama (`ollama serve`) on your own machine or spare Linux box, connected to Neon PostgreSQL. Expose via a free **Cloudflare Tunnel** (`cloudflared tunnel`) if sharing with friends over HTTPS/WSS.
- **Render Free Web Service (Docker) / Koyeb Free / Fly.io Legacy:**
  - Container hosting platforms with free tiers often **spin down / sleep after 15 minutes of inactivity** (Render Free) or require a **credit card on file for verification** (Fly.io / Railway trial). A sleeping container drops active WebSocket rooms and adds 30–60s cold-start delays, so sleeping free containers are **not** reliable for continuous public multiplayer.
- **Docker Release Build (Ready for any persistent container host):**
  ```bash
  cd apps/server
  docker build -t signal-lost-server .
  docker run -p 8080:8080 \
    -e DATABASE_URL="your_neon_postgresql_connection_string" \
    -e JWT_SECRET="your-32-plus-char-random-secret" \
    -e CORS_ALLOWED_ORIGINS="http://localhost:3000" \
    signal-lost-server
  ```
  When deployed to a remote container without Ollama, leave `OLLAMA_BASE_URL` unset or unreachable — the server automatically activates the Procedural Mission Generator with zero errors.
