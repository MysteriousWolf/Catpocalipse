import { Quaternion as Q, Vector3 as V } from 'three';
import { B, BONE_COUNT, bones, CAUDAL, JAW_REST_OPEN } from './anatomy';

/** What the animator needs to know about a cat. Filled from the simulation or a network snapshot. */
export interface CatPose {
  x: number; y: number; z: number; yaw: number;
  vx: number; vy: number; vz: number;
  mode: 'ground' | 'air' | 'climb' | 'down';
  /** Outward surface normal while climbing. */
  nx: number; nz: number;
  crouch: number;
  /** Roll away from upright in the air, radians: drives the righting reflex. */
  roll: number;
  act: Act; actT: number;
  posture: 'stand' | 'sit' | 'loaf' | 'sleep';
  /** 0..1 */
  anger: number; fear: number; joy: number;
  /** World point the cat is looking at, if any. */
  look?: { x: number; y: number; z: number } | null;
  /** 0..1 lameness per limb: LF RF LH RH. */
  limp: [number, number, number, number];
  charge: number;
}
export type Act = '' | 'swipeL' | 'swipeR' | 'bite' | 'hiss' | 'meow' | 'eat' | 'groom' | 'mark' | 'rub' | 'hit' | 'blink';
export type Ground = (x: number, z: number, y: number) => number;

const X = new V(1, 0, 0), Y = new V(0, 1, 0), Z = new V(0, 0, 1);
const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
const sat = (v: number) => clamp(v, 0, 1);
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const smooth = (t: number) => { t = sat(t); return t * t * (3 - 2 * t); };
const damp = (a: number, b: number, k: number, dt: number) => b + (a - b) * Math.exp(-k * dt);
const angle = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const bell = (t: number) => Math.sin(Math.PI * sat(t));

const HEADS = bones.map((b) => new V(...b.head)), TAILS = bones.map((b) => new V(...b.tail));
const OFF = bones.map((b, i) => (b.parent < 0 ? new V() : HEADS[i].clone().sub(HEADS[b.parent])));
const DIR = bones.map((_, i) => TAILS[i].clone().sub(HEADS[i]).normalize());
const LEN = bones.map((_, i) => TAILS[i].distanceTo(HEADS[i]));
const LUMBAR = [7, 6, 5, 4, 3, 2, 1].map((i) => B[`L${i}`]);
const THOR = Array.from({ length: 13 }, (_, i) => B[`T${13 - i}`]);
const CERV = Array.from({ length: 7 }, (_, i) => B[`C${7 - i}`]);
const TAIL = Array.from({ length: CAUDAL }, (_, i) => B[`Cd${i + 1}`]);
const LIMBS = [
  { side: 1, fore: true, root: B.scapulaL, up: B.humerusL, lo: B.radiusL, foot: B.carpusL, toe: B.manusL },
  { side: -1, fore: true, root: B.scapulaR, up: B.humerusR, lo: B.radiusR, foot: B.carpusR, toe: B.manusR },
  { side: 1, fore: false, root: B.sacrum, up: B.femurL, lo: B.tibiaL, foot: B.tarsusL, toe: B.pesL },
  { side: -1, fore: false, root: B.sacrum, up: B.femurR, lo: B.tibiaR, foot: B.tarsusR, toe: B.pesR },
];
const PELVIS_Z = HEADS[B.sacrum].z, PELVIS_Y = HEADS[B.sacrum].y, CHEST = B.T4, CHEST_Z = HEADS[CHEST].z, CHEST_Y = HEADS[CHEST].y;
const PASTERN = 0.010; // height of the metacarpo/metatarsophalangeal joint above the ground

interface Foot { pos: V; from: V; planted: boolean; swing: number; t: number; pitch: number; toe: number }

/** Second-order spring: critically damped unless zeta < 1. */
class Spring { x = 0; v = 0; step(t: number, f: number, z: number, dt: number, push = 0) { const w = f * 6.2832; this.v += ((t - this.x) * w * w - 2 * z * w * this.v + push) * dt; this.x += this.v * dt; return this.x; } }

const _a = new V(), _b = new V(), _c = new V(), _d = new V(), _e = new V(), _q = new Q(), _q2 = new Q(), _q3 = new Q();

/**
 * Whole-body procedural animator. Nothing is keyframed: gaits are footfall timings,
 * limbs are solved to world-locked paws, and the spine and tail follow.
 */
export class CatRig {
  /** Cat-space joint positions and orientations (rest orientation is identity for all bones). */
  readonly p = bones.map((_, i) => HEADS[i].clone());
  readonly q = bones.map(() => new Q());
  /** Bone matrices (16 floats each) followed by one vec4 of fur inertia per bone. */
  readonly out = new Float32Array(BONE_COUNT * 20);
  readonly pos = new V();
  readonly rot = new Q();
  scale = 1;
  /** 0 closed, 1 open. */ lidL = 1; lidR = 1;
  pupil = 0.3; raise = 0; gazeX = 0; gazeY = 0; claws = 0;
  onStep?: (p: V, limb: number, speed: number) => void;

  private local = bones.map(() => new Q());
  private feet: Foot[] = LIMBS.map((l) => ({ pos: new V(l.side * 0.034, 0, HEADS[l.toe].z), from: new V(), planted: true, swing: 1, t: 0, pitch: 0, toe: 0 }));
  private phase = Math.random();
  private off = [0.25, 0.75, 0, 0.5];
  private speed = 0; private yaw = 0; private yawRate = 0; private up = new V(0, 1, 0); private fwd = new V(0, 0, 1);
  private gallop = 0; private trot = 0; private air = 0; private land = new Spring(); private crouch = 0; private climb = 0; private down = 0;
  private sit = 0; private loaf = 0; private sleep = 0; private arch = 0; private narrow = 0; private charge = 0;
  private headYaw = new Spring(); private headPitch = new Spring(); private headLow = 0;
  private tailP = TAIL.map(() => new Spring()); private tailY = TAIL.map(() => new Spring());
  private blinkT = 1 + Math.random() * 4; private time = Math.random() * 100; private jaw = 0; private earFlat = 0; private earTurn = [0, 0];
  private fur = bones.map(() => ({ p: new V(), v: new V(), w: new V() }));
  private started = false; private lastVy = 0; private lastV = new V(); private accel = new V(); private airT = 0; private gaze = [0, 0, 0];
  private rollV = 0;

