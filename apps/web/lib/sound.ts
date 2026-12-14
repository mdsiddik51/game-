'use client';

type SoundEffect = 'click' | 'success' | 'error' | 'alert' | 'victory' | 'defeat';

const MUTE_KEY = 'signal_lost_muted';
let audioCtx: AudioContext | null = null;

function getCtx(): AudioContext | null {
  if (typeof window === 'undefined') return null;
  const Ctx =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!Ctx) return null;
  if (!audioCtx) {
    audioCtx = new Ctx();
  }
  if (audioCtx.state === 'suspended') {
    void audioCtx.resume().catch(() => {});
  }
  return audioCtx;
}

export function isSoundMuted(): boolean {
  if (typeof window === 'undefined') return false;
  return localStorage.getItem(MUTE_KEY) === 'true';
}

export function setSoundMuted(muted: boolean): void {
  if (typeof window === 'undefined') return;
  localStorage.setItem(MUTE_KEY, muted ? 'true' : 'false');
}

function playTone(
  ctx: AudioContext,
  freq: number,
  duration: number,
  type: OscillatorType,
  gainVal: number,
  delay = 0
) {
  const start = ctx.currentTime + delay;
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(freq, start);
  gain.gain.setValueAtTime(0.001, start);
  gain.gain.exponentialRampToValueAtTime(gainVal, start + 0.015);
  gain.gain.exponentialRampToValueAtTime(0.0001, start + duration);
  osc.connect(gain);
  gain.connect(ctx.destination);
  osc.start(start);
  osc.stop(start + duration + 0.02);
}

export function playSound(effect: SoundEffect): void {
  if (isSoundMuted()) return;
  const ctx = getCtx();
  if (!ctx) return;

  switch (effect) {
    case 'click':
      playTone(ctx, 640, 0.06, 'sine', 0.06);
      break;
    case 'success':
      playTone(ctx, 523.25, 0.12, 'triangle', 0.1, 0);
      playTone(ctx, 659.25, 0.14, 'triangle', 0.1, 0.09);
      playTone(ctx, 783.99, 0.22, 'triangle', 0.11, 0.18);
      break;
    case 'error':
      playTone(ctx, 190, 0.16, 'sawtooth', 0.08, 0);
      playTone(ctx, 145, 0.2, 'sawtooth', 0.08, 0.12);
      break;
    case 'alert':
      playTone(ctx, 880, 0.14, 'square', 0.07, 0);
      playTone(ctx, 587.33, 0.18, 'square', 0.07, 0.16);
      break;
    case 'victory':
      playTone(ctx, 523.25, 0.16, 'triangle', 0.11, 0);
      playTone(ctx, 659.25, 0.16, 'triangle', 0.11, 0.14);
      playTone(ctx, 783.99, 0.16, 'triangle', 0.11, 0.28);
      playTone(ctx, 1046.5, 0.38, 'triangle', 0.12, 0.42);
      break;
    case 'defeat':
      playTone(ctx, 329.63, 0.22, 'sawtooth', 0.08, 0);
      playTone(ctx, 261.63, 0.24, 'sawtooth', 0.08, 0.2);
      playTone(ctx, 174.61, 0.45, 'sawtooth', 0.09, 0.42);
      break;
  }
}
