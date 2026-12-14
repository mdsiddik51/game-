'use client';

import Link from 'next/link';
import {
  Activity,
  Cpu,
  Radio,
  ShieldAlert,
  Sparkles,
  Users,
  Zap,
} from 'lucide-react';
import { Navbar } from '@/components/Navbar';

export default function LandingPage() {
  return (
    <div className="min-h-screen flex flex-col">
      <Navbar />

      <main className="flex-1">
        {/* Hero Section */}
        <section className="relative overflow-hidden border-b border-cyan-500/20 px-4 py-16 sm:px-6 sm:py-24">
          <div className="mx-auto max-w-6xl grid gap-12 lg:grid-cols-2 lg:items-center">
            <div className="space-y-6">
              <div className="inline-flex items-center gap-2 rounded-full border border-cyan-400/35 bg-cyan-500/10 px-3.5 py-1 text-xs font-mono uppercase tracking-widest text-cyan-300">
                <Radio className="h-3.5 w-3.5 animate-pulse" />
                Distress Beacon Active · 3–5 Player Co-op
              </div>

              <h1 className="font-display text-4xl font-extrabold tracking-tight text-white sm:text-6xl">
                SIGNAL <span className="text-cyan-400">LOST</span>
              </h1>

              <p className="font-display text-lg tracking-wide text-cyan-200 sm:text-xl">
                Your crew. Your mission. Your survival.
              </p>

              <p className="max-w-xl text-base leading-relaxed text-slate-300">
                Trapped aboard the crippled starship <span className="text-white font-semibold">USCSS Aetheris</span>,
                every crew member receives secret role intelligence. Communicate across decks, repair
                failing subsystems, decode AI-directed anomalies, and restore the rescue signal before
                oxygen runs out.
              </p>

              <div className="flex flex-wrap gap-3 pt-2">
                <Link href="/lobby" className="btn-cyan px-6 py-3 text-base">
                  Enter Mission Lobby
                </Link>
                <Link href="/auth?mode=guest" className="btn-outline px-6 py-3 text-base">
                  Quick Guest Entry
                </Link>
                <Link href="/daily" className="btn-outline px-5 py-3 text-base">
                  Daily Challenge
                </Link>
              </div>
            </div>

            {/* Atmospheric Ship Telemetry Card */}
            <div className="hud-panel p-6 space-y-5 relative">
              <div className="flex items-center justify-between border-b border-cyan-500/20 pb-3">
                <span className="font-mono text-xs uppercase tracking-widest text-cyan-300">
                  AETHERIS // LIVE TELEMETRY PREVIEW
                </span>
                <span className="inline-flex items-center gap-1.5 rounded bg-red-500/20 px-2 py-0.5 font-mono text-[11px] text-red-300">
                  <ShieldAlert className="h-3.5 w-3.5" /> CRITICAL
                </span>
              </div>

              <div className="grid grid-cols-2 gap-3">
                {[
                  { label: 'OXYGEN RESERVES', value: '68%', color: 'text-cyan-300' },
                  { label: 'REACTOR BUS', value: '74%', color: 'text-amber-300' },
                  { label: 'HULL INTEGRITY', value: '82%', color: 'text-emerald-300' },
                  { label: 'DISTRESS SIGNAL', value: '20%', color: 'text-red-400' },
                ].map((stat) => (
                  <div
                    key={stat.label}
                    className="rounded-lg border border-slate-800 bg-slate-950/70 p-3"
                  >
                    <div className="font-mono text-[10px] text-slate-400">{stat.label}</div>
                    <div className={`mt-1 font-display text-2xl font-bold ${stat.color}`}>
                      {stat.value}
                    </div>
                  </div>
                ))}
              </div>

              <div className="rounded-lg border border-cyan-500/25 bg-slate-950/80 p-3.5 font-mono text-xs text-slate-300 space-y-1.5">
                <div className="text-cyan-400 font-semibold">[PRIVATE INTEL — CAPTAIN]</div>
                <p>
                  &ldquo;Breaker B shows a melted plasma coil. Tell Engineering to sum 22A without
                  engaging Breaker B.&rdquo;
                </p>
              </div>
            </div>
          </div>
        </section>

        {/* Core Pillars */}
        <section className="mx-auto max-w-6xl px-4 py-14 sm:px-6">
          <div className="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
            {[
              {
                icon: Users,
                title: 'Asymmetric Crew Roles',
                desc: 'Captain, Engineer, Scientist, Medic, and Communications Specialist each hold distinct intelligence and capabilities.',
              },
              {
                icon: Zap,
                title: 'Rust Authoritative Engine',
                desc: 'Per-room Tokio actor state, zero client trust, real-time Axum WebSockets, and PostgreSQL persistence.',
              },
              {
                icon: Sparkles,
                title: 'Gemini AI Mission Director',
                desc: 'Dynamic mission stories, NPC dialogue, mid-mission crises, and tactical hints with deterministic puzzle validation.',
              },
              {
                icon: Cpu,
                title: '7 Cooperative Puzzle Systems',
                desc: 'Circuit breakers, cipher overrides, O2 valve balancing, signal tuning, reactor ignition, patterns, and dual-key sync.',
              },
              {
                icon: Activity,
                title: '3 Survival Modes',
                desc: 'Cooperative 5-minute missions, escalating endless Survival waves, and daily shared fleet challenges.',
              },
              {
                icon: ShieldAlert,
                title: 'Play Anywhere',
                desc: 'Interactive Phaser 3 starship deck supporting keyboard WASD, mouse clicks, and mobile/tablet touch.',
              },
            ].map((feat) => {
              const Icon = feat.icon;
              return (
                <div key={feat.title} className="hud-panel p-5 space-y-2.5">
                  <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-cyan-500/15 text-cyan-400 border border-cyan-500/30">
                    <Icon className="h-5 w-5" />
                  </div>
                  <h2 className="font-display text-base font-bold text-white">{feat.title}</h2>
                  <p className="text-sm text-slate-400 leading-relaxed">{feat.desc}</p>
                </div>
              );
            })}
          </div>
        </section>
      </main>
    </div>
  );
}
