import { Collision, type Mat } from './collision';
import { Rng } from './math';

/** Things placed in the town. Rendering reads these; rules read their primitives. */
export type ItemType = 'house' | 'extension' | 'shop' | 'flats' | 'balcony' | 'ac' | 'fence' | 'picket' | 'wall' | 'tree' | 'bough' | 'hedge' | 'bush' | 'shed' | 'car' | 'bin' | 'dumpster'
  | 'pot' | 'bottle' | 'crate' | 'box' | 'lamp' | 'bench' | 'gnome' | 'greenhouse' | 'container' | 'tyres' | 'pallet' | 'trellis' | 'drainpipe' | 'awning' | 'mailbox' | 'table' | 'planter' | 'post' | 'stall' | 'bowl' | 'escape' | 'gazebo' | 'slide' | 'pond' | 'porch';
export interface Item { id: number; type: ItemType; x: number; y: number; z: number; yaw: number; w: number; h: number; d: number; v: number; block: number; prims: number[]; dead?: boolean; tilt?: number }
/** Impact speed (m/s) at which something gives way. */
export const BREAK: Partial<Record<ItemType, number>> = { pot: 1.3, bottle: 0.9, box: 2.2, gnome: 1.8, crate: 5.6, picket: 6.4, fence: 7.4, greenhouse: 3.6, bin: 2.4, mailbox: 8.5, trellis: 9.5, bowl: 3 };

export type BlockKind = 'homes' | 'park' | 'shops' | 'flats' | 'allotments' | 'scrapyard';
export interface Block { id: number; i: number; j: number; x: number; z: number; kind: BlockKind; name: string; posts: { x: number; z: number }[]; den: { x: number; z: number } }
export const PITCH = 54, BLOCK = 44, N = 4, EDGE = (PITCH * N) / 2, LIMIT = EDGE + 5.6, KERB = 0.1;
const LAYOUT: BlockKind[][] = [
  ['homes', 'homes', 'shops', 'flats'], ['homes', 'park', 'homes', 'shops'], ['allotments', 'homes', 'flats', 'homes'], ['homes', 'homes', 'scrapyard', 'scrapyard'],
];
const NAMES = [['Larch Rise', 'Chapel Row', 'Fishmarket', 'Belvedere Court'], ['Orchard Close', 'Mallow Park', 'Tanner Street', 'The Parade'], ['The Allotments', 'Quince Lane', 'Harbour Heights', 'Cooper Street'], ['Bramble Way', 'Station Road', 'Old Yard', 'The Breakers']];

export interface Town { seed: number; items: Item[]; blocks: Block[]; col: Collision; food: { x: number; z: number; item: number }[]; lots: { x: number; z: number }[] }
export const blockAt = (x: number, z: number) => { const i = Math.floor((x + EDGE) / PITCH), j = Math.floor((z + EDGE) / PITCH); return i < 0 || j < 0 || i >= N || j >= N ? -1 : j * N + i; };
export const onRoad = (x: number, z: number) => { const f = (v: number) => { const m = (((v + EDGE) % PITCH) + PITCH) % PITCH; return Math.min(m, PITCH - m); }; return Math.min(f(x), f(z)) < 3.2; };

