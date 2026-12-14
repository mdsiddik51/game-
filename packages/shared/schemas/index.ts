import { z } from 'zod';

export const ShipRoomIdSchema = z.enum([
  'command_center',
  'engineering',
  'oxygen_control',
  'laboratory',
  'medical_bay',
  'communications',
]);

export const GameModeSchema = z.enum(['cooperative', 'survival', 'daily']);

export const RegisterSchema = z.object({
  username: z
    .string()
    .trim()
    .min(3, 'Username must be at least 3 characters')
    .max(24, 'Username cannot exceed 24 characters')
    .regex(/^[a-zA-Z0-9_-]+$/, 'Username may only contain letters, numbers, _ and -'),
  email: z.string().trim().email('Invalid email address'),
  password: z
    .string()
    .min(8, 'Password must be at least 8 characters')
    .max(128, 'Password cannot exceed 128 characters'),
});

export const LoginSchema = z.object({
  username_or_email: z.string().trim().min(1, 'Username or email is required'),
  password: z.string().min(1, 'Password is required'),
});

export const GuestAuthSchema = z.object({
  username: z
    .string()
    .trim()
    .min(2, 'Callsign must be at least 2 characters')
    .max(20, 'Callsign cannot exceed 20 characters')
    .regex(/^[a-zA-Z0-9_-]+$/, 'Callsign may only contain letters, numbers, _ and -'),
});

export const CreateRoomSchema = z.object({
  room_name: z
    .string()
    .trim()
    .min(3, 'Room name must be at least 3 characters')
    .max(40, 'Room name cannot exceed 40 characters'),
  mode: GameModeSchema.default('cooperative'),
  max_players: z.number().int().min(3).max(5).default(5),
});

export const JoinRoomSchema = z.object({
  room_code: z
    .string()
    .trim()
    .toUpperCase()
    .length(6, 'Room code must be 6 characters')
    .regex(/^[A-Z0-9]{6}$/, 'Room code must be alphanumeric'),
});

export const ChatMessageSchema = z.object({
  message: z.string().trim().min(1).max(300),
});
