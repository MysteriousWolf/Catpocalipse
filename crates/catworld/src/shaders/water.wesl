// The pond. Drawn after everything opaque, so it can bend the picture of what lies below.
import bevy_pbr::render::{mesh_functions, mesh_view_bindings::{view, view_transmission_texture, view_transmission_sampler}, view_transformations::{position_world_to_clip, frag_coord_to_uv}, pbr_types, pbr_functions, mesh_types, forward_io::FragmentOutput};
import super::common::{World, wind_at, hash21, vnoise, fbm, rain_ripples, luma, MAX_RIPPLES};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> world: World;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var map_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var map_smp: sampler;
struct Vertex { @builtin(instance_index) instance: u32, @location(0) p: vec3<f32>, @location(4) c: vec4<f32> }
struct Out { @builtin(position) clip: vec4<f32>, @location(0) p: vec3<f32>, @location(1) depth: f32 }
@vertex
fn vertex(v: Vertex) -> Out { var o: Out; let m = mesh_functions::get_world_from_local(v.instance); o.p = (m * vec4(v.p, 1.)).xyz; o.depth = v.c.x; o.clip = position_world_to_clip(o.p); return o; }

fn slope(q: vec2<f32>) -> vec2<f32> {
    let t = world.time.x; let w = world.wind.xy; let s = world.wind.z; var g = vec2(0.); let e = .02;
    let a = q * 6.5 - w * t * .8; let b = q * 15. + vec2(-w.y, w.x) * 3. - w * t * 1.4; let c = q * 37. - w * t * 2.2;
    g += vec2(vnoise(a + vec2(e, 0.)) - vnoise(a - vec2(e, 0.)), vnoise(a + vec2(0., e)) - vnoise(a - vec2(0., e))) * 1.0; g += vec2(vnoise(b + vec2(e, 0.)) - vnoise(b - vec2(e, 0.)), vnoise(b + vec2(0., e)) - vnoise(b - vec2(0., e))) * .7; g += vec2(vnoise(c + vec2(e, 0.)) - vnoise(c - vec2(e, 0.)), vnoise(c + vec2(0., e)) - vnoise(c - vec2(0., e))) * .45;
    g *= min(.05 + s * .06, .5) * (.25 + .75 * smoothstep(.35, .65, fbm(q * .45 - w * t * .05, 2)));
    for (var i = 0u; i < MAX_RIPPLES; i++) { let r = world.ripples[i]; if (r.w <= 0.) { continue; } let d = q - r.xy; let l = length(d); let front = r.z * .62; let x = l - front; g += d / max(l, .01) * cos(x * 46.) * exp(-x * x * 34.) * r.w * exp(-r.z * 1.3) * .55 / (1. + l * 1.5); }
    return g + rain_ripples(q, t, world.weather.x) * .20 * step(.01, world.weather.x);
}

@fragment
fn fragment(i: Out) -> FragmentOutput {
    let p = i.p; let v = normalize(view.world_position - p); let dist = distance(p, view.world_position); let calm = 1. / (1. + dist * .05); let g = slope(p.xz) * calm; let n = normalize(vec3(-g.x, 1., -g.y)); let depth = i.depth + .02 * (vnoise(p.xz * 7.) - .5);
    if (depth < -.012) { discard; }
    // What lies below, pushed sideways by the waves, darkened and tinted by the water it has to cross.
    let d = max(depth, 0.); let uv = frag_coord_to_uv(i.clip.xy); let off = (n.xz * vec2(1., -.6)) * d * .55 / max(dist, .4); let below = textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv + off, 0.).rgb;
    let path = d * (1. + .8 / max(v.y, .22)); let m1 = textureSampleLevel(map_tex, map_smp, (p.xz - world.map.xy) * world.map.z, 1, 0.); let ab = exp(-vec3(9., 8.5, 14.) * path); let sun = world.sun.w * .00012 * saturate(world.sun.y); let murk = vec3(.100, .095, .042) * world.ambient.rgb * (.9 + sun * .06) * view.exposure * m1.g;
    // Light gathered by the waves draws moving lines on the bed.
    let cq = p.xz + n.xz * .3 - v.xz * d; let ca = pow(1. - abs(2. * fbm(cq * 4.2 + world.time.x * .22, 3) - .86), 7.) * pow(1. - abs(2. * fbm(cq * 5.1 - world.time.x * .19 + 9., 3) - .86), 3.); let through = below * ab * (1. + 0.5 * ca * smoothstep(.02, .14, d) * exp(-d * 5.) * saturate(world.sun.y * 2.) * (1. - world.weather.w)) + murk * (1. - ab);
    // Foam and scum collect at the edge and inside rings.
    let lap = .018 * sin(world.time.x * 1.1 + fbm(p.xz * 2., 2) * 9.); let shore = smoothstep(.055, .0, depth + lap - .008); let cells = abs(vnoise(p.xz * 42. + n.xz * 2. - world.wind.xy * world.time.x * .1) - .5) * 2.; let web = smoothstep(.40, .06, cells) + smoothstep(.5, .1, abs(vnoise(p.xz * 90.) - .5) * 2.) * .5;
    let foam = saturate(shore * web * (.05 + .025 * world.wind.z + .25 * world.weather.x) * smoothstep(.30, .62, fbm(p.xz * 1.6 + 4., 3) + .16 * shore)); let edge = smoothstep(-.012, .010, depth);
    let fr = .02 + .98 * pow(1. - max(dot(n, v), 0.), 5.); 
    var q = pbr_types::pbr_input_new(); q.material.base_color = vec4(vec3(.42, .41, .33) * foam, 1.); q.material.perceptual_roughness = mix(.035 + .03 * saturate(dist * .06), .7, foam); q.material.reflectance = vec3(.36); q.material.flags = pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    q.frag_coord = i.clip; q.world_position = vec4(p, 1.); q.world_normal = vec3(0., 1., 0.); q.N = n; q.V = v; q.specular_occlusion = mix(.45, 1., m1.g); q.diffuse_occlusion = vec3(m1.g); q.flags = mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT;
    var lit = pbr_functions::apply_pbr_lighting(q).rgb;
    // The banks and trees around stand on their heads in the water; the sky map knows nothing of them.
    let rv = reflect(-v, n); let rd = normalize(rv.xz + 1e-4); let line = .08 + .26 * smoothstep(.30, .72, fbm(rd * 2.6 + 11., 3)) + .05 * fbm(rd * 17., 2); let bank = smoothstep(line + .07, line - .05, rv.y);
    let leafy = mix(vec3(.075, .070, .042), vec3(.040, .050, .028), smoothstep(.02, .10, rv.y)) * (.7 + .6 * vnoise(rd * 30. + rv.y * 50.)) * (world.ambient.rgb * 2.2 + sun * 900.) * view.exposure; lit *= .82; lit = mix(lit, leafy * fr + lit * .12, bank * (1. - foam)); var c = lit + through * (1. - fr) * (1. - foam); c = mix(textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.).rgb, c, edge);
    var o: FragmentOutput; o.color = pbr_functions::main_pass_post_lighting_processing(q, vec4(c, 1.)); return o;
}
