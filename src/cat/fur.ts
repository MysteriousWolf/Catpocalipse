import * as THREE from 'three';
import { BONE_COUNT, HEAD, HEAD_SCALE, rawEye } from './anatomy';
import type { Coat } from './coats';

/** Skin is pushed out or in by the two nearest muscles; CatRig appends their thickness change to the bone texture. */
export const MUSCLE_GLSL = `
attribute vec4 aMus;
float muscleAt(float i){ int k=int(i+.5), n=${BONE_COUNT * 5}+k/4; int s=textureSize(boneTexture,0).x; return texelFetch(boneTexture, ivec2(n%s,n/s),0)[k%4]; }
float muscleBulge(){ return aMus.z*muscleAt(aMus.x)+aMus.w*muscleAt(aMus.y)*.5; }`;

/**
 * Fur = volumetric shells (undercoat and body coat, after Lengyel et al. 2001) plus
 * individually drawn guard-hair ribbons for the silhouette. Shading is a two-lobe
 * strand model in the Kajiya-Kay / Scheuermann tradition with depth self-shadowing.
 * Hair is moved by a per-bone mass-spring field (FurDynamics) sampled with skin weights.
 */

/** Tileable 3D strand field. R: closeness to a strand axis, G: strand length, B: tint, A: smooth noise. */
export function strandTexture(): THREE.Data3DTexture {
  const S = 64, C = 9, data = new Uint8Array(S * S * S * 4);
  let sd = 1337; const r = () => { sd = (Math.imul(sd, 1664525) + 1013904223) | 0; return (sd >>> 0) / 4294967296; };
  const pt = new Float32Array(C * C * C * 5).map(() => r());
  const G = 5, lat = new Float32Array(G * G * G).map(() => r());
  const w = (v: number, n: number) => ((v % n) + n) % n;
  const sm = (t: number) => t * t * (3 - 2 * t);
  const noise = (x: number, y: number, z: number) => {
    const i = Math.floor(x), j = Math.floor(y), k = Math.floor(z), a = sm(x - i), b = sm(y - j), c = sm(z - k);
    const g = (p: number, q: number, s: number) => lat[w(p, G) + G * (w(q, G) + G * w(s, G))];
    const l = (u: number, v: number, t: number) => u + (v - u) * t;
    return l(l(l(g(i, j, k), g(i + 1, j, k), a), l(g(i, j + 1, k), g(i + 1, j + 1, k), a), b), l(l(g(i, j, k + 1), g(i + 1, j, k + 1), a), l(g(i, j + 1, k + 1), g(i + 1, j + 1, k + 1), a), b), c);
  };
  for (let z = 0; z < S; z++) for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const px = (x + 0.5) / S * C, py = (y + 0.5) / S * C, pz = (z + 0.5) / S * C, ix = Math.floor(px), iy = Math.floor(py), iz = Math.floor(pz);
    let best = 9, bi = 0;
    for (let k = -1; k <= 1; k++) for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
      const id = (w(ix + i, C) + C * (w(iy + j, C) + C * w(iz + k, C))) * 5;
      const dx = ix + i + pt[id] - px, dy = iy + j + pt[id + 1] - py, dz = iz + k + pt[id + 2] - pz, d = dx * dx + dy * dy + dz * dz;
      if (d < best) { best = d; bi = id; }
    }
    const o = (x + S * (y + S * z)) * 4;
    data[o] = 255 * Math.max(0, 1 - Math.sqrt(best) / 0.78); data[o + 1] = 255 * pt[bi + 3]; data[o + 2] = 255 * pt[bi + 4];
    data[o + 3] = 255 * noise(px / C * G, py / C * G, pz / C * G);
  }
  const t = new THREE.Data3DTexture(data, S, S, S);
  t.format = THREE.RGBAFormat; t.wrapS = t.wrapT = t.wrapR = THREE.RepeatWrapping;
  t.minFilter = THREE.LinearMipmapLinearFilter; t.magFilter = THREE.LinearFilter; t.generateMipmaps = true; t.needsUpdate = true;
  return t;
}

