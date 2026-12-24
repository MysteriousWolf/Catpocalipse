// Compute pre-pass: skin and muscles, guide hair simulation, then the coat's curve for every skin vertex.
import package::shaders::common::{Cat, Vert, Skin, PTS, FLAG_RESET, FLAG_SIM, hash1, canon};

struct Guide { p: array<vec4<f32>, 6>, q: array<vec4<f32>, 6> }   // now and before; w: pressed, last root flow / unused, last root normal
@group(0) @binding(0) var<storage, read> cat: Cat;
@group(0) @binding(1) var<storage, read> joints: array<vec4<f32>>;   // three rows per joint, then muscles, four to a vector
@group(0) @binding(2) var<storage, read> verts: array<Vert>;
@group(0) @binding(3) var<storage, read_write> guides: array<Guide>;
@group(0) @binding(4) var<storage, read_write> skin: array<Skin>;

fn rotate3(r: ptr<function, array<vec4<f32>, 3>>, v: vec3<f32>) -> vec3<f32> { return vec3(dot((*r)[0].xyz, v), dot((*r)[1].xyz, v), dot((*r)[2].xyz, v)); }

fn muscle(i: u32) -> f32 { let k = cat.count.w * 3u + i / 4u; return joints[k][i % 4u]; }

fn region(p: vec3<f32>, sel: array<vec4<f32>, 2>) -> f32 {
    var s = sel;
    let head = smoothstep(0.165, 0.2, p.z);
    let tail = 1.0 - smoothstep(-0.2, -0.165, p.z);
    let leg = (1.0 - smoothstep(0.09, 0.13, p.y)) * (1.0 - head) * (1.0 - tail);
    let fore = smoothstep(-0.04, 0.04, p.z);
    let trunk = mix(s[0].y, s[0].x, smoothstep(0.145, 0.195, p.y));
    var v = mix(trunk, mix(s[1].y, s[1].x, fore), leg);
    v = mix(v, s[0].z, head);
    return mix(v, s[0].w, tail);
}
fn head_mm(p: vec3<f32>) -> vec3<f32> { return (p - vec3(0.0, cat.body.zw)) / cat.face.w * 1000.0; }
/// Along the ear 0 to 1, and across it, -1 at the inner edge to 1 at the outer.
fn ear_uv(d: vec3<f32>) -> vec2<f32> {
    let q = vec2(abs(d.x) - 21.5, d.y - 21.0); let a = vec2(0.29, 0.957);
    let t = dot(q, a) / 39.7; return vec2(t, dot(q, vec2(a.y, -a.x)) / (19.5 * pow(clamp(1.0 - t, 0.02, 1.0), 0.72) + 2.2));
}
fn patchy(p: vec3<f32>) -> f32 { return 0.5 + 0.5 * sin(p.x * 97.0 + sin(p.z * 71.0) * 1.7) * sin(p.y * 83.0 + sin(p.x * 59.0 + p.z * 47.0) * 1.9); }
fn dorsal(p: vec3<f32>) -> f32 { return clamp(smoothstep(0.195, 0.222, p.y) * step(p.z, 0.17) + 1.0 - smoothstep(-0.2, -0.17, p.z), 0.0, 1.0); }

