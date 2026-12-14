import * as Phaser from 'phaser';
import type {
  DoorState,
  PlayerPosition,
  PlayerRole,
  PuzzlePublicView,
  RoomPlayerView,
  ShipRoomId,
} from '@shared/types/index';

export interface RoomRect {
  id: ShipRoomId;
  label: string;
  x: number;
  y: number;
  w: number;
  h: number;
  color: number;
  consoleX: number;
  consoleY: number;
}

export const SHIP_ROOMS: RoomRect[] = [
  {
    id: 'engineering',
    label: 'ENGINEERING',
    x: 40,
    y: 40,
    w: 250,
    h: 240,
    color: 0x1e293b,
    consoleX: 140,
    consoleY: 135,
  },
  {
    id: 'oxygen_control',
    label: 'OXYGEN CONTROL',
    x: 40,
    y: 350,
    w: 250,
    h: 250,
    color: 0x0f293a,
    consoleX: 140,
    consoleY: 475,
  },
  {
    id: 'command_center',
    label: 'COMMAND CENTER',
    x: 345,
    y: 165,
    w: 270,
    h: 310,
    color: 0x0c1e36,
    consoleX: 480,
    consoleY: 300,
  },
  {
    id: 'laboratory',
    label: 'LABORATORY',
    x: 670,
    y: 40,
    w: 250,
    h: 170,
    color: 0x172542,
    consoleX: 795,
    consoleY: 120,
  },
  {
    id: 'medical_bay',
    label: 'MEDICAL BAY',
    x: 670,
    y: 235,
    w: 250,
    h: 170,
    color: 0x102a2e,
    consoleX: 795,
    consoleY: 320,
  },
  {
    id: 'communications',
    label: 'COMMUNICATIONS',
    x: 670,
    y: 430,
    w: 250,
    h: 170,
    color: 0x1b1e3d,
    consoleX: 795,
    consoleY: 515,
  },
];

const ROLE_COLORS: Record<PlayerRole, number> = {
  captain: 0xf59e0b,
  engineer: 0xf97316,
  scientist: 0x38bdf8,
  medic: 0x10b981,
  comms_specialist: 0xa855f7,
};

export interface SceneBridgeCallbacks {
  onMove: (pos: PlayerPosition) => void;
  onSelectPuzzle: (puzzleId: string) => void;
  onRepairDoor: (doorId: string) => void;
}

export class SpaceshipScene extends Phaser.Scene {
  private callbacks: SceneBridgeCallbacks;
  private localUserId = '';
  private players: RoomPlayerView[] = [];
  private puzzles: PuzzlePublicView[] = [];
  private doors: DoorState[] = [];
  private localPos: PlayerPosition = { ship_room: 'command_center', x: 480, y: 340 };
  private lastMoveEmitAt = 0;

  private cursors?: Phaser.Types.Input.Keyboard.CursorKeys;
  private wasd?: {
    W: Phaser.Input.Keyboard.Key;
    A: Phaser.Input.Keyboard.Key;
    S: Phaser.Input.Keyboard.Key;
    D: Phaser.Input.Keyboard.Key;
    E: Phaser.Input.Keyboard.Key;
  };

  private playerSprites = new Map<
    string,
    { container: Phaser.GameObjects.Container; ring: Phaser.GameObjects.Arc; label: Phaser.GameObjects.Text }
  >();
  private puzzleMarkers = new Map<
    string,
    { box: Phaser.GameObjects.Rectangle; badge: Phaser.GameObjects.Text }
  >();
  private doorGraphics = new Map<string, Phaser.GameObjects.Rectangle>();
  private alertOverlay?: Phaser.GameObjects.Rectangle;
  private stars: Array<{ dot: Phaser.GameObjects.Arc; speed: number }> = [];

  constructor(callbacks: SceneBridgeCallbacks) {
    super('SpaceshipScene');
    this.callbacks = callbacks;
  }

