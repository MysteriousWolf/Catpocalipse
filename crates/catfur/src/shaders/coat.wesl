// Coat colour from the rest pose. Patterns are anatomical: M on the brow, spinal line, ringed tail, barred legs.
import package::shaders::{common::canon, bind::{cat, noise_t, noise_s}};

/// Head-local metres before head scaling, with the shortened muzzle stretched back out.
fn head_local(p: vec3<f32>, body: vec4<f32>, scale: f32) -> vec3<f32> { return (p - vec3(0.0, body.z, body.w)) / scale; }
fn is_dog() -> bool { return cat.dense[1].z > 0.5; }
fn long_z(z: f32) -> f32 { return select(z, 0.045 + (z - 0.045) / 0.8, z > 0.045 && !is_dog()); }
/// Distance to the nearer eye on the scale of a cat's eye.
fn eye_dist(d: vec3<f32>, face: vec4<f32>, body: vec4<f32>) -> f32 { return length(vec3(abs(d.x), d.yz) - (face.xyz - vec3(0.0, body.z, body.w)) / face.w) * (0.0105 * face.w / cat.gaze.w); }

/// The nose from its anatomy, not from the mesh, whose triangles are larger than its outline. `d` is head-local, stretched.
/// x: leather, y: nostril or the groove below, z: 1 where this replaces the baked bare skin.
fn nose(d: vec3<f32>) -> vec3<f32> {
    let m = d * 1000.0; let x = abs(m.x);
    if (is_dog()) {
        let l = smoothstep(99.8, 101.2, m.z + max(0.0, m.y - 9.0) * 0.35) * smoothstep(2.0, 3.4, m.y);
        let q = vec2(x - 3.9, m.y - 8.0); let hole = 1.0 - smoothstep(1.0, 1.7, length(vec2(q.x * 0.7, q.y - q.x * 0.35)) + 0.3 * max(0.0, -q.x));
        let slit = (1.0 - smoothstep(0.15, 0.8, x)) * smoothstep(-6.0, -4.0, m.y) * (1.0 - smoothstep(4.0, 6.0, m.y));
        return vec3(l, max(hole * l, slit * 0.7), smoothstep(95.0, 96.0, m.z) * smoothstep(-1.0, 0.5, m.y)) * step(90.0, m.z);
    }
    let half_ = 1.9 + 3.6 * smoothstep(-2.6, 1.6, m.y) - 1.1 * smoothstep(2.6, 5.0, m.y);
    let leather = (1.0 - smoothstep(half_ - 0.35, half_ + 0.35, x)) * smoothstep(-3.1, -2.5, m.y) * (1.0 - smoothstep(4.0, 4.9, m.y + x * 0.12)) * smoothstep(77.5, 79.0, m.z);
    // A comma: round at the front, drawn out to the side.
    let q = vec2(x - 2.1, m.y - 1.1); let hole = 1.0 - smoothstep(0.85, 1.35, length(vec2(q.x * 0.75, q.y - q.x * 0.45)) + 0.35 * max(0.0, -q.x));
    let groove = (1.0 - smoothstep(0.1, 0.75, x)) * smoothstep(-11.5, -8.5, m.y) * (1.0 - smoothstep(-0.6, 0.6, m.y));
    return vec3(leather, max(hole * leather, groove * 0.75), smoothstep(74.0, 75.0, m.z) * smoothstep(-7.0, -6.0, m.y)) * step(70.0, m.z);
}

/// Hair gathers in small tufts at every length: 0 in the gaps, 1 on the crest. This is what still says fur when single hairs are too small to see.
fn tuft(at: vec3<f32>) -> f32 { let p = at * vec3(1.0, 0.8, 0.42); return smoothstep(0.08, 0.62, textureSampleLevel(noise_t, noise_s, p * 41.0, 0.0).r) * 0.65 + textureSampleLevel(noise_t, noise_s, p * 23.0, 0.0).a * 0.25 + 0.1; }

struct Paint {
    under: vec3<f32>,   // near the skin
    band: vec3<f32>,    // the pale band of an agouti hair
    tip: vec3<f32>,
    white: f32,
}

fn bars(x: f32, w: f32) -> f32 { let f = abs(fract(x) - 0.5) * 2.0; return smoothstep(w, w + 0.32, 1.0 - f); }

fn low(p: vec3<f32>) -> f32 { return textureSampleLevel(noise_t, noise_s, p, 0.0).a; }

