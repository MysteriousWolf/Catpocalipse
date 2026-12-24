// Draws the coat: skin, undercoat shells and individual strands, all on the same simulated surface.
// PART_SKIN | PART_SHELL | PART_STRAND | PART_WHISKER | PART_HARD
import bevy_pbr::render::{mesh_view_bindings::view, view_transformations::position_world_to_clip};
import package::shaders::{
    common::{Skin, FLAG_SIM, curve, hash1, canon},
    bind::{cat, skin, strands, noise_t, noise_s},
    coat::{is_dog, ear_inside, paint, tuft, lies_down, along, nose, head_local, long_z, eye_dist},
    light::{Surf, light_surface, finish},
};

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec4<f32>,   // w: h, 0 root to 1 tip
    @location(1) nrm: vec4<f32>,     // w: across the strand, -1..1
    @location(2) tan: vec4<f32>,     // w: random per strand
    @location(3) col: vec4<f32>,     // w: occlusion
    @location(4) misc: vec4<f32>,    // depth in the coat, wetness, distance to the coat's outside, coverage
    @location(5) rest: vec4<f32>,    // w: pressed
    @location(6) fur: vec4<f32>,     // length, bare, inner ear, fluff
}

struct Root { pos: vec3<f32>, nrm: vec3<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>, len: f32, wet: f32, press: f32, fluff: f32, fur: vec4<f32> }

fn clip_away() -> vec4<f32> { return vec4(0.0, 0.0, -2.0, 1.0); }
fn pixel(P: vec3<f32>) -> f32 { return 2.0 * distance(P, view.world_position.xyz) / (view.clip_from_view[1][1] * view.viewport.w); }

/// Depth in the coat, 0 at its surface to 1 at the skin. Hair that lies flat has no height to measure, but it is not buried.
fn buried(up: f32, top: f32, len: f32, h: f32) -> f32 { return mix(saturate(0.85 - h), saturate(1.0 - up / top), smoothstep(0.1, 0.28, top / max(len, 1e-4))); }

/// How far a rest point is into a scar: x 1 inside, y sideways push for the hair around it.
fn scar_at(p: vec3<f32>) -> vec2<f32> {
    var o = vec2(0.0);
    for (var i = 0u; i < 6u; i++) {
        let s = cat.scars[i]; if (s.p.w <= 0.0) { continue; }
        let d = p - s.p.xyz; let t = clamp(dot(d, s.d.xyz), -s.p.w, s.p.w); let q = d - s.d.xyz * t;
        let w = s.d.w * sqrt(max(0.05, 1.0 - (t * t) / (s.p.w * s.p.w))) * (0.8 + 0.4 * textureSampleLevel(noise_t, noise_s, p * 21.0, 0.0).a);
        let r = length(q) / w;
        o.x = max(o.x, 1.0 - smoothstep(0.8, 1.15, r));
        o.y = max(o.y, 1.0 - smoothstep(1.0, 3.2, r));
    }
    return o;
}