  create() {
    this.cameras.main.setBackgroundColor('#030712');

    // Starfield background
    for (let i = 0; i < 90; i++) {
      const dot = this.add.circle(
        Phaser.Math.Between(0, 960),
        Phaser.Math.Between(0, 640),
        Phaser.Math.FloatBetween(0.7, 2.0),
        0x38bdf8,
        Phaser.Math.FloatBetween(0.15, 0.6)
      );
      this.stars.push({ dot, speed: Phaser.Math.FloatBetween(4, 14) });
    }

    // Outer spaceship silhouette
    const hull = this.add.graphics();
    hull.fillStyle(0x060d1b, 0.92);
    hull.lineStyle(2, 0x0ea5e9, 0.35);
    hull.fillRoundedRect(24, 24, 912, 592, 22);
    hull.strokeRoundedRect(24, 24, 912, 592, 22);

    // Corridors connecting Command Center to outer modules
    hull.fillStyle(0x0d1b2e, 1);
    hull.fillRect(285, 190, 65, 50); // Engineering -> Command
    hull.fillRect(285, 405, 65, 50); // Oxygen -> Command
    hull.fillRect(610, 145, 65, 50); // Command -> Lab
    hull.fillRect(610, 295, 65, 50); // Command -> Med
    hull.fillRect(610, 445, 65, 50); // Command -> Comms

    // Render rooms
    for (const room of SHIP_ROOMS) {
      const rect = this.add
        .rectangle(room.x + room.w / 2, room.y + room.h / 2, room.w, room.h, room.color, 0.92)
        .setStrokeStyle(2, 0x06b6d4, 0.45)
        .setInteractive({ useHandCursor: true });

      // Subtle deck grid lines
      const grid = this.add.graphics();
      grid.lineStyle(1, 0x1e3a5f, 0.28);
      for (let gx = room.x + 32; gx < room.x + room.w; gx += 32) {
        grid.lineBetween(gx, room.y + 28, gx, room.y + room.h - 8);
      }
      for (let gy = room.y + 32; gy < room.y + room.h; gy += 32) {
        grid.lineBetween(room.x + 8, gy, room.x + room.w - 8, gy);
      }

      // Header plate
      this.add.rectangle(room.x + room.w / 2, room.y + 15, room.w - 8, 22, 0x071224, 0.9);
      this.add
        .text(room.x + 12, room.y + 8, room.label, {
          fontFamily: 'monospace',
          fontSize: '11px',
          color: '#38bdf8',
          fontStyle: 'bold',
        });

      rect.on('pointerdown', (pointer: Phaser.Input.Pointer) => {
        const clampedX = Phaser.Math.Clamp(pointer.worldX, room.x + 20, room.x + room.w - 20);
        const clampedY = Phaser.Math.Clamp(pointer.worldY, room.y + 34, room.y + room.h - 20);
        this.localPos = { ship_room: room.id, x: clampedX, y: clampedY };
        this.callbacks.onMove(this.localPos);
      });
    }

    // Emergency ambient overlay (flashes during low O2)
    this.alertOverlay = this.add
      .rectangle(480, 320, 960, 640, 0xef4444, 0)
      .setDepth(50);

    if (this.input.keyboard) {
      this.cursors = this.input.keyboard.createCursorKeys();
      this.wasd = {
        W: this.input.keyboard.addKey(Phaser.Input.Keyboard.KeyCodes.W),
        A: this.input.keyboard.addKey(Phaser.Input.Keyboard.KeyCodes.A),
        S: this.input.keyboard.addKey(Phaser.Input.Keyboard.KeyCodes.S),
        D: this.input.keyboard.addKey(Phaser.Input.Keyboard.KeyCodes.D),
        E: this.input.keyboard.addKey(Phaser.Input.Keyboard.KeyCodes.E),
      };
    }

    this.syncVisuals();
  }

