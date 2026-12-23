import { B, bones, CAUDAL, eyeAxis, HEAD, HEAD_SCALE, rawEye as eyeCentre, rawHead as h, SIDES, type V3 } from '../src/cat/anatomy';
import { cone, ell, scalePrim, type Prim } from './sdf';
import { jaw } from './body';

/** Bone surfaces for the anatomy viewer. Each group is rigid to one rig bone. */
const none: Prim['bone'] = () => [];
const mm = (v: V3): V3 => [v[0] / 1000, v[1] / 1000, v[2] / 1000];
const lp = (a: V3, b: V3, t: number): V3 => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

function long(a: V3, b: V3, shaft: number, pa: number, pb: number): Prim[] {
  const d = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]); const ia = lp(a, b, pa * 0.5 / d), ib = lp(b, a, pb * 0.5 / d);
  return [cone(a, b, shaft, shaft * 0.92, 0.003, none), ell(ia, [pa * 1.15, pa * 0.9, pa], 0.004, none), ell(ib, [pb * 1.25, pb * 0.85, pb], 0.004, none)];
}

export function skeletonGroups(): { bone: number; prims: Prim[] }[] {
  const G: { bone: number; prims: Prim[] }[] = [];
  const put = (n: string, prims: Prim[]) => G.push({ bone: B[n], prims });
  for (const b of bones) {
    const m = b.name.match(/^([CTL])(\d+)$/);
    if (!m) continue;
    const i = +m[2], c = lp(b.head, b.tail, 0.5), dir: V3 = [0, b.tail[1] - b.head[1], b.tail[2] - b.head[2]];
    const l = Math.hypot(...dir), u: V3 = [0, dir[2] / l, -dir[1] / l], f: V3 = [0, dir[1] / l, dir[2] / l];
    const at = (x: number, up: number, fw: number): V3 => [c[0] + x, c[1] + u[1] * up + f[1] * fw, c[2] + u[2] * up + f[2] * fw];
    const w = m[1] === 'L' ? 0.0052 : m[1] === 'T' ? 0.0042 : 0.0045;
    const P: Prim[] = [cone(lp(c, b.head, 0.72), lp(c, b.tail, 0.72), w * 0.82, w * 0.82, 0.002, none), ell(at(0, w * 1.35, 0), [w * 0.95, w * 0.8, l * 0.42], 0.002, none, f)];
    if (m[1] === 'T') {
      // Tall caudally-leaning spines to T10, the anticlinal T11, then cranially-leaning ones.
      const hgt = i <= 10 ? 0.017 - i * 0.0008 : 0.0075, lean = i <= 10 ? -0.009 : i === 11 ? 0 : 0.003;
      P.push(cone(at(0, w, 0), at(0, w + hgt, lean), 0.0017, 0.0012, 0.002, none));
      for (const [s] of SIDES) {
        const len = i < 9 ? 0.6 + i * 0.045 : 1 - (i - 9) * 0.13, rx = 0.021 + 0.0165 * Math.sin(Math.min(1, i / 10) * 1.6), drop = 0.03 + 0.062 * len;
        let p = at(s * 0.005, 0.003, 0.004);
        for (let k = 1; k <= 9; k++) {
          const t = k / 9, a = t * Math.PI * 0.84;
          const q: V3 = [s * (0.005 * (1 - t) + Math.sin(a) * rx + t * (i < 10 ? 0.003 : 0.012)), c[1] + 0.004 - (1 - Math.cos(a)) * 0.5 * drop, c[2] - Math.sin(t * 2.4) * 0.016 * (0.6 + i / 16) + (i < 10 ? t * t * 0.016 : 0)];
          P.push(cone(p, q, 0.00125, 0.0012, 0.0008, none)); p = q;
        }
      }
    } else if (m[1] === 'L') {
      P.push(cone(at(0, w, -0.003), at(0, w + 0.0085, 0.003), 0.0024, 0.0016, 0.002, none));
      for (const [s] of SIDES) P.push(cone(at(s * 0.004, 0, 0), at(s * (0.013 + (7 - i) * 0.0005), -0.0055, 0.0125), 0.0021, 0.001, 0.002, none));
    } else {
      P.push(i === 2 ? cone(at(0, 0.0075, -0.006), at(0, 0.0095, 0.009), 0.0015, 0.0018, 0.003, none) : cone(at(0, w, 0), at(0, w + (i === 7 ? 0.009 : 0.004), 0), 0.0013, 0.001, 0.002, none));
      for (const [s] of SIDES) P.push(i === 1 ? ell(at(s * 0.0115, 0, 0), [0.0075, 0.0014, 0.005], 0.002, none, f) : cone(at(s * 0.004, -0.001, 0), at(s * 0.0105, -0.003, -0.003), 0.0017, 0.001, 0.002, none));
    }
    put(b.name, P);
  }
  for (let i = 1; i <= CAUDAL; i++) { const b = bones[B[`Cd${i}`]], r = 0.0034 - i * 0.00012; put(b.name, [cone(b.head, b.tail, r * 0.6, r * 0.6, 0.001, none), ell(lp(b.head, b.tail, 0.12), [r, r, r * 0.8], 0.001, none), ell(lp(b.head, b.tail, 0.88), [r, r, r * 0.8], 0.001, none)]); }
  // Sternum: eight sternebrae, carried by mid-thorax.
  put('T6', Array.from({ length: 8 }, (_, i) => cone([0, 0.117 + (i < 2 ? (2 - i) * 0.006 : 0) - i * 0.0008, 0.128 - i * 0.0125], [0, 0.117 + (i < 1 ? 0.006 : 0) - i * 0.0008, 0.12 - i * 0.0125], 0.0022, 0.0022, 0.001, none)));
  // Pelvis.
  const P: Prim[] = [cone([0, 0.223, -0.12], [0, 0.219, -0.155], 0.0062, 0.004, 0.003, none), cone([0, 0.23, -0.124], [0, 0.227, -0.148], 0.0018, 0.0012, 0.003, none)];
  for (const [s] of SIDES) P.push(ell([s * 0.0165, 0.216, -0.121], [0.0022, 0.0095, 0.021], 0.005, none, [s * 0.12, 0.35, 1]), cone([s * 0.018, 0.209, -0.132], [s * 0.022, 0.197, -0.145], 0.004, 0.0062, 0.004, none), cone([s * 0.021, 0.196, -0.147], [s * 0.0195, 0.192, -0.171], 0.0038, 0.0045, 0.004, none), cone([s * 0.021, 0.194, -0.144], [s * 0.003, 0.178, -0.148], 0.0026, 0.0024, 0.003, none), cone([s * 0.0195, 0.19, -0.17], [s * 0.003, 0.177, -0.158], 0.0024, 0.0022, 0.003, none), ell([s * 0.026, 0.196, -0.1445], [0.0032, 0.0052, 0.0052], 0.0015, none, [0, 0, 1], true));
  put('sacrum', P);
  for (const [s, n] of SIDES) {
    const b = (q: string) => bones[B[q + n]]; const S = (x: number, y: number, z: number): V3 => [s * x, y, z];
    const sc = b('scapula'), ds: V3 = [sc.tail[0] - sc.head[0], sc.tail[1] - sc.head[1], sc.tail[2] - sc.head[2]];
    put(sc.name, [ell(lp(sc.head, sc.tail, 0.36), [0.0016, 0.0185, 0.031], 0.004, none, ds), cone(lp(sc.head, sc.tail, 0.72), sc.tail, 0.0042, 0.0056, 0.005, none), cone([sc.head[0] + s * 0.0035, sc.head[1] - 0.004, sc.head[2] + 0.003], [sc.tail[0] + s * 0.0065, sc.tail[1] + 0.006, sc.tail[2] - 0.004], 0.0011, 0.0019, 0.003, none)]);
    put('humerus' + n, long(b('humerus').head, b('humerus').tail, 0.0033, 0.0072, 0.0062));
    const r = b('radius');
    put(r.name, [...long(r.head, r.tail, 0.0024, 0.0042, 0.0045), cone([r.head[0] + s * 0.002, r.head[1] + 0.0095, r.head[2] - 0.0085], [r.tail[0] + s * 0.004, r.tail[1] + 0.001, r.tail[2] - 0.004], 0.0028, 0.0018, 0.002, none)]);
    const f = b('femur'); put(f.name, [...long(f.head, f.tail, 0.0035, 0.0052, 0.0072), ell(S(0.0405, 0.196, -0.147), [0.004, 0.006, 0.005], 0.003, none), ell([f.tail[0], f.tail[1] + 0.004, f.tail[2] + 0.0092], [0.0032, 0.0048, 0.0024], 0.0008, none)]);
    const t = b('tibia'); put(t.name, [...long(t.head, t.tail, 0.0031, 0.0067, 0.0048), cone([t.head[0] + s * 0.0065, t.head[1] - 0.004, t.head[2] - 0.004], [t.tail[0] + s * 0.0045, t.tail[1] + 0.002, t.tail[2] + 0.001], 0.0011, 0.0011, 0.001, none)]);
    for (const [q, p, cal] of [['carpus', 'manus', false], ['tarsus', 'pes', true]] as const) {
      const c = b(q), m = b(p); const P: Prim[] = [ell(lp(c.head, c.tail, 0.08), [0.0068, 0.0045, 0.0045], 0.002, none)], D: Prim[] = [];
      if (cal) P.push(cone([c.head[0], c.head[1] - 0.004, c.head[2] + 0.002], [c.head[0], c.head[1] + 0.006, c.head[2] - 0.011], 0.0036, 0.0032, 0.003, none));
      [-1.5, -0.5, 0.5, 1.5].forEach((k) => {
        const x = k * 0.0036, z = m.head[2] - Math.abs(k) * 0.0025, tz = Math.abs(k) > 1 ? 0.0145 : 0.0195;
        P.push(...long([c.head[0] + x * 0.65, c.head[1] - 0.004, c.head[2] + 0.002], [m.head[0] + x * 1.5, m.head[1], z], 0.0013, 0.0018, 0.0021));
        const a: V3 = [m.head[0] + x * 1.55, m.head[1] + 0.001, z + 0.001], e: V3 = [a[0] + x * 0.2, 0.0118, z + tz * 0.5], g: V3 = [e[0] + x * 0.1, 0.0062, z + tz * 0.86];
        D.push(...long(a, e, 0.0011, 0.0015, 0.0015), ...long(e, g, 0.001, 0.0014, 0.0013), cone(g, [g[0], g[1] + 0.0028, g[2] + 0.004], 0.0015, 0.0006, 0.001, none), cone([g[0], g[1] + 0.0028, g[2] + 0.004], [g[0], g[1] - 0.0005, g[2] + 0.0072], 0.0009, 0.0003, 0.0008, none));
      });
      put(c.name, P); put(m.name, D);
    }
  }
  // Skull: domed cranium, huge orbits, short rostrum, wide zygomatic arches.
  const K: Prim[] = [ell(h(0, 10, 17), mm([20.5, 17, 24]), 0.005, none), ell(h(0, 14, 40), mm([14, 9, 15]), 0.006, none), cone(h(0, 9, 48), h(0, 1.5, 74), 0.0085, 0.0062, 0.005, none), ell(h(0, -3.5, 60), mm([12.5, 5, 17]), 0.004, none), ell(h(0, 3, 81), mm([4.2, 3.6, 5]), 0.0012, none, [0, 0, 1], true), cone(h(0, 22, -4), h(0, 25, 20), 0.0011, 0.0009, 0.004, none)];
  for (const [s] of SIDES) {
    K.push(cone(h(s * 16, -3, 56), h(s * 28, -1.5, 40), 0.0028, 0.0024, 0.003, none), cone(h(s * 28, -1.5, 40), h(s * 20, -2, 18), 0.0024, 0.0026, 0.002, none), cone(h(s * 15.5, 17.5, 43), h(s * 21, 12, 35), 0.0024, 0.0012, 0.002, none), ell(h(s * 11.5, -8, 9), mm([6.5, 6.5, 10]), 0.002, none));
    const c = eyeCentre(s), a = eyeAxis(s); K.push(ell([c[0] + a[0] * 0.002, c[1] + a[1] * 0.002 - 0.001, c[2] + a[2] * 0.002], [0.0118, 0.0118, 0.0125], 0.0015, none, a, true));
    K.push(cone(h(s * 6.2, -6, 72.5), h(s * 6.4, -17, 72), 0.002, 0.0005, 0.001, none), cone(h(s * 11, -7, 58), h(s * 11.5, -12, 57), 0.002, 0.0009, 0.001, none), cone(h(s * 13.5, -6.5, 51), h(s * 13.7, -13, 51), 0.0026, 0.0009, 0.001, none));
    for (let i = 0; i < 3; i++) K.push(cone(h(s * (1 + i * 1.6), -6, 77 - i * 0.6), h(s * (1 + i * 1.6), -9, 77 - i * 0.6), 0.0008, 0.0006, 0.0008, none));
  }
  put('skull', K.map((p) => scalePrim(p, HEAD, HEAD_SCALE)));
  const M: Prim[] = [];
  for (const [s] of SIDES) M.push(cone(jaw(s * 18, -11, 24), jaw(s * 4, -14.5, 69), 0.0036, 0.0034, 0.004, none), cone(jaw(s * 18.5, -11, 24), jaw(s * 19, 4, 27), 0.0024, 0.0016, 0.004, none), cone(jaw(s * 18, -7, 20), jaw(s * 14, -7, 20), 0.0022, 0.0022, 0.002, none), cone(jaw(s * 4.9, -12, 69.5), jaw(s * 5.4, -3.5, 70.5), 0.0018, 0.0005, 0.001, none), cone(jaw(s * 11, -11.5, 50), jaw(s * 11, -6.5, 50), 0.0022, 0.0008, 0.001, none), cone(jaw(s * 8.6, -11.5, 58), jaw(s * 8.6, -7.5, 58), 0.0018, 0.0008, 0.001, none));
  put('mandible', M.map((p) => scalePrim(p, HEAD, HEAD_SCALE)));
  return G;
}
