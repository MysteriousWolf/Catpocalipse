import * as THREE from 'three';
import { Rng } from '../sim/math';

/** Procedural PBR surfaces. Everything is generated at load, so the game ships no image files. */
export interface Surface { map: THREE.Texture; normalMap: THREE.Texture; roughnessMap: THREE.Texture }
type Px = { h: number; c: [number, number, number]; r: number };
let perm: Float32Array | null = null;
/** Tileable value noise; `f` must be an integer number of cells per tile. */
export function noise(u: number, v: number, f: number, seed = 0): number {
  if (!perm) { const r = new Rng(99); perm = new Float32Array(65536).map(() => r.next()); }
  const x = u * f, y = v * f, i = Math.floor(x), j = Math.floor(y), a = x - i, b = y - j, s = (t: number) => t * t * (3 - 2 * t), w = (n: number) => ((n % f) + f) % f;
  const g = (p: number, q: number) => perm![(w(p) * 131 + w(q) * 7919 + seed * 1013 + f * 17) & 65535], A = s(a), B = s(b);
  return (g(i, j) * (1 - A) + g(i + 1, j) * A) * (1 - B) + (g(i, j + 1) * (1 - A) + g(i + 1, j + 1) * A) * B;
}
export const fbm = (u: number, v: number, f: number, o = 4, seed = 0) => { let s = 0, a = 0.5, t = 0; for (let i = 0; i < o; i++) { s += noise(u, v, f << i, seed + i) * a; t += a; a *= 0.5; } return s / t; };
const mix = (a: number[], b: number[], t: number) => a.map((v, i) => v + (b[i] - v) * t) as [number, number, number];
const rgb = (h: number): [number, number, number] => [((h >> 16) & 255) / 255, ((h >> 8) & 255) / 255, (h & 255) / 255];
const S = (a: number, b: number, x: number) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

function bake(f: (u: number, v: number) => Px, depth: number, aniso: number, P = 256): Surface {
  const H = new Float32Array(P * P), C = new Uint8Array(P * P * 4), R = new Uint8Array(P * P * 4), N = new Uint8Array(P * P * 4);
  for (let y = 0; y < P; y++) for (let x = 0; x < P; x++) { const i = y * P + x, q = f((x + 0.5) / P, (y + 0.5) / P); H[i] = q.h; for (let k = 0; k < 3; k++) C[i * 4 + k] = 255 * Math.max(0, Math.min(1, q.c[k])); C[i * 4 + 3] = 255; R[i * 4 + 1] = 255 * Math.max(0, Math.min(1, q.r)); R[i * 4 + 3] = 255; }
  for (let y = 0; y < P; y++) for (let x = 0; x < P; x++) { const g = (a: number, b: number) => H[((b + P) % P) * P + ((a + P) % P)], dx = (g(x - 1, y) - g(x + 1, y)) * depth, dy = (g(x, y - 1) - g(x, y + 1)) * depth, l = Math.hypot(dx, dy, 1), i = (y * P + x) * 4; N[i] = (dx / l * 0.5 + 0.5) * 255; N[i + 1] = (dy / l * 0.5 + 0.5) * 255; N[i + 2] = (1 / l * 0.5 + 0.5) * 255; N[i + 3] = 255; }
  const t = (d: Uint8Array, srgb: boolean) => { const x = new THREE.DataTexture(d, P, P); x.wrapS = x.wrapT = THREE.RepeatWrapping; x.magFilter = THREE.LinearFilter; x.minFilter = THREE.LinearMipmapLinearFilter; x.generateMipmaps = true; x.anisotropy = aniso; if (srgb) x.colorSpace = THREE.SRGBColorSpace; x.needsUpdate = true; return x; };
  return { map: t(C, true), normalMap: t(N, false), roughnessMap: t(R, false) };
}