  public updateExternalState(params: {
    localUserId: string;
    players: RoomPlayerView[];
    puzzles: PuzzlePublicView[];
    doors: DoorState[];
    oxygen: number;
  }) {
    this.localUserId = params.localUserId;
    this.players = params.players;
    this.puzzles = params.puzzles;
    this.doors = params.doors;

    const me = params.players.find((p) => p.user_id === this.localUserId);
    if (me) {
      this.localPos = { ...me.position };
    }

    if (this.alertOverlay) {
      this.alertOverlay.setFillStyle(0xef4444, params.oxygen <= 35 ? 0.08 : 0);
    }

    if (this.sys.isActive()) {
      this.syncVisuals();
    }
  }

  private roomAtPoint(x: number, y: number): RoomRect | undefined {
    return SHIP_ROOMS.find(
      (r) => x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h
    );
  }

  private syncVisuals() {
    // 1. Sync doors
    const doorPositions: Record<string, { x: number; y: number; w: number; h: number }> = {
      'door-cmd-eng': { x: 317, y: 215, w: 18, h: 48 },
      'door-cmd-oxy': { x: 317, y: 430, w: 18, h: 48 },
      'door-cmd-lab': { x: 642, y: 170, w: 18, h: 48 },
      'door-cmd-med': { x: 642, y: 320, w: 18, h: 48 },
      'door-cmd-com': { x: 642, y: 470, w: 18, h: 48 },
    };

    for (const door of this.doors) {
      const pos = doorPositions[door.id];
      if (!pos) continue;
      let rect = this.doorGraphics.get(door.id);
      if (!rect) {
        rect = this.add
          .rectangle(pos.x, pos.y, pos.w, pos.h, 0x10b981, 0.8)
          .setStrokeStyle(1.5, 0xffffff, 0.6)
          .setInteractive({ useHandCursor: true })
          .setDepth(15);
        rect.on('pointerdown', () => {
          this.callbacks.onRepairDoor(door.id);
        });
        this.doorGraphics.set(door.id, rect);
      }
      if (door.is_damaged || door.is_locked) {
        rect.setFillStyle(0xef4444, 0.95);
      } else {
        rect.setFillStyle(0x10b981, 0.7);
      }
    }

    // 2. Sync puzzle terminals
    const activeIds = new Set(this.puzzles.map((p) => p.id));
    for (const [id, marker] of this.puzzleMarkers.entries()) {
      if (!activeIds.has(id)) {
        marker.box.destroy();
        marker.badge.destroy();
        this.puzzleMarkers.delete(id);
      }
    }

    this.puzzles.forEach((puz, idx) => {
      const room = SHIP_ROOMS.find((r) => r.id === puz.ship_room);
      if (!room) return;
      const offsetX = (idx % 2 === 0 ? -1 : 1) * 32;
      const px = room.consoleX + offsetX;
      const py = room.consoleY + (idx > 2 ? 26 : 0);

      let marker = this.puzzleMarkers.get(puz.id);
      if (!marker) {
        const box = this.add
          .rectangle(px, py, 36, 28, 0x0ea5e9, 0.25)
          .setStrokeStyle(2, 0x38bdf8, 0.9)
          .setInteractive({ useHandCursor: true })
          .setDepth(12);
        const badge = this.add
          .text(px, py + 22, puz.title.slice(0, 14), {
            fontFamily: 'monospace',
            fontSize: '9px',
            color: '#e0f2fe',
            backgroundColor: '#020617',
            padding: { x: 3, y: 1 },
          })
          .setOrigin(0.5, 0)
          .setDepth(13);

        box.on('pointerdown', () => {
          this.callbacks.onSelectPuzzle(puz.id);
        });
        marker = { box, badge };
        this.puzzleMarkers.set(puz.id, marker);
      }

      if (puz.status === 'solved') {
        marker.box.setFillStyle(0x10b981, 0.45).setStrokeStyle(2, 0x34d399, 1);
        marker.badge.setColor('#6ee7b7');
      } else {
        marker.box.setFillStyle(0xf59e0b, 0.3).setStrokeStyle(2, 0x38bdf8, 1);
        marker.badge.setColor('#bae6fd');
      }
    });

    // 3. Sync crew avatars
    const activePlayerIds = new Set(this.players.map((p) => p.user_id));
    for (const [uid, entry] of this.playerSprites.entries()) {
      if (!activePlayerIds.has(uid)) {
        entry.container.destroy();
        this.playerSprites.delete(uid);
      }
    }

    for (const p of this.players) {
      const room = SHIP_ROOMS.find((r) => r.id === p.position.ship_room) ?? SHIP_ROOMS[2];
      const targetX = Phaser.Math.Clamp(
        p.position.x > 40 ? p.position.x : room.x + room.w / 2,
        room.x + 20,
        room.x + room.w - 20
      );
      const targetY = Phaser.Math.Clamp(
        p.position.y > 40 ? p.position.y : room.y + room.h / 2,
        room.y + 34,
        room.y + room.h - 20
      );

      const roleColor = p.role ? ROLE_COLORS[p.role] : 0x94a3b8;
      let sprite = this.playerSprites.get(p.user_id);

      if (!sprite) {
        const ring = this.add.circle(0, 0, 15, roleColor, 0.22);
        ring.setStrokeStyle(
          p.user_id === this.localUserId ? 2.5 : 1.5,
          p.user_id === this.localUserId ? 0x22d3ee : roleColor,
          1
        );
        const core = this.add.circle(0, 0, 9, roleColor, p.connected ? 1 : 0.35);
        const label = this.add
          .text(0, -22, p.username.slice(0, 12), {
            fontFamily: 'monospace',
            fontSize: '10px',
            color: p.user_id === this.localUserId ? '#22d3ee' : '#e2e8f0',
            backgroundColor: '#020617cc',
            padding: { x: 4, y: 1 },
          })
          .setOrigin(0.5, 0.5);

        const container = this.add.container(targetX, targetY, [ring, core, label]).setDepth(25);
        sprite = { container, ring, label };
        this.playerSprites.set(p.user_id, sprite);
      } else {
        this.tweens.add({
          targets: sprite.container,
          x: targetX,
          y: targetY,
          duration: 140,
          ease: 'Sine.easeOut',
        });
        sprite.ring.setFillStyle(roleColor, p.connected ? 0.25 : 0.08);
      }
    }
  }

