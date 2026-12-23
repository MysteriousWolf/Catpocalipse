import * as THREE from 'three';
import { B, BONE_COUNT, eyeAxis, eyeCentre, EYE_R, bones, headMM } from './anatomy';
import type { Coat } from './coats';
import { furGlobals, furMaterial, furUniforms, MUSCLE_GLSL, strandTexture, type FurUniforms } from './fur';
import type { CatRig } from './rig';

type Arrays = Record<string, Float32Array | Uint8Array | Int8Array | Uint16Array | Uint32Array>;
async function loadBin(url: string): Promise<Arrays> {
  const r = await fetch(url); if (!r.ok) throw new Error(`${url}: ${r.status}`);
  const buf = await r.arrayBuffer(), n = new DataView(buf).getUint32(0, true);
  const head = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n))) as Record<string, { type: string; off: number; len: number }>;
  const T = { Float32Array, Uint8Array, Int8Array, Uint16Array, Uint32Array } as Record<string, new (b: ArrayBuffer, o: number, l: number) => Arrays[string]>;
  return Object.fromEntries(Object.entries(head).map(([k, h]) => [k, new T[h.type](buf, 4 + n + h.off, h.len)]));
}

export interface FurQuality { shells: [number, number, number, number]; strands: number; a2c: boolean }
export interface CatAssets { shell: THREE.InstancedBufferGeometry[]; plain: THREE.BufferGeometry[]; strands: THREE.InstancedBufferGeometry; hard: THREE.BufferGeometry; q: FurQuality; base: string; skeleton?: THREE.BufferGeometry }

function skinned(a: Arrays, l: number): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry(), k = `lod${l}.`;
  g.setAttribute('position', new THREE.BufferAttribute(a[k + 'pos'], 3));
  g.setAttribute('normal', new THREE.BufferAttribute(a[k + 'nrm'], 4, true));
  g.setAttribute('aFlow', new THREE.BufferAttribute(a[k + 'flow'], 4, true));
  g.setAttribute('aFur', new THREE.BufferAttribute(a[k + 'fur'], 4, true));
  g.setAttribute('skinIndex', new THREE.BufferAttribute(a[k + 'si'], 4));
  g.setAttribute('skinWeight', new THREE.BufferAttribute(a[k + 'sw'], 4, true));
  const mu = a[k + 'mu'], M = new Float32Array(mu.length); for (let i = 0; i < mu.length; i++) M[i] = i % 4 < 2 ? mu[i] : mu[i] / 255;
  g.setAttribute('aMus', new THREE.BufferAttribute(M, 4));
  g.setIndex(new THREE.BufferAttribute(a[k + 'idx'], 1));
  return g;
}
function rigidGeo(a: Arrays, n: string): THREE.BufferGeometry {
  const g = new THREE.BufferGeometry(), c = a[n + '.pos'].length / 3, b = a[n + '.bone'], w = new Uint8Array(c * 4), si = new Uint8Array(c * 4), col = new Float32Array(c * 3);
  const mats = [[0.86, 0.82, 0.72], [0.72, 0.3, 0.3], [0.78, 0.72, 0.66]];
  for (let i = 0; i < c; i++) { si[i * 4] = b[i * 4]; w[i * 4] = 255; col.set(mats[b[i * 4 + 1]], i * 3); }
  g.setAttribute('position', new THREE.BufferAttribute(a[n + '.pos'], 3)); g.setAttribute('normal', new THREE.BufferAttribute(a[n + '.nrm'], 4, true));
  g.setAttribute('skinIndex', new THREE.BufferAttribute(si, 4)); g.setAttribute('skinWeight', new THREE.BufferAttribute(w, 4, true)); g.setAttribute('color', new THREE.BufferAttribute(col, 3));
  g.setIndex(new THREE.BufferAttribute(a[n + '.idx'], 1)); return g;
}