/** Each surface tiles once per `size` metres. */
export const TILE = { brick: 1.35, plaster: 2.5, tile: 1.4, wood: 1.0, metal: 2, stone: 2, bark: 0.8, fabric: 1, asphalt: 3, grass: 2.4, paving: 2.4, soil: 2 } as const;
export type SurfaceName = keyof typeof TILE;
export function makeSurfaces(aniso: number, sharp: boolean): Record<SurfaceName, Surface> {
  const X = sharp ? 512 : 256, k = X / 256, grime = (u: number, v: number) => fbm(u, v, 3, 4, 40);
  return {
    brick: bake((u, v) => { const rows = 18, y = v * rows, row = Math.floor(y), cols = 6, x = u * cols + (row % 2) * 0.5, fx = x - Math.floor(x), fy = y - row, id = noise((Math.floor(x) % cols) / cols + 0.01, row / rows + 0.01, 64, 3), e = Math.min(fx * 3.1, (1 - fx) * 3.1, fy, 1 - fy), b = S(0.05, 0.16, e + (fbm(u, v, 32, 2) - 0.5) * 0.09), g = fbm(u, v, 24, 3, 9); const c = mix(mix(rgb(0x8a4a38), rgb(0x6d3b30), id), rgb(0xa9765a), S(0.75, 1, id)); return { h: b * (0.75 + 0.25 * g) + id * 0.12 * b, c: mix(rgb(0x9d968a), c, b).map((q) => q * (0.72 + 0.42 * g) * (0.82 + 0.3 * grime(u, v))) as [number, number, number], r: 0.95 - 0.1 * b }; }, 5 * k, aniso, X),
    plaster: bake((u, v) => { const g = fbm(u, v, 20, 4, 5), d = grime(u, v); return { h: g * 0.7 + noise(u, v, 90, 2) * 0.3, c: mix(rgb(0xd9d0c0), rgb(0xc6bba8), S(0.5, 0.85, d)).map((q) => q * (0.9 + 0.14 * g)) as [number, number, number], r: 0.95 }; }, 2.2, aniso),
    tile: bake((u, v) => { const rows = 7, y = v * rows, row = Math.floor(y), cols = 7, x = u * cols + (row % 2) * 0.5, fx = x - Math.floor(x), fy = y - row, id = noise((Math.floor(x) % cols) / cols + 0.01, row / rows + 0.01, 64, 8), gap = S(0, 0.05, Math.min(fx, 1 - fx)), g = fbm(u, v, 26, 3), moss = S(0.6, 0.78, fbm(u, v, 5, 4, 77)); return { h: (1 - fy) * 0.85 * gap + g * 0.1, c: mix(mix(rgb(0x5b4a45), rgb(0x7b5a4c), id), rgb(0x5f6440), moss * 0.6).map((q) => q * (0.5 + 0.5 * gap) * (0.75 + 0.35 * g) * (0.65 + 0.35 * S(0, 0.2, 1 - fy))) as [number, number, number], r: 0.88 }; }, 6, aniso),
    wood: bake((u, v) => { const g = fbm(u, v, 4, 3, 21), k = Math.sin((u * 26 + g * 2.4) * 6.283) * 0.5 + 0.5, f = noise(u, v * 0.125, 128, 3) * 0.6 + noise(u, v * 0.0625, 64, 5) * 0.4, d = fbm(u, v, 3, 3, 33); return { h: f * 0.8 + k * 0.2, c: mix(rgb(0x9a8468), rgb(0x5a4a3c), f * 0.75 + k * 0.18).map((q, i) => q * (0.8 + 0.42 * d) * (i === 1 ? 1 : 0.98)) as [number, number, number], r: 0.86 + 0.1 * f }; }, 1.1 * k, aniso, X),
    metal: bake((u, v) => { const r = S(0.66, 0.84, fbm(u, v, 5, 5, 61)), g = fbm(u, v, 40, 2); return { h: r * g, c: mix([0.86, 0.86, 0.86], rgb(0x7a4a2c), r * 0.85).map((q) => q * (0.92 + 0.12 * g)) as [number, number, number], r: 0.42 + r * 0.5 }; }, 1.4, aniso),
    stone: bake((u, v) => { const g = fbm(u, v, 12, 5, 14), p = noise(u, v, 110, 7); return { h: g * 0.6 + p * 0.4, c: mix(rgb(0x9a958c), rgb(0x716d66), g).map((q) => q * (0.86 + 0.2 * p)) as [number, number, number], r: 0.93 }; }, 2.6, aniso),
    bark: bake((u, v) => { const n = fbm(u, v * 0.5, 6, 4, 31), r = Math.abs(Math.sin((u * 7 + n * 2.6) * 3.1416)), c = S(0.15, 0.75, r) * (0.6 + 0.4 * noise(u, v, 24, 5)); return { h: c, c: mix(rgb(0x2f261f), rgb(0x7a6a58), c * 0.85 + n * 0.1) as [number, number, number], r: 0.97 }; }, 7, aniso),
    fabric: bake((u, v) => { const w = (Math.sin(u * 6.283 * 48) * Math.sin(v * 6.283 * 48)) * 0.5 + 0.5; return { h: w, c: [0.9, 0.9, 0.9].map((q) => q * (0.78 + 0.16 * w + 0.12 * grime(u, v))) as [number, number, number], r: 0.95 }; }, 1.2, aniso),
    asphalt: bake((u, v) => { const p = noise(u, v, 240, 3), q = noise(u, v, 150, 9), d = fbm(u, v, 4, 4, 3), crack = S(0.012, 0.0, Math.abs(fbm(u, v, 5, 4, 90) - 0.5)); return { h: p * 0.6 + q * 0.4 - crack * 0.9, c: mix(rgb(0x3c3c3d), rgb(0x5b5a58), p * 0.4 + d * 0.45).map((k) => k * (1 - crack * 0.5)) as [number, number, number], r: 0.9 }; }, 2.6 * k, aniso, X),
    grass: bake((u, v) => { const a = noise(u, v, 100, 1), b = fbm(u, v, 9, 4, 6), d = fbm(u, v, 30, 3, 8); return { h: a * 0.6 + d * 0.4, c: mix(mix(rgb(0x3c4a22), rgb(0x66732f), b), rgb(0x857a48), S(0.62, 0.85, d) * 0.5).map((q) => q * (0.7 + 0.42 * a)) as [number, number, number], r: 0.98 }; }, 3 * k, aniso, X),
    paving: bake((u, v) => { const n = 4, x = u * n, y = v * n, fx = x - Math.floor(x), fy = y - Math.floor(y), id = noise(Math.floor(x) / n + 0.01, Math.floor(y) / n + 0.01, 32, 2), e = Math.min(fx, 1 - fx, fy, 1 - fy), b = S(0.004, 0.02, e), g = fbm(u, v, 24, 3, 4); return { h: b * (0.8 + 0.1 * g + 0.1 * id), c: mix(rgb(0x4c4a42), mix(rgb(0x9b968d), rgb(0x86827a), id), b).map((q) => q * (0.82 + 0.26 * g)) as [number, number, number], r: 0.92 }; }, 4 * k, aniso, X),
    soil: bake((u, v) => { const g = fbm(u, v, 14, 4, 12), p = noise(u, v, 110, 3), q = noise(u, v, 90, 5), st = S(0.66, 0.84, q); return { h: g * 0.3 + p * 0.25 + st * 0.2, c: mix(mix(rgb(0x4d4032), rgb(0x756450), g * 0.7 + p * 0.3), rgb(0x877c6c), st * 0.5), r: 1 }; }, 2.4 * k, aniso, X),
  };
}

