import * as THREE from 'three';
import { BLOCK, EDGE, KERB, N, PITCH, type Town } from '../sim/town';
import { Rng } from '../sim/math';
import type { Quality } from './quality';
import type { Surface, SurfaceName } from './textures';

const M = 1024, SPAN = 300, park = { x: -EDGE + PITCH * 1.5, z: -EDGE + PITCH * 1.5 };
/** Splat channels: grass, paving, occlusion, spare-asphalt. What is left over is bare soil. */
function splat(town: Town): THREE.DataTexture {
  const a = new Uint8Array(M * M * 4); for (let i = 0; i < M * M; i++) a[i * 4] = 235; const px = (v: number) => ((v + SPAN / 2) / SPAN) * M;
  const rect = (x: number, z: number, hx: number, hz: number, yaw: number, f: (i: number, k: number) => void, soft = 0.35) => { const c = Math.cos(yaw), s = Math.sin(yaw), e = Math.hypot(hx, hz) + soft; for (let j = Math.max(0, Math.floor(px(z - e))); j <= Math.min(M - 1, px(z + e)); j++) for (let i = Math.max(0, Math.floor(px(x - e))); i <= Math.min(M - 1, px(x + e)); i++) { const dx = ((i + 0.5) / M) * SPAN - SPAN / 2 - x, dz = ((j + 0.5) / M) * SPAN - SPAN / 2 - z, d = Math.max(Math.abs(dx * c - dz * s) - hx, Math.abs(dx * s + dz * c) - hz), k = Math.max(0, Math.min(1, 0.5 - d / soft)); if (k > 0) f((j * M + i) * 4, k); } };
  const to = (g: number, p: number, asp = 0) => (i: number, k: number) => { a[i] += (g * 255 - a[i]) * k; a[i + 1] += (p * 255 - a[i + 1]) * k; a[i + 3] += (asp * 255 - a[i + 3]) * k; }, ao = (v: number) => (i: number, k: number) => { a[i + 2] = Math.max(a[i + 2], 255 * v * k); };
  for (const b of town.blocks) {
    const h = BLOCK / 2; rect(b.x, b.z, PITCH / 2 - 3.3, PITCH / 2 - 3.3, 0, to(0, 1), 0.3); // pavement ring
    if (b.kind === 'homes') rect(b.x, b.z, h, h, 0, to(0.95, 0)); else if (b.kind === 'park') { rect(b.x, b.z, h, h, 0, to(1, 0)); rect(b.x, b.z, 1.1, h, 0, to(0, 0.25), 0.6); rect(b.x, b.z, h, 1.1, 0, to(0, 0.25), 0.6); }
    else if (b.kind === 'shops') rect(b.x, b.z, h, 3.2, 0, to(0, 0, 1)); else if (b.kind === 'flats') { rect(b.x, b.z, h - 1, 5.2, 0, to(0, 0, 1)); for (const s of [1, -1]) rect(b.x, b.z + s * 19.2, h, 2.2, 0, to(0.95, 0)); }
    else if (b.kind === 'allotments') { rect(b.x, b.z, h, h, 0, to(0.75, 0)); rect(b.x, b.z, 1.2, h, 0, to(0, 0.2), 0.6); } else rect(b.x, b.z, h, h, 0, to(0.12, 0.05));
  }
  for (const it of town.items) {
    const s = Math.sin(it.yaw), c = Math.cos(it.yaw), at = (lx: number, lz: number): [number, number] => [it.x + lx * c + lz * s, it.z - lx * s + lz * c];
    if (it.type === 'house') { rect(it.x, it.z, it.w / 2 + 0.4, it.d / 2 + 0.4, it.yaw, to(0, 0.6)); rect(...at(it.w * 0.12, it.d / 2 + 2.4), 0.6, 2.6, it.yaw, to(0, 1)); rect(...at(0, -it.d / 2 - 1.3), it.w / 2, 1.3, it.yaw, to(0, 1)); }
    if (it.type === 'car' && it.block >= 0 && town.blocks[it.block].kind === 'homes') rect(...at(0, 0), 1.4, 3.1, it.yaw, to(0, 0.9)); if (it.type === 'pond') rect(it.x, it.z, it.w / 2 + 0.4, it.d / 2 + 0.4, 0, to(0, 0), 1);
    if (it.type === 'bush' || it.type === 'hedge' || it.type === 'tree') rect(it.x, it.z, it.w / 2 + 0.25, it.d / 2 + 0.25, it.yaw, to(0.25, 0), 0.5);
  }
  for (const it of town.items) if (it.y < 0.4 && it.h > 0.25 && !['post', 'bottle', 'pot', 'lamp', 'gnome'].includes(it.type)) { const big = it.h > 2; rect(it.x, it.z, it.w / 2, it.d / 2, it.yaw, ao(big ? 0.75 : 0.6), big ? 1.9 : 0.9); }
  const t = new THREE.DataTexture(a, M, M); t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.generateMipmaps = true; t.needsUpdate = true; return t;
}
const COMMON = `
  uniform sampler2D uSplat; uniform float uTime,uWet;
  float gh(vec2 p){ p=fract(p*vec2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
  float gn(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(gh(i),gh(i+vec2(1,0)),f.x),mix(gh(i+vec2(0,1)),gh(i+vec2(1,1)),f.x),f.y); }
  vec2 roadD(vec2 p){ vec2 m=mod(p+${EDGE.toFixed(1)},${PITCH.toFixed(1)}); return min(m,${PITCH.toFixed(1)}-m); }
  vec4 splatAt(vec2 p){ return texture2D(uSplat,p/${SPAN.toFixed(1)}+.5); }`;