export function buildTown(seed = 9): Town {
  const r = new Rng(seed), col = new Collision(), items: Item[] = [], blocks: Block[] = [], food: Town['food'] = [], lots: Town['lots'] = [];
  const park = { x: -EDGE + PITCH * 1.5, z: -EDGE + PITCH * 1.5 };
  col.terrain = (x, z) => {
    const f = (v: number) => { const m = (((v + EDGE) % PITCH) + PITCH) % PITCH; return Math.min(m, PITCH - m); }; const d = Math.min(f(x), f(z));
    let h = d > 3.25 ? 0 : d > 3.15 ? -KERB * (3.25 - d) * 10 : -KERB;
    const px = x - park.x, pz = z - park.z; if (Math.abs(px) < 22 && Math.abs(pz) < 22) h += 2.1 * Math.exp(-((px - 7) ** 2 + (pz + 6) ** 2) / 46) + 0.12 * Math.sin(px * 0.4) * Math.sin(pz * 0.37) * (1 - Math.max(Math.abs(px), Math.abs(pz)) / 22);
    return h;
  };
  let block = 0;
  const item = (type: ItemType, x: number, z: number, yaw: number, w: number, h: number, d: number, y = 0): Item => { const it: Item = { id: items.length, type, x, y: y + (y === 0 ? Math.max(0, col.terrain(x, z)) : 0), z, yaw, w, h, d, v: r.next(), block, prims: [] }; items.push(it); return it; };
  /** Adds a primitive in item-local coordinates. */
  const prim = (it: Item, kind: 0 | 1 | 2, lx: number, y0: number, lz: number, hx: number, y1: number, hz: number, mat: Mat, yaw = 0) => { const c = Math.cos(it.yaw), s = Math.sin(it.yaw), a = it.yaw + yaw; it.prims.push(col.add({ item: it.id, kind, x: it.x + lx * c + lz * s, z: it.z - lx * s + lz * c, y0: it.y + y0, y1: it.y + y1, hx, hz, c: Math.cos(a), s: Math.sin(a), mat }).id); return it; };
  const box = (type: ItemType, x: number, z: number, yaw: number, w: number, h: number, d: number, mat: Mat, y = 0) => { const it = item(type, x, z, yaw, w, h, d, y); return prim(it, 0, 0, 0, 0, w / 2, h, d / 2, mat); };
  const cyl = (type: ItemType, x: number, z: number, rad: number, h: number, mat: Mat, y = 0) => { const it = item(type, x, z, r.range(0, 6.28), rad * 2, h, rad * 2, y); return prim(it, 1, 0, 0, 0, rad, h, rad, mat); };

  const run = (type: 'fence' | 'picket' | 'wall' | 'hedge', x0: number, z0: number, x1: number, z1: number, h: number, gap?: [number, number]) => {
    const L = Math.hypot(x1 - x0, z1 - z0), step = type === 'wall' || type === 'hedge' ? 3 : 1.83, n = Math.max(1, Math.round(L / step)), w = L / n, yaw = -Math.atan2(z1 - z0, x1 - x0);
    for (let k = 0; k < n; k++) { const t = (k + 0.5) * w; if (gap && t > gap[0] && t < gap[1]) continue; const th = type === 'wall' ? 0.22 : type === 'hedge' ? 0.7 : 0.07; box(type, x0 + ((x1 - x0) * t) / L, z0 + ((z1 - z0) * t) / L, yaw, w, h, th, type === 'wall' ? 'brick' : type === 'hedge' ? 'leaf' : 'wood'); }
  };
  const tree = (x: number, z: number, s = 1) => {
    const h = r.range(3.2, 4.6) * s, rad = r.range(0.15, 0.24) * s, it = item('tree', x, z, r.range(0, 6.28), rad * 2, h, rad * 2); prim(it, 1, 0, -0.1, 0, rad, h, rad, 'bark');
    let a = r.range(0, 6.28); const k = r.int(2, 3);
    for (let q = 0; q < k; q++) { const len = r.range(1.5, 2.5) * s, by = h * r.range(0.6, 0.92), b = item('bough', x + Math.cos(a) * len * 0.5, z - Math.sin(a) * len * 0.5, a, len, 0.14, 0.13, it.y + by); b.v = q; prim(b, 0, 0, 0, 0, len / 2, 0.14, 0.065, 'bark'); a += r.range(1.7, 2.6); }
    return it;
  };
  const car = (x: number, z: number, yaw: number) => { const it = item('car', x, z, yaw, 1.76, 1.44, 4.2); prim(it, 0, 0, 0.2, 0, 0.88, 0.86, 2.1, 'metal'); prim(it, 0, 0, 0.86, -0.25, 0.68, 1.44, 1.05, 'metal'); for (const [a, b] of [[-0.72, 1.3], [0.72, 1.3], [-0.72, -1.3], [0.72, -1.3]]) prim(it, 0, a, 0, b, 0.12, 0.6, 0.31, 'metal'); return it; };
  const clutter = (x: number, z: number, n: number, types: ItemType[]) => { for (let k = 0; k < n; k++) { const t = r.pick(types), px = x + r.range(-1.2, 1.2), pz = z + r.range(-1.2, 1.2); if (col.overlap(px, pz, 0.05, 0.5, 0.3)) continue; if (t === 'pot') cyl('pot', px, pz, r.range(0.12, 0.2), r.range(0.24, 0.38), 'stone'); else if (t === 'bottle') cyl('bottle', px, pz, 0.038, 0.3, 'glass'); else if (t === 'box') box('box', px, pz, r.range(0, 3), r.range(0.4, 0.7), r.range(0.3, 0.5), r.range(0.35, 0.55), 'fabric'); else if (t === 'crate') box('crate', px, pz, r.range(0, 3), 0.55, 0.42, 0.42, 'wood'); else if (t === 'gnome') cyl('gnome', px, pz, 0.1, 0.42, 'stone'); } };
  const bin = (x: number, z: number, yaw: number) => { const b = box('bin', x, z, yaw, 0.56, 1.05, 0.66, 'metal'); food.push({ x, z, item: b.id }); return b; };

  const house = (cx: number, cz: number, face: 1 | -1, lw: number) => {
    // Local frame: +z faces the street. `face` says which way the street lies in world z.
    const yaw = face > 0 ? 0 : Math.PI, W = r.range(7.4, 8.8), D = 7.6, two = r.chance(0.55), H = two ? 5.3 : 3.0, rise = 2.3;
    const at = (lx: number, lz: number): [number, number] => [cx + lx * face, cz + lz * face];
    const shift = r.range(-1, 1) * ((lw - W) / 2 - 1.6), [hx, hz] = at(shift, 2.6), it = item('house', hx, hz, yaw, W, H, D);
    prim(it, 0, 0, -0.1, 0, W / 2, H, D / 2, r.chance(0.5) ? 'brick' : 'plaster'); prim(it, 2, 0, H, 0, W / 2, H + rise, D / 2, 'tile'); prim(it, 0, W * 0.3, H + 0.6, -0.9, 0.32, H + rise + 0.75, 0.32, 'brick');
    const wat = (lx: number, lz: number): [number, number] => [hx + lx * face, hz + lz * face];
    const back = -D / 2;
    // Ways up: drainpipe at the front corner, ivy at the back, or lean-to, then roof.
    cyl('drainpipe', ...wat(W / 2 - 0.35, D / 2 + 0.07), 0.055, H + 0.03, 'wood');
    const tr = box('trellis', ...wat(W / 2 - 1.1, back - 0.05), yaw, 1.5, H + 0.03, 0.09, 'ivy'); void tr;
    if (r.chance(0.7)) { const e = box('extension', ...wat(-W / 2 + 1.9, back - 1.4), yaw, 3.6, 2.45, 2.8, 'brick'); void e; }
    box('porch', ...wat(W * 0.12, D / 2 + 0.45), yaw, 1.7, 0.12, 1.0, 'tile', 2.35);
    // Front garden
    const L = lw / 2, front = 11, low = r.chance(0.5) ? 'picket' : 'hedge'; const [ax, az] = at(-L, front - 0.4), [bx, bz] = at(L, front - 0.4);
    run(low, ax, az, bx, bz, low === 'picket' ? 0.95 : 0.8, r.chance(0.5) ? [lw * 0.38, lw * 0.62] : [lw * 0.08, lw * 0.38]);
    if (r.chance(0.55)) car(...at(-L + 1.5, 8.55), yaw + (r.chance(0.5) ? Math.PI : 0)); else if (r.chance(0.6)) tree(...at(-L + 2.4, 8.6), 0.9);
    bin(...at(shift - W / 2 - 0.45, 2.2), yaw); clutter(...at(shift - 1.2, 7.6), 4, ['pot', 'pot', 'gnome', 'bottle']); box('mailbox', ...at(L * 0.35, front - 1.1), yaw, 0.26, 1.15, 0.4, 'wood');
    // Back garden
    if (r.chance(0.8)) { const s = item('shed', ...at(L - 1.7, -9.4), yaw, 2.4, 2.0, 2.0); prim(s, 0, 0, 0, 0, 1.2, 1.95, 1.0, 'wood'); prim(s, 2, 0, 1.95, 0, 1.25, 2.4, 1.05, 'tile'); }
    if (r.chance(0.65)) tree(...at(-L + 2.2 + r.range(0, 2), -8.6)); if (r.chance(0.4)) { const t = item('table', ...at(0.5, -5.6), yaw, 1.5, 0.74, 0.9); prim(t, 0, 0, 0.66, 0, 0.75, 0.74, 0.45, 'wood'); prim(t, 1, 0, 0, 0, 0.08, 0.66, 0.08, 'wood'); clutter(...at(0.5, -7), 2, ['pot', 'bottle']); }
    if (r.chance(0.3)) greenhouse(...at(1.6, -8.4), yaw); clutter(...at(shift + 0.6, -2.2), 4, ['pot', 'box', 'bottle', 'pot']);
    if (r.chance(0.35)) { const b = cyl('bowl', ...at(shift + 1.2, -1.9), 0.11, 0.06, 'metal'); food.push({ x: b.x, z: b.z, item: b.id }); }
    for (let k = 0; k < 3; k++) { const [x, z] = at(r.range(-L + 1, L - 1), r.range(-9.5, -4)); if (!col.overlap(x, z, 0, 1, 0.6)) item('bush', x, z, 0, r.range(0.7, 1.3), r.range(0.5, 0.9), 1); }
    lots.push({ x: at(0, -6)[0], z: at(0, -6)[1] });
  };
  function greenhouse(x: number, z: number, yaw: number) { const g = item('greenhouse', x, z, yaw, 2, 1.9, 2.4); prim(g, 0, 0, 0, 0, 1, 1.55, 1.2, 'glass'); prim(g, 2, 0, 1.55, 0, 1, 2.05, 1.2, 'glass'); }
  const homes = (x: number, z: number) => {
    const lw = BLOCK / 3, h = BLOCK / 2;
    for (let k = 0; k < 3; k++) { const lx = x - h + lw * (k + 0.5); house(lx, z + h / 2, 1, lw); house(lx, z - h / 2, -1, lw); }
    run('fence', x - h + 0.3, z, x + h - 0.3, z, 1.75, r.chance(0.5) ? [lw * 1.4, lw * 1.55] : undefined);
    for (const s of [1, -1]) for (let k = 0; k <= 3; k++) run('fence', x - h + 0.3 + (lw - 0.2) * k, z + s * 0.4, x - h + 0.3 + (lw - 0.2) * k, z + s * 12, 1.75);
  };
  const shops = (x: number, z: number) => {
    const h = BLOCK / 2;
    for (const s of [1, -1] as const) for (let k = 0; k < 4; k++) {
      const w = 10.6, H = r.range(5.6, 7.4), d = 14, cx = x - h + 5.6 + k * 10.9, cz = z + s * (h - 8.2), yaw = s > 0 ? 0 : Math.PI, it = item('shop', cx, cz, yaw, w, H, d);
      prim(it, 0, 0, -0.1, 0, w / 2, H, d / 2, 'brick'); prim(it, 0, 0, H, d / 2 - 0.12, w / 2, H + 0.4, 0.12, 'stone'); prim(it, 0, 0, H, -d / 2 + 0.12, w / 2, H + 0.25, 0.12, 'stone');
      box('awning', cx, cz + s * (d / 2 + 0.6), yaw, w - 1.6, 0.14, 1.2, 'fabric', 2.5); for (let q = 0; q < 2; q++) box('ac', cx + r.range(-4, 4), cz + r.range(-3, 3), yaw, 1.1, 0.8, 0.8, 'metal', H);
      if (k % 2 === 0) { // rear fire escape
        const bz = cz - s * (d / 2 + 0.65); for (let f = 0; f < 4; f++) { const y = 1.5 + f * 1.45; if (y > H - 0.3) break; box('escape', cx + (f % 2 ? 1.5 : -1.5), bz, yaw, 2.6, 0.07, 1.2, 'stone', y); }
      } else cyl('drainpipe', cx + 3.8, cz - s * (d / 2 + 0.07), 0.06, H + 0.27, 'wood');
      const az = z + s * 1.75; if (r.chance(0.75)) { const dm = box('dumpster', cx + r.range(-3, 3), az, yaw, 1.9, 1.3, 1.05, 'metal'); food.push({ x: dm.x, z: dm.z - s * 0.9, item: dm.id }); } clutter(cx + r.range(-3, 3), z + s * 0.8, 5, ['box', 'crate', 'bottle', 'box', 'crate']);
      if (s > 0 && k === 1) { const st = item('stall', cx, cz + d / 2 + 2, 0, 2.6, 2.3, 1.2); prim(st, 0, 0, 0, 0, 1.3, 0.85, 0.55, 'wood'); prim(st, 0, 0, 2.2, 0, 1.4, 2.3, 0.8, 'fabric'); food.push({ x: cx, z: cz + d / 2 + 3, item: st.id }); }
    }
    for (const s of [1, -1]) run('fence', x + s * (h - 0.4), z - 1.6, x + s * (h - 0.4), z + 1.6, 1.8, r.chance(0.6) ? [0, 1.7] : undefined);
  };
  const flats = (x: number, z: number) => {
    for (const s of [1, -1]) {
      const w = 30, d = 11, fl = 4, H = fl * 2.9, cz = z + s * 11, it = item('flats', x, cz, s > 0 ? 0 : Math.PI, w, H, d); prim(it, 0, 0, -0.1, 0, w / 2, H, d / 2, 'plaster'); prim(it, 0, 0, H, d / 2 - 0.1, w / 2, H + 0.5, 0.1, 'stone'); prim(it, 0, 0, H, -d / 2 + 0.1, w / 2, H + 0.5, 0.1, 'stone'); box('ac', x - 6, cz, 0, 2.2, 1.6, 2.2, 'metal', H);
      for (let k = 0; k < 4; k++) for (let f = 0; f < fl; f++) { const bx = x - 11.2 + k * 7.5, y = 2.9 * f + 0.1; for (const q of f ? [s, -s] : []) { const b = item('balcony', bx, cz + q * (d / 2 + 0.6), q > 0 ? 0 : Math.PI, 3, 1.05, 1.2, y); prim(b, 0, 0, -0.14, 0, 1.5, 0, 0.6, 'stone'); prim(b, 0, 0, 0, 0.57, 1.5, 0.95, 0.03, 'wood'); if (r.chance(0.6)) clutterOn(bx + r.range(-1.1, 1.1), cz + q * (d / 2 + 0.5), y); } box('ac', bx + 2.2, cz - s * (d / 2 + 0.26), 0, 0.9, 0.6, 0.5, 'metal', y + 1.35); }
      cyl('drainpipe', x + w / 2 - 0.5, cz - s * (d / 2 + 0.07), 0.06, H + 0.52, 'wood');
      for (let k = 0; k < 4; k++) if (r.chance(0.7)) car(x - 13 + k * 8, z + s * 2.6, s > 0 ? 0 : Math.PI); bin(x - 16.4, cz, 0); bin(x - 16.4, cz + 1, 0);
      for (let k = 0; k < 3; k++) tree(x + (k - 1) * 14 + r.range(-2, 2), z + s * 19.4, 1.15); run('hedge', x - 21, z + s * 21.3, x + 21, z + s * 21.3, 0.8, [17, 24]);
    }
    for (const s of [1, -1]) run('wall', x + s * 21.5, z - 20, x + s * 21.5, z + 20, 1.5, [17, 23]); clutter(x + 17.5, z, 6, ['box', 'crate', 'bottle', 'pot']);
  };
  function clutterOn(x: number, z: number, y: number) { const it = item('pot', x, z, 0, 0.3, 0.3, 0.3, y); prim(it, 1, 0, 0, 0, 0.15, 0.3, 0.15, 'stone'); }
  const parkBlock = (x: number, z: number) => {
    const h = BLOCK / 2; for (const s of [1, -1]) { run('hedge', x - h + 0.5, z + s * (h - 0.6), x + h - 0.5, z + s * (h - 0.6), 0.95, [18, 26]); run('hedge', x + s * (h - 0.6), z - h + 0.5, x + s * (h - 0.6), z + h - 0.5, 0.95, [18, 26]); }
    item('pond', x - 9, z + 9, 0, 9, 0.1, 7);
    for (let k = 0; k < 26; k++) { const tx = x + r.range(-19, 19), tz = z + r.range(-19, 19); if (Math.hypot(tx - x + 9, tz - z - 9) < 6.5 || Math.hypot(tx - x - 10, tz - z - 12) < 5 || Math.abs(tx - x) < 1.6 || col.overlap(tx, tz, 0, 2, 2)) continue; if (k < 17) tree(tx, tz, r.range(1, 1.4)); else item('bush', tx, tz, 0, r.range(1, 1.8), r.range(0.7, 1.2), 1); }
    for (const s of [1, -1]) { const b = item('bench', x + s * 2.4, z - 3 * s, (s * Math.PI) / 2 + Math.PI, 1.6, 0.85, 0.5); prim(b, 0, 0, 0.4, 0, 0.8, 0.46, 0.25, 'wood'); prim(b, 0, 0, 0.46, -0.23, 0.8, 0.85, 0.03, 'wood'); }
    const g = item('gazebo', x + 10, z + 12, 0, 4, 2.6, 4); for (const a of [-1.8, 1.8]) for (const b of [-1.8, 1.8]) prim(g, 0, a, 0, b, 0.07, 2.4, 0.07, 'wood'); prim(g, 2, 0, 2.4, 0, 2.2, 3.5, 2.2, 'wood'); prim(g, 0, 0, 0, 0, 1.7, 0.14, 1.7, 'wood');
    const sl = item('slide', x + 3, z + 14, 0, 1.2, 1.5, 3.2); prim(sl, 0, 0, 0, -1, 0.55, 1.5, 0.5, 'wood'); prim(sl, 0, 0, 0, 0.1, 0.4, 0.8, 0.5, 'metal'); prim(sl, 0, 0, 0, 1.1, 0.4, 0.35, 0.5, 'metal');
    bin(x + 2.2, z + 17, 0);
  };
  const allotments = (x: number, z: number) => {
    const h = BLOCK / 2; run('picket', x - h + 0.5, z + h - 0.6, x + h - 0.5, z + h - 0.6, 0.95, [19, 25]); run('picket', x - h + 0.5, z - h + 0.6, x + h - 0.5, z - h + 0.6, 0.95, [19, 25]); run('fence', x - h + 0.6, z - h + 1, x - h + 0.6, z + h - 1, 1.75); run('fence', x + h - 0.6, z - h + 1, x + h - 0.6, z + h - 1, 1.75, [20, 23]);
    for (let i = 0; i < 4; i++) for (let j = 0; j < 5; j++) { const px = x - 15 + i * 10, pz = z - 16 + j * 8; if (Math.abs(px - x) < 1.5) continue; const k = (i * 5 + j) % 7; if (k === 3) greenhouse(px, pz, 0); else if (k === 5) { const s = item('shed', px, pz, r.chance(0.5) ? 0 : Math.PI, 2.6, 2, 2.2); prim(s, 0, 0, 0, 0, 1.3, 1.95, 1.1, 'wood'); prim(s, 2, 0, 1.95, 0, 1.35, 2.45, 1.15, 'tile'); } else { box('planter', px - 1.4, pz, 0, 1.5, 0.36, 4.4, 'wood'); box('planter', px + 1.4, pz, 0, 1.5, 0.36, 4.4, 'wood'); } clutter(px + 3.2, pz, 3, ['pot', 'pot', 'box', 'crate', 'gnome']); }
    tree(x + 1.2, z - 7, 1.2); tree(x - 0.8, z + 11, 1.1); for (let q = 0; q < 5; q++) box('pallet', x + 17.5, z + 14, r.range(-0.1, 0.1), 1.2, 0.14, 1, 'wood', q * 0.145);
  };
  const scrap = (x: number, z: number) => {
    const h = BLOCK / 2; for (const s of [1, -1]) { run('wall', x - h + 0.6, z + s * (h - 0.6), x + h - 0.6, z + s * (h - 0.6), 2.1, [18, 26]); run('wall', x + s * (h - 0.6), z - h + 0.6, x + s * (h - 0.6), z + h - 0.6, 2.1, [19, 25]); }
    for (let k = 0; k < 7; k++) { const cx = x + r.range(-15, 15), cz = z + r.range(-15, 15), yaw = r.chance(0.5) ? 0 : Math.PI / 2; if (col.overlap(cx, cz, 0, 2, 4.2)) continue; box('container', cx, cz, yaw, 6, 2.5, 2.4, 'stone'); if (r.chance(0.5)) box('container', cx + r.range(-1, 1), cz, yaw, 6, 2.5, 2.4, 'stone', 2.5); box('crate', cx + (yaw ? 1.7 : 3.6), cz, 0, 1.1, 1.1, 1.1, 'wood'); }
    for (let k = 0; k < 9; k++) { const cx = x + r.range(-18, 18), cz = z + r.range(-18, 18); if (col.overlap(cx, cz, 0, 1, 2.6)) continue; car(cx, cz, r.range(0, 6.28)); }
    for (let k = 0; k < 12; k++) { const cx = x + r.range(-19, 19), cz = z + r.range(-19, 19); if (!col.overlap(cx, cz, 0, 1, 0.8)) cyl('tyres', cx, cz, 0.36, 0.2 * r.int(1, 5), 'fabric'); } for (let k = 0; k < 6; k++) clutter(x + r.range(-17, 17), z + r.range(-17, 17), 4, ['crate', 'box', 'bottle', 'crate']); bin(x + 5, z + 18.5, 0);
  };

  for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
    block = j * N + i; const x = -EDGE + PITCH * (i + 0.5), z = -EDGE + PITCH * (j + 0.5), kind = LAYOUT[j][i]; ({ homes, shops, flats, park: parkBlock, allotments, scrapyard: scrap })[kind](x, z);
    const b: Block = { id: block, i, j, x, z, kind, name: NAMES[j][i], posts: [], den: { x: x + 1, z: z + 2 } };
    const e = PITCH / 2 - 4.1; for (const [sx, sz] of [[-1, -1], [1, 1]]) { const l = cyl('lamp', x + sx * e, z + sz * (e - 9), 0.06, 4.6, 'metal'); b.posts.push({ x: l.x, z: l.z }); }
    let px = x, pz = z; for (let q = 0; q < 60; q++) { px = x + r.range(-9, 9); pz = z + r.range(-9, 9); if (!col.overlap(px, pz, 0, 1.2, 0.7)) break; } const p = box('post', px, pz, r.range(0, 3), 0.13, 0.8, 0.13, 'wood'); b.posts.push({ x: p.x, z: p.z });
    for (let q = 0; q < 80; q++) { const dx = x + r.range(-14, 14), dz = z + r.range(-14, 14); if (!col.overlap(dx, dz, 0, 1.2, 0.8)) { b.den = { x: dx, z: dz }; break; } } blocks.push(b);
  }
  block = -1;
  for (let k = 0; k <= N; k++) for (let j = 0; j < N; j++) for (const o of [-12, 4, 14]) { // kerbside parking
    if (r.chance(0.42)) car(-EDGE + PITCH * k + 2.35, -EDGE + PITCH * (j + 0.5) + o, r.chance(0.5) ? 0 : Math.PI);
  }
  return { seed, items, blocks, col, food, lots };
}

