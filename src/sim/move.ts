import { GRIP, type Collision, type Prim } from './collision';
import { clamp, wrapAngle } from './math';

/** Everything movement needs, as plain numbers so it can be sent, stored and replayed. */
export interface MoveState {
  x: number; y: number; z: number; vx: number; vy: number; vz: number; yaw: number;
  mode: 'ground' | 'air' | 'climb' | 'down';
  nx: number; nz: number; prim: number;
  speed: number; stamina: number; crouch: number; charge: number; roll: number; air: number; hold: number; held: boolean;
}
export interface MoveInput { mx: number; mz: number; sprint: boolean; crouch: boolean; jump: boolean }
export interface MoveMods { speed: number; jump: number }
export type MoveEvent = { k: 'jump'; v: number } | { k: 'land'; v: number; roll: number } | { k: 'bump'; prim: Prim; v: number } | { k: 'grab' } | { k: 'mantle' } | { k: 'slip' };

export const G = 9.81;
export const SPEED = { stalk: 0.55, walk: 2.1, sprint: 8.2, climb: 1.25 };
const R = 0.095, STEP = 0.16, BODY = 0.25, LOW = 0.15;
/** Highest standing leap: about 1.9 m, near the upper end reported for healthy domestic cats. */
export const MAX_LEAP = 1.9;

export const newMove = (x: number, y: number, z: number, yaw = 0): MoveState => ({ x, y, z, vx: 0, vy: 0, vz: 0, yaw, mode: 'ground', nx: 0, nz: 1, prim: -1, speed: 0, stamina: 1, crouch: 0, charge: 0, roll: 0, air: 0, hold: 0, held: false });

export interface Landing { x: number; y: number; z: number }
/** Looks along a heading for the ledge a cat would pick: something to jump up to, or across a gap to. */
export function findLanding(col: Collision, m: MoveState, dx: number, dz: number, maxUp: number, maxD = 3.3): Landing | null {
  let gap = false, prev = m.y;
  for (let d = 0.16; d <= maxD; d += 0.06) {
    const x = m.x + dx * d, z = m.z + dz * d, h = col.ground(x, z, m.y + maxUp, 0);
    const up = h - m.y;
    if (h - prev > 0.2 && up > 0.18 && col.ceiling(x, z, h + 0.02) > h + 0.24) {
      const wall = col.overlap(x, z, h + 0.1, h + 0.22, 0.02);
      if (!wall) { // move onto the surface rather than its lip, but not past a narrow one
        let w = 0; while (w < 0.16 && Math.abs(col.ground(x + dx * (w + 0.02), z + dz * (w + 0.02), m.y + maxUp, 0) - h) < 0.12) w += 0.02;
        const k = w >= 0.16 ? 0.12 : w * 0.5; return { x: x + dx * k, y: h, z: z + dz * k };
      }
    }
    if (up < -0.7) gap = true;
    else if (gap && up > -0.6 && m.y - col.terrain(m.x, m.z) > 0.7) return { x: x + dx * 0.12, y: h, z: z + dz * 0.12 };
    if (up > maxUp + 0.01) return null;
    prev = h;
  }
  return null;
}

