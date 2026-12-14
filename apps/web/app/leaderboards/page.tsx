'use client';

import { useEffect, useState } from 'react';
import { Trophy } from 'lucide-react';
import type { GameMode, LeaderboardEntryView } from '@shared/types/index';
import { Navbar } from '@/components/Navbar';
import { api } from '@/lib/api';

export default function LeaderboardsPage() {
  const [mode, setMode] = useState<GameMode>('cooperative');
  const [entries, setEntries] = useState<LeaderboardEntryView[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    setLoading(true);
    api
      .getLeaderboards(mode)
      .then((res) => setEntries(res.entries))
      .catch(() => setEntries([]))
      .finally(() => setLoading(false));
  }, [mode]);

  return (
    <div className="min-h-screen flex flex-col">
      <Navbar />
      <main className="mx-auto w-full max-w-5xl flex-1 px-4 py-8 sm:px-6 space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="font-display text-2xl sm:text-3xl font-bold text-white flex items-center gap-2.5">
              <Trophy className="h-7 w-7 text-amber-400" /> FLEET LEADERBOARDS
            </h1>
            <p className="text-sm text-slate-400">
              Top crews ranked by authoritative server score and completion speed.
            </p>
          </div>

          <div className="flex gap-1.5 rounded-lg border border-slate-800 bg-slate-950 p-1">
            {(['cooperative', 'survival', 'daily'] as GameMode[]).map((m) => (
              <button
                key={m}
                onClick={() => setMode(m)}
                className={`rounded-md px-3 py-1.5 font-mono text-xs uppercase transition ${
                  mode === m
                    ? 'bg-cyan-500 text-slate-950 font-bold'
                    : 'text-slate-300 hover:text-white'
                }`}
              >
                {m}
              </button>
            ))}
          </div>
        </div>

        <div className="hud-panel overflow-hidden">
          {loading ? (
            <div className="p-8 text-center text-sm text-slate-400">Loading rankings...</div>
          ) : entries.length === 0 ? (
            <div className="p-8 text-center text-sm text-slate-400">
              No completed missions logged for {mode} mode yet. Be the first crew on the board!
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-cyan-500/20 bg-slate-950/80 font-mono text-xs text-cyan-300 uppercase">
                  <tr>
                    <th className="px-4 py-3">Rank</th>
                    <th className="px-4 py-3">Crew Member</th>
                    <th className="px-4 py-3">Score</th>
                    <th className="px-4 py-3">Time</th>
                    <th className="px-4 py-3">Wave</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {entries.map((e) => (
                    <tr key={`${e.user_id}-${e.rank}`} className="hover:bg-slate-900/40">
                      <td className="px-4 py-3 font-mono font-bold text-amber-300">#{e.rank}</td>
                      <td className="px-4 py-3 font-semibold text-white">{e.username}</td>
                      <td className="px-4 py-3 font-mono text-cyan-300">{e.score}</td>
                      <td className="px-4 py-3 font-mono text-slate-300">
                        {e.completion_time_secs}s
                      </td>
                      <td className="px-4 py-3 font-mono text-slate-400">{e.wave_reached}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </main>
    </div>
  );
}