@if(PART_STRAND) {
fn root_of(i: u32) -> Root {
    let s = strands[i]; let b = unpack2x16unorm(s.bary);
    let A = skin[s.ab & 0xffffu]; let B = skin[s.ab >> 16u]; let C = skin[s.c & 0xffffu];
    let w = vec3(1.0 - b.x - b.y, b.x, b.y);
    var o: Root;
    o.pos = A.pos * w.x + B.pos * w.y + C.pos * w.z;
    o.nrm = normalize(A.nrm * w.x + B.nrm * w.y + C.nrm * w.z);
    o.c1 = A.c1 * w.x + B.c1 * w.y + C.c1 * w.z; o.c2 = A.c2 * w.x + B.c2 * w.y + C.c2 * w.z; o.c3 = A.c3 * w.x + B.c3 * w.y + C.c3 * w.z;
    o.len = A.len * w.x + B.len * w.y + C.len * w.z; o.wet = A.wet * w.x + B.wet * w.y + C.wet * w.z;
    o.press = A.press * w.x + B.press * w.y + C.press * w.z; o.fluff = A.fluff * w.x + B.fluff * w.y + C.fluff * w.z;
    o.fur = unpack4x8unorm(A.fur) * w.x + unpack4x8unorm(B.fur) * w.y + unpack4x8unorm(C.fur) * w.z;
    return o;
}
struct Style { crimp: f32, wave: f32, len: f32, side: f32, lift: f32, phase: f32, clump: f32, lock: f32 }
fn at(R: Root, Q: Root, W: Root, B: vec3<f32>, s: Style, h: f32) -> vec3<f32> {
    var o = curve(R.c1, R.c2, R.c3, h) * s.len;
    let l = R.len * s.len;
    o += (B * s.side + R.nrm * s.lift) * (l * h * h) + (B * sin(h * (5.0 + s.crimp) + s.phase) + R.nrm * cos(h * (4.0 + s.crimp) + s.phase * 1.7)) * (l * s.wave * h);
    var x = R.pos + o;
    let k = h * sqrt(h);
    x = mix(x, Q.pos + curve(Q.c1, Q.c2, Q.c3, h) * s.len + o * 0.12, s.clump * k);
    if (s.lock > 0.0) { x = mix(x, W.pos + curve(W.c1, W.c2, W.c3, h) * s.len + o * 0.06, s.lock * k); }
    return x;
}

@vertex
fn vertex(@location(0) id: u32) -> Out {
    var o: Out; o.position = clip_away();
    let si = id >> 4u; let h = f32((id >> 1u) & 7u) / f32(constants::STRAND_SEGMENTS); let side = f32(id & 1u) * 2.0 - 1.0;
    let st = strands[si]; let rest = vec3(st.x, st.y, st.z);
    let R = root_of(si);
    let base = R.pos + cat.origin.xyz; let toV = normalize(view.world_position.xyz - base);
    if (dot(toV, R.nrm) < -0.5 || R.len < 0.0006) { return o; }             // hidden behind the body
    if (hash1(si * 3u + 1u) > R.fur.x * (1.0 - 0.3 * cat.dense[1].w) + 0.002) { return o; }
    let scar = scar_at(rest); if (scar.x > 0.35) { return o; }
    var hd = head_local(rest, cat.body, cat.face.w); hd.z = long_z(hd.z); let ns = nose(hd); if (ns.x > 0.4) { return o; }
    let r = unpack4x8unorm(st.seed); let r5 = hash1(si);
    let guard_ = step(0.86, r.x);
    let short = 1.0 - smoothstep(0.004, 0.011, R.len);
    let wet = R.wet; let F = normalize(R.c3 - R.nrm * dot(R.c3, R.nrm) + vec3(1e-6)); let B = normalize(cross(R.nrm, F));
    var s: Style;
    s.len = mix(mix(0.58, 1.02, r.x), mix(1.13, 1.0, cat.coat.white.w), guard_) * (1.0 - 0.62 * scar.y) * (1.0 - 0.04 * wet);
    s.side = (r.y - 0.5) * (0.26 + R.fluff * 0.4) * (1.0 - wet * 0.7) + scar.y * 0.5 * sign(r.y - 0.5);
    s.lift = (r.z - 0.42) * (0.13 + R.fluff * 0.22) * (1.0 - wet * 0.8);
    s.phase = r.w * 6.283; s.crimp = 7.0 * cat.dense[1].w;
    // Wire hair is bent and stands off in every direction.
    let wire = cat.dense[1].w; s.wave = 0.022 + wire * 0.13; s.side += (r.w - 0.5) * wire * 0.7; s.lift += (r.y - 0.2) * wire * 0.45;
    // Short hair of legs and chest shows in the outline.
    let low_ = short * (1.0 - smoothstep(0.17, 0.19, rest.z)); s.lift += low_ * r.y * 0.28; s.len *= 1.0 - wire * 0.35 * r5;
    let lk = hash1(st.clump * 9u + 4u); s.lift += (lk - 0.35) * wire * 0.5; s.side += (hash1(st.clump * 9u + 5u) - 0.5) * wire * 0.6;
    let Q = root_of(st.clump);
    var W = Q; s.lock = 0.0;
    let near = 1.0 - smoothstep(0.35, 0.9, distance(Q.pos, R.pos) / max(R.len, 0.001));
    s.clump = mix((0.06 + 0.34 * hash1(st.clump * 5u + 2u)) * (1.0 - R.fluff * 0.5) * (1.0 - guard_ * 0.6) + wire * 0.3, 0.95, smoothstep(0.1, 0.6, wet)) * near;
    if (wet > 0.15) { let up = strands[st.clump].clump; W = root_of(up); s.lock = 0.92 * smoothstep(0.15, 0.7, wet) * (1.0 - smoothstep(0.6, 1.3, distance(W.pos, R.pos) / max(R.len, 0.001))); }
    let x = at(R, Q, W, B, s, h) + cat.origin.xyz;
    let y = at(R, Q, W, B, s, h + 0.06) + cat.origin.xyz;
    let T = normalize(y - x);
    let px = pixel(x);
    let true_w = (0.000055 + R.len * 0.0046) * cat.fur.w * (1.0 + wire * 0.8) * mix(1.0, 0.8, r5) * (1.0 - 0.9 * pow(h, 2.0)) * mix(1.0, 0.6, wet);
    // Far below a pixel some hairs are left out and the rest made wider. Only gently: too few wide hairs look like spines.
    let keep = clamp(true_w / (px * 0.16), 0.5, 1.0);
    if (hash1(si * 5u + 2u) > keep) { return o; }
    let full = true_w / keep; let w = max(full, px * 0.55); let fine = smoothstep(0.1, 0.6, true_w / px);
    let across = normalize(cross(T, view.world_position.xyz - x));
    let P = x + across * (w * side);
    let top = max(dot(R.c2, R.nrm), dot(R.c3, R.nrm)) * 1.05 + 0.0004;
    let up = dot(x - base, R.nrm);
    o.position = position_world_to_clip(P);
    o.world = vec4(P, h);
    // Each lock leans its own way, which gives the coat its relief along the hair.
    o.nrm = vec4(normalize(R.nrm + B * ((lk - 0.5) * 0.55 * (1.0 - short * 0.4))), side); o.tan = vec4(T, r5);
    // Patterns are looked up a little off the root, so that their edges break up into hairs.
    let c = paint(rest + (vec3(r.y, r.z, r.w) - 0.5) * vec3(1.0, 1.0 + 1.4 * lies_down(canon(rest, cat.body)), 1.0) * (0.004 + 0.45 * R.len));
    let inner = smoothstep(0.3, 0.8, R.fur.z);
    let far_ = smoothstep(0.0028, 0.0009, px);          // what is smaller than a pixel would only be noise
    let tone = mix(0.9 + 0.2 * r5, 0.8 + 0.4 * r5, fine) * mix(1.0, 0.78, guard_ * (1.0 - c.white) * far_) * mix(1.0, mix(0.86 + 0.28 * lk, 1.0, c.white * 0.5), far_);
    o.col = vec4(mix(mix(c.under * 0.2 + c.band * 0.45 + c.tip * 0.35, along(c, h * mix(1.06, 0.82, r.w)), far_), select(c.band * 1.25, ear_inside(c), is_dog()), inner * 0.8) * tone * mix(mix(0.78, 0.9, c.white), 1.12, mix(0.55, tuft(rest), far_)) * mix(0.93, 1.0, fine) * (1.0 - 0.75 * ns.y), mix(0.62, 1.0, R.fur.w));
    // Rough coats are grizzled: pale hairs among the dark ones.
    o.col = vec4(mix(o.col.rgb, cat.coat.band.rgb * 0.75, step(0.7, r.z) * 0.6 * wire * smoothstep(0.2, 0.6, h) * (1.0 - inner)), o.col.w);
    o.misc = vec4(buried(up, top, R.len, h) * mix(1.0, 0.8, short), wet, max(top - up, 0.0), saturate(full / w));
    o.rest = vec4(rest, R.press); o.fur = vec4(R.len, R.fur.y, R.fur.z, R.fluff);
    return o;
}
}

