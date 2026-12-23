import { clamp, dist2, lerp, Rng, wrapAngle } from './math';
import { findLanding, MAX_LEAP, newMove, SPEED, stepMove, type MoveEvent, type MoveInput, type MoveState } from './move';
import { MISSIONS, newStats, type Stats } from './missions';
import { CAT_NAMES, RIVALS } from './names';
import { blockAt, BREAK, buildTown, EDGE, KERB, LIMIT, N, Nav, onRoad, PITCH, type Item, type Town } from './town';

/** The rules of the game. Knows nothing about rendering, input devices or sockets, so a browser tab or a server can own it. */
export const TICK = 1 / 60;
export type Act = '' | 'swipeL' | 'swipeR' | 'bite' | 'hiss' | 'meow' | 'eat' | 'groom' | 'mark' | 'rub' | 'hit' | 'blink';
export type Food = '' | 'fish' | 'scraps' | 'mouse' | 'bird';
export type Order = 'follow' | 'hold' | 'attack';
export interface PlayerInput extends MoveInput { attack: boolean; interact: boolean; hiss: boolean; blink: boolean; meow: boolean }
export const NO_INPUT: PlayerInput = { mx: 0, mz: 0, sprint: false, crouch: false, jump: false, attack: false, interact: false, hiss: false, blink: false, meow: false };

type State = 'idle' | 'wander' | 'go' | 'fight' | 'flee' | 'follow' | 'guard' | 'curious';
interface Brain { st: State; t: number; x: number; z: number; path: { x: number; z: number }[] | null; pi: number; repath: number; foe: number; stuck: number; lx: number; lz: number; hop: number; side: number; think: number }
export interface Cat {
  id: number; name: string; gang: number; role: 'player' | 'leader' | 'member' | 'stray'; seed: number; scale: number; girth: number; str: number; bold: number;
  m: MoveState; px: number; py: number; pz: number; pyaw: number;
  hp: number; morale: number; hunger: number; act: Act; actT: number; actD: number; struck: boolean; combo: number; cd: number; downT: number;
  wounds: [number, number, number, number]; scars: { x: number; y: number; z: number; w: number }[];
  anger: number; fear: number; joy: number; posture: 'stand' | 'sit' | 'loaf' | 'sleep'; look: number; carry: Food; home: number; trust: Record<number, number>; blinkCd: number; ai: Brain; lost: boolean; pouncing: boolean; idle: number;
}
export interface Gang { id: number; name: string; color: number; leader: number; rival: boolean; attackT: number }
export interface Turf { owner: number; marks: Record<number, number> }
export interface War { block: number; att: number; def: number; attLeft: number; defLeft: number; t: number; away: number; called: number }
export interface Prey { id: number; kind: 'mouse' | 'bird'; x: number; y: number; z: number; yaw: number; vx: number; vy: number; vz: number; st: number; t: number; gone: number; hx: number; hz: number }
export interface Loot { id: number; kind: Food; x: number; y: number; z: number; t: number }
export interface Traffic { id: number; x: number; z: number; yaw: number; v: number; axis: 0 | 1; line: number; dir: number; turn: number; color: number }
export interface Player { id: number; cat: number; gang: number; order: Order; respect: number; mission: number; stats: Stats; input: PlayerInput; mark: number; prompt: string; fallen: string[]; deaths: number; done: boolean }
export type GameEvent =
  | { k: 'step' | 'jump' | 'land' | 'hiss' | 'meow' | 'purr' | 'swipe' | 'grab' | 'honk' | 'eat' | 'squeak' | 'flap' | 'mark'; id: number; x: number; y: number; z: number; v: number }
  | { k: 'hit'; id: number; by: number; x: number; y: number; z: number; v: number }
  | { k: 'break'; item: number; dx: number; dz: number; v: number; tip: boolean }
  | { k: 'toast'; to: number; text: string; tone: 'info' | 'good' | 'bad' }
  | { k: 'mission'; to: number; index: number } | { k: 'turf'; block: number; owner: number };
export interface SaveData { v: 1; seed: number; time: number; name: string; clan: string; color: number; look: number; turf: number[]; respect: number; mission: number; stats: Stats; fallen: string[]; cats: { name: string; seed: number; scale: number; girth: number; str: number; bold: number; scars: Cat['scars'] }[]; scars: Cat['scars']; at: [number, number, number]; hunger: number; beaten: string[] }

const VDIR = [-1, 1, -1, 1, 1], HDIR = [1, -1, 1, -1, -1], LANE = -1.35;
const REACH = 0.62;

export class World {
  readonly town: Town; readonly nav: Nav; readonly rng: Rng;
  cats: Cat[] = []; private byId = new Map<number, Cat>(); gangs: Gang[] = []; turf: Turf[] = []; wars: War[] = []; prey: Prey[] = []; loot: Loot[] = []; traffic: Traffic[] = []; players = new Map<number, Player>();
  events: GameEvent[] = []; time = 17.2; rain = 0; tick = 0; private nid = 1; private rainT = 260; private preyT = 0; private slow = 0; private broken: { it: Item; t: number }[] = []; private mv: MoveEvent[] = [];
  /** Rivals permanently leaderless in this world. */
  beaten: string[] = [];

  constructor(seed = 9) {
    this.town = buildTown(seed); this.nav = new Nav(this.town.col); this.rng = new Rng(seed * 31 + 7);
    this.turf = this.town.blocks.map(() => ({ owner: -1, marks: {} }));
    RIVALS.forEach((g, i) => { const id = i + 1; this.gangs.push({ id, name: g.name, color: g.color, leader: -1, rival: true, attackT: 200 + i * 90 }); g.blocks.forEach((b) => (this.turf[b].owner = id)); const l = this.spawnCat(id, 'leader', g.blocks[0], g.leaderSeed); l.name = g.leader; l.scale = 1.16; l.str = 1.55; l.bold = 1; l.girth = 0.006; this.gangs[i].leader = l.id; for (let k = 0; k < 6; k++) this.spawnCat(id, 'member', g.blocks[(k + 1) % g.blocks.length]); });
    for (let k = 0; k < 11; k++) this.spawnCat(-1, 'stray', [8, 4, 6, 9, 12, 13, 8, 9, 6, 13, 12][k]);
    for (let k = 0; k < 7; k++) this.traffic.push(this.newTraffic(k)); for (let k = 0; k < 26; k++) this.spawnPrey();
  }
  cat(id: number) { return this.byId.get(id); }
  gang(id: number) { return this.gangs.find((g) => g.id === id); }