/** Shared by every cat. */
export const furGlobals = {
  uStrands: { value: null as THREE.Data3DTexture | null },
  uTime: { value: 0 },
  uWind: { value: new THREE.Vector3(0.3, 0, 0.1) },
  uWet: { value: 0 },
  uPx: { value: 0.001 },   // world size of one pixel at one metre
};

export const MAX_SCARS = 4;
export interface FurUniforms { [k: string]: { value: unknown } }
export function furUniforms(coat: Coat, seed: number): FurUniforms {
  const c = (h: number) => new THREE.Color(h);
  return {
    uBase: { value: c(coat.base) }, uStripe: { value: c(coat.stripe) }, uBand: { value: c(coat.band) }, uAlt: { value: c(coat.alt) },
    uNose: { value: c(coat.nose) }, uPad: { value: c(coat.pad) },
    uCoat: { value: new THREE.Vector4(coat.pattern, coat.tabby, coat.white, coat.tortie) },
    uPoint: { value: coat.point }, uFurLen: { value: coat.furLength }, uSeed: { value: (seed * 0.6180339) % 1 },
    uRaise: { value: 0 }, uGirth: { value: 0 },
    uScars: { value: Array.from({ length: MAX_SCARS }, () => new THREE.Vector4(0, 0, 0, 0)) },
  };
}

const HV = `vec3(0.,${HEAD[1].toFixed(5)},${HEAD[2].toFixed(5)})`, EYE = rawEye(1), EV = `vec3(${EYE[0].toFixed(5)},${(EYE[1] - HEAD[1]).toFixed(5)},${(EYE[2] - HEAD[2]).toFixed(5)})`, HZ = HEAD[2];
/** GLSL: rest position to unscaled head-local metres, with the rostrum un-shortened. */
const HEAD_GLSL = `vec3 headLocal(vec3 p){ vec3 d=(p-${HV})/${HEAD_SCALE.toFixed(3)}; return d; }\nfloat longZ(float z){ return z>.045?.045+(z-.045)/.8:z; }\nfloat eyeDist(vec3 d){ return length(vec3(abs(d.x),d.yz)-${EV}); }`;
const VERT_PARS = /* glsl */`
attribute vec4 aFlow; attribute vec4 aFur;
#ifdef STRANDS
  attribute vec2 aStrip; attribute vec4 aHair;
#endif
uniform float uTime, uFurLen, uRaise, uGirth, uShells, uPx, uWet; uniform vec3 uWind;
varying vec3 vRest; varying vec4 vFurData; varying vec3 vTan; varying vec2 vShell;
vec3 furField(float i){ int n=${BONE_COUNT}*4+int(i+.5); int s=textureSize(boneTexture,0).x; return texelFetch(boneTexture, ivec2(n%s,n/s),0).xyz; }
${MUSCLE_GLSL}
`;
const VERT_NORMAL = /* glsl */`
  vec3 objectNormal = normalize(normal);
  vec3 furFlow = normalize(aFlow.xyz + 1e-4);
`;
const VERT_SKIN = /* glsl */`
  mat4 sm = skinWeight.x*boneMatX + skinWeight.y*boneMatY + skinWeight.z*boneMatZ + skinWeight.w*boneMatW;
  furFlow = normalize(mat3(sm)*furFlow);
`;
const VERT_POS = /* glsl */`
  vRest = position;
  float trunk = smoothstep(.10,.15,position.y)*(1.-smoothstep(.12,.17,position.z))*smoothstep(-.19,-.15,position.z);
  float pouch = trunk*smoothstep(.2,.13,position.y);
  transformed += normalize(normal)*(trunk*.6+pouch*.7+.08)*uGirth + normalize(normal)*muscleBulge();
  transformed = (sm*vec4(transformed,1.)).xyz;
  vec3 N = objectNormal;
  float dorsal = smoothstep(.2,.225,position.y)*step(position.z,.17) + (1.-smoothstep(-.2,-.17,position.z));
  float raise = uRaise*clamp(dorsal,0.,1.);
  float L = aFur.x*.03*uFurLen;
  L *= mix(1., uFurLen, clamp((1.-smoothstep(-.2,-.17,position.z)) + smoothstep(.15,.1,position.y)*step(.1,position.y),0.,1.)*.45);
  vec3 dyn = skinWeight.x*furField(skinIndex.x)+skinWeight.y*furField(skinIndex.y)+skinWeight.z*furField(skinIndex.z)+skinWeight.w*furField(skinIndex.w);
  float gust = sin(uTime*2.3+position.z*17.+position.y*9.)*.5+sin(uTime*5.1+position.z*41.)*.25+.6;
  dyn += (transpose(mat3(modelMatrix))*uWind)*gust*.12 + vec3(0.,-.10,0.);
  float lift = mix(mix(.27,.16,uWet), 1., raise);
  L *= 1.+raise*.25;
  #ifdef STRANDS
    float h = aStrip.x;
    vec3 off;
    if (aHair.z > .5) {               // vibrissae: long, stiff, gently arched
      L = aHair.x;
      off = furFlow*L*h + N*L*.25*h*(1.-h*.5) + (dyn*.18+vec3(0.,-.10,0.))*L*h*h;
      vTan = furFlow;
    } else {
      L *= aHair.x*.93;
      vec3 dir = N*(lift-.02+aHair.w*.07)+furFlow*(1.05-lift)+cross(N,furFlow)*(aHair.w-.5)*.22;
      off = dir*h + dyn*h*h*1.1; off += N*max(0.,.14*h-dot(off,N));
      off = normalize(off+1e-5)*L*h; vTan = normalize(dir+dyn*h*1.6);
    }
    transformed += off;
    vec4 wp0 = modelMatrix*vec4(transformed,1.);
    float dist = length(cameraPosition-wp0.xyz);
    vec3 side = normalize(cross((modelMatrix*vec4(vTan,0.)).xyz, cameraPosition-wp0.xyz));
    float wdt = max(aHair.y*(1.-h*.8), uPx*dist*.45*(1.-h*.6));
    transformed += (transpose(mat3(modelMatrix))*side)*aStrip.y*wdt;
    vShell = vec2(h, aHair.w);
  #else
    float h = (uShells-1.-float(gl_InstanceID))/(uShells-1.);
    vec3 dir = N*lift+furFlow*(1.-lift)*(.72+.28*h);
    vec3 off = dir + dyn*h*1.0; off += N*max(0.,.14-dot(off,N));
    transformed += normalize(off)*L*h;
    vTan = normalize(dir+dyn*h*1.6);
    vShell = vec2(h, L);
  #endif
  vFurData = aFur;
  vTan = normalize(normalMatrix*vTan);
`;