  constructor(private ground: Ground = () => 0) {}

  /** `detail` below 1 skips fur and tail physics for distant cats. */
  update(s: CatPose, dtIn: number, detail = 1) {
    const dt = clamp(dtIn, 1e-4, 0.05); this.time += dt;
    const inv = 1 / this.scale;
    // ---- body frame ----
    const vel = _a.set(s.vx, s.vy, s.vz).clone();
    if (!this.started) { this.yaw = s.yaw; this.pos.set(s.x, s.y, s.z); }
    if (this.pos.distanceTo(_b.set(s.x, s.y, s.z)) > 2) { this.started = false; }
    const dy = angle(s.yaw - this.yaw); this.yaw += dy; this.yawRate = damp(this.yawRate, clamp(dy / dt, -9, 9), 10, dt);
    this.pos.x = s.x; this.pos.z = s.z; this.pos.y = s.mode === 'ground' && this.started ? damp(this.pos.y, s.y, 22, dt) : s.y;
    this.climb = damp(this.climb, s.mode === 'climb' ? 1 : 0, 11, dt);
    this.down = damp(this.down, s.mode === 'down' ? 1 : 0, 6, dt);
    this.air = damp(this.air, s.mode === 'air' ? 1 : 0, s.mode === 'air' ? 14 : 20, dt);
    if (s.mode === 'air') { this.airT += dt; this.lastVy = s.vy; } else { if (this.airT > 0.12) this.land.v -= clamp(-this.lastVy, 0, 9) * 0.55; this.airT = 0; }
    const flatFwd = _b.set(Math.sin(this.yaw), 0, Math.cos(this.yaw)).clone();
    const n = _c.set(s.nx, 0, s.nz).clone();
    this.up.copy(Y).lerp(n, this.climb).normalize();
    this.fwd.copy(flatFwd).lerp(Y, this.climb);
    this.fwd.addScaledVector(this.up, -this.fwd.dot(this.up)).normalize();
    const left = _d.crossVectors(this.up, this.fwd).normalize().clone();
    const m = _mat(left, this.up, this.fwd); this.rot.copy(m);
    const toLocal = _q3.copy(this.rot).invert().clone();
    const lv = vel.clone().applyQuaternion(toLocal).multiplyScalar(inv);
    this.accel.lerp(_e.copy(vel).sub(this.lastV).divideScalar(dt).applyQuaternion(toLocal), 1 - Math.exp(-14 * dt)); this.lastV.copy(vel);
    const planar = Math.hypot(lv.x, lv.z); this.speed = damp(this.speed, planar, 16, dt);
    const v = this.speed, back = lv.z < -0.05 ? -1 : 1;

    // ---- postural state ----
    const still = v < 0.12 && s.mode === 'ground';
    this.crouch = damp(this.crouch, s.crouch, 9, dt); this.charge = damp(this.charge, s.charge, 14, dt);
    this.sit = damp(this.sit, still && s.posture === 'sit' ? 1 : 0, 4.5, dt);
    this.loaf = damp(this.loaf, still && (s.posture === 'loaf' || s.posture === 'sleep') ? 1 : 0, 3.5, dt);
    this.sleep = damp(this.sleep, still && s.posture === 'sleep' ? 1 : 0, 2, dt);
    this.arch = damp(this.arch, still ? Math.max(s.fear * 0.8, s.act === 'hiss' ? 0.75 : 0) : 0, 6, dt);
    this.raise = damp(this.raise, sat(Math.max(s.anger * 0.75, s.fear)), 4, dt);
    const landed = this.land.step(0, 3.6, 0.62, dt);
    const breathe = Math.sin(this.time * (1.9 + v * 0.8)) * 0.0011;

    // ---- gait selection ----
    const climbing = this.climb > 0.5;
    const wantGallop = !climbing && v > (this.gallop > 0.5 ? 2.7 : 3.1) ? 1 : 0, wantTrot = !climbing && v > (this.trot > 0.5 ? 0.95 : 1.15) ? 1 : 0;
    this.gallop = damp(this.gallop, wantGallop, 7, dt); this.trot = damp(this.trot, wantTrot, 7, dt);
    const g = this.gallop, tr = this.trot * (1 - g), stalk = this.crouch * (1 - this.trot);
    const freq = climbing ? 1.3 + v * 1.5 : mix(mix(0.85 + v * 0.8, 1.85 + v * 0.36, this.trot), 2.5 + v * 0.13, g);
    const duty = climbing ? 0.62 : mix(mix(clamp(0.72 - 0.09 * v, 0.6, 0.7) + stalk * 0.06, 0.47, this.trot), clamp(0.31 - 0.016 * v, 0.17, 0.3), g);
    // Footfall offsets for LF RF LH RH. Stalking increases diagonality (Bishop et al. 2008).
    const latWalk = 0.25 + stalk * 0.15;
    const tgt = climbing ? [0.5, 0, 0, 0.5] : g > 0.5 ? [0.47, 0.58, 0, 0.1] : this.trot > 0.5 ? [0.5, 0, 0, 0.5] : [latWalk, latWalk + 0.5, 0, 0.5];
    for (let i = 0; i < 4; i++) { let d = tgt[i] - this.off[i]; d -= Math.round(d); this.off[i] += d * (1 - Math.exp(-6 * dt)); }
    const moving = v > 0.1 && (s.mode === 'ground' || s.mode === 'climb');
    if (moving) this.phase = (this.phase + freq * dt * back + 1) % 1;

    // ---- trunk ----
    const gh = (z: number, x = 0) => {
      if (this.climb > 0.5) return 0;
      const wx = this.pos.x + (this.fwd.x * z + left.x * x) * this.scale, wz = this.pos.z + (this.fwd.z * z + left.z * x) * this.scale;
      const h = (this.ground(wx, wz, this.pos.y) - this.pos.y) * inv; return h < -0.24 || h > 0.2 ? 0 : h;
    };
    const grounded = s.mode === 'ground';
    const gf = grounded ? gh(0.11) : 0, gr = grounded ? gh(-0.14) : 0;
    const ledge = grounded && (gh(0, 0.075) === 0 && this.ground(this.pos.x + left.x * 0.085, this.pos.z + left.z * 0.085, this.pos.y) < this.pos.y - 0.12) && this.ground(this.pos.x - left.x * 0.085, this.pos.z - left.z * 0.085, this.pos.y) < this.pos.y - 0.12;
    this.narrow = damp(this.narrow, ledge || climbing ? 1 : 0, 8, dt);

    const ph = this.phase * Math.PI * 2;
    const low = this.crouch * 0.085 + this.charge * 0.05;
    let hipY = PELVIS_Y - low * 0.8 - this.charge * 0.035, chestY = CHEST_Y - low - v * 0.0012;
    const walk = moving ? (1 - this.trot) * sat(v / 0.5) : 0;
    hipY += walk * 0.0035 * Math.cos(ph * 2) + tr * 0.006 * Math.cos(ph * 2 + 0.6); chestY += walk * 0.0035 * Math.cos(ph * 2 + Math.PI * 0.5) + tr * 0.006 * Math.cos(ph * 2 + 0.6);
    // Galloping: fore and hind quarters rise in turn while the lumbar spine coils and extends (English 1980).
    hipY += g * (0.024 * Math.sin(ph - 0.9) - 0.022); chestY += g * (0.026 * Math.sin(ph + 2.2) - 0.02);
    const flexG = g * (0.2 + 0.5 * Math.cos(ph + 0.45)) * clamp(v / 6, 0.45, 1);
    let flex = flexG + this.charge * 0.35 - this.arch * -0.75 + this.loaf * 0.28 + this.sit * 0.5 + this.crouch * -0.05;
    // Limping dips the trunk away from the sore limb.
    const lameF = (s.limp[0] - s.limp[1]), lameH = (s.limp[2] - s.limp[3]);
    if (moving) { chestY += Math.sin(ph + (lameF > 0 ? 0 : Math.PI)) * 0.012 * Math.abs(lameF); hipY += Math.sin(ph + (lameH > 0 ? 1 : 4)) * 0.01 * Math.abs(lameH); }
    hipY = mix(hipY, 0.074, this.sit); chestY = mix(chestY, 0.214, this.sit);
    hipY = mix(hipY, 0.1, this.loaf); chestY = mix(chestY, 0.114, this.loaf);
    hipY += this.arch * 0.022; chestY += this.arch * 0.012;
    hipY += landed * 0.028 + breathe; chestY += landed * 0.05 + breathe;
    hipY = mix(hipY, 0.125, this.climb); chestY = mix(chestY, 0.115, this.climb);
    const airUp = this.air * smooth(s.vy / 2.5), airDn = this.air * smooth(-s.vy / 3);
    flex = mix(flex, -0.42 * airUp + 0.3 * (1 - airUp - airDn * 0.6), this.air);
    let pitch0 = this.air * clamp(-Math.atan2(s.vy, Math.max(1.4, planar)) * 0.62, -0.85, 0.7);
    if (s.act === 'bite' || s.act.startsWith('swipe')) { chestY += bell(s.actT) * 0.012; }
    if (s.act === 'swipeL' || s.act === 'swipeR') hipY -= bell(s.actT) * 0.012;
    if (s.act === 'hit') { chestY -= bell(s.actT) * 0.03; flex += bell(s.actT) * 0.3; }
    if (s.act === 'eat') chestY -= 0.045;
    hipY = clamp(hipY + (grounded ? gr : 0), 0.05, 0.4); chestY = clamp(chestY + (grounded ? gf : 0), 0.05, 0.42);

    const sag = (0.5 * (hipY - PELVIS_Y) + 0.5 * (chestY - CHEST_Y));
    void sag;
    const lat = (walk * 0.10 + tr * 0.05 + this.climb * 0.16 * sat(v * 2)) * Math.sin(ph + 0.4);
    const turn = clamp(this.yawRate * 0.085, -0.55, 0.55) * (1 - this.climb);
    const sway = (walk * 0.0045 + this.climb * 0.006) * Math.sin(ph + Math.PI / 2) * (1 - this.narrow * 0.7);
    const L = this.local; for (const q of L) q.identity();
    const curl = this.sleep * 0.75 + this.loaf * 0.05;
    for (const b of LUMBAR) e(L[b], (flex * 0.72) / 7, (turn * 0.6 + curl * 0.9 - lat) / 7, 0);
    for (let i = 0; i < 13; i++) { const cau = i < 4; e(L[THOR[i]], (cau ? flex * 0.28 / 4 : 0) - (this.sit * 0.55 + this.loaf * 0.0) / 13, (turn * 0.4 + curl * 0.7 + lat * 1.3) / 13, 0); }

    this.p[B.sacrum].set(sway, hipY, PELVIS_Z - this.sit * 0.006 + this.arch * 0.02);
    // Solve pelvic pitch so the withers reach their target height.
    let pitch = pitch0;
    const rootQ = this.q[B.sacrum];
    const hipRoll = (walk * 0.07 + tr * 0.03) * Math.sin(ph + 0.2);
    const hipYaw = (walk * 0.08 + tr * 0.03) * Math.sin(ph + Math.PI / 2) + lat * 0.4 - turn * 0.35 - curl * 0.75;
    for (let it = 0; it < (this.air > 0.5 || this.down > 0.5 ? 1 : 4); it++) {
      e(rootQ, pitch - (this.air > 0.5 ? flex * 0.5 : 0), hipYaw, hipRoll);
      this.fk(LUMBAR[0], CHEST);
      if (this.air > 0.5) break;
      pitch += clamp(Math.asin(clamp((this.p[CHEST].y - chestY) / 0.23, -0.95, 0.95)), -0.8, 0.8) * 0.95;
      if (this.sit > 0.3) pitch = clamp(pitch, -1.25, 0.4);
    }
    // Righting reflex: the front half untwists first, then the pelvis follows (zero net spin).
    const roll = s.mode === 'air' ? s.roll : 0; this.rollV = damp(this.rollV, roll, 16, dt);
    const side = this.down * 1.42;
    if (Math.abs(this.rollV) > 0.01 || side > 0.01) {
      const front = Math.sign(this.rollV) * smooth(Math.abs(this.rollV) / Math.PI) * Math.PI, rear = this.rollV + side;
      _q.setFromAxisAngle(Z, rear); rootQ.premultiply(_q);
      const tw = (front - this.rollV) * 0.9; for (const b of LUMBAR) L[b].multiply(_q2.setFromAxisAngle(Z, tw / 7));
      const mid = 0.15; this.p[B.sacrum].y = mix(this.p[B.sacrum].y, mix(mid + (this.p[B.sacrum].y - mid) * Math.cos(rear), 0.05, this.down), 1);
      this.p[B.sacrum].x += Math.sin(this.rollV) * (mid - hipY) * -1;
    }

    // ---- neck and head ----
    this.fk(LUMBAR[0], THOR[12]);
    const chestQ = this.q[B.T1];
    let ty = 0, tp = 0;
    if (s.look) {
      _a.set(s.look.x, s.look.y, s.look.z).sub(this.pos).multiplyScalar(inv).applyQuaternion(toLocal).sub(_b.set(0, 0.25, 0.2));
      ty = Math.atan2(_a.x, _a.z); tp = -Math.atan2(_a.y, Math.hypot(_a.x, _a.z));
      if (Math.abs(ty) > 2.2) ty = 0;
    } else if (still) { // idle saccades of attention
      if ((this.gaze[2] -= dt) < 0) { this.gaze = [(Math.random() - 0.5) * 1.5, (Math.random() - 0.6) * 0.4, 1 + Math.random() * 3.5]; }
      ty = this.gaze[0] * (1 - this.sleep); tp = this.gaze[1] * (1 - this.sleep);
    } else ty = turn * 1.1;
    ty = this.headYaw.step(clamp(ty, -1.25, 1.25), 2.4, 0.9, dt); tp = this.headPitch.step(clamp(tp, -0.9, 0.8), 2.4, 0.9, dt);
    const lowT = this.crouch * 0.75 * (v > 0.05 ? 1 : 0.6) + g * 0.5 + tr * 0.18 + (s.act === 'eat' ? 1.75 : 0) + this.sleep * 1.15 + this.loaf * 0.05 + this.climb * 0.25 - s.joy * 0.12 - (still && s.anger < 0.2 ? 0.12 : 0) + this.air * 0.35 + (s.act === 'groom' ? 0.75 : 0) + s.anger * 0.3;
    this.headLow = damp(this.headLow, lowT, 7, dt);
    let neck = this.headLow * 0.62 + (this.sit > 0.01 ? this.sit * 0.12 : 0), lunge = 0, nod = 0, tilt = 0;
    if (s.act === 'bite') { lunge = bell(s.actT * 1.2); neck += lunge * 0.5; nod = lunge * 0.25; }
    if (s.act === 'eat') nod = Math.sin(this.time * 8) * 0.05;
    if (s.act === 'groom') { nod = 0.45 + Math.sin(this.time * 6.5) * 0.16; }
    if (s.act === 'rub') { tilt = Math.sin(s.actT * 6.28 * 1.5) * 0.55; ty += Math.sin(s.actT * 6.28 * 1.5) * 0.5; }
    if (s.act === 'meow') neck -= bell(s.actT) * 0.18;
    // Keep world-level: cancel trunk pitch in the neck, as cats stabilise the head.
    const chestPitch = Math.asin(clamp(-_a.set(0, 0, 1).applyQuaternion(chestQ).y, -1, 1));
    const cancel = clamp(-chestPitch, -1.1, 1.1) * (1 - this.down) * (this.air > 0.5 ? 0.6 : 0.85);
    for (let i = 0; i < 7; i++) e(L[CERV[i]], (neck + cancel * 0.72) / 7 * (i < 3 ? 1.25 : 0.8), ty * 0.62 / 7 + curl * 0.12, tilt * 0.3 / 7);
    this.fk(CERV[0], CERV[6]);
    const sk = this.q[B.skull];
    e(_q, tp * 0.85 + nod + this.headLow * 0.10 + (s.act === 'eat' ? 0.85 : 0) + g * 0.05, ty + (curl > 0.01 ? 1.4 * curl : 0) + turn * 0.4, tilt + this.sleep * 0.3);
    if (this.down > 0.01 || Math.abs(this.rollV) > 0.05) { _q2.copy(this.q[B.C1]); _q.slerp(_q2, Math.max(this.down, this.air > 0.5 ? Math.max(0, Math.abs(this.rollV) - 2.2) : 0)); }
    if (this.climb > 0.01) _q.slerp(_q2.copy(this.q[B.C1]).multiply(_q), this.climb * 0.3);
    sk.copy(_q); this.place(B.skull);

    // jaw, ears, eyes
    const open = s.act === 'hiss' ? 0.62 * smooth(s.actT * 6) * smooth((1 - s.actT) * 5) : s.act === 'meow' ? 0.42 * bell(s.actT) : s.act === 'bite' ? 0.6 * bell(s.actT * 1.25) : s.act === 'eat' ? 0.09 + 0.09 * Math.sin(this.time * 14) : s.act === 'groom' ? 0.1 : v > 6 ? 0.04 : 0;
    this.jaw = damp(this.jaw, open, 26, dt); e(L[B.mandible], this.jaw - JAW_REST_OPEN, 0, 0); this.fk(B.mandible, B.mandible);
    this.earFlat = damp(this.earFlat, sat(Math.max(s.anger, s.fear * 0.8, s.act === 'hiss' ? 1 : 0, g * 0.45, s.act === 'hit' ? 1 : 0)), 9, dt);
    for (let k = 0; k < 2; k++) {
      const sg = k ? -1 : 1; if (Math.random() < dt * 0.35) this.earTurn[k] = (Math.random() - 0.35) * 0.7;
      e(L[k ? B.earR : B.earL], -this.earFlat * 0.75 - this.sleep * 0.05, sg * (this.earFlat * 1.0 + this.earTurn[k] * 0.55 * (1 - this.earFlat)), -sg * (this.earFlat * 0.62)); this.fk(k ? B.earR : B.earL, k ? B.earR : B.earL);
    }
    if ((this.blinkT -= dt) < -0.16) this.blinkT = 2.5 + Math.random() * 6;
    const lid0 = this.blinkT < 0 ? Math.abs(this.blinkT / 0.08 + 1) : 1;
    const slow = s.act === 'blink' ? 1 - 0.95 * smooth(bell(s.actT) * 1.5) : 1;
    const lids = Math.min(lid0, slow) * mix(mix(1, 0.72, Math.max(s.joy * 0.6, s.anger * 0.5, this.loaf * 0.6)), 0, Math.max(this.sleep, this.down * 0.9)) * (s.act === 'hiss' || s.act === 'hit' ? 0.7 : 1);
    this.lidL = damp(this.lidL, lids, 45, dt); this.lidR = damp(this.lidR, lids, 45, dt);
    this.gazeX = damp(this.gazeX, clamp((this.headYaw.v) * 0.05, -0.3, 0.3), 12, dt); this.gazeY = damp(this.gazeY, clamp(-this.headPitch.v * 0.05, -0.2, 0.2), 12, dt);

    // ---- limbs ----
    const T = 1 / Math.max(0.2, freq);
    for (let i = 0; i < 4; i++) {
      const l = LIMBS[i], f = this.feet[i];
      const homeX = l.side * mix(mix(0.034, 0.03, this.trot), 0.006, this.narrow * (this.climb > 0.5 ? 0 : 1)) * (this.climb > 0.5 ? 1.5 : 1) + (l.fore ? turn * 0.03 : -turn * 0.03);
      let homeZ = HEADS[l.toe].z - 0.004; if (!l.fore) homeZ += this.sit * 0.108 + this.loaf * 0.085 + this.arch * 0.035 + this.charge * 0.02; else homeZ += -this.arch * 0.02 + this.loaf * -0.022 + this.sit * -0.03 + this.crouch * 0.012;
      if (this.climb > 0.5) homeZ += l.fore ? 0.035 : 0.0;
      const home = _a.set(homeX, 0, homeZ).clone();
      const cyc = (this.phase + 1 - this.off[i]) % 1;
      const useGround = s.mode === 'ground' || s.mode === 'climb';
      const toWorld = (p: V) => p.multiplyScalar(this.scale).applyQuaternion(this.rot).add(this.pos);
      const project = (p: V) => { if (this.climb > 0.5) { p.addScaledVector(this.up, -_e.copy(p).sub(this.pos).dot(this.up)); return p; } const h = this.ground(p.x, p.z, this.pos.y + 0.05); p.y = h < this.pos.y - 0.3 || h > this.pos.y + 0.32 ? this.pos.y : h; return p; };
      let lift = 0; f.pitch = 0; f.toe = 0;
      if (!this.started) { f.pos.copy(project(toWorld(home.clone()))); f.planted = true; f.from.copy(f.pos); f.swing = 1; }
      if (useGround && moving) {
        const st = cyc < duty, sT = st ? cyc / duty : (cyc - duty) / (1 - duty);
        const reach = lv.clone().setY(0).multiplyScalar(duty * T * 0.5);
        const rmax = l.fore ? 0.17 : 0.18; if (reach.length() > rmax) reach.setLength(rmax);
        if (st) {
          if (!f.planted) { f.planted = true; this.onStep?.(f.pos, i, v); }
          // Paws lock to the ground; past the limb's reach they are dragged, never stretched.
          const h0 = project(toWorld(home.clone().add(reach.clone().multiplyScalar(1 - 2 * sT))));
          const far = f.pos.distanceTo(h0); if (far > 0.045 * this.scale) f.pos.lerp(h0, 1 - (0.045 * this.scale) / far);
          if (this.climb < 0.5) f.pos.y = damp(f.pos.y, project(f.pos.clone()).y, 30, dt);
          f.pitch = l.fore ? mix(-0.12, 0.85 + v * 0.03, smooth((sT - 0.45) / 0.55)) : mix(-0.15, 0.75 + v * 0.03, smooth((sT - 0.4) / 0.6)); f.toe = Math.max(0, f.pitch) * 0.95;
          f.pitch *= clamp(v / 0.5, 0.2, 1);
        } else {
          if (f.planted) { f.planted = false; f.from.copy(f.pos); }
          const land = project(toWorld(home.clone().add(reach))); land.addScaledVector(vel, (1 - sT) * (1 - duty) * T * 0);
          const from = f.from.clone(); const k = smooth(sT * 1.04);
          // The liftoff point recedes in the body frame as the trunk moves on.
          f.pos.lerpVectors(from.lerp(land, 0), land, k);
          lift = Math.sin(Math.PI * Math.pow(sT, 0.8)) * (l.fore ? mix(mix(0.022, 0.034, this.trot), 0.055, g) : mix(mix(0.017, 0.026, this.trot), 0.04, g)) * (1 + stalk * 0.35);
          const lame = s.limp[i]; lift *= 1 + lame * 0.5;
          f.pitch = l.fore ? mix(0.85, -0.2, smooth(sT * 1.15)) + bell(sT) * (0.75 + g * 0.5) : mix(0.75, -0.2, smooth(sT * 1.1)) + bell(sT) * 0.35; f.toe = bell(sT) * 0.9;
        }
      } else if (useGround) {
        // Standing: step only when a paw has drifted too far from under the body.
        const h0 = project(toWorld(home.clone())); const far = f.pos.distanceTo(h0) * inv;
        if (f.swing < 1) {
          f.swing = Math.min(1, f.swing + dt / 0.2); f.pos.lerpVectors(f.from, h0, smooth(f.swing)); lift = bell(f.swing) * 0.018; f.pitch = bell(f.swing) * 0.6; f.toe = f.pitch;
        } else if (far > (this.sit + this.loaf > 0.05 ? 0.012 : 0.034) && !this.feet.some((o, j) => j !== i && o.swing < 0.6)) { f.swing = 0; f.from.copy(f.pos); }
        f.planted = true;
      } else {
        // Airborne: hindlimbs trail on the way up then gather; forelimbs reach for the landing.
        const t = l.fore
          ? _a.set(l.side * 0.034, mix(0.075, 0.0, airDn) + airUp * 0.03, 0.125 + airUp * 0.035 + airDn * 0.045)
          : _a.set(l.side * 0.036, mix(0.075, 0.025, airDn) - airUp * 0.06, -0.125 - airUp * 0.1 + (1 - airUp) * 0.075 - airDn * 0.03);
        _b.copy(this.p[l.fore ? CHEST : B.sacrum]); const rel = t.sub(_c.set(0, l.fore ? CHEST_Y : PELVIS_Y, l.fore ? CHEST_Z : PELVIS_Z));
        rel.applyQuaternion(_q.copy(this.q[l.fore ? CHEST : B.sacrum]).slerp(_q2.identity(), Math.abs(this.rollV) > 0.3 ? 0 : 0.55)).add(_b);
        const w = toWorld(rel.clone()); if (this.down > 0.3) f.pos.copy(w); else f.pos.lerp(w, 1 - Math.exp(-26 * dt)); f.pos.addScaledVector(vel, dt * (this.down > 0.3 ? 0 : Math.exp(-26 * dt)));
        f.planted = false; f.swing = 1; f.pitch = l.fore ? mix(0.9, -0.1, airDn) : mix(1.0, 0.1, airDn); f.toe = 0.4 * (1 - airDn);
        if (this.down > 0.3) f.pitch = 0.7;
      }
      const loc = f.pos.clone().sub(this.pos).applyQuaternion(toLocal).multiplyScalar(inv); loc.y += lift;
      // Paw overrides
      const sw = (s.act === 'swipeL' && i === 0) || (s.act === 'swipeR' && i === 1);
      if (sw) {
        const a = s.actT, w = smooth(a * 7) * smooth((1 - a) * 5), arc = smooth((a - 0.18) / 0.3);
        _a.set(l.side * mix(0.12, -0.05, arc), mix(0.22, 0.13, arc), mix(0.2, 0.31, bell(arc * 0.75 + 0.1))); loc.lerp(_a, w); f.pitch = mix(f.pitch, mix(1.2, -0.5, arc), w); f.toe = mix(f.toe, -0.4, w);
      }
      if (s.act === 'groom' && i === 0) { const w = smooth(s.actT * 5) * smooth((1 - s.actT) * 5); _a.set(0.012, 0.17 + Math.sin(this.time * 6.5) * 0.012, 0.195).applyQuaternion(_q2.identity()); loc.lerp(_a, w); f.pitch = mix(f.pitch, 1.5, w); }
      if (s.act === 'mark' && l.fore) { const w = smooth(s.actT * 6) * smooth((1 - s.actT) * 6), c = Math.sin(this.time * 13 + (i ? Math.PI : 0)); loc.lerp(_a.set(l.side * 0.035, 0.02, 0.17 + c * 0.05), w * 0.8); }
      if (!l.fore && this.sit > 0.01) f.pitch = mix(f.pitch, -0.95, this.sit); // plantigrade when seated
      if (!l.fore && this.loaf > 0.01) f.pitch = mix(f.pitch, -0.8, this.loaf);
      if (l.fore && this.loaf > 0.01) { f.pitch = mix(f.pitch, -1.05, this.loaf); }
      this.limb(i, loc, f.pitch, f.toe, v, g, cyc, duty, moving);
    }
    this.claws = damp(this.claws, s.mode === 'climb' || s.act.startsWith('swipe') || s.act === 'mark' ? 1 : 0, 18, dt);

    // ---- tail ----
    this.tail(s, dt, v, g, turn, detail);
    if (detail > 0) this.dynamics(dt, toLocal);
    this.write();
    this.started = true;
  }