  // ---------------------------------------------------------------- spawning
  private spawnCat(gang: number, role: Cat['role'], home: number, seed = this.rng.int(1, 1e6)): Cat {
    const r = this.rng, b = this.town.blocks[home]; let x = b.den.x, z = b.den.z;
    for (let q = 0; q < 40; q++) { const a = b.x + r.range(-20, 20), c = b.z + r.range(-20, 20); if (!this.town.col.overlap(a, c, 0.02, 1.5, 0.35) && this.nav.cost[Math.floor(a + LIMIT) + Math.floor(c + LIMIT) * this.nav.n] === 1) { x = a; z = c; break; } }
    const c: Cat = {
      id: this.nid++, name: r.pick(CAT_NAMES), gang, role, seed, scale: r.range(0.9, 1.08), girth: r.chance(0.2) ? r.range(0.004, 0.012) : r.range(0, 0.003), str: r.range(0.75, 1.15), bold: r.range(0.25, 0.95),
      m: newMove(x, this.town.col.terrain(x, z), z, r.range(-3, 3)), px: x, py: 0, pz: z, pyaw: 0, hp: 100, morale: 1, hunger: 0.2, act: '', actT: 0, actD: 1, struck: false, combo: 0, cd: 0, downT: 0,
      wounds: [0, 0, 0, 0], scars: [], anger: 0, fear: 0, joy: 0, posture: 'stand', look: 0, carry: '', home, trust: {}, blinkCd: 0, lost: false, pouncing: false, idle: 0,
      ai: { st: 'idle', t: r.range(0, 6), x, z, path: null, pi: 0, repath: 0, foe: 0, stuck: 0, lx: x, lz: z, hop: 0, side: r.chance(0.5) ? 1 : -1, think: r.range(0, 0.3) },
    };
    if (r.chance(gang > 0 ? 0.6 : 0.3)) c.scars.push(this.scar()); this.cats.push(c); this.byId.set(c.id, c); return c;
  }
  private scar() { const r = this.rng, s = r.chance(0.5) ? 1 : -1; return r.chance(0.35) ? { x: s * 0.03, y: 0.262, z: 0.215, w: 0.008 } : { x: s * 0.045, y: r.range(0.15, 0.2), z: r.range(-0.1, 0.1), w: r.range(0.012, 0.02) }; }
  addPlayer(name: string, clan: string, color: number, look: number, save?: SaveData): Player {
    const id = this.nid++, g: Gang = { id: 100 + id, name: clan, color, leader: 0, rival: false, attackT: 300 }; this.gangs.push(g);
    const c = this.spawnCat(g.id, 'player', 8, look); c.name = name; c.scale = 1; c.girth = 0.0015; c.str = 1.15; c.scars = save?.scars ?? []; c.hunger = save?.hunger ?? 0.55; g.leader = c.id;
    const p: Player = { id, cat: c.id, gang: g.id, order: 'follow', respect: save?.respect ?? 0, mission: save?.mission ?? 0, stats: save?.stats ?? newStats(), input: { ...NO_INPUT }, mark: 0, prompt: '', fallen: save?.fallen ?? [], deaths: 0, done: false }; this.players.set(id, p);
    if (save) {
      this.time = save.time; save.turf.forEach((o, i) => { this.turf[i].owner = o === 0 ? g.id : o; }); this.beaten = save.beaten ?? [];
      for (const gg of this.gangs) if (gg.rival) { const l = this.byId.get(gg.leader); if (l && this.beaten.includes(l.name)) { this.remove(l); gg.leader = -1; } }
      this.place(c, ...save.at);
      for (const s of save.cats) { const m = this.spawnCat(g.id, 'member', 8, s.seed); Object.assign(m, s); this.place(m, c.m.x + this.rng.range(-1.5, 1.5), c.m.y, c.m.z + this.rng.range(-1.5, 1.5)); }
    } else { const b = this.town.blocks[8]; this.place(c, b.x, 0, b.z - 2); }
    return p;
  }
  removePlayer(id: number) { const p = this.players.get(id); if (!p) return; for (const c of [...this.cats]) if (c.gang === p.gang) this.remove(c); this.turf.forEach((t) => { if (t.owner === p.gang) t.owner = -1; }); this.gangs = this.gangs.filter((g) => g.id !== p.gang); this.wars = this.wars.filter((w) => w.att !== p.gang && w.def !== p.gang); this.players.delete(id); }
  save(id: number): SaveData {
    const p = this.players.get(id)!, c = this.byId.get(p.cat)!, g = this.gang(p.gang)!;
    return { v: 1, seed: this.town.seed, time: this.time, name: c.name, clan: g.name, color: g.color, look: c.seed, turf: this.turf.map((t) => (t.owner === p.gang ? 0 : t.owner)), respect: p.respect, mission: p.mission, stats: p.stats, fallen: p.fallen, scars: c.scars, at: [c.m.x, c.m.y, c.m.z], hunger: c.hunger, beaten: this.beaten,
      cats: this.cats.filter((q) => q.gang === p.gang && q.role === 'member' && !q.lost).map((q) => ({ name: q.name, seed: q.seed, scale: q.scale, girth: q.girth, str: q.str, bold: q.bold, scars: q.scars })) };
  }
  private place(c: Cat, x: number, y: number, z: number) { const o = c.m; c.m = newMove(x, this.town.col.ground(x, z, y + 0.4), z, o.yaw); c.px = x; c.py = c.m.y; c.pz = z; c.pyaw = o.yaw; c.ai.path = null; c.ai.lx = x; c.ai.lz = z; }
  private remove(c: Cat) { this.byId.delete(c.id); this.cats = this.cats.filter((q) => q !== c); }
  private spawnPrey() {
    const r = this.rng; for (let q = 0; q < 20; q++) { const x = r.range(-EDGE + 6, EDGE - 6), z = r.range(-EDGE + 6, EDGE - 6); if (onRoad(x, z) || this.town.col.overlap(x, z, 0.02, 0.6, 0.3)) continue; const bird = r.chance(0.45), n = bird ? r.int(1, 3) : 1; for (let k = 0; k < n; k++) { const px = x + r.range(-0.8, 0.8) * k, pz = z + r.range(-0.8, 0.8) * k; this.prey.push({ id: this.nid++, kind: bird ? 'bird' : 'mouse', x: px, y: this.town.col.terrain(px, pz), z: pz, yaw: r.range(-3, 3), vx: 0, vy: 0, vz: 0, st: 0, t: r.range(0, 3), gone: 0, hx: px, hz: pz }); } return; }
  }

  // ---------------------------------------------------------------- queries
  private hostile(a: Cat, b: Cat) { if (a === b || a.gang === b.gang || b.hp <= 0 || b.lost) return false; if (a.gang < 0 || b.gang < 0) return false; return true; }
  foes(c: Cat, r: number): Cat | null { let best: Cat | null = null, bd = r * r; for (const o of this.cats) { if (!this.hostile(c, o) || o.m.mode === 'down') continue; const d = dist2(c.m.x, c.m.z, o.m.x, o.m.z) + (c.m.y - o.m.y) ** 2 * 2; if (d < bd) { bd = d; best = o; } } return best; }
  clan(gang: number) { return this.cats.filter((c) => c.gang === gang && !c.lost); }
  clanCap(p: Player) { return Math.min(14, 4 + this.turf.filter((t) => t.owner === p.gang).length * 2 + Math.floor(p.respect / 80)); }
  private near(x: number, z: number, r: number) { for (const p of this.players.values()) { const c = this.byId.get(p.cat); if (c && dist2(c.m.x, c.m.z, x, z) < r * r) return true; } return false; }
  private emit(k: 'step' | 'jump' | 'land' | 'hiss' | 'meow' | 'purr' | 'swipe' | 'grab' | 'honk' | 'eat' | 'squeak' | 'flap' | 'mark', c: { id: number; m?: MoveState; x?: number; y?: number; z?: number }, v = 1) { this.events.push({ k, id: c.id, x: c.m?.x ?? c.x ?? 0, y: c.m?.y ?? c.y ?? 0, z: c.m?.z ?? c.z ?? 0, v }); }
  toast(to: number, text: string, tone: 'info' | 'good' | 'bad' = 'info') { this.events.push({ k: 'toast', to, text, tone }); }
  private say(gang: number, text: string, tone: 'info' | 'good' | 'bad' = 'info') { for (const p of this.players.values()) if (p.gang === gang) this.toast(p.id, text, tone); }
  private playerOf(c: Cat) { for (const p of this.players.values()) if (p.cat === c.id) return p; return null; }

  // ---------------------------------------------------------------- frame
  step(dt = TICK) {
    this.tick++; this.time = (this.time + dt / 62) % 24;                         // one day in about 25 minutes
    if ((this.rainT -= dt) < 0) this.rainT = this.rain > 0.5 ? 300 + this.rng.range(0, 300) : 70 + this.rng.range(0, 90), this.wet = this.rain <= 0.5;
    this.rain = clamp(this.rain + (this.wet ? 0.08 : -0.05) * dt, 0, 1);
    for (const c of this.cats) { c.px = c.m.x; c.py = c.m.y; c.pz = c.m.z; c.pyaw = c.m.yaw; }
    for (const p of this.players.values()) this.stepPlayer(p, dt);
    for (const c of [...this.cats]) if (c.role !== 'player') this.stepNpc(c, dt);
    this.separate(); this.stepPrey(dt); this.stepTraffic(dt);
    if ((this.slow -= dt) < 0) { this.slow = 0.5; this.director(0.5); }
    for (const l of this.loot) l.t -= dt; this.loot = this.loot.filter((l) => l.t > 0);
  }
  private wet = false;

  private move(c: Cat, i: MoveInput, dt: number) {
    const lame = Math.max(...c.wounds), ev = this.mv; ev.length = 0; const big = 1 - c.girth * 12;
    stepMove(c.m, i, dt, this.town.col, { speed: (1 - lame * 0.45) * big * (0.94 + c.scale * 0.06), jump: (1 - lame * 0.4) * big }, ev);
    c.m.x = clamp(c.m.x, -LIMIT, LIMIT); c.m.z = clamp(c.m.z, -LIMIT, LIMIT);
    for (const e of ev) {
      if (e.k === 'jump') { this.emit('jump', c, e.v); this.kickOff(c); }
      else if (e.k === 'grab') this.emit('grab', c);
      else if (e.k === 'bump') { const it = this.town.items[e.prim.item]; const need = it && BREAK[it.type]; if (need !== undefined && e.v * c.scale > need * (0.75 + it.v * 0.5)) { this.smash(it, Math.sin(c.m.yaw), Math.cos(c.m.yaw), e.v); c.m.speed *= 0.6; if (need > 5) this.hurt(c, 4, null); } }
      else if (e.k === 'land') { this.emit('land', c, e.v); const top = this.town.col.last; this.town.col.ground(c.m.x, c.m.z, c.m.y + 0.05); const on = this.town.col.last ?? top; if (on) { const it = this.town.items[on.item], need = BREAK[it.type]; if (need !== undefined && need < 4 && e.v > need * 1.25) this.smash(it, Math.sin(c.m.yaw), Math.cos(c.m.yaw), e.v * 0.6); }
        c.pouncing = false; const bad = e.roll > 1.1; if (e.v > (bad ? 4 : 10.4)) { const d = (e.v - (bad ? 3 : 9.6)) * (bad ? 5 : 6.5); this.hurt(c, d, null); if (this.rng.chance(0.4)) c.wounds[this.rng.int(0, 3)] = clamp(d / 40, 0.15, 0.8); if (bad && c.hp > 0) { c.act = 'hit'; c.actT = 0; c.actD = 0.6; } } }
    }
  }
  /** Leaping off something light knocks it over. */
  private kickOff(c: Cat) { this.town.col.ground(c.px, c.pz, c.py + 0.05); const p = this.town.col.last; if (!p) return; const it = this.town.items[p.item]; if (['pot', 'bottle', 'gnome', 'box'].includes(it.type)) this.smash(it, -Math.sin(c.m.yaw), -Math.cos(c.m.yaw), 1.5); }