export function stepMove(m: MoveState, i: MoveInput, dt: number, col: Collision, mod: MoveMods, ev: MoveEvent[]) {
  let il = Math.hypot(i.mx, i.mz); const ix = il > 1e-3 ? i.mx / il : 0, iz = il > 1e-3 ? i.mz / il : 0; il = Math.min(1, il);
  if (m.mode === 'down') { m.vx *= Math.exp(-5 * dt); m.vz *= Math.exp(-5 * dt); m.vy -= G * dt; const h = col.ground(m.x, m.z, m.y + STEP); m.y += m.vy * dt; if (m.y <= h) { m.y = h; m.vy = 0; } slide(m, m.vx * dt, m.vz * dt, col, null); m.speed = 0; return; }
  m.crouch += ((i.crouch ? 1 : 0) - m.crouch) * (1 - Math.exp(-10 * dt));
  if (m.mode === 'ground') {
    const running = i.sprint && il > 0.3 && m.stamina > 0.02 && !i.crouch;
    m.stamina = clamp(m.stamina + (running ? -0.075 : il > 0.1 ? 0.09 : 0.17) * dt, 0, 1);
    const want = il < 0.05 ? 0 : (i.crouch ? SPEED.stalk * (i.sprint ? 1.8 : 1) : running ? SPEED.sprint : SPEED.walk * il) * mod.speed * (m.charge > 0 ? 0.35 : 1);
    if (il > 0.05) {
      const diff = wrapAngle(Math.atan2(ix, iz) - m.yaw), rate = m.speed < 0.6 ? 9 : m.speed < 3 ? 7.5 : 4.6;
      m.yaw = wrapAngle(m.yaw + clamp(diff * 9, -rate, rate) * dt);
      const face = Math.max(0, Math.cos(diff)); const tgt = want * (Math.abs(diff) > 1.4 ? 0.12 : 0.35 + 0.65 * face);
      m.speed += clamp(tgt - m.speed, -26 * dt, (running ? 15 : 9) * dt);
    } else m.speed = Math.max(0, m.speed - 15 * dt);
    let fx = Math.sin(m.yaw), fz = Math.cos(m.yaw);
    // A cat that is not sprinting will not walk off an edge; it follows it.
    if (m.speed > 0.05 && m.speed < 3.2) {
      const a = 0.09, h = col.ground(m.x + fx * a, m.z + fz * a, m.y + STEP);
      if (h < m.y - 0.42) {
        col.ground(m.x, m.z, m.y + STEP); const p = col.last;
        if (p && p.kind === 0) {
          const along = p.hx > p.hz ? [p.c, -p.s] : [p.s, p.c]; const d = fx * along[0] + fz * along[1], sg = Math.sign(d) || 1;
          if (Math.abs(d) > 0.3 && col.ground(m.x + along[0] * sg * a, m.z + along[1] * sg * a, m.y + STEP) > m.y - 0.3) { fx = along[0] * sg * Math.abs(d); fz = along[1] * sg * Math.abs(d); if (Math.min(p.hx, p.hz) < 0.16) m.yaw = wrapAngle(m.yaw + wrapAngle(Math.atan2(fx, fz) - m.yaw) * (1 - Math.exp(-14 * dt))); } else { fx = fz = 0; m.speed *= 0.8; }
        } else { fx = fz = 0; m.speed *= 0.8; }
      }
    }
    m.vx = fx * m.speed; m.vz = fz * m.speed; m.vy = 0;
    const before = m.speed, hit = slide(m, m.vx * dt, m.vz * dt, col, null);
    if (hit) { const into = -(fx * hit.nx + fz * hit.nz); if (into > 0.5) { if (before > 3) ev.push({ k: 'bump', prim: hit.prim, v: before * into }); m.speed = Math.min(m.speed, before * (1 - into) + 0.25); } }
    const h = col.ground(m.x, m.z, m.y + STEP);
    if (h < m.y - 0.3) { m.mode = 'air'; m.air = 0; m.vy = 0; m.roll = 0; } else { if (h < m.y - 0.02 && before > 0.1) m.vy = -0.1; m.y = h; }
    // Coil, then spring.
    if (i.jump) { m.held = true; m.charge = Math.min(1, m.charge + dt / 0.42); }
    else if (m.held) {
      m.held = false; const c = m.charge; m.charge = 0;
      const dx = il > 0.1 ? ix : Math.sin(m.yaw), dz = il > 0.1 ? iz : Math.cos(m.yaw);
      const up = (0.85 + (MAX_LEAP - 0.85) * Math.min(1, c * 1.15)) * mod.jump, t = findLanding(col, m, dx, dz, up, 1.7 + c * 1.6 + m.speed * 0.12);
      if (t) {
        const dy = t.y - m.y, apex = Math.max(dy, 0) + 0.13 + Math.max(0, 0.12 - Math.abs(dy)) * 0.8, vy = Math.sqrt(2 * G * apex), T = vy / G + Math.sqrt((2 * (apex - dy)) / G), d = Math.hypot(t.x - m.x, t.z - m.z);
        m.vy = vy; m.vx = ((t.x - m.x) / d) * (d / T); m.vz = ((t.z - m.z) / d) * (d / T); m.yaw = Math.atan2(t.x - m.x, t.z - m.z); m.hold = T;
      } else {
        m.vy = (3.1 + c * 2.1) * Math.sqrt(mod.jump); const s = Math.max(m.speed, il > 0.1 ? 1.4 + c * 2.4 : 0); m.vx = dx * s; m.vz = dz * s; m.hold = 0;
      }
      m.y += 0.02; m.mode = 'air'; m.air = 0; m.roll = 0; m.stamina = Math.max(0, m.stamina - 0.03 - c * 0.03); ev.push({ k: 'jump', v: m.vy });
    }
    return;
  }
  if (m.mode === 'air') {
    m.air += dt; m.charge = 0; m.held = false; m.stamina = Math.min(1, m.stamina + 0.03 * dt);
    m.vy -= G * dt; if (m.vy < -24) m.vy = -24;
    // Righting reflex takes roughly a third of a second from fully inverted.
    if (m.roll) { const s = Math.sign(m.roll); m.roll -= s * Math.min(Math.abs(m.roll), 8.5 * dt * (m.air > 0.06 ? 1 : 0)); }
    if (il > 0.1 && m.air > m.hold) { m.vx += ix * 3.4 * dt; m.vz += iz * 3.4 * dt; }
    const sp = Math.hypot(m.vx, m.vz); if (sp > 9.5) { m.vx *= 9.5 / sp; m.vz *= 9.5 / sp; }
    if (sp > 0.6 && m.roll === 0) m.yaw = wrapAngle(m.yaw + wrapAngle(Math.atan2(m.vx, m.vz) - m.yaw) * (1 - Math.exp(-6 * dt)));
    const y1 = m.y + BODY; if (m.vy > 0) { const c = col.ceiling(m.x, m.z, m.y + 0.1); if (y1 + m.vy * dt > c) m.vy = 0; }
    const oy = m.y; m.y += m.vy * dt;
    let hit = slide(m, m.vx * dt, m.vz * dt, col, ev);
    if (hit) {
      // Claws go for the best hold in reach: the pipe or ivy, not the brick behind it.
      if (GRIP[hit.prim.mat] < 0.8) hit = col.overlap(m.x, m.z, m.y + 0.05, m.y + BODY, R + 0.09, 0.8) ?? hit;
      const into = -(ix * hit.nx + iz * hit.nz), vin = -(m.vx * hit.nx + m.vz * hit.nz), grip = GRIP[hit.prim.mat];
      const top = hit.prim.y1;
      if ((into > 0.35 || (il < 0.1 && vin > 0.8)) && m.roll === 0 && grip > 0 && m.stamina > 0.08 && hit.prim.kind !== 2 && m.y + 0.12 < top && m.y > col.terrain(m.x, m.z) + 0.08) {
        m.mode = 'climb'; m.prim = hit.prim.id; m.nx = hit.nx; m.nz = hit.nz; m.vx = m.vz = 0; m.vy = Math.max(0, m.vy) * grip; m.y += 0.12; attach(m, hit.prim); m.air = 0; ev.push({ k: 'grab' }); return;
      }
      if (vin > 0) { m.vx += hit.nx * vin; m.vz += hit.nz * vin; if (vin > 3.2) ev.push({ k: 'bump', prim: hit.prim, v: vin }); }
    }
    const h = col.ground(m.x, m.z, Math.max(oy, m.y) + 0.05);
    if (m.vy <= 0 && m.y <= h) { const v = -m.vy, r = Math.abs(m.roll); m.y = h; m.mode = 'ground'; m.speed = Math.hypot(m.vx, m.vz) * (v > 6 ? 0.5 : 0.92); m.vy = 0; m.roll = 0; m.hold = 0; ev.push({ k: 'land', v, roll: r }); }
    return;
  }
  // ---- climbing ----
  const p = col.prims[m.prim];
  if (!p || p.dead) { m.mode = 'air'; m.air = 0; return; }
  const grip = GRIP[p.mat], up = -(ix * m.nx + iz * m.nz) * il, tx = -m.nz, tz = m.nx, lat = (ix * tx + iz * tz) * il;
  m.stamina = Math.max(0, m.stamina - (grip > 0.8 ? (Math.abs(up) > 0.1 ? 0.055 : 0.02) : 0.9 * (1.1 - grip)) * dt);
  m.vy = Math.max(m.vy - G * dt * 1.2, up * SPEED.climb * (0.45 + grip * 0.55) * mod.speed * (i.sprint && up > 0 ? 1.5 : 1));
  if (grip < 0.8 && m.vy < 0.4) m.vy = Math.max(-1.4, m.vy - 2 * dt);
  if (m.stamina <= 0) { ev.push({ k: 'slip' }); drop(m, 1.0); m.roll = 2.4; return; }
  if (i.jump) { m.held = true; m.charge = Math.min(1, m.charge + dt / 0.35); }
  else if (m.held) { // kick off the surface
    const c = m.charge; m.held = false; m.charge = 0; const a = up > 0.3 ? 0.4 : 2.4 + c * 1.6; m.vx = m.nx * a + tx * lat * 1.5; m.vz = m.nz * a + tz * lat * 1.5; m.vy = up > 0.3 ? 3.4 : 2.6 + c;
    m.x += m.nx * (R + 0.03); m.z += m.nz * (R + 0.03); m.mode = 'air'; m.air = 0; m.hold = 0.15; if (a > 1) m.yaw = Math.atan2(m.nx, m.nz); ev.push({ k: 'jump', v: m.vy }); return;
  }
  m.y += m.vy * dt; m.vx = tx * lat * 0.7; m.vz = tz * lat * 0.7;
  if (p.kind === 1) { const a = Math.atan2(m.nx, m.nz) - (lat * 0.7 * dt) / p.hx; m.nx = Math.sin(a); m.nz = Math.cos(a); m.vx = m.vz = 0; } else { m.x += m.vx * dt; m.z += m.vz * dt; }
  if (!attach(m, p)) { drop(m, 0.6); return; }
  m.yaw = Math.atan2(-m.nx, -m.nz); m.speed = 0;
  const cx = m.x + m.nx * 0.08, cz = m.z + m.nz * 0.08; const c = col.ceiling(cx, cz, m.y); if (m.y + 0.2 > c) m.y = c - 0.2;
  if (m.y + 0.13 > p.y1) { // haul over the top
    const bx = m.x - m.nx * 0.1, bz = m.z - m.nz * 0.1; void bx; void bz;
    m.mode = 'air'; m.air = 0; m.hold = 0.3; m.y = p.y1 - 0.14; m.vy = 2.55; m.vx = -m.nx * 0.55; m.vz = -m.nz * 0.55; m.x += m.nx * 0.1; m.z += m.nz * 0.1; ev.push({ k: 'mantle' }); return;
  }
  const g = col.ground(cx + m.nx * 0.05, cz + m.nz * 0.05, m.y);
  if (m.y - 0.13 < g && m.vy <= 0) { m.x += m.nx * 0.18; m.z += m.nz * 0.18; m.y = g; m.vy = 0; m.mode = 'ground'; m.speed = 0; }
}