@compute @workgroup_size(64)
fn deform(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x; if (i >= cat.count.z) { return; }
    let v = verts[i];
    let n4 = unpack4x8snorm(v.a.x); let f4 = unpack4x8snorm(v.a.y);
    let bi = unpack4xU8(v.a.z); let bw = unpack4x8unorm(v.a.w);
    var m = array<vec4<f32>, 3>(vec4(0.0), vec4(0.0), vec4(0.0));
    for (var k = 0u; k < 4u; k++) {
        let w = bw[k]; if (w <= 0.0) { continue; }
        let j = bi[k] * 3u;
        m[0] += joints[j] * w; m[1] += joints[j + 1u] * w; m[2] += joints[j + 2u] * w;
    }
    let mi = unpack4xU8(v.b.x); let mw = unpack4x8unorm(v.b.x);
    var n0 = normalize(n4.xyz);
    let c = canon(v.pos, cat.body);
    let trunk = smoothstep(0.10, 0.15, c.y) * (1.0 - smoothstep(0.12, 0.17, c.z)) * smoothstep(-0.19, -0.15, c.z);
    var bulge = (trunk * 0.6 + trunk * smoothstep(0.2, 0.13, c.y) * 0.7 + 0.08) * cat.fur.z;
    let plain = i >= cat.count.x + cat.count.y;           // teeth, claws, whiskers
    if (plain) { bulge = 0.0; } else { bulge += (mw.z * muscle(mi.x) + mw.w * muscle(mi.y) * 0.5) * cat.gaze.z; }
    var at = v.pos;                                       // already shaped for this animal's age and build
    if (plain && v.b.x == 1u) { at += f4.xyz * (bitcast<f32>(v.b.y) * 0.85 * (1.0 - cat.wet[1].z)); }     // a sheathed claw
    if (plain && v.b.x == 2u) { at += vec3(0.0, 0.002, 0.016) * cat.trim[1].z; }                         // the tongue
    let p = vec4(at + n0 * bulge, 1.0);
    let q = vec4(dot(m[0], p), dot(m[1], p), dot(m[2], p), 1.0);
    var root = cat.root;
    var out: Skin;
    out.pos = vec3(dot(root[0], q), dot(root[1], q), dot(root[2], q));
    out.nrm = normalize(rotate3(&root, rotate3(&m, n0)));
    let f = rotate3(&root, rotate3(&m, normalize(f4.xyz + vec3(1e-4, 0.0, 0.0))));
    out.c1 = normalize(f - out.nrm * dot(f, out.nrm));
    out.fur = v.fur;
    if (plain) {
        // Whiskers of the muzzle swing about their roots; the brow's stay.
        if (v.b.x == 0u && c.z > 0.2 && v.pos.y < cat.face.y - 0.002) {
            let s = sign(v.pos.x); let a = -s * select(cat.fluff[1].w, cat.fluff[1].z, s > 0.0); let d = normalize(f4.xyz);
            out.c1 = normalize(rotate3(&root, rotate3(&m, vec3(d.x * cos(a) + d.z * sin(a), d.y, d.z * cos(a) - d.x * sin(a)))));
        } else { out.c1 = normalize(f); }
        out.c2 = vec3(bitcast<f32>(v.b.y), bitcast<f32>(v.b.z), 0.0);
        skin[i] = out; return;
    }
    let wet = region(c, cat.wet);
    out.wet = clamp(wet * 1.25 - (1.0 - wet) * patchy(c) * 0.6 * step(0.001, wet), 0.0, 1.0);
    out.fluff = max(region(c, cat.fluff), cat.coat.white.w * 0.25 * (1.0 - wet));
    let raise = cat.fur.x * dorsal(c);
    // Long-haired cats carry most of their extra length on the ruff, belly, breeches and tail.
    let extra = clamp((1.0 - smoothstep(-0.2, -0.17, c.z)) + smoothstep(0.15, 0.11, c.y) * smoothstep(0.08, 0.1, c.y) + smoothstep(0.12, 0.16, c.z) * (1.0 - smoothstep(0.18, 0.2, c.z)), 0.0, 1.0);
    let dog = cat.dense[1].z; let wire = cat.dense[1].w;
    let hd = head_mm(v.pos);
    // Cheek ruff, and the tufts that stand across the opening of the ear from its inner edge.
    let ruff = smoothstep(42.0, 24.0, hd.z) * smoothstep(-14.0, 2.0, hd.z) * smoothstep(9.0, -4.0, hd.y) * smoothstep(12.0, 22.0, abs(hd.x)) * step(-40.0, hd.y);
    let ear = ear_uv(hd); let tuft = smoothstep(0.4, 0.8, unpack4x8unorm(v.fur).z) * (1.0 - dog) * smoothstep(0.7, 0.3, ear.x) * smoothstep(-0.25, -0.6, ear.y);
    let long = cat.coat.iris.w;
    var L = unpack4x8unorm(v.fur).x * 0.03 * mix(1.0, long, step(mix(0.12, 0.05, dog), unpack4x8unorm(v.fur).x)) * (1.0 + extra * max(0.0, long - 1.0) * 0.8);
    // Legs, chest and feet: short, but never bare looking.
    let below = 1.0 - smoothstep(0.17, 0.19, c.z); L = mix(L, max(L, mix(0.0042, 0.0068, smoothstep(0.02, 0.05, c.y)) * mix(1.0, min(long, 1.0), dog)), below * step(0.03, unpack4x8unorm(v.fur).x));
    L *= 1.0 - 0.6 * dog * smoothstep(0.3, 0.8, unpack4x8unorm(v.fur).z);
    // A fox's brush: slim at the root, thickest past the middle, pointed.
    if (cat.coat.base.w > 7.5) { L *= 1.0 + 2.3 * smoothstep(-0.165, -0.23, c.z) * (1.0 - 0.4 * smoothstep(-0.29, -0.335, c.z)) + 0.45 * smoothstep(0.1, 0.14, c.z) * (1.0 - smoothstep(0.18, 0.2, c.z)); }
    let f8 = unpack4x8unorm(v.fur); out.fur = pack4x8unorm(vec4(region(c, cat.dense), f8.yzw));
    out.len = L * region(c, cat.trim) * (1.0 + raise * 0.2 + out.fluff * 0.1 + cat.coat.white.w * 0.3) * cat.origin.w;
    // The rough coat: eyebrows, beard, and a shaggy outline.
    let e = vec3(abs(v.pos.x), v.pos.yz) - cat.face.xyz;
    let brow = smoothstep(0.013, 0.006, length(e - vec3(-0.001, 0.009, 0.002)));
    let beard = smoothstep(50.0, 66.0, hd.z) * smoothstep(8.0, 1.0, hd.y) * step(0.001, unpack4x8unorm(v.fur).x);
    out.len = max(out.len, wire * dog * max(brow * 0.016, beard * 0.02) * region(c, cat.trim) * cat.origin.w);
    out.len = mix(out.len * (1.0 + ruff * 0.35 * (1.0 - dog)), 0.017 * cat.origin.w, tuft);
    if (tuft > 0.0) {
        let d = rotate3(&root, rotate3(&m, vec3(sign(v.pos.x) * 0.75, 0.6, 0.35))); let e = normalize(d - out.nrm * dot(d, out.nrm));
        out.c1 = normalize(mix(out.c1, e, tuft));
    }
    out.press = raise;                                     // the simulation replaces this with real pressure
    skin[i] = out;
}

