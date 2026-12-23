// Shared by every material of the world: the uniform block, wind, noise, ripples, sky.
// The Rust side of the block is `WorldUniform` in material.rs. Wind is mirrored in wind.rs, sky in sky.rs.
const TAU: f32 = 6.2831853;
const MAX_CATS: u32 = 16u;
const MAX_RIPPLES: u32 = 24u;

struct World {
    map: vec4<f32>,        // ground map: min x, min z, 1/size, size
    wind: vec4<f32>,       // direction x, z, speed m/s, gustiness 0..1
    weather: vec4<f32>,    // rain 0..1, surface wetness 0..1, puddle fill 0..1, cloud cover 0..1
    sun: vec4<f32>,        // direction to the sun, illuminance above the clouds (lux)
    moon: vec4<f32>,       // direction to the moon, brightness of the night sky (cd/m2)
    ambient: vec4<f32>,    // average sky radiance (cd/m2), lamps and windows lit 0..1
    water: vec4<f32>,      // pond centre x, z, half width, half length
    time: vec4<f32>,       // seconds, quality 0..2, water level y, pond depth
    cats: array<vec4<f32>, 16>,    // position, radius (0 = unused)
    ripples: array<vec4<f32>, 24>, // x, z, age in seconds, strength
}

fn hash21(p: vec2<f32>) -> f32 { var q = fract(vec3(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn hash22(p: vec2<f32>) -> vec2<f32> { var q = fract(vec3(p.xyx) * vec3(.1031, .1030, .0973)); q += dot(q, q.yzx + 33.33); return fract((q.xx + q.yz) * q.zy); }
fn vnoise(p: vec2<f32>) -> f32 { let i = floor(p); let f = fract(p); let u = f * f * (3. - 2. * f); return mix(mix(hash21(i), hash21(i + vec2(1., 0.)), u.x), mix(hash21(i + vec2(0., 1.)), hash21(i + vec2(1.)), u.x), u.y); }
fn fbm(p0: vec2<f32>, n: i32) -> f32 { var p = p0; var a = .5; var s = 0.; for (var i = 0; i < n; i++) { s += a * vnoise(p); p = mat2x2(1.6, 1.2, -1.2, 1.6) * p; a *= .5; } return s; }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(.2126, .7152, .0722)); }

/// Wind velocity (m/s, horizontal) at a point. Same numbers as `Wind::at` in wind.rs.
fn wind_at(w: vec4<f32>, t: f32, p: vec3<f32>) -> vec2<f32> {
    let d = w.xy; let along = dot(p.xz, d); let across = dot(p.xz, vec2(-d.y, d.x));
    let g = .5 + .30 * sin(along * .22 - t * .9 + 1.7 * sin(across * .13 + t * .21)) + .20 * sin(along * .61 - t * 2.1 + across * .27);
    let side = .35 * sin(along * .4 - t * 1.6 + across * .5) + .15 * sin(t * 3.7 + along * 1.3);
    let h = clamp(.45 + p.y * .12, .45, 1.);  // calmer near the ground
    return (d * mix(1., g * 1.7, w.w) + vec2(-d.y, d.x) * side * w.w * .6) * w.z * h;
}

/// Bends a plant point sideways while keeping its distance to the ground roughly constant.
fn bend(p: vec3<f32>, off: vec2<f32>, h: f32) -> vec3<f32> { let l2 = dot(off, off); return vec3(p.x + off.x, p.y - .5 * l2 / max(h, .05), p.z + off.y); }

/// Rings of raindrops on standing water: slope in x and z.
fn rain_ripples(p: vec2<f32>, t: f32, amount: f32) -> vec2<f32> {
    var s = vec2(0.);
    for (var k = 0; k < 3; k++) {
        let sc = 7. + f32(k) * 3.1; let q = p * sc + f32(k) * 17.3; let c = floor(q);
        for (var j = -1; j <= 1; j++) { for (var i = -1; i <= 1; i++) {
            let id = c + vec2(f32(i), f32(j)); let r = hash22(id + f32(k) * 7.); let period = .9 + r.x * .7; let tt = t / period + r.y; let cyc = floor(tt); let age = fract(tt);
            let o = hash22(id * 1.7 + cyc); if (hash21(id + cyc * 3.1) > amount) { continue; }
            let d = q - (id + o); let l = length(d); let w = (l - age * 1.1) * 14.; s += d / max(l, .02) * cos(w) * exp(-w * w * .12) * (1. - age) * (1. - age);
        } }
    }
    return s;
}

// --- Sky: single scattering through an exponential atmosphere, plus a soft term for the rest ---
const RAY: vec3<f32> = vec3(5.8e-6, 13.5e-6, 33.1e-6);
const OZO: vec3<f32> = vec3(.65e-6, 1.881e-6, .085e-6);
fn airmass(mu: f32) -> f32 { let m = max(mu, -.05); return 1. / (m + .15 * pow(max(93.885 - degrees(acos(clamp(m, -1., 1.))), .5), -1.253)); }
fn transmittance(h: f32, mu: f32, mie: f32) -> vec3<f32> { let a = airmass(mu); return exp(-(RAY * 8000. * exp(-h / 8000.) * a + vec3(mie * 1.1 * 1200. * exp(-h / 1200.) * a) + OZO * 25000. * min(a, 12.) * .6)); }
fn sky_clear(dir: vec3<f32>, sun: vec3<f32>, mie: f32) -> vec3<f32> {
    let mu = max(dir.y, .012); let c = dot(dir, sun); let L = 8000. * 3.2 * min(airmass(mu), 14.); let n = 10; var sum = vec3(0.);
    let pr = .0597 * (1. + c * c); let g = .78; let pm = .1194 * (1. - g * g) * (1. + c * c) / ((2. + g * g) * pow(max(1. + g * g - 2. * g * c, 1e-3), 1.5));
    var od = vec3(0.); var prev = 0.; let below = smoothstep(-.26, .02, sun.y);
    for (var i = 0; i < n; i++) {
        let f = (f32(i) + .5) / f32(n); let s = f * f * L; let ds = s - prev; prev = s; let h = s * mu;
        let dr = exp(-h / 8000.); let dm = exp(-h / 1200.); od += (RAY * dr + mie * 1.1 * dm) * ds;
        let lit = transmittance(h, sun.y + h * 6e-6, mie) * smoothstep(-.07 - sqrt(h * 3.14e-7), .05 - sqrt(h * 3.14e-7), sun.y);
        sum += (RAY * dr * (pr * lit + .045 * below * transmittance(h, max(sun.y, .05), mie)) + vec3(mie * dm) * (pm * lit + .03 * below * lit)) * exp(-od) * ds;
    }
    return sum;
}