const canvas = (w: number, h: number) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return [c, c.getContext('2d')!] as const; };
/** Alpha-tested leaf spray. */
export function leafTexture(): THREE.Texture {
  const [c, g] = canvas(256, 256), r = new Rng(5); g.translate(128, 128);
  for (let k = 0; k < 150; k++) { const a = r.range(0, 6.283), d = Math.sqrt(r.next()) * 104, s = r.range(9, 17); g.save(); g.translate(Math.cos(a) * d, Math.sin(a) * d); g.rotate(r.range(0, 6.28)); const l = r.range(24, 44); g.fillStyle = `hsl(${r.range(74, 96)} ${r.range(30, 46)}% ${l}%)`; g.beginPath(); g.moveTo(-s, 0); g.quadraticCurveTo(0, -s * 0.72, s, 0); g.quadraticCurveTo(0, s * 0.72, -s, 0); g.fill(); g.strokeStyle = `hsl(80 30% ${l + 9}%)`; g.lineWidth = 0.8; g.beginPath(); g.moveTo(-s, 0); g.lineTo(s, 0); g.stroke(); g.restore(); }
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4; return t;
}
export function windowTexture(lit: boolean): THREE.Texture {
  const [c, g] = canvas(128, 160); g.fillStyle = '#e4dfd4'; g.fillRect(0, 0, 128, 160); const grd = g.createLinearGradient(0, 8, 0, 152); if (lit) { grd.addColorStop(0, '#ffd79a'); grd.addColorStop(1, '#d9914a'); } else { grd.addColorStop(0, '#46525c'); grd.addColorStop(1, '#1a2026'); }
  g.fillStyle = grd; g.fillRect(9, 9, 110, 142); if (!lit) { g.fillStyle = 'rgba(200,190,170,.30)'; g.fillRect(9, 9, 24, 142); g.fillRect(95, 9, 24, 142); } else { g.fillStyle = 'rgba(120,60,30,.45)'; g.fillRect(9, 9, 22, 142); g.fillRect(97, 9, 22, 142); g.fillStyle = 'rgba(60,34,20,.5)'; g.fillRect(48, 104, 24, 47); }
  g.fillStyle = '#e4dfd4'; g.fillRect(61, 9, 6, 142); g.fillRect(9, 74, 110, 6); const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4; return t;
}
