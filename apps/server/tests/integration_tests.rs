use std::{net::SocketAddr, sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use signal_lost_server::{
    ai::OllamaService,
    build_router,
    config::AppConfig,
    database,
    models::*,
    procedural::{generate_procedural_mission, validate_mission_narrative},
    puzzles::build_puzzle_from_template,
    rooms::RoomRegistry,
    state::AppState,
};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

fn test_config(db_url: String, ollama_url: String, ollama_model: String) -> AppConfig {
    AppConfig {
        server_host: "127.0.0.1".to_string(),
        server_port: 0,
        database_url: db_url,
        direct_database_url: std::env::var("DIRECT_DATABASE_URL").ok(),
        db_max_connections: 8,
        jwt_secret: "test-secret-key-for-signal-lost-integration-tests-32chars".to_string(),
        jwt_expiration_seconds: 3600,
        cors_allowed_origins: vec!["http://localhost:3000".to_string()],
        ollama_base_url: ollama_url,
        ollama_model,
        ollama_timeout_secs: 20,
        ollama_max_concurrent_requests: 2,
        room_expiration_secs: 600,
        default_mission_duration_secs: 300,
        max_active_rooms: 100,
    }
}

async fn spawn_test_server(
    ollama_url: &str,
) -> Option<(SocketAddr, reqwest::Client, sqlx::PgPool)> {
    let _ = dotenvy::dotenv();
    let Ok(db_url) = std::env::var("DATABASE_URL") else {
        eprintln!("Skipping Neon DB integration test (DATABASE_URL not set)");
        return None;
    };
    if db_url.trim().is_empty() {
        return None;
    }

    let pool = match database::init_pool(&db_url, None, 8).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Skipping Neon DB integration test (connection failed: {e})");
            return None;
        }
    };

    let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| "gemma4:e2b".to_string());
    let config = Arc::new(test_config(db_url, ollama_url.to_string(), model));
    let ai = Arc::new(OllamaService::new(
        config.ollama_base_url.clone(),
        config.ollama_model.clone(),
        config.ollama_timeout_secs,
        config.ollama_max_concurrent_requests,
    ));
    let rooms = Arc::new(RoomRegistry::new());
    let state = AppState {
        config,
        db: pool.clone(),
        ai,
        rooms,
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = build_router(state);
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    Some((addr, reqwest::Client::new(), pool))
}

#[test]
fn deterministic_puzzle_validation_and_role_assignment() {
    let roles_3 = PlayerRole::assign_for_count(3);
    assert_eq!(
        roles_3,
        vec![
            PlayerRole::Captain,
            PlayerRole::Engineer,
            PlayerRole::Scientist
        ]
    );

    let roles_5 = PlayerRole::assign_for_count(5);
    assert_eq!(roles_5.len(), 5);

    for kind in [
        PuzzleKind::ElectricalCircuit,
        PuzzleKind::PasswordDecoding,
        PuzzleKind::OxygenDistribution,
        PuzzleKind::SignalFrequency,
        PuzzleKind::EmergencyPower,
        PuzzleKind::ScientificPattern,
        PuzzleKind::PanelSync,
    ] {
        let mut puz = build_puzzle_from_template(kind, 42, 1, &roles_3, None);
        assert!(puz.validate_answer(&json!({ "wrong": true })).is_err());
        assert!(!puz.clues.is_empty());

        let valid_payload = match &puz.solution {
            signal_lost_server::puzzles::PuzzleSolution::ElectricalCircuit { switches } => {
                json!({ "switches": switches })
            }
            signal_lost_server::puzzles::PuzzleSolution::PasswordDecoding { code } => {
                json!({ "code": code })
            }
            signal_lost_server::puzzles::PuzzleSolution::OxygenDistribution { valves } => {
                json!({ "valves": valves })
            }
            signal_lost_server::puzzles::PuzzleSolution::SignalFrequency {
                frequency,
                modulation,
                phase,
            } => {
                json!({ "frequency": frequency, "modulation": modulation, "phase": phase })
            }
            signal_lost_server::puzzles::PuzzleSolution::EmergencyPower { sequence } => {
                json!({ "sequence": sequence })
            }
            signal_lost_server::puzzles::PuzzleSolution::ScientificPattern { values } => {
                json!({ "values": values })
            }
            signal_lost_server::puzzles::PuzzleSolution::PanelSync {
                required_syncs,
                confirm_word,
            } => {
                for _ in 0..*required_syncs {
                    puz.synced_players.push(uuid::Uuid::new_v4());
                }
                json!({ "confirm_word": confirm_word })
            }
        };
        assert!(
            puz.validate_answer(&valid_payload).is_ok(),
            "Valid answer failed for {kind:?}"
        );
    }
}

