import * as THREE from 'three';
import { coatFromSeed } from '../cat/coats';
import { furGlobals } from '../cat/fur';
import { CatModel, eyeGlobals, type CatAssets } from '../cat/model';
import { CatRig, type CatPose } from '../cat/rig';
import type { CatView, Frame } from '../net/protocol';
import type { Town } from '../sim/town';
import { box, carGeo, merge, paint } from './geo';
import type { Quality } from './quality';
import { CAR_COLORS } from './townview';

interface Actor { model: CatModel; rig: CatRig; pose: CatPose; seen: number; skip: number; acc: number; bones: number; d: number; scars: string }
/** Owns one animated, furred model per nearby cat, chooses its LOD, and recycles it when the cat leaves. */
export class Cats {
  readonly group = new THREE.Group(); readonly actors = new Map<number, Actor>(); private frame = 0; private blob: THREE.InstancedMesh; onStep?: (id: number, p: THREE.Vector3, v: number) => void; lodBias = 1; private frustum = new THREE.Frustum(); private built = 0;
  constructor(private assets: CatAssets, private town: Town, private q: Quality) {
    this.blob = new THREE.InstancedMesh(new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), new THREE.ShaderMaterial({ transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -3, vertexShader: 'varying vec2 v; varying float k; void main(){ v=uv*2.-1.; k=instanceColor.r; gl_Position=projectionMatrix*viewMatrix*instanceMatrix*vec4(position,1.); }', fragmentShader: 'varying vec2 v; varying float k; void main(){ float r=length(v); gl_FragColor=vec4(0.,0.,0.,k*.5*pow(max(0.,1.-r),1.4)); }' }), 48);
    this.blob.setColorAt(0, new THREE.Color(1, 1, 1)); this.blob.frustumCulled = false; this.group.add(this.blob);
  }
  private make(c: CatView): Actor {
    const col = this.town.col, rig = new CatRig((x, z, y) => col.ground(x, z, y + 0.16, 0.01)); const model = new CatModel(this.assets, rig, coatFromSeed(c.seed), c.seed, c.scale, c.girth); this.group.add(model.group); const id = c.id; rig.onStep = (p, _l, v) => this.onStep?.(id, p, v);
    return { model, rig, pose: { x: 0, y: 0, z: 0, yaw: 0, vx: 0, vy: 0, vz: 0, mode: 'ground', nx: 0, nz: 1, crouch: 0, roll: 0, act: '', actT: 0, posture: 'stand', anger: 0, fear: 0, joy: 0, look: null, limp: [0, 0, 0, 0], charge: 0 }, seen: 0, skip: 0, acc: 0, bones: 0, d: 0, scars: '' };
  }
  update(f: Frame, dt: number, cam: THREE.PerspectiveCamera, night: number) {
    this.frame++; this.built = 0; furGlobals.uWet.value += (f.rain * 0.9 - furGlobals.uWet.value) * (1 - Math.exp(-dt * 0.12)); eyeGlobals.uNight.value = night; const byId = new Map(f.cats.map((c) => [c.id, c])), meId = f.me.cat, k = this.assets.q; void k; this.frustum.setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse));
    const list = f.cats.map((c) => ({ c, d: Math.hypot(c.x - cam.position.x, c.y - cam.position.y, c.z - cam.position.z) })).filter((e) => e.d < 58 || e.c.id === meId).sort((a, b) => (a.c.id === meId ? -1 : b.c.id === meId ? 1 : a.d - b.d)).slice(0, this.q.cats); let n = 0, close = 0; const top = [1, 2, 4][this.q.level], m4 = new THREE.Matrix4(), s = new THREE.Vector3(), q0 = new THREE.Quaternion();
    for (const { c, d } of list) {
      let a = this.actors.get(c.id); if (!a) { if (this.built++ > 0 && c.id !== meId) continue; this.actors.set(c.id, (a = this.make(c))); } a.seen = this.frame; a.d = d; const mine = c.id === meId;
      const vis = mine || d < 3 || this.frustum.intersectsSphere(new THREE.Sphere(new THREE.Vector3(c.x, c.y + 0.15, c.z), 0.8)); a.model.group.visible = vis; a.acc += dt; const every = !vis ? 6 : d < 12 ? 1 : d < 26 ? 2 : 3; if (++a.skip >= every) {
        const p = a.pose; p.x = c.x; p.y = c.y; p.z = c.z; p.yaw = c.yaw; p.vx = c.vx; p.vy = c.vy; p.vz = c.vz; p.mode = c.mode; p.nx = c.nx; p.nz = c.nz; p.crouch = c.crouch; p.roll = c.roll; p.act = c.act; p.actT = c.actT; p.posture = c.posture; p.anger = c.anger; p.fear = c.fear; p.joy = c.joy; p.charge = c.charge; for (let i = 0; i < 4; i++) p.limp[i] = c.wounds[i];
        const L = c.look ? byId.get(c.look) : null; p.look = L ? { x: L.x, y: L.y + 0.24, z: L.z } : null; a.rig.pupil = THREE.MathUtils.lerp(0.3, 0.86, Math.max(night * 0.9, c.anger * 0.6, c.fear, c.charge * 0.9, c.crouch * 0.4)); a.rig.update(p, a.acc, d < 14 ? 1 : 0); a.acc = 0; a.skip = 0; if (vis) a.model.sync();
      }
      if (!vis) continue; const b = this.lodBias * [0.7, 1, 1.4][this.q.level]; a.model.setLod(d < 2.6 * b && (mine || close++ < top - 1) ? 0 : d < 6 * b ? 1 : d < 14 * b ? 2 : 3);
      const sc = JSON.stringify(c.scars); if (sc !== a.scars) { a.scars = sc; (a.model.uniforms.uScars.value as THREE.Vector4[]).forEach((v, i) => { const t = c.scars[i]; v.set(t?.x ?? 0, t?.y ?? -9, t?.z ?? 0, t?.w ?? 0); }); }
      if (d < 30 && n < 48) { const h = this.town.col.ground(c.x, c.z, c.y + 0.1), up = c.y - h; if (c.mode !== 'climb' && up < 2.5) { const g = 1 + up * 0.7; q0.setFromAxisAngle(s.set(0, 1, 0), c.yaw); m4.compose(new THREE.Vector3(c.x, h + 0.012, c.z), q0, s.set(0.34 * g * c.scale, 1, 0.66 * g * c.scale)); this.blob.setMatrixAt(n, m4); this.blob.setColorAt(n, new THREE.Color().setScalar((1 - up / 2.5) * (c.mode === 'down' || c.posture !== 'stand' ? 1 : 0.85))); n++; } }
    }
    this.blob.count = n; this.blob.instanceMatrix.needsUpdate = true; this.blob.instanceColor!.needsUpdate = true;
    for (const [id, a] of this.actors) if (a.seen !== this.frame) { if (!byId.has(id) || this.frame - a.seen > 600) { a.model.dispose(); this.actors.delete(id); } else a.model.group.visible = false; }
  }
}