export class Ground {
  readonly group = new THREE.Group(); private u = { uSplat: { value: null as THREE.Texture | null }, uTime: { value: 0 }, uWet: { value: 0 }, uCentre: { value: new THREE.Vector2() }, uPush: { value: new THREE.Vector4() } }; private grass?: THREE.Mesh; private water: THREE.MeshStandardMaterial;
  constructor(town: Town, s: Record<SurfaceName, Surface>, q: Quality) {
    this.u.uSplat.value = splat(town); const axis = (fine: number) => { const v: number[] = [-150, -135, -122]; for (let k = -1; k <= N; k++) { const o = -EDGE + k * PITCH, st = k === fine ? 1 : 2.6; for (const e of [-3.25, -3.15, 0, 3.15, 3.25]) v.push(o + e); for (let x = 4; x < PITCH - 3.5; x += st) v.push(o + x); } v.push(EDGE - 3.25, EDGE - 3.15, EDGE, EDGE + 3.15, EDGE + 3.25, 122, 135, 150); return [...new Set(v.filter((x) => Math.abs(x) <= 150).map((x) => +x.toFixed(3)))].sort((a, b) => a - b); };
    const X = axis(1), n = X.length, pos = new Float32Array(n * n * 3); for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) pos.set([X[i], town.col.terrain(X[i], X[j]), X[j]], (j * n + i) * 3);
    const mat = new THREE.MeshStandardMaterial({ map: s.asphalt.map, normalMap: q.normals ? s.asphalt.normalMap : null, roughness: 1 });
    mat.onBeforeCompile = (sh) => {
      Object.assign(sh.uniforms, this.u); for (const k of ['grass', 'paving', 'soil'] as const) { sh.uniforms['t_' + k] = { value: s[k].map }; sh.uniforms['n_' + k] = { value: s[k].normalMap }; }
      sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vW;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvW=position;');
      sh.fragmentShader = sh.fragmentShader.replace('#include <common>', `#include <common>\nvarying vec3 vW; uniform sampler2D t_grass,t_paving,t_soil,n_grass,n_paving,n_soil; ${COMMON} float gPud,gRough; vec4 gW;`)
        .replace('#include <map_fragment>', `
        vec2 P=vW.xz, r2=roadD(P); float rd=min(r2.x,r2.y); vec4 sp=splatAt(P); float lo=gn(P*.35), mi=gn(P*2.3), hi=gn(P*9.);
        float road=step(rd,3.16), kerb=step(3.16,rd)*(1.-step(3.4,rd));
        float g=smoothstep(.35,.65,sp.r+(mi-.5)*.5+(hi-.5)*.25), pv=smoothstep(.3,.7,sp.g+(hi-.5)*.2), as=smoothstep(.4,.6,sp.a);
        vec3 cA=texture2D(map,P/3.).rgb*(.72+.5*gn(P*.12)), cG=texture2D(t_grass,P/2.4).rgb, cP=texture2D(t_paving,P/2.4).rgb, cS=texture2D(t_soil,P/2.).rgb;
        cG*=mix(vec3(.82,.92,.8),vec3(1.18,1.1,.85),lo); cG=mix(cG,cG*texture2D(t_grass,P/11.).rgb*4.2,.45);
        vec3 c=cS*(.8+.4*lo); c=mix(c,cG,g); c=mix(c,cP*(.78+.35*lo),pv); c=mix(c,cA*1.08,as); gW=vec4(g*(1.-pv)*(1.-as),pv,as,0.);
        if(road>.5){ c=cA; gW=vec4(0,0,1,0); float along=r2.x<r2.y?P.y:P.x, cross_=max(r2.x,r2.y);
          float dash=step(rd,.055)*step(fract(along/4.),.5)*step(6.,cross_); float edge=(1.-smoothstep(.03,.05,abs(rd-2.86)))*step(5.6,cross_)*step(.5,gh(floor(P/27.)));
          float give=(1.-smoothstep(.09,.11,abs(cross_-3.9)))*step(fract(rd/.6),.6)*step(rd,3.);
          float wear=smoothstep(.25,.7,hi*.5+mi*.6); c=mix(c,vec3(.74,.73,.69),max(dash,give*step(3.2,cross_))*wear*.85); c=mix(c,vec3(.72,.56,.16),edge*wear*.8);
          c*=1.-.28*smoothstep(.5,.8,gn(P*vec2(.8,.8)))*smoothstep(2.4,1.2,abs(rd-1.35)*2.4); c*=mix(.72,1.,smoothstep(3.15,2.6,rd)); }
        c=mix(c,vec3(.52,.51,.48)*(.7+.4*hi)*(1.-.5*step(.985,fract((r2.x<r2.y?P.y:P.x)/.9))),kerb); gW=mix(gW,vec4(0,1,0,0),kerb);
        c*=1.-sp.b*.62; { float near_=1.-smoothstep(1.5,7.,length(vW-cameraPosition)); if(near_>0.){ float dt_=gn(P*61.)*.5+gn(P*137.)*.3+gn(P*271.)*.2; c*=mix(1.,.62+.76*dt_,near_*(gW.y>.5?.45:.85)); } }
        float hard=max(gW.y,gW.z); gPud=uWet*smoothstep(.62,.74,gn(P*.42+7.)*.75+mi*.25+(road>.5?smoothstep(2.3,3.1,rd)*.16:0.))*max(hard,(1.-gW.x)*.7);
        c*=1.-uWet*.36*(1.-gPud*.3); c=mix(c,c*.5,gPud); diffuseColor.rgb*=c;`)
        .replace('#include <roughnessmap_fragment>', `float roughnessFactor=mix(.97,mix(.95,.4,max(gW.y,gW.z)*.9),uWet); roughnessFactor=mix(roughnessFactor,.03,gPud);`)
        .replace('#include <normal_fragment_maps>', q.normals ? `
        vec3 nA=texture2D(normalMap,P/3.).xyz, nn=mix(texture2D(n_soil,P/2.).xyz,texture2D(n_grass,P/2.4).xyz,gW.x); nn=mix(nn,texture2D(n_paving,P/2.4).xyz,gW.y); nn=mix(nn,nA,gW.z); nn=nn*2.-1.; nn.xy*=mix(.75-.35*gW.z,0.,gPud);
        { float nr_=1.-smoothstep(1.,4.,length(vW-cameraPosition)); if(nr_>0.){ float a0=gn(P*97.); nn.xy+=vec2(gn(P*97.+vec2(.35,0.))-a0,gn(P*97.+vec2(0.,.35))-a0)*1.1*nr_*(1.-gPud)*(gW.y>.5?.4:1.); } } vec3 wn=normalize(vec3(nn.x,nn.z,nn.y)); vec3 bn=normalize(cross(dFdy(vW),dFdx(vW))); if(bn.y<0.) bn=-bn; wn=normalize(wn+vec3(bn.x,0.,bn.z)*1.2); if(gPud>.05) wn.xz+=(vec2(gn(P*14.+uTime*3.),gn(P*14.-uTime*3.))-.5)*.05*gPud; normal=normalize((viewMatrix*vec4(wn,0.)).xyz);` : '');
    };
    // Split per block so off-screen ground is culled.
    const cuts = Array.from({ length: N + 3 }, (_, k) => X.findIndex((x) => x >= -EDGE + (k - 1) * PITCH - 0.001)).map((v) => (v < 0 ? n - 1 : v)); cuts[0] = 0; cuts[N + 2] = n - 1; const tmp = new THREE.BufferGeometry(), full: number[] = []; for (let j = 0; j < n - 1; j++) for (let i = 0; i < n - 1; i++) { const a = j * n + i; full.push(a, a + n, a + 1, a + 1, a + n, a + n + 1); } tmp.setAttribute('position', new THREE.BufferAttribute(pos, 3)); tmp.setIndex(full); tmp.computeVertexNormals(); const nr = tmp.attributes.normal.array;
    for (let b = 0; b < N + 2; b++) for (let a = 0; a < N + 2; a++) { const p: number[] = [], nn: number[] = [], uv: number[] = [], ix: number[] = [], w = cuts[a + 1] - cuts[a] + 1; for (let j = cuts[b]; j <= cuts[b + 1]; j++) for (let i = cuts[a]; i <= cuts[a + 1]; i++) { const k = (j * n + i) * 3; p.push(pos[k], pos[k + 1], pos[k + 2]); nn.push(nr[k], nr[k + 1], nr[k + 2]); uv.push(pos[k] / 3, pos[k + 2] / 3); } for (let j = 0; j < cuts[b + 1] - cuts[b]; j++) for (let i = 0; i < w - 1; i++) { const k = j * w + i; ix.push(k, k + w, k + 1, k + 1, k + w, k + w + 1); } const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(p, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(nn, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2)); g.setIndex(ix); const m = new THREE.Mesh(g, mat); m.receiveShadow = true; this.group.add(m); }
    // Pond
    this.water = new THREE.MeshStandardMaterial({ color: 0x26302a, roughness: 0.05, metalness: 0.1 }); this.water.onBeforeCompile = (sh) => { sh.uniforms.uTime = this.u.uTime; sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vW;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvW=(modelMatrix*vec4(position,1.)).xyz;'); sh.fragmentShader = sh.fragmentShader.replace('#include <common>', '#include <common>\nvarying vec3 vW; uniform float uTime; float wv(vec2 p){ return sin(p.x*5.+uTime*1.3)+sin(p.y*6.3-uTime)+sin((p.x+p.y)*9.+uTime*1.9)*.5; }').replace('#include <normal_fragment_maps>', 'vec2 q=vW.xz; float w0=wv(q); vec3 wn=normalize(vec3((wv(q+vec2(.02,0))-w0)*.35,1.,(wv(q+vec2(0,.02))-w0)*.35)); normal=normalize((viewMatrix*vec4(wn,0.)).xyz);'); };
    for (const it of town.items) if (it.type === 'pond') { const sh = new THREE.Shape(), k = 40, r = new Rng(3), w = Array.from({ length: 5 }, () => r.range(0, 6)); for (let i = 0; i <= k; i++) { const a = (i / k) * 6.2832, e = 1 + 0.08 * Math.sin(a * 2 + w[0]) + 0.05 * Math.sin(a * 3 + w[1]); sh[i ? 'lineTo' : 'moveTo'](Math.cos(a) * it.w * 0.5 * e, Math.sin(a) * it.d * 0.5 * e); } const m = new THREE.Mesh(new THREE.ShapeGeometry(sh).rotateX(-Math.PI / 2), this.water); m.position.set(it.x, 0.1, it.z); m.receiveShadow = true; this.group.add(m); }
    if (q.grass) this.makeGrass(q.grass, [14, 19, 26][q.level]);
  }
  /** Instanced tufts in a square that wraps around the camera, so only nearby grass is ever drawn. */
  private makeGrass(count: number, span: number) {
    const g = new THREE.InstancedBufferGeometry(), p: number[] = [], ix: number[] = [], r = new Rng(8); for (let b = 0; b < 4; b++) { const a = r.range(0, 6.28), x = r.range(-0.035, 0.035), z = r.range(-0.035, 0.035), h = r.range(0.6, 1), l = r.range(0.15, 0.5), c = Math.cos(a), s = Math.sin(a), o = p.length / 3; for (let i = 0; i < 3; i++) { const t = i / 2, w = 0.0045 * (1 - t * 0.95), f = l * t * t * 0.09; p.push(x + c * w + s * f, h * t, z - s * w + c * f, x - c * w + s * f, h * t, z + s * w + c * f); } ix.push(o, o + 1, o + 2, o + 1, o + 3, o + 2, o + 2, o + 3, o + 4, o + 3, o + 5, o + 4); }
    g.setAttribute('position', new THREE.Float32BufferAttribute(p, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(p.map((_, i) => +(i % 3 === 1)), 3)); g.setIndex(ix); const o = new Float32Array(count * 3); for (let i = 0; i < count; i++) o.set([r.next() * span, r.next() * span, r.next()], i * 3); g.setAttribute('aOff', new THREE.InstancedBufferAttribute(o, 3)); g.instanceCount = count;
    const m = new THREE.MeshLambertMaterial({ side: THREE.DoubleSide, color: 0xffffff }); m.onBeforeCompile = (sh) => {
      Object.assign(sh.uniforms, this.u); sh.vertexShader = sh.vertexShader.replace('#include <common>', `#include <common>\nattribute vec3 aOff; uniform vec2 uCentre; uniform vec4 uPush; varying vec3 vC; ${COMMON}`).replace('#include <beginnormal_vertex>', 'vec3 objectNormal=vec3(0.,1.,0.);').replace('#include <begin_vertex>', `
        vec2 q=mod(aOff.xy-uCentre,${span.toFixed(1)})-${(span / 2).toFixed(1)}+uCentre; vec4 sp=texture2D(uSplat,q/${SPAN.toFixed(1)}+.5); vec2 rr=roadD(q); float gd=smoothstep(.55,.8,sp.r+(gn(q*2.3)-.5)*.5)*step(3.5,min(rr.x,rr.y))*(1.-smoothstep(.3,.6,sp.g));
        float dc=length(q-uCentre)/${(span / 2).toFixed(1)}, sc=gd*(1.-smoothstep(.75,1.,dc)); float len=mix(.045,.13,aOff.z*aOff.z)*(.55+.9*gn(q*.5))*(1.+sp.b*.9)*sc;
        vec3 transformed=vec3(position.x,0.,position.z)*(.6+.9*aOff.z)*step(.02,sc); transformed.y=position.y*len; vec2 px=q-${`vec2(${park.x.toFixed(1)},${park.z.toFixed(1)})`};
        float gy=0.; if(abs(px.x)<22.&&abs(px.y)<22.) gy=2.1*exp(-((px.x-7.)*(px.x-7.)+(px.y+6.)*(px.y+6.))/46.)+.12*sin(px.x*.4)*sin(px.y*.37)*(1.-max(abs(px.x),abs(px.y))/22.);
        float bend=position.y*position.y; vec2 wd=vec2(sin(uTime*1.7+q.x*1.1+q.y*.6),cos(uTime*1.3+q.y*1.2))*.016; vec2 aw=q-uPush.xy; float pd=length(aw); wd+=aw/max(.02,pd)*smoothstep(.26,.05,pd)*.07; transformed.xz+=wd*bend; transformed.y*=1.-.6*smoothstep(.2,.05,pd); transformed+=vec3(q.x,gy-.004,q.y);
        vC=mix(vec3(.055,.072,.026),mix(vec3(.17,.2,.065),vec3(.33,.3,.13),smoothstep(.55,.95,aOff.z*.5+gn(q*.8)*.6)),position.y)*(1.-sp.b*.5)*(1.-uWet*.2);`);
      sh.fragmentShader = sh.fragmentShader.replace('#include <common>', '#include <common>\nvarying vec3 vC;').replace('#include <color_fragment>', 'diffuseColor.rgb=vC;').replace('#include <normal_fragment_begin>', 'float faceDirection=1.; vec3 normal=normalize(vNormal); vec3 nonPerturbedNormal=normal;'); };
    const mesh = new THREE.Mesh(g, m); mesh.frustumCulled = false; mesh.receiveShadow = true; this.grass = mesh; this.group.add(mesh);
  }
  update(dt: number, cam: THREE.Vector3, me: THREE.Vector3, wet: number) { this.u.uTime.value += dt; this.u.uWet.value = wet; this.u.uCentre.value.set(cam.x * 0.35 + me.x * 0.65, cam.z * 0.35 + me.z * 0.65); this.u.uPush.value.set(me.x, me.z, 0, 0); if (this.grass) this.grass.visible = cam.y < 6; }
}
void KERB;