@if(PART_SKIN || PART_SHELL) {
@vertex
fn vertex(@location(0) rest: vec3<f32>, @location(1) id: u32) -> Out {
    var o: Out;
    let s = skin[id & 0xffffu]; let h = f32(id >> 16u) / 65535.0; let f = unpack4x8unorm(s.fur);
    // The undercoat stays below the guard hairs; on the short coat of the face it is the coat.
    let reach = mix(1.0, select(0.85, 0.42, (cat.mode.x & FLAG_SIM) != 0u), smoothstep(0.003, 0.011, s.len));
    let x = s.pos + curve(s.c1, s.c2, s.c3, h * reach);
    let P = x + cat.origin.xyz;
    o.position = position_world_to_clip(P);
    o.world = vec4(P, h);
    o.nrm = vec4(s.nrm, 0.0);
    o.tan = vec4(normalize(curve(s.c1, s.c2, s.c3, h * reach + 0.08) - (x - s.pos) + s.nrm * 1e-6), 0.5);
    let top = max(dot(s.c2, s.nrm), dot(s.c3, s.nrm)) * 1.05 + 0.0004; let up = dot(x - s.pos, s.nrm);
    let short = 1.0 - smoothstep(0.004, 0.011, s.len);
    o.misc = vec4(buried(up, top, s.len, h) * mix(1.0, 0.8, short), s.wet, max(top - up, 0.0), 1.0);
    o.col = vec4(f.x, 0.0, 0.0, mix(0.62, 1.0, f.w));
    o.rest = vec4(rest, s.press); o.fur = vec4(s.len, f.y, f.z, s.fluff);
    return o;
}
}