/** Coat colour from rest-pose position. Patterns are anatomical: M on the brow, spinal line, ringed tail and barred legs. */
const COAT_GLSL = /* glsl */`
uniform sampler3D uStrands; uniform vec3 uBase,uStripe,uBand,uAlt,uNose,uPad; uniform vec4 uCoat; uniform float uPoint,uSeed,uWet;
uniform vec4 uScars[${MAX_SCARS}];
varying vec3 vRest; varying vec4 vFurData; varying vec3 vTan; varying vec2 vShell;
${HEAD_GLSL}
float lowN(vec3 p){ return texture(uStrands, p).a; }
float bars(float x,float w){ float f=abs(fract(x)-.5)*2.; return smoothstep(w,w+.32,1.-f); }
vec3 coatColor(vec3 p, float h, float rnd, out float whiteMask){
  float s = p.x<0.?-1.:1.; vec3 q = vec3(abs(p.x),p.y,p.z);
  vec3 sd = vec3(uSeed*3.1,uSeed*7.7,uSeed*5.3)+vec3(s*.13,0.,0.);
  float n1 = lowN(p*2.1+sd)-.5, n2 = lowN(p*6.3+sd.zxy)-.5;
  float head = smoothstep(${(HZ+0.004).toFixed(4)},${(HZ+0.022).toFixed(4)},p.z+max(0.,p.y-.25)*.35), tail = 1.-smoothstep(-.19,-.165,p.z);
  float legs = (1.-smoothstep(.105,.135,p.y))*(1.-head)*(1.-tail);
  float body = (1.-head)*(1.-tail)*(1.-legs);
  float st = 0.;
  if (uCoat.x < 2.5) {
    if (uCoat.x < 1.5) st = bars(q.z*36.+n1*3.4+q.y*5.+n2*1.1, .52)*smoothstep(.13,.165,q.y+n2*.05);
    else { float r = length((q.zy-vec2(-.045,.178))*vec2(1.,1.55))+n1*.052; st = bars(r*21.+.35+n2*.5,.42)*smoothstep(.12,.15,q.y); }
    st *= body; 
    st = max(st, body*smoothstep(.0135,.006,q.x+n2*.008)*smoothstep(.2,.215,p.y));
  }
  st = max(st, legs*bars(p.y*52.+n1*2.6+p.z*8.,.6)*.8*step(uCoat.x,3.5)*smoothstep(.022,.04,p.y));
  st = max(st, tail*(bars(p.z*26.+n1*.7,.42)*.92 + smoothstep(-.405,-.42,p.z)));
  // face: brow M, lateral canthus line, cheek stripes
  vec3 hd = headLocal(p); float eyeD = eyeDist(hd); hd.z = longZ(hd.z); float hx=abs(hd.x);
  float crown = smoothstep(.018,.026,hd.y)*step(hd.z,.058);
  float face = crown*bars(hx*105.+.52+(hd.z-.03)*14.*step(.004,hx)+n2*.5,.55)*.9;
  face = max(face, smoothstep(.0042,.0018,abs(hd.y-.0075-(.036-hd.z)*-.12+n2*.003))*smoothstep(.042,.036,hd.z)*smoothstep(.0,.008,hd.z)*.95);
  face = max(face, smoothstep(.0036,.0015,abs(hd.y+.0055+(.036-hd.z)*.35+n2*.004))*smoothstep(.05,.04,hd.z)*smoothstep(.0,.01,hd.z)*.75);
  st = max(st, head*face);
  st *= mix(1., .35, step(2.5,uCoat.x)*body);
  float vent = smoothstep(.02,-.02,q.y-.137+n1*.03)*body + legs*smoothstep(.02,.0,q.x-.028)*.5 + head*smoothstep(-.004,-.013,hd.y)*.8 + head*smoothstep(.054,.066,hd.z)*smoothstep(.004,-.004,hd.y)*.8;
  vec3 ag = mix(uBase*.62, uBand, smoothstep(.45,.72,h)*(1.-smoothstep(.86,.99,h)));   // banded agouti hair
  ag = mix(ag, uBase*.8, smoothstep(.9,1.,h)*.5); ag = mix(ag, uBand*1.12, clamp(vent,0.,1.)*.62);
  // pale spectacles round the eyes
  float spec = smoothstep(.0185,.0165,eyeD)*head*smoothstep(-.004,.004,abs(hd.y-.0084)-.002); ag = mix(ag,uBand*1.2,spec*.6);
  vec3 col = mix(uBase*mix(.85,1.1,h), ag, uCoat.y);
  col = mix(col, uStripe, clamp(st,0.,1.)*mix(.35,.93,uCoat.y));
  if (uCoat.w > .5) { float t=smoothstep(.02,.07,n1+n2*.8+.02); vec3 o=mix(uAlt*.75,uAlt*1.35,smoothstep(.3,.8,h)); col=mix(col,mix(o,o*.55,st*.7),t); }
  if (uPoint > .5) { float pt = clamp(tail+legs*smoothstep(.1,.04,p.y)+head*smoothstep(.034,.052,hd.z)+smoothstep(.036,.05,hd.y)*head,0.,1.); col=mix(col,uStripe*1.2,pt*.92); }
  // white spotting spreads up from paws, belly, chest and muzzle, as neural-crest melanoblasts fall short
  float hgt = mix(p.y/.235, .84+hd.y*13.+hx*9.-smoothstep(.05,.07,hd.z)*.18-smoothstep(.007,.001,hx-max(0.,.012-hd.y)*.5)*.26*smoothstep(.03,.05,hd.z)*smoothstep(-.004,.002,hd.y), head); hgt=mix(hgt,.95+(-p.z-.17)*-1.6,tail);
  hgt -= .3*smoothstep(.09,.15,p.z)*(1.-head)*smoothstep(.215,.18,p.y);
  whiteMask = uCoat.z<.02?0.:smoothstep(.02,-.02,hgt+n1*.34*(1.-head*.75)+n2*.08*(1.-head)-uCoat.z*1.12);
  col = mix(col, vec3(.70,.68,.64)*mix(.85,1.,h), whiteMask);
  return col*(.9+.2*rnd);
}
`;