/// Dogs: saddle, brindle, patches and sable, with an optional black mask.
fn paint_dog(rest: vec3<f32>) -> Paint {
    let p = canon(rest, cat.body); let q = vec3(abs(p.x), p.yz); let d = head_local(rest, cat.body, cat.face.w); let seed = cat.coat.pad.w;
    let sd = vec3(seed * 3.1, seed * 7.7, seed * 5.3) + vec3(sign(p.x + 1e-6) * 0.13, 0.0, 0.0);
    let n1 = low(p * 2.1 + sd) - 0.5; let n2 = low(p * 6.3 + sd.zxy) - 0.5; let n3 = low(p * 71.0) - 0.5;
    let kind = cat.coat.base.w; let white = cat.coat.band.w;
    let head = smoothstep(0.165, 0.195, p.z); let tail = 1.0 - smoothstep(-0.19, -0.165, p.z); let legs = (1.0 - smoothstep(0.1, 0.14, p.y)) * (1.0 - head) * (1.0 - tail);
    let base = cat.coat.base.rgb; let dark = cat.coat.stripe.rgb; let tan = cat.coat.band.rgb; let mottled = 1.0 + n1 * 0.3 + n2 * 0.18 + n3 * 0.05;
    var st = 0.0; var pale = 0.0;
    // Where a dog is pale: muzzle side, spots over the eyes, throat, chest, inside and lower legs, under the tail.
    let brow = smoothstep(0.0062, 0.0036, length(vec3(abs(d.x) - 0.0125, d.y - 0.0275, (d.z - 0.052) * 0.6)));
    let under = head * max(brow, smoothstep(0.009, 0.002, d.y + n2 * 0.006) * smoothstep(0.005, 0.03, d.z)) + (1.0 - head) * (1.0 - tail) * smoothstep(0.155, 0.125, p.y + n1 * 0.05 - smoothstep(0.09, 0.13, p.z) * 0.02);
    if (kind > 3.5 && kind < 4.5) { st = clamp(1.0 - under * 1.15, 0.0, 1.0); }
    else if (kind > 4.5 && kind < 5.5) { // Thin broken streaks that run down the ribs, not closed rings.
        let streak = low(vec3(q.x * 9.0, q.y * 4.5, q.z * 34.0) + sd); let gaps = low(p * 13.0 + sd.yzx);
        st = clamp(smoothstep(0.47, 0.6, streak + n3 * 0.14 + (gaps - 0.5) * 0.35) * 0.8 + 0.12, 0.0, 1.0) * mix(0.35, 1.0, smoothstep(0.04, 0.12, p.y)); pale = under * 0.3; }
    else if (kind > 6.5) { st = smoothstep(0.19, 0.235, p.y + n2 * 0.03) * 0.75 * (1.0 - head) + tail * 0.5; pale = under * 0.7; }
    else { pale = under * 0.25; }
    let mask = select(0.0, head * max(smoothstep(0.056, 0.07, d.z + n2 * 0.01), smoothstep(0.022, 0.017, eye_dist(d, cat.face, cat.body)) * 0.8), cat.coat.nose.w > 0.5);
    st = max(st, mask);
    var o: Paint;
    o.under = mix(base * 0.8, tan, pale) * mottled; o.band = mix(base, tan * 1.1, pale) * mottled; o.tip = mix(base * 1.04, tan * 1.2, pale) * mottled;
    if (kind > 3.5 && kind < 4.5) { o.under = tan * 0.8 * mottled; o.band = tan * mottled; o.tip = tan * 1.08 * mottled; }
    if (kind > 6.5) { o.tip = mix(o.tip, dark, 0.35 * (1.0 - pale)); }
    o.under = mix(o.under, mix(dark, base, 0.25), st); o.band = mix(o.band, dark * 1.15, st); o.tip = mix(o.tip, dark, st);
    var hgt = mix(p.y / 0.235, 0.85 + d.y * 9.0 + abs(d.x) * 11.0 - smoothstep(0.055, 0.09, d.z) * 0.35, head); hgt = mix(hgt, 0.95 + (-p.z - 0.17) * -2.4, tail);
    hgt -= 0.35 * smoothstep(0.09, 0.15, p.z) * (1.0 - head) * smoothstep(0.235, 0.18, p.y);
    o.white = select(smoothstep(0.05, -0.05, hgt + n3 * 0.1 + n1 * 0.4 - white * 1.12 + 0.03), 0.0, white < 0.02);
    if (kind > 5.5 && kind < 6.5) { o.white = max(o.white * 0.0, 1.0 - smoothstep(-0.02, 0.03, n1 + n2 * 0.25 + head * 0.22 * smoothstep(0.004, 0.014, abs(d.x)) - white * 0.25 + 0.06)); }
    let w = cat.coat.white.rgb;
    o.under = mix(o.under, w * 0.93, o.white); o.band = mix(o.band, w, o.white); o.tip = mix(o.tip, w, o.white);
    return o;
}