  smash(it: Item, dx: number, dz: number, v: number) {
    if (it.dead) return; const tip = it.type === 'bin';
    it.dead = true; for (const id of it.prims) this.town.col.prims[id].dead = true; this.nav.touch(it.x, it.z); this.broken.push({ it, t: 420 });
    this.events.push({ k: 'break', item: it.id, dx, dz, v, tip }); for (const p of this.players.values()) { const c = this.byId.get(p.cat); if (c && dist2(c.m.x, c.m.z, it.x, it.z) < 9) p.stats.broken++; }
    if (tip) for (let k = 0; k < 2; k++) this.drop(this.rng.chance(0.4) ? 'fish' : 'scraps', it.x + dx * (0.7 + k * 0.3) + this.rng.range(-0.2, 0.2), it.y + 0.05, it.z + dz * (0.7 + k * 0.3) + this.rng.range(-0.2, 0.2));
    // Anything resting on it goes too.
    for (const q of [...this.town.col.near(it.x, it.z, Math.max(it.w, it.d) / 2)]) { const o = this.town.items[q.item]; if (!o.dead && o.y > it.y + it.h - 0.08 && o.y < it.y + it.h + 0.08 && BREAK[o.type] !== undefined) this.smash(o, dx, dz, v * 0.7); }
    for (const c of this.cats) if (c.gang < 0 && dist2(c.m.x, c.m.z, it.x, it.z) < 25) this.spook(c, it.x, it.z, 0.25);
  }
  private drop(kind: Food, x: number, y: number, z: number) { this.loot.push({ id: this.nid++, kind, x, y: this.town.col.ground(x, z, y + 0.3), z, t: 150 }); }

  hurt(c: Cat, d: number, by: Cat | null) {
    if (c.hp <= 0 || c.lost) return; c.hp -= d; c.morale -= d / 110; c.posture = 'stand'; c.idle = 0;
    if (d > 9 && this.rng.chance(d / 60)) { const l = this.rng.int(0, 3); c.wounds[l] = clamp(c.wounds[l] + 0.35, 0, 1); }
    if (d > 13 && c.scars.length < 4 && this.rng.chance(0.18)) c.scars.push(this.scar());
    if (by) { this.events.push({ k: 'hit', id: c.id, by: by.id, x: c.m.x, y: c.m.y + 0.18, z: c.m.z, v: d }); if (c.role !== 'player' && c.ai.st !== 'flee') { if (c.gang < 0) this.spook(c, by.m.x, by.m.z, 1); else { c.ai.st = 'fight'; c.ai.foe = by.id; } const p = this.playerOf(by); if (p) c.trust[p.id] = Math.max(0, (c.trust[p.id] ?? 0) - 40); } }
    if (c.hp <= 0) this.fall(c, by);
  }
  private fall(c: Cat, by: Cat | null) {
    c.hp = 0; c.m.mode = 'down'; c.downT = c.role === 'player' ? 4 : 9; c.act = ''; if (c.carry) { this.drop(c.carry, c.m.x, c.m.y, c.m.z); c.carry = ''; } this.ticket(c);
    const bp = by && this.playerOf(by); if (bp) bp.respect += c.role === 'leader' ? 60 : 6;
    if (c.role === 'leader') { this.beaten.push(c.name); const g = this.gang(c.gang); if (g) g.leader = -1; for (const p of this.players.values()) if (by && by.gang === p.gang) { p.stats.leaders.push(c.name); this.toast(p.id, `${c.name} is beaten. The ${g?.name} are leaderless.`, 'good'); } }
    if (c.role === 'member' && !this.gang(c.gang)?.rival) { // your own: the clan can lose cats for good
      if (this.rng.chance(0.35)) { c.lost = true; for (const p of this.players.values()) if (p.gang === c.gang) { p.fallen.push(c.name); this.toast(p.id, `${c.name} did not get up. They are gone.`, 'bad'); } } else this.say(c.gang, `${c.name} is badly hurt and will limp home.`, 'bad');
    }
  }
  private ticket(c: Cat) { for (const w of this.wars) { const d = dist2(c.m.x, c.m.z, this.town.blocks[w.block].x, this.town.blocks[w.block].z) < 45 ** 2; if (!d) continue; if (c.gang === w.att) w.attLeft--; else if (c.gang === w.def) w.defLeft--; } }

  // ---------------------------------------------------------------- actions
  private begin(c: Cat, a: Act, d: number) { c.act = a; c.actT = 0; c.actD = d; c.struck = false; }
  private stepAct(c: Cat, dt: number) {
    c.cd -= dt; c.blinkCd -= dt; if (!c.act) return; c.actT += dt / c.actD;
    if ((c.act === 'swipeL' || c.act === 'swipeR' || c.act === 'bite') && !c.struck && c.actT > 0.32) { c.struck = true; this.strike(c, c.act === 'bite' ? 13 : 8, REACH + (c.act === 'bite' ? 0.05 : 0)); }
    if (c.actT >= 1) c.act = '';
  }
  attack(c: Cat) {
    if (c.cd > 0 || c.m.mode === 'climb' || c.m.mode === 'down' || c.m.mode === 'air') return;
    const f = this.foes(c, 2.7), fx = Math.sin(c.m.yaw), fz = Math.cos(c.m.yaw);
    if (f) { const d = Math.hypot(f.m.x - c.m.x, f.m.z - c.m.z); if (d < 1.1) c.m.yaw = wrapAngle(c.m.yaw + clamp(wrapAngle(Math.atan2(f.m.x - c.m.x, f.m.z - c.m.z) - c.m.yaw), -1.4, 1.4));
      if (d > 0.95 && (c.m.speed > 1.2 || c.m.crouch > 0.5)) { this.pounce(c, f.m.x, f.m.z, d); return; } }
    else if (c.m.crouch > 0.5 || c.m.speed > 4) { let q: Prey | null = null, bd = 2.6; for (const p of this.prey) { const d = Math.hypot(p.x - c.m.x, p.z - c.m.z); if (d < bd && !p.gone && (p.x - c.m.x) * fx + (p.z - c.m.z) * fz > 0.3 * d) { bd = d; q = p; } } this.pounce(c, q ? q.x + q.vx * 0.25 : c.m.x + fx * 1.6, q ? q.z + q.vz * 0.25 : c.m.z + fz * 1.6, q ? bd : 1.6); return; }
    c.combo = c.cd > -0.5 ? (c.combo + 1) % 4 : 0; this.begin(c, c.combo === 3 ? 'bite' : c.combo % 2 ? 'swipeR' : 'swipeL', c.combo === 3 ? 0.42 : 0.34); c.cd = c.combo === 3 ? 0.55 : 0.3; this.emit('swipe', c);
  }
  private pounce(c: Cat, x: number, z: number, d: number) { const dx = (x - c.m.x) / (d || 1), dz = (z - c.m.z) / (d || 1), T = clamp(0.24 + d * 0.07, 0.26, 0.45), v = Math.max(d - 0.18, 0.4) / T; c.m.yaw = Math.atan2(dx, dz); c.m.vx = dx * v; c.m.vz = dz * v; c.m.vy = 4.9 * T; c.m.y += 0.02; c.m.mode = 'air'; c.m.air = 0; c.m.hold = 9; c.m.roll = 0; c.m.held = false; c.m.charge = 0; c.pouncing = true; c.cd = 0.75; c.m.stamina = Math.max(0, c.m.stamina - 0.06); this.emit('jump', c, 3); }
  private strike(c: Cat, dmg: number, reach: number) {
    const fx = Math.sin(c.m.yaw), fz = Math.cos(c.m.yaw);
    for (const o of this.cats) {
      if (o === c || o.gang === c.gang || o.hp <= 0) continue; if (o.gang < 0 && !this.playerOf(c)) continue; const dx = o.m.x - c.m.x, dz = o.m.z - c.m.z, d = Math.hypot(dx, dz); if (d > reach + 0.1 || Math.abs(o.m.y - c.m.y) > 0.45 || (d > 0.15 && (dx * fx + dz * fz) / d < 0.25)) continue;
      const back = Math.cos(wrapAngle(o.m.yaw - c.m.yaw)) > 0.6 ? 1.4 : 1; this.hurt(o, dmg * c.str * back * this.rng.range(0.8, 1.2), c); if (o.hp > 0) { if (!o.act || o.act === 'groom') this.begin(o, 'hit', 0.3); if (o.m.mode === 'ground') { o.m.x += (dx / (d || 1)) * 0.05; o.m.z += (dz / (d || 1)) * 0.05; } } break;
    }
    for (const p of this.prey) if (!p.gone && Math.hypot(p.x - c.m.x, p.z - c.m.z) < reach * 0.8 && Math.abs(p.y - c.m.y) < 0.5) { this.catchPrey(c, p); break; }
    for (const q of [...this.town.col.near(c.m.x + fx * 0.35, c.m.z + fz * 0.35, 0.16)]) { const it = this.town.items[q.item]; if (['pot', 'bottle', 'gnome', 'box', 'bowl'].includes(it.type) && Math.abs(it.y - c.m.y) < 0.6) { this.smash(it, fx, fz, 2.2); break; } if (it.type === 'bin' && c.role === 'player') { this.smash(it, fx, fz, 2); break; } }
  }
  private catchPrey(c: Cat, p: Prey) { p.gone = 1; this.emit(p.kind === 'mouse' ? 'squeak' : 'flap', p); if (c.carry) this.drop(c.carry, c.m.x, c.m.y, c.m.z); c.carry = p.kind; const pl = this.playerOf(c); if (pl) { pl.stats.caught++; pl.respect += 2; } }
  private pounceHits(c: Cat) {
    if (!c.pouncing || c.m.mode !== 'air') return;
    for (const p of this.prey) if (!p.gone && Math.hypot(p.x - c.m.x, p.z - c.m.z) < 0.38 && Math.abs(p.y - c.m.y) < 0.6) { this.catchPrey(c, p); return; }
    for (const o of this.cats) if (this.hostile(c, o) && o.m.mode !== 'down' && dist2(o.m.x, o.m.z, c.m.x, c.m.z) < 0.15 && Math.abs(o.m.y - c.m.y) < 0.45) { c.pouncing = false; const s = Math.hypot(c.m.vx, c.m.vz) || 1, ux = c.m.vx / s, uz = c.m.vz / s; this.hurt(o, 15 * c.str * this.rng.range(0.85, 1.2), c); if (o.hp > 0 && o.m.mode !== 'climb') { o.m.mode = 'air'; o.m.air = 0; o.m.vy = 1.7; o.m.vx = ux * 2.4; o.m.vz = uz * 2.4; o.m.roll = 2.7 * (this.rng.chance(0.5) ? 1 : -1); o.m.y += 0.03; o.m.hold = 1; } c.m.vx *= 0.25; c.m.vz *= 0.25; return; }
  }
  hiss(c: Cat) { if (c.act || c.cd > 0) return; this.begin(c, 'hiss', 0.95); c.cd = 1.1; this.emit('hiss', c); for (const o of this.cats) { if (o === c || dist2(o.m.x, o.m.z, c.m.x, c.m.z) > 9) continue; if (o.gang < 0) this.spook(o, c.m.x, c.m.z, 0.7); else if (this.hostile(c, o)) { o.morale -= 0.14 * c.str * (1.2 - o.bold * 0.7); } } }
  private spook(c: Cat, x: number, z: number, k: number) { c.fear = Math.max(c.fear, k); for (const p in c.trust) c.trust[p] = Math.max(0, c.trust[p] - k * 15); if (k > 0.5 && c.role === 'stray') { const a = Math.atan2(c.m.x - x, c.m.z - z); this.goto(c, c.m.x + Math.sin(a) * 12, c.m.z + Math.cos(a) * 12, 'flee', 4); } }