const FRAG_LIGHT = /* glsl */`
varying vec3 vViewPosition;
struct LambertMaterial { vec3 diffuseColor; float specularStrength; };
vec3 gTan; float gOcc, gSpec, gH, gBare, gRnd;
void RE_Direct_Fur(const in IncidentLight l, const in vec3 gp, const in vec3 N, const in vec3 V, const in vec3 cc, const in LambertMaterial m, inout ReflectedLight r){
  float nl = dot(N,l.direction);
  float tl = dot(gTan,l.direction), tv = dot(gTan,V);
  float sinTL = sqrt(max(0.,1.-tl*tl)), sinTV = sqrt(max(0.,1.-tv*tv));
  float wrap = clamp((nl+.38)/1.38,0.,1.);
  float dif = mix(wrap*mix(.55,1.,sinTL), max(nl,0.), gBare);
  // Primary lobe is uncoloured and shifted to the tip; secondary is tinted and shifted to the root.
  float cosD = max(0., sinTL*sinTV - tl*tv);
  float s1 = pow(max(0.,sinTL*sinTV-(tl+.09)*(tv)+0.), 46.), s2 = pow(cosD, 13.);
  float gate = smoothstep(-.12,.35,nl);
  float back = pow(max(0.,dot(-V,l.direction)),3.)*(1.-abs(dot(N,V)))*gH;
  vec3 spec = (vec3(.014)*s1*(.5+gRnd)+m.diffuseColor*.10*s2)*gate*gSpec*(1.-gBare);
  r.directDiffuse += l.color*gOcc*(dif*BRDF_Lambert(m.diffuseColor) + spec + back*(m.diffuseColor*.22+.02)*(1.-gBare));
}
void RE_IndirectDiffuse_Fur(const in vec3 irr, const in vec3 gp, const in vec3 N, const in vec3 V, const in vec3 cc, const in LambertMaterial m, inout ReflectedLight r){
  float rim = pow(1.-abs(dot(N,V)),3.)*gH*.35*(1.-gBare);
  r.indirectDiffuse += irr*gOcc*BRDF_Lambert(m.diffuseColor)*(1.+rim);
}
#define RE_Direct RE_Direct_Fur
#define RE_IndirectDiffuse RE_IndirectDiffuse_Fur
`;

