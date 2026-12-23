import { describe, expect, it } from 'vitest';
import { MISSIONS } from '../src/sim/missions';
import { TICK, World, type Cat, type Player } from '../src/sim/world';

const setup = () => { const w = new World(9), p = w.addPlayer('Tester', 'Testers', 0xffaa00, 3); return { w, p, me: w.cat(p.cat)! }; };
const put = (c: Cat, x: number, z: number, y = 0) => { Object.assign(c.m, { x, z, y, vx: 0, vy: 0, vz: 0, mode: 'ground', speed: 0 }); };
const run = (w: World, s: number, f?: (t: number) => void) => { for (let t = 0; t < s; t += TICK) { f?.(t); w.step(); } };
const said = (w: World, p: Player) => w.events.flatMap((e) => (e.k === 'toast' && e.to === p.id ? [e.text] : []));

describe('world', () => {
  it('lets you befriend a stray by slow blinking', () => {
    const { w, p, me } = setup(), s = w.cats.find((c) => c.role === 'stray')!; put(s, 0.8, -26.5); put(me, 0.8, -28.3); me.m.yaw = 0; s.m.yaw = Math.PI; w.cats = [me, s]; w.traffic = [];
    run(w, 40, (t) => { if (s.gang < 0) { me.m.yaw = Math.atan2(s.m.x - me.m.x, s.m.z - me.m.z); if (Math.floor(t * 60) % 150 === 0) p.input.blink = true; } });
    expect(s.gang).toBe(p.gang); expect(p.stats.friends).toBe(1);
  });
  it('claims an empty block by marking three posts', () => {
    const { w, p, me } = setup(); w.cats = [me]; for (const q of w.town.blocks[8].posts) { put(me, q.x + 0.35, q.z); run(w, 2.6, () => { p.input.interact = true; }); p.input.interact = false; run(w, 0.1); } expect(w.turf[8].owner).toBe(p.gang);
  });
  it('starts a war on a rival post and flips the block when defenders are routed', () => {
    const { w, p, me } = setup(), q = w.town.blocks[5].posts[2]; put(me, q.x + 0.35, q.z); for (const c of w.cats) if (c !== me) put(c, -100, 100); run(w, 2.4, () => { me.hp = 100; p.input.interact = true; }); p.input.interact = false; expect(w.wars).toHaveLength(1);
    run(w, 40, () => { me.hp = 100; if (me.m.mode !== 'down') for (const c of w.cats) if (c.gang === 3 && c.hp > 0 && Math.hypot(c.m.x - me.m.x, c.m.z - me.m.z) < 20) w.hurt(c, 200, me); });
    expect(w.turf[5].owner).toBe(p.gang); expect(p.stats.takeovers).toBe(1); expect(said(w, p).join()).toContain('yours');
  });
  it('spills food from a toppled bin, which can be eaten', () => {
    const { w, p, me } = setup(); w.cats = [me]; const bin = w.town.items.find((i) => i.type === 'bin' && i.block === 9)!; w.smash(bin, 1, 0, 3); const l = w.loot[0]; expect(l).toBeTruthy(); put(me, l.x, l.z, l.y); p.input.interact = true; w.step(); p.input.interact = false; w.step(); expect(me.carry).not.toBe(''); run(w, 2.5, () => { p.input.interact = true; }); expect(p.stats.eaten).toBe(1); expect(p.mission).toBeGreaterThanOrEqual(1);
  });
  it('round-trips a save', () => {
    const { w, p } = setup(); w.turf[8].owner = p.gang; p.respect = 77; p.stats.eaten = 4; const s = w.cats.find((c) => c.role === 'stray')!; s.gang = p.gang; s.role = 'member'; s.name = 'Rememberme'; const d = JSON.parse(JSON.stringify(w.save(p.id))), w2 = new World(d.seed), p2 = w2.addPlayer(d.name, d.clan, d.color, d.look, d); expect(w2.turf[8].owner).toBe(p2.gang); expect(p2.respect).toBe(77); expect(w2.clan(p2.gang).map((c) => c.name)).toContain('Rememberme');
  });
  it('survives ten minutes of play without a broken state, faster than real time', () => {
    const { w, p, me } = setup(); let k = 0; const t0 = performance.now();
    run(w, 600, () => { k++; const i = p.input; const a = Math.sin(k / 400) * 3 + k / 900; i.mx = Math.sin(a); i.mz = Math.cos(a); i.sprint = k % 500 > 260; i.jump = k % 110 > 90; i.attack = k % 45 === 0; i.interact = k % 300 > 220; if (k % 3000 === 0) w.order(p, (['follow', 'hold', 'attack'] as const)[(k / 3000) % 3]); w.events.length = 0; });
    const el = performance.now() - t0; for (const c of w.cats) { for (const v of [c.m.x, c.m.y, c.m.z, c.m.yaw, c.hp]) expect(Number.isFinite(v)).toBe(true); expect(c.m.y).toBeGreaterThan(-0.3); } expect(Number.isFinite(me.m.x)).toBe(true); console.log(`600 s simulated in ${el.toFixed(0)} ms (${(el / 36000).toFixed(3)} ms per tick), cats ${w.cats.length}`); expect(el / 36000).toBeLessThan(2);
  }, 70000);
  it('has a reachable end', () => { const { w, p } = setup(); Object.assign(p.stats, { eaten: 1, friends: 1, roof: 1, caught: 3, takeovers: 1, defended: 1, leaders: ['Rusty', 'Duchess', 'Soot'] }); w.turf.forEach((t) => (t.owner = p.gang)); for (const c of w.cats.filter((c) => c.role === 'stray').slice(0, 4)) { c.gang = p.gang; c.role = 'member'; } run(w, 1, () => { w.events.length = 0; }); expect(p.mission).toBe(MISSIONS.length); });
});