function drop(m: MoveState, push: number) { m.mode = 'air'; m.air = 0; m.hold = 0; m.x += m.nx * (R + 0.02); m.z += m.nz * (R + 0.02); m.vx = m.nx * push; m.vz = m.nz * push; m.vy = Math.min(0, m.vy); m.y -= 0.1; }

/** Projects a climbing cat onto the face it is holding. Returns false once it has left the surface. */
function attach(m: MoveState, p: Prim): boolean {
  const dx = m.x - p.x, dz = m.z - p.z;
  if (p.kind === 1) { m.x = p.x + m.nx * p.hx; m.z = p.z + m.nz * p.hx; return true; }
  let lx = dx * p.c - dz * p.s, lz = dx * p.s + dz * p.c; const nx = m.nx * p.c - m.nz * p.s, nz = m.nx * p.s + m.nz * p.c; let ok = true;
  if (Math.abs(nx) > Math.abs(nz)) { lx = Math.sign(nx) * p.hx; if (Math.abs(lz) > p.hz + 0.05) ok = false; lz = clamp(lz, -p.hz + 0.03, p.hz - 0.03); m.nx = Math.sign(nx) * p.c; m.nz = -Math.sign(nx) * p.s; }
  else { lz = Math.sign(nz) * p.hz; if (Math.abs(lx) > p.hx + 0.05) ok = false; lx = clamp(lx, -p.hx + 0.03, p.hx - 0.03); m.nx = Math.sign(nz) * p.s; m.nz = Math.sign(nz) * p.c; }
  m.x = p.x + lx * p.c + lz * p.s; m.z = p.z - lx * p.s + lz * p.c; return ok;
}

/** Moves horizontally with swept sub-steps and pushes out of walls. */
function slide(m: MoveState, dx: number, dz: number, col: Collision, air: MoveEvent[] | null) {
  const n = Math.max(1, Math.ceil(Math.hypot(dx, dz) / 0.05)); let first: ReturnType<Collision['overlap']> = null;
  const lo = m.y + (air ? 0.05 : STEP), hi = m.y + (m.crouch > 0.5 ? LOW : BODY);
  for (let k = 0; k < n; k++) {
    m.x += dx / n; m.z += dz / n;
    for (let it = 0; it < 3; it++) { const h = col.overlap(m.x, m.z, lo, Math.max(lo + 0.02, hi), R); if (!h) break; first ??= h; m.x += h.nx * (h.depth + 1e-4); m.z += h.nz * (h.depth + 1e-4); }
  }
  return first;
}