/// Rest shape in the root's (flow, normal) plane, in hair lengths, at h = k/5. Rises from the skin, then lies down.
fn rest(k: u32, raise: f32, wet: f32, press: f32, fluff: f32) -> vec2<f32> {
    var at = vec2(0.0);
    for (var i = 0u; i < k; i++) {
        let h = f32(i) / 4.0;
        var ang = mix(0.86, 0.2, sqrt(h));                 // about 50 degrees at the root, 11 at the tip
        ang *= (1.0 + fluff * 0.45) * (1.0 - wet * 0.62) * (1.0 - press * 0.72);
        ang = mix(ang, mix(1.45, 1.1, h), raise);
        at += vec2(cos(ang), sin(ang)) * 0.2;
    }
    return at;
}

fn turbulence(p: vec3<f32>, t: f32) -> vec3<f32> {
    let q = p * 9.0;
    return vec3(sin(q.x * 1.3 + q.z * 2.1 + t * 7.1) + 0.5 * sin(q.y * 4.3 - t * 13.0 + q.z * 3.0),
                sin(q.y * 1.7 - q.x * 1.9 + t * 5.7) * 0.6,
                sin(q.z * 1.5 + q.y * 2.3 - t * 6.3) + 0.5 * sin(q.x * 3.9 + t * 11.0)) * 0.6;
}

