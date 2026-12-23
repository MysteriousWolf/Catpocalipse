/**
 * Feline skeleton in its rest (standing) pose.
 *
 * Units are metres. +Z is cranial (forward), +Y dorsal (up), +X the cat's left.
 * The vertebral formula is the full C7 T13 L7 S3(fused) Cd20, and every vertebra
 * is a real bone in the rig. See docs/ANATOMY.md for sources and for which
 * numbers are measured, which are proportional estimates, and which are artistic.
 *
 * Pure data and maths: no DOM and no three.js, so the baker can run it in Node.
 */
export type V3 = [number, number, number];

export interface BoneDef {
  name: string;
  parent: number;
  /** Joint position (proximal end) in the rest pose. */
  head: V3;
  /** Distal end in the rest pose. */
  tail: V3;
}

export const bones: BoneDef[] = [];
export const B: Record<string, number> = {};

function add(name: string, parent: string | null, head: V3, tail: V3): number {
  B[name] = bones.length;
  bones.push({ name, parent: parent === null ? -1 : B[parent], head, tail });
  return bones.length - 1;
}

/** Catmull-Rom through points, sampled uniformly enough to be re-measured. */
function curve(points: V3[], samples = 400): V3[] {
  const out: V3[] = [];
  const n = points.length - 1;
  for (let i = 0; i <= samples; i++) {
    const t = (i / samples) * n;
    const k = Math.min(n - 1, Math.floor(t));
    const f = t - k;
    const p0 = points[Math.max(0, k - 1)], p1 = points[k], p2 = points[k + 1], p3 = points[Math.min(n, k + 2)];
    const c = (a: number, b: number, d: number, e: number) =>
      0.5 * (2 * b + (d - a) * f + (2 * a - 5 * b + 4 * d - e) * f * f + (3 * b - a - 3 * d + e) * f * f * f);
    out.push([c(p0[0], p1[0], p2[0], p3[0]), c(p0[1], p1[1], p2[1], p3[1]), c(p0[2], p1[2], p2[2], p3[2])]);
  }
  return out;
}

/** Splits a curve into consecutive segments whose lengths follow `weights`. */
function divide(points: V3[], weights: number[]): V3[] {
  const c = curve(points);
  const acc = [0];
  for (let i = 1; i < c.length; i++)
    acc.push(acc[i - 1] + Math.hypot(c[i][0] - c[i - 1][0], c[i][1] - c[i - 1][1], c[i][2] - c[i - 1][2]));
  const total = acc[acc.length - 1];
  const sum = weights.reduce((a, b) => a + b, 0);
  const out: V3[] = [c[0]];
  let run = 0;
  for (const w of weights) {
    run += (w / sum) * total;
    let i = 1;
    while (i < acc.length - 1 && acc[i] < run) i++;
    const f = Math.min(1, (run - acc[i - 1]) / Math.max(1e-9, acc[i] - acc[i - 1]));
    out.push([0, c[i - 1][1] + (c[i][1] - c[i - 1][1]) * f, c[i - 1][2] + (c[i][2] - c[i - 1][2]) * f]);
  }
  return out;
}

// Pelvis is the root. The presacral column runs forward from the lumbosacral joint.
add('sacrum', null, [0, 0.223, -0.118], [0, 0.219, -0.158]);

const spinePath: V3[] = [
  [0, 0.223, -0.118], [0, 0.2275, -0.06], [0, 0.2275, 0.0], [0, 0.219, 0.06],
  [0, 0.206, 0.105], [0, 0.198, 0.133], [0, 0.212, 0.151], [0, 0.235, 0.166], [0, 0.251, 0.177],
];
// Relative vertebral body lengths, caudal to cranial: L7..L1, T13..T1, C7..C1.
const L = [15, 19, 19, 18.5, 17.5, 16.5, 15.5];
const T = [14.5, 13.5, 12, 10.5, 10, 9.5, 9.5, 9.5, 9.5, 9.5, 9.5, 9.5, 10];
const C = [9.5, 10, 11, 11.5, 12, 17, 8];
const col = divide(spinePath, [...L, ...T, ...C]);
let prev = 'sacrum';
let ci = 0;
for (let i = 7; i >= 1; i--) { add(`L${i}`, prev, col[ci], col[++ci]); prev = `L${i}`; }
for (let i = 13; i >= 1; i--) { add(`T${i}`, prev, col[ci], col[++ci]); prev = `T${i}`; }
for (let i = 7; i >= 1; i--) { add(`C${i}`, prev, col[ci], col[++ci]); prev = `C${i}`; }