const sph = (c: number, r: number, sx: number, sy: number, sz: number, x: number, y: number, z: number, seg = 10) => paint(new THREE.SphereGeometry(r, seg, seg - 2).scale(sx, sy, sz).translate(x, y, z), c);
function mouseGeo() {
  const tail = new THREE.TubeGeometry(new THREE.CatmullRomCurve3([[0, 0.012, -0.035], [0.008, 0.006, -0.06], [-0.006, 0.004, -0.085], [0.006, 0.004, -0.11]].map((p) => new THREE.Vector3(...(p as [number, number, number])))), 10, 0.0016, 5);
  return merge([sph(0x6d5c4c, 0.024, 0.82, 0.86, 1.45, 0, 0.02, -0.008, 14), sph(0x77654f, 0.015, 0.8, 0.85, 1.35, 0, 0.022, 0.033, 12), sph(0xb98a80, 0.009, 1, 1, 0.3, 0.011, 0.036, 0.024), sph(0xb98a80, 0.009, 1, 1, 0.3, -0.011, 0.036, 0.024), sph(0x0a0a0a, 0.0028, 1, 1, 1, 0.009, 0.027, 0.041, 6), sph(0x0a0a0a, 0.0028, 1, 1, 1, -0.009, 0.027, 0.041, 6), sph(0xc99088, 0.003, 1, 1, 1, 0, 0.021, 0.054, 6), paint(tail, 0xa9827a), ...[[0.012, 0.02], [-0.012, 0.02], [0.013, -0.024], [-0.013, -0.024]].map(([x, z]) => sph(0xb98a80, 0.005, 0.8, 0.5, 1.6, x, 0.003, z, 6))]);
}
/** Feral pigeon: body and one wing, so the wings can beat. */
function pigeonGeo() {
  const body = new THREE.LatheGeometry([[0.001, -0.13], [0.018, -0.1], [0.045, -0.04], [0.056, 0.01], [0.05, 0.05], [0.032, 0.085], [0.022, 0.1], [0.001, 0.105]].map(([x, y]) => new THREE.Vector2(x, y)), 14).rotateX(Math.PI / 2).rotateX(-0.5).translate(0, 0.095, 0);
  const b = merge([paint(body, 0x7e8691), sph(0x4d6a63, 0.024, 0.95, 1.3, 1, 0, 0.158, 0.082), sph(0x59606b, 0.021, 0.92, 1, 1.1, 0, 0.187, 0.096), paint(new THREE.ConeGeometry(0.0055, 0.022, 6).rotateX(Math.PI / 2).translate(0, 0.183, 0.127), 0x2a2526), sph(0xc4502a, 0.0036, 1, 1, 1, 0.017, 0.191, 0.103, 6), sph(0xc4502a, 0.0036, 1, 1, 1, -0.017, 0.191, 0.103, 6), paint(box(0.05, 0.007, 0.1).rotateX(0.42).translate(0, 0.045, -0.13), 0x3c414b), ...[1, -1].map((s) => paint(box(0.005, 0.05, 0.005, s * 0.018, 0, 0.005), 0xa8493e)), ...[1, -1].map((s) => paint(box(0.018, 0.004, 0.034, s * 0.018, 0, 0.014), 0xa8493e))]);
  const sh = new THREE.Shape([[0, 0.05], [0.1, 0.055], [0.22, -0.01], [0.27, -0.09], [0.16, -0.075], [0, -0.07]].map(([x, y]) => new THREE.Vector2(x, y))); const w = merge([paint(new THREE.ShapeGeometry(sh).rotateX(Math.PI / 2), 0x8a929d), paint(new THREE.ShapeGeometry(new THREE.Shape([[0.01, -0.03], [0.16, -0.045], [0.15, -0.062], [0.01, -0.05]].map(([x, y]) => new THREE.Vector2(x, y)))).rotateX(Math.PI / 2).translate(0, 0.002, 0), 0x2b2e35)]); return { b, w };
}
function fishGeo() { const g = new THREE.SphereGeometry(0.05, 14, 10).scale(0.34, 0.62, 2.1), p = g.attributes.position, c = new Float32Array(p.count * 3); for (let i = 0; i < p.count; i++) { const y = p.getY(i) / 0.03; new THREE.Color(0x46606b).lerp(new THREE.Color(0xd5dcdc), THREE.MathUtils.smoothstep(-y, -0.5, 0.6)).toArray(c, i * 3); } g.setAttribute('color', new THREE.BufferAttribute(c, 3)); const t = paint(new THREE.CylinderGeometry(0.001, 0.042, 0.05, 4).rotateX(Math.PI / 2).scale(0.1, 1, 1).translate(0, 0, -0.115), 0x56707a); return merge([g, t, sph(0x101010, 0.006, 0.6, 1, 1, 0.014, 0.008, 0.07, 6), sph(0x101010, 0.006, 0.6, 1, 1, -0.014, 0.008, 0.07, 6)]).rotateZ(Math.PI / 2).translate(0, 0.018, 0); }
function scrapsGeo() { return merge([sph(0xc9a06a, 0.03, 1, 0.5, 1.2, 0, 0.013, 0), sph(0xb98246, 0.024, 1.2, 0.6, 1, 0.045, 0.012, 0.02), paint(new THREE.CylinderGeometry(0.006, 0.006, 0.09, 7).rotateZ(1.57).translate(-0.02, 0.03, 0.03), 0xe9e0cc), sph(0xe9e0cc, 0.01, 1, 1, 1, -0.065, 0.03, 0.03, 7), sph(0xe9e0cc, 0.01, 1, 1, 1, 0.025, 0.03, 0.03, 7), paint(box(0.14, 0.003, 0.12).rotateY(0.4), 0xd8d3c6)]); }

