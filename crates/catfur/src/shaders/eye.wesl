// Eyes: wet cornea over a refracted iris, slit pupil, and lids that slide over the ball. PART_EYE | PART_LID
import bevy_pbr::render::{mesh_view_bindings::{view, lights}, view_transformations::position_world_to_clip};
import package::shaders::{
    common::hash1,
    bind::{cat, noise_t, noise_s},
    coat::{is_dog, is_fox, paint, along},
    light::{Surf, light_surface, finish},
};

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec4<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) eye: vec3<f32>,          // eye space, ball radius 1, +z out
    @location(3) @interpolate(flat) side: u32,
    @location(4) uv: vec2<f32>,
}
fn to_world(e: u32, p: vec4<f32>) -> vec3<f32> { let k = e * 3u; return vec3(dot(cat.eyes[k], p), dot(cat.eyes[k + 1u], p), dot(cat.eyes[k + 2u], p)); }

/// Height of a lid margin over the ball at u, -1 inner corner to 1 outer corner. `m` mirrors the right eye.
fn margin(u: f32, open: f32, lower: bool) -> f32 {
    let arch = sqrt(max(0.0, 1.0 - u * u));
    let shut = -0.26 * arch;
    if (is_dog()) { return select(mix(shut, arch * 0.6, open), mix(shut, -arch * 0.6, min(1.0, open * 1.3)), lower) + u * 0.06; }
    let top = arch * mix(0.33, 0.4, smoothstep(-1.0, 0.5, u));    // at rest the upper lid covers the top of the iris
     let bottom = -arch * 0.56;
    return select(mix(shut, top, open), mix(shut, bottom, min(1.0, open * 1.3)), lower) + u * 0.13;    // outer corner sits higher
}

@if(PART_EYE)
@vertex
fn vertex(@location(0) p: vec3<f32>, @location(1) id: u32) -> Out {
    var o: Out; let P = to_world(id, vec4(p, 1.0)) + cat.origin.xyz;
    // Slope of the corneal dome gives the normal.
    let r = length(p.xy); let dome = select(0.0, 0.36 * r / 0.64, p.z > 0.0 && r < 0.8);
    let n = normalize(vec3(p.xy / max(r, 1e-4) * (r + dome * max(p.z, 0.0)), max(p.z, 0.02)) * vec3(1.0, 1.0, 1.0));
    o.position = position_world_to_clip(P); o.world = vec4(P, 1.0); o.nrm = normalize(to_world(id, vec4(select(normalize(p), n, p.z > 0.0), 0.0))); o.eye = p; o.side = id; o.uv = vec2(0.0);
    return o;
}

@if(PART_LID)
@vertex
fn vertex(@location(0) q: vec3<f32>, @location(1) id: u32) -> Out {
    var o: Out; let e = id & 1u; let lower = (id & 2u) != 0u; let mirror = 1.0 - 2.0 * f32(e);
    let open = select(cat.eye.x, cat.eye.y, e == 1u);
    let u = q.x * 0.985; let m = margin(u, open, lower);
    let rim = select(1.0, -1.0, lower);
    // From the margin back over the ball until it is under the skin of the head.
    let far = rim * (1.0 * sqrt(max(0.0, 1.0 - u * u)) + 0.36) + u * 0.13;
    let y = mix(m, far, q.y); let x = u * mix(0.97, 1.12, q.y);
    let R = 1.055 + 0.05 * smoothstep(0.0, 0.18, q.y) + 0.05 * smoothstep(0.3, 1.0, q.y);
    let r2 = x * x + y * y; let z = sqrt(max(R * R - r2, 0.0)); let k = min(1.0, R / sqrt(max(r2, 1e-4)));
    let p = vec3(x * mirror * select(1.0, k, z == 0.0), y * select(1.0, k, z == 0.0), z + 0.13 * max(0.0, 1.0 - r2 / 0.64) * (1.0 - q.y));
    let P = to_world(e, vec4(p, 1.0)) + cat.origin.xyz;
    o.position = position_world_to_clip(P); o.world = vec4(P, 1.0); o.nrm = normalize(to_world(e, vec4(normalize(p + vec3(0.0, -rim * 0.25 * (1.0 - smoothstep(0.0, 0.2, q.y)), 0.0)), 0.0))); o.eye = p; o.side = id; o.uv = q.xy;
    return o;
}