  update(_time: number, delta: number) {
    // Subtle star drift
    for (const s of this.stars) {
      s.dot.x -= (s.speed * delta) / 1000;
      if (s.dot.x < 0) s.dot.x = 960;
    }

    // Keyboard movement (ignore when typing in inputs)
    const activeEl = typeof document !== 'undefined' ? document.activeElement : null;
    if (
      activeEl &&
      (activeEl.tagName === 'INPUT' ||
        activeEl.tagName === 'TEXTAREA' ||
        activeEl.tagName === 'SELECT')
    ) {
      return;
    }

    if (!this.cursors || !this.wasd) return;

    let dx = 0;
    let dy = 0;
    if (this.cursors.left.isDown || this.wasd.A.isDown) dx -= 1;
    if (this.cursors.right.isDown || this.wasd.D.isDown) dx += 1;
    if (this.cursors.up.isDown || this.wasd.W.isDown) dy -= 1;
    if (this.cursors.down.isDown || this.wasd.S.isDown) dy += 1;

    if (Phaser.Input.Keyboard.JustDown(this.wasd.E)) {
      const nearby = this.puzzles.find(
        (p) => p.ship_room === this.localPos.ship_room && p.status !== 'solved'
      );
      if (nearby) {
        this.callbacks.onSelectPuzzle(nearby.id);
      }
    }

    if (dx === 0 && dy === 0) return;

    const now = Date.now();
    if (now - this.lastMoveEmitAt < 120) return;
    this.lastMoveEmitAt = now;

    const speed = 28;
    const nx = Phaser.Math.Clamp(this.localPos.x + dx * speed, 52, 908);
    const ny = Phaser.Math.Clamp(this.localPos.y + dy * speed, 60, 588);

    const targetRoom = this.roomAtPoint(nx, ny)?.id ?? this.localPos.ship_room;
    this.localPos = { ship_room: targetRoom, x: nx, y: ny };
    this.callbacks.onMove(this.localPos);
  }
}
