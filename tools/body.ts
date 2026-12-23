import { B, bones, CAUDAL, eyeAxis, rawEye, HEAD, HEAD_SCALE, headMM, rawHead as h, JAW_REST_OPEN, SIDES, type V3 } from '../src/cat/anatomy';
import { muscles, profile, type Muscle } from '../src/cat/muscles';
import { cone, ell, scalePrim, type Influence, type Prim } from './sdf';

const one = (n: string) => { const i: Influence = [[B[n], 1]]; return () => i; };
const mix = (a: string, b: string, w: number) => { const i: Influence = [[B[a], w], [B[b], 1 - w]]; return () => i; };
const spine = [...Array.from({ length: 7 }, (_, i) => `L${7 - i}`), ...Array.from({ length: 13 }, (_, i) => `T${13 - i}`), ...Array.from({ length: 7 }, (_, i) => `C${7 - i}`)];
const mid = (n: string): V3 => { const b = bones[B[n]]; return [(b.head[0] + b.tail[0]) / 2, (b.head[1] + b.tail[1]) / 2, (b.head[2] + b.tail[2]) / 2]; };
const mids = spine.map((n) => ({ b: B[n], m: mid(n) }));
mids.unshift({ b: B.sacrum, m: mid('sacrum') });

/** Trunk skin follows the vertebrae above it, blended across a few segments. */
const vertebral = (_x: number, y: number, z: number): Influence => {
  // Project onto the column mostly by z; the neck rises, so let y contribute there.
  const w = mids.map((v) => { const dz = z - v.m[2], dy = z > 0.13 ? (y - v.m[1]) * 0.55 : 0; return [v.b, Math.exp(-(dz * dz + dy * dy) / (2 * 0.017 ** 2))] as [number, number]; });
  const top = w.sort((a, b) => b[1] - a[1]).slice(0, 4);
  const s = top.reduce((a, b) => a + b[1], 0) || 1;
  return top.map(([b, v]) => [b, v / s]);
};

/** Trunk cross-sections: z, centre height, half width, half height. Deeper than wide, as in life. */
const SEC: [number, number, number, number][] = [
  [-0.172, 0.2, 0.013, 0.02], [-0.155, 0.196, 0.026, 0.032], [-0.125, 0.188, 0.0335, 0.042], [-0.095, 0.183, 0.036, 0.0485],
  [-0.06, 0.1785, 0.0415, 0.0535], [-0.02, 0.1735, 0.0455, 0.0575], [0.02, 0.169, 0.0465, 0.06], [0.055, 0.1665, 0.0435, 0.0615],
  [0.085, 0.1675, 0.0375, 0.0585], [0.112, 0.1725, 0.0305, 0.05], [0.135, 0.18, 0.024, 0.039], [0.152, 0.187, 0.018, 0.029],
];
/** A muscle belly: tapers to tendons, flattened against the body, and rides on the bones it crosses. */
function belly(m: Muscle): Prim {
  const [a, b] = [m.op, m.ip], D = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], L2 = D[0] ** 2 + D[1] ** 2 + D[2] ** 2, ten = Math.min(0.0035, m.r * 0.35);
  const at = (x: number, y: number, z: number) => Math.max(0, Math.min(1, ((x - a[0]) * D[0] + (y - a[1]) * D[1] + (z - a[2]) * D[2]) / L2));
  const st = (v: number) => { v = Math.max(0, Math.min(1, v)); return v * v * (3 - 2 * v); };
  return {
    k: Math.min(0.014, 0.004 + m.r * 0.55), c: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2], r: Math.sqrt(L2) / 2 + m.r,
    d: (x, y, z) => { const t = at(x, y, z), r = ten + (m.r - ten) * profile(t, m.peak); return (Math.hypot((x - a[0] - D[0] * t) / m.f, y - a[1] - D[1] * t, z - a[2] - D[2] * t) - r) * m.f; },
    bone: (x, y, z) => { const t = at(x, y, z), wo = 1 - st(t / 0.42), wi = st((t - 0.62) / 0.38); return ([[m.o, wo], [m.mid, 1 - wo - wi], [m.i, wi]] as Influence).filter((q) => q[1] > 0.001); },
  };
}