@compute @workgroup_size(64)
fn simulate(@builtin(global_invocation_id) id: vec3<u32>) {
    let gi = id.x; if (gi >= cat.count.y) { return; }
    let si = cat.count.x + gi;
    let s = skin[si];
    let N = s.nrm; let F = s.c1; let B = cross(N, F); let L = max(s.len, 0.0004); let root = s.pos;
    var g = guides[gi];
    let raise = s.press;
    var press = g.p[0].w;
    let first = (cat.mode.x & FLAG_RESET) != 0u;
    if (first) { press = 0.0; }
    let lean = (hash1(gi * 7u + 3u) - 0.5) * (0.35 + press * 1.4);
    let side = normalize(F + B * lean);
    var r: array<vec3<f32>, 6>;
    r[0] = root;
    for (var k = 1u; k < PTS; k++) { let a = rest(k, raise, s.wet, press, s.fluff); r[k] = root + (side * a.x + N * a.y) * L; }
    var p: array<vec3<f32>, 6>; var q: array<vec3<f32>, 6>;
    p[0] = root; q[0] = root;
    let old = g.q[0].xyz + cat.shift.xyz;
    if (first || distance(old, root) > 0.4) {
        for (var k = 1u; k < PTS; k++) { p[k] = r[k]; q[k] = r[k]; }
    } else {
        // Most of the skin's own motion is handed straight to the hair; the rest is felt as inertia.
        let N0 = vec3(g.q[1].w, g.q[2].w, g.q[3].w); let F0 = vec3(g.p[1].w, g.p[2].w, g.p[3].w); let B0 = cross(N0, F0);
        for (var k = 1u; k < PTS; k++) {
            let a = g.p[k].xyz + cat.shift.xyz; let b = g.q[k].xyz + cat.shift.xyz; let da = a - old; let db = b - old;
            let ma = root + F * dot(da, F0) + B * dot(da, B0) + N * dot(da, N0);
            let mb = root + F * dot(db, F0) + B * dot(db, B0) + N * dot(db, N0);
            p[k] = mix(a, ma, 0.8); q[k] = mix(b, mb, 0.8);
        }
    }
    let steps = max(cat.mode.y, 1u);
    let dt = cat.shift.w / f32(steps);
    let vroot = select((root - old) / max(cat.shift.w, 1e-3), vec3(0.0), first);
    let world = root + cat.origin.xyz;
    let speed = length(cat.wind.xyz);
    let gust = cat.wind.xyz * (1.0 + cat.fur.y * (0.6 * sin(cat.wind.w * 1.7 + dot(world, vec3(1.1, 0.3, 0.9))) + 0.4 * sin(cat.wind.w * 4.3 + world.x * 7.0)))
             + turbulence(world, cat.wind.w) * (0.35 * speed * cat.fur.y);
    let air = clamp(gust - vroot, vec3(-14.0), vec3(14.0));
    // The windward side feels it, the lee side is sheltered; wet hair is heavy.
    let open = mix(0.35, 1.0, smoothstep(-0.6, 0.4, dot(N, -normalize(air + vec3(1e-4)))));
    let force = air * (0.75 * open * (1.0 - s.wet * 0.8)) + vec3(0.0, -mix(1.1, 7.0, s.wet), 0.0);
    let seg = L * 0.2; let soft = L / 0.018;               // short hair is stiff
    let stiff = mix(0.5, 0.05, clamp(soft * 0.8, 0.0, 1.0)) * (1.0 - s.wet * 0.35) * (1.0 + raise);
    var hit = 0.0;
    for (var it = 0u; it < steps; it++) {
        for (var k = 1u; k < PTS; k++) {
            let h = f32(k) * 0.2;
            let v = (p[k] - q[k]) * 0.86; q[k] = p[k];
            p[k] += v + force * (h * dt * dt);
            p[k] = mix(p[k], r[k], clamp(stiff * mix(3.0, 1.0, h), 0.0, 0.95));          // global shape
        }
        for (var k = 2u; k < PTS; k++) {                                                    // local shape: keep the bend between segments
            let a = normalize(r[k - 1u] - r[k - 2u]); let b = r[k] - r[k - 1u]; let d = normalize(p[k - 1u] - p[k - 2u] + a * 1e-5);
            let half_ = normalize(a + d + a * 1e-3);                                         // rotate b from a onto d by two half turns
            let turned = 2.0 * dot(a, b) * a - b; let e = 2.0 * dot(half_, turned) * half_ - turned;
            p[k] = mix(p[k], p[k - 1u] + e, 0.25);
        }
        for (var pass_ = 0u; pass_ < 2u; pass_++) {
            for (var k = 1u; k < PTS; k++) { p[k] = p[k - 1u] + normalize(p[k] - p[k - 1u] + N * 1e-6) * seg; }
            for (var k = 1u; k < PTS; k++) {
                var x = p[k]; let h = f32(k) * 0.2;
                // Its own skin: never below the layer of hair already lying there.
                let low = L * 0.055 * f32(k) * (1.0 - 0.5 * press); let d = dot(x - root, N); if (d < low) { x += N * (low - d); }
                for (var j = 0u; j < cat.mode.z; j++) {
                    let pl = cat.planes[j]; let e = min(dot(pl.xyz, x) + pl.w, dot(pl.xyz, x - root) + 0.0015);
                    if (e < 0.0) { x -= pl.xyz * e; hit = max(hit, -e / L * 2.5); }
                }
                for (var j = 0u; j < cat.mode.w; j++) {
                    let c = cat.caps[j]; let ab = c.b.xyz - c.a.xyz; let l2 = max(dot(ab, ab), 1e-8);
                    let t0 = clamp(dot(root - c.a.xyz, ab) / l2, 0.0, 1.0);
                    let gap = distance(root, c.a.xyz + ab * t0) - mix(c.a.w, c.b.w, t0);
                    if (gap < select(0.0, 0.004, c.v.w < 0.0) || gap > L + 0.01) { continue; }     // own body capsules (w < 0) skip the hair that grows on them
                    let t = clamp(dot(x - c.a.xyz, ab) / l2, 0.0, 1.0);
                    let o = x - (c.a.xyz + ab * t); let e = mix(c.a.w, c.b.w, t) - length(o);
                    if (e > 0.0) {
                        let soft_ = max(c.v.w, 0.0);
                        x += normalize(o) * e * (1.0 - soft_ * 0.5) + c.v.xyz * (dt * 0.5 * h * f32(c.v.w >= 0.0));
                        if (c.v.w >= 0.0) { hit = max(hit, e / L * 2.0 * (1.0 - soft_)); }
                    }
                }
                p[k] = x;
            }
        }
        for (var k = 1u; k < PTS; k++) { p[k] = p[k - 1u] + normalize(p[k] - p[k - 1u] + N * 1e-6) * seg; }
    }
    // Pressed hair stays flat for a few seconds.
    press = max(press * exp(-cat.shift.w * 0.45), clamp(hit, 0.0, 1.0));
    g.p[0] = vec4(root, press); g.q[0] = vec4(root, 0.0);
    g.p[1] = vec4(p[1], F.x); g.p[2] = vec4(p[2], F.y); g.p[3] = vec4(p[3], F.z); g.p[4] = vec4(p[4], 0.0); g.p[5] = vec4(p[5], 0.0);
    g.q[1] = vec4(q[1], N.x); g.q[2] = vec4(q[2], N.y); g.q[3] = vec4(q[3], N.z); g.q[4] = vec4(q[4], 0.0); g.q[5] = vec4(q[5], 0.0);
    guides[gi] = g;
}