  private place(i: number) { const p = bones[i].parent; this.p[i].copy(OFF[i]).applyQuaternion(this.q[p]).add(this.p[p]); }
  /** Forward kinematics for a contiguous run of bones. */
  private fk(a: number, b: number) { for (let i = a; i <= b; i++) { const p = bones[i].parent; this.place(i); this.q[i].copy(this.q[p]).multiply(this.local[i]); } }
  /** Point a bone's rest axis along `dir`, twisting as little as possible from `ref`. */
  private aim(i: number, dir: V, ref: Q) { _d.copy(DIR[i]).applyQuaternion(ref); this.q[i].setFromUnitVectors(_d, dir).multiply(ref); }

  private limb(i: number, foot: V, pitch: number, toe: number, v: number, g: number, cyc: number, duty: number, moving: boolean) {
    const l = LIMBS[i];
    // The paw stays level with the ground; the pastern rolls over it.
    const yaw = Math.atan2(_a.set(0, 0, 1).applyQuaternion(this.q[l.fore ? CHEST : B.sacrum]).x, _a.z) * 0.6;
    e(_q3, 0, yaw, 0);
    if (this.down > 0.3) _q3.copy(this.q[l.root]);
    const mtp = _e.copy(foot); mtp.y += PASTERN + Math.max(0, toe) * 0.006; mtp.z -= 0.0;
    const hock = new V().copy(OFF[l.toe]).negate().applyQuaternion(_q.setFromAxisAngle(X, pitch)).applyQuaternion(_q3).add(mtp);
    if (l.fore) {
      // Scapula: rotates on the thorax and slides fore-aft and up-down with each step (English 1978).
      const st = moving ? (cyc < duty ? 1 - 2 * (cyc / duty) : -1 + 2 * ((cyc - duty) / (1 - duty))) * clamp(v / 0.5, 0, 1) : 0;
      const rel = clamp((hock.z - HEADS[l.foot].z) * 1.5, -0.4, 0.45);
      const swing = mix(st * (0.2 + g * 0.16), rel, 0.45);
      const load = moving && cyc < duty ? bell(cyc / duty) : 0;
      e(this.local[l.root], -swing, 0, 0); this.q[l.root].copy(this.q[CHEST]).multiply(this.local[l.root]);
      _a.copy(OFF[l.root]); _a.z += swing * 0.045; _a.y += load * 0.006 + this.crouch * 0.013 + this.loaf * 0.012; _a.x *= 1 - this.crouch * 0.12;
      this.p[l.root].copy(_a).applyQuaternion(this.q[CHEST]).add(this.p[CHEST]);
    }
    this.place(l.up);
    const A = this.p[l.up], a = LEN[l.up], b = LEN[l.lo];
    const D = new V().subVectors(hock, A); let d = D.length(); const max = (a + b) * 0.985, min = 0.05;
    if (d > max) { hock.copy(A).addScaledVector(D, max / d); D.setLength(max); d = max; } else if (d < min) { D.setLength(min); d = min; }
    const cosA = clamp((a * a + d * d - b * b) / (2 * a * d), -1, 1), h = Math.sqrt(1 - cosA * cosA) * a;
    // Elbows point caudally, stifles cranially, both slightly out.
    _a.set(l.side * (l.fore ? 0.16 + this.loaf * 0.3 : 0.26 + this.sit * 0.5 + this.loaf * 0.4), 0, l.fore ? -1 : 1).applyQuaternion(this.q[l.fore ? CHEST : B.sacrum]);
    if (!l.fore && this.sit > 0.2) _a.y += this.sit * 0.8;
    const dir = _b.copy(D).divideScalar(d).clone(); _a.addScaledVector(dir, -_a.dot(dir)).normalize();
    const knee = new V().copy(A).addScaledVector(dir, cosA * a).addScaledVector(_a, h);
    this.aim(l.up, _a.subVectors(knee, A).normalize().clone(), this.q[l.root]);
    this.p[l.lo].copy(knee);
    this.aim(l.lo, _a.subVectors(hock, knee).normalize().clone(), this.q[l.up]);
    this.p[l.foot].copy(hock);
    const m2 = new V().copy(OFF[l.toe]).applyQuaternion(_q.setFromAxisAngle(X, pitch)).applyQuaternion(_q3).add(hock);
    this.q[l.foot].setFromAxisAngle(X, pitch).premultiply(_q3);
    this.p[l.toe].copy(m2); this.q[l.toe].setFromAxisAngle(X, toe * 0.25 + (toe < 0 ? toe : 0) + (this.sit + this.loaf > 0.5 ? 0 : 0)).premultiply(_q3);
  }

