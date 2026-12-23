import * as THREE from 'three';
import { mergeGeometries, toCreasedNormals } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js';
import { Rng } from '../sim/math';

/** Geometry builders. All output position, normal, uv (in metres / tile) and vertex colour, so they can share batches. */
export const paint = (g: THREE.BufferGeometry, color: number | THREE.Color = 0xffffff) => { const c = new THREE.Color(color), n = g.attributes.position.count, a = new Float32Array(n * 3); for (let i = 0; i < n; i++) c.toArray(a, i * 3); g.setAttribute('color', new THREE.BufferAttribute(a, 3)); return g; };
const plain = (g: THREE.BufferGeometry) => { const q = g.index ? g.toNonIndexed() : g; for (const k of Object.keys(q.attributes)) if (!['position', 'normal', 'uv', 'color'].includes(k)) q.deleteAttribute(k); if (!q.attributes.color) paint(q); if (!q.attributes.uv) q.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(q.attributes.position.count * 2), 2)); return q; };
export const merge = (a: THREE.BufferGeometry[]) => { const g = mergeGeometries(a.map(plain))!; return g; };
/** Projects UVs along the dominant axis at a real-world scale. */
export function boxUV(g: THREE.BufferGeometry, tile: number, ox = 0, oy = 0): THREE.BufferGeometry {
  const q = plain(g), p = q.attributes.position, n = q.attributes.normal, u = new Float32Array(p.count * 2);
  for (let i = 0; i < p.count; i += 3) { const nx = Math.abs(n.getX(i) + n.getX(i + 1) + n.getX(i + 2)), ny = Math.abs(n.getY(i) + n.getY(i + 1) + n.getY(i + 2)), nz = Math.abs(n.getZ(i) + n.getZ(i + 1) + n.getZ(i + 2)); for (let k = i; k < i + 3; k++) { const x = p.getX(k), y = p.getY(k), z = p.getZ(k); const [a, b] = ny > nx && ny > nz ? [x, z] : nx > nz ? [z, y] : [x, y]; u[k * 2] = a / tile + ox; u[k * 2 + 1] = b / tile + oy; } }
  q.setAttribute('uv', new THREE.BufferAttribute(u, 2)); return q;
}
export const box = (w: number, h: number, d: number, x = 0, y = 0, z = 0) => new THREE.BoxGeometry(w, h, d).translate(x, y + h / 2, z);
export const rbox = (w: number, h: number, d: number, r: number, x = 0, y = 0, z = 0, seg = 2) => new RoundedBoxGeometry(w, h, d, seg, r).translate(x, y + h / 2, z);
export const cyl = (r0: number, r1: number, h: number, s = 10, x = 0, y = 0, z = 0) => new THREE.CylinderGeometry(r1, r0, h, s).translate(x, y + h / 2, z);
export const quad = (w: number, h: number, x: number, y: number, z: number, ry = 0) => new THREE.PlaneGeometry(w, h).rotateY(ry).translate(x, y, z);

