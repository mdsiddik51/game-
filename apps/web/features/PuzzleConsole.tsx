'use client';

import { useEffect, useState } from 'react';
import { CheckCircle2, Cpu, HelpCircle, Lock, Send, Sparkles, Users } from 'lucide-react';
import type { PuzzlePublicView, ShipRoomId } from '@shared/types/index';

interface PuzzleConsoleProps {
  puzzle: PuzzlePublicView | null;
  playerRoom: ShipRoomId;
  myUserId: string;
  hintsRemaining: number;
  feedback: { puzzleId: string; feedback: string; accepted?: boolean } | null;
  onMoveToRoom: (room: ShipRoomId) => void;
  onSubmit: (puzzleId: string, answer: unknown) => void;
  onInteract: (puzzleId: string, action: 'sync_hold' | 'sync_release') => void;
  onRequestHint: (puzzleId: string) => void;
}

export function PuzzleConsole({
  puzzle,
  playerRoom,
  myUserId,
  hintsRemaining,
  feedback,
  onMoveToRoom,
  onSubmit,
  onInteract,
  onRequestHint,
}: PuzzleConsoleProps) {
  const [switches, setSwitches] = useState<boolean[]>([false, false, false, false]);
  const [code, setCode] = useState('');
  const [valves, setValves] = useState<[number, number, number]>([40, 30, 30]);
  const [freq, setFreq] = useState(400);
  const [modulation, setModulation] = useState('AM');
  const [phase, setPhase] = useState(0);
  const [nodeSeq, setNodeSeq] = useState<string[]>([]);
  const [patternA, setPatternA] = useState('');
  const [patternB, setPatternB] = useState('');
  const [confirmWord, setConfirmWord] = useState('');

  useEffect(() => {
    setSwitches([false, false, false, false]);
    setCode('');
    setValves([40, 30, 30]);
    setFreq(400);
    setModulation('AM');
    setPhase(0);
    setNodeSeq([]);
    setPatternA('');
    setPatternB('');
    setConfirmWord('');
  }, [puzzle?.id]);

  if (!puzzle) {
    return (
      <div className="hud-panel p-5 text-center text-sm text-slate-400">
        <Cpu className="mx-auto mb-2 h-6 w-6 text-cyan-400/70" />
        Select a glowing console on the spaceship deck or mission objectives to operate it.
      </div>
    );
  }

  const inCorrectRoom = playerRoom === puzzle.ship_room;
  const isSolved = puzzle.status === 'solved';
  const cfg = puzzle.public_config as Record<string, unknown>;
  const isHoldingSync = puzzle.synced_players.includes(myUserId);
  const activeFeedback = feedback?.puzzleId === puzzle.id ? feedback : null;

  return (
    <div className="hud-panel p-4 sm:p-5 space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <div className="flex items-center gap-2">
            <span className="rounded bg-cyan-500/15 px-2 py-0.5 font-mono text-[11px] uppercase text-cyan-300">
              {puzzle.ship_room.replace('_', ' ')}
            </span>
            {isSolved ? (
              <span className="inline-flex items-center gap-1 rounded bg-emerald-500/20 px-2 py-0.5 font-mono text-[11px] text-emerald-300">
                <CheckCircle2 className="h-3 w-3" /> STABILIZED
              </span>
            ) : (
              <span className="rounded bg-amber-500/20 px-2 py-0.5 font-mono text-[11px] text-amber-300">
                ATTEMPTS {puzzle.attempts}/{puzzle.max_attempts}
              </span>
            )}
          </div>
          <h3 className="mt-1.5 font-display text-base font-bold text-white">{puzzle.title}</h3>
          <p className="text-xs text-slate-300 mt-0.5">{puzzle.description}</p>
        </div>

        <button
          type="button"
          disabled={hintsRemaining <= 0 || isSolved}
          onClick={() => onRequestHint(puzzle.id)}
          className="btn-outline !px-2.5 !py-1.5 text-xs"
        >
          <Sparkles className="h-3.5 w-3.5 text-cyan-400" />
          AI Hint ({hintsRemaining})
        </button>
      </div>

      {!inCorrectRoom && !isSolved && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-500/40 bg-amber-950/30 p-3 text-xs text-amber-200">
          <span className="flex items-center gap-2">
            <Lock className="h-4 w-4 text-amber-400" />
            Move to <strong>{puzzle.ship_room.replace('_', ' ')}</strong> to operate this terminal.
          </span>
          <button
            type="button"
            onClick={() => onMoveToRoom(puzzle.ship_room)}
            className="rounded bg-amber-400 px-2.5 py-1 font-semibold text-slate-950 hover:bg-amber-300"
          >
            Walk There
          </button>
        </div>
      )}

      {activeFeedback && (
        <div
          className={`rounded-lg border px-3 py-2 text-xs ${
            activeFeedback.accepted
              ? 'border-emerald-500/50 bg-emerald-950/40 text-emerald-200'
              : 'border-red-500/50 bg-red-950/40 text-red-200'
          }`}
        >
          {activeFeedback.feedback}
        </div>
      )}

      {!isSolved && (
        <div className="space-y-3">
          {puzzle.kind === 'electrical_circuit' && (
            <div className="space-y-3">
              <div className="text-xs font-mono text-cyan-300">
                Target Bus Load: <span className="text-white font-bold">{String(cfg.target_amps ?? 0)}A</span>
              </div>
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                {((cfg.breakers as Array<{ id: string; amps: number }>) || []).map((b, i) => (
                  <button
                    key={b.id}
                    type="button"
                    onClick={() =>
                      setSwitches((prev) => prev.map((v, idx) => (idx === i ? !v : v)))
                    }
                    className={`rounded-lg border p-2.5 font-mono text-xs transition ${
                      switches[i]
                        ? 'border-cyan-400 bg-cyan-500/20 text-white'
                        : 'border-slate-700 bg-slate-900/70 text-slate-400'
                    }`}
                  >
                    <div className="font-bold">Breaker {b.id}</div>
                    <div>{b.amps}A · {switches[i] ? 'ON' : 'OFF'}</div>
                  </button>
                ))}
              </div>
              <button
                type="button"
                disabled={!inCorrectRoom}
                onClick={() => onSubmit(puzzle.id, { switches })}
                className="btn-cyan w-full"
              >
                <Send className="h-4 w-4" /> Engage Breakers
              </button>
            </div>
          )}

          {puzzle.kind === 'password_decoding' && (
            <div className="space-y-2.5">
              <input
                type="text"
                maxLength={8}
                placeholder="Enter 4-digit override code..."
                value={code}
                onChange={(e) => setCode(e.target.value)}
                className="input-sci font-mono tracking-widest uppercase"
              />
              <button
                type="button"
                disabled={!inCorrectRoom || code.trim().length === 0}
                onClick={() => onSubmit(puzzle.id, { code })}
                className="btn-cyan w-full"
              >
                Transmit Override Code
              </button>
            </div>
          )}

          {puzzle.kind === 'oxygen_distribution' && (
            <div className="space-y-3">
              {['Command Center', 'Engineering', 'Laboratory'].map((sec, idx) => (
                <div key={sec} className="space-y-1">
                  <div className="flex justify-between text-xs font-mono">
                    <span className="text-slate-300">{sec}</span>
                    <span className="text-cyan-300">{valves[idx]}%</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    step={5}
                    value={valves[idx]}
                    onChange={(e) => {
                      const val = Number(e.target.value);
                      setValves((prev) => {
                        const next = [...prev] as [number, number, number];
                        next[idx] = val;
                        return next;
                      });
                    }}
                    className="w-full accent-cyan-400"
                  />
                </div>
              ))}
              <div className="text-xs font-mono text-slate-400">
                Total Allocation:{' '}
                <span
                  className={
                    valves[0] + valves[1] + valves[2] === 100
                      ? 'text-emerald-400'
                      : 'text-red-400'
                  }
                >
                  {valves[0] + valves[1] + valves[2]}%
                </span>{' '}
                (Must equal 100%)
              </div>
              <button
                type="button"
                disabled={!inCorrectRoom}
                onClick={() => onSubmit(puzzle.id, { valves })}
                className="btn-cyan w-full"
              >
                Lock O2 Valves
              </button>
            </div>
          )}

          {puzzle.kind === 'signal_frequency' && (
            <div className="space-y-3">
              <div>
                <label className="text-xs font-mono text-slate-400">
                  Carrier Frequency (MHz): <span className="text-cyan-300">{freq} MHz</span>
                </label>
                <div className="mt-1 flex gap-2">
                  <input
                    type="range"
                    min={100}
                    max={999}
                    value={freq}
                    onChange={(e) => setFreq(Number(e.target.value))}
                    className="flex-1 accent-cyan-400"
                  />
                  <input
                    type="number"
                    min={100}
                    max={999}
                    value={freq}
                    onChange={(e) => setFreq(Number(e.target.value))}
                    className="input-sci !w-24 font-mono"
                  />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="text-xs font-mono text-slate-400">Modulation</label>
                  <select
                    value={modulation}
                    onChange={(e) => setModulation(e.target.value)}
                    className="input-sci mt-1 font-mono"
                  >
                    <option value="AM">AM</option>
                    <option value="FM">FM</option>
                    <option value="QAM">QAM</option>
                  </select>
                </div>
                <div>
                  <label className="text-xs font-mono text-slate-400">Phase (deg)</label>
                  <select
                    value={phase}
                    onChange={(e) => setPhase(Number(e.target.value))}
                    className="input-sci mt-1 font-mono"
                  >
                    {[0, 90, 180, 270].map((p) => (
                      <option key={p} value={p}>
                        {p}°
                      </option>
                    ))}
                  </select>
                </div>
              </div>
              <button
                type="button"
                disabled={!inCorrectRoom}
                onClick={() => onSubmit(puzzle.id, { frequency: freq, modulation, phase })}
                className="btn-cyan w-full"
              >
                Calibrate Subspace Dish
              </button>
            </div>
          )}

          {puzzle.kind === 'emergency_power' && (
            <div className="space-y-3">
              <div className="text-xs font-mono text-slate-300">
                Order: <span className="text-cyan-300">{nodeSeq.join(' -> ') || 'Select nodes in order'}</span>
              </div>
              <div className="grid grid-cols-4 gap-2">
                {['N1', 'N2', 'N3', 'N4'].map((n) => (
                  <button
                    key={n}
                    type="button"
                    disabled={nodeSeq.includes(n)}
                    onClick={() => setNodeSeq((prev) => [...prev, n])}
                    className="rounded-lg border border-cyan-500/40 bg-slate-900 py-2 font-mono text-xs text-cyan-200 hover:bg-cyan-500/20 disabled:opacity-40"
                  >
                    {n}
                  </button>
                ))}
              </div>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => setNodeSeq([])}
                  className="btn-outline flex-1 text-xs"
                >
                  Reset
                </button>
                <button
                  type="button"
                  disabled={!inCorrectRoom || nodeSeq.length !== 4}
                  onClick={() => onSubmit(puzzle.id, { sequence: nodeSeq })}
                  className="btn-cyan flex-1"
                >
                  Ignite Reactor
                </button>
              </div>
            </div>
          )}

          {puzzle.kind === 'scientific_pattern' && (
            <div className="space-y-3">
              <div className="rounded-lg border border-slate-700 bg-slate-950/70 p-2.5 font-mono text-xs text-cyan-200">
                Telemetry Series: {JSON.stringify(cfg.sequence ?? [])} → [ ? , ? ]
              </div>
              <div className="grid grid-cols-2 gap-2">
                <input
                  type="number"
                  placeholder="Next Value 1 (+bias)"
                  value={patternA}
                  onChange={(e) => setPatternA(e.target.value)}
                  className="input-sci font-mono"
                />
                <input
                  type="number"
                  placeholder="Next Value 2 (+bias)"
                  value={patternB}
                  onChange={(e) => setPatternB(e.target.value)}
                  className="input-sci font-mono"
                />
              </div>
              <button
                type="button"
                disabled={!inCorrectRoom || !patternA || !patternB}
                onClick={() =>
                  onSubmit(puzzle.id, { values: [Number(patternA), Number(patternB)] })
                }
                className="btn-cyan w-full"
              >
                Submit Calibrated Sequence
              </button>
            </div>
          )}

          {puzzle.kind === 'panel_sync' && (
            <div className="space-y-3">
              <div className="flex items-center justify-between rounded-lg border border-cyan-500/30 bg-slate-950/80 p-3 text-xs">
                <span className="flex items-center gap-2 text-slate-300">
                  <Users className="h-4 w-4 text-cyan-400" />
                  Crew Holding Sync:
                </span>
                <span className="font-mono font-bold text-cyan-300">
                  {puzzle.synced_players.length} / {String(cfg.required_syncs ?? 2)}
                </span>
              </div>
              <button
                type="button"
                onClick={() =>
                  onInteract(puzzle.id, isHoldingSync ? 'sync_release' : 'sync_hold')
                }
                className={`w-full rounded-lg border py-2.5 text-xs font-bold uppercase tracking-wider transition ${
                  isHoldingSync
                    ? 'border-emerald-400 bg-emerald-500/20 text-emerald-200'
                    : 'border-cyan-400 bg-cyan-500/10 text-cyan-200 hover:bg-cyan-500/20'
                }`}
              >
                {isHoldingSync ? 'Holding Sync Lock (Click to Release)' : 'Hold Panel Sync Lock'}
              </button>
              <div className="flex gap-2">
                <input
                  type="text"
                  placeholder="Captain Launch Word..."
                  value={confirmWord}
                  onChange={(e) => setConfirmWord(e.target.value)}
                  className="input-sci font-mono uppercase"
                />
                <button
                  type="button"
                  disabled={!inCorrectRoom || !confirmWord.trim()}
                  onClick={() => onSubmit(puzzle.id, { confirm_word: confirmWord })}
                  className="btn-cyan shrink-0"
                >
                  Execute
                </button>
              </div>
            </div>
          )}
        </div>
      )}

      <div className="flex items-center gap-1.5 text-[11px] text-slate-400">
        <HelpCircle className="h-3.5 w-3.5 text-cyan-400/70" />
        Allowed Specialists: {puzzle.allowed_roles.map((r) => r.replace('_', ' ')).join(', ')}
      </div>
    </div>
  );
}
