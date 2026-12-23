import { B, SIDES, type V3 } from './anatomy';

/**
 * Superficial muscles that shape the cat's outline. Each runs from an origin on one bone to
 * an insertion on another, in rest-pose metres (left side; the right is mirrored).
 * The baker builds the skin over their bellies; at run time the animator measures
 * each one's current length and thickens or thins it so its volume stays constant.
 * Attachments follow standard feline myology; radii are artistic estimates.
 */
export interface Muscle {
  name: string; o: number; op: V3; i: number; ip: V3;
  /** Bone under the belly, when the muscle spans two joints. */
  mid: number;
  /** Belly radius, sideways flattening, and where along its length the belly peaks. */
  r: number; f: number; peak: number;
  /** Limb whose load tenses it: 0 LF, 1 RF, 2 LH, 3 RH. */
  limb: number;
}
type Row = [name: string, o: string, op: V3, i: string, ip: V3, mid: string, r: number, f: number, peak: number];
// '*' in a bone name stands for the side.
const FORE: Row[] = [
  ['supraspinatus', 'scapula*', [0.0235, 0.234, 0.102], 'humerus*', [0.041, 0.189, 0.141], 'scapula*', 0.0125, 0.7, 0.55],
  ['infraspinatus', 'scapula*', [0.0245, 0.23, 0.079], 'humerus*', [0.0425, 0.184, 0.13], 'scapula*', 0.0135, 0.62, 0.5],
  ['deltoideus', 'scapula*', [0.033, 0.214, 0.1], 'humerus*', [0.0445, 0.156, 0.102], 'humerus*', 0.0092, 0.7, 0.5],
  ['triceps longus', 'scapula*', [0.031, 0.213, 0.078], 'radius*', [0.0405, 0.1275, 0.056], 'humerus*', 0.019, 0.6, 0.45],
  ['triceps lateralis', 'humerus*', [0.0445, 0.177, 0.121], 'radius*', [0.0425, 0.1275, 0.058], 'humerus*', 0.0125, 0.72, 0.5],
  ['biceps brachii', 'scapula*', [0.039, 0.183, 0.139], 'radius*', [0.0385, 0.112, 0.071], 'humerus*', 0.0088, 0.9, 0.5],
  ['carpal extensors', 'humerus*', [0.044, 0.128, 0.073], 'carpus*', [0.036, 0.036, 0.083], 'radius*', 0.0088, 0.85, 0.24],
  ['carpal flexors', 'humerus*', [0.0375, 0.123, 0.061], 'carpus*', [0.034, 0.037, 0.0725], 'radius*', 0.0096, 0.85, 0.26],
  ['pectoralis', 'T4', [0.007, 0.123, 0.108], 'humerus*', [0.038, 0.152, 0.1], 'T3', 0.0135, 1, 0.42],
  ['latissimus dorsi', 'T13', [0.022, 0.214, 0.0], 'humerus*', [0.036, 0.168, 0.106], 'T8', 0.021, 0.42, 0.55],
  ['trapezius', 'C6', [0.007, 0.214, 0.14], 'scapula*', [0.0225, 0.234, 0.095], 'T1', 0.0115, 0.7, 0.5],
  ['brachiocephalicus', 'C2', [0.016, 0.233, 0.168], 'humerus*', [0.041, 0.172, 0.124], 'C6', 0.0112, 0.7, 0.5],
];
const HIND: Row[] = [
  ['gluteus medius', 'sacrum', [0.0185, 0.2235, -0.116], 'femur*', [0.0355, 0.199, -0.149], 'sacrum', 0.0175, 0.75, 0.48],
  ['biceps femoris', 'sacrum', [0.0225, 0.197, -0.167], 'tibia*', [0.0445, 0.107, -0.091], 'femur*', 0.0225, 0.5, 0.48],
  ['semitendinosus', 'sacrum', [0.0185, 0.194, -0.1725], 'tibia*', [0.0385, 0.096, -0.11], 'femur*', 0.0135, 0.72, 0.4],
  ['semimembranosus', 'sacrum', [0.013, 0.188, -0.16], 'femur*', [0.033, 0.126, -0.086], 'femur*', 0.0195, 0.72, 0.45],
  ['quadriceps', 'femur*', [0.0335, 0.198, -0.127], 'tibia*', [0.0432, 0.115, -0.0715], 'femur*', 0.0195, 0.72, 0.42],
  ['sartorius', 'sacrum', [0.022, 0.218, -0.108], 'tibia*', [0.0395, 0.117, -0.0735], 'femur*', 0.0125, 0.6, 0.45],
  ['gastrocnemius', 'femur*', [0.0415, 0.123, -0.088], 'tarsus*', [0.035, 0.0625, -0.1765], 'tibia*', 0.0132, 0.85, 0.27],
  ['tibialis cranialis', 'tibia*', [0.0415, 0.112, -0.079], 'tarsus*', [0.0345, 0.05, -0.161], 'tibia*', 0.0078, 0.9, 0.28],
];
export const muscles: Muscle[] = [];
for (const [s, n] of SIDES) for (const [rows, l] of [[FORE, 0], [HIND, 2]] as const) for (const [name, o, op, i, ip, mid, r, f, peak] of rows) {
  const b = (q: string) => B[q.replace('*', n)], m = (p: V3): V3 => [s * p[0], p[1], p[2]];
  muscles.push({ name: `${name} ${n}`, o: b(o), op: m(op), i: b(i), ip: m(ip), mid: b(mid), r, f, peak, limb: l + (s > 0 ? 0 : 1) });
}
export const restLength = muscles.map((m) => Math.hypot(m.ip[0] - m.op[0], m.ip[1] - m.op[1], m.ip[2] - m.op[2]));
/** Fusiform belly profile, 0 at the tendons and 1 at the peak. */
export const profile = (t: number, peak: number) => { const u = t < peak ? (t / peak) * 0.5 : 0.5 + ((t - peak) / (1 - peak)) * 0.5; return Math.sin(Math.PI * Math.max(0, Math.min(1, u))) ** 0.8; };