/** Mice, pigeons, food, and what cats are carrying in their mouths. */
export class Critters {
  readonly group = new THREE.Group(); private m: Record<'mouse' | 'body' | 'wing' | 'fish' | 'scraps', THREE.InstancedMesh>; private t = 0;
  constructor() { const mat = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.75, side: THREE.DoubleSide }), p = pigeonGeo(), mk = (g: THREE.BufferGeometry, n: number) => { const i = new THREE.InstancedMesh(g, mat, n); i.castShadow = i.receiveShadow = true; i.frustumCulled = false; this.group.add(i); return i; }; this.m = { mouse: mk(mouseGeo(), 48), body: mk(p.b, 64), wing: mk(p.w, 128), fish: mk(fishGeo(), 48), scraps: mk(scrapsGeo(), 48) }; }
  update(f: Frame, dt: number, cats: Cats, cam: THREE.Vector3) {
    this.t += dt; const n = { mouse: 0, body: 0, wing: 0, fish: 0, scraps: 0 }, M = new THREE.Matrix4(), W = new THREE.Matrix4(), e = new THREE.Euler(), q = new THREE.Quaternion(), v = new THREE.Vector3(), one = new THREE.Vector3(1, 1, 1); const put = (k: keyof typeof n, m: THREE.Matrix4) => { if (n[k] < this.m[k].instanceMatrix.count) this.m[k].setMatrixAt(n[k]++, m); };
    const bird = (m: THREE.Matrix4, fly: boolean, ph: number) => { put('body', m); const a = fly ? Math.sin(this.t * 34 + ph) * 0.95 + 0.25 : -1.28; for (const s of [1, -1]) { W.compose(v.set(s * 0.032, fly ? 0.128 : 0.137, 0.018), q.setFromEuler(e.set(fly ? 0 : -0.42, fly ? 0 : s * 1.28, s * (fly ? a : -0.32), 'YXZ')), new THREE.Vector3(s * (fly ? 1 : 0.62), 1, 1)); put('wing', W.premultiply(m)); } };
    for (const p of f.prey) { if (p.gone || Math.abs(p.x - cam.x) > 45 || Math.abs(p.z - cam.z) > 45) continue; const mv = Math.hypot(p.vx, p.vz), fly = p.kind === 'bird' && (p.y > 0.4 && (Math.abs(p.vy) > 0.05 || mv > 1)), bob = p.kind === 'mouse' ? Math.abs(Math.sin(this.t * 22 + p.id)) * 0.006 * Math.min(1, mv) : 0; M.compose(v.set(p.x, p.y + bob, p.z), q.setFromEuler(e.set(p.kind === 'bird' && !fly && mv < 0.05 && Math.sin(this.t * 0.9 + p.id) > 0.55 ? 0.35 + 0.3 * Math.sin(this.t * 9 + p.id) : 0, p.yaw, 0, 'YXZ')), one); if (p.kind === 'mouse') put('mouse', M); else bird(M, fly, p.id); }
    for (const l of f.loot) { M.compose(v.set(l.x, l.y, l.z), q.setFromEuler(e.set(0, l.id * 1.7, 0)), one); if (l.kind === 'mouse') put('mouse', M); else if (l.kind === 'bird') { M.multiply(W.makeRotationZ(1.5)); put('body', M); } else put(l.kind === 'fish' ? 'fish' : 'scraps', M); }
    for (const c of f.cats) if (c.carry) { const a = cats.actors.get(c.id); if (!a || !a.model.group.visible) continue; const g = a.model.group; g.updateMatrix(); const sk = a.rig.q[SKULL], sp = a.rig.p[SKULL]; M.compose(v.set(0, -0.026, 0.088).applyQuaternion(sk).add(sp), q.copy(sk).multiply(_yaw), one).premultiply(g.matrix); if (c.carry === 'mouse') put('mouse', M); else if (c.carry === 'bird') bird(M, false, 0); else put(c.carry, M); }
    for (const k of Object.keys(n) as (keyof typeof n)[]) { this.m[k].count = n[k]; this.m[k].instanceMatrix.needsUpdate = true; }
  }
}
import { B } from '../cat/anatomy';
const SKULL = B.skull, _yaw = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), Math.PI / 2);

