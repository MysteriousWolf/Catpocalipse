/** Bakes the cat's skin, skeleton and hard parts to public/cat.bin. Run: npm run bake */
import { writeFileSync } from 'node:fs';
import { MeshoptSimplifier } from 'meshoptimizer';
import { B, BONE_COUNT, HEAD, HEAD_SCALE, rawHead as h, SIDES, type V3 } from '../src/cat/anatomy';
import { coat, jaw, muscleSkin, skinPrims } from './body';
import { cone, ell, evaluate, mesh, scalePrim, type Influence, type Mesh, type Prim } from './sdf';
import { skeletonGroups } from './skeleton';

const t0 = Date.now();
await MeshoptSimplifier.ready;
const prims = skinPrims();
const body = mesh(prims, [-0.09, -0.006, -0.455], [0.09, 0.345, 0.3], 0.00165);
const n = body.pos.length / 3;
console.log(`skin: ${n} verts, ${body.idx.length / 3} tris (${Date.now() - t0} ms)`);

const adds = prims.filter((p) => !p.sub);
const skinIdx = new Uint8Array(n * 4), skinWt = new Uint8Array(n * 4);
let flow = new Float32Array(n * 3), length = new Float32Array(n);
const dense = new Float32Array(n * BONE_COUNT), mus = new Uint8Array(n * 4);
const bare = new Float32Array(n), inner = new Float32Array(n), ao = new Float32Array(n);
for (let i = 0; i < n; i++) {
  const x = body.pos[i * 3], y = body.pos[i * 3 + 1], z = body.pos[i * 3 + 2];
  const nx = body.nrm[i * 3], ny = body.nrm[i * 3 + 1], nz = body.nrm[i * 3 + 2];
  const near = adds.filter((p) => Math.hypot(x - p.c[0], y - p.c[1], z - p.c[2]) - p.r < 0.03);
  const ds = near.map((p) => p.d(x, y, z)); const min = Math.min(...ds);
  const acc = new Map<number, number>();
  const fine = z > 0.2 || y < 0.03;                                    // tighter blending on face and paws
  const sigma = fine ? 0.0022 : 0.0065;
  near.forEach((p, j) => { const w = Math.exp(-(ds[j] - min) / sigma); if (w > 0.01) for (const [b, v] of p.bone(x, y, z)) acc.set(b, (acc.get(b) ?? 0) + w * v); });
  const top = [...acc].sort((a, b) => b[1] - a[1]).slice(0, 4), sum = top.reduce((a, b) => a + b[1], 0);
  for (const [b, w] of top) dense[i * BONE_COUNT + b] = w / sum;
  const ms = muscleSkin(x, y, z); mus.set([ms[0], ms[1], Math.round(ms[2] * 255), Math.round(ms[3] * 255)], i * 4);
  const inf: Influence = top.map(([b, w]) => [b, w / sum]);
  const c = coat(x, y, z, nx, ny, nz, inf);
  flow.set(c.flow, i * 3); length[i] = c.len; bare[i] = c.bare; inner[i] = c.inner;
  const loc = prims.filter((p) => Math.hypot(x - p.c[0], y - p.c[1], z - p.c[2]) - p.r < 0.05);
  let o = 0; for (const s of [0.006, 0.014, 0.03]) o += Math.max(0, Math.min(1, evaluate(loc, x + nx * s, y + ny * s, z + nz * s) / s));
  ao[i] = o / 3;
}
// Relax the coat so hair tracts turn smoothly instead of snapping at bone boundaries.
const adj: number[][] = Array.from({ length: n }, () => []);
for (let i = 0; i < body.idx.length; i += 3) for (let k = 0; k < 3; k++) adj[body.idx[i + k]].push(body.idx[i + (k + 1) % 3]);
for (let it = 0; it < 14; it++) {
  const f2 = flow.slice(), l2 = length.slice();
  for (let i = 0; i < n; i++) { for (const j of adj[i]) { f2[i * 3] += flow[j * 3]; f2[i * 3 + 1] += flow[j * 3 + 1]; f2[i * 3 + 2] += flow[j * 3 + 2]; l2[i] += length[j]; } const c = adj[i].length + 1; f2[i * 3] /= c; f2[i * 3 + 1] /= c; f2[i * 3 + 2] /= c; l2[i] = it < 5 ? l2[i] / c : length[i]; }
  flow = f2; length = l2;
}
for (let i = 0; i < n; i++) length[i] *= 1 - bare[i];
// Relax skin weights too, so joints bend as folds of skin and not as creases. The face, ears and toes stay crisp.
{
  let W = dense, W2 = new Float32Array(W.length);
  for (let it = 0; it < 16; it++) {
    for (let i = 0; i < n; i++) {
      const y = body.pos[i * 3 + 1], z = body.pos[i * 3 + 2], o = i * BONE_COUNT, a = adj[i];
      if ((z > 0.205 && y > 0.2) || (y < 0.03 && it > 2) || !a.length) { for (let b = 0; b < BONE_COUNT; b++) W2[o + b] = W[o + b]; continue; }
      const k = 0.62 / a.length; for (let b = 0; b < BONE_COUNT; b++) W2[o + b] = W[o + b] * 0.38;
      for (const j of a) for (let b = 0, q = j * BONE_COUNT; b < BONE_COUNT; b++) W2[o + b] += W[q + b] * k;
    }
    [W, W2] = [W2, W];
  }
  for (let i = 0; i < n; i++) {
    const top = Array.from(W.subarray(i * BONE_COUNT, (i + 1) * BONE_COUNT), (w, b) => [b, w] as [number, number]).filter((q) => q[1] > 0.004).sort((a, b) => b[1] - a[1]).slice(0, 4), sum = top.reduce((a, b) => a + b[1], 0);
    let left = 255; top.forEach(([b, w], j) => { const q = j === top.length - 1 ? left : Math.min(left, Math.round((w / sum) * 255)); left -= q; skinIdx[i * 4 + j] = b; skinWt[i * 4 + j] = q; });
  }
}