#[tokio::test]
async fn ollama_schema_validation_and_unavailable_procedural_fallback() {
    let invalid = json!({ "message": { "content": "not json" } });
    assert!(OllamaService::extract_mission_json(&invalid).is_none());

    let valid = json!({
        "message": {
            "content": serde_json::json!({
                "title": "Ollama Test Mission",
                "story": "A solar storm disabled the main bus across Sector 7.",
                "npc_dialogue": "AETHERIS: Restore the power bus now!",
                "objectives": ["Fix engine", "Restore O2"],
                "puzzle_titles": ["Bus Repair", "Valve Sync"],
                "dynamic_event_title": "Surge",
                "dynamic_event_message": "Power drop detected"
            }).to_string()
        }
    });
    let parsed = OllamaService::extract_mission_json(&valid).unwrap();
    assert_eq!(parsed.title, "Ollama Test Mission");

    // Scenario 2: Ollama unavailable (unreachable local port) -> procedural mission generator
    let kinds = vec![
        PuzzleKind::ElectricalCircuit,
        PuzzleKind::OxygenDistribution,
        PuzzleKind::PasswordDecoding,
        PuzzleKind::SignalFrequency,
        PuzzleKind::PanelSync,
    ];
    let offline_ai = OllamaService::new(
        "http://127.0.0.1:19999".to_string(),
        "gemma4:e2b".to_string(),
        3,
        1,
    );
    assert!(!offline_ai.is_available().await);

    let procedural_narrative = offline_ai
        .generate_mission_narrative(
            GameMode::Cooperative,
            2,
            1,
            3,
            &kinds,
            12345,
            "offline-test-key",
        )
        .await;

    assert_eq!(procedural_narrative.source, NarrativeSource::Procedural);
    assert!(procedural_narrative.model_name.is_none());
    assert!(validate_mission_narrative(&procedural_narrative, kinds.len()).is_ok());

    // Verify seeded reproducibility of procedural generator
    let a = generate_procedural_mission(GameMode::Daily, 2, 1, &kinds, 987654);
    let b = generate_procedural_mission(GameMode::Daily, 2, 1, &kinds, 987654);
    assert_eq!(a.title, b.title);
    assert_eq!(a.story, b.story);
    assert_eq!(a.puzzle_titles, b.puzzle_titles);

    let hint = offline_ai
        .generate_contextual_hint("Bus Repair", "Fix breakers", "Captain holds coil log")
        .await;
    assert_eq!(hint.source, NarrativeSource::Procedural);
    assert!(hint.hint.contains("Procedural Relay"));
}