@compute @workgroup_size(64)
fn dress(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x; if (i >= cat.count.x) { return; }
    var s = skin[i];
    let N = s.nrm; let F = s.c1; let B = cross(N, F);
    var c: array<vec3<f32>, 5>;
    var press = 0.0;
    if ((cat.mode.x & FLAG_SIM) != 0u) {
        let v = verts[i];
        let gi = vec4(v.b.y & 0xffffu, v.b.y >> 16u, v.b.z & 0xffffu, v.b.z >> 16u); let gw = unpack4x8unorm(v.b.w);
        var sum = 0.0;
        for (var j = 0u; j < 4u; j++) {
            let w = gw[j]; if (w <= 0.0) { continue; }
            let r = skin[cat.count.x + gi[j]]; let gN = r.nrm; let gF = r.c1; let gB = cross(gN, gF); let k = w / max(r.len, 0.0004);
            for (var m = 0u; m < 5u; m++) { let d = guides[gi[j]].p[m + 1u].xyz - r.pos; c[m] += vec3(dot(d, gF), dot(d, gN), dot(d, gB)) * k; }
            press += guides[gi[j]].p[0].w * w; sum += w;
        }
        for (var m = 0u; m < 5u; m++) { c[m] /= max(sum, 1e-4); }
        press /= max(sum, 1e-4);
    } else {
        let sway = dot(cat.wind.xyz, F) * 0.02 * sin(cat.wind.w * 3.0 + s.pos.z * 20.0);
        for (var m = 0u; m < 5u; m++) { let a = rest(m + 1u, s.press, s.wet, 0.0, s.fluff); c[m] = vec3(a.x, a.y, sway * f32(m) * 0.2); }
    }
    let l = s.len;
    let a = mix(c[0], c[1], 0.6667) * l; let b = mix(c[2], c[3], 0.3333) * l; let d = c[4] * l;
    s.c1 = F * a.x + N * a.y + B * a.z; s.c2 = F * b.x + N * b.y + B * b.z; s.c3 = F * d.x + N * d.y + B * d.z;
    s.press = press;
    skin[i] = s;
}
