// Rain without any simulation: each drop loops through a box around the camera; crowns pop up where drops land.
import bevy_pbr::render::{mesh_view_bindings::view, view_transformations::position_world_to_clip, forward_io::FragmentOutput};
import super::common::{World, wind_at, hash21, hash22};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> world: World;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var map_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var map_smp: sampler;
struct Vertex { @location(0) p: vec3<f32>, @location(2) uv: vec2<f32>, @location(4) r: vec4<f32> }
struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) a: vec2<f32> }
fn map_at(p: vec2<f32>, layer: i32) -> vec4<f32> { return textureSampleLevel(map_tex, map_smp, (p - world.map.xy) * world.map.z, layer, 0.); }

@vertex
fn vertex(v: Vertex) -> Out {
    var o: Out; let t = world.time.x; let eye = view.world_position; let rain = world.weather.x; let hidden = vec4(0., 0., -1., 1.); o.uv = v.uv; o.clip = hidden; o.a = vec2(0., v.r.z); if (v.r.w > rain) { return o; }
    if (v.r.z < .5) {
        let size = vec3(11., 7., 11.); let w = wind_at(world.wind, t, eye + vec3(0., 3., 0.)); let vel = vec3(w.x * .8, -(6.5 + 2. * v.r.x), w.y * .8); let mid = eye + vec3(0., 1.6, 0.);
        let p0 = v.p * size + vel * t; let p = mid + (fract((p0 - mid) / size) - .5) * size; let m1 = map_at(p.xz, 1); let m3 = map_at(p.xz, 3);
        if (p.y < max(m1.a * 5.1 - 1., m3.r * 16.)) { return o; }
        let d = distance(p, eye); let len = .055 + .05 * rain; let along = normalize(vel) * len; let side = normalize(cross(along, p - eye)); let wide = max(.00055, d * .00042); let q = p - along * v.uv.y + side * v.uv.x * wide;
        o.clip = position_world_to_clip(q); o.a = vec2(.34 * smoothstep(.12, .5, d) * smoothstep(7.5, 3., d) * (.00055 / wide * .7 + .3), 0.);
    } else {
        // A crown: one flat sprite standing up for a tenth of a second.
        let per = .32 + .3 * v.r.x; let tt = t / per + v.r.y; let cyc = floor(tt); let age = fract(tt) * per / .13; if (age > 1.) { return o; }
        let h = hash22(v.p.xz * 91. + cyc * 1.37); let c = floor(eye.xz / 5.) * 5.; let q = (h - .5) * 9.; let xz = eye.xz + (fract((c + q - eye.xz) / 9. + .5) - .5) * 9.; let m0 = map_at(xz, 0); let m1 = map_at(xz, 1); let m3 = map_at(xz, 3); if (m3.r > .03 || m0.r > .6) { return o; }
        var y = m1.a * 5.1 - 1.; if (y < world.time.z && world.time.w > 0.) { y = world.time.z; } let p = vec3(xz.x, y + .001, xz.y); let d = distance(p, eye); let right = normalize(cross(vec3(0., 1., 0.), p - eye)); let s = .012 + .010 * v.r.x;
        o.clip = position_world_to_clip(p + right * v.uv.x * s * (.5 + .6 * age) + vec3(0., v.uv.y * s * 1.7, 0.)); o.a = vec2((1. - age) * .8 * smoothstep(4.5, 2.5, d), 1. + age);
    }
    return o;
}
@fragment
fn fragment(j: Out) -> FragmentOutput {
    var i = j; i.uv = clamp(i.uv, vec2(-1., 0.), vec2(1.)); i.a.x = saturate(i.a.x); // thin quads extrapolate past their edges
    var a = i.a.x; let light = world.ambient.rgb * 1.5 * view.exposure + vec3(.35, .24, .13) * world.ambient.w * .06;
    if (i.a.y < .5) { a *= (1. - i.uv.x * i.uv.x) * smoothstep(0., .25, i.uv.y) * smoothstep(1., .5, i.uv.y); }
    else { // a ring of tiny drops thrown up and falling back
        let age = i.a.y - 1.; var s = 0.; for (var k = 0; k < 5; k++) { let x = (f32(k) - 2.) * .4; let y = (1. - x * x * .5) * 4. * age * (1. - age) * .55 + .05; s = max(s, smoothstep(.13, .04, length((i.uv - vec2(x, y)) * vec2(1., 1.7)))); } s = max(s, smoothstep(.10, .02, abs(i.uv.y - .05 - .12 * abs(i.uv.x) * (1. - age))) * (1. - abs(i.uv.x)) * .6); a *= s;
    }
    var o: FragmentOutput; o.color = vec4(light, saturate(a)); return o;
}
