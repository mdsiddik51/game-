'use client';

import { useEffect, useState } from 'react';
import { useRouter } from 'next/navigation';
import { Calendar, Play, Trophy } from 'lucide-react';
import type { LeaderboardEntryView } from '@shared/types/index';
import { Navbar } from '@/components/Navbar';
import { useAuth } from '@/hooks/useAuth';
import { api } from '@/lib/api';

export default function DailyChallengePage() {
  const router = useRouter();
  const { user } = useAuth();
  const [challenge, setChallenge] = useState<{
    id: string;
    date: string;
    title: string;
    story: string;
    difficulty: number;
    ai_generated: boolean;
  } | null>(null);
  const [leaderboard, setLeaderboard] = useState<LeaderboardEntryView[]>([]);
  const [launching, setLaunching] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getDailyChallenge()
      .then((res) => {
        setChallenge(res.challenge);
        setLeaderboard(res.leaderboard);
      })
      .catch((err) => setError(err instanceof Error ? err.message : 'Failed to load daily mission'));
  }, []);

  async function handleLaunchDaily() {
    if (!user) {
      router.push('/auth?mode=guest&next=/daily');
      return;
    }
    setLaunching(true);
    setError(null);
    try {
      const snap = await api.createRoom({
        room_name: `Daily Challenge ${challenge?.date ?? ''}`.trim(),
        mode: 'daily',
        max_players: 5,
      });
      router.push(`/room/${snap.room_code}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Could not create daily room');
      setLaunching(false);
    }
  }

  return (
    <div className="min-h-screen flex flex-col">
      <Navbar />
      <main className="mx-auto w-full max-w-5xl flex-1 px-4 py-8 sm:px-6 space-y-6">
        <div className="flex items-center gap-2.5">
          <Calendar className="h-7 w-7 text-cyan-400" />
          <h1 className="font-display text-2xl sm:text-3xl font-bold text-white">
            DAILY FLEET CHALLENGE
          </h1>
        </div>

        {error && <div className="hud-panel-alert p-4 text-sm text-red-200">{error}</div>}

        {challenge && (
          <div className="hud-panel p-6 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-mono text-xs uppercase text-cyan-300">
                SHARED SEED // {challenge.date} · DIFFICULTY {challenge.difficulty}/5
              </span>
              <button
                onClick={() => void handleLaunchDaily()}
                disabled={launching}
                className="btn-cyan"
              >
                <Play className="h-4 w-4" />
                {launching ? 'Deploying Vessel...' : 'Launch Daily Challenge Room'}
              </button>
            </div>
            <h2 className="font-display text-xl font-bold text-white">{challenge.title}</h2>
            <p className="text-sm text-slate-300 leading-relaxed">{challenge.story}</p>
          </div>
        )}

        <section className="hud-panel p-6 space-y-4">
          <h3 className="font-display text-lg font-bold text-white flex items-center gap-2">
            <Trophy className="h-5 w-5 text-amber-400" /> Daily Rankings
          </h3>
          {leaderboard.length === 0 ? (
            <p className="text-sm text-slate-400">
              No teams have cleared today&apos;s Daily Challenge yet.
            </p>
          ) : (
            <div className="space-y-2">
              {leaderboard.map((e) => (
                <div
                  key={`${e.user_id}-${e.rank}`}
                  className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-950/70 px-4 py-2.5 text-sm"
                >
                  <div className="flex items-center gap-3">
                    <span className="font-mono font-bold text-amber-300">#{e.rank}</span>
                    <span className="font-semibold text-white">{e.username}</span>
                  </div>
                  <div className="font-mono text-xs text-cyan-300">
                    {e.score} pts · {e.completion_time_secs}s
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      </main>
    </div>
  );
}
