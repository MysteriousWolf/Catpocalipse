import type { World } from '../sim/world';
import type { CatView, Frame } from './protocol';
import { lerp, wrapAngle } from '../sim/math';

/** Projects world state into what one player may see. `a` interpolates between the last two ticks. */
export function frameFor(w: World, id: number, a = 1, radius = Infinity): Frame {
  const p = w.players.get(id)!, me = w.cat(p.cat)!, r2 = radius * radius, near = (o: { x: number; z: number }) => (o.x - me.m.x) ** 2 + (o.z - me.m.z) ** 2 < r2;
  const cats: CatView[] = []; for (const c of w.cats) { if (radius < Infinity && !near(c.m)) continue; const m = c.m; cats.push({ id: c.id, name: c.name, gang: c.gang, role: c.role, seed: c.seed, scale: c.scale, girth: c.girth, x: lerp(c.px, m.x, a), y: lerp(c.py, m.y, a), z: lerp(c.pz, m.z, a), yaw: c.pyaw + wrapAngle(m.yaw - c.pyaw) * a, vx: m.vx, vy: m.vy, vz: m.vz, mode: m.mode, nx: m.nx, nz: m.nz, crouch: m.crouch, charge: m.charge, roll: m.roll, stamina: m.stamina, act: c.act, actT: c.actT, posture: c.posture, anger: c.anger, fear: c.fear, joy: c.joy, look: c.look, hp: c.hp, hunger: c.hunger, wounds: c.wounds, scars: c.scars, carry: c.carry, trust: c.trust[p.id] ?? 0 }); }
  const all = radius === Infinity;
  return { cats, prey: all ? w.prey : w.prey.filter((q) => !q.gone && near(q)), loot: all ? w.loot : w.loot.filter(near), traffic: w.traffic, turf: w.turf, wars: w.wars, gangs: w.gangs, time: w.time, rain: w.rain, events: w.events.filter((e) => !('to' in e) || e.to === id), me: { id, cat: p.cat, gang: p.gang, order: p.order, respect: p.respect, mission: p.mission, stats: p.stats, mark: p.mark, prompt: p.prompt, fallen: p.fallen, cap: w.clanCap(p) } };
}
