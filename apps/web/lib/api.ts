import type {
  AchievementView,
  AuthResponse,
  AuthUser,
  GameMode,
  LeaderboardEntryView,
  PlayerStatsSummary,
  RoomStateSnapshot,
} from '@shared/types/index';

const API_BASE = process.env.NEXT_PUBLIC_API_URL || 'http://localhost:8080';

export const TOKEN_STORAGE_KEY = 'signal_lost_token';
export const USER_STORAGE_KEY = 'signal_lost_user';

export function getStoredToken(): string | null {
  if (typeof window === 'undefined') return null;
  return localStorage.getItem(TOKEN_STORAGE_KEY);
}

export function getStoredUser(): AuthUser | null {
  if (typeof window === 'undefined') return null;
  const raw = localStorage.getItem(USER_STORAGE_KEY);
  if (!raw) return null;
  try {
    return JSON.parse(raw) as AuthUser;
  } catch {
    return null;
  }
}

export function setAuthSession(auth: AuthResponse): void {
  if (typeof window === 'undefined') return;
  localStorage.setItem(TOKEN_STORAGE_KEY, auth.token);
  localStorage.setItem(USER_STORAGE_KEY, JSON.stringify(auth.user));
}

export function clearAuthSession(): void {
  if (typeof window === 'undefined') return;
  localStorage.removeItem(TOKEN_STORAGE_KEY);
  localStorage.removeItem(USER_STORAGE_KEY);
}

async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = getStoredToken();
  const headers = new Headers(init.headers);
  if (!headers.has('Content-Type') && init.body) {
    headers.set('Content-Type', 'application/json');
  }
  if (token) {
    headers.set('Authorization', `Bearer ${token}`);
  }

  const res = await fetch(`${API_BASE}${path}`, {
    ...init,
    headers,
    cache: 'no-store',
  });

  if (!res.ok) {
    let message = `Request failed (${res.status})`;
    try {
      const body = (await res.json()) as { error?: string };
      if (body.error) message = body.error;
    } catch {
      // ignore parse error
    }
    throw new Error(message);
  }

  return (await res.json()) as T;
}

export const api = {
  health: () =>
    apiFetch<{
      status: string;
      database: string;
      active_rooms: number;
      ai_provider: 'ollama' | 'procedural_fallback';
      ollama_available: boolean;
      ollama_model: string;
    }>('/health'),

  register: (payload: { username: string; email: string; password: string }) =>
    apiFetch<AuthResponse>('/api/auth/register', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  login: (payload: { username_or_email: string; password: string }) =>
    apiFetch<AuthResponse>('/api/auth/login', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  guest: (payload: { username: string }) =>
    apiFetch<AuthResponse>('/api/auth/guest', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  me: () => apiFetch<{ user: AuthUser }>('/api/auth/me'),

  listRooms: () =>
    apiFetch<{
      rooms: Array<{
        room_code: string;
        room_name: string;
        mode: GameMode;
        status: string;
        player_count: number;
        max_players: number;
        created_at: string;
      }>;
    }>('/api/rooms'),

  createRoom: (payload: { room_name: string; mode: GameMode; max_players: number }) =>
    apiFetch<RoomStateSnapshot>('/api/rooms', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  joinRoom: (payload: { room_code: string }) =>
    apiFetch<RoomStateSnapshot>('/api/rooms/join', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  getRoom: (code: string) => apiFetch<RoomStateSnapshot>(`/api/rooms/${encodeURIComponent(code)}`),

  getProfile: () =>
    apiFetch<{
      user: AuthUser;
      stats: PlayerStatsSummary;
      achievements: AchievementView[];
      recent_missions: Array<{
        mission_id: string;
        title: string;
        role: string;
        mode: GameMode;
        outcome: 'victory' | 'defeat';
        score: number;
        completion_time_secs: number;
        wave_reached: number;
        recorded_at: string;
      }>;
    }>('/api/profile'),

  getLeaderboards: (mode: GameMode) =>
    apiFetch<{ mode: GameMode; entries: LeaderboardEntryView[] }>(
      `/api/leaderboards?mode=${mode}&limit=25`
    ),

  getDailyChallenge: () =>
    apiFetch<{
      challenge: {
        id: string;
        date: string;
        title: string;
        story: string;
        difficulty: number;
        ai_generated: boolean;
      };
      leaderboard: LeaderboardEntryView[];
    }>('/api/daily'),
};