/** Origin of head-local coordinates: the atlanto-occipital joint. */
export const HEAD: V3 = col[col.length - 1];
/** Overall head size, and foreshortening of the rostrum: cats have very short faces. */
export const HEAD_SCALE = 1.12;
export const shorten = (z: number) => (z > 45 ? 45 + (z - 45) * 0.8 : z);
/** Head-local millimetres before HEAD_SCALE, for the sculpting tools. */
export const rawHead = (x: number, y: number, z: number): V3 => [x / 1000, HEAD[1] + y / 1000, HEAD[2] + shorten(z) / 1000];
const scaled = (v: V3): V3 => [HEAD[0] + (v[0] - HEAD[0]) * HEAD_SCALE, HEAD[1] + (v[1] - HEAD[1]) * HEAD_SCALE, HEAD[2] + (v[2] - HEAD[2]) * HEAD_SCALE];
/** Convert head-local millimetres to rest-pose metres. */
export const headMM = (x: number, y: number, z: number): V3 => scaled(rawHead(x, y, z));
const h = headMM;
/** The jaw is modelled open by this angle so the oral cavity can be meshed. */
export const JAW_REST_OPEN = 0.26;
add('skull', 'C1', h(0, 0, 0), h(0, 3, 82));
add('mandible', 'skull', h(0, -7, 20), h(0, -16, 70));
for (const [s, n] of [[1, 'L'], [-1, 'R']] as const) add(`ear${n}`, 'skull', h(s * 21, 25, 16), h(s * 32, 62, 16));

const tailPath: V3[] = [[0, 0.219, -0.158], [0, 0.214, -0.2], [0, 0.2, -0.28], [0, 0.188, -0.36], [0, 0.182, -0.435]];
export const CAUDAL = 20;
const Cd = Array.from({ length: CAUDAL }, (_, i) => (i < 4 ? 9 + i * 1.5 : i < 9 ? 15 : 15 - (i - 9) * 0.45));
const tp = divide(tailPath, Cd);
prev = 'sacrum';
for (let i = 0; i < CAUDAL; i++) { add(`Cd${i + 1}`, prev, tp[i], tp[i + 1]); prev = `Cd${i + 1}`; }

export const SIDES = [[1, 'L'], [-1, 'R']] as const;
for (const [s, n] of SIDES) {
  // Thoracic limb. The scapula has no joint with the trunk: it hangs in a muscular
  // sling, so the animator both rotates and slides it.
  add(`scapula${n}`, 'T4', [s * 0.021, 0.238, 0.092], [s * 0.04, 0.187, 0.134]);
  add(`humerus${n}`, `scapula${n}`, [s * 0.04, 0.187, 0.134], [s * 0.041, 0.121, 0.066]);
  add(`radius${n}`, `humerus${n}`, [s * 0.041, 0.121, 0.066], [s * 0.034, 0.032, 0.078]);
  add(`carpus${n}`, `radius${n}`, [s * 0.034, 0.032, 0.078], [s * 0.034, 0.010, 0.094]);
  add(`manus${n}`, `carpus${n}`, [s * 0.034, 0.010, 0.094], [s * 0.034, 0.006, 0.116]);
  // Pelvic limb.
  add(`femur${n}`, 'sacrum', [s * 0.029, 0.196, -0.143], [s * 0.043, 0.121, -0.077]);
  add(`tibia${n}`, `femur${n}`, [s * 0.043, 0.121, -0.077], [s * 0.035, 0.058, -0.168]);
  add(`tarsus${n}`, `tibia${n}`, [s * 0.035, 0.058, -0.168], [s * 0.034, 0.010, -0.146]);
  add(`pes${n}`, `tarsus${n}`, [s * 0.034, 0.010, -0.146], [s * 0.034, 0.006, -0.122]);
}

export const BONE_COUNT = bones.length;
const EYE_RAW = 0.0104;
export const EYE_R = EYE_RAW * HEAD_SCALE;
export const rawEye = (s: number): V3 => rawHead(s * 16.4, 8.4, 43.5);
export const eyeCentre = (s: number): V3 => scaled(rawEye(s));
/** Orbital axis: cats look forward with roughly this much outward splay. */
export const eyeAxis = (s: number): V3 => { const v: V3 = [s * 0.27, 0.1, 1]; const l = Math.hypot(...v); return [v[0] / l, v[1] / l, v[2] / l]; };

export const boneLength = (name: string) => {
  const b = bones[B[name]];
  return Math.hypot(b.tail[0] - b.head[0], b.tail[1] - b.head[1], b.tail[2] - b.head[2]);
};