@if(PART_WHISKER) {
@vertex
fn vertex(@location(0) id: u32) -> Out {
    var o: Out; o.position = clip_away(); let s = skin[id >> 8u]; let h = f32((id >> 1u) & 127u) / 7.0; let side = f32(id & 1u) * 2.0 - 1.0;
    let L = s.c2.x * cat.origin.w; let rnd = hash1(id >> 8u);
    let air = clamp(cat.wind.xyz - cat.shift.xyz / max(cat.shift.w, 1e-3) * -1.0, vec3(-8.0), vec3(8.0));
    let wob = air * (0.012 + 0.006 * sin(cat.wind.w * 23.0 + rnd * 40.0)) + vec3(0.0, -0.16 + rnd * 0.05, 0.0);
    let bend = s.nrm * (rnd * 0.1) + wob;
    let x = s.pos + (s.c1 * h + bend * h * h) * L + cat.origin.xyz;
    let T = normalize(s.c1 + bend * 2.0 * h);
    let tw = s.c2.y * cat.origin.w * (1.0 - h * 0.92); let w = max(tw, pixel(x) * 0.5);
    // Far below a pixel, whole whiskers go one by one; one that stays keeps an unbroken line instead of falling into dots.
    let seen = s.c2.y * cat.origin.w / (pixel(s.pos + cat.origin.xyz) * 0.5);
    if (rnd > smoothstep(0.08, 0.5, seen) * 1.02 - 0.01) { return o; }
    let P = x + normalize(cross(T, view.world_position.xyz - x)) * (w * side);
    o.position = position_world_to_clip(P); o.world = vec4(P, h);
    o.nrm = vec4(normalize(view.world_position.xyz - x - T * dot(view.world_position.xyz - x, T)), side); o.tan = vec4(T, rnd);
    o.col = vec4(mix(vec3(0.62, 0.59, 0.54), vec3(0.8, 0.78, 0.74), h) * mix(0.55, 1.0, smoothstep(0.1, 0.7, seen)), 1.0); o.misc = vec4(0.0, 0.0, 0.004, max(saturate(tw / w), 0.55 * smoothstep(0.7, 0.4, seen))); o.rest = vec4(0.0); o.fur = vec4(L, 0.0, 0.0, 0.0);
    return o;
}
}