fn paint(rest: vec3<f32>) -> Paint {
    if (is_dog()) { return paint_dog(rest); }
    let p = canon(rest, cat.body);
    let pattern = cat.coat.base.w; let tabby = cat.coat.stripe.w; let white = cat.coat.band.w; let seed = cat.coat.pad.w;
    let side = sign(p.x + 1e-6); let q = vec3(abs(p.x), p.yz);
    let sd = vec3(seed * 3.1, seed * 7.7, seed * 5.3) + vec3(side * 0.13, 0.0, 0.0);
    let n1 = low(p * 2.1 + sd) - 0.5; let n2 = low(p * 6.3 + sd.zxy) - 0.5; let n3 = low(p * 71.0) - 0.5;
    let head = smoothstep(0.181, 0.199, p.z + max(0.0, p.y - 0.25) * 0.35); let tail = 1.0 - smoothstep(-0.19, -0.165, p.z);
    let legs = (1.0 - smoothstep(0.105, 0.135, p.y)) * (1.0 - head) * (1.0 - tail);
    let body = (1.0 - head) * (1.0 - tail) * (1.0 - legs);
    var st = 0.0;
    if (pattern > 0.5 && pattern < 2.5) {
        if (pattern < 1.5) { st = bars(q.z * 33.0 + n1 * 4.4 + q.y * 6.0 + n2 * 1.6, 0.5 + n2 * 0.3) * smoothstep(0.13, 0.165, q.y + n2 * 0.05) * (1.0 - 0.7 * smoothstep(0.075, 0.12, q.z) * smoothstep(0.235, 0.19, q.y)); }
        else { let r = length((q.zy - vec2(-0.045, 0.178)) * vec2(1.0, 1.55)) + n1 * 0.052; st = bars(r * 21.0 + 0.35 + n2 * 0.5, 0.42) * smoothstep(0.12, 0.15, q.y); }
        st *= body;
        st = max(st, body * smoothstep(0.0135, 0.006, q.x + n2 * 0.008) * smoothstep(0.2, 0.215, p.y));
    }
    st = max(st, legs * bars(p.y * 52.0 + n1 * 2.6 + p.z * 8.0, 0.6) * 0.8 * smoothstep(0.022, 0.04, p.y));
    st = max(st, tail * (bars(p.z * 26.0 + n1 * 0.7, 0.42) * 0.92 + smoothstep(-0.405, -0.42, p.z)));
    // Face: brow M, the line from the outer corner of the eye, cheek stripe.
    var hd = head_local(rest, cat.body, cat.face.w); let ed = eye_dist(hd, cat.face, cat.body); hd.z = long_z(hd.z); let hx = abs(hd.x);
    let crown = smoothstep(0.0165, 0.022, hd.y) * (1.0 - smoothstep(0.03, 0.036, hd.y + max(0.0, hx - 0.014) * 0.5)) * smoothstep(0.06, 0.054, hd.z);
    var face = crown * bars(hx * 105.0 + 0.52 + (hd.z - 0.03) * 14.0 * smoothstep(0.003, 0.005, hx) + n2 * 0.5, 0.55) * 0.9;
    face = max(face, smoothstep(0.0042, 0.0014, abs(hd.y - 0.0075 + (0.036 - hd.z) * 0.12 + n2 * 0.003)) * smoothstep(0.042, 0.036, hd.z) * smoothstep(0.0, 0.008, hd.z) * 0.95);
    face = max(face, smoothstep(0.0036, 0.0012, abs(hd.y + 0.0055 + (0.036 - hd.z) * 0.35 + n2 * 0.004)) * smoothstep(0.05, 0.04, hd.z) * smoothstep(0.0, 0.01, hd.z) * 0.75);
    st = max(st, head * face);
    st *= mix(1.0, 0.35, step(2.5, pattern) * body);
    let throat = smoothstep(0.085, 0.125, q.z) * smoothstep(0.235, 0.18, q.y) * (1.0 - legs) * (1.0 - tail);
    let vent = clamp(smoothstep(0.02, -0.02, q.y - 0.137 + n1 * 0.03) * body + throat * 0.55 * (1.0 - head) + legs * smoothstep(0.02, 0.0, q.x - 0.028) * 0.5 + head * smoothstep(-0.004, -0.013, hd.y) * 0.55 + head * smoothstep(0.054, 0.066, hd.z) * smoothstep(0.004, -0.004, hd.y) * 0.8, 0.0, 1.0);
    let base = cat.coat.base.rgb; let stripe = cat.coat.stripe.rgb; let band = cat.coat.band.rgb;
    let mottled = 1.0 + (n1 * 0.35 + n2 * 0.2);
    // The mask of a tabby is as dark as its back; only lips, chin and spectacles are pale.
    let ticked = 1.0 - 0.3 * head * tabby * (1.0 - vent);
    var o: Paint;
    o.under = mix(base * 0.8, base * 0.72, tabby);
    o.band = mix(base, band, tabby) * mottled * ticked;
    o.tip = mix(base * 1.08, mix(base, stripe, 0.45), tabby) * mottled * ticked;
    let pale = clamp(vent * 0.75 + smoothstep(0.018, 0.0165, ed) * head * 0.45, 0.0, 1.0) * max(tabby, 0.12);
    o.band = mix(o.band, band * 1.2, pale); o.tip = mix(o.tip, band * 1.12, pale); o.under = mix(o.under, band * 0.85, pale);
    let s = clamp(st, 0.0, 1.0) * mix(0.3, 0.95, tabby);
    o.under = mix(o.under, mix(stripe, base, 0.35), s); o.band = mix(o.band, stripe * 1.15, s); o.tip = mix(o.tip, stripe, s);
    if (cat.coat.alt.w > 0.5) {
        let k = smoothstep(0.02, 0.07, n1 + n2 * 0.8 + 0.02); let c = cat.coat.alt.rgb; let d = mix(1.0, 0.55, st * 0.7);
        o.under = mix(o.under, c * 0.8 * d, k); o.band = mix(o.band, c * 1.3 * d, k); o.tip = mix(o.tip, c * d, k);
    }
    if (cat.coat.nose.w > 0.5) {
        let k = clamp(tail + legs * smoothstep(0.1, 0.04, p.y) + head * smoothstep(0.034, 0.052, hd.z) + smoothstep(0.036, 0.05, hd.y) * head, 0.0, 1.0) * 0.92;
        o.under = mix(o.under, stripe * 1.3, k); o.band = mix(o.band, stripe * 1.25, k); o.tip = mix(o.tip, stripe, k);
    }
    // White spreads up from paws, belly, chest and muzzle, where the pigment cells arrive last.
    var hgt = mix(p.y / 0.235, 0.84 + hd.y * 13.0 + hx * 9.0 - smoothstep(0.05, 0.07, hd.z) * 0.18 - smoothstep(0.007, 0.001, hx - max(0.0, 0.012 - hd.y) * 0.5) * 0.26 * smoothstep(0.03, 0.05, hd.z) * smoothstep(-0.004, 0.002, hd.y), head);
    hgt = mix(hgt, 0.95 + (-p.z - 0.17) * -1.6, tail);
    hgt -= 0.3 * smoothstep(0.09, 0.15, p.z) * (1.0 - head) * smoothstep(0.215, 0.18, p.y);
    o.white = select(smoothstep(0.05, -0.05, hgt + n3 * 0.12 + n1 * 0.34 * (1.0 - head * 0.75) + n2 * 0.08 * (1.0 - head) - white * 1.12 + 0.03), 0.0, white < 0.02);
    let w = cat.coat.white.rgb;
    o.under = mix(o.under, w * 0.93, o.white); o.band = mix(o.band, w, o.white); o.tip = mix(o.tip, w, o.white);
    return o;
}
/// Colour along one hair.
fn along(o: Paint, h: f32) -> vec3<f32> {
    let a = mix(o.under, o.band, smoothstep(0.3, 0.62, h));
    return mix(a, o.tip, smoothstep(0.74, 0.92, h));
}
