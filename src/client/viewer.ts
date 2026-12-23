import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { RoomEnvironment } from 'three/examples/jsm/environments/RoomEnvironment.js';
import { BROWN_TABBY, coatFromSeed } from '../cat/coats';
import { furGlobals } from '../cat/fur';
import { CatModel, loadCat } from '../cat/model';
import { CatRig, type Act, type CatPose } from '../cat/rig';

/** Standalone anatomy and animation viewer; also the harness used for visual checks. */
const qs = new URLSearchParams(location.search), num = (k: string, d: number) => Number(qs.get(k) ?? d);
const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true }); renderer.setPixelRatio(Math.min(2, devicePixelRatio));
renderer.shadowMap.enabled = true; renderer.toneMapping = THREE.AgXToneMapping; renderer.toneMappingExposure = 1.05; document.body.appendChild(renderer.domElement);
const scene = new THREE.Scene(); scene.background = new THREE.Color(0x8e959c); scene.environment = new THREE.PMREMGenerator(renderer).fromScene(new RoomEnvironment()).texture; scene.environmentIntensity = 0.6;
const cam = new THREE.PerspectiveCamera(30, 1, 0.02, 50), ctl = new OrbitControls(cam, renderer.domElement);
const sun = new THREE.DirectionalLight(0xfff0dc, 2.6); sun.position.set(1.2, 1.8, 1.1); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -0.7, right: 0.7, top: 0.7, bottom: -0.7, near: 0.1, far: 5 }); sun.shadow.bias = -0.0006; sun.shadow.normalBias = 0.006;
scene.add(sun, new THREE.HemisphereLight(0xcfe0f2, 0x6d6255, 1.2));
const floor = new THREE.Mesh(new THREE.CircleGeometry(4, 48).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: 0x8d8a84, roughness: 0.95 })); floor.receiveShadow = true; scene.add(floor);
const assets = await loadCat(import.meta.env.BASE_URL, { shells: [28, 16, 8, 5], strands: 26000, a2c: true });
const rig = new CatRig(() => 0); let cat: CatModel;
const seed = num('seed', 0); cat = new CatModel(assets, rig, seed ? coatFromSeed(seed) : BROWN_TABBY, seed || 3, 1, num('girth', 0)); scene.add(cat.group);
const s: CatPose = { x: 0, y: 0, z: 0, yaw: 0, vx: 0, vy: 0, vz: num('v', 0), mode: (qs.get('mode') as CatPose['mode']) ?? 'ground', nx: 0, nz: -1, crouch: num('crouch', 0), roll: num('roll', 0), act: (qs.get('act') ?? '') as Act, actT: num('actT', 0), posture: (qs.get('posture') as CatPose['posture']) ?? 'stand', anger: num('anger', 0), fear: num('fear', 0), joy: num('joy', 0), limp: [num('limp', 0), 0, 0, 0], charge: num('charge', 0), look: qs.has('idle') ? null : { x: 0, y: 0.25, z: 30 } };
if (s.mode === 'air') s.vy = num('vy', 0);
const ui = document.getElementById('ui')!;
if (!qs.has('shot')) {
  const btn = (t: string, f: () => void) => { const b = document.createElement('button'); b.textContent = t; b.onclick = f; ui.append(b); };
  for (const v of ['fur', 'skin', 'xray', 'bones'] as const) btn(v[0].toUpperCase() + v.slice(1), () => void cat.setView(v));
  for (const [t, v] of [['Stand', 0], ['Walk', 0.7], ['Trot', 1.9], ['Gallop', 7]] as const) btn(t, () => { s.vz = v; s.posture = 'stand'; });
  btn('Sit', () => { s.vz = 0; s.posture = 'sit'; }); btn('Loaf', () => { s.vz = 0; s.posture = 'loaf'; }); btn('Stalk', () => { s.crouch = s.crouch ? 0 : 1; s.vz = s.crouch ? 0.35 : 0; }); btn('Hiss', () => play('hiss', 1.2)); btn('Swipe', () => play('swipeL', 0.45)); btn('Friendly', () => { s.joy = s.joy ? 0 : 1; });
  btn('New coat', () => { const sd = Math.floor(Math.random() * 1e6); cat.dispose(); cat = new CatModel(assets, rig, coatFromSeed(sd), sd); scene.add(cat.group); });
  const a = document.createElement('a'); a.href = './'; a.textContent = 'Back to the game'; ui.append(a);
}
let actDur = 1; const play = (a: Act, d: number) => { s.act = a; s.actT = 0; actDur = d; };
await cat.setView((qs.get('view') as 'fur') ?? 'fur'); if (qs.has('lod')) cat.setLod(num('lod', 0));
const shotCam = (qs.get('cam') ?? '0.9,0.35,0.55').split(',').map(Number), tgt = (qs.get('at') ?? '0,0.15,-0.05').split(',').map(Number);
cam.fov = num('fov', 30);
const size = () => { renderer.setSize(innerWidth, innerHeight); cam.aspect = innerWidth / innerHeight; cam.updateProjectionMatrix(); furGlobals.uPx.value = 2 * Math.tan(cam.fov * Math.PI / 360) / renderer.getDrawingBufferSize(new THREE.Vector2()).y; }; size(); addEventListener('resize', size);
rig.pupil = num('pupil', 0.38);
const step = (dt: number) => { s.x += s.vx * dt; if (s.mode === 'ground') s.z += s.vz * dt; if (s.act && !qs.has('actT')) { s.actT += dt / actDur; if (s.actT >= 1) s.act = ''; } furGlobals.uTime.value += dt; rig.update(s, dt); };
const frame = () => { cat.sync(); const z = rig.pos.z; floor.position.z = z; sun.position.z = z + 1.1; sun.target.position.z = z; sun.target.updateMatrixWorld(); return z; };
if (qs.has('strip')) { // consecutive frames of one motion, in a grid: ?shot=1&strip=8&cols=4&dt=0.06
  const n = num('strip', 8), cols = num('cols', 4), rows = Math.ceil(n / cols), w = innerWidth / cols, h = innerHeight / rows; renderer.setScissorTest(true); cam.aspect = w / h; cam.updateProjectionMatrix();
  for (let t = 0; t < num('t', 2); t += 1 / 90) step(1 / 90);
  for (let i = 0; i < n; i++) {
    const z = frame(); cam.position.set(shotCam[0], shotCam[1], shotCam[2] + z); cam.lookAt(tgt[0], tgt[1], tgt[2] + z);
    const x = (i % cols) * w, y = innerHeight - (Math.floor(i / cols) + 1) * h; renderer.setViewport(x, y, w, h); renderer.setScissor(x, y, w, h); renderer.render(scene, cam);
    const k = Math.max(1, Math.round(num('dt', 0.06) * 90)); for (let q = 0; q < k; q++) step(1 / 90);
  }
  (window as never as { ready: boolean }).ready = true;
} else if (qs.has('shot')) {
  for (let t = 0; t < num('t', 2); t += 1 / 90) step(1 / 90);
  const z = frame(); cam.position.set(shotCam[0], shotCam[1], shotCam[2] + z); cam.lookAt(tgt[0], tgt[1], tgt[2] + z); renderer.render(scene, cam); (window as never as { ready: boolean }).ready = true;
} else {
  cam.position.set(shotCam[0], shotCam[1], shotCam[2]); ctl.target.set(tgt[0], tgt[1], tgt[2]); let last = performance.now(), pz = 0;
  renderer.setAnimationLoop((n) => { step(Math.min(0.05, (n - last) / 1000)); last = n; const z = frame(); cam.position.z += z - pz; ctl.target.z += z - pz; pz = z; ctl.update(); renderer.render(scene, cam); });
}
