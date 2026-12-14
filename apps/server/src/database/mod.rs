use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
    PgPool, Row,
};
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{
        AchievementView, AuthUserDto, GameMode, LeaderboardEntryView, PlayerStatsSummary,
        RoomStatus,
    },
    utils::rank_title_for_xp,
};

fn build_pg_options(raw_url: &str) -> Result<PgConnectOptions, AppError> {
    // Strip unsupported query flags such as channel_binding=require while preserving SSL.
    let sanitized = if let Some((base, query)) = raw_url.split_once('?') {
        let kept: Vec<&str> = query
            .split('&')
            .filter(|kv| !kv.starts_with("channel_binding="))
            .collect();
        if kept.is_empty() {
            base.to_string()
        } else {
            format!("{base}?{}", kept.join("&"))
        }
    } else {
        raw_url.to_string()
    };

    let mut opts = PgConnectOptions::from_str(&sanitized)
        .map_err(|e| AppError::Internal(format!("Invalid PostgreSQL connection string: {e}")))?;

    if !raw_url.contains("localhost") && !raw_url.contains("127.0.0.1") {
        opts = opts.ssl_mode(PgSslMode::Require);
    }
    Ok(opts)
}

pub async fn init_pool(
    database_url: &str,
    direct_database_url: Option<&str>,
    max_connections: u32,
) -> Result<PgPool, AppError> {
    let connect_opts = build_pg_options(database_url)?;
    let pool = PgPoolOptions::new()
        .max_connections(max_connections)
        .connect_with(connect_opts)
        .await?;

    let mut migrator = sqlx::migrate!("./migrations");
    if let Some(direct_url) = direct_database_url {
        let direct_opts = build_pg_options(direct_url)?;
        let direct_pool = PgPoolOptions::new()
            .max_connections(2)
            .connect_with(direct_opts)
            .await?;
        migrator
            .run(&direct_pool)
            .await
            .map_err(|e| AppError::Internal(format!("Database migration failed: {e}")))?;
        direct_pool.close().await;
    } else {
        // Neon `-pooler` endpoints use PgBouncer transaction pooling where advisory locks may fail.
        if database_url.contains("-pooler") {
            migrator.set_locking(false);
        }
        migrator
            .run(&pool)
            .await
            .map_err(|e| AppError::Internal(format!("Database migration failed: {e}")))?;
    }

    Ok(pool)
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: Uuid,
    pub username: String,
    pub email: Option<String>,
    pub password_hash: Option<String>,
    pub is_guest: bool,
    pub created_at: DateTime<Utc>,
}

impl From<UserRecord> for AuthUserDto {
    fn from(u: UserRecord) -> Self {
        Self {
            id: u.id,
            username: u.username,
            email: u.email,
            is_guest: u.is_guest,
            created_at: u.created_at,
        }
    }
}