const FRAG_MAIN = /* glsl */`
  float h = vShell.x; float bare = vRest.y<.03 ? vFurData.y*(1.-smoothstep(.0035,.006,vRest.y)) : vFurData.y, innerEar = vFurData.z, whiteMask; float alpha = 1.;
  float scar = 0.;
  for (int i=0;i<${MAX_SCARS};i++) if (uScars[i].w>0.) { vec3 d=vRest-uScars[i].xyz; float a=abs(d.z*.8+d.y*.6), b=abs(d.y*.8-d.z*.6); float three=abs(fract(a/.0052)-.5); scar=max(scar, smoothstep(.34,.2,three)*smoothstep(.0085,.006,a)*smoothstep(uScars[i].w,uScars[i].w*.6,b)*step(abs(d.x),.03)); }
  #ifdef STRANDS
    float rnd = vShell.y; vec3 col;
    #ifdef HAS_WHISKER
    if (vFurData.w > 1.5) { col = vec3(.88,.86,.82); }
    else
    #endif
    col = mix(coatColor(vRest,.42+h*.26,rnd,whiteMask),coatColor(vRest,.55,.5,whiteMask),.45)*mix(.84,.98,h);
    if (scar>.3) discard;
    gOcc = mix(.6,1.,h);
  #else
    vec4 strand = texture(uStrands, vRest*STRAND_FREQ);
    float clump = texture(uStrands, vRest*17.).a;
    float rnd = strand.b;
    float len = clamp((.52+.48*strand.g)*mix(.78,1.15,clump),0.,1.);
    float density = mix(1., .34, innerEar);
    float thick = mix(.0, .66, h/len);                       // each hair tapers toward its tip
    if (h > .001) {
      float a = strand.r - thick*mix(1.,.86,uWet) - (1.-density)*.35;
      float w = max(fwidth(strand.r)*.9,.02);
      alpha = clamp(a/w+.5,0.,1.)*step(h,len);
      alpha *= step(.0009,vShell.y)*(1.-smoothstep(.2,.6,bare))*(1.-scar);
      if (alpha < .12) discard;
    }
    vec3 col = coatColor(vRest,h,rnd,whiteMask);
    float deep = mix(mix(.8,.34,smoothstep(.003,.012,vShell.y)),1.,smoothstep(0.,.85,h));            // light lost on the way down to the skin
    gOcc = mix(deep, 1., max(bare,innerEar*.6));
    vec3 skin = mix(uPad, uNose, step(${HZ.toFixed(4)},vRest.z));
    vec3 hd = headLocal(vRest); float eyeD=eyeDist(hd); hd.z=longZ(hd.z);
    float mouth = step(hd.z,.077)*step(.02,hd.z)*step(hd.y,-.006)*step(abs(hd.x),.0125); skin = mix(skin, vec3(.42,.13,.12), mouth);
    float eye = smoothstep(.0156,.0142,eyeD); skin = mix(skin, vec3(.016,.013,.012), eye);
    col = mix(col, skin, smoothstep(.15,.6,bare));
    if (h < .3) col = mix(col, vec3(.34,.17,.14), innerEar*.9);
    if (h < .3) col = mix(col, vec3(.40,.07,.06), scar);
  #endif
  gOcc *= mix(.45,1.,vFurData.w>1.5?1.:vFurData.w);
  gH = h; gBare = smoothstep(.2,.7,bare); gRnd = rnd; gSpec = mix(1.,2.4,uWet);
  col *= mix(1.,.55,uWet*(1.-gBare));
  diffuseColor = vec4(col, alpha);
`;