/** Scatters guard-hair roots over the skin by area, and adds the vibrissae. */
function strandGeo(a: Arrays, count: number): THREE.InstancedBufferGeometry {
  const P = a['lod0.pos'], N = a['lod0.nrm'], F = a['lod0.flow'], A = a['lod0.fur'], SI = a['lod0.si'], SW = a['lod0.sw'], MU = a['lod0.mu'], I = a['lod0.idx'];
  let sd = 7; const r = () => { sd = (Math.imul(sd, 1664525) + 1013904223) | 0; return (sd >>> 0) / 4294967296; };
  const T = I.length / 3, cdf = new Float32Array(T); let sum = 0; const u = new THREE.Vector3(), v = new THREE.Vector3();
  for (let t = 0; t < T; t++) {
    const [i, j, k] = [I[t * 3] * 3, I[t * 3 + 1] * 3, I[t * 3 + 2] * 3];
    u.set(P[j] - P[i], P[j + 1] - P[i + 1], P[j + 2] - P[i + 2]); v.set(P[k] - P[i], P[k + 1] - P[i + 1], P[k + 2] - P[i + 2]);
    const vi = I[t * 3] * 4, hair = A[vi] / 255; const face = P[i + 2] > 0.22 ? 1.6 : 1;
    cdf[t] = sum += A[vi + 1] > 40 ? 0 : u.cross(v).length() * (0.35 + hair) * face;
  }
  const W: [number, number, number, number, number, number, number, number][] = []; // whiskers: x y z dx dy dz len width
  for (const s of [1, -1]) {
    for (let row = 0; row < 4; row++) for (let c = 0; c < 4; c++) { const len = 0.028 + 0.034 * (1 - c / 3.5) * (1 - Math.abs(row - 1.6) * 0.14); W.push([s * (12.5 - c * 1.7 + row * 0.3), -1.5 - row * 2.5, 71 + c * 2.7, s * (1 - c * 0.07), 0.22 - row * 0.17, -0.42 + c * 0.17, len, 0.00022]); }
    for (let c = 0; c < 4; c++) W.push([s * (12 + c * 3), 21.5 + (c % 2), 52 - c * 1.6, s * (0.25 + c * 0.13), 1, 0.12, 0.027, 0.00018]);
    for (let c = 0; c < 2; c++) W.push([s * (30 - c), 2 - c * 7, 36, s, 0.05 - c * 0.2, -0.3, 0.02, 0.00016]);
  }
  const n = count + W.length;
  const pos = new Float32Array(n * 3), nrm = new Float32Array(n * 3), flow = new Float32Array(n * 4), fur = new Float32Array(n * 4), si = new Uint8Array(n * 4), sw = new Uint8Array(n * 4), hair = new Float32Array(n * 4), mus = new Float32Array(n * 4);
  for (let s = 0; s < count; s++) {
    const x = r() * sum; let lo = 0, hi = T - 1; while (lo < hi) { const m = (lo + hi) >> 1; if (cdf[m] < x) lo = m + 1; else hi = m; }
    let b1 = r(), b2 = r(); if (b1 + b2 > 1) { b1 = 1 - b1; b2 = 1 - b2; } const bc = [1 - b1 - b2, b1, b2], id = [I[lo * 3], I[lo * 3 + 1], I[lo * 3 + 2]];
    for (let k = 0; k < 3; k++) for (let c = 0; c < 4; c++) {
      if (c < 3) { pos[s * 3 + c] += P[id[k] * 3 + c] * bc[k]; nrm[s * 3 + c] += N[id[k] * 4 + c] / 127 * bc[k]; flow[s * 4 + c] += F[id[k] * 4 + c] / 127 * bc[k]; }
      fur[s * 4 + c] += A[id[k] * 4 + c] / 255 * bc[k];
    }
    const m = bc.indexOf(Math.max(...bc)); for (let c = 0; c < 4; c++) { si[s * 4 + c] = SI[id[m] * 4 + c]; sw[s * 4 + c] = SW[id[m] * 4 + c]; mus[s * 4 + c] = MU[id[m] * 4 + c] / (c < 2 ? 1 : 255); }
    hair.set([0.95 + r() * 0.32, 0.00011, 0, r()], s * 4);
  }
  W.forEach(([x, y, z, dx, dy, dz, len, w], j) => { const s = count + j, p = headMM(x, y, z), l = Math.hypot(dx, dy, dz); pos.set(p, s * 3); nrm.set([0, 1, 0], s * 3); flow.set([dx / l, dy / l, dz / l, 0], s * 4); fur.set([1, 0, 0, 2], s * 4); si[s * 4] = B.skull; sw[s * 4] = 255; hair.set([len, w, 1, r()], s * 4); });
  const g = new THREE.InstancedBufferGeometry(), seg = 4, strip: number[] = [], idx: number[] = [];
  for (let i = 0; i <= seg; i++) { const h = i / seg; if (i < seg) strip.push(h, -1, h, 1); else strip.push(1, 0); if (i < seg - 1) idx.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2); else if (i < seg) idx.push(i * 2, i * 2 + 1, i * 2 + 2); }
  const ia = (arr: Float32Array | Uint8Array, s: number, norm = false) => new THREE.InstancedBufferAttribute(arr, s, norm);
  g.setAttribute('aStrip', new THREE.Float32BufferAttribute(strip, 2)); g.setIndex(idx); g.instanceCount = n;
  g.setAttribute('position', ia(pos, 3)); g.setAttribute('normal', ia(nrm, 3)); g.setAttribute('aFlow', ia(flow, 4)); g.setAttribute('aFur', ia(fur, 4)); g.setAttribute('aHair', ia(hair, 4)); g.setAttribute('aMus', ia(mus, 4)); g.setAttribute('skinIndex', ia(si, 4)); g.setAttribute('skinWeight', ia(sw, 4, true));
  return g;
}

