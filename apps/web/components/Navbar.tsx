'use client';

import Link from 'next/link';
import { usePathname, useRouter } from 'next/navigation';
import { useEffect, useState } from 'react';
import {
  Calendar,
  Cpu,
  LogOut,
  Menu,
  Radio,
  Shield,
  Trophy,
  User,
  Users,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import { useAuth } from '@/hooks/useAuth';
import { api } from '@/lib/api';
import { isSoundMuted, playSound, setSoundMuted } from '@/lib/sound';

export function Navbar() {
  const pathname = usePathname();
  const router = useRouter();
  const { user, logout } = useAuth();
  const [mobileOpen, setMobileOpen] = useState(false);
  const [muted, setMuted] = useState(false);
  const [aiStatus, setAiStatus] = useState<{
    ollama_available: boolean;
    ollama_model: string;
  } | null>(null);

  useEffect(() => {
    setMuted(isSoundMuted());
    api
      .health()
      .then((h) =>
        setAiStatus({
          ollama_available: h.ollama_available,
          ollama_model: h.ollama_model,
        })
      )
      .catch(() => {});
  }, []);

  function toggleMute() {
    const next = !muted;
    setMuted(next);
    setSoundMuted(next);
    if (!next) playSound('click');
  }

  const navItems = [
    { href: '/lobby', label: 'Mission Lobby', icon: Users },
    { href: '/daily', label: 'Daily Challenge', icon: Calendar },
    { href: '/leaderboards', label: 'Leaderboards', icon: Trophy },
    { href: '/profile', label: 'Profile', icon: User },
  ];

  return (
    <header className="sticky top-0 z-40 border-b border-cyan-500/20 bg-[#030712]/90 backdrop-blur-md">
      <div className="mx-auto flex max-w-7xl items-center justify-between px-4 py-3 sm:px-6">
        <Link href="/" className="flex items-center gap-2.5 group">
          <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-cyan-400/40 bg-cyan-500/10 text-cyan-400 shadow-[0_0_15px_rgba(6,182,212,0.25)] group-hover:bg-cyan-500/20 transition">
            <Radio className="h-5 w-5" />
          </div>
          <div>
            <span className="font-display text-base font-bold tracking-widest text-white">
              SIGNAL <span className="text-cyan-400">LOST</span>
            </span>
            <p className="hidden text-[10px] font-mono uppercase tracking-widest text-slate-400 sm:block">
              USCSS AETHERIS // LINK-01
            </p>
          </div>
        </Link>

        <nav className="hidden items-center gap-1 md:flex">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = pathname === item.href;
            return (
              <Link
                key={item.href}
                href={item.href}
                className={`flex items-center gap-2 rounded-lg px-3 py-2 text-sm font-medium transition ${
                  active
                    ? 'bg-cyan-500/15 text-cyan-300 border border-cyan-500/40'
                    : 'text-slate-300 hover:bg-slate-800/60 hover:text-white'
                }`}
              >
                <Icon className="h-4 w-4" />
                {item.label}
              </Link>
            );
          })}
        </nav>

        <div className="hidden items-center gap-2.5 md:flex">
          {aiStatus && (
            <span
              title={
                aiStatus.ollama_available
                  ? `Local Ollama active (${aiStatus.ollama_model})`
                  : 'Local Ollama unavailable — procedural mission generator active'
              }
              className={`inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] font-mono ${
                aiStatus.ollama_available
                  ? 'border-emerald-500/35 bg-emerald-950/30 text-emerald-300'
                  : 'border-amber-500/35 bg-amber-950/30 text-amber-300'
              }`}
            >
              <Cpu className="h-3.5 w-3.5" />
              {aiStatus.ollama_available ? `OLLAMA (${aiStatus.ollama_model})` : 'PROCEDURAL MODE'}
            </span>
          )}
          <button
            type="button"
            onClick={toggleMute}
            className="rounded-lg border border-slate-700/80 bg-slate-900/70 p-2 text-slate-300 hover:border-cyan-400 hover:text-cyan-300"
            title={muted ? 'Unmute game audio' : 'Mute game audio'}
            aria-label={muted ? 'Unmute game audio' : 'Mute game audio'}
          >
            {muted ? <VolumeX className="h-4 w-4 text-slate-400" /> : <Volume2 className="h-4 w-4 text-cyan-400" />}
          </button>
          {user ? (
            <>
              <div className="flex items-center gap-2 rounded-lg border border-slate-700/80 bg-slate-900/70 px-3 py-1.5 text-xs">
                <Shield className="h-3.5 w-3.5 text-cyan-400" />
                <span className="font-mono font-semibold text-slate-100">
                  {user.username}
                </span>
                {user.is_guest && (
                  <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-mono text-amber-300">
                    GUEST
                  </span>
                )}
              </div>
              <button
                onClick={() => {
                  logout();
                  router.push('/auth');
                }}
                className="btn-outline !px-3 !py-1.5 text-xs"
                title="Sign out"
              >
                <LogOut className="h-3.5 w-3.5" />
                Sign Out
              </button>
            </>
          ) : (
            <Link href="/auth" className="btn-cyan !py-2">
              Crew Access
            </Link>
          )}
        </div>

        <button
          onClick={() => setMobileOpen((v) => !v)}
          className="rounded-lg border border-slate-700 p-2 text-slate-300 md:hidden"
          aria-label="Toggle menu"
        >
          {mobileOpen ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
        </button>
      </div>

      {mobileOpen && (
        <div className="border-t border-cyan-500/20 bg-[#050b18] px-4 py-3 space-y-2 md:hidden">
          {navItems.map((item) => {
            const Icon = item.icon;
            return (
              <Link
                key={item.href}
                href={item.href}
                onClick={() => setMobileOpen(false)}
                className="flex items-center gap-2.5 rounded-lg px-3 py-2 text-sm text-slate-200 hover:bg-slate-800/70"
              >
                <Icon className="h-4 w-4 text-cyan-400" />
                {item.label}
              </Link>
            );
          })}
          <div className="pt-2 border-t border-slate-800 flex items-center justify-between">
            {user ? (
              <>
                <span className="font-mono text-xs text-cyan-300">{user.username}</span>
                <button
                  onClick={() => {
                    logout();
                    setMobileOpen(false);
                    router.push('/auth');
                  }}
                  className="btn-outline !py-1.5 text-xs"
                >
                  Sign Out
                </button>
              </>
            ) : (
              <Link
                href="/auth"
                onClick={() => setMobileOpen(false)}
                className="btn-cyan w-full"
              >
                Crew Access / Guest Entry
              </Link>
            )}
          </div>
        </div>
      )}
    </header>
  );
}
