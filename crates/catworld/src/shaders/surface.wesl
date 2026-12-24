// Everything solid or leafy. One shader, a few variants:
//   (none)  walls, roofs, wood, props      WINDY  bark and stems    LEAF  leaf cards
//   GRASS   blades drawn from patch meshes  GROUND terrain
// All derivatives are taken at the top of `fragment`: browsers refuse them inside branches.
import bevy_pbr::render::{
    mesh_functions, view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};
import super::common::{World, wind_at, bend, hash21, hash22, vnoise, fbm, luma, rain_ripples, MAX_CATS, TAU};

@if(!PREPASS_PIPELINE)
import bevy_pbr::render::{pbr_types, pbr_functions, mesh_types, forward_io::FragmentOutput};
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> world: World;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var col_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var nrm_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var tile_smp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var map_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var map_smp: sampler;

const BRICK: i32 = 0; const PLASTER: i32 = 1; const CLAY: i32 = 2; const WOOD: i32 = 3; const GRASSY: i32 = 4; const MOSS: i32 = 5; const SOIL: i32 = 6; const SETTS: i32 = 7; const ASPHALT: i32 = 8;
const BARK: i32 = 9; const BIRCH: i32 = 10; const LITTER: i32 = 15;
const GLASS: i32 = 20; const METAL: i32 = 21; const LAMP: i32 = 22; const ROOF: i32 = 23; const PAINT: i32 = 24; const FELT: i32 = 25; const FLAP: i32 = 26; const CAR: i32 = 27; const RUSTY: i32 = 28; const CARD: i32 = 29;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,   // layer, and wear (solid) or flexibility (plants)
    @location(4) color: vec4<f32>,  // tint, occlusion
}
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
    @location(4) color: vec4<f32>,
    @if(VISIBILITY_RANGE_DITHER)
    @location(5) @interpolate(flat) dither: i32,
}

fn map_uv(p: vec2<f32>) -> vec2<f32> { return (p - world.map.xy) * world.map.z; }
fn map_at(p: vec2<f32>, layer: i32) -> vec4<f32> { return textureSampleLevel(map_tex, map_smp, map_uv(p), layer, 0.); }
fn ground_y(m1: vec4<f32>) -> f32 { return m1.a * 5.1 - 1.; }

/// Sideways push from cats walking through (x, z) and how flat they press things (y).
fn cat_push(p: vec3<f32>, reach: f32) -> vec3<f32> {
    var o = vec3(0.);
    for (var i = 0u; i < MAX_CATS; i++) {
        let c = world.cats[i]; if (c.w <= 0.) { continue; }
        let d = p.xz - c.xz; let l = length(d); let r = c.w * reach; let up = 1. - smoothstep(c.w * 1.2, c.w * 2.6, abs(p.y - c.y));
        let k = (1. - smoothstep(r * .35, r, l)) * up; o += vec3(d.x / max(l, .02), 1., d.y / max(l, .02)) * vec3(k * c.w, k, k * c.w);
    }
    return o;
}

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out; let m = mesh_functions::get_world_from_local(v.instance); let t = world.time.x;
    var p = mesh_functions::mesh_position_local_to_world(m, vec4(v.position, 1.)).xyz;
    var n = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance);
    o.uv = v.uv; o.uv_b = v.uv_b; o.color = v.color;