export async function loadCat(base: string, q: FurQuality): Promise<CatAssets> {
  const a = await loadBin(base + 'cat.bin');
  furGlobals.uStrands.value ??= strandTexture();
  const plain = [0, 1, 2, 3].map((l) => skinned(a, l));
  const shell = plain.map((p, l) => { const g = new THREE.InstancedBufferGeometry(); Object.assign(g.attributes, p.attributes); g.setIndex(p.index); g.instanceCount = q.shells[l]; return g; });
  return { shell, plain, strands: strandGeo(a, q.strands), hard: rigidGeo(a, 'hard'), q, base };
}
export async function loadSkeleton(c: CatAssets) { return (c.skeleton ??= rigidGeo(await loadBin(c.base + 'skeleton.bin'), 'bones')); }

/** Bare skin or see-through skin for the viewer, moved by the same muscles as the fur. */
function bareSkin(p: THREE.MeshStandardMaterialParameters) {
  const m = new THREE.MeshStandardMaterial(p);
  m.onBeforeCompile = (s) => { s.vertexShader = s.vertexShader.replace('#include <skinning_pars_vertex>', '#include <skinning_pars_vertex>\n' + MUSCLE_GLSL).replace('#include <begin_vertex>', '#include <begin_vertex>\ntransformed += normalize(normal)*muscleBulge();'); };
  return m;
}

/** Drives a skinned mesh from CatRig's flat output, bypassing THREE.Bone objects. */
const SPHERE = new THREE.Sphere(new THREE.Vector3(0, 0.15, 0), 0.8);
class RigSkeleton extends THREE.Skeleton {
  constructor(public data: Float32Array) {
    super([], []); const s = Math.ceil(Math.sqrt(data.length / 4) / 4) * 4, pad = new Float32Array(s * s * 4); pad.set(data); this.data = pad;
    this.boneMatrices = pad; this.boneTexture = new THREE.DataTexture(pad, s, s, THREE.RGBAFormat, THREE.FloatType); this.boneTexture.needsUpdate = true;
  }
  override update() { /* written by CatModel.sync */ }
}

const eyeGeo = (() => {
  const g = new THREE.SphereGeometry(1, 28, 20).rotateX(Math.PI / 2), p = g.attributes.position; // pole along +Z
  for (let i = 0; i < p.count; i++) { const z = p.getZ(i), r = Math.hypot(p.getX(i), p.getY(i)); if (z > 0) p.setZ(i, z + 0.13 * Math.max(0, 1 - (r / 0.8) ** 2)); }
  g.computeVertexNormals(); return g;
})();
const lidGeo = new THREE.SphereGeometry(1, 18, 8, 0, Math.PI * 2, 0, Math.PI / 2);
export const eyeGlobals = { uNight: { value: 0 } };

