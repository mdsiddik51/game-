use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use signal_lost_server::{
    ai::OllamaService, build_router, config::AppConfig, database, rooms::RoomRegistry,
    state::AppState,
};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

#[tokio::test]
#[ignore = "Run explicitly with `cargo test --test load_test -- --ignored --nocapture`"]
async fn load_test_concurrent_rooms_and_players() {
    let _ = dotenvy::dotenv();
    let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required for load test");
    let pool = database::init_pool(&db_url, None, 15)
        .await
        .expect("PostgreSQL connection required for load test");

    // Measure single DB query latency
    let db_t0 = Instant::now();
    sqlx::query("SELECT 1").execute(&pool).await.unwrap();
    let db_ping_ms = db_t0.elapsed().as_millis();

    let config = Arc::new(AppConfig {
        server_host: "127.0.0.1".to_string(),
        server_port: 0,
        database_url: db_url,
        direct_database_url: None,
        db_max_connections: 15,
        jwt_secret: "load-test-secret-key-at-least-32-characters-long".to_string(),
        jwt_expiration_seconds: 3600,
        cors_allowed_origins: vec!["http://localhost:3000".to_string()],
        ollama_base_url: "http://127.0.0.1:19999".to_string(),
        ollama_model: "gemma4:e2b".to_string(),
        ollama_timeout_secs: 5,
        ollama_max_concurrent_requests: 2,
        room_expiration_secs: 600,
        default_mission_duration_secs: 300,
        max_active_rooms: 500,
    });

    let ai = Arc::new(OllamaService::new(
        config.ollama_base_url.clone(),
        config.ollama_model.clone(),
        5,
        2,
    ));
    let rooms = Arc::new(RoomRegistry::new());
    let state = AppState {
        config,
        db: pool,
        ai,
        rooms,
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let router = build_router(state);
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    let num_rooms = 15usize;
    let players_per_room = 4usize; // 60 concurrent WebSocket players across 15 rooms
    let client = reqwest::Client::new();
    let base = format!("http://{addr}");

    // Measure HTTP health check latency
    let http_t0 = Instant::now();
    let h_res = client.get(format!("{base}/health")).send().await.unwrap();
    assert!(h_res.status().is_success());
    let http_health_ms = http_t0.elapsed().as_millis();

    let t0 = Instant::now();
    let mut handles = Vec::new();
    for r in 0..num_rooms {
        let client = client.clone();
        let base = base.clone();
        handles.push(tokio::spawn(async move {
            let mut tokens = Vec::new();
            let suffix = format!("{r}_{}", &uuid::Uuid::new_v4().to_string()[..4]);
            for p in 0..players_per_room {
                let g: Value = client
                    .post(format!("{base}/api/auth/guest"))
                    .json(&json!({ "username": format!("lt_p{p}_{suffix}") }))
                    .send()
                    .await
                    .unwrap()
                    .json()
                    .await
                    .unwrap();
                tokens.push(g["token"].as_str().unwrap().to_string());
            }

            let room: Value = client
                .post(format!("{base}/api/rooms"))
                .bearer_auth(&tokens[0])
                .json(&json!({
                    "room_name": format!("LoadRoom-{r}"),
                    "mode": "cooperative",
                    "max_players": 4
                }))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            let code = room["room_code"].as_str().unwrap().to_string();

            for tok in &tokens[1..] {
                let res = client
                    .post(format!("{base}/api/rooms/join"))
                    .bearer_auth(tok)
                    .json(&json!({ "room_code": code }))
                    .send()
                    .await
                    .unwrap();
                assert!(res.status().is_success());
            }

            let ws_t0 = Instant::now();
            let mut sockets = Vec::new();
            for tok in &tokens {
                let (ws, _) =
                    connect_async(format!("ws://{addr}/ws?token={tok}&room_code={code}"))
                        .await
                        .unwrap();
                sockets.push(ws);
            }
            let ws_connect_ms = ws_t0.elapsed().as_millis();

            for ws in &mut sockets[1..] {
                let ready = json!({
                    "version": 1,
                    "event_id": uuid::Uuid::new_v4().to_string(),
                    "command_id": uuid::Uuid::new_v4().to_string(),
                    "timestamp": chrono::Utc::now().to_rfc3339(),
                    "type": "player.ready",
                    "payload": { "room_code": code, "ready": true }
                });
                ws.send(Message::Text(ready.to_string().into()))
                    .await
                    .unwrap();
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
            let start = json!({
                "version": 1,
                "event_id": uuid::Uuid::new_v4().to_string(),
                "command_id": uuid::Uuid::new_v4().to_string(),
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "type": "mission.start",
                "payload": { "room_code": code, "mode": "cooperative", "difficulty": 1 }
            });
            sockets[0]
                .send(Message::Text(start.to_string().into()))
                .await
                .unwrap();

            for step in 0..10 {
                for ws in &mut sockets {
                    let mv = json!({
                        "version": 1,
                        "event_id": uuid::Uuid::new_v4().to_string(),
                        "command_id": uuid::Uuid::new_v4().to_string(),
                        "timestamp": chrono::Utc::now().to_rfc3339(),
                        "type": "player.move",
                        "payload": {
                            "room_code": code,
                            "position": { "ship_room": "command_center", "x": 400.0 + (step as f32)*5.0, "y": 300.0 }
                        }
                    });
                    let _ = ws.send(Message::Text(mv.to_string().into())).await;
                }
            }

            let ping_t0 = Instant::now();
            let ping = json!({
                "version": 1,
                "event_id": uuid::Uuid::new_v4().to_string(),
                "command_id": uuid::Uuid::new_v4().to_string(),
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "type": "system.ping",
                "payload": { "client_time_ms": 12345 }
            });
            sockets[0]
                .send(Message::Text(ping.to_string().into()))
                .await
                .unwrap();

            let mut pong_ms = 0u128;
            while let Ok(Some(Ok(Message::Text(txt)))) =
                tokio::time::timeout(Duration::from_secs(2), sockets[0].next()).await
            {
                let v: Value = serde_json::from_str(&txt).unwrap();
                if v["type"] == "system.pong" {
                    pong_ms = ping_t0.elapsed().as_millis();
                    break;
                }
            }
            (ws_connect_ms, pong_ms)
        }));
    }

    let mut ws_conns = Vec::new();
    let mut pings = Vec::new();
    for h in handles {
        let (wc, pg) = h.await.unwrap();
        ws_conns.push(wc);
        pings.push(pg);
    }
    let elapsed = t0.elapsed();
    let avg_ws = ws_conns.iter().sum::<u128>() / (ws_conns.len().max(1) as u128);
    let max_ping = pings.iter().max().copied().unwrap_or(0);
    let avg_ping = pings.iter().sum::<u128>() / (pings.len().max(1) as u128);
    println!(
        "LOAD TEST RESULT: rooms={num_rooms}, total_ws_players={}, total_elapsed_ms={}, db_ping_ms={db_ping_ms}, http_health_ms={http_health_ms}, avg_ws_handshake_4players_ms={avg_ws}, avg_ping_ms={avg_ping}, max_ping_ms={max_ping}",
        num_rooms * players_per_room,
        elapsed.as_millis()
    );
}