function trunk(): Prim {
  return {
    k: 0.02, c: [0, 0.18, -0.01], r: 0.19, bone: vertebral,
    d: (x, y, z) => {
      const z0 = SEC[0][0], z1 = SEC[SEC.length - 1][0];
      const zc = Math.max(z0, Math.min(z1, z));
      let i = 0; while (i < SEC.length - 2 && SEC[i + 1][0] < zc) i++;
      let t = (zc - SEC[i][0]) / (SEC[i + 1][0] - SEC[i][0]); t = t * t * (3 - 2 * t) * 0.35 + t * 0.65;
      const L = (n: number) => SEC[i][n] + (SEC[i + 1][n] - SEC[i][n]) * t;
      const cy = L(1), rx = L(2), ry = L(3), py = y - cy;
      const k0 = Math.hypot(x / rx, py / ry), k1 = Math.hypot(x / (rx * rx), py / (ry * ry));
      const d = k1 < 1e-9 ? -rx : (k0 * (k0 - 1)) / k1;
      const dz = Math.abs(z - zc);
      return dz > 0 ? Math.hypot(Math.max(d, 0), dz) + Math.min(d, 0) * 0.2 : d;
    },
  };
}

const HINGE = h(0, -7, 20);
/** Closed-jaw head millimetres to the slightly open modelling pose. */
export const jaw = (x: number, y: number, z: number): V3 => {
  const p = h(x, y, z); const c = Math.cos(JAW_REST_OPEN), s = Math.sin(JAW_REST_OPEN);
  const dy = p[1] - HINGE[1], dz = p[2] - HINGE[2];
  return [p[0], HINGE[1] + dy * c - dz * s, HINGE[2] + dy * s + dz * c];
};
const mm = (v: V3): V3 => [v[0] / 1000, v[1] / 1000, v[2] / 1000];

