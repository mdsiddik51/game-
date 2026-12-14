-- =============================================================================
-- SIGNAL LOST — PostgreSQL Initial Schema
-- =============================================================================

CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- 1. Users
CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    username VARCHAR(32) NOT NULL UNIQUE,
    email VARCHAR(255) UNIQUE,
    password_hash TEXT,
    is_guest BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_login_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_users_username ON users (LOWER(username));
CREATE INDEX IF NOT EXISTS idx_users_email ON users (LOWER(email)) WHERE email IS NOT NULL;

-- 2. Player Profiles
CREATE TABLE IF NOT EXISTS player_profiles (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    display_name VARCHAR(32) NOT NULL,
    preferred_role VARCHAR(32),
    rank_title VARCHAR(64) NOT NULL DEFAULT 'Cadet',
    xp INTEGER NOT NULL DEFAULT 0 CHECK (xp >= 0),
    avatar_color VARCHAR(16) NOT NULL DEFAULT '#06b6d4',
    bio TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 3. Mission Templates (predefined reusable archetypes & AI seed configs)
CREATE TABLE IF NOT EXISTS mission_templates (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug VARCHAR(64) NOT NULL UNIQUE,
    title VARCHAR(120) NOT NULL,
    base_story TEXT NOT NULL,
    difficulty INTEGER NOT NULL DEFAULT 1 CHECK (difficulty BETWEEN 1 AND 5),
    duration_secs INTEGER NOT NULL DEFAULT 300 CHECK (duration_secs >= 60),
    puzzle_kinds JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 4. Rooms
CREATE TABLE IF NOT EXISTS rooms (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    room_code CHAR(6) NOT NULL UNIQUE,
    room_name VARCHAR(64) NOT NULL,
    mode VARCHAR(24) NOT NULL CHECK (mode IN ('cooperative', 'survival', 'daily')),
    status VARCHAR(24) NOT NULL CHECK (status IN ('waiting', 'in_progress', 'completed', 'failed', 'expired')),
    host_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    min_players INTEGER NOT NULL DEFAULT 3 CHECK (min_players >= 3),
    max_players INTEGER NOT NULL DEFAULT 5 CHECK (max_players BETWEEN 3 AND 5),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rooms_code ON rooms (room_code);
CREATE INDEX IF NOT EXISTS idx_rooms_status_expires ON rooms (status, expires_at);

-- 5. Room Players
CREATE TABLE IF NOT EXISTS room_players (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    room_id UUID NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    assigned_role VARCHAR(32),
    is_host BOOLEAN NOT NULL DEFAULT FALSE,
    is_ready BOOLEAN NOT NULL DEFAULT FALSE,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    left_at TIMESTAMPTZ,
    UNIQUE (room_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_room_players_room ON room_players (room_id);
CREATE INDEX IF NOT EXISTS idx_room_players_user ON room_players (user_id);

-- 6. Missions (server-only sensitive state kept in secret_payload, never exposed publicly)
CREATE TABLE IF NOT EXISTS missions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    room_id UUID REFERENCES rooms(id) ON DELETE SET NULL,
    template_id UUID REFERENCES mission_templates(id) ON DELETE SET NULL,
    mode VARCHAR(24) NOT NULL CHECK (mode IN ('cooperative', 'survival', 'daily')),
    title VARCHAR(160) NOT NULL,
    story TEXT NOT NULL,
    difficulty INTEGER NOT NULL DEFAULT 1 CHECK (difficulty BETWEEN 1 AND 5),
    wave INTEGER NOT NULL DEFAULT 1,
    ai_generated BOOLEAN NOT NULL DEFAULT FALSE,
    status VARCHAR(24) NOT NULL CHECK (status IN ('active', 'victory', 'defeat')),
    public_config JSONB NOT NULL DEFAULT '{}'::jsonb,
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    ended_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_missions_room ON missions (room_id);

-- 7. Mission History (persisted per-player outcome record)
CREATE TABLE IF NOT EXISTS mission_history (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    mission_id UUID NOT NULL REFERENCES missions(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role VARCHAR(32) NOT NULL,
    mode VARCHAR(24) NOT NULL,
    outcome VARCHAR(16) NOT NULL CHECK (outcome IN ('victory', 'defeat')),
    score INTEGER NOT NULL DEFAULT 0,
    puzzles_solved INTEGER NOT NULL DEFAULT 0,
    completion_time_secs INTEGER NOT NULL DEFAULT 0,
    wave_reached INTEGER NOT NULL DEFAULT 1,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_mission_history_user ON mission_history (user_id, recorded_at DESC);

-- 8. Player Statistics
CREATE TABLE IF NOT EXISTS player_statistics (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    games_played INTEGER NOT NULL DEFAULT 0,
    games_won INTEGER NOT NULL DEFAULT 0,
    puzzles_solved INTEGER NOT NULL DEFAULT 0,
    best_score INTEGER NOT NULL DEFAULT 0,
    fastest_win_secs INTEGER,
    highest_survival_wave INTEGER NOT NULL DEFAULT 0,
    total_playtime_secs BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 9. Achievements
CREATE TABLE IF NOT EXISTS achievements (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code VARCHAR(64) NOT NULL UNIQUE,
    name VARCHAR(96) NOT NULL,
    description TEXT NOT NULL,
    icon VARCHAR(32) NOT NULL DEFAULT 'award',
    xp_reward INTEGER NOT NULL DEFAULT 100,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 10. Player Achievements
CREATE TABLE IF NOT EXISTS player_achievements (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    achievement_id UUID NOT NULL REFERENCES achievements(id) ON DELETE CASCADE,
    unlocked_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (user_id, achievement_id)
);

CREATE INDEX IF NOT EXISTS idx_player_achievements_user ON player_achievements (user_id);

-- 11. Daily Challenges
CREATE TABLE IF NOT EXISTS daily_challenges (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    challenge_date DATE NOT NULL UNIQUE,
    title VARCHAR(160) NOT NULL,
    story TEXT NOT NULL,
    difficulty INTEGER NOT NULL DEFAULT 2 CHECK (difficulty BETWEEN 1 AND 5),
    seed_config JSONB NOT NULL,
    ai_generated BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_daily_challenges_date ON daily_challenges (challenge_date DESC);

-- 12. Leaderboard Entries
CREATE TABLE IF NOT EXISTS leaderboard_entries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    mission_id UUID REFERENCES missions(id) ON DELETE SET NULL,
    daily_challenge_id UUID REFERENCES daily_challenges(id) ON DELETE SET NULL,
    mode VARCHAR(24) NOT NULL CHECK (mode IN ('cooperative', 'survival', 'daily')),
    score INTEGER NOT NULL CHECK (score >= 0),
    completion_time_secs INTEGER NOT NULL CHECK (completion_time_secs >= 0),
    wave_reached INTEGER NOT NULL DEFAULT 1,
    achieved_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_leaderboard_mode_score
    ON leaderboard_entries (mode, score DESC, completion_time_secs ASC);
CREATE INDEX IF NOT EXISTS idx_leaderboard_daily
    ON leaderboard_entries (daily_challenge_id, score DESC, completion_time_secs ASC)
    WHERE daily_challenge_id IS NOT NULL;

-- Seed default mission templates
INSERT INTO mission_templates (slug, title, base_story, difficulty, duration_secs, puzzle_kinds)
VALUES
    (
        'aurora-blackout',
        'Operation Aurora Blackout',
        'A solar EMP disabled the USCSS Aetheris main bus. Life support is dropping and hostile static fills every channel. Restore power, stabilize O2, and transmit the distress beacon before total hull failure.',
        1,
        300,
        '["electrical_circuit", "oxygen_distribution", "password_decoding", "signal_frequency", "panel_sync"]'::jsonb
    ),
    (
        'kepler-drift',
        'Kepler Drift Protocol',
        'Micro-meteoroids breached secondary conduits near the Laboratory. Reroute emergency power, isolate the encrypted quarantine lock, and calibrate the deep-space array.',
        2,
        300,
        '["emergency_power", "scientific_pattern", "oxygen_distribution", "signal_frequency", "panel_sync"]'::jsonb
    )
ON CONFLICT (slug) DO NOTHING;

-- Seed core achievements
INSERT INTO achievements (code, name, description, icon, xp_reward)
VALUES
    ('first_contact', 'First Signal Restored', 'Complete your first cooperative mission in SIGNAL LOST.', 'radio', 150),
    ('speed_runner', 'Sub-3-Minute Crew', 'Complete a cooperative mission with at least 120 seconds remaining.', 'zap', 300),
    ('flawless_hull', 'Zero Hull Breach', 'Win a mission with hull integrity above 80%.', 'shield', 250),
    ('survival_veteran', 'Deep Space Survivor', 'Reach Wave 3 or higher in Survival Mode.', 'flame', 350),
    ('daily_hero', 'Daily Protocol Cleared', 'Complete a Daily Challenge mission.', 'calendar', 200)
ON CONFLICT (code) DO NOTHING;