  // ---------------------------------------------------------------- player
  private stepPlayer(p: Player, dt: number) {
    const c = this.byId.get(p.cat)!; const i = p.input; p.prompt = '';
    if (c.m.mode === 'down') { this.move(c, NO_INPUT, dt); if ((c.downT -= dt) <= 0) this.wakeUp(p, c); return; }
    this.stepAct(c, dt); const busy = c.act === 'eat' || c.act === 'mark' || c.act === 'rub';
    const st = c.act === 'blink' || c.act === 'hiss' || busy; this.move(c, st ? { ...i, mx: 0, mz: 0, jump: false } : i, dt); this.pounceHits(c);
    if (i.attack) this.attack(c); if (i.hiss) this.hiss(c);
    if (i.meow && !c.act) { this.begin(c, 'meow', 0.7); this.emit('meow', c); }
    if (i.blink && !c.act && c.m.mode === 'ground' && c.blinkCd < 0) { this.begin(c, 'blink', 1.3); c.blinkCd = 2.2; this.blinkAt(p, c); }
    i.attack = i.hiss = i.meow = i.blink = false;
    const foe = this.foes(c, 7); c.anger = lerp(c.anger, foe ? 0.7 : 0, 1 - Math.exp(-3 * dt)); c.look = foe?.id ?? 0;
    c.fear = Math.max(0, c.fear - dt * 0.5); c.idle = c.m.speed < 0.1 && c.m.mode === 'ground' && !foe && !c.act ? c.idle + dt : 0; c.posture = c.idle > 40 ? 'loaf' : c.idle > 7 ? 'sit' : 'stand';
    let friend = false; for (const o of this.cats) if (o.gang === c.gang && o !== c && dist2(o.m.x, o.m.z, c.m.x, c.m.z) < 4) friend = true; c.joy = lerp(c.joy, friend && !foe && c.m.speed < 3 ? 0.8 : 0, 1 - Math.exp(-2 * dt));
    c.hunger = clamp(c.hunger + dt / 900 * (1 + c.m.speed * 0.15), 0, 1); if (c.hunger < 0.85 && !foe) c.hp = Math.min(100, c.hp + dt * (c.idle > 7 ? 3.2 : 0.7) * (1.2 - c.hunger)); if (c.hunger >= 1) c.hp = Math.max(8, c.hp - dt * 0.4); if (c.hunger > 0.9) c.m.stamina = Math.min(c.m.stamina, 0.5);
    for (let k = 0; k < 4; k++) c.wounds[k] = Math.max(0, c.wounds[k] - dt / (c.posture !== 'stand' ? 45 : 160)); c.morale = 1;
    if (c.m.y > 4.5 && c.m.mode === 'ground') p.stats.roof = 1;
    this.interact(p, c, i.interact, dt); this.befriendTick(p, c, dt); this.progress(p);
  }
  private wakeUp(p: Player, c: Cat) {
    p.deaths++; const own = this.turf.findIndex((t) => t.owner === p.gang), b = this.town.blocks[own >= 0 ? own : 8]; c.hp = 55; c.wounds = [0, 0, 0, 0]; c.wounds[this.rng.int(0, 3)] = 0.35; if (c.scars.length < 4) c.scars.push(this.scar()); c.anger = 0; this.place(c, b.den.x, 0.3, b.den.z); p.respect = Math.max(0, p.respect - 10);
    this.wars = this.wars.filter((w) => { if (w.att === p.gang) { this.toast(p.id, `Driven out of ${this.town.blocks[w.block].name}.`, 'bad'); return false; } return true; }); this.toast(p.id, `You drag yourself back to ${b.name}. One more scar.`, 'bad');
    for (const m of this.cats) if (m.gang === p.gang && m !== c && !m.lost && m.hp > 0) this.place(m, b.den.x + this.rng.range(-1.5, 1.5), 0.3, b.den.z + this.rng.range(-1.5, 1.5));
  }
  private interact(p: Player, c: Cat, held: boolean, dt: number) {
    const idle = !c.act || c.act === 'mark' || c.act === 'eat'; if (!idle || c.m.mode !== 'ground') { p.mark = 0; return; }
    const once = held && !this.held.has(p.id); if (held) this.held.add(p.id); else this.held.delete(p.id);
    // Offer what you carry, or eat it.
    const pal = this.nearestStray(p, c, 1.3);
    if (c.carry) {
      if (pal) { p.prompt = `Give the ${c.carry} to ${pal.name}`; if (once) { this.trust(p, pal, 45); pal.carry = ''; this.begin(pal, 'eat', 2.4); this.emit('eat', pal); this.toast(p.id, `${pal.name} takes the ${c.carry}. That helps.`, 'good'); c.carry = ''; } return; }
      p.prompt = `Eat the ${c.carry}`; if (held && c.act !== 'eat') { this.begin(c, 'eat', 1.9); this.emit('eat', c); } if (c.act === 'eat' && c.actT > 0.9) { this.feed(p, c, c.carry); c.carry = ''; c.act = ''; } return;
    }
    let l: Loot | null = null, bd = 0.55; for (const q of this.loot) { const d = Math.hypot(q.x - c.m.x, q.z - c.m.z); if (d < bd && Math.abs(q.y - c.m.y) < 0.4) { bd = d; l = q; } }
    if (l) { p.prompt = `Pick up the ${l.kind}`; if (once) { c.carry = l.kind; this.loot = this.loot.filter((q) => q !== l); } return; }
    for (const f of this.town.food) { const it = this.town.items[f.item]; if (it.dead || it.type === 'bin') continue; if (Math.hypot(f.x - c.m.x, f.z - c.m.z) < 1.25 && c.m.y < it.y + it.h + 0.3) { if ((this.stock.get(f.item) ?? 0) > this.tick) continue; p.prompt = it.type === 'stall' ? 'Steal a fish' : it.type === 'bowl' ? 'Eat someone else’s dinner' : 'Root through the dumpster'; if (once) { this.stock.set(f.item, this.tick + 60 * 75); if (it.type === 'bowl') { this.feed(p, c, 'scraps'); this.begin(c, 'eat', 1.4); } else c.carry = it.type === 'stall' ? 'fish' : 'scraps'; } return; } }
    if (pal) { const t = pal.trust[p.id] ?? 0; if (t >= 55) { p.prompt = `Head-bump ${pal.name}`; if (once) { this.begin(c, 'rub', 1.2); this.begin(pal, 'rub', 1.2); this.emit('purr', c); this.trust(p, pal, 25); } return; } }
    const bi = blockAt(c.m.x, c.m.z);
    if (bi >= 0) for (let k = 0; k < 3; k++) { const q = this.town.blocks[bi].posts[k]; if (Math.hypot(q.x - c.m.x, q.z - c.m.z) > 0.75 || c.m.y > 1) continue; const t = this.turf[bi]; const w = this.wars.find((v) => v.block === bi);
      if (t.owner === p.gang && !w) { p.prompt = 'Your scent is fresh here'; return; } if (w) { p.prompt = 'Win the fight first'; return; } if ((t.marks[k] ?? -1) === p.gang) { p.prompt = 'Marked. Find the other posts'; return; }
      p.prompt = t.owner > 0 ? `Mark over the ${this.gang(t.owner)?.name}: this means war` : 'Hold to mark this post'; if (held) { if (c.act !== 'mark') { this.begin(c, 'mark', 1.8); this.emit('mark', c); } p.mark += dt / 1.7; if (p.mark >= 1) { p.mark = 0; c.act = ''; this.markPost(p, bi, k); } } else { p.mark = 0; if (c.act === 'mark') c.act = ''; } return; }
    p.mark = 0; if (c.act === 'mark') c.act = '';
  }
  private held = new Set<number>(); private stock = new Map<number, number>();
  private feed(p: Player, c: Cat, k: Food) { const v = { fish: 0.6, mouse: 0.4, bird: 0.5, scraps: 0.28, '': 0 }[k]; c.hunger = Math.max(0, c.hunger - v); c.hp = Math.min(100, c.hp + v * 45); p.stats.eaten++; }
  private markPost(p: Player, b: number, k: number) {
    const t = this.turf[b], name = this.town.blocks[b].name; p.stats.posts++; p.respect += 2;
    if (t.owner > 0 && t.owner !== p.gang) { this.startWar(b, p.gang, t.owner); return; }
    t.marks[k] = p.gang; const n = [0, 1, 2].filter((q) => t.marks[q] === p.gang).length; if (n === 3) { this.take(b, p.gang); this.toast(p.id, `${name} is yours.`, 'good'); p.respect += 10; } else this.toast(p.id, `${name}: ${n} of 3 posts marked.`);
  }
  private take(b: number, g: number) { this.turf[b].owner = g; this.turf[b].marks = {}; this.events.push({ k: 'turf', block: b, owner: g }); }
  private nearestStray(p: Player, c: Cat, r: number) { let best: Cat | null = null, bd = r; for (const o of this.cats) { if (o.gang >= 0 || o.role !== 'stray' || o.m.mode !== 'ground') continue; const d = Math.hypot(o.m.x - c.m.x, o.m.z - c.m.z); if (d < bd && Math.abs(o.m.y - c.m.y) < 0.6) { bd = d; best = o; } } void p; return best; }
  private trust(p: Player, c: Cat, d: number) {
    const v = clamp((c.trust[p.id] ?? 0) + d, 0, 100); c.trust[p.id] = v; if (d > 5) { c.fear = 0; c.joy = 1; } if (v < 100) return;
    if (this.clan(p.gang).length >= this.clanCap(p)) { c.trust[p.id] = 90; this.toast(p.id, 'Your clan is full. Hold more turf to feed more cats.', 'info'); return; }
    c.gang = p.gang; c.role = 'member'; c.ai.st = 'follow'; c.joy = 1; p.stats.friends++; p.respect += 12; this.emit('purr', c); this.toast(p.id, `${c.name} joins the ${this.gang(p.gang)!.name}.`, 'good');
  }
  /** Slow blinking at a cat that can see you builds trust (Humphrey et al. 2020). */
  private blinkAt(p: Player, c: Cat) {
    for (const o of this.cats) { if (o.gang >= 0) continue; const dx = o.m.x - c.m.x, dz = o.m.z - c.m.z, d = Math.hypot(dx, dz); if (d > 5 || d < 0.1) continue; if ((dx * Math.sin(c.m.yaw) + dz * Math.cos(c.m.yaw)) / d < 0.2) continue; if (Math.abs(wrapAngle(Math.atan2(-dx, -dz) - o.m.yaw)) > 1.9) continue; o.ai.st = 'curious'; o.ai.t = 5; o.look = c.id; o.pending = 0.9; this.trust(p, o, 15 * (1.25 - o.bold * 0.3)); return; }
  }
  private befriendTick(p: Player, c: Cat, dt: number) {
    for (const o of this.cats) { if (o.gang >= 0) continue; const d = Math.hypot(o.m.x - c.m.x, o.m.z - c.m.z); if (d > 6) continue; const t = o.trust[p.id] ?? 0;
      if (c.m.speed > 3.2 && d < 4) { o.fear = Math.min(1, o.fear + dt * 1.6 * (1.3 - o.bold)); if (o.fear > 0.85 && t < 70) this.spook(o, c.m.x, c.m.z, 0.9); }
      else if (d < 3.4 && c.m.speed < 0.9 && o.ai.st !== 'flee') { this.trust(p, o, dt * (c.m.crouch > 0.5 || c.posture !== 'stand' ? 2.6 : 1.1)); o.look = c.id; if (o.ai.st === 'wander' || o.ai.st === 'idle') { o.ai.st = 'curious'; o.ai.t = 3; } } }
  }
  private progress(p: Player) {
    if (p.mission >= MISSIONS.length) { p.done = true; return; } const m = MISSIONS[p.mission];
    if (m.value(this.missionCtx(p)) >= m.goal) { p.respect += m.reward; p.mission++; this.events.push({ k: 'mission', to: p.id, index: p.mission }); }
  }
  missionCtx(p: Player) { return { s: p.stats, clan: this.clan(p.gang).length, turf: this.turf.filter((t) => t.owner === p.gang).length, total: 16 }; }
  order(p: Player, o: Order) { p.order = o; const c = this.byId.get(p.cat)!; for (const m of this.cats) if (m.gang === p.gang && m.role === 'member') { m.ai.path = null; if (o === 'attack') { const f = this.foes(c, 24) ?? this.foes(m, 24); if (f) { m.ai.st = 'fight'; m.ai.foe = f.id; } } else if (o === 'hold') { m.ai.st = 'guard'; m.ai.x = m.m.x; m.ai.z = m.m.z; } else m.ai.st = 'follow'; } if (!c.act) { this.begin(c, 'meow', 0.6); this.emit('meow', c, 1.2); } }