export function skinPrims(): Prim[] {
  const P: Prim[] = [trunk()];
  // --- neck: cervical column plus splenius/sternocephalicus bulk ---
  P.push(cone([0, 0.193, 0.118], headMM(0, 2, 6), 0.0355, 0.028, 0.022, vertebral));
  P.push(cone([0, 0.168, 0.137], headMM(0, -9, 12), 0.027, 0.021, 0.02, vertebral));

  // --- tail ---
  for (let i = 0; i < CAUDAL; i++) {
    const b = bones[B[`Cd${i + 1}`]]; const r = (t: number) => 0.0112 - 0.0066 * (t / CAUDAL);
    P.push(cone(b.head, b.tail, r(i), r(i + 1), i < 2 ? 0.014 : 0.005, one(b.name)));
  }

  for (const [s, n] of SIDES) {
    const S = (x: number, y: number, z: number): V3 => [s * x, y, z];
    const bn = (b: string) => bones[B[b + n]];
    // --- shoulder and forelimb: bone cores; the muscles are added below ---
    P.push(cone(S(0.0215, 0.235, 0.092), bn('scapula').tail, 0.0065, 0.0115, 0.014, one('scapula' + n)));
    P.push(cone(S(0.0225, 0.234, 0.08), S(0.0225, 0.236, 0.102), 0.0055, 0.0055, 0.01, one('scapula' + n)));      // dorsal border of the blade
    P.push(cone(bn('humerus').head, bn('humerus').tail, 0.0125, 0.0095, 0.011, one('humerus' + n)));
    P.push(ell(S(0.041, 0.1255, 0.0575), [0.0068, 0.0078, 0.0068], 0.008, mix('radius' + n, 'humerus' + n, 0.75)));  // olecranon
    P.push(cone(bn('radius').head, bn('radius').tail, 0.0088, 0.0066, 0.008, one('radius' + n)));
    P.push(cone(bn('carpus').head, bn('carpus').tail, 0.008, 0.0092, 0.007, one('carpus' + n)));
    P.push(ell(S(0.034, 0.0105, 0.1), [0.0128, 0.0095, 0.0145], 0.006, mix('manus' + n, 'carpus' + n, 0.6)));
    [[-10, 109], [-3.7, 115.5], [3.7, 115.5], [10, 109]].forEach(([dx, z]) =>
      P.push(ell(S(0.034 + dx / 1000, 0.0078, z / 1000), [0.0049, 0.0066, 0.0088], 0.0028, one('manus' + n), [s * dx * 0.012, -0.08, 1])));
    P.push(ell(S(0.0345, 0.0035, 0.0985), [0.0082, 0.0032, 0.0062], 0.003, one('manus' + n)));    // metacarpal pad
    // --- hip and hindlimb ---
    P.push(cone(bn('femur').head, bn('femur').tail, 0.0165, 0.0125, 0.014, one('femur' + n)));
    P.push(ell(S(0.043, 0.1215, -0.0745), [0.0085, 0.0095, 0.0085], 0.01, mix('femur' + n, 'tibia' + n, 0.5)));     // patella
    P.push(cone(bn('tibia').head, bn('tibia').tail, 0.0095, 0.0064, 0.009, one('tibia' + n)));
    P.push(cone(S(0.031, 0.148, -0.052), S(0.0395, 0.133, -0.078), 0.0045, 0.006, 0.02, mix('femur' + n, 'L5', 0.45)));  // flank fold
    P.push(cone(S(0.0125, 0.2205, -0.12), S(0.0135, 0.217, 0.045), 0.0112, 0.0098, 0.013, vertebral));           // longissimus dorsi
    P.push(ell(S(0.035, 0.0615, -0.1775), [0.0062, 0.0075, 0.0062], 0.006, one('tarsus' + n)));                  // calcaneus
    P.push(cone(bn('tarsus').head, bn('tarsus').tail, 0.0084, 0.0086, 0.007, one('tarsus' + n)));
    P.push(ell(S(0.034, 0.0098, -0.139), [0.0118, 0.0088, 0.0145], 0.006, mix('pes' + n, 'tarsus' + n, 0.6)));
    [[-9.2, -129], [-3.4, -122.5], [3.4, -122.5], [9.2, -129]].forEach(([dx, z]) =>
      P.push(ell(S(0.034 + dx / 1000, 0.0074, z / 1000), [0.0045, 0.0062, 0.0086], 0.0028, one('pes' + n), [s * dx * 0.012, -0.08, 1])));
    P.push(ell(S(0.0345, 0.0033, -0.14), [0.0076, 0.003, 0.0058], 0.003, one('pes' + n)));
  }

  for (const m of muscles) P.push(belly(m));
  P.push(ell([0, 0.133, -0.08], [0.021, 0.0125, 0.04], 0.022, vertebral, [0, -0.1, 1]));   // primordial pouch

  // --- head (head-local millimetres) ---
  const start = P.length;
  const sk = one('skull'), jw = one('mandible');
  P.push(ell(h(0, 12, 20), mm([30, 25, 31]), 0.012, sk));                    // braincase
  P.push(ell(h(0, 16, 41), mm([21, 15, 19]), 0.012, sk));                    // frontal
  P.push(cone(h(0, 11, 50), h(0, 2.4, 77), 0.0125, 0.007, 0.009, sk));        // nasal bridge
  P.push(ell(h(0, -3, 62), mm([15.5, 9, 18]), 0.009, sk));                   // maxilla
  P.push(ell(h(0, 1.6, 83), mm([4.2, 3.1, 3.8]), 0.0022, sk));               // planum nasale
  for (const [s] of SIDES) {
    P.push(ell(h(s * 22.5, 0, 32), mm([15.5, 16, 19]), 0.012, sk));            // zygomatic arch
    P.push(ell(h(s * 20.5, -9, 26), mm([13, 13, 17]), 0.012, mix('skull', 'mandible', 0.72))); // masseter
    P.push(ell(h(s * 8, -5.4, 74), mm([9.8, 7.7, 10]), 0.0035, sk));       // mystacial (whisker) pad
    P.push(ell(h(s * 17, 19, 48), mm([10.5, 4.6, 6.5]), 0.008, sk));           // brow
  }
  P.push(cone(jaw(0, -13, 30), jaw(0, -14.8, 69), 0.0095, 0.0062, 0.006, jw));// mandible and chin
  P.push(ell(jaw(0, -14.2, 71.5), mm([7.6, 5.4, 6.2]), 0.004, jw));
  for (const [s, n] of SIDES) {                                              // pinnae: a cone with the concha carved out
    const base = h(s * 21.5, 21, 15), tip = h(s * 33, 59, 14), dir: V3 = [tip[0] - base[0], tip[1] - base[1], tip[2] - base[2]];
    const L = Math.hypot(...dir), D = dir.map((v) => v / L) as V3;
    const facing: V3 = [s * 0.42, 0.0, 0.9];
    const across: V3 = [D[1] * facing[2] - D[2] * facing[1], D[2] * facing[0] - D[0] * facing[2], D[0] * facing[1] - D[1] * facing[0]];
    const shape = (x: number, y: number, z: number, off: number, shrink: number) => {
      const px = x - base[0] - facing[0] * off, py = y - base[1] - facing[1] * off, pz = z - base[2] - facing[2] * off;
      const t = (px * D[0] + py * D[1] + pz * D[2]) / L;
      const u = px * across[0] + py * across[1] + pz * across[2], f = px * facing[0] + py * facing[1] + pz * facing[2];
      const tc = Math.max(-0.12, Math.min(1, t));
      const taper = Math.pow(Math.max(0, 1 - Math.max(0, tc)), 0.72);
      const rx = 0.0195 * taper + 0.0022 - shrink, ry = 0.0118 * taper + 0.002 - shrink;
      if (rx < 0.0006 || ry < 0.0006) return 0.01 + Math.abs(t - tc) * L;
      const k0 = Math.hypot(u / rx, f / ry), k1 = Math.hypot(u / (rx * rx), f / (ry * ry));
      const d = k1 < 1e-9 ? -ry : (k0 * (k0 - 1)) / k1;
      return Math.max(d, (Math.abs(t - tc)) * L - 0.001 + (t === tc ? -1 : 0));
    };
    const c: V3 = [(base[0] + tip[0]) / 2, (base[1] + tip[1]) / 2, (base[2] + tip[2]) / 2];
    const inf: Influence[] = Array.from({ length: 11 }, (_, i) => [[B['ear' + n], i / 10], [B.skull, 1 - i / 10]]);
    const bone = (x: number, y: number, z: number) => { const t = ((x - base[0]) * D[0] + (y - base[1]) * D[1] + (z - base[2]) * D[2]) / L; return inf[Math.max(0, Math.min(10, Math.round(t * 28 - 1)))]; };
    P.push({ c, r: L / 2 + 0.02, k: 0.007, bone, d: (x, y, z) => shape(x, y, z, 0, 0) });
    P.push({ c, r: L / 2 + 0.02, k: 0.0018, bone, sub: true, d: (x, y, z) => shape(x, y, z, 0.0092, 0.0018) });
  }
  // --- carved features ---
  for (const [s] of SIDES) {
    const c = rawEye(s), a = eyeAxis(s);
    // Palpebral fissure: an almond whose lateral canthus sits higher than the medial one.
    const o: V3 = [c[0] + a[0] * 0.0095, c[1] + a[1] * 0.0095, c[2] + a[2] * 0.0095];
    const tilt = s * 0.3, ct = Math.cos(tilt), st = Math.sin(tilt);
    P.push({ c: o, r: 0.013, k: 0.0014, sub: true, bone: sk, d: (x, y, z) => {
      const px = x - o[0], py = y - o[1], pz = z - o[2];
      const u = px * ct + py * st, v = -px * st + py * ct;
      const q = u / 0.0099, almond = (v > 0 ? 0.0052 : 0.0066) * (1 - 0.5 * q * q);
      const rad = Math.hypot(u / 0.0099, v / Math.max(0.002, almond), pz / 0.013);
      return (rad - 1) * 0.0068;
    } });
    P.push(ell(h(s * 2.5, 0.8, 87), mm([1.25, 0.95, 2.4]), 0.0008, sk, [s * 0.5, -0.1, 1], true));   // nares
  }
  P.push(cone(h(0, -1.6, 88), h(0, -10, 85.5), 0.0009, 0.0011, 0.0012, sk, true));                      // philtrum
  P.push(ell(h(0, -14.5, 60), mm([9.5, 3.8, 19]), 0.003, mix('skull', 'mandible', 0.5), [0, -0.16, 1], true)); // oral cavity
  for (let i = start; i < P.length; i++) P[i] = scalePrim(P[i], HEAD, HEAD_SCALE);
  return P;
}