export function furMaterial(u: FurUniforms, shells: number, strands: boolean, a2c: boolean, freq = 150): THREE.MeshLambertMaterial {
  const m = new THREE.MeshLambertMaterial({ side: strands ? THREE.DoubleSide : THREE.FrontSide });
  m.alphaToCoverage = a2c && !strands;
  m.defines = strands ? { STRANDS: 1, HAS_WHISKER: 1 } : { STRAND_FREQ: `float(${freq.toFixed(1)})` };
  m.onBeforeCompile = (s) => {
    Object.assign(s.uniforms, u, furGlobals, { uShells: { value: shells } });
    s.vertexShader = s.vertexShader
      .replace('#include <skinning_pars_vertex>', '#include <skinning_pars_vertex>\n' + VERT_PARS)
      .replace('#include <beginnormal_vertex>', VERT_NORMAL)
      .replace('#include <skinnormal_vertex>', VERT_SKIN + '\nobjectNormal = normalize(mat3(sm)*objectNormal);')
      .replace('#include <skinning_vertex>', VERT_POS);
    s.fragmentShader = s.fragmentShader
      .replace('#include <common>', '#include <common>\n' + COAT_GLSL)
      .replace('#include <lights_lambert_pars_fragment>', FRAG_LIGHT)
      .replace('#include <color_fragment>', FRAG_MAIN)
      .replace('#include <normal_fragment_begin>', `#include <normal_fragment_begin>
        gTan = normalize(vTan + normal*(gRnd-.5)*.32);
        ${strands ? 'normal = normalize(vNormal);' : ''}`);
  };
  m.customProgramCacheKey = () => `fur${strands ? 1 : 0}${a2c ? 1 : 0}${freq}`;
  return m;
}
