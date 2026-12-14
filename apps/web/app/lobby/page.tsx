'use client';

import { useCallback, useEffect, useState } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { ArrowRight, Plus, RefreshCw, Shield, Users } from 'lucide-react';
import { CreateRoomSchema, JoinRoomSchema } from '@shared/schemas/index';
import type { GameMode } from '@shared/types/index';
import { Navbar } from '@/components/Navbar';
import { useAuth } from '@/hooks/useAuth';
import { api } from '@/lib/api';

interface RoomSummary {
  room_code: string;
  room_name: string;
  mode: GameMode;
  status: string;
  player_count: number;
  max_players: number;
  created_at: string;
}

export default function LobbyPage() {
  const router = useRouter();
  const { user, loading } = useAuth();

  const [rooms, setRooms] = useState<RoomSummary[]>([]);
  const [roomName, setRoomName] = useState('USCSS Aetheris Rescue');
  const [mode, setMode] = useState<GameMode>('cooperative');
  const [maxPlayers, setMaxPlayers] = useState(5);
  const [joinCode, setJoinCode] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const loadRooms = useCallback(async () => {
    if (!user) return;
    try {
      const res = await api.listRooms();
      setRooms(res.rooms);
    } catch {
      // ignore transient fetch errors
    }
  }, [user]);

  useEffect(() => {
    if (!loading && !user) {
      router.replace('/auth?mode=guest&next=/lobby');
      return;
    }
    void loadRooms();
    const t = setInterval(() => {
      void loadRooms();
    }, 5000);
    return () => clearInterval(t);
  }, [loading, user, router, loadRooms]);

  async function handleCreateRoom(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const parsed = CreateRoomSchema.parse({
        room_name: roomName,
        mode,
        max_players: maxPlayers,
      });
      const snapshot = await api.createRoom(parsed);
      router.push(`/room/${snapshot.room_code}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to create room');
    } finally {
      setBusy(false);
    }
  }

  async function handleJoinCode(codeInput: string) {
    setError(null);
    setBusy(true);
    try {
      const parsed = JoinRoomSchema.parse({ room_code: codeInput });
      await api.joinRoom(parsed);
      router.push(`/room/${parsed.room_code}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to join room');
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="min-h-screen flex flex-col">
      <Navbar />
      <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-8 sm:px-6 space-y-8">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="font-display text-2xl sm:text-3xl font-bold text-white">
              MISSION LOBBY
            </h1>
            <p className="text-sm text-slate-400">
              Launch a private room (3–5 crew) or enter a 6-character invite code.
            </p>
          </div>
          {user && (
            <div className="flex items-center gap-2 rounded-lg border border-cyan-500/30 bg-cyan-950/30 px-3.5 py-2 text-xs font-mono text-cyan-200">
              <Shield className="h-4 w-4 text-cyan-400" />
              Signed in as <strong className="text-white">{user.username}</strong>
            </div>
          )}
        </div>

        {error && (
          <div className="hud-panel-alert px-4 py-3 text-sm text-red-200">{error}</div>
        )}

        <div className="grid gap-6 lg:grid-cols-2">
          {/* Create Room */}
          <form onSubmit={handleCreateRoom} className="hud-panel p-6 space-y-4">
            <div className="flex items-center gap-2">
              <Plus className="h-5 w-5 text-cyan-400" />
              <h2 className="font-display text-lg font-bold text-white">Create Private Room</h2>
            </div>

            <div>
              <label className="block text-xs font-mono text-slate-300 mb-1">Mission Room Name</label>
              <input
                type="text"
                required
                value={roomName}
                onChange={(e) => setRoomName(e.target.value)}
                className="input-sci"
              />
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div>
                <label className="block text-xs font-mono text-slate-300 mb-1">Game Mode</label>
                <select
                  value={mode}
                  onChange={(e) => setMode(e.target.value as GameMode)}
                  className="input-sci"
                >
                  <option value="cooperative">Cooperative Mission (5 min)</option>
                  <option value="survival">Survival Mode (Endless Waves)</option>
                  <option value="daily">Daily Challenge (Shared Seed)</option>
                </select>
              </div>
              <div>
                <label className="block text-xs font-mono text-slate-300 mb-1">Max Crew Size</label>
                <select
                  value={maxPlayers}
                  onChange={(e) => setMaxPlayers(Number(e.target.value))}
                  className="input-sci"
                >
                  <option value={3}>3 Players (Cap / Eng / Sci)</option>
                  <option value={4}>4 Players (+ Medic)</option>
                  <option value={5}>5 Players (+ Comms Specialist)</option>
                </select>
              </div>
            </div>

            <button type="submit" disabled={busy || !user} className="btn-cyan w-full">
              Create & Generate 6-Char Code
            </button>
          </form>

          {/* Join by Code */}
          <div className="hud-panel p-6 space-y-4 flex flex-col justify-between">
            <div className="space-y-4">
              <div className="flex items-center gap-2">
                <Users className="h-5 w-5 text-cyan-400" />
                <h2 className="font-display text-lg font-bold text-white">Join via Room Code</h2>
              </div>
              <p className="text-sm text-slate-400">
                Enter the 6-character code shared by your Captain to join their vessel immediately.
              </p>

              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void handleJoinCode(joinCode);
                }}
                className="flex flex-col sm:flex-row gap-2.5"
              >
                <input
                  type="text"
                  maxLength={6}
                  required
                  value={joinCode}
                  onChange={(e) => setJoinCode(e.target.value.toUpperCase())}
                  placeholder="E.G. AX7K92"
                  className="input-sci font-mono text-base tracking-[0.25em] uppercase"
                />
                <button type="submit" disabled={busy || !user} className="btn-cyan shrink-0">
                  Join Crew <ArrowRight className="h-4 w-4" />
                </button>
              </form>
            </div>

            <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3.5 text-xs text-slate-400">
              Minimum 3 players required to launch. 3-player crews receive Captain, Engineer, and
              Scientist roles automatically.
            </div>
          </div>
        </div>

        {/* Active Rooms List */}
        <section className="hud-panel p-6 space-y-4">
          <div className="flex items-center justify-between">
            <h2 className="font-display text-lg font-bold text-white">Active Vessels</h2>
            <button onClick={() => void loadRooms()} className="btn-outline !py-1.5 text-xs">
              <RefreshCw className="h-3.5 w-3.5" /> Refresh
            </button>
          </div>

          {rooms.length === 0 ? (
            <p className="text-sm text-slate-400 py-4 text-center">
              No active vessels yet — create a private room above to begin!
            </p>
          ) : (
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {rooms.map((r) => (
                <div
                  key={r.room_code}
                  className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 flex flex-col justify-between gap-3"
                >
                  <div>
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-sm font-bold tracking-widest text-cyan-400">
                        {r.room_code}
                      </span>
                      <span className="rounded bg-slate-800 px-2 py-0.5 font-mono text-[10px] uppercase text-slate-300">
                        {r.mode}
                      </span>
                    </div>
                    <h3 className="mt-1 font-semibold text-white truncate">{r.room_name}</h3>
                    <p className="text-xs text-slate-400 mt-0.5">
                      Crew: {r.player_count}/{r.max_players} · {r.status.replace('_', ' ')}
                    </p>
                  </div>

                  {r.status === 'waiting' ? (
                    <button
                      onClick={() => void handleJoinCode(r.room_code)}
                      className="btn-outline w-full !py-1.5 text-xs"
                    >
                      Board Vessel
                    </button>
                  ) : (
                    <Link
                      href={`/room/${r.room_code}`}
                      className="btn-outline w-full !py-1.5 text-xs"
                    >
                      Reconnect
                    </Link>
                  )}
                </div>
              ))}
            </div>
          )}
        </section>
      </main>
    </div>
  );
}