pub async fn create_registered_user(
    pool: &PgPool,
    username: &str,
    email: &str,
    password_hash: &str,
) -> Result<UserRecord, AppError> {
    let mut tx = pool.begin().await?;

    let existing = sqlx::query(
        "SELECT id FROM users WHERE LOWER(username) = LOWER($1) OR LOWER(email) = LOWER($2)",
    )
    .bind(username)
    .bind(email)
    .fetch_optional(&mut *tx)
    .await?;

    if existing.is_some() {
        return Err(AppError::Conflict(
            "Username or email is already registered".to_string(),
        ));
    }

    let row = sqlx::query(
        r#"
        INSERT INTO users (username, email, password_hash, is_guest, last_login_at)
        VALUES ($1, $2, $3, FALSE, NOW())
        RETURNING id, username, email, password_hash, is_guest, created_at
        "#,
    )
    .bind(username)
    .bind(email)
    .bind(password_hash)
    .fetch_one(&mut *tx)
    .await?;

    let user_id: Uuid = row.get("id");

    sqlx::query(
        "INSERT INTO player_profiles (user_id, display_name) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(username)
    .execute(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO player_statistics (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(UserRecord {
        id: user_id,
        username: row.get("username"),
        email: row.get("email"),
        password_hash: row.get("password_hash"),
        is_guest: row.get("is_guest"),
        created_at: row.get("created_at"),
    })
}

pub async fn create_guest_user(pool: &PgPool, base_username: &str) -> Result<UserRecord, AppError> {
    let mut tx = pool.begin().await?;
    let suffix = &Uuid::new_v4().to_string()[..4];
    let guest_name = format!("{}_{}", base_username, suffix);

    let row = sqlx::query(
        r#"
        INSERT INTO users (username, email, password_hash, is_guest, last_login_at)
        VALUES ($1, NULL, NULL, TRUE, NOW())
        RETURNING id, username, email, password_hash, is_guest, created_at
        "#,
    )
    .bind(&guest_name)
    .fetch_one(&mut *tx)
    .await?;

    let user_id: Uuid = row.get("id");

    sqlx::query(
        "INSERT INTO player_profiles (user_id, display_name) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(&guest_name)
    .execute(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO player_statistics (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(UserRecord {
        id: user_id,
        username: row.get("username"),
        email: row.get("email"),
        password_hash: row.get("password_hash"),
        is_guest: row.get("is_guest"),
        created_at: row.get("created_at"),
    })
}

pub async fn find_user_for_login(
    pool: &PgPool,
    username_or_email: &str,
) -> Result<Option<UserRecord>, AppError> {
    let row = sqlx::query(
        r#"
        SELECT id, username, email, password_hash, is_guest, created_at
        FROM users
        WHERE LOWER(username) = LOWER($1) OR LOWER(email) = LOWER($1)
        "#,
    )
    .bind(username_or_email)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| UserRecord {
        id: r.get("id"),
        username: r.get("username"),
        email: r.get("email"),
        password_hash: r.get("password_hash"),
        is_guest: r.get("is_guest"),
        created_at: r.get("created_at"),
    }))
}

pub async fn get_user_by_id(pool: &PgPool, user_id: Uuid) -> Result<Option<UserRecord>, AppError> {
    let row = sqlx::query(
        "SELECT id, username, email, password_hash, is_guest, created_at FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| UserRecord {
        id: r.get("id"),
        username: r.get("username"),
        email: r.get("email"),
        password_hash: r.get("password_hash"),
        is_guest: r.get("is_guest"),
        created_at: r.get("created_at"),
    }))
}

#[allow(clippy::too_many_arguments)]
pub async fn persist_room_created(
    pool: &PgPool,
    room_id: Uuid,
    room_code: &str,
    room_name: &str,
    mode: GameMode,
    host_user_id: Uuid,
    min_players: i32,
    max_players: i32,
    expires_at: DateTime<Utc>,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO rooms (id, room_code, room_name, mode, status, host_user_id, min_players, max_players, expires_at)
        VALUES ($1, $2, $3, $4, 'waiting', $5, $6, $7, $8)
        "#,
    )
    .bind(room_id)
    .bind(room_code)
    .bind(room_name)
    .bind(mode.as_str())
    .bind(host_user_id)
    .bind(min_players)
    .bind(max_players)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO room_players (room_id, user_id, is_host, is_ready)
        VALUES ($1, $2, TRUE, FALSE)
        ON CONFLICT (room_id, user_id) DO NOTHING
        "#,
    )
    .bind(room_id)
    .bind(host_user_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

pub async fn persist_room_player_join(
    pool: &PgPool,
    room_id: Uuid,
    user_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO room_players (room_id, user_id, is_host, is_ready)
        VALUES ($1, $2, FALSE, FALSE)
        ON CONFLICT (room_id, user_id) DO UPDATE SET left_at = NULL
        "#,
    )
    .bind(room_id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_room_status(
    pool: &PgPool,
    room_id: Uuid,
    status: RoomStatus,
    host_user_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE rooms SET status = $2, host_user_id = $3, updated_at = NOW() WHERE id = $1",
    )
    .bind(room_id)
    .bind(status.as_str())
    .bind(host_user_id)
    .execute(pool)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn persist_mission_started(
    pool: &PgPool,
    mission_id: Uuid,
    room_id: Uuid,
    mode: GameMode,
    title: &str,
    story: &str,
    difficulty: i32,
    wave: i32,
    ai_generated: bool,
    public_config: &Value,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO missions (id, room_id, mode, title, story, difficulty, wave, ai_generated, status, public_config)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'active', $9)
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(mission_id)
    .bind(room_id)
    .bind(mode.as_str())
    .bind(title)
    .bind(story)
    .bind(difficulty)
    .bind(wave)
    .bind(ai_generated)
    .bind(public_config)
    .execute(pool)
    .await?;
    Ok(())
}

pub struct PlayerMissionOutcome {
    pub user_id: Uuid,
    pub role: String,
    pub puzzles_solved: i32,
}

#[allow(clippy::too_many_arguments)]
pub async fn persist_mission_completion(
    pool: &PgPool,
    mission_id: Uuid,
    room_id: Uuid,
    mode: GameMode,
    victory: bool,
    score: i32,
    completion_time_secs: i32,
    wave_reached: i32,
    hull_integrity: i32,
    remaining_secs: u64,
    daily_challenge_id: Option<Uuid>,
    players: &[PlayerMissionOutcome],
) -> Result<Vec<String>, AppError> {
    let mut tx = pool.begin().await?;
    let outcome_str = if victory { "victory" } else { "defeat" };

    sqlx::query("UPDATE missions SET status = $2, ended_at = NOW() WHERE id = $1")
        .bind(mission_id)
        .bind(outcome_str)
        .execute(&mut *tx)
        .await?;

    let room_status = if victory { "completed" } else { "failed" };
    sqlx::query("UPDATE rooms SET status = $2, updated_at = NOW() WHERE id = $1")
        .bind(room_id)
        .bind(room_status)
        .execute(&mut *tx)
        .await?;

    let mut unlocked_codes = Vec::new();
    let xp_gain = if victory {
        150 + (score / 10).max(0)
    } else {
        40
    };

    for p in players {
        sqlx::query(
            r#"
            INSERT INTO mission_history (mission_id, user_id, role, mode, outcome, score, puzzles_solved, completion_time_secs, wave_reached)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(mission_id)
        .bind(p.user_id)
        .bind(&p.role)
        .bind(mode.as_str())
        .bind(outcome_str)
        .bind(score)
        .bind(p.puzzles_solved)
        .bind(completion_time_secs)
        .bind(wave_reached)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO player_statistics (user_id, games_played, games_won, puzzles_solved, best_score, fastest_win_secs, highest_survival_wave, total_playtime_secs, updated_at)
            VALUES ($1, 1, $2, $3, $4, $5, $6, $7, NOW())
            ON CONFLICT (user_id) DO UPDATE SET
                games_played = player_statistics.games_played + 1,
                games_won = player_statistics.games_won + EXCLUDED.games_won,
                puzzles_solved = player_statistics.puzzles_solved + EXCLUDED.puzzles_solved,
                best_score = GREATEST(player_statistics.best_score, EXCLUDED.best_score),
                fastest_win_secs = CASE
                    WHEN EXCLUDED.fastest_win_secs IS NULL THEN player_statistics.fastest_win_secs
                    WHEN player_statistics.fastest_win_secs IS NULL THEN EXCLUDED.fastest_win_secs
                    ELSE LEAST(player_statistics.fastest_win_secs, EXCLUDED.fastest_win_secs)
                END,
                highest_survival_wave = GREATEST(player_statistics.highest_survival_wave, EXCLUDED.highest_survival_wave),
                total_playtime_secs = player_statistics.total_playtime_secs + EXCLUDED.total_playtime_secs,
                updated_at = NOW()
            "#,
        )
        .bind(p.user_id)
        .bind(if victory { 1 } else { 0 })
        .bind(p.puzzles_solved)
        .bind(score)
        .bind(if victory { Some(completion_time_secs) } else { None })
        .bind(if mode == GameMode::Survival { wave_reached } else { 0 })
        .bind(completion_time_secs as i64)
        .execute(&mut *tx)
        .await?;

        let xp_row = sqlx::query(
            r#"
            UPDATE player_profiles
            SET xp = xp + $2, updated_at = NOW()
            WHERE user_id = $1
            RETURNING xp
            "#,
        )
        .bind(p.user_id)
        .bind(xp_gain)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(r) = xp_row {
            let new_xp: i32 = r.get("xp");
            let new_rank = rank_title_for_xp(new_xp);
            sqlx::query("UPDATE player_profiles SET rank_title = $2 WHERE user_id = $1")
                .bind(p.user_id)
                .bind(new_rank)
                .execute(&mut *tx)
                .await?;
        }

        if victory {
            sqlx::query(
                r#"
                INSERT INTO leaderboard_entries (user_id, mission_id, daily_challenge_id, mode, score, completion_time_secs, wave_reached)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                "#,
            )
            .bind(p.user_id)
            .bind(mission_id)
            .bind(daily_challenge_id)
            .bind(mode.as_str())
            .bind(score)
            .bind(completion_time_secs)
            .bind(wave_reached)
            .execute(&mut *tx)
            .await?;
        }

        let mut candidate_codes = Vec::new();
        if victory {
            candidate_codes.push("first_contact");
            if remaining_secs >= 120 {
                candidate_codes.push("speed_runner");
            }
            if hull_integrity >= 80 {
                candidate_codes.push("flawless_hull");
            }
            if mode == GameMode::Daily {
                candidate_codes.push("daily_hero");
            }
        }
        if mode == GameMode::Survival && wave_reached >= 3 {
            candidate_codes.push("survival_veteran");
        }

        for code in candidate_codes {
            let inserted = sqlx::query(
                r#"
                INSERT INTO player_achievements (user_id, achievement_id)
                SELECT $1, id FROM achievements WHERE code = $2
                ON CONFLICT (user_id, achievement_id) DO NOTHING
                RETURNING id
                "#,
            )
            .bind(p.user_id)
            .bind(code)
            .fetch_optional(&mut *tx)
            .await?;

            if inserted.is_some() && !unlocked_codes.contains(&code.to_string()) {
                unlocked_codes.push(code.to_string());
            }
        }
    }

    tx.commit().await?;
    Ok(unlocked_codes)
}

pub async fn get_player_profile_summary(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<
    (
        AuthUserDto,
        PlayerStatsSummary,
        Vec<AchievementView>,
        Vec<Value>,
    ),
    AppError,
> {
    let user = get_user_by_id(pool, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Player not found".to_string()))?;

    let stats_row = sqlx::query(
        r#"
        SELECT
            COALESCE(ps.games_played, 0) AS games_played,
            COALESCE(ps.games_won, 0) AS games_won,
            COALESCE(ps.puzzles_solved, 0) AS puzzles_solved,
            COALESCE(ps.best_score, 0) AS best_score,
            ps.fastest_win_secs,
            COALESCE(ps.highest_survival_wave, 0) AS highest_survival_wave,
            COALESCE(pp.xp, 0) AS xp,
            COALESCE(pp.rank_title, 'Cadet') AS rank_title
        FROM users u
        LEFT JOIN player_statistics ps ON ps.user_id = u.id
        LEFT JOIN player_profiles pp ON pp.user_id = u.id
        WHERE u.id = $1
        "#,
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    let stats = PlayerStatsSummary {
        games_played: stats_row.get("games_played"),
        games_won: stats_row.get("games_won"),
        puzzles_solved: stats_row.get("puzzles_solved"),
        best_score: stats_row.get("best_score"),
        fastest_win_secs: stats_row.get("fastest_win_secs"),
        highest_survival_wave: stats_row.get("highest_survival_wave"),
        xp: stats_row.get("xp"),
        rank_title: stats_row.get("rank_title"),
    };

    let ach_rows = sqlx::query(
        r#"
        SELECT a.code, a.name, a.description, a.icon, pa.unlocked_at
        FROM achievements a
        LEFT JOIN player_achievements pa ON pa.achievement_id = a.id AND pa.user_id = $1
        ORDER BY a.xp_reward ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let achievements = ach_rows
        .into_iter()
        .map(|r| {
            let unlocked_at: Option<DateTime<Utc>> = r.get("unlocked_at");
            AchievementView {
                code: r.get("code"),
                name: r.get("name"),
                description: r.get("description"),
                icon: r.get("icon"),
                unlocked: unlocked_at.is_some(),
                unlocked_at,
            }
        })
        .collect();

    let history_rows = sqlx::query(
        r#"
        SELECT mh.mission_id, m.title, mh.role, mh.mode, mh.outcome, mh.score, mh.completion_time_secs, mh.wave_reached, mh.recorded_at
        FROM mission_history mh
        JOIN missions m ON m.id = mh.mission_id
        WHERE mh.user_id = $1
        ORDER BY mh.recorded_at DESC
        LIMIT 15
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let history = history_rows
        .into_iter()
        .map(|r| {
            serde_json::json!({
                "mission_id": r.get::<Uuid, _>("mission_id"),
                "title": r.get::<String, _>("title"),
                "role": r.get::<String, _>("role"),
                "mode": r.get::<String, _>("mode"),
                "outcome": r.get::<String, _>("outcome"),
                "score": r.get::<i32, _>("score"),
                "completion_time_secs": r.get::<i32, _>("completion_time_secs"),
                "wave_reached": r.get::<i32, _>("wave_reached"),
                "recorded_at": r.get::<DateTime<Utc>, _>("recorded_at"),
            })
        })
        .collect();

    Ok((user.into(), stats, achievements, history))
}

pub async fn get_leaderboard(
    pool: &PgPool,
    mode: GameMode,
    limit: i64,
) -> Result<Vec<LeaderboardEntryView>, AppError> {
    let rows = sqlx::query(
        r#"
        SELECT
            ROW_NUMBER() OVER (ORDER BY le.score DESC, le.completion_time_secs ASC) AS rank,
            le.user_id,
            u.username,
            le.mode,
            le.score,
            le.completion_time_secs,
            le.wave_reached,
            le.achieved_at
        FROM leaderboard_entries le
        JOIN users u ON u.id = le.user_id
        WHERE le.mode = $1
        ORDER BY le.score DESC, le.completion_time_secs ASC
        LIMIT $2
        "#,
    )
    .bind(mode.as_str())
    .bind(limit.clamp(1, 100))
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| LeaderboardEntryView {
            rank: r.get("rank"),
            user_id: r.get("user_id"),
            username: r.get("username"),
            mode: GameMode::from_db(r.get("mode")),
            score: r.get("score"),
            completion_time_secs: r.get("completion_time_secs"),
            wave_reached: r.get("wave_reached"),
            achieved_at: r.get("achieved_at"),
        })
        .collect())
}

#[derive(Debug, Clone)]
pub struct DailyChallengeRecord {
    pub id: Uuid,
    pub challenge_date: NaiveDate,
    pub title: String,
    pub story: String,
    pub difficulty: i32,
    pub seed_config: Value,
    pub ai_generated: bool,
}

pub async fn get_or_create_daily_challenge(
    pool: &PgPool,
    date: NaiveDate,
    fallback_title: &str,
    fallback_story: &str,
    seed_config: Value,
    ai_generated: bool,
) -> Result<DailyChallengeRecord, AppError> {
    if let Some(row) = sqlx::query(
        "SELECT id, challenge_date, title, story, difficulty, seed_config, ai_generated FROM daily_challenges WHERE challenge_date = $1",
    )
    .bind(date)
    .fetch_optional(pool)
    .await?
    {
        return Ok(DailyChallengeRecord {
            id: row.get("id"),
            challenge_date: row.get("challenge_date"),
            title: row.get("title"),
            story: row.get("story"),
            difficulty: row.get("difficulty"),
            seed_config: row.get("seed_config"),
            ai_generated: row.get("ai_generated"),
        });
    }

    let row = sqlx::query(
        r#"
        INSERT INTO daily_challenges (challenge_date, title, story, difficulty, seed_config, ai_generated)
        VALUES ($1, $2, $3, 2, $4, $5)
        ON CONFLICT (challenge_date) DO UPDATE SET challenge_date = EXCLUDED.challenge_date
        RETURNING id, challenge_date, title, story, difficulty, seed_config, ai_generated
        "#,
    )
    .bind(date)
    .bind(fallback_title)
    .bind(fallback_story)
    .bind(seed_config)
    .bind(ai_generated)
    .fetch_one(pool)
    .await?;

    Ok(DailyChallengeRecord {
        id: row.get("id"),
        challenge_date: row.get("challenge_date"),
        title: row.get("title"),
        story: row.get("story"),
        difficulty: row.get("difficulty"),
        seed_config: row.get("seed_config"),
        ai_generated: row.get("ai_generated"),
    })
}