/** Coarse walkability for AI routes: 1 free, 5 needs a jump, 0 blocked. */
export class Nav {
  readonly n = Math.ceil((LIMIT * 2) / 1); readonly cost: Uint8Array;
  private g: Float32Array; private from: Int32Array; private mark: Int32Array; private run = 0;
  constructor(private col: Collision) {
    const n = this.n; this.cost = new Uint8Array(n * n); this.g = new Float32Array(n * n); this.from = new Int32Array(n * n); this.mark = new Int32Array(n * n);
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) this.refresh(i, j);
  }
  private refresh(i: number, j: number) { const x = i - LIMIT + 0.5, z = j - LIMIT + 0.5; let top = 0; for (const p of this.col.near(x, z, 0.55)) { if (p.y0 > 0.5) continue; const t = this.col.topAt(p, x, z, 0.42); if (t > top) top = t; } this.cost[i + j * this.n] = top > 2.15 ? 0 : top > 0.3 ? (top > 1 ? 6 : 4) : onRoad(x, z) ? 2 : 1; }
  touch(x: number, z: number) { const a = Math.floor(x + LIMIT), b = Math.floor(z + LIMIT); for (let j = b - 1; j <= b + 1; j++) for (let i = a - 1; i <= a + 1; i++) if (i >= 0 && j >= 0 && i < this.n && j < this.n) this.refresh(i, j); }
  path(ax: number, az: number, bx: number, bz: number, limit = 6000): { x: number; z: number }[] | null {
    const n = this.n, c = (v: number) => Math.max(0, Math.min(n - 1, Math.floor(v + LIMIT))), s = c(ax) + c(az) * n; let gx = c(bx), gz = c(bz);
    if (!this.cost[gx + gz * n]) { let best = 1e9, q = -1; for (let j = -4; j <= 4; j++) for (let i = -4; i <= 4; i++) { const X = gx + i, Z = gz + j; if (X < 0 || Z < 0 || X >= n || Z >= n || !this.cost[X + Z * n]) continue; if (i * i + j * j < best) { best = i * i + j * j; q = X + Z * n; } } if (q < 0) return null; gx = q % n; gz = (q / n) | 0; }
    const goal = gx + gz * n, R = ++this.run, heap: number[] = [], key: number[] = []; const h = (k: number) => Math.hypot((k % n) - gx, ((k / n) | 0) - gz);
    const push = (k: number, f: number) => { let i = heap.length; heap.push(k); key.push(f); while (i) { const p = (i - 1) >> 1; if (key[p] <= key[i]) break; [heap[p], heap[i]] = [heap[i], heap[p]]; [key[p], key[i]] = [key[i], key[p]]; i = p; } };
    const pop = () => { const r = heap[0], a = heap.pop()!, b = key.pop()!; if (heap.length) { heap[0] = a; key[0] = b; let i = 0; for (;;) { let m = i * 2 + 1; if (m >= heap.length) break; if (m + 1 < heap.length && key[m + 1] < key[m]) m++; if (key[i] <= key[m]) break; [heap[m], heap[i]] = [heap[i], heap[m]]; [key[m], key[i]] = [key[i], key[m]]; i = m; } } return r; };
    this.g[s] = 0; this.mark[s] = R; this.from[s] = -1; push(s, h(s)); let it = 0;
    while (heap.length && it++ < limit) {
      const k = pop(); if (k === goal) { const out: { x: number; z: number }[] = []; for (let q = k; q >= 0; q = this.from[q]) out.push({ x: (q % n) - LIMIT + 0.5, z: ((q / n) | 0) - LIMIT + 0.5 }); return out.reverse(); }
      const x = k % n, z = (k / n) | 0;
      for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) { if (!i && !j) continue; const X = x + i, Z = z + j; if (X < 0 || Z < 0 || X >= n || Z >= n) continue; const q = X + Z * n, w = this.cost[q]; if (!w || (i && j && (!this.cost[x + i + z * n] || !this.cost[x + (z + j) * n]))) continue; const g = this.g[k] + w * (i && j ? 1.414 : 1); if (this.mark[q] !== R || g < this.g[q]) { this.mark[q] = R; this.g[q] = g; this.from[q] = k; push(q, g + h(q)); } }
    }
    return null;
  }
}