@if(WINDY || LEAF) {
    let root = (m * vec4(0., 0., 0., 1.)).xyz; let flex = v.uv_b.y;
    // Slow sway of the whole plant, then branches, then each leaf.
    let w = wind_at(world.wind, t, vec3(root.x, 3., root.z)); let gust = length(w);
    let sway = w * flex * flex * .016 * (1. + .35 * sin(t * 1.7 + root.x));
    let lw = wind_at(world.wind, t, p); let ph = dot(p, vec3(2.1, 1.3, 1.7));
    p = bend(p, sway + lw * flex * .006 * sin(t * 2.6 + ph * .8), max(p.y - root.y, .3));
    @if(LEAF) {
        let c = fract(v.uv * 2. * .9995); let tip = 1. - c.y; let f = tip * min(gust, 9.) * .0045;
        p += vec3(sin(t * 7.3 + ph * 3.), .8 * sin(t * 9.1 + ph * 4.3), cos(t * 6.1 + ph * 3.7)) * f * (.4 + .6 * min(gust * .2, 1.));
        n = normalize(n + vec3(sin(t * 7.3 + ph * 3.), 0., cos(t * 6.1 + ph * 3.7)) * f * 6.);
        let q = cat_push(p, 2.0); p += vec3(q.x, -.03 * q.y, q.z) * min(.35 + tip, 1.) * .8;
    }
}
@if(GRASS) {
    // position: root x, height 0..1, root z; normal: side vector (x, z); uv: side -1..1, random height; uv_b: lean, random; color: hue, stiffness, fade in, fade out
    let root = (m * vec4(v.position.x, 0., v.position.z, 1.)).xyz; let s = v.position.y;
    let m0 = map_at(root.xz, 0); let m1 = map_at(root.xz, 1); let m2 = map_at(root.xz, 2); let rnd = v.uv_b.y; let mu = map_uv(root.xz);
    let dist = distance(root.xz, view.world_position.xz); let inside = step(0., min(mu.x, mu.y)) * step(max(mu.x, mu.y), 1.);
    var keep = smoothstep(rnd * .85, rnd * .85 + .15, m0.r) * inside; keep *= smoothstep(v.color.b - .8, v.color.b, dist) * (1. - smoothstep(v.color.a * .75, v.color.a, dist));
    let eye = distance(vec3(root.x, ground_y(m1) + .15, root.z), view.world_position); keep *= smoothstep(.20, .85, eye); // no stem right in front of the lens
    let push = cat_push(vec3(root.x, ground_y(m1), root.z), 1.9); let trod = max(m0.b * .85, push.y * .75);
    let hh = m0.g * .64 * v.uv.y * keep * mix(.72, 1.22, vnoise(root.xz * 1.9 + 60.)); let tall = smoothstep(.10, .3, m0.g * .64);
    let side = normalize((m * vec4(v.normal.x, 0., v.normal.y, 0.)).xyz); let face = normalize(vec3(-side.z, 0., side.x));
    let w = wind_at(world.wind, t, root); let flut = .5 * sin(t * 5.3 + rnd * 40. + root.x * 3.) * length(w) * .02;
    var lean = face.xz * v.uv_b.x + w * (.035 + .05 * tall) * (.6 + .5 * v.color.g) + side.xz * flut + push.xz * 7. + face.xz * trod * 1.3 * sign(rnd - .5);
    lean = lean / (1. + .55 * length(lean)); let droop = lean * s * mix(s, s * s, .35); let flat_ = 1. - .45 * dot(lean, lean) * s - .4 * trod * s;
    let width = mix(.0012, .0019, tall) * (.7 + .6 * v.color.g) * (1. + dist * .42) * (1. - .94 * s * s * s) * smoothstep(.02, .25, keep);
    p = root + vec3(droop.x, s * max(flat_, .12), droop.y) * hh + side * v.uv.x * width; p.y = ground_y(m1) - .004 + (p.y - root.y);
    n = normalize(face * .55 + side * v.uv.x * .55 + normalize(vec3(-lean.x * s * 1.6, 1., -lean.y * s * 1.6)) * .9);
    if (dot(n, view.world_position - p) < 0.) { n = normalize(reflect(n, face)); }
    let old = smoothstep(.55, 1., vnoise(root.xz * .9) + .35 * v.color.r - .1); let clump = vnoise(root.xz * 2.3 + 17.); let pick = fract(rnd * 57.31 + v.color.r * 13.7); let dead = step(.90 - .10 * tall, pick); var c = m2.rgb * m2.rgb * mix(vec3(.84, .92, .88), vec3(1.12, 1.06, .92), clump); c = mix(c, vec3(.30, .23, .10), old * .4 * (tall * .45 + .25)); c = mix(c, mix(vec3(.36, .27, .13), vec3(.20, .13, .06), v.color.r), dead * .85);
    c *= .72 + .55 * v.color.r; o.color = vec4(c, m1.g * mix(mix(.46, .72, smoothstep(.25, .02, m0.g)), 1., smoothstep(0., .75, s))); o.uv = vec2(v.uv.x, s); o.uv_b = vec2(rnd, tall);
}
    @if(VISIBILITY_RANGE_DITHER) { o.dither = mesh_functions::get_visibility_range_dither_level(v.instance, m[3]); }
    o.world_position = vec4(p, 1.); o.normal = n; o.clip = position_world_to_clip(p);
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) { o.clip.z = min(o.clip.z, 1.); }
    return o;
}

const CUT: f32 = .42;
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(i: Out) -> FragmentOutput {
    var o: FragmentOutput;
    @if(LEAF) { if (textureSample(col_tex, tile_smp, i.uv, i32(i.uv_b.x + .5)).a < CUT) { discard; } }
    @if(NORMAL_PREPASS) { o.normal = vec4(normalize(i.normal) * .5 + .5, 1.); }
    @if(MOTION_VECTOR_PREPASS) { o.motion_vector = vec2(0.); }
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) { o.frag_depth = i.clip.z; }
    return o;
}
@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(i: Out) { @if(LEAF) { if (textureSample(col_tex, tile_smp, i.uv, i32(i.uv_b.x + .5)).a < CUT) { discard; } } }

@if(!PREPASS_PIPELINE)
struct Tex { c: vec3<f32>, h: f32, n: vec2<f32>, r: f32, ao: f32 }
@if(!PREPASS_PIPELINE)
struct Surf { c: vec3<f32>, n: vec3<f32>, r: f32, ao: f32, spec: f32, metal: f32, em: vec3<f32>, thin: f32 }
@if(!PREPASS_PIPELINE)
var<private> DPX: vec3<f32>;
@if(!PREPASS_PIPELINE)
var<private> DPY: vec3<f32>;