  // ---------------------------------------------------------------- gang wars
  private startWar(b: number, att: number, def: number) {
    if (this.wars.some((w) => w.block === b)) return; const a = this.clan(att).length, d = this.clan(def).length, name = this.town.blocks[b].name, player = !this.gang(att)?.rival;
    this.wars.push({ block: b, att, def, attLeft: player ? a + 3 : Math.min(5, a), defLeft: player ? clamp(Math.ceil(d * 0.6), 3, 7) : d + 2, t: 0, away: 0, called: 0 });
    this.say(att, `Turf war for ${name}. Rout the ${this.gang(def)?.name}.`, 'bad'); this.say(def, `The ${this.gang(att)?.name} are moving on ${name}. Defend it.`, 'bad');
  }
  private director(dt: number) {
    for (const w of [...this.wars]) {
      w.t += dt; const b = this.town.blocks[w.block];
      if ((w.called -= dt) <= 0) { w.called = 7; for (const side of [w.att, w.def]) { const g = this.gang(side); if (!g?.rival) continue; const crew = this.cats.filter((c) => c.gang === side && c.hp > 0 && c.ai.st !== 'flee').sort((x, y) => dist2(x.m.x, x.m.z, b.x, b.z) - dist2(y.m.x, y.m.z, b.x, b.z)).slice(0, side === w.att ? w.attLeft : w.defLeft); for (const c of crew) { if (c.role === 'leader' && w.block !== c.home) continue; const seen = this.near(c.m.x, c.m.z, 26); if (!seen && dist2(c.m.x, c.m.z, b.x, b.z) > 32 ** 2) { const e = this.rng.chance(0.5) ? 1 : -1; const x = b.x + e * 23, z = b.z + this.rng.range(-20, 20); if (!this.near(x, z, 14)) this.place(c, x, 0.1, z); } if (c.ai.st !== 'fight') this.goto(c, b.x + this.rng.range(-9, 9), b.z + this.rng.range(-9, 9), 'go', 9); } } }
      let near = false; for (const p of this.players.values()) if (p.gang === w.att || p.gang === w.def) { const c = this.byId.get(p.cat)!; if (dist2(c.m.x, c.m.z, b.x, b.z) < 46 ** 2) near = true; }
      w.away = near ? 0 : w.away + dt; const pa = !this.gang(w.att)?.rival;
      if (w.away > 25) { // nobody there: settle it on numbers
        if (pa) { w.attLeft = 0; } else if (this.rng.chance(clamp(0.35 + (this.guards(w.block, w.def) * 0.16), 0, 0.9))) w.attLeft = 0; else w.defLeft = 0;
      }
      if (w.defLeft <= 0 || w.attLeft <= 0) {
        const win = w.defLeft <= 0; this.wars = this.wars.filter((q) => q !== w); if (win) this.take(w.block, w.att); const loser = win ? w.def : w.att; for (const c of this.cats) if (c.gang === loser && c.role !== 'player' && c.hp > 0 && this.gang(loser)?.rival) this.goto(c, this.town.blocks[c.home].den.x, this.town.blocks[c.home].den.z, 'flee', 10);
        for (const p of this.players.values()) { if (p.gang === w.att) { if (win) { p.stats.takeovers++; p.respect += 25; this.toast(p.id, `${b.name} is yours. The ${this.gang(w.def)?.name} scatter.`, 'good'); } else this.toast(p.id, `The attack on ${b.name} is over. They kept it.`, 'bad'); } if (p.gang === w.def) { if (win) this.toast(p.id, `${b.name} is lost to the ${this.gang(w.att)?.name}.`, 'bad'); else { p.stats.defended++; p.respect += 25; this.toast(p.id, `${b.name} holds. They will think twice.`, 'good'); } } }
      }
    }
    for (const g of this.gangs) { if (!g.rival) continue; const own = this.turf.filter((t) => t.owner === g.id).length, crew = this.cats.filter((c) => c.gang === g.id);
      if (own && crew.length < Math.min(9, 3 + own * 2) && this.rng.chance(dt / 45)) { const b = this.turf.findIndex((t) => t.owner === g.id); if (!this.near(this.town.blocks[b].x, this.town.blocks[b].z, 40)) this.spawnCat(g.id, 'member', b); }
      if ((g.attackT -= dt) < 0) { g.attackT = this.rng.range(170, 300); if (!own && crew.length < 3) continue; const t = [...this.turf.keys()].filter((k) => this.turf[k].owner !== g.id && this.turf[k].owner > 0 && !this.wars.some((w) => w.block === k)); const mine = t.filter((k) => this.turf[k].owner > 100); const pick = mine.length && this.rng.chance(0.75) ? this.rng.pick(mine) : 0; if (pick !== 0 || (mine.includes(0))) { if (this.wars.length < 2 && crew.length > 2) this.startWar(pick, g.id, this.turf[pick].owner); } } }
    const strays = this.cats.filter((c) => c.role === 'stray').length; if (strays < 9 && this.rng.chance(dt / 40)) { const b = this.rng.int(0, 15); if (!this.near(this.town.blocks[b].x, this.town.blocks[b].z, 40)) this.spawnCat(-1, 'stray', b); }
    if ((this.preyT -= dt) < 0) { this.preyT = 4; this.prey = this.prey.filter((p) => !p.gone); if (this.prey.length < 30) this.spawnPrey(); }
    for (const b of this.broken) b.t -= dt; for (const b of this.broken) if (b.t < 0 && !this.near(b.it.x, b.it.z, 45)) { b.it.dead = false; for (const id of b.it.prims) this.town.col.prims[id].dead = false; this.nav.touch(b.it.x, b.it.z); this.events.push({ k: 'break', item: b.it.id, dx: 0, dz: 0, v: 0, tip: false }); b.t = 1e9; } this.broken = this.broken.filter((b) => b.t < 1e8);
  }
  private guards(b: number, g: number) { const q = this.town.blocks[b]; return this.cats.filter((c) => c.gang === g && c.role === 'member' && dist2(c.m.x, c.m.z, q.x, q.z) < 900).length; }

