import { describe, expect, it } from 'vitest';
import { Collision } from '../src/sim/collision';
import { newMove, stepMove, type MoveEvent, type MoveInput } from '../src/sim/move';
import { buildTown } from '../src/sim/town';

const I: MoveInput = { mx: 0, mz: 0, sprint: false, crouch: false, jump: false };
const mods = { speed: 1, jump: 1 };
const run = (c: Collision, m: ReturnType<typeof newMove>, i: Partial<MoveInput>, s: number, ev: MoveEvent[] = [], until?: () => boolean) => { for (let t = 0; t < s; t += 1 / 60) { stepMove(m, { ...I, ...i }, 1 / 60, c, mods, ev); if (until?.()) break; } return ev; };
const box = (c: Collision, x: number, z: number, hx: number, hz: number, h: number, mat: 'wood' | 'metal' | 'brick' = 'wood', y0 = 0) => c.add({ item: 0, kind: 0, x, z, y0, y1: y0 + h, hx, hz, c: 1, s: 0, mat });

describe('movement', () => {
  it('trots and sprints at feline speeds', () => { const c = new Collision(), m = newMove(0, 0, 0); run(c, m, { mz: 1 }, 1.5); expect(m.speed).toBeCloseTo(2.1, 1); run(c, m, { mz: 1, sprint: true }, 1.5); expect(m.speed).toBeGreaterThan(7.8); });
  it('never tunnels through a thin wall at a sprint', () => { const c = new Collision(); box(c, 0, 5, 4, 0.03, 3, 'metal'); const m = newMove(0, 0, 0); run(c, m, { mz: 1, sprint: true }, 4); expect(m.z).toBeLessThan(5); });
  it('leaps onto a 1.75 m fence and balances there', () => { const c = new Collision(); box(c, 0, 1.4, 3, 0.035, 1.75); const m = newMove(0, 0, 0); run(c, m, { jump: true }, 0.5); run(c, m, { mz: 0.0 }, 1.2); expect(m.mode).toBe('ground'); expect(m.y).toBeCloseTo(1.75, 2); run(c, m, { mx: 1 }, 0.8); expect(m.y).toBeCloseTo(1.75, 2); expect(m.x).toBeGreaterThan(0.5); });
  it('climbs timber and hauls over the top', () => { const c = new Collision(); box(c, 0, 1.2, 1, 0.5, 4); const m = newMove(0, 0, 0); run(c, m, { mz: 1, jump: true }, 0.12); const ev = run(c, m, { mz: 1 }, 6, [], () => m.mode === 'ground' && m.y > 3.9); expect(ev.some((e) => e.k === 'grab')).toBe(true); expect(m.y).toBeCloseTo(4, 1); });
  it('cannot climb metal', () => { const c = new Collision(); box(c, 0, 1.2, 1, 0.5, 4, 'metal'); const m = newMove(0, 0, 0); run(c, m, { mz: 1, jump: true }, 0.12); const ev = run(c, m, { mz: 1 }, 2); expect(ev.some((e) => e.k === 'grab')).toBe(false); });
  it('slips off brick once winded', () => { const c = new Collision(); box(c, 0, 1.2, 1, 0.5, 9, 'brick'); const m = newMove(0, 0, 0); run(c, m, { mz: 1, jump: true }, 0.12); const ev = run(c, m, { mz: 1 }, 5); expect(ev.some((e) => e.k === 'slip')).toBe(true); });
  it('rights itself in the air when there is height to do it', () => { const c = new Collision(), high = newMove(0, 3, 0); high.mode = 'air'; high.roll = 3; const a = run(c, high, {}, 2); const low = newMove(0, 0.35, 0); low.mode = 'air'; low.roll = 3; const b = run(c, low, {}, 2); const r = (e: MoveEvent[]) => { const l = e.find((q) => q.k === 'land'); return l && l.k === 'land' ? l.roll : -1; }; expect(r(a)).toBe(0); expect(r(b)).toBeGreaterThan(0.5); });
  it('fits under a car only when crouched', () => { const c = new Collision(); box(c, 0, 2, 1, 1, 1, 'metal', 0.2); const m = newMove(0, 0, 0); run(c, m, { mz: 1 }, 2); expect(m.z).toBeLessThan(1); run(c, m, { mz: 1, crouch: true }, 3); expect(m.z).toBeGreaterThan(1.3); });
  it('is deterministic', () => { const go = () => { const t = buildTown(9), m = newMove(-81, 0, 25); for (let k = 0; k < 900; k++) stepMove(m, { mx: Math.sin(k / 50), mz: Math.cos(k / 70), sprint: k % 200 > 100, crouch: false, jump: k % 90 > 70 }, 1 / 60, t.col, mods, []); return JSON.stringify(m); }; expect(go()).toBe(go()); });
});
describe('town', () => {
  it('has a climbable way onto every house roof', () => { const t = buildTown(9); for (const h of t.items.filter((i) => i.type === 'house')) { const p = t.items.filter((i) => i.type === 'drainpipe').sort((a, b) => Math.hypot(a.x - h.x, a.z - h.z) - Math.hypot(b.x - h.x, b.z - h.z))[0]; const m = newMove(p.x + Math.sin(h.yaw) * 0.35, 0, p.z + Math.cos(h.yaw) * 0.35, h.yaw + Math.PI); const fx = -Math.sin(h.yaw), fz = -Math.cos(h.yaw); run(t.col, m, { mx: fx, mz: fz, jump: true }, 0.1); run(t.col, m, { mx: fx, mz: fz }, 9, [], () => m.mode === 'ground' && m.y > h.h - 0.1); expect(m.y, `house ${h.id}`).toBeGreaterThan(h.h - 0.1); } });
});