  private tail(s: CatPose, dt: number, v: number, g: number, turn: number, detail: number) {
    const t = this.time;
    // Base elevation (positive lifts), then curl per segment. Tail-up is the friendly greeting.
    const hold = sat(s.joy) * (1 - g) * (1 - this.crouch);
    let base = mix(-0.55, 0.05, sat(v / 2)), curl = mix(0.055, 0.02, sat(v / 2)), amp = 0.05, rate = 1.3;
    base = mix(base, 1.32, hold); curl = mix(curl, 0.035, hold);
    base = mix(base, -0.15, this.crouch); curl = mix(curl, 0.0, this.crouch);
    base = mix(base, 0.3, g); base = mix(base, 0.15, this.air);
    const fear = Math.max(this.arch, 0); base = mix(base, 1.0, fear); curl = mix(curl, -0.03, fear);
    base = mix(base, -0.15, this.sit); base = mix(base, -0.05, this.loaf); curl = mix(curl, 0, Math.max(this.sit, this.loaf));
    base = mix(base, -0.35, this.climb); base = mix(base, 0.0, this.down);
    if (s.anger > 0.3) { amp = 0.3 * s.anger; rate = 7; }
    const wrap = Math.max(this.sit * 0.17, this.loaf * 0.16);
    // Counter-swing when turning or balancing on something narrow (Walker et al. 1998).
    const bal = -turn * 1.3 + this.narrow * (1 - this.climb) * Math.sin(t * 1.9) * 0.35 - this.accel.x * 0.02;
    const pelvisPitch = Math.asin(clamp(_a.set(0, 0, 1).applyQuaternion(this.q[B.sacrum]).y, -1, 1));
    const level = (this.sit > 0.05 ? -pelvisPitch * 0.9 : -pelvisPitch * 0.6) * (1 - this.down) * (1 - this.climb);
    for (let i = 0; i < CAUDAL; i++) {
      const b = TAIL[i], u = i / CAUDAL;
      const w = i < 4 ? 0.25 : 0;
      let tp = (base - level) * w + (i >= 4 ? curl : 0), ty = bal * (i < 7 ? 0.1 : 0.03) + Math.sin(t * rate - i * 0.33) * amp * (0.35 + u) * 0.3 + (i > 1 ? wrap : 0);
      if (v > 0.2) ty += Math.sin(this.phase * 6.283 - i * 0.28) * 0.022 * (1 - g);
      if (g > 0.1) tp += Math.sin(this.phase * 6.283 - i * 0.22 + 1.2) * 0.035 * g;
      const f = mix(4.2, 1.9, u), push = detail > 0 ? 1 : 0;
      const P = this.tailP[i].step(clamp(tp, -0.6, 0.6), f, 0.55, dt, push * clamp(this.accel.y, -30, 30) * -0.22 * u);
      const W = this.tailY[i].step(clamp(ty, -0.5, 0.5), f, 0.5, dt, push * (-this.yawRate * 1.2 + clamp(this.accel.x, -20, 20) * 0.12) * u);
      e(this.local[b], clamp(P, -0.7, 0.7), clamp(W, -0.6, 0.6), 0);
    }
    this.fk(TAIL[0], TAIL[CAUDAL - 1]);
    if (this.climb < 0.5 && this.air < 0.5) for (let i = 0; i < CAUDAL; i++) { const tip = i === CAUDAL - 1 ? null : this.p[TAIL[i + 1]]; if (tip && tip.y < 0.014) { const lift = 0.014 - tip.y; for (let j = i + 1; j < CAUDAL; j++) this.p[TAIL[j]].y += lift; } }
  }

