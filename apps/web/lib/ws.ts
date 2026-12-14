import { PROTOCOL_VERSION } from '@shared/types/index';
import type { ClientCommand, ServerEvent } from '@shared/events/index';

const WS_BASE = process.env.NEXT_PUBLIC_WS_URL || 'ws://localhost:8080/ws';

export function buildWsUrl(token: string, roomCode: string): string {
  const params = new URLSearchParams({
    token,
    room_code: roomCode.toUpperCase(),
  });
  return `${WS_BASE}?${params.toString()}`;
}

export function createCommandEnvelope<T extends ClientCommand['type']>(
  type: T,
  payload: Extract<ClientCommand, { type: T }>['payload']
): Extract<ClientCommand, { type: T }> {
  const id =
    typeof crypto !== 'undefined' && crypto.randomUUID
      ? crypto.randomUUID()
      : `${Date.now()}-${Math.random().toString(36).slice(2)}`;

  return {
    version: PROTOCOL_VERSION,
    event_id: id,
    command_id: id,
    timestamp: new Date().toISOString(),
    type,
    payload,
  } as unknown as Extract<ClientCommand, { type: T }>;
}

export function parseServerEvent(raw: string): ServerEvent | null {
  try {
    const parsed = JSON.parse(raw) as ServerEvent;
    if (!parsed || typeof parsed.type !== 'string') return null;
    return parsed;
  } catch {
    return null;
  }
}