let header: Record<string, { type: string; off: number; len: number }> = {};
let chunks: Buffer[] = []; let off = 0;
function flush(file: string) {
  const json = Buffer.from(JSON.stringify(header)); const pad = (4 - (json.length % 4)) % 4;
  const head = Buffer.alloc(4); head.writeUInt32LE(json.length + pad);
  writeFileSync(file, Buffer.concat([head, json, Buffer.alloc(pad, 32), ...chunks]));
  console.log(`${file} ${(off / 1024).toFixed(0)} KiB (${Date.now() - t0} ms)`); header = {}; chunks = []; off = 0;
}
function put(name: string, a: Float32Array | Uint8Array | Int8Array | Uint16Array | Uint32Array) {
  const b = Buffer.from(a.buffer, a.byteOffset, a.byteLength); const pad = (4 - (b.length % 4)) % 4;
  header[name] = { type: a.constructor.name, off, len: a.length }; chunks.push(b, Buffer.alloc(pad)); off += b.length + pad;
}
const s8 = (v: number) => Math.max(-127, Math.min(127, Math.round(v * 127))), u8 = (v: number) => Math.max(0, Math.min(255, Math.round(v * 255)));

// Simplify in a space where the face and paws are enlarged, so they keep their detail.
const warped = new Float32Array(body.pos.length);
for (let i = 0; i < n; i++) { const z = body.pos[i * 3 + 2], y = body.pos[i * 3 + 1]; const g = z > 0.2 ? 1 + 1.6 * Math.min(1, (z - 0.2) / 0.03) : y < 0.022 ? 1.35 : 1; const c: V3 = z > 0.2 ? [0, 0.262, 0.2] : [0, 0.022, z]; for (let k = 0; k < 3; k++) warped[i * 3 + k] = c[k] + (body.pos[i * 3 + k] - c[k]) * g; }
const src = Uint32Array.from(body.idx);
[17000, 6500, 1900, 620].forEach((tris, lod) => {
  const [idx, err] = MeshoptSimplifier.simplify(src, warped, 3, tris * 3, 1, []);
  const [remap, count] = MeshoptSimplifier.compactMesh(idx);
  const P = new Float32Array(count * 3), N = new Int8Array(count * 4), F = new Int8Array(count * 4), A = new Uint8Array(count * 4), SI = new Uint8Array(count * 4), SW = new Uint8Array(count * 4), MU = new Uint8Array(count * 4);
  for (let i = 0; i < n; i++) {
    const r = remap[i]; if (r === 0xffffffff) continue;
    P.set(body.pos.slice(i * 3, i * 3 + 3), r * 3);
    const N3 = body.nrm.slice(i * 3, i * 3 + 3); N.set(N3.map(s8), r * 4);
    const f = [flow[i * 3], flow[i * 3 + 1], flow[i * 3 + 2]], d = f[0] * N3[0] + f[1] * N3[1] + f[2] * N3[2];
    const t = f.map((v, k) => v - N3[k] * d), l = Math.hypot(...t) || 1; F.set(t.map((v) => s8(v / l)), r * 4);
    A.set([u8(length[i] / 0.03), u8(bare[i]), u8(inner[i]), u8(ao[i])], r * 4);
    SI.set(skinIdx.subarray(i * 4, i * 4 + 4), r * 4); MU.set(mus.subarray(i * 4, i * 4 + 4), r * 4); SW.set(skinWt.subarray(i * 4, i * 4 + 4), r * 4);
  }
  put(`lod${lod}.pos`, P); put(`lod${lod}.nrm`, N); put(`lod${lod}.flow`, F); put(`lod${lod}.fur`, A); put(`lod${lod}.si`, SI); put(`lod${lod}.sw`, SW); put(`lod${lod}.mu`, MU); put(`lod${lod}.idx`, Uint16Array.from(idx));
  console.log(`lod${lod}: ${count} verts, ${idx.length / 3} tris, err ${err.toFixed(4)}`);
});

