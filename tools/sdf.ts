import type { V3 } from '../src/cat/anatomy';

/** Signed distance primitives plus a narrow-band surface-nets mesher. */
export type Influence = [bone: number, weight: number][];
export interface Prim {
  d: (x: number, y: number, z: number) => number;
  c: V3; r: number;          // bounding sphere, for culling
  k: number;                 // blend radius
  sub?: boolean;             // carve instead of add
  bone: (x: number, y: number, z: number) => Influence;
}
const len = Math.hypot;

export function cone(a: V3, b: V3, ra: number, rb: number, k: number, bone: Prim['bone'], sub = false): Prim {
  const dx = b[0] - a[0], dy = b[1] - a[1], dz = b[2] - a[2], L2 = dx * dx + dy * dy + dz * dz;
  return {
    k, bone, sub, c: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2], r: Math.sqrt(L2) / 2 + Math.max(ra, rb),
    d: (x, y, z) => {
      const t = Math.max(0, Math.min(1, ((x - a[0]) * dx + (y - a[1]) * dy + (z - a[2]) * dz) / L2));
      return len(x - a[0] - dx * t, y - a[1] - dy * t, z - a[2] - dz * t) - (ra + (rb - ra) * t);
    },
  };
}

/** Ellipsoid whose local Z axis points along `dir` and local Y is as close to up as possible. */
export function ell(c: V3, r: V3, k: number, bone: Prim['bone'], dir: V3 = [0, 0, 1], sub = false): Prim {
  const l = len(...dir); const f: V3 = [dir[0] / l, dir[1] / l, dir[2] / l];
  const up: V3 = Math.abs(f[1]) > 0.98 ? [0, 0, 1] : [0, 1, 0];
  let sx = up[1] * f[2] - up[2] * f[1], sy = up[2] * f[0] - up[0] * f[2], sz = up[0] * f[1] - up[1] * f[0];
  const sl = len(sx, sy, sz); sx /= sl; sy /= sl; sz /= sl;
  const ux = f[1] * sz - f[2] * sy, uy = f[2] * sx - f[0] * sz, uz = f[0] * sy - f[1] * sx;
  return {
    k, bone, sub, c, r: Math.max(...r),
    d: (x, y, z) => {
      const px = x - c[0], py = y - c[1], pz = z - c[2];
      const a = (px * sx + py * sy + pz * sz), b = (px * ux + py * uy + pz * uz), e = (px * f[0] + py * f[1] + pz * f[2]);
      const k0 = len(a / r[0], b / r[1], e / r[2]);
      const k1 = len(a / (r[0] * r[0]), b / (r[1] * r[1]), e / (r[2] * r[2]));
      return k1 < 1e-9 ? -Math.min(...r) : (k0 * (k0 - 1)) / k1;
    },
  };
}

const smin = (a: number, b: number, k: number) => {
  const h = Math.max(k - Math.abs(a - b), 0) / k;
  return Math.min(a, b) - h * h * k * 0.25;
};

export function evaluate(prims: Prim[], x: number, y: number, z: number): number {
  let d = 1;
  for (const p of prims) if (!p.sub) d = smin(d, p.d(x, y, z), p.k);
  for (const p of prims) if (p.sub) d = -smin(-d, p.d(x, y, z), p.k);
  return d;
}

export interface Mesh { pos: number[]; nrm: number[]; idx: number[] }