  // ---------------------------------------------------------------- cat AI
  private goto(c: Cat, x: number, z: number, st: State, t: number) { const a = c.ai; a.st = st; a.x = clamp(x, -LIMIT + 1, LIMIT - 1); a.z = clamp(z, -LIMIT + 1, LIMIT - 1); a.t = t; a.path = null; a.repath = 0; c.posture = 'stand'; }
  private stepNpc(c: Cat, dt: number) {
    const a = c.ai, r = this.rng;
    if (c.m.mode === 'down') { this.move(c, NO_INPUT, dt); if ((c.downT -= dt) <= 0) { if (c.lost || c.role === 'leader' || this.gang(c.gang)?.rival) this.remove(c); else { c.hp = 40; c.morale = 0.7; c.wounds[r.int(0, 3)] = 0.6; c.m.mode = 'ground'; a.st = 'follow'; if (c.gang < 0) a.st = 'idle'; } } return; }
    if (!this.near(c.m.x, c.m.z, 62)) { // out of sight: cheap motion, no collision
      a.t -= dt; c.hp = Math.min(100, c.hp + dt); c.act = ''; const go = a.st === 'go' || a.st === 'flee' || a.st === 'follow'; if (go) { if (a.st === 'follow') { const l = this.byId.get(this.gang(c.gang)?.leader ?? 0); if (l) { a.x = l.m.x; a.z = l.m.z; } } const d = Math.hypot(a.x - c.m.x, a.z - c.m.z); if (d > 1) { const s = (4 * dt) / d; const x = c.m.x + (a.x - c.m.x) * s, z = c.m.z + (a.z - c.m.z) * s; c.m.x = x; c.m.z = z; c.m.y = this.town.col.terrain(x, z); c.m.mode = 'ground'; } else if (a.st !== 'follow') a.st = 'idle'; } return;
    }
    this.stepAct(c, dt); const i: MoveInput = { mx: 0, mz: 0, sprint: false, crouch: false, jump: false }; c.fear = Math.max(0, c.fear - dt * 0.22); if (!c.look) c.anger = Math.max(0, c.anger - dt * 0.6); c.joy = Math.max(0, c.joy - dt * 0.12);
    if ((c.pending ?? 0) > 0 && (c.pending! -= dt) <= 0 && !c.act) this.begin(c, 'blink', 1.4);
    for (let k = 0; k < 4; k++) c.wounds[k] = Math.max(0, c.wounds[k] - dt / 90); if (a.st !== 'fight') { c.hp = Math.min(100, c.hp + dt * 1.2); c.morale = Math.min(1, c.morale + dt * 0.05); }
    const leader = c.gang > 100 ? this.byId.get(this.gang(c.gang)?.leader ?? 0) : null, pl = leader && this.playerOf(leader);
    if ((a.think -= dt) < 0) {
      a.think = 0.25 + r.next() * 0.12; const turf = blockAt(c.m.x, c.m.z), war = this.wars.some((w) => (w.att === c.gang || w.def === c.gang) && w.block === turf);
      if (c.gang > 0 && a.st !== 'flee' && a.st !== 'fight') { const f = this.foes(c, war ? 16 : c.gang > 100 ? 6 : turf >= 0 && this.turf[turf].owner === c.gang ? 7.5 : 4); if (f && (war || this.sees(c, f)) && !(pl?.order === 'hold' && dist2(f.m.x, f.m.z, c.m.x, c.m.z) > 12)) { if (!war && c.gang < 100 && dist2(f.m.x, f.m.z, c.m.x, c.m.z) > 9) { c.look = f.id; c.anger = Math.min(1, c.anger + 0.25); c.posture = 'stand'; if (r.chance(0.12)) this.hiss(c); if (c.anger > 0.95) { a.st = 'fight'; a.foe = f.id; } } else { a.st = 'fight'; a.foe = f.id; } } else if (a.st !== 'curious') c.look = 0; }
      if (a.st === 'fight' && (c.morale < 0.12 || (c.hp < 26 && r.chance((1 - c.bold) * 0.5)))) { this.ticket(c); const f = this.byId.get(a.foe); const h = c.gang > 0 && leader ? leader.m : this.town.blocks[c.home].den; const away = f ? Math.atan2(c.m.x - f.m.x, c.m.z - f.m.z) : 0; if (c.role !== 'leader') { this.goto(c, leader ? h.x : c.m.x + Math.sin(away) * 18, leader ? h.z : c.m.z + Math.cos(away) * 18, 'flee', 7); c.fear = 1; c.look = 0; } }
    }
    a.t -= dt;
    switch (a.st) {
      case 'idle': case 'guard': {
        if (a.st === 'guard' && Math.hypot(a.x - c.m.x, a.z - c.m.z) > 2.5) { this.walkTo(c, i, a.x, a.z, 0.8, dt); break; }
        if (a.t < 0) { const k = r.next(), night = this.time > 20 || this.time < 6; a.t = r.range(5, 16); if (a.st === 'idle' && k < (night ? 0.62 : 0.4)) { const b = this.town.blocks[c.home]; this.goto(c, b.x + r.range(-20, 20), b.z + r.range(-20, 20), 'wander', 30); } else { c.posture = k < 0.62 ? 'sit' : k < 0.82 ? 'loaf' : k < 0.9 && !night ? 'sleep' : 'stand'; if (c.posture === 'sit' && r.chance(0.6)) this.begin(c, 'groom', 5); } } break;
      }
      case 'curious': { const o = this.byId.get(c.look); c.posture = o && a.t > 0 && Math.hypot(o.m.x - c.m.x, o.m.z - c.m.z) < 2.4 ? 'sit' : 'stand'; if (!o || a.t < 0) { a.st = 'idle'; a.t = 4; c.look = 0; break; } const pp = this.playerOf(o), t = pp ? (c.trust[pp.id] ?? 0) : 0, d = Math.hypot(o.m.x - c.m.x, o.m.z - c.m.z), w = Math.atan2(o.m.x - c.m.x, o.m.z - c.m.z); if (t > 55 && d > 0.75 && o.m.speed < 1) { this.walkTo(c, i, o.m.x, o.m.z, 0.3, dt); c.joy = 1; } else if (Math.abs(wrapAngle(w - c.m.yaw)) > 0.7) { i.mx = Math.sin(w) * 0.12; i.mz = Math.cos(w) * 0.12; } break; }
      case 'wander': if (this.walkTo(c, i, a.x, a.z, 0.36 + c.bold * 0.2, dt) || a.t < 0) { a.st = 'idle'; a.t = r.range(2, 7); } break;
      case 'go': if (this.walkTo(c, i, a.x, a.z, 1, dt, true) || a.t < 0) { a.st = 'idle'; a.t = 2; } break;
      case 'flee': i.sprint = true; if (this.walkTo(c, i, a.x, a.z, 1, dt, true) || a.t < 0) { a.st = c.gang > 100 ? 'follow' : 'idle'; a.t = r.range(3, 7); c.morale = Math.max(c.morale, 0.5); } break;
      case 'follow': {
        if (!leader) { a.st = 'idle'; break; } const k = c.id % 6, back = 0.8 + (k % 3) * 0.55, sd = (k % 2 ? 1 : -1) * (0.45 + (k % 3) * 0.25), s = Math.sin(leader.m.yaw), q = Math.cos(leader.m.yaw), tx = leader.m.x - s * back + q * sd, tz = leader.m.z - q * back - s * sd, d = Math.hypot(tx - c.m.x, tz - c.m.z);
        if (d > 48) { const x = leader.m.x - s * 14, z = leader.m.z - q * 14; if (!this.town.col.overlap(x, z, 0.05, 1, 0.3)) this.place(c, x, 0.2, z); } 
        if (d > 1.1 || (d > 0.45 && leader.m.speed > 0.6)) { this.walkTo(c, i, tx, tz, clamp(d * 0.45, 0.3, 1), dt, d > 3.2); if (leader.m.crouch > 0.5 && d < 4) { i.crouch = true; i.sprint = d > 1.5; } c.posture = 'stand'; a.t = r.range(4, 9); } else if (a.t < 0 && leader.m.speed < 0.2) { a.t = r.range(5, 14); c.posture = r.pick(['sit', 'sit', 'loaf', 'stand'] as const); if (r.chance(0.3)) this.begin(c, 'groom', 4); } if (d < 3 && leader.m.speed < 3) c.joy = Math.max(c.joy, 0.75); break;
      }
      case 'fight': this.fight(c, i, dt); break;
    }
    if (c.act === 'groom' && (i.mx || i.mz || a.st === 'fight')) c.act = ''; const hold = c.act === 'blink' || c.act === 'eat' || c.act === 'rub' || c.act === 'hiss'; if (hold) i.mx = i.mz = 0; this.move(c, i, dt); this.pounceHits(c);
  }
  private sees(a: Cat, b: Cat) { const dx = b.m.x - a.m.x, dy = b.m.y - a.m.y, dz = b.m.z - a.m.z, d = Math.hypot(dx, dy, dz) || 1; return this.town.col.ray(a.m.x, a.m.y + 0.24, a.m.z, dx / d, dy / d, dz / d, d) > d - 0.2; }
  private fight(c: Cat, i: MoveInput, dt: number) {
    const a = c.ai, f = this.byId.get(a.foe); if (!f || !this.hostile(c, f) || f.m.mode === 'down' || Math.hypot(f.m.x - c.m.x, f.m.z - c.m.z) > 22) { const n = this.foes(c, 14); if (n) a.foe = n.id; else { a.st = c.gang > 100 ? 'follow' : 'idle'; a.t = 2; c.look = 0; } return; }
    c.look = f.id; c.anger = 1; c.posture = 'stand'; const dx = f.m.x - c.m.x, dz = f.m.z - c.m.z, d = Math.hypot(dx, dz), up = f.m.y - c.m.y, w = Math.atan2(dx, dz);
    if (d > 2.6) { this.walkTo(c, i, f.m.x, f.m.z, 1, dt, d > 3.5); return; }
    if (up > 0.5) { if (c.m.mode === 'ground' && up < MAX_LEAP && this.rng.chance(dt * 0.9)) { c.m.yaw = w; c.m.held = true; c.m.charge = 1; } else this.walkTo(c, i, c.m.x - dx * 0.4, c.m.z - dz * 0.4, 0.3, dt); return; }
    const face = Math.abs(wrapAngle(w - c.m.yaw)); const eager = 0.55 + c.bold * 0.6;
    if (d < 0.58) { if (face > 0.5) { i.mx = Math.sin(w) * 0.15; i.mz = Math.cos(w) * 0.15; } if (c.cd < 0 && !c.act && this.rng.chance(dt * 2.6 * eager)) this.attack(c); else if (c.hp < 45 && this.rng.chance(dt * 0.6)) { c.m.yaw = w + Math.PI; i.mx = -Math.sin(w); i.mz = -Math.cos(w); } }
    else { // circle, feint, close in or pounce
      if (this.rng.chance(dt * 0.5)) a.side *= -1; const press = c.cd < 0 ? 0.75 : 0.1, x = Math.sin(w) * press + Math.cos(w) * a.side * 0.42, z = Math.cos(w) * press - Math.sin(w) * a.side * 0.42; i.mx = x * 0.8; i.mz = z * 0.8;
      if (d > 1 && c.cd < 0 && face < 0.5 && c.m.mode === 'ground' && this.rng.chance(dt * 0.8 * eager)) this.pounce(c, f.m.x + f.m.vx * 0.2, f.m.z + f.m.vz * 0.2, d); else if (this.rng.chance(dt * 0.22)) this.hiss(c);
    }
  }
  /** Steers toward a point, following a route when the way is blocked and hopping what can be hopped. */
  private walkTo(c: Cat, i: MoveInput, x: number, z: number, pace: number, dt: number, run = false): boolean {
    const a = c.ai, m = c.m; let tx = x, tz = z; const D = Math.hypot(x - m.x, z - m.z); if (D < 0.45) return true;
    if ((a.repath -= dt) < 0) { a.repath = 1.6 + this.rng.next(); a.path = D > 2.5 ? this.nav.path(m.x, m.z, x, z, 2600) : null; a.pi = 1; }
    if (a.path) { while (a.pi < a.path.length - 1 && Math.hypot(a.path[a.pi].x - m.x, a.path[a.pi].z - m.z) < 0.85) a.pi++; const q = a.path[Math.min(a.pi, a.path.length - 1)]; if (a.pi < a.path.length - 1) { tx = q.x; tz = q.z; } }
    let w = Math.atan2(tx - m.x, tz - m.z); a.stuck = Math.hypot(m.x - a.lx, m.z - a.lz) < 0.35 * dt ? a.stuck + dt : Math.max(0, a.stuck - dt * 2); a.lx = m.x; a.lz = m.z;
    a.hop -= dt; const fx = Math.sin(w), fz = Math.cos(w);
    if (m.mode === 'ground' && a.hop < 0) { const h = this.town.col.overlap(m.x + fx * 0.42, m.z + fz * 0.42, m.y + 0.17, m.y + 0.3, 0.09); if (h || a.stuck > 0.3) { const L = findLanding(this.town.col, m, fx, fz, MAX_LEAP, 2); if (L) { m.yaw = w; m.held = true; m.charge = 1; i.jump = false; a.hop = 0.9; } else { a.hop = 0.35; if (a.stuck > 0.5) { a.side *= -1; a.repath = Math.min(a.repath, 0.3); a.stuck = 0; } } } }
    if (a.stuck > 0.15 && a.hop < 0.35) w += a.side * 1.15; if (m.mode === 'climb') { i.mx = -m.nx; i.mz = -m.nz; return false; }
    // Get down from narrow tops instead of balancing forever.
    i.mx = Math.sin(w) * pace; i.mz = Math.cos(w) * pace; i.sprint = run && D > 1.5; if (m.mode === 'ground' && m.y > this.town.col.terrain(m.x, m.z) + 0.3 && a.hop < 0) { m.held = true; m.charge = 0.02; m.yaw = w; a.hop = 0.8; }
    return false;
  }
  private separate() {
    const s = this.cats; for (let i = 0; i < s.length; i++) for (let j = i + 1; j < s.length; j++) { const a = s[i], b = s[j], dx = b.m.x - a.m.x, dz = b.m.z - a.m.z, d2 = dx * dx + dz * dz; if (d2 > 0.0676 || d2 < 1e-8 || Math.abs(a.m.y - b.m.y) > 0.25 || a.m.mode !== 'ground' || b.m.mode !== 'ground') continue; const d = Math.sqrt(d2), k = ((0.26 - d) / d) * 0.25; if (!this.town.col.overlap(a.m.x - dx * k, a.m.z - dz * k, a.m.y + 0.17, a.m.y + 0.24, 0.09)) { a.m.x -= dx * k; a.m.z -= dz * k; } if (!this.town.col.overlap(b.m.x + dx * k, b.m.z + dz * k, b.m.y + 0.17, b.m.y + 0.24, 0.09)) { b.m.x += dx * k; b.m.z += dz * k; } }
  }