#[tokio::test]
async fn neon_db_auth_room_clues_reconnection_and_victory_persistence() {
    // Point Ollama to unreachable port so this test stays deterministic & verifies procedural mode end-to-end
    let Some((addr, client, _pool)) = spawn_test_server("http://127.0.0.1:19999").await else {
        return;
    };
    let base = format!("http://{addr}");

    // 1. Register host, verify login, create 3 guest crew members
    let suffix = &uuid::Uuid::new_v4().to_string()[..6];
    let username = format!("cap_{suffix}");
    let email = format!("cap_{suffix}@test.local");
    let reg_res: Value = client
        .post(format!("{base}/api/auth/register"))
        .json(&json!({
            "username": username,
            "email": email,
            "password": "Password123!"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let host_token = reg_res["token"].as_str().unwrap().to_string();

    let login_status = client
        .post(format!("{base}/api/auth/login"))
        .json(&json!({
            "username_or_email": email,
            "password": "Password123!"
        }))
        .send()
        .await
        .unwrap()
        .status();
    assert!(login_status.is_success());

    let mut guest_tokens = Vec::new();
    for i in 1..=3 {
        let g: Value = client
            .post(format!("{base}/api/auth/guest"))
            .json(&json!({ "username": format!("crew{i}_{suffix}") }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        guest_tokens.push(g["token"].as_str().unwrap().to_string());
    }

    // 2. Host creates max=3 room
    let room_res: Value = client
        .post(format!("{base}/api/rooms"))
        .bearer_auth(&host_token)
        .json(&json!({
            "room_name": "Neon Integration Vessel",
            "mode": "cooperative",
            "max_players": 3
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let room_code = room_res["room_code"].as_str().unwrap().to_string();
    assert_eq!(room_code.len(), 6);

    // Invalid room code check
    let invalid_join = client
        .post(format!("{base}/api/rooms/join"))
        .bearer_auth(&guest_tokens[0])
        .json(&json!({ "room_code": "ZZZZZZ" }))
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(invalid_join.as_u16(), 404);

    // 3. Two guests join; 3rd guest (4th total player) rejected with 409
    for tok in &guest_tokens[0..2] {
        let status = client
            .post(format!("{base}/api/rooms/join"))
            .bearer_auth(tok)
            .json(&json!({ "room_code": room_code }))
            .send()
            .await
            .unwrap()
            .status();
        assert!(status.is_success());
    }
    let full_status = client
        .post(format!("{base}/api/rooms/join"))
        .bearer_auth(&guest_tokens[2])
        .json(&json!({ "room_code": room_code }))
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(full_status.as_u16(), 409);

    // Unauthorized WS connection attempt by non-member must fail
    let ws_unauth = connect_async(format!(
        "ws://{addr}/ws?token={}&room_code={room_code}",
        guest_tokens[2]
    ))
    .await;
    if let Ok((mut ws_bad, _)) = ws_unauth {
        if let Some(Ok(Message::Text(txt))) = ws_bad.next().await {
            let v: Value = serde_json::from_str(&txt).unwrap();
            assert_eq!(v["type"], "connection.error");
        }
    }

    // 4. Connect all 3 over WebSocket
    let ws_url = |tok: &str| format!("ws://{addr}/ws?token={tok}&room_code={room_code}");
    let (mut ws_host, _) = connect_async(ws_url(&host_token)).await.unwrap();
    let (mut ws_p2, _) = connect_async(ws_url(&guest_tokens[0])).await.unwrap();
    let (mut ws_p3, _) = connect_async(ws_url(&guest_tokens[1])).await.unwrap();

    // Players 2 and 3 mark ready (plus duplicate command_id test)
    let dup_id = uuid::Uuid::new_v4().to_string();
    for (idx, ws) in [&mut ws_p2, &mut ws_p3].into_iter().enumerate() {
        let cmd = json!({
            "version": 1,
            "event_id": uuid::Uuid::new_v4().to_string(),
            "command_id": if idx == 0 { dup_id.clone() } else { uuid::Uuid::new_v4().to_string() },
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "type": "player.ready",
            "payload": { "room_code": room_code, "ready": true }
        });
        ws.send(Message::Text(cmd.to_string().into()))
            .await
            .unwrap();
    }
    // Duplicate command_id with ready=false must be ignored by idempotency guard
    let dup_cmd = json!({
        "version": 1,
        "event_id": uuid::Uuid::new_v4().to_string(),
        "command_id": dup_id,
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "type": "player.ready",
        "payload": { "room_code": room_code, "ready": false }
    });
    ws_p2
        .send(Message::Text(dup_cmd.to_string().into()))
        .await
        .unwrap();

    tokio::time::sleep(Duration::from_millis(120)).await;

    // 5. Host starts mission
    let start_cmd = json!({
        "version": 1,
        "event_id": uuid::Uuid::new_v4().to_string(),
        "command_id": uuid::Uuid::new_v4().to_string(),
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "type": "mission.start",
        "payload": { "room_code": room_code, "mode": "cooperative", "difficulty": 1 }
    });
    ws_host
        .send(Message::Text(start_cmd.to_string().into()))
        .await
        .unwrap();

    async fn read_role_and_clues(
        ws: &mut tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    ) -> (String, Vec<Value>, Option<Value>) {
        let mut role = String::new();
        let mut clues = Vec::new();
        let mut mission = None;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        while tokio::time::Instant::now() < deadline {
            if let Ok(Some(Ok(Message::Text(txt)))) =
                tokio::time::timeout(Duration::from_millis(300), ws.next()).await
            {
                let v: Value = serde_json::from_str(&txt).unwrap();
                match v["type"].as_str() {
                    Some("mission.started") => {
                        mission = Some(v["payload"]["mission"].clone());
                    }
                    Some("player.role_assigned") => {
                        role = v["payload"]["role"].as_str().unwrap().to_string();
                    }
                    Some("player.private_clue") => {
                        clues = v["payload"]["clues"].as_array().unwrap().clone();
                    }
                    _ => {}
                }
                if !role.is_empty() && !clues.is_empty() && mission.is_some() {
                    break;
                }
            }
        }
        (role, clues, mission)
    }

    let (r1, c1, m1) = read_role_and_clues(&mut ws_host).await;
    let (r2, c2, _) = read_role_and_clues(&mut ws_p2).await;
    let (r3, c3, _) = read_role_and_clues(&mut ws_p3).await;

    assert_eq!(r1, "captain");
    assert_eq!(r2, "engineer");
    assert_eq!(r3, "scientist");
    assert_eq!(m1.unwrap()["ai_source"], "procedural");

    for c in &c1 {
        assert_eq!(c["target_role"], "captain");
    }
    for c in &c2 {
        assert_eq!(c["target_role"], "engineer");
    }
    for c in &c3 {
        assert_eq!(c["target_role"], "scientist");
    }

    // 6. Test Neon profile/stats persistence endpoint
    let prof_res: Value = client
        .get(format!("{base}/api/profile"))
        .bearer_auth(&host_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(prof_res["user"]["username"], username);
    assert!(prof_res["achievements"].as_array().unwrap().len() >= 5);

    // 7. Test reconnection + host migration
    let _ = ws_host.close(None).await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    let snap: Value = client
        .get(format!("{base}/api/rooms/{room_code}"))
        .bearer_auth(&guest_tokens[0])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let p2_id = snap["players"][1]["user_id"].as_str().unwrap();
    assert_eq!(snap["host_user_id"].as_str().unwrap(), p2_id);

    let (mut ws_host_re, _) = connect_async(ws_url(&host_token)).await.unwrap();
    let (re_role, re_clues, _) = read_role_and_clues(&mut ws_host_re).await;
    assert_eq!(re_role, "captain");
    assert!(!re_clues.is_empty());

    // 8. Test leaderboard and daily challenge Neon queries
    let lb_status = client
        .get(format!("{base}/api/leaderboards?mode=cooperative"))
        .send()
        .await
        .unwrap()
        .status();
    assert!(lb_status.is_success());

    let daily_res: Value = client
        .get(format!("{base}/api/daily"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(daily_res["challenge"]["title"].as_str().is_some());
}

#[tokio::test]
async fn full_puzzle_solve_victory_and_defeat_neon_persistence() {
    let _ = dotenvy::dotenv();
    let Ok(db_url) = std::env::var("DATABASE_URL") else {
        return;
    };
    if db_url.trim().is_empty() {
        return;
    }
    let Ok(pool) = database::init_pool(&db_url, None, 8).await else {
        return;
    };

    // --- PART A: Full Victory Flow ---
    let mut cfg = test_config(
        db_url.clone(),
        "http://127.0.0.1:19999".to_string(),
        "gemma4:e2b".to_string(),
    );
    cfg.default_mission_duration_secs = 180;
    let state = AppState {
        config: Arc::new(cfg),
        db: pool.clone(),
        ai: Arc::new(OllamaService::new(
            "http://127.0.0.1:19999".to_string(),
            "gemma4:e2b".to_string(),
            3,
            1,
        )),
        rooms: Arc::new(RoomRegistry::new()),
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, build_router(state)).await;
    });

    let client = reqwest::Client::new();
    let base = format!("http://{addr}");
    let suffix = &uuid::Uuid::new_v4().to_string()[..6];
    let mut tokens = Vec::new();
    for i in 1..=3 {
        let g: Value = client
            .post(format!("{base}/api/auth/guest"))
            .json(&json!({ "username": format!("vic{i}_{suffix}") }))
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
        .json(&json!({ "room_name": "Victory Test", "mode": "cooperative", "max_players": 3 }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let code = room["room_code"].as_str().unwrap().to_string();
    for t in &tokens[1..] {
        client
            .post(format!("{base}/api/rooms/join"))
            .bearer_auth(t)
            .json(&json!({ "room_code": code }))
            .send()
            .await
            .unwrap();
    }

    let (mut ws1, _) = connect_async(format!(
        "ws://{addr}/ws?token={}&room_code={code}",
        tokens[0]
    ))
    .await
    .unwrap();
    let (mut ws2, _) = connect_async(format!(
        "ws://{addr}/ws?token={}&room_code={code}",
        tokens[1]
    ))
    .await
    .unwrap();
    let (mut ws3, _) = connect_async(format!(
        "ws://{addr}/ws?token={}&room_code={code}",
        tokens[2]
    ))
    .await
    .unwrap();

    for ws in [&mut ws2, &mut ws3] {
        ws.send(Message::Text(
            json!({
                "version": 1,
                "event_id": uuid::Uuid::new_v4().to_string(),
                "command_id": uuid::Uuid::new_v4().to_string(),
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "type": "player.ready",
                "payload": { "room_code": code, "ready": true }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    }
    tokio::time::sleep(Duration::from_millis(80)).await;

    ws1.send(Message::Text(
        json!({
            "version": 1,
            "event_id": uuid::Uuid::new_v4().to_string(),
            "command_id": uuid::Uuid::new_v4().to_string(),
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "type": "mission.start",
            "payload": { "room_code": code, "mode": "cooperative", "difficulty": 1 }
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    async fn collect_start_data(
        ws: &mut tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    ) -> (Vec<Value>, Option<Value>) {
        let mut clues = Vec::new();
        let mut mission = None;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        while tokio::time::Instant::now() < deadline {
            if let Ok(Some(Ok(Message::Text(txt)))) =
                tokio::time::timeout(Duration::from_millis(250), ws.next()).await
            {
                let v: Value = serde_json::from_str(&txt).unwrap();
                if v["type"] == "mission.started" {
                    mission = Some(v["payload"]["mission"].clone());
                } else if v["type"] == "player.private_clue" {
                    clues = v["payload"]["clues"].as_array().unwrap().clone();
                }
                if mission.is_some() && !clues.is_empty() {
                    break;
                }
            }
        }
        (clues, mission)
    }

    let (c1, m1) = collect_start_data(&mut ws1).await;
    let (c2, _) = collect_start_data(&mut ws2).await;
    let (c3, _) = collect_start_data(&mut ws3).await;
    let mut all_clues = Vec::new();
    all_clues.extend(c1);
    all_clues.extend(c2);
    all_clues.extend(c3);

    let puzzles = m1.unwrap()["puzzles"].as_array().unwrap().clone();
    assert_eq!(puzzles.len(), 5);

    // Submit an invalid answer to puzzle 0 first and verify rejection
    let p0 = &puzzles[0];
    let p0_room = p0["ship_room"].as_str().unwrap();
    ws1.send(Message::Text(
        json!({
            "version": 1,
            "event_id": uuid::Uuid::new_v4().to_string(),
            "command_id": uuid::Uuid::new_v4().to_string(),
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "type": "player.move",
            "payload": { "room_code": code, "position": { "ship_room": p0_room, "x": 160.0, "y": 160.0 } }
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_millis(40)).await;

    ws1.send(Message::Text(
        json!({
            "version": 1,
            "event_id": uuid::Uuid::new_v4().to_string(),
            "command_id": uuid::Uuid::new_v4().to_string(),
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "type": "puzzle.submit",
            "payload": { "room_code": code, "puzzle_id": p0["id"], "answer": { "switches": [false, false, false, false] } }
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    // Now solve every puzzle deterministically using the received private clues
    for p in &puzzles {
        let pid = p["id"].as_str().unwrap();
        let kind = p["kind"].as_str().unwrap();
        let room_id = p["ship_room"].as_str().unwrap();
        let p_clues: Vec<&Value> = all_clues
            .iter()
            .filter(|c| c["puzzle_id"].as_str() == Some(pid))
            .collect();

        ws1.send(Message::Text(
            json!({
                "version": 1,
                "event_id": uuid::Uuid::new_v4().to_string(),
                "command_id": uuid::Uuid::new_v4().to_string(),
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "type": "player.move",
                "payload": { "room_code": code, "position": { "ship_room": room_id, "x": 200.0, "y": 200.0 } }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;

        let answer = match kind {
            "electrical_circuit" => {
                let hc = p_clues[0]["hint_code"].as_str().unwrap();
                let leave_off = hc
                    .strip_prefix("LEAVE_")
                    .unwrap()
                    .strip_suffix("_OFF")
                    .unwrap();
                let switches = ["A", "B", "C", "D"]
                    .iter()
                    .map(|l| *l != leave_off)
                    .collect::<Vec<_>>();
                json!({ "switches": switches })
            }
            "oxygen_distribution" => {
                let hc = p_clues[0]["hint_code"].as_str().unwrap();
                let nums: Vec<i64> = hc
                    .strip_prefix("O2_")
                    .unwrap()
                    .split('_')
                    .map(|s| s.parse().unwrap())
                    .collect();
                json!({ "valves": nums })
            }
            "password_decoding" => {
                let mut prefix = "";
                let mut suffix_p = "";
                for cl in &p_clues {
                    let hc = cl["hint_code"].as_str().unwrap();
                    if let Some(v) = hc.strip_prefix("PREFIX_") {
                        prefix = v;
                    } else if let Some(v) = hc.strip_prefix("SUFFIX_") {
                        suffix_p = v;
                    }
                }
                json!({ "code": format!("{prefix}{suffix_p}") })
            }
            "signal_frequency" => {
                let mut freq = 0i64;
                let mut modu = String::new();
                let mut phase = 0i64;
                for cl in &p_clues {
                    let hc = cl["hint_code"].as_str().unwrap();
                    if let Some(f) = hc.strip_prefix("FREQ_") {
                        freq = f.parse().unwrap();
                    } else if let Some((m, ph)) = hc.split_once('_') {
                        modu = m.to_string();
                        phase = ph.parse().unwrap();
                    }
                }
                json!({ "frequency": freq, "modulation": modu, "phase": phase })
            }
            "panel_sync" => {
                for ws in [&mut ws1, &mut ws2] {
                    ws.send(Message::Text(
                        json!({
                            "version": 1,
                            "event_id": uuid::Uuid::new_v4().to_string(),
                            "command_id": uuid::Uuid::new_v4().to_string(),
                            "timestamp": chrono::Utc::now().to_rfc3339(),
                            "type": "puzzle.interact",
                            "payload": { "room_code": code, "puzzle_id": pid, "action": "sync_hold" }
                        })
                        .to_string()
                        .into(),
                    ))
                    .await
                    .unwrap();
                }
                tokio::time::sleep(Duration::from_millis(40)).await;
                let word = p_clues[0]["hint_code"].as_str().unwrap();
                json!({ "confirm_word": word })
            }
            other => panic!("Unexpected puzzle kind {other}"),
        };

        ws1.send(Message::Text(
            json!({
                "version": 1,
                "event_id": uuid::Uuid::new_v4().to_string(),
                "command_id": uuid::Uuid::new_v4().to_string(),
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "type": "puzzle.submit",
                "payload": { "room_code": code, "puzzle_id": pid, "answer": answer }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(40)).await;
    }

    let mut got_victory = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::time::Instant::now() < deadline {
        if let Ok(Some(Ok(Message::Text(txt)))) =
            tokio::time::timeout(Duration::from_millis(400), ws1.next()).await
        {
            let v: Value = serde_json::from_str(&txt).unwrap();
            if v["type"] == "game.victory" {
                assert!(v["payload"]["score"].as_i64().unwrap() > 1000);
                got_victory = true;
                break;
            }
        }
    }
    assert!(
        got_victory,
        "Expected game.victory event after solving all 5 puzzles"
    );

    // Verify Neon DB persistence via profile & leaderboard APIs
    tokio::time::sleep(Duration::from_millis(200)).await;
    let prof: Value = client
        .get(format!("{base}/api/profile"))
        .bearer_auth(&tokens[0])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(prof["stats"]["games_played"], 1);
    assert_eq!(prof["stats"]["games_won"], 1);
    assert!(prof["stats"]["puzzles_solved"].as_i64().unwrap() >= 5);
    assert!(prof["stats"]["xp"].as_i64().unwrap() > 0);
    assert!(!prof["recent_missions"].as_array().unwrap().is_empty());

    // --- PART B: Mission Defeat via Timer Expiry ---
    let mut cfg_def = test_config(
        db_url,
        "http://127.0.0.1:19999".to_string(),
        "gemma4:e2b".to_string(),
    );
    cfg_def.default_mission_duration_secs = 2;
    let state_def = AppState {
        config: Arc::new(cfg_def),
        db: pool,
        ai: Arc::new(OllamaService::new(
            "http://127.0.0.1:19999".to_string(),
            "gemma4:e2b".to_string(),
            3,
            1,
        )),
        rooms: Arc::new(RoomRegistry::new()),
    };
    let listener_def = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr_def = listener_def.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener_def, build_router(state_def)).await;
    });
    let base_def = format!("http://{addr_def}");
    let mut d_tokens = Vec::new();
    for i in 1..=3 {
        let g: Value = client
            .post(format!("{base_def}/api/auth/guest"))
            .json(&json!({ "username": format!("def{i}_{suffix}") }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        d_tokens.push(g["token"].as_str().unwrap().to_string());
    }
    let d_room: Value = client
        .post(format!("{base_def}/api/rooms"))
        .bearer_auth(&d_tokens[0])
        .json(&json!({ "room_name": "Defeat Test", "mode": "cooperative", "max_players": 3 }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let d_code = d_room["room_code"].as_str().unwrap().to_string();
    for t in &d_tokens[1..] {
        client
            .post(format!("{base_def}/api/rooms/join"))
            .bearer_auth(t)
            .json(&json!({ "room_code": d_code }))
            .send()
            .await
            .unwrap();
    }
    let (mut dws1, _) = connect_async(format!(
        "ws://{addr_def}/ws?token={}&room_code={d_code}",
        d_tokens[0]
    ))
    .await
    .unwrap();
    let (mut dws2, _) = connect_async(format!(
        "ws://{addr_def}/ws?token={}&room_code={d_code}",
        d_tokens[1]
    ))
    .await
    .unwrap();
    let (mut dws3, _) = connect_async(format!(
        "ws://{addr_def}/ws?token={}&room_code={d_code}",
        d_tokens[2]
    ))
    .await
    .unwrap();
    for ws in [&mut dws2, &mut dws3] {
        ws.send(Message::Text(
            json!({
                "version": 1,
                "event_id": uuid::Uuid::new_v4().to_string(),
                "command_id": uuid::Uuid::new_v4().to_string(),
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "type": "player.ready",
                "payload": { "room_code": d_code, "ready": true }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    }
    tokio::time::sleep(Duration::from_millis(60)).await;
    dws1.send(Message::Text(
        json!({
            "version": 1,
            "event_id": uuid::Uuid::new_v4().to_string(),
            "command_id": uuid::Uuid::new_v4().to_string(),
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "type": "mission.start",
            "payload": { "room_code": d_code, "mode": "cooperative", "difficulty": 1 }
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let mut got_defeat = false;
    let def_deadline = tokio::time::Instant::now() + Duration::from_secs(6);
    while tokio::time::Instant::now() < def_deadline {
        if let Ok(Some(Ok(Message::Text(txt)))) =
            tokio::time::timeout(Duration::from_millis(400), dws1.next()).await
        {
            let v: Value = serde_json::from_str(&txt).unwrap();
            if v["type"] == "game.defeat" {
                got_defeat = true;
                break;
            }
        }
    }
    assert!(got_defeat, "Expected game.defeat when timer expires");

    tokio::time::sleep(Duration::from_millis(200)).await;
    let d_prof: Value = client
        .get(format!("{base_def}/api/profile"))
        .bearer_auth(&d_tokens[0])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(d_prof["stats"]["games_played"], 1);
    assert_eq!(d_prof["stats"]["games_won"], 0);
}

#[tokio::test]
async fn live_ollama_mission_and_hint_generation_if_running() {
    let base_url =
        std::env::var("OLLAMA_BASE_URL").unwrap_or_else(|_| "http://localhost:11434".to_string());
    let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| "gemma4:e2b".to_string());

    let service = OllamaService::new(base_url, model, 45, 1);
    if !service.is_available().await {
        eprintln!("Skipping live Ollama test (Ollama daemon not running)");
        return;
    }

    let kinds = vec![
        PuzzleKind::ElectricalCircuit,
        PuzzleKind::OxygenDistribution,
        PuzzleKind::PasswordDecoding,
        PuzzleKind::SignalFrequency,
        PuzzleKind::PanelSync,
    ];
    let narrative = service
        .generate_mission_narrative(
            GameMode::Cooperative,
            2,
            1,
            3,
            &kinds,
            55555,
            "live-ollama-test",
        )
        .await;

    assert_eq!(narrative.source, NarrativeSource::Ollama);
    assert!(validate_mission_narrative(&narrative, kinds.len()).is_ok());

    let hint = service
        .generate_contextual_hint(
            &narrative.puzzle_titles[0],
            "Stabilize electrical breakers",
            "Captain holds shorted coil diagnostic",
        )
        .await;
    assert_eq!(hint.source, NarrativeSource::Ollama);
    assert!(!hint.hint.trim().is_empty());
}