/** Rigid multi-part meshes: one bone index per vertex. */
function rigid(name: string, groups: { bone: number; prims: Prim[]; mat?: number }[], cell: number, ratio: number) {
  const P: number[] = [], N: number[] = [], S: number[] = [], I: number[] = [];
  for (const g of groups) {
    const lo: V3 = [9, 9, 9], hi: V3 = [-9, -9, -9];
    for (const p of g.prims) if (!p.sub) for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], p.c[k] - p.r - cell * 3); hi[k] = Math.max(hi[k], p.c[k] + p.r + cell * 3); }
    const m: Mesh = mesh(g.prims, lo, hi, cell); const base = P.length / 3; if (!m.idx.length) continue;
    const [idx] = MeshoptSimplifier.simplify(Uint32Array.from(m.idx), Float32Array.from(m.pos), 3, Math.max(24, Math.floor(m.idx.length * ratio / 3)) * 3, 0.5, []);
    const [remap, c] = MeshoptSimplifier.compactMesh(idx); const p2 = new Array(c * 3), n2 = new Array(c * 3);
    for (let i = 0; i < m.pos.length / 3; i++) { const r = remap[i]; if (r === 0xffffffff) continue; for (let k = 0; k < 3; k++) { p2[r * 3 + k] = m.pos[i * 3 + k]; n2[r * 3 + k] = m.nrm[i * 3 + k]; } }
    for (const v of p2) P.push(v); for (const v of n2) N.push(v); for (let i = 0; i < c; i++) S.push(g.bone, g.mat ?? 0, 0, 0); for (const v of idx) I.push(v + base);
  }
  put(`${name}.pos`, Float32Array.from(P)); const N4 = new Int8Array(P.length / 3 * 4); for (let i = 0; i < P.length / 3; i++) for (let k = 0; k < 3; k++) N4[i * 4 + k] = s8(N[i * 3 + k]);
  put(`${name}.nrm`, N4); put(`${name}.bone`, Uint8Array.from(S)); put(`${name}.idx`, Uint32Array.from(I));
  console.log(`${name}: ${P.length / 3} verts, ${I.length / 3} tris`);
}
// Teeth, tongue and claws. mat: 0 enamel, 1 tongue, 2 claw.
const nb = () => [] as Influence, hard: { bone: number; prims: Prim[]; mat: number }[] = [];
for (const [s, side] of SIDES) {
  hard.push({ bone: B.skull, mat: 0, prims: [cone(h(s * 6.2, -7, 74), h(s * 6.4, -17.5, 73), 0.0018, 0.0004, 0.001, nb)] });
  hard.push({ bone: B.mandible, mat: 0, prims: [cone(jaw(s * 4.9, -12, 71), jaw(s * 5.3, -5, 72), 0.0016, 0.0004, 0.001, nb)] });
  for (const [bn, zc, zo] of [['manus', 0.034, [0.1165, 0.1232]], ['pes', 0.034, [-0.1215, -0.115]]] as const) for (const [dx, o] of [[-10, 0], [-3.7, 1], [3.7, 1], [10, 0]])
    hard.push({ bone: B[bn + side], mat: 2, prims: [cone([s * (zc + dx / 1000), 0.0098, zo[o]], [s * (zc + dx / 1000), 0.0088, zo[o] + 0.0035], 0.0011, 0.0009, 0.001, nb), cone([s * (zc + dx / 1000), 0.0088, zo[o] + 0.0035], [s * (zc + dx / 1000), 0.005, zo[o] + 0.0062], 0.0009, 0.0002, 0.001, nb)] });
}
for (let i = -2; i <= 2; i++) hard.push({ bone: B.skull, mat: 0, prims: [ell(h(i * 1.5, -9.5, 78 - Math.abs(i) * 0.5), [0.0008, 0.0018, 0.0007], 0.001, nb)] });
hard.push({ bone: B.mandible, mat: 1, prims: [ell(jaw(0, -9.6, 52), [0.0062, 0.0017, 0.0165], 0.002, nb, [0, -0.2, 1])] });
for (const g of hard) if (g.bone === B.skull || g.bone === B.mandible) g.prims = g.prims.map((p) => scalePrim(p, HEAD, HEAD_SCALE));
rigid('hard', hard, 0.0004, 0.12);

flush('public/cat.bin');
if (!process.argv.includes('--fast')) { rigid('bones', skeletonGroups(), 0.0007, 0.08); flush('public/skeleton.bin'); }