  // ---------------------------------------------------------------- prey and traffic
  private stepPrey(dt: number) {
    for (const p of this.prey) {
      if (p.gone || !this.near(p.x, p.z, 45)) continue; p.t -= dt; let th: Cat | null = null, bd = 1e9; for (const c of this.cats) { const d = Math.hypot(c.m.x - p.x, c.m.z - p.z), q = d * (c.m.crouch > 0.5 ? 2.6 : c.m.speed < 0.3 ? 1.8 : c.m.speed > 3 ? 0.55 : 0.9); if (q < bd && Math.abs(c.m.y - p.y) < 3) { bd = q; th = c; } }
      if (p.kind === 'bird') {
        if (p.st === 0) { if (bd < 2.7) { p.st = 1; p.t = this.rng.range(5, 9); const a = Math.atan2(p.x - th!.m.x, p.z - th!.m.z) + this.rng.range(-0.6, 0.6); p.vx = Math.sin(a) * 4; p.vz = Math.cos(a) * 4; p.vy = 4.2; p.yaw = a; this.emit('flap', p); } else if (p.t < 0) { p.t = this.rng.range(0.5, 2.4); p.yaw += this.rng.range(-1.2, 1.2); p.vx = this.rng.chance(0.6) ? 0.35 : 0; } else if (p.vx > 0) { const x = p.x + Math.sin(p.yaw) * p.vx * dt, z = p.z + Math.cos(p.yaw) * p.vx * dt; if (!this.town.col.overlap(x, z, p.y + 0.05, p.y + 0.2, 0.1)) { p.x = x; p.z = z; p.y = this.town.col.terrain(x, z); } } }
        else { const top = p.t > 1.6; const y = this.town.col.ground(p.x, p.z, p.y + 1); p.vy += ((top ? y + 7 - p.y : -2.4) - p.vy) * dt * 1.4; if (top) { const a = Math.atan2(p.hx - p.x, p.hz - p.z), sp = 6; p.vx += (Math.sin(a + 1.2) * sp - p.vx) * dt; p.vz += (Math.cos(a + 1.2) * sp - p.vz) * dt; } else { p.vx *= 1 - dt; p.vz *= 1 - dt; } p.x += p.vx * dt; p.z += p.vz * dt; p.y += p.vy * dt; p.yaw = Math.atan2(p.vx, p.vz); if (!top && p.y <= y + 0.02) { p.y = y; p.st = 0; p.vx = p.vy = p.vz = 0; p.t = 1; } }
      } else { // mice hug cover and bolt
        if (bd < 2.1 && p.st === 0) { p.st = 1; p.t = this.rng.range(1.2, 2.4); p.yaw = Math.atan2(p.x - th!.m.x, p.z - th!.m.z) + this.rng.range(-0.7, 0.7); if (this.rng.chance(0.5)) this.emit('squeak', p); } if (p.t < 0) { p.st = 0; p.t = this.rng.range(0.6, 3); p.yaw += this.rng.range(-1.5, 1.5); p.vx = this.rng.chance(0.55) ? 0.5 : 0; } const v = p.st ? 3.9 : p.vx, x = p.x + Math.sin(p.yaw) * v * dt, z = p.z + Math.cos(p.yaw) * v * dt; if (this.town.col.overlap(x, z, p.y + 0.02, p.y + 0.06, 0.03)) p.yaw += this.rng.range(0.8, 2.2) * (this.rng.chance(0.5) ? 1 : -1); else { p.x = clamp(x, -LIMIT, LIMIT); p.z = clamp(z, -LIMIT, LIMIT); p.y = this.town.col.terrain(p.x, p.z); } }
    }
  }
  private newTraffic(k: number): Traffic { const axis = (k % 2) as 0 | 1, line = this.rng.int(0, N), dir = (axis ? HDIR : VDIR)[line], s = this.rng.range(-EDGE + 8, EDGE - 8), o = -EDGE + line * PITCH + LANE; return { id: k, axis, line, dir, x: axis ? s : o, z: axis ? o : s, yaw: axis ? (dir * Math.PI) / 2 : dir > 0 ? 0 : Math.PI, v: 6, turn: this.rng.int(0, 2), color: this.rng.int(0, 7) }; }
  private stepTraffic(dt: number) {
    for (const t of this.traffic) {
      const s = t.axis ? t.x : t.z, fx = t.axis ? t.dir : 0, fz = t.axis ? 0 : t.dir; let want = 8.5;
      for (const o of this.traffic) if (o !== t) { const dx = o.x - t.x, dz = o.z - t.z, f = dx * fx + dz * fz, l = Math.abs(dx * fz - dz * fx); if (f > 0 && f < 9 && l < 2) want = Math.min(want, f > 6 ? 3 : 0); else if (f > 0 && f < 8 && l < 6 && o.axis !== t.axis && o.id < t.id) want = 1; }
      for (const c of this.cats) { if (c.m.y > 1.2) continue; const dx = c.m.x - t.x, dz = c.m.z - t.z, f = dx * fx + dz * fz, l = Math.abs(dx * fz - dz * fx); if (l < 1.25 && f > 0 && f < 9.5) { if (want > 2 && c.role === 'player' && this.rng.chance(dt * 4)) this.emit('honk', t); want = f < 5 ? 0 : 3; }
        if (l < 0.98 && Math.abs(f) < 2.15 && t.v > 1.6 && c.m.mode !== 'down' && !(c.m.crouch > 0.6 && l < 0.6) && (this.hitCd.get(c.id) ?? 0) < this.tick) { this.hitCd.set(c.id, this.tick + 60); this.hurt(c, t.v * 6.5, null); if (c.hp > 0) { c.m.mode = 'air'; c.m.air = 0; c.m.hold = 2; } c.m.vx = fx * t.v * 0.7; c.m.vz = fz * t.v * 0.7; c.m.vy = 2.6; c.m.y += 0.05; if (c.hp > 0) c.m.roll = 3; this.events.push({ k: 'hit', id: c.id, by: 0, x: c.m.x, y: c.m.y + 0.2, z: c.m.z, v: 30 }); } }
      const u = (s + EDGE) / PITCH, node = t.dir > 0 ? Math.ceil(u - 1e-6) : Math.floor(u + 1e-6), left = Math.abs(node * PITCH - EDGE + LANE - s) * 1; if (left < 7) want = Math.min(want, 4.2); t.v += clamp(want - t.v, -14 * dt, 3.2 * dt); if (t.v < 0) t.v = 0;
      const step = t.v * dt; t.x += fx * step; t.z += fz * step; const ns = t.axis ? t.x : t.z, gate = node * PITCH - EDGE + LANE;
      if ((s - gate) * (ns - gate) <= 0 && s !== gate && node >= 0 && node <= N) { const edge = t.dir > 0 ? node === N : node === 0; if (edge || t.turn-- <= 0) { const od = (t.axis ? VDIR : HDIR)[node]; const here = Math.round(((t.axis ? t.z : t.x) - LANE + EDGE) / PITCH), can = od > 0 ? here < N : here > 0; if (can || edge) { t.axis = t.axis ? 0 : 1; t.line = node; t.dir = od; t.turn = this.rng.int(0, 3); if (t.axis) t.z = gate; else t.x = gate; } } }
      const y = t.axis ? (t.dir * Math.PI) / 2 : t.dir > 0 ? 0 : Math.PI; t.yaw = wrapAngle(t.yaw + clamp(wrapAngle(y - t.yaw), -1, 1) * Math.min(1, dt * 5));
    }
  }
  private hitCd = new Map<number, number>();
}
export interface Cat { pending?: number }
void KERB; void SPEED;