@if(PART_HARD) {
@vertex
fn vertex(@location(0) rest: vec3<f32>, @location(1) id: u32) -> Out {
    var o: Out; let s = skin[id & 0xffffu]; let P = s.pos + cat.origin.xyz; let m = id >> 16u;
    o.position = position_world_to_clip(P); o.world = vec4(P, f32(m)); o.nrm = vec4(s.nrm, 0.0); o.tan = vec4(s.c1, 0.5);
    o.col = vec4(select(select(vec3(0.78, 0.72, 0.58), vec3(0.62, 0.22, 0.22), m == 1u), vec3(0.62, 0.52, 0.44), m == 2u), select(0.75, 1.0, m == 2u));
    if (m == 2u && is_dog()) { o.col = vec4(mix(vec3(0.045, 0.036, 0.03), vec3(0.2, 0.17, 0.14), cat.coat.band.w), 1.0); }
    o.misc = vec4(0.0); o.rest = vec4(rest, 0.0); o.fur = vec4(0.0);
    return o;
}
}

struct Cover { @location(0) color: vec4<f32>, @builtin(sample_mask) mask: u32 }
/// Which of the pixel's samples a see-through fragment fills. `who` picks the samples, so one hair keeps the same ones along
/// its length and stays a clean line; the pixel only decides how the count is rounded. Steadier than alpha to coverage,
/// where hairs of equal alpha all leave the same holes.
fn cover(alpha: f32, who: f32, at: vec2<f32>) -> u32 {
    let r = fract(52.9829189 * fract(dot(floor(at), vec2(0.06711056, 0.00583715)) + who * 3.7));
    @if(NO_MSAA) { return u32(alpha > r * 0.9 + 0.05); }
    @else {
        let n = u32(clamp(alpha * 4.0 + r, 0.0, 4.0)); let k = u32(who * 63.0) % 4u;
        let m = ((1u << n) - 1u) << k; return (m | (m >> 4u)) & 15u;
    }
}

fn hair_surf(i: Out, N: vec3<f32>, T: vec3<f32>, V: vec3<f32>, albedo: vec3<f32>, ao: f32) -> Surf {
    var s: Surf; let wet = i.misc.y;
    s.P = i.world.xyz; s.Sp = i.world.xyz + N * (i.misc.z + 0.0015); s.N = N; s.T = T; s.V = V;
    // Water between the hairs lets light further in: darker, more saturated, and glossier.
    s.albedo = mix(albedo, pow(albedo, vec3(1.3)) * 0.4, wet);
    s.fur = 1.0; s.depth = i.misc.x; s.rough = mix(0.5, 0.46, wet); s.spec = mix(0.9, 0.85, wet) * (1.0 - i.fur.w * 0.4);
    // Fur pressed flat: fewer pale tips stand up to catch light, and the lying hairs share one sheen.
    let flat_ = saturate(i.rest.w); s.albedo *= 1.0 - 0.3 * flat_; s.spec *= 1.0 + 0.6 * flat_; s.rough *= 1.0 - 0.15 * flat_;
    s.ao = ao; s.through = vec3(0.0); s.frag = i.position;
    return s;
}
/// Red light through the thin pinna.
fn ear_light(rest: vec3<f32>, inner: f32) -> f32 {
    let d = head_local(rest, cat.body, cat.face.w);
    return smoothstep(0.026, 0.04, d.y) * smoothstep(0.012, 0.018, abs(d.x)) * mix(0.55, 1.0, inner);
}

