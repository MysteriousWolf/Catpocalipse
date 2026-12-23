import { clamp } from './math';

/** How well claws hold: bark and timber are easy, brick is a scramble, metal and glass are hopeless. */
export const GRIP = { bark: 1, wood: 0.95, ivy: 1, brick: 0.32, plaster: 0.22, stone: 0.4, metal: 0, glass: 0, tile: 0.3, fabric: 0.8, leaf: 0 } as const;
export type Mat = keyof typeof GRIP;

export interface Prim {
  id: number; item: number; kind: 0 | 1 | 2; // box, vertical cylinder, gable roof
  x: number; z: number; y0: number; y1: number;
  hx: number; hz: number; c: number; s: number; // half extents and rotation (cylinder radius in hx)
  mat: Mat; dead?: boolean;
}
export interface Hit { nx: number; nz: number; prim: Prim; depth: number }

const CELL = 4;
/** Static collision world made of boxes, cylinders and gables in a spatial hash. No engine, so it runs anywhere. */
export class Collision {
  prims: Prim[] = [];
  private grid = new Map<number, Prim[]>();
  private stamp = 0; private seen = new Map<number, number>(); private buf: Prim[] = [];
  terrain: (x: number, z: number) => number = () => 0;

  add(p: Omit<Prim, 'id'>): Prim {
    const q = { ...p, id: this.prims.length } as Prim; this.prims.push(q);
    const e = q.kind === 1 ? q.hx : Math.hypot(q.hx, q.hz);
    for (let i = Math.floor((q.x - e) / CELL); i <= Math.floor((q.x + e) / CELL); i++) for (let j = Math.floor((q.z - e) / CELL); j <= Math.floor((q.z + e) / CELL); j++) {
      const k = (i + 512) * 1024 + j + 512; let a = this.grid.get(k); if (!a) this.grid.set(k, (a = [])); a.push(q);
    }
    return q;
  }
  /** Live primitives near a point. The returned array is reused: consume it before the next call. */
  near(x: number, z: number, r: number): Prim[] {
    const out = this.buf; out.length = 0; const st = ++this.stamp;
    for (let i = Math.floor((x - r) / CELL); i <= Math.floor((x + r) / CELL); i++) for (let j = Math.floor((z - r) / CELL); j <= Math.floor((z + r) / CELL); j++) {
      const a = this.grid.get((i + 512) * 1024 + j + 512); if (!a) continue;
      for (const p of a) if (!p.dead && this.seen.get(p.id) !== st) { this.seen.set(p.id, st); out.push(p); }
    }
    return out;
  }
  /** Top surface of a primitive at a point, or -Infinity outside its footprint grown by `r`. */
  topAt(p: Prim, x: number, z: number, r = 0): number {
    const dx = x - p.x, dz = z - p.z;
    if (p.kind === 1) return dx * dx + dz * dz <= (p.hx + r) ** 2 ? p.y1 : -Infinity;
    const lx = dx * p.c - dz * p.s, lz = dx * p.s + dz * p.c;
    if (Math.abs(lx) > p.hx + r || Math.abs(lz) > p.hz + r) return -Infinity;
    return p.kind === 0 ? p.y1 : p.y0 + (p.y1 - p.y0) * (1 - Math.min(1, Math.abs(lz) / p.hz));
  }
  /** Highest surface at or below yMax. */
  ground(x: number, z: number, yMax: number, r = 0.035): number { this.last = null; let h = this.terrain(x, z); for (const p of this.near(x, z, r)) { const t = this.topAt(p, x, z, r); if (t <= yMax && t > h) { h = t; this.last = p; } } return h; }
  /** Primitive that supplied the last ground() height, or null for terrain. */
  last: Prim | null = null;
  /** Lowest underside above y (for headroom). */
  ceiling(x: number, z: number, y: number, r = 0.05): number { let h = Infinity; for (const p of this.near(x, z, r)) if (p.y0 > y && p.y0 < h && this.topAt(p, x, z, r) > -Infinity) h = p.y0; return h; }
  /** Deepest overlap of a vertical capsule spanning [y0,y1] at a point; null when free. */
  overlap(x: number, z: number, y0: number, y1: number, r: number, minGrip = -1): Hit | null {
    let best: Hit | null = null;
    for (const p of this.near(x, z, r)) {
      if (p.y0 >= y1 || p.y1 <= y0 || GRIP[p.mat] < minGrip) continue;
      const dx = x - p.x, dz = z - p.z; let nx: number, nz: number, d: number;
      if (p.kind === 1) { const l = Math.hypot(dx, dz) || 1e-6; d = p.hx + r - l; nx = dx / l; nz = dz / l; }
      else {
        const lx = dx * p.c - dz * p.s, lz = dx * p.s + dz * p.c;
        if (p.kind === 2) { if (this.topAt(p, x, z, r) <= y0) continue; }
        const px = clamp(lx, -p.hx, p.hx), pz = clamp(lz, -p.hz, p.hz), ox = lx - px, oz = lz - pz, l = Math.hypot(ox, oz);
        let ux: number, uz: number;
        if (l > 1e-6) { if (l >= r) continue; ux = ox / l; uz = oz / l; d = r - l; }
        else { const ex = p.hx - Math.abs(lx), ez = p.hz - Math.abs(lz); if (ex < ez) { ux = Math.sign(lx) || 1; uz = 0; d = ex + r; } else { ux = 0; uz = Math.sign(lz) || 1; d = ez + r; } }
        nx = ux * p.c + uz * p.s; nz = -ux * p.s + uz * p.c;
      }
      if (d > 0 && (!best || d > best.depth)) best = { nx, nz, prim: p, depth: d };
    }
    return best;
  }
  /** Distance to the first obstruction along a ray, up to `max`. Used for sight lines and the camera. */
  ray(ox: number, oy: number, oz: number, dx: number, dy: number, dz: number, max: number, pad = 0, skip?: (p: Prim) => boolean): number {
    let best = max;
    for (let t = 0; t < max; t += CELL * 0.9) for (const p of this.near(ox + dx * t, oz + dz * t, CELL * 0.5 + pad)) {
      if (skip?.(p)) continue;
      let t0 = 0, t1 = best; const X = ox - p.x, Z = oz - p.z;
      const slab = (o: number, d: number, a: number, b: number) => { if (Math.abs(d) < 1e-9) { if (o < a || o > b) t1 = -1; return; } let u = (a - o) / d, v = (b - o) / d; if (u > v) [u, v] = [v, u]; if (u > t0) t0 = u; if (v < t1) t1 = v; };
      slab(oy, dy, p.y0 - pad, p.y1 + pad);
      if (p.kind === 1) { const a = dx * dx + dz * dz, b = X * dx + Z * dz, c = X * X + Z * Z - (p.hx + pad) ** 2, q = b * b - a * c; if (q < 0) continue; if (a > 1e-9) { const s = Math.sqrt(q); t0 = Math.max(t0, (-b - s) / a); t1 = Math.min(t1, (-b + s) / a); } }
      else { slab(X * p.c - Z * p.s, dx * p.c - dz * p.s, -p.hx - pad, p.hx + pad); slab(X * p.s + Z * p.c, dx * p.s + dz * p.c, -p.hz - pad, p.hz + pad); }
      if (t0 > t1) continue;
      if (p.kind === 2) { let hit = -1; for (let k = 0; k <= 12; k++) { const q = t0 + (t1 - t0) * k / 12; if (oy + dy * q < this.topAt(p, ox + dx * q, oz + dz * q, pad) + pad) { hit = q; break; } } if (hit < 0) continue; t0 = hit; }
      if (t0 < best) best = t0;
    }
    if (dy < -1e-4) for (let t = 0.1; t < best; t += 0.35) if (oy + dy * t < this.terrain(ox + dx * t, oz + dz * t) + pad) { best = t; break; }
    return best;
  }
}
