import type { Act, Food, GameEvent, Gang, Loot, Order, Prey, Traffic, Turf, War } from '../sim/world';
import type { MoveState } from '../sim/move';
import type { Stats } from '../sim/missions';

/** Everything the client may draw or display. Local and hosted play both produce exactly this. */
export const PROTOCOL = 1;
export interface CatView {
  id: number; name: string; gang: number; role: 'player' | 'leader' | 'member' | 'stray'; seed: number; scale: number; girth: number;
  x: number; y: number; z: number; yaw: number; vx: number; vy: number; vz: number; mode: MoveState['mode']; nx: number; nz: number; crouch: number; charge: number; roll: number; stamina: number;
  act: Act; actT: number; posture: 'stand' | 'sit' | 'loaf' | 'sleep'; anger: number; fear: number; joy: number; look: number; hp: number; hunger: number; wounds: [number, number, number, number]; scars: { x: number; y: number; z: number; w: number }[]; carry: Food; trust: number;
}
export interface MeView { id: number; cat: number; gang: number; order: Order; respect: number; mission: number; stats: Stats; mark: number; prompt: string; fallen: string[]; cap: number }
export interface Frame { cats: CatView[]; prey: Prey[]; loot: Loot[]; traffic: Traffic[]; turf: Turf[]; wars: War[]; gangs: Gang[]; me: MeView; time: number; rain: number; events: GameEvent[] }

export interface InputMsg { seq: number; mx: number; mz: number; b: number }
export const BTN = { sprint: 1, crouch: 2, jump: 4, attack: 8, interact: 16, hiss: 32, blink: 64, meow: 128 } as const;
export type ClientMsg = { t: 'join'; v: number; name: string; clan: string; color: number; look: number } | { t: 'in'; q: InputMsg[] } | { t: 'order'; o: Order };
export type ServerMsg = { t: 'welcome'; v: number; seed: number; you: number; cat: number; dead: number[] } | { t: 'snap'; ack: number; self: MoveState; f: Frame } | { t: 'no'; why: string };

/** Never trust the wire: returns a sane input or null. */
export function cleanInput(i: unknown): InputMsg | null {
  const q = i as InputMsg; if (!q || !Number.isSafeInteger(q.seq) || !Number.isFinite(q.mx) || !Number.isFinite(q.mz) || !Number.isInteger(q.b)) return null;
  const l = Math.hypot(q.mx, q.mz), k = l > 1 ? 1 / l : 1; return { seq: q.seq, mx: q.mx * k, mz: q.mz * k, b: q.b & 255 };
}
export const cleanText = (s: unknown, d: string) => (typeof s === 'string' ? s.replace(/[^\p{L}\p{N} '’.-]/gu, '').trim().slice(0, 20) : '') || d;