@if(PART_STRAND || PART_WHISKER)
@fragment
fn fragment(i: Out) -> Cover {
    let V = normalize(view.world_position.xyz - i.world.xyz); let T = normalize(i.tan.xyz); let N0 = normalize(i.nrm.xyz);
    let u = i.nrm.w; let h = i.world.w;
    // Coverage: thin hairs fade instead of turning into jagged pixels.
    let fade = 1.0 - smoothstep(0.72, 1.0, h) * 0.85;
    let edge = 1.0 - smoothstep(0.55, 1.0, abs(u)) * 0.6;
    let mask = cover(saturate(fade * edge * i.misc.w), i.tan.w, i.position.xy);
    if (mask == 0u) { discard; }
    @if(PART_STRAND)
    let root = smoothstep(0.02, 0.2, h);
    @else
    let root = 1.0;
    let N = normalize(N0 + cross(T, V) * u * 0.22);
    var s = hair_surf(i, N, normalize(T + N0 * (i.tan.w - 0.5) * 0.16), V, i.col.rgb, i.col.w * mix(0.6, 1.0, root));
    @if(PART_STRAND) { s.through = vec3(0.5, 0.12, 0.07) * ear_light(i.rest.xyz, i.fur.z) * 0.35; }
    return Cover(finish(light_surface(s), 1.0, i.world.xyz, i.position), mask);
}

@if(PART_SHELL)
@fragment
fn fragment(i: Out) -> Cover {
    let V = normalize(view.world_position.xyz - i.world.xyz); let N = normalize(i.nrm.xyz); let h = i.world.w;
    let len = i.fur.x; let short = 1.0 - smoothstep(0.004, 0.011, len);
    let px = max(length(dpdx(i.rest.xyz)), length(dpdy(i.rest.xyz)));
    // Cells are longer than the sideways step from one shell to the next, or lying hair would fall apart into beads.
    // Two scales are blended: a frequency that varied over the body would shear the pattern.
    let f1 = 270.0; let f2 = 400.0; let freq = mix(f1, f2, short);
    let q1 = i.rest.xyz * f1 * vec3(1.0, 0.7, 0.22); let q2 = i.rest.xyz * f2 * mix(vec3(1.0, 0.8, 0.4), vec3(1.0, 0.4, 0.8), lies_down(canon(i.rest.xyz, cat.body)));
    // On neck and legs the coat lies down rather than back, so the cells are stretched that way.
    let c0 = canon(i.rest.xyz, cat.body); let down = lies_down(c0);
    // Lock-sized unevenness keeps the undercoat from looking like felt.
    let lump = textureSampleLevel(noise_t, noise_s, i.rest.xyz * 26.0, 0.0).a;
    let lod1 = max(0.0, log2(px * f1 * 64.0) - 0.5); var lying = textureSampleLevel(noise_t, noise_s, q1, lod1);
    if (down > 0.01) { lying = mix(lying, textureSampleLevel(noise_t, noise_s, i.rest.xyz * f1 * vec3(1.0, 0.22, 0.7), lod1), down); }
    let hair = mix(lying, textureSampleLevel(noise_t, noise_s, q2, max(0.0, log2(px * f2 * 64.0) - 0.5)), short);
    var hd = head_local(i.rest.xyz, cat.body, cat.face.w); hd.z = long_z(hd.z); let ns = nose(hd);
    let bare = mix(smoothstep(0.2, 0.6, i.fur.y), ns.x, ns.z);
    let top = (0.5 + 0.5 * hair.g) * mix(0.93, 1.05, lump);
    let g = h / top;
    let scar = scar_at(i.rest.xyz).x;
    let w = max(px * freq * 6.0, 0.06);
    var a = saturate((hair.r - g * mix(0.6, 0.72, i.misc.y)) / w + 0.5) * (1.0 - smoothstep(0.85, 1.05, g));
    a *= step(hair.b, i.col.x + 0.002) * (1.0 - bare) * (1.0 - scar) * smoothstep(0.0004, 0.001, len) * (1.0 - smoothstep(0.15, 0.6, i.fur.z));
    let mask = cover(a, fract(h * 7.31 + hair.b), i.position.xy);
    if (mask == 0u) { discard; }
    // Each hair carries the colour of its own root, so markings have hairy edges.
    let c = paint(i.rest.xyz + (hair.gba * vec3(1.0, 1.0, 0.6) + vec3(0.0, 0.0, lump * 0.4) - 0.5) * (0.003 + 0.5 * len)); let tone = (0.86 + 0.28 * hair.b) * mix(mix(0.74, 0.9, c.white), 1.1, tuft(i.rest.xyz));
    let T = normalize(i.tan.xyz + (vec3(hair.b, hair.g, lump) - 0.5) * 0.5);
    var s = hair_surf(i, N, T, V, along(c, mix(0.12 + h * 0.5, h, short)) * tone, i.col.w * mix(0.75, 1.0, h));
    s.albedo *= 1.0 - 0.75 * ns.y; s.spec *= mix(0.7, 0.2, i.misc.y); s.rough = mix(0.62, 0.5, i.misc.y);
    s.through = vec3(0.5, 0.16, 0.1) * select(1.0, 0.35, is_dog()) * ear_light(i.rest.xyz, i.fur.z) * 0.5;
    return Cover(finish(light_surface(s), 1.0, i.world.xyz, i.position), mask);
}