@if(PART_EYE)
@fragment
fn fragment(i: Out) -> @location(0) vec4<f32> {
    let e = i.side; let k = e * 3u; let V = normalize(view.world_position.xyz - i.world.xyz); let N = normalize(i.nrm);
    let sc = 1.0 / length(vec3(cat.eyes[k].x, cat.eyes[k + 1u].x, cat.eyes[k + 2u].x));
    let ax = vec3(cat.eyes[k].x, cat.eyes[k + 1u].x, cat.eyes[k + 2u].x) * sc; let ay = vec3(cat.eyes[k].y, cat.eyes[k + 1u].y, cat.eyes[k + 2u].y) * sc; let az = vec3(cat.eyes[k].z, cat.eyes[k + 1u].z, cat.eyes[k + 2u].z) * sc;
    // Refract the view ray at the cornea and follow it down to the plane of the iris.
    let rd = refract(-V, N, 1.0 / 1.336); let d = vec3(dot(rd, ax), dot(rd, ay), min(dot(rd, az), -0.15));
    let t = max(0.0, (i.eye.z - 0.6)) / -d.z; let at = i.eye + d * t;
    let q = at.xy - cat.gaze.xy * 0.55; let r = length(q); let a = atan2(q.y, q.x);
    let pupil = cat.eye.z; let dirn = vec2(cos(a), sin(a));
    let f1 = textureSampleLevel(noise_t, noise_s, vec3(dirn * 1.7, r * 0.18 + f32(e) * 0.4), 0.0).r; let f2 = textureSampleLevel(noise_t, noise_s, vec3(dirn * 4.3, r * 0.3), 0.0).a; let f3 = textureSampleLevel(noise_t, noise_s, vec3(dirn * 0.9, r * 1.1), 0.0).a;
    let fib = f1 * 0.45 + f2 * 0.5 + f3 * 0.35;
    let iris = cat.coat.iris.rgb;
    let deep = pow(iris, vec3(1.12));
    var c = deep * mix(0.3, 1.45, smoothstep(0.25, 0.95, fib)) * mix(1.1, 0.42, smoothstep(0.3, 0.8, r));
    // Warmer around the pupil, greyer towards the rim, with an uneven border between the two.
    let zone = r + (fib - 0.6) * 0.16;
    c = mix(c, c * vec3(1.35, 0.92, 0.6), (1.0 - smoothstep(0.22, 0.48, zone)) * 0.75);
    c = mix(c, vec3(dot(c, vec3(0.3, 0.6, 0.1))) * vec3(0.92, 1.0, 0.86), smoothstep(0.4, 0.7, zone) * 0.45);
    c *= 1.0 - smoothstep(0.58, 0.82, r) * 0.96;                                     // limbal ring
    let w = mix(0.1, 0.62, pupil); let hh = mix(0.62, 0.64, pupil); let yy = min(1.0, abs(q.y) / hh);
    let round_ = r / mix(0.24, 0.56, pupil);
    let slit = select(abs(q.x) / max(0.004, w * pow(max(0.0, 1.0 - pow(yy, mix(1.5, 2.0, pupil))), mix(0.8, 0.5, pupil))), round_, is_dog() && !is_fox());
    let soft = fwidth(slit) + mix(0.3, 0.12, pupil);
    let pup = (1.0 - smoothstep(1.0 - soft, 1.0 + soft, slit)) * select(step(abs(q.y), hh), 1.0, is_dog() && !is_fox());
    c = mix(c, vec3(0.0025), pup);
    c = mix(c, vec3(0.05, 0.032, 0.026), smoothstep(0.86, 0.95, r));
    // The cornea focuses light on the far side of the iris.
    var glow = 0.0;
    if (lights.n_directional_lights > 0u) { let L = lights.directional_lights[0].direction_to_light.xyz; let l = vec2(dot(L, ax), dot(L, ay)); glow = saturate(-dot(normalize(q + vec2(1e-4)), l)) * smoothstep(0.2, 0.7, r) * (1.0 - pup); }
    let open = select(cat.eye.x, cat.eye.y, e == 1u); let m = select(1.0, -1.0, e == 1u);
    let lid = margin(clamp(i.eye.x * m, -1.0, 1.0), open, false); let low = margin(clamp(i.eye.x * m, -1.0, 1.0), open, true);
    let shade = mix(0.07, 1.0, smoothstep(0.0, 0.62, lid - i.eye.y)) * mix(0.6, 1.0, smoothstep(0.0, 0.16, i.eye.y - low));
    var s: Surf; s.P = i.world.xyz; s.Sp = s.P + N * 0.004; s.V = V; s.T = N; s.fur = 0.0; s.depth = 0.0; s.frag = i.position; s.through = vec3(0.0);
    s.N = normalize(mix(az, N, 0.45)); s.albedo = c * (1.0 + glow * 0.9) * shade; s.rough = 0.5; s.spec = 0.0; s.ao = 1.0;
    var o = light_surface(s);
    // Tear film.
    let ripple = textureSampleLevel(noise_t, noise_s, i.eye * 0.9, 0.0).a - 0.5;
    s.N = normalize(N + ay * ripple * 0.03); s.albedo = vec3(0.0); s.rough = 0.13; s.spec = 1.0; s.ao = shade * mix(0.25, 0.9, smoothstep(0.1, 0.55, dot(N, V)));
    o += light_surface(s);
    // Tapetum: only from near the line of sight, only in the dark.
    let axis = saturate(dot(V, az)); o += vec3(0.16, 0.34, 0.2) * pup * pow(axis, 18.0) * cat.eye.w * smoothstep(1.0, 0.1, slit) * (0.35 + 0.65 * smoothstep(0.55, 0.0, length(q - vec2(0.05, 0.12)))) * 0.16;
    return finish(o, 1.0, i.world.xyz, i.position);
}

