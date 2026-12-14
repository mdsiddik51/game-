use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    auth::{create_jwt, hash_password, verify_password, AuthenticatedUser},
    database,
    errors::AppError,
    missions::{daily_seed_for_today, puzzle_kinds_for_mode},
    models::{AuthResponseDto, GameMode, NarrativeSource, RoomStateSnapshot},
    procedural::generate_procedural_mission,
    services::validate_username,
    state::AppState,
    utils::normalize_room_code,
};

pub fn api_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health_check))
        .route("/api/auth/register", post(register))
        .route("/api/auth/login", post(login))
        .route("/api/auth/guest", post(guest_login))
        .route("/api/auth/me", get(get_me))
        .route("/api/rooms", get(list_rooms).post(create_room))
        .route("/api/rooms/join", post(join_room))
        .route("/api/rooms/{code}", get(get_room))
        .route("/api/profile", get(get_profile))
        .route("/api/leaderboards", get(get_leaderboards))
        .route("/api/daily", get(get_daily_challenge))
}

async fn health_check(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    sqlx::query("SELECT 1").execute(&state.db).await?;
    let active_rooms = state.rooms.active_count().await;
    let ollama_available = state.ai.is_available().await;
    Ok(Json(json!({
        "status": "ok",
        "service": "signal-lost-server",
        "database": "neon_postgresql",
        "active_rooms": active_rooms,
        "ai_provider": if ollama_available { "ollama" } else { "procedural_fallback" },
        "ollama_available": ollama_available,
        "ollama_model": state.ai.model_name(),
    })))
}

#[derive(Debug, Deserialize)]
struct RegisterReq {
    username: String,
    email: String,
    password: String,
}

async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterReq>,
) -> Result<Json<AuthResponseDto>, AppError> {
    let username = validate_username(&req.username)?;
    let email = req.email.trim().to_ascii_lowercase();
    if !email.contains('@') || email.len() < 5 {
        return Err(AppError::BadRequest("Invalid email address".to_string()));
    }
    if req.password.len() < 8 || req.password.len() > 128 {
        return Err(AppError::BadRequest(
            "Password must be between 8 and 128 characters".to_string(),
        ));
    }

    let password_hash = hash_password(&req.password)?;
    let user =
        database::create_registered_user(&state.db, &username, &email, &password_hash).await?;
    let token = create_jwt(
        user.id,
        &user.username,
        user.is_guest,
        &state.config.jwt_secret,
        state.config.jwt_expiration_seconds,
    )?;

    Ok(Json(AuthResponseDto {
        token,
        user: user.into(),
    }))
}

#[derive(Debug, Deserialize)]
struct LoginReq {
    username_or_email: String,
    password: String,
}

async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginReq>,
) -> Result<Json<AuthResponseDto>, AppError> {
    let user = database::find_user_for_login(&state.db, req.username_or_email.trim())
        .await?
        .ok_or_else(|| AppError::Unauthorized("Invalid credentials".to_string()))?;

    let Some(hash) = &user.password_hash else {
        return Err(AppError::Unauthorized(
            "Guest accounts cannot log in with a password".to_string(),
        ));
    };

    if !verify_password(&req.password, hash)? {
        return Err(AppError::Unauthorized("Invalid credentials".to_string()));
    }

    let token = create_jwt(
        user.id,
        &user.username,
        user.is_guest,
        &state.config.jwt_secret,
        state.config.jwt_expiration_seconds,
    )?;

    Ok(Json(AuthResponseDto {
        token,
        user: user.into(),
    }))
}

#[derive(Debug, Deserialize)]
struct GuestReq {
    username: String,
}

async fn guest_login(
    State(state): State<AppState>,
    Json(req): Json<GuestReq>,
) -> Result<Json<AuthResponseDto>, AppError> {
    let username = validate_username(&req.username)?;
    let user = database::create_guest_user(&state.db, &username).await?;
    let token = create_jwt(
        user.id,
        &user.username,
        true,
        &state.config.jwt_secret,
        state.config.jwt_expiration_seconds,
    )?;

    Ok(Json(AuthResponseDto {
        token,
        user: user.into(),
    }))
}