export class Traffic {
  readonly group = new THREE.Group(); private cars: { g: THREE.Group; light: THREE.MeshBasicMaterial; paint: THREE.MeshStandardMaterial; beam: THREE.Mesh }[] = []; private kinds = [0, 1, 2].map((k) => carGeo(k, true)); private trim = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.6 }); private glass = new THREE.MeshStandardMaterial({ color: 0x2b3438, transparent: true, opacity: 0.6, roughness: 0.05, side: THREE.DoubleSide, depthWrite: false });
  private beamM = new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, polygonOffset: true, polygonOffsetFactor: -2, uniforms: { uI: { value: 0 } }, vertexShader: 'varying vec2 v; void main(){ v=uv; gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.); }', fragmentShader: 'varying vec2 v; uniform float uI; void main(){ float x=abs(v.x-.5)*2.; float a=smoothstep(0.,.08,v.y)*pow(1.-v.y,1.6)*exp(-pow(x/(.25+v.y*.5),2.)*2.); gl_FragColor=vec4(vec3(1.,.93,.75)*a*uI*.35,1.);\n#include <colorspace_fragment>\n}' });
  update(f: Frame, night: number) {
    this.beamM.uniforms.uI.value = night; while (this.cars.length < f.traffic.length) { const t = f.traffic[this.cars.length], k = this.kinds[t.id % 3], g = new THREE.Group(), p = new THREE.MeshStandardMaterial({ color: CAR_COLORS[t.color % 8], roughness: 0.3, metalness: 0.25 }), light = new THREE.MeshBasicMaterial({ vertexColors: true }); for (const [a, m] of [[k.body, p], [k.trim, this.trim], [k.glass, this.glass], [k.lights, light]] as const) { const o = new THREE.Mesh(a, m); o.castShadow = m !== this.glass; o.receiveShadow = true; g.add(o); } const beam = new THREE.Mesh(new THREE.PlaneGeometry(6, 11).rotateX(-Math.PI / 2).rotateY(Math.PI).translate(0, 0.04, 7.4), this.beamM); g.add(beam); this.group.add(g); this.cars.push({ g, light, paint: p, beam }); }
    f.traffic.forEach((t, i) => { const c = this.cars[i]; c.g.position.set(t.x, -0.1, t.z); c.g.rotation.y = t.yaw; c.light.color.setScalar(0.6 + night * 4); c.beam.visible = night > 0.05; });
  }
}