@if(PART_LID)
@fragment
fn fragment(i: Out) -> @location(0) vec4<f32> {
    let e = i.side & 1u; let s1 = select(1.0, -1.0, e == 1u); let V = normalize(view.world_position.xyz - i.world.xyz); let N = normalize(i.nrm); let v = i.uv.y;
    let rest = vec3(cat.face.x * s1, cat.face.yz) + i.eye * vec3(1.0, 1.0, 0.9) * cat.gaze.w;
    let hair = textureSampleLevel(noise_t, noise_s, i.eye * vec3(3.1, 1.1, 3.1), 0.0);
    let p = paint(rest); let liner = 1.0 - smoothstep(0.05, 0.19 + hair.g * 0.12, v);
    var s: Surf; s.P = i.world.xyz; s.Sp = s.P + N * 0.003; s.N = N; s.V = V; s.T = normalize(cross(N, vec3(0.0, 1.0, 0.0)) * (hair.b - 0.5) + vec3(0.0, 1.0, 0.0));
    s.albedo = mix(along(p, 0.5 + 0.4 * hair.g) * (0.7 + 0.5 * hair.r), vec3(0.02, 0.015, 0.014), liner);
    s.fur = 1.0 - liner; s.depth = 0.35 - 0.25 * hair.r; s.rough = 0.5; s.spec = mix(0.6, 0.3, liner); s.ao = mix(0.55, 0.85, smoothstep(1.0, 0.3, v)); s.through = vec3(0.0); s.frag = i.position;
    return finish(light_surface(s), 1.0, i.world.xyz, i.position);
}