@if(PART_SKIN)
@fragment
fn fragment(i: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let V = normalize(view.world_position.xyz - i.world.xyz); var N = normalize(i.nrm.xyz); let rest = i.rest.xyz;
    let c = canon(rest, cat.body); let paw = 1.0 - smoothstep(0.025, 0.035, c.y);
    var hd = head_local(rest, cat.body, cat.face.w); let ed = eye_dist(hd, cat.face, cat.body); hd.z = long_z(hd.z); let ns = nose(hd);
    let bare = mix(smoothstep(0.2, 0.6, i.fur.y * mix(1.0, 1.0 - smoothstep(0.0045, 0.0075, rest.y), paw)), ns.x, ns.z);
    let p = paint(rest); let inner = i.fur.z; let scar = scar_at(rest).x;
    var s: Surf;
    s.P = i.world.xyz; s.Sp = s.P + N * (i.misc.z + 0.001); s.V = V; s.T = normalize(i.tan.xyz);
    let pig = mix(vec3(0.2, 0.13, 0.11), vec3(0.62, 0.36, 0.3), p.white);
    let fine = textureSampleLevel(noise_t, noise_s, rest * 160.0, 0.0);
    // Under the coat: mostly the base of the hairs, some skin.
    let covered = mix(p.under * 0.8, mix(p.under, pig, 0.35), smoothstep(0.012, 0.002, i.fur.x) * 0.4);
    var leather = mix(cat.coat.pad.rgb, cat.coat.nose.rgb, step(0.17, rest.z));
    var mouth = smoothstep(0.077, 0.0755, hd.z) * step(0.02, hd.z) * smoothstep(-0.0055, -0.0075, hd.y) * smoothstep(0.013, 0.0115, abs(hd.x));
    if (is_dog()) {
        // Dark lips, pink further in.
        mouth = smoothstep(0.1, 0.098, hd.z) * step(0.04, hd.z) * smoothstep(0.0, -0.002, hd.y) * smoothstep(0.0068, 0.0052, abs(hd.x));
        leather = mix(leather, vec3(0.022, 0.018, 0.018), (1.0 - ns.x) * step(0.17, rest.z));
    }
    leather = mix(leather, vec3(0.4, 0.13, 0.12), mouth);
    leather = mix(leather, vec3(0.018, 0.014, 0.013), smoothstep(0.0168, 0.0152, ed));          // dark rims of the eyes
    var albedo = mix(covered, leather * (0.8 + 0.4 * fine.r), bare);
    let ear = ear_light(rest, inner);
    // Dark cats have dark skin, also inside the ears.
    let light_ = clamp(dot(cat.coat.base.rgb, vec3(0.33)) * 9.0, 0.12, 1.0); let dark = mix(light_, 1.0, p.white);
    albedo = mix(albedo, mix(vec3(0.5, 0.27, 0.22), pig, 0.35) * dark, inner * 0.85 * (1.0 - bare));
    // Deep in the shell it is dark; a few long hairs lie along it.
    if (is_dog()) { albedo = mix(albedo, ear_inside(p) * mix(0.4, 1.15, smoothstep(0.012, 0.06, hd.y)) * (0.7 + 0.6 * fine.r), inner * (1.0 - bare)); }
    albedo = mix(albedo, vec3(0.33, 0.17, 0.14) * (0.7 + 0.6 * fine.a), scar);
    // Leather is pebbled.
    let e = 0.0004; let f0 = textureSampleLevel(noise_t, noise_s, rest * 130.0, 0.0).r;
    let grad = vec3(textureSampleLevel(noise_t, noise_s, (rest + vec3(e, 0.0, 0.0)) * 130.0, 0.0).r, textureSampleLevel(noise_t, noise_s, (rest + vec3(0.0, e, 0.0)) * 130.0, 0.0).r, textureSampleLevel(noise_t, noise_s, (rest + vec3(0.0, 0.0, e)) * 130.0, 0.0).r) - f0;
    N = normalize(N + (grad - N * dot(grad, N)) * 0.55 * bare * (1.0 - mouth) * smoothstep(0.0165, 0.019, ed));
    let snout = bare * step(0.2, rest.z); albedo = mix(albedo, vec3(0.035, 0.012, 0.011), ns.y);
    if (!front && hd.z < 0.04) { N = -N; }      // crossed ear walls and folds of the neck are fur, not holes
    else if (!front) { return finish(albedo * 0.0, 1.0, i.world.xyz, i.position); }      // the dark inside of nostrils and mouth
    s.N = N; s.albedo = mix(albedo, albedo * 0.6, i.misc.y * (1.0 - bare)); s.fur = (1.0 - bare) * (1.0 - scar) * (1.0 - inner * 0.8); s.depth = i.misc.x * (1.0 - scar);
    s.rough = mix(0.62, 0.36, max(snout, mouth)); s.spec = mix(0.3, 1.0, max(bare, scar * 0.6)) * (1.0 - ns.y) * mix(0.35, 1.0, smoothstep(0.0165, 0.019, ed)) * select(1.0, 0.45, is_dog()); s.ao = i.col.w * mix(1.0, 0.75, inner);
    s.through = vec3(0.6, 0.2, 0.13) * ear * 0.5 * dark * select(1.0, 0.35, is_dog()); s.frag = i.position;
    return finish(light_surface(s), 1.0, i.world.xyz, i.position);
}

@if(PART_HARD)
@fragment
fn fragment(i: Out) -> @location(0) vec4<f32> {
    var s: Surf; s.P = i.world.xyz; s.Sp = s.P + normalize(i.nrm.xyz) * 0.001; s.N = normalize(i.nrm.xyz); s.T = s.N; s.V = normalize(view.world_position.xyz - s.P);
    s.albedo = i.col.rgb; s.fur = 0.0; s.depth = 0.0; s.rough = 0.3; s.spec = 1.0; s.ao = i.col.w; s.through = vec3(0.0); s.frag = i.position;
    return finish(light_surface(s), 1.0, i.world.xyz, i.position);
}