function eyeMaterial(color: number, u: { uPupil: { value: number }; uGaze: { value: THREE.Vector2 } }) {
  const m = new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.04, metalness: 0, envMapIntensity: 1.1 });
  const iris = { value: new THREE.Color(color) };
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u, eyeGlobals, { uIris: iris });
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vEye; varying vec3 vEyeV;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvEye=position; vEyeV=(inverse(modelMatrix)*vec4(cameraPosition,1.)).xyz-position;');
    s.fragmentShader = s.fragmentShader.replace('#include <common>', `#include <common>
      varying vec3 vEye; varying vec3 vEyeV; uniform float uPupil,uNight; uniform vec2 uGaze; uniform vec3 uIris;
      float eh(vec2 p){ return fract(sin(dot(p,vec2(41.3,289.1)))*43758.5); }
      float en(float a,float s){ float x=a*s, i=floor(x), f=fract(x); return mix(eh(vec2(i,s)),eh(vec2(mod(i+1.,s*6.2832),s)),f*f*(3.-2.*f)); }`)
      .replace('#include <color_fragment>', `
      vec3 V0=normalize(vEyeV); vec2 q=vEye.xy-uGaze;
      q-= V0.xy/max(.35,V0.z)*.16*smoothstep(.9,.2,length(q));       // cornea refracts the iris forward
      float r=length(q), a=atan(q.y,q.x)+3.1416;
      float fib=en(a,22.)*.5+en(a+.3,61.)*.35+en(a,9.)*.3;
      vec3 ic=uIris*mix(.45,1.15,fib)*mix(1.1,.6,smoothstep(.25,.8,r)); ic=mix(ic,uIris.gbr*vec3(.7,1.,.5)*1.05,smoothstep(.5,.28,r)*.25);
      ic*=1.-smoothstep(.72,.86,r)*.88;                                  // dark limbal ring
      float w=mix(.035,.64,uPupil), hh=mix(.62,.66,uPupil);                // vertical slit opens to a disc
      float slit=length(vec2(q.x/max(.02,w*sqrt(max(0.,1.-pow(min(1.,abs(q.y)/hh),mix(1.35,2.,uPupil))))),step(hh,abs(q.y))*9.));
      float pup=1.-smoothstep(.9,1.08,slit);
      vec3 ec=mix(ic,vec3(.004,.004,.006),pup); ec=mix(ec,vec3(.30,.24,.2),smoothstep(.86,.93,r)*.6);
      ec*=mix(.2,1.,smoothstep(.72,.05,vEye.y))*mix(.62,1.,smoothstep(.95,.5,length(vEye.xy)));  // lid shadow
      diffuseColor.rgb=ec;`)
      .replace('#include <emissivemap_fragment>', `
      float retro=pow(max(0.,V0.z),26.)*smoothstep(1.1,.2,slit); totalEmissiveRadiance += vec3(.2,.42,.22)*pup*retro*uNight*.35;`); // tapetum lucidum
  };
  return m;
}

export class CatModel {
  readonly group = new THREE.Group();
  readonly uniforms: FurUniforms;
  private lods: THREE.SkinnedMesh[] = []; private strands: THREE.SkinnedMesh; private shadow: THREE.SkinnedMesh; private hard: THREE.SkinnedMesh; private bonesMesh?: THREE.SkinnedMesh;
  private skeleton: RigSkeleton; private eyes: { ball: THREE.Mesh; up: THREE.Mesh; lo: THREE.Mesh; q0: THREE.Quaternion; c: THREE.Vector3 }[] = [];
  private eyeU = { uPupil: { value: 0.3 }, uGaze: { value: new THREE.Vector2() } };
  view: 'fur' | 'skin' | 'bones' | 'xray' = 'fur';

