'use client';

import { use, useEffect, useMemo, useState } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import {
  AlertTriangle,
  Award,
  CheckCircle2,
  Clock,
  Copy,
  KeyRound,
  MessageSquare,
  Play,
  Radio,
  RotateCcw,
  Send,
  ShieldAlert,
  Users,
  Wifi,
  WifiOff,
  Zap,
} from 'lucide-react';
import type { ShipRoomId } from '@shared/types/index';
import { Navbar } from '@/components/Navbar';
import { PuzzleConsole } from '@/features/PuzzleConsole';
import { PhaserGame } from '@/game/PhaserGame';
import { useAuth } from '@/hooks/useAuth';
import { useGameSocket } from '@/hooks/useGameSocket';
import { api } from '@/lib/api';
import { playSound } from '@/lib/sound';

function formatTimer(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

export default function RoomPage({ params }: { params: Promise<{ code: string }> }) {
  const { code } = use(params);
  const roomCode = code.toUpperCase();
  const router = useRouter();
  const { user, token, loading } = useAuth();

  const [joinedAttempted, setJoinedAttempted] = useState(false);
  const [selectedPuzzleId, setSelectedPuzzleId] = useState<string | null>(null);
  const [chatInput, setChatInput] = useState('');
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!loading && !user) {
      router.replace(`/auth?mode=guest&next=/room/${roomCode}`);
    }
  }, [loading, user, router, roomCode]);

  // Ensure user is registered in the room via HTTP join if arriving by invite URL
  useEffect(() => {
    if (!user || !token || joinedAttempted) return;
    setJoinedAttempted(true);
    void api.joinRoom({ room_code: roomCode }).catch(() => {
      // If already in room or started, WS connect will provide exact error/state
    });
  }, [user, token, roomCode, joinedAttempted]);

  const {
    connected,
    room,
    myRole,
    myBriefing,
    privateClues,
    chat,
    alerts,
    lastPuzzleFeedback,
    outcome,
    errorMsg,
    latencyMs,
    setReady,
    startMission,
    movePlayer,
    interactPuzzle,
    submitPuzzle,
    sendChat,
    requestHint,
    leaveRoom,
    clearError,
  } = useGameSocket(roomCode, token);

  const me = useMemo(
    () => room?.players.find((p) => p.user_id === user?.id) ?? null,
    [room, user]
  );

  const activePuzzle = useMemo(() => {
    if (!room?.mission) return null;
    if (selectedPuzzleId) {
      const found = room.mission.puzzles.find((p) => p.id === selectedPuzzleId);
      if (found) return found;
    }
    return room.mission.puzzles.find((p) => p.status !== 'solved') ?? room.mission.puzzles[0] ?? null;
  }, [room?.mission, selectedPuzzleId]);

  function handleQuickMoveToRoom(targetRoom: ShipRoomId) {
    const coords: Record<ShipRoomId, { x: number; y: number }> = {
      engineering: { x: 160, y: 160 },
      oxygen_control: { x: 160, y: 470 },
      command_center: { x: 480, y: 320 },
      laboratory: { x: 790, y: 120 },
      medical_bay: { x: 790, y: 320 },
      communications: { x: 790, y: 515 },
    };
    const pt = coords[targetRoom];
    movePlayer({ ship_room: targetRoom, x: pt.x, y: pt.y });
  }

  function handleCopyCode() {
    void navigator.clipboard?.writeText(roomCode);
    playSound('click');
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  }

  useEffect(() => {
    if (!lastPuzzleFeedback) return;
    playSound(lastPuzzleFeedback.accepted ? 'success' : 'error');
  }, [lastPuzzleFeedback]);

  useEffect(() => {
    if (!outcome) return;
    playSound(outcome.victory ? 'victory' : 'defeat');
  }, [outcome]);

  useEffect(() => {
    if (alerts[0]?.severity === 'critical') {
      playSound('alert');
    }
  }, [alerts]);

  const mission = room?.mission ?? null;
  const isHost = room?.host_user_id === user?.id;
  const crewReadyCount = room?.players.filter((p) => p.is_ready || p.is_host).length ?? 0;
  const canLaunch =
    Boolean(isHost) &&
    Boolean(room) &&
    (room?.players.length ?? 0) >= (room?.min_players ?? 3) &&
    crewReadyCount === (room?.players.length ?? 0);

  return (
    <div className="min-h-screen flex flex-col">
      <Navbar />

      <main className="mx-auto w-full max-w-7xl flex-1 px-3 py-4 sm:px-6 space-y-4">
        {/* Top Status Bar */}
        <div className="hud-panel px-4 py-3 flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-3">
            <div>
              <div className="flex items-center gap-2">
                <span className="font-mono text-xs text-slate-400">ROOM</span>
                <button
                  onClick={handleCopyCode}
                  className="inline-flex items-center gap-1.5 rounded bg-cyan-500/15 border border-cyan-500/40 px-2.5 py-0.5 font-mono text-sm font-bold tracking-widest text-cyan-300 hover:bg-cyan-500/25"
                >
                  {roomCode}
                  <Copy className="h-3.5 w-3.5" />
                </button>
                {copied && <span className="text-xs text-emerald-400">Copied!</span>}
              </div>
              <h1 className="font-display text-sm sm:text-base font-bold text-white mt-0.5">
                {room?.room_name ?? 'Connecting to Vessel...'}
              </h1>
            </div>

            {mission && (
              <div className="flex flex-wrap items-center gap-2 pl-0 sm:pl-4 sm:border-l border-slate-800">
                <div
                  className={`flex items-center gap-1.5 rounded-lg border px-3 py-1 font-mono text-sm font-bold ${
                    mission.time_remaining_secs <= 45
                      ? 'border-red-500 bg-red-950/60 text-red-300 animate-pulse'
                      : 'border-cyan-500/35 bg-slate-950 text-cyan-200'
                  }`}
                >
                  <Clock className="h-4 w-4" />
                  {formatTimer(mission.time_remaining_secs)}
                </div>
                <div className="rounded-lg border border-slate-800 bg-slate-950 px-2.5 py-1 font-mono text-xs">
                  O2:{' '}
                  <span
                    className={
                      mission.resources.oxygen <= 35 ? 'text-red-400 font-bold' : 'text-cyan-300'
                    }
                  >
                    {mission.resources.oxygen}%
                  </span>
                </div>
                <div className="rounded-lg border border-slate-800 bg-slate-950 px-2.5 py-1 font-mono text-xs">
                  PWR: <span className="text-amber-300">{mission.resources.power}%</span>
                </div>
                <div className="rounded-lg border border-slate-800 bg-slate-950 px-2.5 py-1 font-mono text-xs">
                  HULL: <span className="text-emerald-300">{mission.resources.hull_integrity}%</span>
                </div>
                <div className="rounded-lg border border-slate-800 bg-slate-950 px-2.5 py-1 font-mono text-xs">
                  SCORE: <span className="text-white font-bold">{mission.score}</span>
                </div>
              </div>
            )}
          </div>

          <div className="flex items-center gap-2.5">
            <span
              className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 font-mono text-[11px] ${
                connected
                  ? 'bg-emerald-500/15 text-emerald-300 border border-emerald-500/30'
                  : 'bg-red-500/15 text-red-300 border border-red-500/30'
              }`}
            >
              {connected ? <Wifi className="h-3.5 w-3.5" /> : <WifiOff className="h-3.5 w-3.5" />}
              {connected ? `LIVE${latencyMs ? ` (${latencyMs}ms)` : ''}` : 'RECONNECTING'}
            </span>
            <button
              onClick={() => {
                leaveRoom();
                router.push('/lobby');
              }}
              className="btn-outline !py-1.5 !px-3 text-xs"
            >
              Leave
            </button>
          </div>
        </div>

        {errorMsg && (
          <div className="hud-panel-alert flex items-center justify-between px-4 py-2.5 text-xs text-red-200">
            <span className="flex items-center gap-2">
              <AlertTriangle className="h-4 w-4 text-red-400" />
              {errorMsg}
            </span>
            <button onClick={clearError} className="underline text-red-300">
              Dismiss
            </button>
          </div>
        )}

        {/* Mission Outcome Banner / Results Screen */}
        {outcome && (
          <div
            className={`p-6 rounded-xl border ${
              outcome.victory
                ? 'bg-emerald-950/40 border-emerald-500/50'
                : 'bg-red-950/40 border-red-500/50'
            } space-y-4`}
          >
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div>
                <span className="font-mono text-xs uppercase tracking-widest text-slate-300">
                  MISSION DEBRIEF // {outcome.mode.toUpperCase()}
                </span>
                <h2 className="font-display text-2xl sm:text-3xl font-bold text-white mt-1">
                  {outcome.victory ? 'SIGNAL RESTORED — CREW SURVIVED' : 'SIGNAL LOST — MISSION FAILED'}
                </h2>
                <p className="text-sm text-slate-200 mt-1">
                  {outcome.victory ? outcome.summary : outcome.reason}
                </p>
              </div>
              <div className="text-right font-mono">
                <div className="text-xs text-slate-400">FINAL TEAM SCORE</div>
                <div className="font-display text-3xl font-bold text-cyan-300">{outcome.score}</div>
                {outcome.completion_time_secs !== undefined && (
                  <div className="text-xs text-slate-300">
                    Cleared in {outcome.completion_time_secs}s · Wave {outcome.wave_reached}
                  </div>
                )}
              </div>
            </div>

            {outcome.unlocked_achievements && outcome.unlocked_achievements.length > 0 && (
              <div className="flex flex-wrap items-center gap-2">
                <Award className="h-4 w-4 text-amber-400" />
                <span className="text-xs font-mono text-amber-300">Unlocked Achievements:</span>
                {outcome.unlocked_achievements.map((a) => (
                  <span
                    key={a}
                    className="rounded bg-amber-500/20 border border-amber-400/40 px-2 py-0.5 font-mono text-xs text-amber-200"
                  >
                    {a}
                  </span>
                ))}
              </div>
            )}

            <div className="flex flex-wrap gap-3">
              {isHost && (
                <button
                  onClick={() => startMission(room?.mode)}
                  className="btn-cyan"
                >
                  <RotateCcw className="h-4 w-4" /> Play Again
                </button>
              )}
              <Link href="/leaderboards" className="btn-outline">
                View Leaderboards
              </Link>
              <Link href="/lobby" className="btn-outline">
                Return to Lobby
              </Link>
            </div>
          </div>
        )}

        {/* Pre-Mission Ready Room */}
        {room && room.status === 'waiting' && (
          <div className="grid gap-6 lg:grid-cols-3">
            <div className="lg:col-span-2 hud-panel p-6 space-y-5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="font-display text-lg font-bold text-white">
                    CREW STAGING BAY ({room.players.length}/{room.max_players})
                  </h2>
                  <p className="text-xs text-slate-400">
                    Mode: <span className="text-cyan-300 uppercase font-mono">{room.mode}</span> ·
                    Minimum {room.min_players} players required to launch.
                  </p>
                </div>
                <div className="flex gap-2">
                  <button
                    onClick={() => setReady(!me?.is_ready)}
                    className={me?.is_ready ? 'btn-outline' : 'btn-cyan'}
                  >
                    <CheckCircle2 className="h-4 w-4" />
                    {me?.is_ready ? 'Ready (Click to Unready)' : 'Mark Ready'}
                  </button>
                  {isHost && (
                    <button
                      disabled={!canLaunch}
                      onClick={() => startMission(room.mode)}
                      className="btn-cyan"
                    >
                      <Play className="h-4 w-4" /> Launch Mission
                    </button>
                  )}
                </div>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                {room.players.map((p) => (
                  <div
                    key={p.user_id}
                    className="rounded-xl border border-slate-800 bg-slate-950/75 p-4 flex items-center justify-between"
                  >
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="font-semibold text-white">{p.username}</span>
                        {p.is_host && (
                          <span className="rounded bg-amber-500/20 px-1.5 py-0.5 font-mono text-[10px] text-amber-300">
                            HOST
                          </span>
                        )}
                      </div>
                      <div className="text-xs font-mono text-slate-400 mt-1">
                        {p.connected ? 'Socket Connected' : 'Connecting...'}
                      </div>
                    </div>
                    <span
                      className={`rounded-full px-2.5 py-1 font-mono text-[11px] font-semibold ${
                        p.is_ready || p.is_host
                          ? 'bg-emerald-500/20 text-emerald-300'
                          : 'bg-slate-800 text-slate-400'
                      }`}
                    >
                      {p.is_ready || p.is_host ? 'READY' : 'STANDBY'}
                    </span>
                  </div>
                ))}
              </div>
            </div>

            {/* Staging Chat */}
            <div className="hud-panel p-5 flex flex-col h-[360px]">
              <h3 className="font-display text-sm font-bold text-white flex items-center gap-2 mb-3">
                <MessageSquare className="h-4 w-4 text-cyan-400" /> Crew Comms
              </h3>
              <div className="flex-1 overflow-y-auto space-y-2 pr-1 text-xs">
                {chat.map((c) => (
                  <div key={c.id} className="rounded bg-slate-950/70 p-2 border border-slate-800/80">
                    <span className="font-mono font-semibold text-cyan-300">{c.username}: </span>
                    <span className="text-slate-200">{c.message}</span>
                  </div>
                ))}
              </div>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  if (!chatInput.trim()) return;
                  sendChat(chatInput.trim());
                  setChatInput('');
                }}
                className="mt-3 flex gap-2"
              >
                <input
                  value={chatInput}
                  onChange={(e) => setChatInput(e.target.value)}
                  placeholder="Coordinate crew..."
                  className="input-sci !py-2 text-xs"
                />
                <button type="submit" className="btn-cyan !px-3">
                  <Send className="h-3.5 w-3.5" />
                </button>
              </form>
            </div>
          </div>
        )}

        {/* Active Gameplay Layout */}
        {room && mission && (
          <div className="grid gap-4 lg:grid-cols-12">
            {/* Left / Main Phaser Deck + Active Puzzle Console */}
            <div className="lg:col-span-8 space-y-4">
              <PhaserGame
                localUserId={user?.id ?? ''}
                players={room.players}
                puzzles={mission.puzzles}
                doors={mission.doors}
                oxygen={mission.resources.oxygen}
                onMove={movePlayer}
                onSelectPuzzle={(pid) => {
                  setSelectedPuzzleId(pid);
                  interactPuzzle(pid, 'inspect');
                }}
                onRepairDoor={(did) => interactPuzzle('', 'repair_door', did)}
              />

              <PuzzleConsole
                puzzle={activePuzzle}
                playerRoom={me?.position.ship_room ?? 'command_center'}
                myUserId={user?.id ?? ''}
                hintsRemaining={mission.hints_remaining}
                feedback={lastPuzzleFeedback}
                onMoveToRoom={handleQuickMoveToRoom}
                onSubmit={submitPuzzle}
                onInteract={(pid, action) => interactPuzzle(pid, action)}
                onRequestHint={(pid) => requestHint(pid)}
              />
            </div>

            {/* Right Sidebar: Role Intel, Clues, Objectives, Alerts, Chat */}
            <div className="lg:col-span-4 space-y-4">
              {/* Role & Private Clues */}
              <div className="hud-panel p-4 space-y-3 border-cyan-400/40">
                <div className="flex items-center justify-between">
                  <span className="font-mono text-[11px] uppercase tracking-widest text-cyan-400 flex items-center gap-1.5">
                    <KeyRound className="h-3.5 w-3.5" /> SECRET ROLE INTEL
                  </span>
                  <span className="rounded bg-cyan-500/20 px-2 py-0.5 font-mono text-xs font-bold uppercase text-cyan-200">
                    {myRole?.replace('_', ' ') ?? 'ASSIGNING'}
                  </span>
                </div>
                {myBriefing && (
                  <p className="text-xs text-slate-300 leading-relaxed">{myBriefing.special_intel}</p>
                )}
                {myBriefing?.map_overview && (
                  <p className="rounded bg-slate-950/70 p-2 text-[11px] font-mono text-amber-200 border border-amber-500/20">
                    {myBriefing.map_overview}
                  </p>
                )}

                <div className="space-y-2 pt-1">
                  <div className="text-[11px] font-mono uppercase text-slate-400">
                    Private Clues (Share via Comms):
                  </div>
                  {privateClues.length === 0 ? (
                    <div className="text-xs text-slate-500">
                      Operate consoles and coordinate with teammates.
                    </div>
                  ) : (
                    privateClues.map((clue) => (
                      <div
                        key={clue.id}
                        className="rounded-lg border border-cyan-500/35 bg-slate-950/90 p-2.5 space-y-1"
                      >
                        <div className="font-mono text-[11px] font-bold text-cyan-300">
                          {clue.title}
                        </div>
                        <p className="text-xs text-slate-100">{clue.content}</p>
                      </div>
                    ))
                  )}
                </div>
              </div>

              {/* Mission Objectives & Subsystems */}
              <div className="hud-panel p-4 space-y-3">
                <div className="flex items-center justify-between gap-2">
                  <h3 className="font-display text-sm font-bold text-white flex items-center gap-1.5">
                    <Radio className="h-4 w-4 text-cyan-400" /> {mission.title}
                  </h3>
                  <span className="font-mono text-[11px] text-slate-400 shrink-0">
                    Wave {mission.wave}
                  </span>
                </div>
                <div
                  className={`rounded border px-2.5 py-1.5 font-mono text-[11px] ${
                    mission.ai_source === 'ollama'
                      ? 'border-emerald-500/35 bg-emerald-950/30 text-emerald-300'
                      : 'border-amber-500/35 bg-amber-950/30 text-amber-200'
                  }`}
                >
                  {mission.ai_source === 'ollama'
                    ? `Local AI Active: Ollama (${mission.ai_model ?? 'local'})`
                    : 'Local AI Unavailable — Procedural Mission Generator Active'}
                </div>
                <p className="text-xs text-slate-300">{mission.story}</p>
                <div className="rounded bg-cyan-950/30 border border-cyan-500/20 p-2 text-[11px] italic text-cyan-200">
                  {mission.npc_dialogue}
                </div>

                <div className="space-y-1.5 pt-1">
                  {mission.puzzles.map((p) => (
                    <button
                      key={p.id}
                      onClick={() => setSelectedPuzzleId(p.id)}
                      className={`w-full flex items-center justify-between rounded-lg border px-2.5 py-2 text-left text-xs transition ${
                        activePuzzle?.id === p.id
                          ? 'border-cyan-400 bg-cyan-500/15'
                          : 'border-slate-800 bg-slate-950/60 hover:border-slate-700'
                      }`}
                    >
                      <div>
                        <div className="font-semibold text-white">{p.title}</div>
                        <div className="font-mono text-[10px] text-slate-400 uppercase">
                          {p.ship_room.replace('_', ' ')}
                        </div>
                      </div>
                      <span
                        className={`rounded px-1.5 py-0.5 font-mono text-[10px] ${
                          p.status === 'solved'
                            ? 'bg-emerald-500/20 text-emerald-300'
                            : 'bg-amber-500/20 text-amber-300'
                        }`}
                      >
                        {p.status.toUpperCase()}
                      </span>
                    </button>
                  ))}
                </div>
              </div>

              {/* Alerts */}
              {alerts.length > 0 && (
                <div className="hud-panel p-4 space-y-2 max-h-40 overflow-y-auto">
                  <div className="font-mono text-[11px] uppercase text-red-300 flex items-center gap-1.5">
                    <ShieldAlert className="h-3.5 w-3.5" /> Ship Event Feed
                  </div>
                  {alerts.map((a) => (
                    <div
                      key={a.id}
                      className={`rounded border p-2 text-xs ${
                        a.severity === 'critical'
                          ? 'border-red-500/50 bg-red-950/30 text-red-200'
                          : 'border-cyan-500/30 bg-slate-950/70 text-slate-200'
                      }`}
                    >
                      <div className="font-semibold">{a.title}</div>
                      <div className="text-[11px] opacity-90">{a.message}</div>
                    </div>
                  ))}
                </div>
              )}

              {/* Crew Chat */}
              <div className="hud-panel p-4 flex flex-col h-64">
                <div className="font-display text-xs font-bold text-white flex items-center justify-between mb-2">
                  <span className="flex items-center gap-1.5">
                    <Users className="h-3.5 w-3.5 text-cyan-400" /> CREW COMMS
                  </span>
                  <span className="font-mono text-[10px] text-slate-400">
                    {room.players.filter((p) => p.connected).length}/{room.players.length} ONLINE
                  </span>
                </div>
                <div className="flex-1 overflow-y-auto space-y-1.5 pr-1 text-xs">
                  {chat.map((c) => (
                    <div
                      key={c.id}
                      className="rounded bg-slate-950/75 px-2.5 py-1.5 border border-slate-800/70"
                    >
                      <span className="font-mono font-semibold text-cyan-300">
                        {c.username}
                        {c.role ? ` [${c.role.slice(0, 3).toUpperCase()}]` : ''}:{' '}
                      </span>
                      <span className="text-slate-200">{c.message}</span>
                    </div>
                  ))}
                </div>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (!chatInput.trim()) return;
                    sendChat(chatInput.trim());
                    setChatInput('');
                  }}
                  className="mt-2 flex gap-2"
                >
                  <input
                    value={chatInput}
                    onChange={(e) => setChatInput(e.target.value)}
                    placeholder="Share your clues..."
                    className="input-sci !py-1.5 text-xs"
                  />
                  <button type="submit" className="btn-cyan !px-3 !py-1.5">
                    <Zap className="h-3.5 w-3.5" />
                  </button>
                </form>
              </div>
            </div>
          </div>
        )}
      </main>
    </div>
  );
}