async fn get_me(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Value>, AppError> {
    let user = database::get_user_by_id(&state.db, auth.user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
    Ok(Json(
        json!({ "user": crate::models::AuthUserDto::from(user) }),
    ))
}

#[derive(Debug, Deserialize)]
struct CreateRoomReq {
    room_name: String,
    #[serde(default = "default_mode")]
    mode: GameMode,
    #[serde(default = "default_max_players")]
    max_players: usize,
}

fn default_mode() -> GameMode {
    GameMode::Cooperative
}

fn default_max_players() -> usize {
    5
}

async fn create_room(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
    Json(req): Json<CreateRoomReq>,
) -> Result<Json<RoomStateSnapshot>, AppError> {
    let clean_name = req.room_name.trim();
    if clean_name.len() < 3 || clean_name.len() > 40 {
        return Err(AppError::BadRequest(
            "Room name must be between 3 and 40 characters".to_string(),
        ));
    }

    let snapshot = state
        .rooms
        .create_room(
            Arc::clone(&state.config),
            state.db.clone(),
            Arc::clone(&state.ai),
            auth.user_id,
            auth.username,
            auth.is_guest,
            clean_name.to_string(),
            req.mode,
            req.max_players,
        )
        .await?;

    Ok(Json(snapshot))
}

#[derive(Debug, Deserialize)]
struct JoinRoomReq {
    room_code: String,
}

async fn join_room(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
    Json(req): Json<JoinRoomReq>,
) -> Result<Json<RoomStateSnapshot>, AppError> {
    let code = normalize_room_code(&req.room_code).ok_or_else(|| {
        AppError::BadRequest("Room code must be 6 alphanumeric characters".to_string())
    })?;

    let snapshot = state
        .rooms
        .join_room_http(&state.db, &code, auth.user_id, auth.username, auth.is_guest)
        .await?;

    Ok(Json(snapshot))
}

async fn get_room(
    auth: AuthenticatedUser,
    Path(code): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<RoomStateSnapshot>, AppError> {
    let normalized = normalize_room_code(&code)
        .ok_or_else(|| AppError::BadRequest("Invalid room code".to_string()))?;
    let snapshot = state.rooms.get_room_snapshot(&normalized).await?;

    if !snapshot.players.iter().any(|p| p.user_id == auth.user_id) {
        return Err(AppError::Forbidden(
            "Join the room with its 6-character code before inspecting state".to_string(),
        ));
    }
    Ok(Json(snapshot))
}

async fn list_rooms(
    _auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Value>, AppError> {
    let rooms = state.rooms.list_waiting_rooms().await;
    let summaries: Vec<Value> = rooms
        .into_iter()
        .map(|r| {
            json!({
                "room_code": r.room_code,
                "room_name": r.room_name,
                "mode": r.mode,
                "status": r.status,
                "player_count": r.players.len(),
                "max_players": r.max_players,
                "created_at": r.created_at,
            })
        })
        .collect();
    Ok(Json(json!({ "rooms": summaries })))
}

async fn get_profile(
    auth: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<Json<Value>, AppError> {
    let (user, stats, achievements, history) =
        database::get_player_profile_summary(&state.db, auth.user_id).await?;
    Ok(Json(json!({
        "user": user,
        "stats": stats,
        "achievements": achievements,
        "recent_missions": history,
    })))
}

#[derive(Debug, Deserialize)]
struct LeaderboardQuery {
    #[serde(default = "default_mode")]
    mode: GameMode,
    #[serde(default = "default_limit")]
    limit: i64,
}

fn default_limit() -> i64 {
    25
}

async fn get_leaderboards(
    Query(q): Query<LeaderboardQuery>,
    State(state): State<AppState>,
) -> Result<Json<Value>, AppError> {
    let entries = database::get_leaderboard(&state.db, q.mode, q.limit).await?;
    Ok(Json(json!({
        "mode": q.mode,
        "entries": entries,
    })))
}

async fn get_daily_challenge(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let today = Utc::now().date_naive();
    let seed = daily_seed_for_today();
    let kinds = puzzle_kinds_for_mode(GameMode::Daily, 1);
    let fallback = generate_procedural_mission(GameMode::Daily, 2, 1, &kinds, seed);

    let challenge = database::get_or_create_daily_challenge(
        &state.db,
        today,
        &fallback.title,
        &fallback.story,
        json!({ "seed": seed }),
        fallback.source == NarrativeSource::Ollama,
    )
    .await?;

    let entries = database::get_leaderboard(&state.db, GameMode::Daily, 20).await?;

    Ok(Json(json!({
        "challenge": {
            "id": challenge.id,
            "date": challenge.challenge_date,
            "title": challenge.title,
            "story": challenge.story,
            "difficulty": challenge.difficulty,
            "ai_generated": challenge.ai_generated,
        },
        "leaderboard": entries,
    })))
}