  constructor(private assets: CatAssets, readonly rig: CatRig, readonly coat: Coat, seed: number, scale = 1, girth = 0) {
    rig.scale = scale; this.uniforms = furUniforms(coat, seed); this.uniforms.uGirth.value = girth;
    this.skeleton = new RigSkeleton(rig.out);
    const mk = (g: THREE.BufferGeometry, m: THREE.Material) => { const s = new THREE.SkinnedMesh(g, m); s.bindMode = 'detached'; s.bind(this.skeleton, new THREE.Matrix4()); s.boundingSphere = SPHERE; s.frustumCulled = false; s.receiveShadow = true; this.group.add(s); return s; };
    for (let l = 0; l < 4; l++) { const m = mk(assets.shell[l], furMaterial(this.uniforms, assets.q.shells[l], false, assets.q.a2c, l < 2 ? 150 : 90)); m.visible = false; this.lods.push(m); }
    this.strands = mk(assets.strands, furMaterial(this.uniforms, 1, true, false)); this.strands.visible = false;
    this.shadow = mk(assets.plain[2], new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: false })); this.shadow.castShadow = true; this.shadow.receiveShadow = false;
    this.hard = mk(assets.hard, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.35 }));
    const lidM = new THREE.MeshLambertMaterial({ color: new THREE.Color(coat.base).multiplyScalar(0.28), side: THREE.DoubleSide });
    for (const s of [1, -1]) {
      const c = new THREE.Vector3(...eyeCentre(s)), q0 = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 0, 1), new THREE.Vector3(...eyeAxis(s)));
      const ball = new THREE.Mesh(eyeGeo, eyeMaterial(coat.eye, this.eyeU)); ball.scale.setScalar(EYE_R);
      const up = new THREE.Mesh(lidGeo, lidM), lo = new THREE.Mesh(lidGeo, lidM); for (const o of [up, lo]) o.scale.setScalar(EYE_R * 1.07);
      for (const o of [ball, up, lo]) { o.matrixAutoUpdate = true; this.group.add(o); }
      this.eyes.push({ ball, up, lo, q0, c });
    }
    this.group.scale.setScalar(scale); this.setLod(0);
  }
  lod = -1;
  setLod(l: number) {
    if (l === this.lod) return; this.lod = l;
    const fur = this.view === 'fur'; this.lods.forEach((m, i) => (m.visible = fur && i === l));
    this.strands.visible = fur && l === 0 && this.assets.q.strands > 0; this.hard.visible = l <= 1; for (const e of this.eyes) { e.ball.visible = l <= 2; e.up.visible = e.lo.visible = l <= 1; }
  }
  async setView(v: CatModel['view']) {
    if (v === 'bones' || v === 'xray') { const g = await loadSkeleton(this.assets); if (!this.bonesMesh) { this.bonesMesh = new THREE.SkinnedMesh(g, new THREE.MeshStandardMaterial({ color: 0xe9dfc8, roughness: 0.55 })); this.bonesMesh.bindMode = 'detached'; this.bonesMesh.bind(this.skeleton, new THREE.Matrix4()); this.bonesMesh.boundingSphere = SPHERE; this.bonesMesh.frustumCulled = false; this.bonesMesh.castShadow = true; this.group.add(this.bonesMesh); } }
    this.view = v; if (this.bonesMesh) this.bonesMesh.visible = v === 'bones' || v === 'xray';
    this.shadow.castShadow = v !== 'bones'; this.shadow.geometry = v === 'skin' || v === 'xray' ? this.assets.plain[0] : this.assets.plain[2];
    this.shadow.material = v === 'skin' ? bareSkin({ color: 0xc79a86, roughness: 0.62 }) : v === 'xray' ? bareSkin({ color: 0x7fb0d8, transparent: true, opacity: 0.16, depthWrite: false }) : new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: false });
    this.lod = -1; this.setLod(0); for (const e of this.eyes) e.up.visible = e.lo.visible = v === 'fur' || v === 'skin';
  }
  /** Copies the rig pose to the GPU. */
  sync() {
    const r = this.rig; this.group.position.copy(r.pos); this.group.quaternion.copy(r.rot);
    this.skeleton.data.set(r.out); this.skeleton.boneTexture!.needsUpdate = true;
    this.uniforms.uRaise.value = r.raise; this.eyeU.uPupil.value = r.pupil; this.eyeU.uGaze.value.set(r.gazeX, r.gazeY);
    const sq = r.q[B.skull], sp = r.p[B.skull], h = bones[B.skull].head;
    this.eyes.forEach((e, i) => {
      const p = _v.copy(e.c).sub(_w.set(...h)).applyQuaternion(sq).add(sp), q = _q.copy(sq).multiply(e.q0), lid = i ? r.lidR : r.lidL;
      e.ball.position.copy(p); e.ball.quaternion.copy(q);
      // Lids are half-shells hinged on the canthal axis; the upper does most of the travel.
      e.up.position.copy(p); e.up.quaternion.copy(q).multiply(_r.setFromAxisAngle(_x, -0.56 + (1 - lid) * 1.36));
      e.lo.position.copy(p); e.lo.quaternion.copy(q).multiply(_r.setFromAxisAngle(_x, Math.PI + 0.62 - (1 - lid) * 0.55));
    });
  }
  dispose() { this.skeleton.boneTexture?.dispose(); this.group.traverse((o) => { const m = (o as THREE.Mesh).material; if (m) (Array.isArray(m) ? m : [m]).forEach((x) => x.dispose()); }); this.group.removeFromParent(); }
}
const _v = new THREE.Vector3(), _w = new THREE.Vector3(), _q = new THREE.Quaternion(), _r = new THREE.Quaternion(), _x = new THREE.Vector3(1, 0, 0);
void BONE_COUNT;
