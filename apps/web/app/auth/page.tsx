'use client';

import { Suspense, useState } from 'react';
import { useRouter, useSearchParams } from 'next/navigation';
import { KeyRound, ShieldCheck, UserPlus, Users } from 'lucide-react';
import { GuestAuthSchema, LoginSchema, RegisterSchema } from '@shared/schemas/index';
import { Navbar } from '@/components/Navbar';
import { api, setAuthSession } from '@/lib/api';

function AuthFormInner() {
  const router = useRouter();
  const params = useSearchParams();
  const initialMode =
    params.get('mode') === 'register'
      ? 'register'
      : params.get('mode') === 'guest'
        ? 'guest'
        : 'login';

  const [tab, setTab] = useState<'login' | 'register' | 'guest'>(initialMode);
  const [username, setUsername] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [guestName, setGuestName] = useState('');
  const [loginId, setLoginId] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setSubmitting(true);
    try {
      if (tab === 'login') {
        const parsed = LoginSchema.parse({ username_or_email: loginId, password });
        const auth = await api.login(parsed);
        setAuthSession(auth);
      } else if (tab === 'register') {
        const parsed = RegisterSchema.parse({ username, email, password });
        const auth = await api.register(parsed);
        setAuthSession(auth);
      } else {
        const parsed = GuestAuthSchema.parse({ username: guestName });
        const auth = await api.guest(parsed);
        setAuthSession(auth);
      }
      const next = params.get('next') || '/lobby';
      router.push(next);
    } catch (err) {
      if (err instanceof Error) {
        setError(err.message);
      } else {
        setError('Authentication failed');
      }
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="mx-auto max-w-md px-4 py-12">
      <div className="hud-panel p-6 sm:p-8 space-y-6">
        <div className="text-center space-y-1">
          <h1 className="font-display text-2xl font-bold text-white">CREW AUTHORIZATION</h1>
          <p className="text-xs font-mono text-slate-400">
            Register, sign in, or board immediately as a guest crew member.
          </p>
        </div>

        <div className="grid grid-cols-3 gap-1.5 rounded-lg bg-slate-950/80 p-1 border border-slate-800">
          {[
            { id: 'login', label: 'Sign In', icon: KeyRound },
            { id: 'register', label: 'Register', icon: UserPlus },
            { id: 'guest', label: 'Guest', icon: Users },
          ].map((t) => {
            const Icon = t.icon;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => {
                  setTab(t.id as 'login' | 'register' | 'guest');
                  setError(null);
                }}
                className={`flex items-center justify-center gap-1.5 rounded-md py-2 text-xs font-semibold transition ${
                  tab === t.id
                    ? 'bg-cyan-500 text-slate-950'
                    : 'text-slate-400 hover:text-white'
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {t.label}
              </button>
            );
          })}
        </div>

        {error && (
          <div className="rounded-lg border border-red-500/50 bg-red-950/40 px-3.5 py-2.5 text-xs text-red-200">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
          {tab === 'login' && (
            <>
              <div>
                <label className="block text-xs font-mono text-slate-300 mb-1">
                  Callsign or Email
                </label>
                <input
                  type="text"
                  required
                  value={loginId}
                  onChange={(e) => setLoginId(e.target.value)}
                  placeholder="commander_nova"
                  className="input-sci"
                />
              </div>
              <div>
                <label className="block text-xs font-mono text-slate-300 mb-1">Password</label>
                <input
                  type="password"
                  required
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="••••••••"
                  className="input-sci"
                />
              </div>
            </>
          )}

          {tab === 'register' && (
            <>
              <div>
                <label className="block text-xs font-mono text-slate-300 mb-1">Callsign</label>
                <input
                  type="text"
                  required
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder="commander_nova"
                  className="input-sci"
                />
              </div>
              <div>
                <label className="block text-xs font-mono text-slate-300 mb-1">Email</label>
                <input
                  type="email"
                  required
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  placeholder="nova@aetheris.space"
                  className="input-sci"
                />
              </div>
              <div>
                <label className="block text-xs font-mono text-slate-300 mb-1">
                  Password (min 8 chars)
                </label>
                <input
                  type="password"
                  required
                  minLength={8}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="••••••••"
                  className="input-sci"
                />
              </div>
            </>
          )}

          {tab === 'guest' && (
            <div>
              <label className="block text-xs font-mono text-slate-300 mb-1">
                Temporary Callsign
              </label>
              <input
                type="text"
                required
                value={guestName}
                onChange={(e) => setGuestName(e.target.value)}
                placeholder="Cadet_Vega"
                className="input-sci"
              />
              <p className="mt-1.5 text-[11px] text-slate-400">
                Guests can create and join rooms immediately. Register anytime to track persistent XP.
              </p>
            </div>
          )}

          <button type="submit" disabled={submitting} className="btn-cyan w-full py-2.5">
            <ShieldCheck className="h-4 w-4" />
            {submitting
              ? 'Authenticating...'
              : tab === 'login'
                ? 'Authorize & Enter Lobby'
                : tab === 'register'
                  ? 'Create Crew Account'
                  : 'Board as Guest'}
          </button>
        </form>
      </div>
    </div>
  );
}

export default function AuthPage() {
  return (
    <div className="min-h-screen flex flex-col">
      <Navbar />
      <main className="flex-1">
        <Suspense fallback={<div className="p-12 text-center text-slate-400">Loading...</div>}>
          <AuthFormInner />
        </Suspense>
      </main>
    </div>
  );
}