  /** Hair inertia: each bone carries a damped virtual hair-tip mass that lags its motion. */
  private dynamics(dt: number, toLocal: Q) {
    for (let i = 0; i < BONE_COUNT; i++) {
      const f = this.fur[i]; _a.copy(TAILS[i]).sub(HEADS[i]).multiplyScalar(0.5).applyQuaternion(this.q[i]).add(this.p[i]).multiplyScalar(this.scale).applyQuaternion(this.rot).add(this.pos);
      if (!this.started) { f.w.copy(_a); f.p.set(0, 0, 0); f.v.set(0, 0, 0); }
      _b.copy(_a).sub(f.w); f.w.copy(_a);
      if (_b.lengthSq() > 0.25) _b.set(0, 0, 0);
      f.p.addScaledVector(_b, -9);                                       // root moved, tip stayed
      f.v.addScaledVector(f.p, -420 * dt).multiplyScalar(Math.exp(-17 * dt));
      f.p.addScaledVector(f.v, dt); f.p.clampLength(0, 0.85);
      _b.copy(f.p).applyQuaternion(toLocal); const o = BONE_COUNT * 16 + i * 4; this.out[o] = _b.x; this.out[o + 1] = _b.y; this.out[o + 2] = _b.z;
    }
  }

  private write() {
    const o = this.out;
    for (let i = 0; i < BONE_COUNT; i++) {
      const { x, y, z, w } = this.q[i], p = this.p[i], r = HEADS[i], k = i * 16;
      const xx = x * x, yy = y * y, zz = z * z, xy = x * y, xz = x * z, yz = y * z, wx = w * x, wy = w * y, wz = w * z;
      const m00 = 1 - 2 * (yy + zz), m01 = 2 * (xy - wz), m02 = 2 * (xz + wy), m10 = 2 * (xy + wz), m11 = 1 - 2 * (xx + zz), m12 = 2 * (yz - wx), m20 = 2 * (xz - wy), m21 = 2 * (yz + wx), m22 = 1 - 2 * (xx + yy);
      o[k] = m00; o[k + 1] = m10; o[k + 2] = m20; o[k + 3] = 0; o[k + 4] = m01; o[k + 5] = m11; o[k + 6] = m21; o[k + 7] = 0; o[k + 8] = m02; o[k + 9] = m12; o[k + 10] = m22; o[k + 11] = 0;
      o[k + 12] = p.x - (m00 * r.x + m01 * r.y + m02 * r.z); o[k + 13] = p.y - (m10 * r.x + m11 * r.y + m12 * r.z); o[k + 14] = p.z - (m20 * r.x + m21 * r.y + m22 * r.z); o[k + 15] = 1;
    }
  }
}

