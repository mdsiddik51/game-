'use client';

import { useEffect, useState } from 'react';
import { useRouter } from 'next/navigation';
import { Award, CheckCircle2, History, Shield, Trophy } from 'lucide-react';
import type { AchievementView, AuthUser, GameMode, PlayerStatsSummary } from '@shared/types/index';
import { Navbar } from '@/components/Navbar';
import { useAuth } from '@/hooks/useAuth';
import { api } from '@/lib/api';

interface ProfileData {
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
}

export default function ProfilePage() {
  const router = useRouter();
  const { user, loading } = useAuth();
  const [data, setData] = useState<ProfileData | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!loading && !user) {
      router.replace('/auth?next=/profile');
      return;
    }
    if (!user) return;
    api
      .getProfile()
      .then(setData)
      .catch((err) => setError(err instanceof Error ? err.message : 'Failed to load profile'));
  }, [loading, user, router]);

  return (
    <div className="min-h-screen flex flex-col">
      <Navbar />
      <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-8 sm:px-6 space-y-6">
        <h1 className="font-display text-2xl sm:text-3xl font-bold text-white">
          CREW DOSSIER & PROGRESSION
        </h1>

        {error && <div className="hud-panel-alert p-4 text-sm text-red-200">{error}</div>}

        {!data ? (
          <div className="hud-panel p-8 text-center text-sm text-slate-400">
            Loading crew telemetry...
          </div>
        ) : (
          <>
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
              <div className="hud-panel p-5">
                <div className="text-xs font-mono text-slate-400">CALLSIGN & RANK</div>
                <div className="mt-1 font-display text-xl font-bold text-white">
                  {data.user.username}
                </div>
                <div className="mt-1 inline-flex items-center gap-1.5 rounded bg-cyan-500/15 px-2 py-0.5 font-mono text-xs text-cyan-300">
                  <Shield className="h-3.5 w-3.5" />
                  {data.stats.rank_title} · {data.stats.xp} XP
                </div>
              </div>

              <div className="hud-panel p-5">
                <div className="text-xs font-mono text-slate-400">MISSIONS WON / PLAYED</div>
                <div className="mt-1 font-display text-2xl font-bold text-emerald-300">
                  {data.stats.games_won} / {data.stats.games_played}
                </div>
                <div className="text-xs text-slate-400 mt-1">
                  Puzzles Solved: {data.stats.puzzles_solved}
                </div>
              </div>

              <div className="hud-panel p-5">
                <div className="text-xs font-mono text-slate-400">BEST SCORE</div>
                <div className="mt-1 font-display text-2xl font-bold text-cyan-300">
                  {data.stats.best_score}
                </div>
                <div className="text-xs text-slate-400 mt-1">
                  Fastest Win:{' '}
                  {data.stats.fastest_win_secs !== null
                    ? `${data.stats.fastest_win_secs}s`
                    : '—'}
                </div>
              </div>

              <div className="hud-panel p-5">
                <div className="text-xs font-mono text-slate-400">HIGHEST SURVIVAL WAVE</div>
                <div className="mt-1 font-display text-2xl font-bold text-amber-300">
                  Wave {data.stats.highest_survival_wave}
                </div>
                <div className="text-xs text-slate-400 mt-1">Endurance Rating</div>
              </div>
            </div>

            <div className="grid gap-6 lg:grid-cols-2">
              <section className="hud-panel p-5 space-y-3">
                <h2 className="font-display text-base font-bold text-white flex items-center gap-2">
                  <Award className="h-4 w-4 text-amber-400" /> Achievements
                </h2>
                <div className="space-y-2.5">
                  {data.achievements.map((a) => (
                    <div
                      key={a.code}
                      className={`rounded-lg border p-3 flex items-center justify-between ${
                        a.unlocked
                          ? 'border-emerald-500/40 bg-emerald-950/20'
                          : 'border-slate-800 bg-slate-950/60 opacity-65'
                      }`}
                    >
                      <div>
                        <div className="font-semibold text-sm text-white">{a.name}</div>
                        <div className="text-xs text-slate-400">{a.description}</div>
                      </div>
                      {a.unlocked ? (
                        <CheckCircle2 className="h-5 w-5 text-emerald-400 shrink-0" />
                      ) : (
                        <Trophy className="h-4 w-4 text-slate-600 shrink-0" />
                      )}
                    </div>
                  ))}
                </div>
              </section>

              <section className="hud-panel p-5 space-y-3">
                <h2 className="font-display text-base font-bold text-white flex items-center gap-2">
                  <History className="h-4 w-4 text-cyan-400" /> Recent Mission Logs
                </h2>
                {data.recent_missions.length === 0 ? (
                  <p className="text-sm text-slate-400 py-6 text-center">
                    No completed missions recorded yet.
                  </p>
                ) : (
                  <div className="space-y-2">
                    {data.recent_missions.map((m) => (
                      <div
                        key={m.mission_id + m.recorded_at}
                        className="rounded-lg border border-slate-800 bg-slate-950/70 p-3 flex items-center justify-between text-xs"
                      >
                        <div>
                          <div className="font-semibold text-white">{m.title}</div>
                          <div className="font-mono text-slate-400 uppercase mt-0.5">
                            {m.mode} · {m.role.replace('_', ' ')} · {m.completion_time_secs}s
                          </div>
                        </div>
                        <div className="text-right font-mono">
                          <div
                            className={
                              m.outcome === 'victory' ? 'text-emerald-400' : 'text-red-400'
                            }
                          >
                            {m.outcome.toUpperCase()}
                          </div>
                          <div className="text-cyan-300 font-bold">{m.score} pts</div>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            </div>
          </>
        )}
      </main>
    </div>
  );
}