/** Gable roof with visible thickness, eaves and bargeboards. Slope UVs run up the pitch. */
export function gable(w: number, d: number, rise: number, over: number, tile: number): THREE.BufferGeometry {
  const slope = Math.hypot(d / 2 + over, rise * (1 + over / (d / 2))), a = Math.atan2(rise, d / 2), out: THREE.BufferGeometry[] = [];
  for (const s of [1, -1]) { const g = boxUV(new THREE.BoxGeometry(w + over * 2, slope, 0.09), tile); g.translate(0, -slope / 2, 0).rotateX(-(Math.PI / 2 - a)).rotateY(s > 0 ? 0 : Math.PI).translate(0, rise - 0.055, 0); out.push(g); }
  out.push(boxUV(new THREE.CylinderGeometry(0.08, 0.08, w + over * 2, 8).rotateZ(Math.PI / 2).translate(0, rise - 0.03, 0), tile)); return merge(out);
}
/** Triangular wall ends under a gable. */
export function gableEnds(w: number, d: number, rise: number, tile: number): THREE.BufferGeometry {
  const s = new THREE.Shape([new THREE.Vector2(-d / 2, 0), new THREE.Vector2(d / 2, 0), new THREE.Vector2(0, rise - 0.1)]); return boxUV(new THREE.ExtrudeGeometry(s, { depth: w, bevelEnabled: false }).rotateY(Math.PI / 2).translate(-w / 2, 0, 0), tile);
}
/** Leaf cards scattered over a blob, with outward normals so the canopy lights as one soft mass. */
export function foliage(n: number, rx: number, ry: number, rz: number, card: number, seed: number): THREE.BufferGeometry {
  const r = new Rng(seed), out: THREE.BufferGeometry[] = [], v = new THREE.Vector3(), q = new THREE.Quaternion();
  for (let i = 0; i < n; i++) { v.set(r.range(-1, 1), r.range(-1, 1), r.range(-1, 1)); if (v.lengthSq() > 1 || v.lengthSq() < 0.12) { i--; continue; } const k = 0.62 + 0.38 * r.next(); v.normalize().multiplyScalar(k); const s = card * r.range(0.75, 1.3), g = new THREE.PlaneGeometry(s, s); q.setFromEuler(new THREE.Euler(r.range(-1.2, 1.2), r.range(0, 6.28), r.range(0, 6.28))); g.applyQuaternion(q).translate(v.x * rx, v.y * ry, v.z * rz); const N = g.attributes.normal, nn = v.clone().add(new THREE.Vector3(0, 0.35, 0)).normalize(); for (let j = 0; j < 4; j++) N.setXYZ(j, nn.x, nn.y, nn.z); paint(g, new THREE.Color().setScalar(0.5 + 0.5 * k * (0.6 + 0.4 * (v.y * 0.5 + 0.5)))); out.push(g); }
  return merge(out);
}
export function hedgeGeo(w: number, h: number, d: number, seed: number, dense: number): THREE.BufferGeometry {
  const r = new Rng(seed), out: THREE.BufferGeometry[] = [], n = Math.round((w * h * 2 + w * d + d * h * 2) * dense), ends = (d * h * 2) / (w * h * 2 + w * d + d * h * 2);
  for (let i = 0; i < n; i++) { if (d > 0.3 && r.next() < ends) { const s = r.range(0.24, 0.36), e = r.chance(0.5) ? 1 : -1, y = r.range(0.05, h), g = new THREE.PlaneGeometry(s, s).rotateZ(r.range(0, 6.28)).rotateY(e * Math.PI / 2 + r.range(-0.5, 0.5)).translate(e * w / 2, y, r.range(-d / 2, d / 2)), N = g.attributes.normal; for (let j = 0; j < 4; j++) N.setXYZ(j, e * 0.9, 0.4, 0); paint(g, new THREE.Color().setScalar(0.45 + 0.4 * (y / h))); out.push(g); continue; } const f = r.next(), top = f < (w * d) / (w * h * 2 + w * d), s = r.range(0.24, 0.4), g = new THREE.PlaneGeometry(s, s), side = r.chance(0.5) ? 1 : -1, x = r.range(-w / 2, w / 2), y = top ? h : r.range(0.05, h), z = top ? r.range(-d / 2, d / 2) : side * d / 2; g.rotateZ(r.range(0, 6.28)); if (top) g.rotateX(-1.57 + r.range(-0.6, 0.6)); else g.rotateY((side > 0 ? 0 : Math.PI) + r.range(-0.6, 0.6)).rotateX(r.range(-0.4, 0.2)); g.translate(x, y, z); const N = g.attributes.normal; for (let j = 0; j < 4; j++) N.setXYZ(j, r.range(-0.2, 0.2), top ? 1 : 0.4, top ? 0 : side * 0.9); paint(g, new THREE.Color().setScalar(0.45 + 0.5 * (y / h) * r.range(0.75, 1))); out.push(g); }
  return merge(out);
}
/** Car body from a side profile, bevelled, plus trim and glass as separate geometries. */
export function carGeo(kind: number, detail: boolean): { body: THREE.BufferGeometry; trim: THREE.BufferGeometry; glass: THREE.BufferGeometry; lights: THREE.BufferGeometry } {
  const V = (a: number[][]) => a.map(([x, y]) => new THREE.Vector2(x, y)); // x forward, y up
  const hatch = kind % 3 === 1, van = kind % 3 === 2;
  const low = V([[-2.05, 0.3], [-2.1, 0.55], [-2.02, 0.86], [-1.3, 0.92], [1.0, 0.9], [1.85, 0.78], [2.08, 0.6], [2.06, 0.3]]);
  const cab = van ? V([[-2.0, 0.86], [-1.98, 1.62], [-1.8, 1.72], [0.75, 1.7], [1.35, 0.88]]) : hatch ? V([[-1.98, 0.86], [-1.72, 1.36], [-1.4, 1.46], [0.1, 1.45], [0.98, 0.88]]) : V([[-1.45, 0.88], [-0.95, 1.36], [-0.65, 1.44], [0.15, 1.42], [1.0, 0.88]]);
  const ex = (p: THREE.Vector2[], w: number, b: number) => { const s = new THREE.Shape(); s.setFromPoints(p); return new THREE.ExtrudeGeometry(s, { depth: w - b * 2, bevelEnabled: true, bevelSize: b * 0.8, bevelThickness: b, bevelSegments: detail ? 3 : 1, curveSegments: 4 }).translate(0, 0, -(w - b * 2) / 2).rotateY(-Math.PI / 2); };
  const body = [ex(low, 1.74, 0.09)], roof = cab.map((p) => p.clone()); body.push(ex(roof, 1.5, 0.12));
  const trim: THREE.BufferGeometry[] = [], glass: THREE.BufferGeometry[] = [], lights: THREE.BufferGeometry[] = [];
  for (const z of [1.28, -1.28]) for (const x of [0.76, -0.76]) { const w = new THREE.CylinderGeometry(0.31, 0.31, 0.2, detail ? 20 : 10).rotateZ(Math.PI / 2).translate(x, 0.31, z); trim.push(paint(w, 0x17171a)); trim.push(paint(new THREE.CylinderGeometry(0.19, 0.19, 0.215, detail ? 12 : 6).rotateZ(Math.PI / 2).translate(x, 0.31, z), 0x9a9da1)); trim.push(paint(new THREE.CylinderGeometry(0.375, 0.375, 0.05, 16).rotateZ(Math.PI / 2).translate(Math.sign(x) * 0.868, 0.33, z), 0x0d0d0f)); }
  trim.push(paint(box(1.7, 0.16, 0.14, 0, 0.3, 2.08), 0x26272a), paint(box(1.7, 0.16, 0.14, 0, 0.3, -2.1), 0x26272a), paint(box(0.9, 0.12, 0.04, 0, 0.56, 2.13), 0x111214), paint(box(0.5, 0.11, 0.02, 0, 0.5, -2.19), 0xe9d24a), paint(box(1.3, 0.05, 3.6, 0, 0.2, 0), 0x0a0a0b));
  if (detail) for (const s of [1, -1]) { trim.push(paint(rbox(0.16, 0.11, 0.1, 0.03, s * 0.93, 0.9, 0.62), 0x1c1d20)); trim.push(paint(box(0.012, 0.03, 0.16, s * 0.875, 0.76, 0.05), 0xb9bcc0)); trim.push(paint(box(0.006, 0.5, 0.012, s * 0.873, 0.36, 0.42), 0x101011), paint(box(0.006, 0.5, 0.012, s * 0.873, 0.36, -0.5), 0x101011)); }
  // Glazing follows the cabin profile, nudged outward.
  const pane = (a: THREE.Vector2, b: THREE.Vector2, w: number) => { const dx = b.x - a.x, dy = b.y - a.y, l = Math.hypot(dx, dy), g = new THREE.PlaneGeometry(w, l * 0.8), m = new THREE.Matrix4(), f = new THREE.Vector3(0, dx / l, -dy / l).multiplyScalar(dx > 0 ? 1 : -1), up = new THREE.Vector3(0, dy / l, dx / l); if (f.y < 0) f.negate(); const x = new THREE.Vector3().crossVectors(up, f); m.makeBasis(x, up, f); g.applyMatrix4(m).translate(f.x * 0.105, (a.y + b.y) / 2 + f.y * 0.105, (a.x + b.x) / 2 + f.z * 0.105); return g; };
  glass.push(pane(cab[cab.length - 1], cab[cab.length - 2], 1.28), pane(cab[0], cab[1], 1.24));
  for (const s of [1, -1]) { const ys = cab.map((p) => p.y), y0 = Math.min(...ys) + 0.09, y1 = Math.max(...ys) - 0.12, lo = cab[0].x + 0.32, hi = cab[cab.length - 1].x - 0.42, sh = new THREE.Shape(V([[lo, y0], [cab[1].x + 0.24, y1], [cab[cab.length - 2].x - 0.05, y1], [hi, y0]])), g = new THREE.ShapeGeometry(sh).rotateY(-Math.PI / 2); if (s > 0) { const p = g.attributes.position; void p; g.index!.array.reverse(); g.computeVertexNormals(); } g.translate(s * 0.755, 0, 0); if (s < 0) g.computeVertexNormals(); glass.push(g); trim.push(paint(box(0.012, y1 - y0, 0.07, s * 0.757, y0, van ? 0.2 : -0.35), 0x121214)); }
  for (const s of [1, -1]) { lights.push(paint(rbox(0.34, 0.15, 0.06, 0.03, s * 0.64, 0.6, 2.09), 0xfff4da), paint(rbox(0.26, 0.16, 0.06, 0.03, s * 0.68, 0.62, -2.13), 0xb01a16)); }
  return { body: toCreasedNormals(merge(body), 0.75), trim: merge(trim), glass: merge(glass), lights: merge(lights) };
}
