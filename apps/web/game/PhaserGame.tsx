'use client';

import { useEffect, useRef } from 'react';
import type * as PhaserType from 'phaser';
import type {
  DoorState,
  PlayerPosition,
  PuzzlePublicView,
  RoomPlayerView,
} from '@shared/types/index';
import type { SpaceshipScene } from './SpaceshipScene';

interface PhaserGameProps {
  localUserId: string;
  players: RoomPlayerView[];
  puzzles: PuzzlePublicView[];
  doors: DoorState[];
  oxygen: number;
  onMove: (pos: PlayerPosition) => void;
  onSelectPuzzle: (puzzleId: string) => void;
  onRepairDoor: (doorId: string) => void;
}

export function PhaserGame({
  localUserId,
  players,
  puzzles,
  doors,
  oxygen,
  onMove,
  onSelectPuzzle,
  onRepairDoor,
}: PhaserGameProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const gameRef = useRef<PhaserType.Game | null>(null);
  const sceneRef = useRef<SpaceshipScene | null>(null);
  const callbacksRef = useRef({ onMove, onSelectPuzzle, onRepairDoor });

  callbacksRef.current = { onMove, onSelectPuzzle, onRepairDoor };

  useEffect(() => {
    let cancelled = false;

    async function mountPhaser() {
      if (!containerRef.current || gameRef.current) return;
      const Phaser = await import('phaser');
      const { SpaceshipScene } = await import('./SpaceshipScene');
      if (cancelled || !containerRef.current) return;

      const scene = new SpaceshipScene({
        onMove: (pos) => callbacksRef.current.onMove(pos),
        onSelectPuzzle: (pid) => callbacksRef.current.onSelectPuzzle(pid),
        onRepairDoor: (did) => callbacksRef.current.onRepairDoor(did),
      });
      sceneRef.current = scene;

      const game = new Phaser.Game({
        type: Phaser.AUTO,
        parent: containerRef.current,
        width: 960,
        height: 640,
        backgroundColor: '#030712',
        scale: {
          mode: Phaser.Scale.FIT,
          autoCenter: Phaser.Scale.CENTER_BOTH,
        },
        scene: [scene],
      });
      gameRef.current = game;

      // Apply initial state once Phaser boots
      setTimeout(() => {
        sceneRef.current?.updateExternalState({
          localUserId,
          players,
          puzzles,
          doors,
          oxygen,
        });
      }, 250);
    }

    void mountPhaser();

    return () => {
      cancelled = true;
      if (gameRef.current) {
        gameRef.current.destroy(true);
        gameRef.current = null;
        sceneRef.current = null;
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    sceneRef.current?.updateExternalState({
      localUserId,
      players,
      puzzles,
      doors,
      oxygen,
    });
  }, [localUserId, players, puzzles, doors, oxygen]);

  return (
    <div className="relative w-full overflow-hidden rounded-xl border border-cyan-500/30 bg-[#030712] shadow-[0_0_40px_rgba(6,182,212,0.12)]">
      <div ref={containerRef} className="aspect-[3/2] w-full" />
      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-cyan-500/20 bg-[#070f1e] px-3 py-1.5 text-[11px] font-mono text-slate-400">
        <span>CLICK / TAP room to navigate · WASD / Arrows to walk · [E] or click console to operate</span>
        <span className="text-cyan-400">RED DOOR = Damaged (Click to Repair)</span>
      </div>
    </div>
  );
}
