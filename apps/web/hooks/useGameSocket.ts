'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import type { ClientCommand, ServerEvent } from '@shared/events/index';
import type {
  GameMode,
  PlayerPosition,
  PlayerRole,
  PrivateClue,
  PuzzlePublicView,
  RoleBriefing,
  RoomStateSnapshot,
} from '@shared/types/index';
import { buildWsUrl, createCommandEnvelope, parseServerEvent } from '@/lib/ws';

export interface ChatEntry {
  id: string;
  user_id: string;
  username: string;
  role: PlayerRole | null;
  message: string;
  channel: 'crew' | 'emergency';
  timestamp: string;
}

export interface MissionAlert {
  id: string;
  severity: 'info' | 'warning' | 'critical';
  title: string;
  message: string;
  timestamp: string;
}

export interface MissionOutcome {
  victory: boolean;
  mission_id: string;
  mode: GameMode;
  score: number;
  completion_time_secs?: number;
  wave_reached: number;
  summary?: string;
  reason?: string;
  unlocked_achievements?: string[];
}

export function useGameSocket(roomCode: string, token: string | null) {
  const wsRef = useRef<WebSocket | null>(null);
  const reconnectTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pingTimerRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const unmountedRef = useRef(false);

  const [connected, setConnected] = useState(false);
  const [room, setRoom] = useState<RoomStateSnapshot | null>(null);
  const [myRole, setMyRole] = useState<PlayerRole | null>(null);
  const [myBriefing, setMyBriefing] = useState<RoleBriefing | null>(null);
  const [privateClues, setPrivateClues] = useState<PrivateClue[]>([]);
  const [chat, setChat] = useState<ChatEntry[]>([]);
  const [alerts, setAlerts] = useState<MissionAlert[]>([]);
  const [lastPuzzleFeedback, setLastPuzzleFeedback] = useState<{
    puzzleId: string;
    feedback: string;
    accepted?: boolean;
  } | null>(null);
  const [outcome, setOutcome] = useState<MissionOutcome | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);

  const sendCommand = useCallback(
    <T extends ClientCommand['type']>(
      type: T,
      payload: Extract<ClientCommand, { type: T }>['payload']
    ) => {
      const ws = wsRef.current;
      if (!ws || ws.readyState !== WebSocket.OPEN) return false;
      const env = createCommandEnvelope(type, payload as never);
      ws.send(JSON.stringify(env));
      return true;
    },
    []
  );

  const connect = useCallback(() => {
    if (!token || !roomCode || unmountedRef.current) return;

    const ws = new WebSocket(buildWsUrl(token, roomCode));
    wsRef.current = ws;

    ws.onopen = () => {
      setConnected(true);
      setErrorMsg(null);
      if (pingTimerRef.current) clearInterval(pingTimerRef.current);
      pingTimerRef.current = setInterval(() => {
        if (ws.readyState === WebSocket.OPEN) {
          const env = createCommandEnvelope('system.ping', { client_time_ms: Date.now() });
          ws.send(JSON.stringify(env));
        }
      }, 15000);
    };

    ws.onmessage = (evt) => {
      const event = parseServerEvent(String(evt.data));
      if (!event) return;

      switch (event.type) {
        case 'room.updated':
          setRoom(event.payload.room);
          if (event.payload.room.status === 'in_progress') {
            setOutcome(null);
          }
          break;
        case 'player.role_assigned':
          setMyRole(event.payload.role);
          setMyBriefing(event.payload.briefing);
          break;
        case 'player.private_clue':
          setPrivateClues(event.payload.clues);
          break;
        case 'mission.started':
          setOutcome(null);
          setRoom((prev) =>
            prev
              ? { ...prev, status: 'in_progress', mission: event.payload.mission }
              : prev
          );
          break;
        case 'mission.updated':
          setRoom((prev) => {
            if (!prev || !prev.mission) return prev;
            return {
              ...prev,
              players: event.payload.players ?? prev.players,
              mission: {
                ...prev.mission,
                resources: event.payload.resources,
                score: event.payload.score,
                wave: event.payload.wave,
                objectives: event.payload.objectives,
              },
            };
          });
          break;
        case 'puzzle.updated': {
          const updated: PuzzlePublicView = event.payload.puzzle;
          setRoom((prev) => {
            if (!prev || !prev.mission) return prev;
            return {
              ...prev,
              mission: {
                ...prev.mission,
                puzzles: prev.mission.puzzles.map((p) => (p.id === updated.id ? updated : p)),
              },
            };
          });
          if (event.payload.feedback) {
            setLastPuzzleFeedback({
              puzzleId: updated.id,
              feedback: event.payload.feedback,
              accepted: event.payload.accepted,
            });
          }
          break;
        }
        case 'game.timer':
          setRoom((prev) => {
            if (!prev || !prev.mission) return prev;
            return {
              ...prev,
              mission: {
                ...prev.mission,
                time_remaining_secs: event.payload.time_remaining_secs,
                resources: {
                  ...prev.mission.resources,
                  oxygen: event.payload.oxygen,
                  power: event.payload.power,
                },
              },
            };
          });
          break;
        case 'mission.event':
          setAlerts((prev) => [
            {
              id: event.event_id,
              severity: event.payload.severity,
              title: event.payload.title,
              message: event.payload.message,
              timestamp: event.timestamp,
            },
            ...prev.slice(0, 19),
          ]);
          break;
        case 'chat.message':
          setChat((prev) => [
            ...prev.slice(-49),
            {
              id: event.event_id,
              user_id: event.payload.user_id,
              username: event.payload.username,
              role: event.payload.role,
              message: event.payload.message,
              channel: event.payload.channel,
              timestamp: event.timestamp,
            },
          ]);
          break;
        case 'game.victory':
          setOutcome({
            victory: true,
            mission_id: event.payload.mission_id,
            mode: event.payload.mode,
            score: event.payload.score,
            completion_time_secs: event.payload.completion_time_secs,
            wave_reached: event.payload.wave_reached,
            summary: event.payload.summary,
            unlocked_achievements: event.payload.unlocked_achievements,
          });
          break;
        case 'game.defeat':
          setOutcome({
            victory: false,
            mission_id: event.payload.mission_id,
            mode: event.payload.mode,
            score: event.payload.score,
            wave_reached: event.payload.wave_reached,
            reason: event.payload.reason,
          });
          break;
        case 'connection.error':
          setErrorMsg(event.payload.message);
          break;
        case 'system.pong':
          setLatencyMs(Math.max(1, Date.now() - event.payload.client_time_ms));
          break;
      }
    };

    ws.onclose = () => {
      setConnected(false);
      if (pingTimerRef.current) clearInterval(pingTimerRef.current);
      if (!unmountedRef.current) {
        reconnectTimerRef.current = setTimeout(connect, 2000);
      }
    };

    ws.onerror = () => {
      setErrorMsg('WebSocket link disrupted — reconnecting...');
    };
  }, [roomCode, token]);

  useEffect(() => {
    unmountedRef.current = false;
    connect();
    return () => {
      unmountedRef.current = true;
      if (reconnectTimerRef.current) clearTimeout(reconnectTimerRef.current);
      if (pingTimerRef.current) clearInterval(pingTimerRef.current);
      wsRef.current?.close();
    };
  }, [connect]);

  return {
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
    setReady: (ready: boolean) => sendCommand('player.ready', { room_code: roomCode, ready }),
    startMission: (mode?: GameMode, difficulty?: number) =>
      sendCommand('mission.start', { room_code: roomCode, mode, difficulty }),
    movePlayer: (position: PlayerPosition) =>
      sendCommand('player.move', { room_code: roomCode, position }),
    interactPuzzle: (
      puzzle_id: string,
      action: 'inspect' | 'sync_hold' | 'sync_release' | 'repair_door',
      door_id?: string
    ) =>
      sendCommand('puzzle.interact', {
        room_code: roomCode,
        puzzle_id,
        action,
        door_id,
      }),
    submitPuzzle: (puzzle_id: string, answer: unknown) =>
      sendCommand('puzzle.submit', { room_code: roomCode, puzzle_id, answer }),
    sendChat: (message: string, channel: 'crew' | 'emergency' = 'crew') =>
      sendCommand('chat.send', { room_code: roomCode, message, channel }),
    requestHint: (puzzle_id?: string) =>
      sendCommand('game.request_hint', { room_code: roomCode, puzzle_id }),
    leaveRoom: () => sendCommand('room.leave', { room_code: roomCode }),
    clearError: () => setErrorMsg(null),
  };
}