export function mesh(prims: Prim[], min: V3, max: V3, cell: number): Mesh {
  const BLK = 8;
  const nb = [0, 1, 2].map((i) => Math.ceil((max[i] - min[i]) / (cell * BLK)));
  const N = nb.map((n) => n * BLK + 1);
  const field = new Float32Array(N[0] * N[1] * N[2]).fill(1);
  const at = (i: number, j: number, k: number) => i + N[0] * (j + N[1] * k);
  const half = cell * BLK * 0.5, diag = half * Math.sqrt(3);
  const near = (cx: number, cy: number, cz: number, pad: number) =>
    prims.filter((p) => len(cx - p.c[0], cy - p.c[1], cz - p.c[2]) - p.r < pad + p.k + 0.012);
  for (let bk = 0; bk < nb[2]; bk++) for (let bj = 0; bj < nb[1]; bj++) for (let bi = 0; bi < nb[0]; bi++) {
    const cx = min[0] + bi * BLK * cell + half, cy = min[1] + bj * BLK * cell + half, cz = min[2] + bk * BLK * cell + half;
    const loc = near(cx, cy, cz, diag);
    if (!loc.some((p) => !p.sub)) continue;
    for (let k = 0; k <= BLK; k++) for (let j = 0; j <= BLK; j++) for (let i = 0; i <= BLK; i++) {
      const gi = bi * BLK + i, gj = bj * BLK + j, gk = bk * BLK + k;
      field[at(gi, gj, gk)] = evaluate(loc, min[0] + gi * cell, min[1] + gj * cell, min[2] + gk * cell);
    }
  }
  const vid = new Int32Array(field.length).fill(-1);
  const pos: number[] = [], idx: number[] = [];
  const corner = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
  const edges = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
  const v = new Float32Array(8);
  for (let k = 0; k < N[2] - 1; k++) for (let j = 0; j < N[1] - 1; j++) for (let i = 0; i < N[0] - 1; i++) {
    let mask = 0;
    for (let c = 0; c < 8; c++) { v[c] = field[at(i + corner[c][0], j + corner[c][1], k + corner[c][2])]; if (v[c] < 0) mask |= 1 << c; }
    if (mask === 0 || mask === 255) continue;
    let x = 0, y = 0, z = 0, n = 0;
    for (const [a, b] of edges) if ((v[a] < 0) !== (v[b] < 0)) {
      const t = v[a] / (v[a] - v[b]);
      x += corner[a][0] + (corner[b][0] - corner[a][0]) * t;
      y += corner[a][1] + (corner[b][1] - corner[a][1]) * t;
      z += corner[a][2] + (corner[b][2] - corner[a][2]) * t; n++;
    }
    vid[at(i, j, k)] = pos.length / 3;
    pos.push(min[0] + (i + x / n) * cell, min[1] + (j + y / n) * cell, min[2] + (k + z / n) * cell);
  }
  const quad = (a: number, b: number, c: number, d: number, flip: boolean) => {
    if (a < 0 || b < 0 || c < 0 || d < 0) return;
    if (flip) idx.push(a, c, b, a, d, c); else idx.push(a, b, c, a, c, d);
  };
  for (let k = 1; k < N[2] - 1; k++) for (let j = 1; j < N[1] - 1; j++) for (let i = 1; i < N[0] - 1; i++) {
    const s = field[at(i, j, k)] < 0;
    if (s !== field[at(i + 1, j, k)] < 0) quad(vid[at(i, j - 1, k - 1)], vid[at(i, j, k - 1)], vid[at(i, j, k)], vid[at(i, j - 1, k)], !s);
    if (s !== field[at(i, j + 1, k)] < 0) quad(vid[at(i - 1, j, k - 1)], vid[at(i - 1, j, k)], vid[at(i, j, k)], vid[at(i, j, k - 1)], !s);
    if (s !== field[at(i, j, k + 1)] < 0) quad(vid[at(i - 1, j - 1, k)], vid[at(i, j - 1, k)], vid[at(i, j, k)], vid[at(i - 1, j, k)], !s);
  }
  const nrm: number[] = [];
  const e = cell * 0.7;
  for (let i = 0; i < pos.length; i += 3) {
    const x = pos[i], y = pos[i + 1], z = pos[i + 2];
    const loc = near(x, y, z, 0.004);
    const nx = evaluate(loc, x + e, y, z) - evaluate(loc, x - e, y, z);
    const ny = evaluate(loc, x, y + e, z) - evaluate(loc, x, y - e, z);
    const nz = evaluate(loc, x, y, z + e) - evaluate(loc, x, y, z - e);
    const l = len(nx, ny, nz) || 1;
    nrm.push(nx / l, ny / l, nz / l);
  }
  return { pos, nrm, idx };
}

/** Uniformly scales a primitive about a point. */
export function scalePrim(p: Prim, o: V3, s: number): Prim {
  const f = (v: number, i: number) => o[i] + (v - o[i]) / s;
  return { ...p, c: [o[0] + (p.c[0] - o[0]) * s, o[1] + (p.c[1] - o[1]) * s, o[2] + (p.c[2] - o[2]) * s], r: p.r * s, k: p.k * s,
    d: (x, y, z) => s * p.d(f(x, 0), f(y, 1), f(z, 2)), bone: (x, y, z) => p.bone(f(x, 0), f(y, 1), f(z, 2)) };
}