@if(!PREPASS_PIPELINE)
fn tap(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, layer: i32) -> Tex {
    let a = textureSampleGrad(col_tex, tile_smp, uv, layer, dx, dy); let b = textureSampleGrad(nrm_tex, tile_smp, uv, layer, dx, dy); return Tex(a.rgb, a.a, b.xy * 2. - 1., b.z, b.a);
}
/// Stochastic tiling (after Heitz & Neyret and Mikkelsen): three random patches per point on a triangle grid, joined where the texture is high.
@if(!PREPASS_PIPELINE)
fn hex(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, layer: i32, turn: bool) -> Tex {
    if (world.time.y < .5) { return tap(uv, dx, dy, layer); }
    let s = mat2x2(1., 0., -.57735, 1.1547) * (uv * 1.7); let b = floor(s); let f = fract(s); let z = 1. - f.x - f.y;
    var w = vec3(z, f.y, f.x); var vs = array<vec2<f32>, 3>(b, b + vec2(0., 1.), b + vec2(1., 0.));
    if (z <= 0.) { w = vec3(-z, 1. - f.y, 1. - f.x); vs = array<vec2<f32>, 3>(b + 1., b + vec2(1., 0.), b + vec2(0., 1.)); }
    var k = pow(w, vec3(5.)); k /= k.x + k.y + k.z; var o = Tex(vec3(0.), 0., vec2(0.), 0., 0.); var sum = 0.;
    for (var i = 0; i < 3; i++) {
        if (k[i] < .02) { continue; }
        let r = hash22(vs[i] + 3.7); var a = 0.; if (turn) { a = r.x * TAU; }
        let c = cos(a); let q = sin(a); let rot = mat2x2(c, q, -q, c);
        let x = tap(rot * uv + r * 13., rot * dx, rot * dy, layer); let ww = k[i] * (.35 + x.h); sum += ww; o.c += x.c * ww; o.h += x.h * ww; o.n += (transpose(rot) * x.n) * ww; o.r += x.r * ww; o.ao += x.ao * ww;
    }
    let q = 1. / max(sum, 1e-4); return Tex(o.c * q, o.h * q, o.n * q, o.r * q, o.ao * q);
}
/// Real scanned courses in a new order: every course of the wall takes a random course of the scan and a random shift.
@if(!PREPASS_PIPELINE)
fn bricks(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Tex {
    let v = uv.y / .075; let row = floor(v); let r = hash22(vec2(row, 7.)); let src = 2. * floor(r.x * 6.) + abs(row % 2.); // keeps odd and even courses apart
    return tap(vec2(uv.x / .9 + floor(r.y * 5.) * .389, (src + fract(v)) / 12. + .012), dx / .9, dy / .9, BRICK);
}
@if(!PREPASS_PIPELINE)
fn frame(n: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> mat3x3<f32> {
    let a = cross(DPY, n); let b = cross(n, DPX); let t = a * dx.x + b * dy.x; let s = a * dx.y + b * dy.y;
    let k = 1. / sqrt(max(max(dot(t, t), dot(s, s)), 1e-20)); return mat3x3(t * k, s * k, n);
}

/// A room behind the glass, found by following the view ray into a box. No geometry needed.
/// uv: metres from the lower left of the opening; color: opening width, height, seed, lamp on.
@if(!PREPASS_PIPELINE)
fn room(i: Out, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let size = i.color.xy; let seed = i.color.z; let side = normalize(cross(vec3(0., 1., 0.), n)); let d = -v; let rd = vec3(dot(d, side), d.y, max(-dot(d, n), .02)); let ro = vec3(i.uv, 0.);
    let r1 = hash21(vec2(seed * 91., 3.)); let r2 = hash21(vec2(seed * 47., 9.)); let r3 = hash21(vec2(seed * 13., 5.));
    let lo = vec3(-.7 - r1, -.95, 0.); let hi = vec3(size.x + .6 + r2, size.y + .45, 2.6 + r3);
    let tx = (select(lo.x, hi.x, rd.x > 0.) - ro.x) / rd.x; let ty = (select(lo.y, hi.y, rd.y > 0.) - ro.y) / rd.y; let tz = hi.z / rd.z; let t = min(min(abs(tx), abs(ty)), tz); let q = ro + rd * t;
    let paper = mix(vec3(.62, .55, .42), mix(vec3(.38, .47, .42), vec3(.60, .40, .33), step(.5, r2)), step(.35, r1)); var c = paper;
    let lamp = vec3(mix(lo.x, hi.x, .3 + .4 * r3), hi.y - .35, 1.4); let lit = i.color.w * step(.35, r3 + .15) * world.ambient.w * (1. + luma(world.ambient.rgb) * 2.2);
    if (abs(ty) <= t + .001) { c = select(vec3(.30, .19, .11) * (.7 + .5 * hash21(vec2(floor(q.x * 7.), 2.))), vec3(.72, .70, .66), rd.y > 0.); }
    else if (tz <= t + .001) {
        c *= .9 + .1 * step(.5, fract(q.x * 6.)); let u = (q.xy - lo.xy) / (hi.xy - lo.xy);
        let pic = abs(u - vec2(.3 + .3 * r1, .66)) - vec2(.09, .10); if (max(pic.x, pic.y) < 0.) { c = select(mix(vec3(.2, .3, .35), vec3(.55, .45, .25), u.y * 3. - 1.6), vec3(.12, .08, .05), max(pic.x, pic.y) > -.018); }
        let door = abs(u.x - .82) - .10; if (door < 0. && u.y < .78) { c = vec3(.5, .47, .4) * select(1., .6, door > -.012); }
        let shelf = abs(u - vec2(.18, .34)) - vec2(.13, .24); if (max(shelf.x, shelf.y) < 0. && r2 > .4) { let b = floor(vec2(q.x * 26., q.y * 3.2)); c = mix(vec3(.16, .10, .06), vec3(hash21(b), hash21(b + 3.) * .7, hash21(b + 7.) * .6) * .5, step(.12, fract(q.y * 3.2))); }
        let sofa = max(abs(u.x - .5) - .22, u.y - .28); if (sofa < 0. && r2 <= .4) { c = mix(vec3(.22, .10, .08), vec3(.10, .16, .2), r1); }
    }
    let corner = (1. - .45 * exp(-3. * min(q.y - lo.y, hi.y - q.y))) * (1. - .35 * exp(-3. * min(q.x - lo.x, hi.x - q.x)));
    let day = world.ambient.rgb * .22 * exp(-q.z * .75); let dl = lamp - q; var e = (day + lit * vec3(9., 5.4, 2.5) / (1. + dot(dl, dl) * .7)) * c * corner;
    // Curtains hang just behind the pane and follow it sideways only a little.
    let cp = ro + rd * (.09 / rd.z); let edge = min(cp.x, size.x - cp.x) / size.x; let open = .10 + .16 * r1; let fold = .62 + .38 * sin(cp.x * 62. + 2. * sin(cp.y * 3. + seed * 30.));
    let cur = mix(vec3(.62, .56, .45), mix(vec3(.42, .13, .10), vec3(.17, .24, .30), step(.6, r3)), step(.4, r2)); let cl = world.ambient.rgb * .26 + lit * vec3(3., 1.7, .75);
    e = mix(e, cl * cur * fold, 1. - smoothstep(open, open + .012, edge + .02 * sin(cp.y * 2.4)));
    if (r1 > .55) { let net = (1. - smoothstep(size.y * .5, size.y * .5 + .02, cp.y)) * (.5 + .22 * sin(cp.x * 95.)); e = mix(e, (world.ambient.rgb * .30 + lit * vec3(2.8, 1.75, .9)) * .8, net); }
    else { let px = size.x * (.35 + .3 * r2); let pot = abs(cp.xy - vec2(px, .09)) - vec2(.055 + cp.y * .12, .09); if (max(pot.x, pot.y) < 0.) { e = cl * vec3(.45, .20, .11) * (.7 + 4. * (-pot.x)); }
        let lf = length((cp.xy - vec2(px, .27)) * vec2(1., .8)) + .035 * sin(atan2(cp.y - .24, cp.x - px) * 9. + seed * 9.); if (lf < .12) { e = cl * vec3(.08, .17, .04) * (.5 + 5. * lf); } }
    return e;
}

/// Dirt, moss and streaks, the same on every solid surface so that they belong together.
@if(!PREPASS_PIPELINE)
fn age(s0: Surf, p: vec3<f32>, wear: f32, soft: bool, h: f32, big: f32, m1: vec4<f32>, g: vec3<f32>) -> Surf {
    var s = s0; let up = p.y - ground_y(m1); let steep = 1. - abs(g.y);
    let n1 = vnoise(vec2(dot(p.xz, vec2(1.7, 1.1)), p.y * 1.4) * 2.3); let n2 = vnoise(vec2(p.x + p.z, p.y) * 9.);
    // Splashed soil at the foot of everything, higher where things are old.
    let splash = smoothstep(.10 + .34 * wear + .25 * n1, .0, up - .03 * n2) * steep; s.c = mix(s.c, s.c * vec3(.50, .42, .32) + vec3(.012, .009, .005), splash * .85); s.r = mix(s.r, .95, splash * .6);
    // Water runs down in streaks.
    let st = fbm(vec2(dot(p.xz, normalize(vec2(-g.z, g.x) + 1e-4)) * 7., p.y * .35), 3); s.c *= 1. - smoothstep(.46, .72, st) * steep * (.10 + .34 * wear);
    // Moss: damp places, that is upward or north faces (-z), feet of walls and shade.
    let damp = .50 * smoothstep(.35, .95, g.y) + .30 * smoothstep(.2, .9, -g.z) + .42 * smoothstep(.45, .0, up) + .34 * smoothstep(.75, .3, m1.g);
    let mo = smoothstep(.68, 1.02, damp * (.25 + .75 * wear) + .42 * n1 + .22 * big - .24 * h + .12 * n2 - .04);
    if (mo > .01 && soft) {
        let k = vec2(g.z, -g.x) / max(length(g.xz), .05); let top = abs(g.y) > .6;
        let uv = select(vec2(dot(p.xz, k), -p.y), p.xz, top); let dx = select(vec2(dot(DPX.xz, k), -DPX.y), DPX.xz, top); let dy = select(vec2(dot(DPY.xz, k), -DPY.y), DPY.xz, top);
        let m = tap(uv * .9, dx * .9, dy * .9, MOSS);
        s.c = mix(s.c, mix(vec3(luma(m.c)), m.c, .6) * vec3(.62, .66, .44) * (.6 + .5 * n2), mo); s.n = normalize(mix(s.n, g + (s.n - g) * .4 + vec3(m.n.x, 0., m.n.y) * .5, mo)); s.r = mix(s.r, .96, mo); s.ao *= mix(1., .85, mo);
    }
    return s;
}
/// Rain darkens porous surfaces and makes them glossy. High spots dry first.
@if(!PREPASS_PIPELINE)
fn wet(s0: Surf, g: vec3<f32>, p: vec3<f32>, porous: f32, shelter: f32, h: f32) -> Surf {
    var s = s0; let side = smoothstep(-.2, .8, dot(g.xz, -world.wind.xy)) * .5 + .35; let w = saturate(world.weather.y * mix(side, 1., saturate(g.y)) * 1.25 * shelter - (1. - world.weather.y) * h * .5);
    let l = luma(s.c); s.c = mix(s.c, mix(vec3(l), s.c, 1.25) * mix(.78, .48, porous), w); s.r = mix(s.r, mix(.16, .62, porous), w * .85);
    if (world.weather.x > .01 && g.y < .6) { // trickles on walls and trunks
        let q = vec2(dot(p.xz, vec2(-g.z, g.x)) * 26., p.y * 1.6 + world.time.x * .55); let d = vnoise(vec2(q.x + .8 * sin(p.y * 5.), q.y)) * vnoise(vec2(q.x * .5, q.y * .3 + 9.)); s.r = mix(s.r, .07, smoothstep(.34, .5, d) * w * world.weather.x);
    }
    return s;
}

@if(GROUND && !PREPASS_PIPELINE)
fn ground(p: vec3<f32>, g: vec3<f32>) -> Surf {
    let q = p.xz; let m0 = map_at(q, 0); let m1 = map_at(q, 1); let m2 = map_at(q, 2); let m3 = map_at(q, 3); let dx = DPX.xz; let dy = DPY.xz;
    let n1 = fbm(q * 1.3, 3); let n2 = vnoise(q * 6.); let far = smoothstep(4., 24., distance(p, view.world_position));
    var o = Surf(vec3(0.), g, 0., 0., .5, 0., vec3(0.), 0.); var sum = 0.; var h = 0.; var nt = vec2(0.);
    // Weights from the map, roughened, then the higher material wins.
    let jag = (n2 - .5) * .35 + (n1 - .45) * .5; let bare = smoothstep(.22, .74, m0.b + jag * .8 + (vnoise(q * 31.) - .5) * .30); let pond = smoothstep(.115, .02, p.y - world.time.z + (n2 - .5) * .05) * step(.001, world.time.w); let slab = m3.a;
    let soft = (1. - max(m3.b, m1.r)) * (1. - slab);
    var w = array<f32, 5>(m0.r * (1. - bare) * soft, (1. - m0.r) * .75 * (1. - bare) * soft, max(bare, pond) * soft, m3.b * (1. - slab), m1.r * (1. - slab));
    var ids = array<i32, 5>(GRASSY, MOSS, SOIL, SETTS, ASPHALT); var sc = array<f32, 5>(.8, .62, .9, .72, 1.);
    var tx: array<Tex, 5>; var top = 0.;
    for (var k = 0; k < 5; k++) {
        if (w[k] < .02) { continue; }
        if (k == 3) { tx[k] = tap(q * sc[k], dx * sc[k], dy * sc[k], ids[k]); tx[k].c *= .62 + .5 * n1; } else { tx[k] = hex(q * sc[k], dx * sc[k], dy * sc[k], ids[k], true); }
        top = max(top, w[k] + tx[k].h * .45);
    }
    for (var k = 0; k < 5; k++) {
        if (w[k] < .02) { continue; }
        let b = max(w[k] + tx[k].h * .45 - top + .16, 0.); var c = tx[k].c;
        if (k <= 1) { let clump = vnoise(q * 2.3 + 17.); let tint = m2.rgb * m2.rgb * mix(vec3(.84, .92, .88), vec3(1.12, 1.06, .92), clump); let grain = clamp(luma(c) / select(.06, .14, k == 0), .45, 1.7); let thatch = vec3(.125, .100, .058); c = mix(tint * mix(.34, .74, far), thatch * .55, saturate(.18 + .55 * (n2 - .35) + .5 * (1. - m0.r)) * (1. - .6 * far)) * mix(grain, 1., .55 + .3 * far); } else if (k == 2) { c *= mix(vec3(1.), vec3(.42, .40, .36), pond) * (.85 + .3 * n1); } else if (k == 4) { c = mix(vec3(.088, .086, .084), c, .40 * (1. - .6 * far)) * (.88 + .24 * n1); tx[k].n *= .45 * (1. - .7 * far); tx[k].ao = mix(1., tx[k].ao, .4); }
        sum += b; o.c += c * b; nt += tx[k].n * b; o.r += tx[k].r * b; o.ao += tx[k].ao * b; h += tx[k].h * b;
    }
    if (slab > .02) { // concrete flags, laid in a staggered bond
        let row = floor(q.y / .45); let u = vec2(q.x + .3 * abs(row % 2.) + hash21(vec2(row, 1.)) * .1, q.y); let id = vec2(floor(u.x / .6), row); let f = vec2(fract(u.x / .6) * .6, fract(q.y / .45) * .45); let e = min(min(f.x, .6 - f.x), min(f.y, .45 - f.y)) + (n2 - .5) * .006;
        let r = hash22(id + 5.); let t = tap(q * .85 + r * 7., dx * .85, dy * .85, PLASTER); let px = .5 * (length(dx) + length(dy)); let joint = (1. - smoothstep(.004, .012 + px, e)) * min(1., .009 / (px + .001)); let mt = tap(q * .9, dx * .9, dy * .9, MOSS);
        let b = max(slab + .5 - .4 * joint - top + .1, 0.) * step(.4, slab + jag * .3); var c = t.c * mix(vec3(.30, .285, .25), vec3(.41, .385, .335), r.x) * (.8 + .25 * n1); c = mix(c, mix(vec3(luma(mt.c)), mt.c, .55) * vec3(.46, .46, .36), max(joint, smoothstep(.62, .8, n1 + .22 * (1. - m1.g) + .12 * smoothstep(.05, .0, e))));
        let round = vec2(select(0., sign(f.x - .3), min(f.x, .6 - f.x) < .014), select(0., sign(f.y - .225), min(f.y, .45 - f.y) < .014)) * .35;
        sum += b; o.c += c * b; nt += (t.n * .8 + (r - .5) * .035 + round) * b; o.r += .86 * b; o.ao += (1. - .55 * joint) * b; h += (.7 - .5 * joint) * b;
    }
    let k = 1. / max(sum, 1e-4); o.c *= k; nt *= k; o.r *= k; o.ao = mix(1., o.ao * k, .6) * (.48 + .52 * m1.g); h *= k; o.c *= mix(1., .82 + .36 * n1, .8); o.c *= 1. - .62 * smoothstep(.12, .42, m0.g * .64) * m0.r; // tall grass shades its own foot
    // Puddles fill the hollows first.
    let open = 1. - step(.03, m3.r); let fillv = world.weather.z * 1.15; let pud = smoothstep(-.03, .05, fillv * (m1.b + .12 * (n1 - .45)) - .64 - .10 * slab - h * .10 * (1. - fillv * .5)) * (1. - m0.r * .75) * open; let film = saturate(world.weather.y * 1.2) * mix(.25, 1., open); let l = luma(o.c);
    o.c = mix(o.c, mix(vec3(l), o.c, 1.2) * .55, max(film, pud)); o.r = mix(o.r, .58, film * .8); o.r = mix(o.r, .035, pud); o.c = mix(o.c, o.c * vec3(.75, .72, .62), pud); o.spec = mix(.5, .38, pud);
    nt = mix(nt, vec2(0.), pud); if (pud > .05) { let near = 1. - smoothstep(5., 16., distance(p, view.world_position)); let fl = world.wind.xy * world.time.x * 1.4; nt += rain_ripples(q, world.time.x, world.weather.x) * .16 * pud * near + (vec2(vnoise(q * 9. - fl), vnoise(q * 9. + 40. - fl)) - .5) * .005 * world.wind.z * pud; }
    o.n = normalize(vec3(nt.x, 0., nt.y) * (1. - .4 * far) + g * sqrt(max(1. - dot(nt, nt), .05))); return o;
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(i: Out, @builtin(front_facing) front: bool) -> FragmentOutput {
    @if(VISIBILITY_RANGE_DITHER) { pbr_functions::visibility_range_dither(i.clip, i.dither); }
    let p = i.world_position.xyz; let v = normalize(view.world_position - p); let g = normalize(i.normal); let layer = i32(i.uv_b.x + .5); let dist = distance(p, view.world_position);
    DPX = dpdx(p); DPY = dpdy(p); let dx = dpdx(i.uv); let dy = dpdy(i.uv); let gw = fwidth(g);
    var s = Surf(vec3(.5), g, .8, i.color.a, .5, 0., vec3(0.), 0.); var coat = 0.;
@if(GROUND) { s = ground(p, g); let r = reflect(-v, s.n); if (r.y < .03) { s.n = normalize(normalize(vec3(r.x, .03, r.z)) + v); } } // wet ground must not mirror what is below it
@if(GRASS) {
    let w = world.weather.y; let rib = 1. - smoothstep(.0, .22, abs(i.uv.x)); let vein = .5 + .5 * cos(i.uv.x * 22.); let bro = smoothstep(.72, .95, i.uv.y + .35 * i.uv_b.x) * i.uv_b.y; s.c = mix(i.color.rgb, luma(i.color.rgb) * vec3(1.45, 1.05, .55), .55 * bro) * mix(mix(.50, .26, i.uv_b.y), 1.08, smoothstep(0., .75, i.uv.y)) * (1. + .22 * rib - .13 * vein * (1. - smoothstep(1.5, 5., dist))) * mix(1., .80, w); s.r = mix(mix(.75, .58, i.uv.y), .25, w); s.spec = mix(.16, .45, w); s.thin = mix(.35, .62, i.uv.y); s.n = normalize(g + vec3(0., .25, 0.));
}
@if(LEAF) {
    let a = textureSample(col_tex, tile_smp, i.uv, layer); let b = textureSample(nrm_tex, tile_smp, i.uv, layer); if (a.a < CUT || dist < .16 + .30 * hash21(floor(i.clip.xy))) { discard; }
    let fr = frame(g, dx, dy); let nt = b.xy * 2. - 1.; s.n = normalize(fr * vec3(nt * .75, 1.)); if (dot(s.n, v) < 0.) { s.n = normalize(s.n - 1.6 * dot(s.n, v) * v); }
    let hue = vnoise(p.xz * .7 + p.y * .5); s.c = a.rgb * i.color.rgb * mix(vec3(.94, .97, .95), vec3(1.08, 1.03, .88), hue); s.c = mix(vec3(luma(s.c)) * vec3(1.02, 1., .92), s.c, .88); s.r = b.z; s.ao = i.color.a * mix(.8, 1., b.a); s.thin = .44; s.spec = .26;
    if (!front && layer != LITTER) { s.c = mix(s.c, vec3(luma(s.c)) * vec3(.95, 1.05, .8), .35) * 1.25; s.r = .7; }
    let w = world.weather.y * smoothstep(-.2, .5, s.n.y); s.c *= mix(1., .82, w); s.r = mix(s.r, .16, w * .9); s.spec = mix(s.spec, .5, w);
}
@if(!GROUND && !GRASS && !LEAF) {
    let m1 = map_at(p.xz + g.xz * .12, 1); let m3 = map_at(p.xz + g.xz * .10, 3); let big = vnoise(p.xz * .31 + vec2(p.y * .27, 5.)); let wear = i.uv_b.y;
    let shelter = mix(.18, 1., smoothstep(-.25, .15, p.y - m3.r * 16.)); var h = .5; var porous = .8; let tint = i.color.rgb;
    if (layer == GLASS) {
        s.c = vec3(.012); s.em = room(i, g, v); s.r = .035 + .05 * smoothstep(.5, .8, fbm(i.uv * 3. + i.color.z * 9., 3)); s.spec = .55; let e = (vec2(vnoise(i.uv * 1.7 + i.color.z * 50.), vnoise(i.uv * 1.9 + 70.)) - .5) * .02; let sd = cross(vec3(0., 1., 0.), g); s.n = normalize(g + sd * e.x + vec3(0., e.y, 0.));
        s.ao = 1.; let rain = world.weather.x * shelter; if (rain > .02) { let q = i.uv * vec2(38., 24.); let c = floor(q); let r = hash22(c + i.color.z * 9.); let d = fract(q) - .2 - .6 * r; let drop = smoothstep(.22, .05, length(d * vec2(1., .75))) * step(r.x, rain * .8); s.n = normalize(s.n + (sd * d.x + vec3(0., d.y, 0.)) * drop * 3.); s.em *= 1. - .35 * drop; }
    } else if (layer == LAMP) { s.c = vec3(.75, .70, .6); s.r = .3; s.em = tint * world.ambient.w * (260. + luma(world.ambient.rgb) * 420.);
    } else if (layer == FLAP) { s.c = tint; s.r = .07; s.spec = .75;
    } else {
        var t: Tex; let fr = frame(g, dx, dy);
        if (layer == BRICK) { t = bricks(i.uv, dx, dy); s.c = mix(vec3(luma(t.c)), t.c, .92) * tint * (.82 + .36 * big); }
        else if (layer == WOOD || layer == PAINT) {
            t = tap(i.uv * .9, dx * .9, dy * .9, WOOD); let raw = t.c * 2. * mix(vec3(.23, .17, .115), vec3(.20, .19, .175), saturate(wear * 1.1 + .3 * big));
            if (layer == PAINT) { let up = p.y - ground_y(m1); let fine = vnoise(i.uv * vec2(38., 210.)) * .6 + vnoise(i.uv * vec2(95., 420.) + 5.) * .4; let patchy = vnoise(i.uv * vec2(5., 40.) + 9.); let foot = smoothstep(.16, .0, up) * .22; let px = length(dx) + length(dy); let sharp = .035 + min(px * 9., .25); let level = wear * .46 + foot + .34 * patchy * patchy + .30 * (1. - t.h) + .26 * fine; let chip = smoothstep(.86 - sharp, .86 + sharp, level); s.c = mix(tint * (.90 + .20 * t.c) * mix(vec3(1.), vec3(.80, .76, .66), wear * .6 * vnoise(i.uv * vec2(2.5, 16.) + 3.)), raw * .85, chip); t.r = mix(.42 + .3 * wear, t.r, chip); t.n *= mix(.30, 1., chip); t.ao = mix(1., t.ao, chip); porous = .25 + .5 * chip; }
            else { s.c = raw * tint; }
        }
        else if (layer == ROOF) { t = hex(i.uv * .9, dx * .9, dy * .9, CLAY, true); s.c = t.c * 2. * tint * (.78 + .44 * big); }
        else if (layer == FELT) { t = tap(i.uv, dx, dy, ASPHALT); s.c = t.c * tint; }
        else if (layer == CAR) {
            let up = p.y - ground_y(m1); let dust = saturate(smoothstep(.62, .12, up + .12 * big) * .30 + .05 * smoothstep(.6, 1., g.y) * big) * (.25 + .75 * wear); let spot = smoothstep(.80 - .10 * wear, .86, vnoise(i.uv * 21.) * .55 + vnoise(i.uv * 63. + 4.) * .25 + .30 * smoothstep(.5, .15, up)) * smoothstep(.35, .7, wear);
            t = Tex(vec3(.5), .5, vec2(0.), .5, 1.); s.c = mix(tint * .55, vec3(.13, .115, .095), dust * .7); s.c = mix(s.c, vec3(.10, .035, .013), spot); t.r = mix(mix(.42, .85, dust), .9, spot); coat = (1. - .8 * dust) * (1. - spot); s.spec = .15; porous = .05;
        }
        else if (layer == RUSTY) {
            let up = p.y - ground_y(m1); t = hex(i.uv * .8, dx * .8, dy * .8, PLASTER, true); let a = fbm(i.uv * vec2(2.2, 1.4) + big * 3., 4); let run = fbm(vec2(i.uv.x * 13., i.uv.y * .45), 3); let edge = smoothstep(.35, .0, up) + smoothstep(2.2, 2.6, up) * .6;
            let rust = smoothstep(.60, .72, a * .75 + run * .35 + edge * .22 + .16 * (t.h - .5) - .02); let halo = smoothstep(.46, .66, a * .75 + run * .35 + edge * .22); let grime = smoothstep(.42, .75, run) * .45 + .35 * smoothstep(.9, .0, up);
            let faded = mix(tint, vec3(luma(tint)) * 1.15, .22 + .2 * big) * (.85 + .3 * t.c.x); s.c = mix(faded * mix(vec3(1.), vec3(.78, .60, .42), halo * .7) * (1. - .55 * grime), mix(vec3(.055, .020, .010), vec3(.22, .085, .028), t.h * .6 + .5 * vnoise(i.uv * 55.) - .1), rust);
            t.r = mix(.48 + .2 * grime, .93, rust); t.n = t.n * mix(.2, 1.1, rust) + (vec2(vnoise(i.uv * 2.6 + 3.), vnoise(i.uv * 2.6 + 41.)) - .5) * .30; t.ao = mix(1., t.ao, rust); porous = .1 + .5 * rust;
        }
        else if (layer == CARD) {
            // Brown paper over corrugation: fibres, faint ribs that fade before they shimmer, scuffs and a soft foot.
            t = hex(i.uv * 1.6, dx * 1.6, dy * 1.6, PLASTER, true); let up = p.y - ground_y(m1); let px = length(dx) + length(dy);
            let near = smoothstep(.004, .0012, px); let rib = sin(i.uv.y * 1050.) * near; let fibre = vnoise(i.uv * vec2(60., 900.)) * near; let scuff = smoothstep(.62, .80, fbm(i.uv * vec2(9., 14.) + tint.x * 40., 3));
            s.c = tint * (.93 + .06 * rib + .07 * (fibre - .5) + .14 * (t.c.x - .5) + .10 * big); s.c = mix(s.c, tint * 1.25 + .02, scuff * .35); s.c *= mix(vec3(1.), vec3(.62, .55, .48), smoothstep(.07, .0, up - .03 * big));
            t.r = .82 + .1 * scuff; t.n = t.n * .22 + vec2(0., cos(i.uv.y * 1050.) * .10 * near) + (vec2(vnoise(i.uv * 5. + 3.), vnoise(i.uv * 5. + 41.)) - .5) * .22; t.ao = 1.; porous = .8;
        }
        else if (layer == METAL) { t = hex(i.uv * .5, dx * .5, dy * .5, PLASTER, true); s.c = tint * (.92 + .16 * (t.c.x - .5)); t.r = .42 + .25 * wear; t.n *= .15; t.ao = 1.; porous = .1; }
        else if (layer == BARK || layer == BIRCH) { t = tap(i.uv, dx, dy, layer); s.c = t.c * tint; t.n *= 1.25; }
        else { t = hex(i.uv * .85, dx * .85, dy * .85, layer, layer != CLAY); s.c = t.c * 2. * tint; if (layer == PLASTER) { s.c *= .90 + .2 * big; } }
        s.n = normalize(fr * vec3(t.n * mix(1., .45, smoothstep(6., 40., dist)), 1.)); s.r = t.r; s.ao = i.color.a * t.ao; h = t.h;
        var we = wear; @if(WINDY) { we = .55; }
        if (layer != CARD) { s = age(s, p, we, layer != METAL && layer != PAINT && layer != CAR && layer != RUSTY, h, big, m1, g); } s = wet(s, g, p, porous, shelter, h);
        s.ao *= mix(.30 + .7 * m1.g, 1., smoothstep(0., .55, p.y - ground_y(m1)));
    }
}
    let dull = smoothstep(.45, .95, world.weather.w); s.ao = pow(saturate(s.ao), 1. + .45 * dull);
    // Anti-sparkle: rougher where the shape changes a lot within a pixel, and with distance.
    s.r = sqrt(sqrt(saturate(pow(s.r, 4.) + min(.35 * dot(gw, gw), .18) + .02 * smoothstep(10., 60., dist))));
    var q = pbr_types::pbr_input_new(); q.material.base_color = vec4(s.c, 1.); q.material.perceptual_roughness = clamp(s.r, .035, 1.); q.material.metallic = s.metal; q.material.reflectance = vec3(s.spec); q.material.emissive = vec4(s.em, 1.);
    q.material.flags = pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT | pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_OPAQUE; q.material.diffuse_transmission = s.thin; q.material.thickness = .02;
    @if(STANDARD_MATERIAL_CLEARCOAT) { q.material.clearcoat = coat; q.material.clearcoat_perceptual_roughness = .06; q.clearcoat_N = select(-g, g, dot(g, v) >= 0.); }
    q.frag_coord = i.clip; q.world_position = i.world_position; q.world_normal = select(-g, g, dot(g, v) >= 0.); q.N = s.n; q.V = v; q.diffuse_occlusion = vec3(s.ao); q.specular_occlusion = saturate(pow(max(dot(s.n, v), 0.) + s.ao, 2.) - 1. + s.ao);
    q.flags = mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT | mesh_types::MESH_FLAGS_TRANSMITTED_SHADOW_RECEIVER_BIT;
    var o: FragmentOutput; o.color = pbr_functions::apply_pbr_lighting(q); o.color = pbr_functions::main_pass_post_lighting_processing(q, o.color);
    // A pixel that is not a number would grow into a black square in the blur.
    o.color = select(vec4(0., 0., 0., 1.), o.color, o.color.r + o.color.g + o.color.b >= 0.);
    return o;
}