/** Direction the coat lies and strand length, from standard feline hair-tract layout. */
export function coat(x: number, y: number, z: number, nx: number, ny: number, nz: number, inf: Influence): { flow: V3; len: number; bare: number; inner: number } {
  const flow: V3 = [0, 0, 0]; let L = 0;
  const K = 1000 / HEAD_SCALE, hx = x * K, hy = (y - HEAD[1]) * K; let hz = (z - HEAD[2]) * K; if (hz > 45) hz = 45 + (hz - 45) / 0.8;
  const s = Math.sign(x) || 1;
  let bare = 0, inner = 0;
  for (const [b, w] of inf) {
    const n = bones[b].name; let f: V3 = [0, -0.22, -1], l = 0.019;
    if (n === 'skull' || n === 'mandible') {
      const v: V3 = [hx, hy - 1, hz - 84]; const m = Math.hypot(...v) || 1; f = [v[0] / m, v[1] / m + (hy > 8 ? 0.1 : -0.25), v[2] / m];
      const back = Math.max(0, Math.min(1, (76 - hz) / 62)); l = 0.0022 + 0.0125 * back ** 1.5;
      if (hy < 2 && hz < 45) l += 0.006;                                   // cheek ruff
      if (hz > 40 && hy > 0) l *= 0.62;
    } else if (n.startsWith('ear')) { f = [s * 0.25, 1, 0]; l = 0.0035; }
    else if (n.startsWith('Cd')) { const i = +n.slice(2); f = [0, 0, -1]; l = i < 3 ? 0.018 : 0.021 - (i / CAUDAL) * 0.004; }
    else if (n.startsWith('scapula')) { f = [0, -0.75, -0.7]; l = 0.017; }
    else if (n.startsWith('humerus')) { f = [0, -0.9, -0.5]; l = 0.014; }
    else if (n.startsWith('radius')) { f = [0, -1, -0.16]; l = 0.0095; }
    else if (n.startsWith('carpus')) { f = [0, -0.9, 0.4]; l = 0.0055; }
    else if (n.startsWith('manus') || n.startsWith('pes')) { f = [0, -0.35, 1]; l = 0.0038; }
    else if (n.startsWith('femur')) { f = [0, -0.75, -0.65]; l = 0.0165; }
    else if (n.startsWith('tibia')) { f = [0, -0.75, -0.7]; l = 0.012; }
    else if (n.startsWith('tarsus')) { f = [0, -1, 0.2]; l = 0.0055; }
    else if (n[0] === 'C') { f = [0, -0.62, -0.8]; l = 0.018; }
    else if (ny < -0.5) l = 0.022;                                         // belly
    flow[0] += f[0] * w; flow[1] += f[1] * w; flow[2] += f[2] * w; L += l * w;
  }
  if (y < 0.0062 && ny < -0.45) bare = 1;                                   // paw pads
  if (hz > 80.2 && Math.abs(hx) < 2.4 + Math.max(0, hy + 1) * 0.62 && hy > -2.2 && hy < 4.4) bare = Math.min(1, (hz - 80.2) / 1.2); // nose leather
  for (const [q] of SIDES) {                                               // eyelid margins
    const c = rawEye(q), d = Math.hypot(hx / 1000 - c[0], hy / 1000 - (c[1] - HEAD[1]), (z - HEAD[2]) / HEAD_SCALE - (c[2] - HEAD[2])) - 0.0104;
    if (d < 0.0028) bare = Math.max(bare, 1 - Math.max(0, d - 0.0013) / 0.0015);
  }
  const oral = hz > 40 && hz < 76 && Math.abs(hx) < 11 && hy < -8 && hy > -27 && ((ny > 0.35 && inf[0][0] === B.mandible) || (ny < -0.6 && inf[0][0] === B.skull && Math.abs(hx) < 7));
  if (oral) bare = 1;
  const er = inf.find(([b, w]) => bones[b].name.startsWith('ear') && w > 0.05);
  if (er && nz * 0.92 + nx * s * 0.38 > 0.15) inner = 1;
  return { flow, len: L * (1 - bare), bare, inner };
}

/** The two muscles that move this point of skin most, with how strongly each does. */
export function muscleSkin(x: number, y: number, z: number): [number, number, number, number] {
  let a = 0, b = 0, wa = 0, wb = 0;
  muscles.forEach((m, i) => {
    const D = [m.ip[0] - m.op[0], m.ip[1] - m.op[1], m.ip[2] - m.op[2]], P = [x - m.op[0], y - m.op[1], z - m.op[2]], L2 = D[0] ** 2 + D[1] ** 2 + D[2] ** 2;
    const t = Math.max(0, Math.min(1, (P[0] * D[0] + P[1] * D[1] + P[2] * D[2]) / L2)), p = profile(t, m.peak);
    const out = (Math.hypot((P[0] - D[0] * t) / m.f, P[1] - D[1] * t, P[2] - D[2] * t) - m.r * p) * m.f, w = p * Math.exp(-((Math.max(0, out) / 0.0045) ** 2));
    if (w > wa) { b = a; wb = wa; a = i; wa = w; } else if (w > wb) { b = i; wb = w; }
  });
  return [a, b, wa, wb];
}