function e(q: Q, x: number, y: number, z: number): Q {
  const c1 = Math.cos(x / 2), c2 = Math.cos(y / 2), c3 = Math.cos(z / 2), s1 = Math.sin(x / 2), s2 = Math.sin(y / 2), s3 = Math.sin(z / 2);
  return q.set(s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 - s1 * s2 * c3, c1 * c2 * c3 + s1 * s2 * s3); // YXZ
}
function _mat(x: V, y: V, z: V): Q {
  const t = x.x + y.y + z.z, q = new Q(); let s: number;
  if (t > 0) { s = 0.5 / Math.sqrt(t + 1); q.set((y.z - z.y) * s, (z.x - x.z) * s, (x.y - y.x) * s, 0.25 / s); }
  else if (x.x > y.y && x.x > z.z) { s = 2 * Math.sqrt(1 + x.x - y.y - z.z); q.set(0.25 * s, (y.x + x.y) / s, (z.x + x.z) / s, (y.z - z.y) / s); }
  else if (y.y > z.z) { s = 2 * Math.sqrt(1 + y.y - x.x - z.z); q.set((y.x + x.y) / s, 0.25 * s, (z.y + y.z) / s, (z.x - x.z) / s); }
  else { s = 2 * Math.sqrt(1 + z.z - x.x - y.y); q.set((z.x + x.z) / s, (z.y + y.z) / s, 0.25 * s, (x.y - y.x) / s); }
  return q.normalize();
}
