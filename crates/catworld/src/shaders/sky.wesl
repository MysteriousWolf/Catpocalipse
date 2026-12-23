// The sky, drawn as one triangle pair behind everything.
import bevy_pbr::render::{mesh_view_bindings::view, view_transformations::position_ndc_to_world, forward_io::FragmentOutput};
import super::common::{World, sky_clear, transmittance, fbm, vnoise, hash21, hash22, luma};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> world: World;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) ndc: vec2<f32> }
@vertex
fn vertex(@location(0) p: vec3<f32>) -> Out { var o: Out; o.clip = vec4(p.xy, 0., 1.); o.ndc = p.xy; return o; }

fn clouds(q: vec2<f32>) -> f32 { let w = world.time.x * .0016 * world.wind.xy * (2. + world.wind.z); let a = fbm(q * .55 + w + .8 * vec2(fbm(q * .4 + 7., 3), fbm(q * .4 + 19., 3)), 5); return a + .10 * vnoise(q * 9. + w * 3.); }

@fragment
fn fragment(i: Out) -> FragmentOutput {
    let near = position_ndc_to_world(vec3(i.ndc, 1.)); let far = position_ndc_to_world(vec3(i.ndc, .001)); let dir = normalize(far - near); let sun = world.sun.xyz; let cover = world.weather.w; let up = vec3(dir.x, max(dir.y, 0.), dir.z);
    let mie = 5e-6 * (1. + 2. * cover); var c = sky_clear(normalize(up), sun, mie) * world.sun.w; let night = world.moon.w; c += vec3(14., 20., 34.) * exp(23. * min(sun.y, 0.));
    // Night sky: stars that twinkle a little, and the moon.
    if (night > .01) {
        c += vec3(.022, .034, .062) * night * .55; let sp = dir.xz / (1. + max(dir.y, 0.)) * 190.; let cell = floor(sp); let r = hash22(cell); let d = length(fract(sp) - .2 - .6 * r); let m = pow(hash21(cell + 9.), 140.);
        c += vec3(.9, .95, 1.1) * m * smoothstep(.10, .0, d) * 3.2 * night * (.75 + .25 * sin(world.time.x * 5. + r.x * 60.)) * smoothstep(.0, .25, dir.y);
        let mo = dot(dir, world.moon.xyz); let disc = smoothstep(.99985, .99990, mo); let side = normalize(cross(world.moon.xyz, vec3(0., 1., 0.))); let q = vec2(dot(dir, side), dot(dir, cross(side, world.moon.xyz))) * 72.; c += (vec3(9., 8.8, 8.2) * disc * (.62 + .55 * fbm(q * 2.2 + 3., 4)) * smoothstep(-1.1, -.2, q.x + .25 * q.y) + vec3(.05, .06, .08) * pow(max(mo, 0.), 420.)) * night;
    }
    let sd = dot(dir, sun); c += transmittance(0., max(sun.y, 0.), mie) * world.sun.w * 22. * smoothstep(.999955, .999975, sd) * step(0., sun.y);
    // Clouds: a layer lit from the sun's side, thinning towards the horizon.
    if (cover > .02) {
        let q = up.xz / (up.y + .09); let n = clouds(q); let lo = mix(.72, .06, cover); let a = smoothstep(lo, lo + mix(.22, .36, cover), n) * smoothstep(.0, .07, up.y + .03);
        let toward = clouds(q + normalize(sun.xz + 1e-3) * .16) ; let thick = saturate((n - lo) * 2.4); let lit = saturate(.62 + (n - toward) * 2.6 - thick * .42 * cover);
        let sunl = transmittance(1500., max(sun.y, -.01), 5e-6) * world.sun.w * smoothstep(-.06, .08, sun.y); let base = world.ambient.rgb * mix(1.15, .95, cover) + vec3(.02, .02, .025) * night;
        let silver = pow(max(sd, 0.), 24.) * (1. - thick) * .55; let col = base * (.72 + .5 * lit) * (1. - .28 * world.weather.x * thick) + sunl * .24 / 3.14 * lit * (1. - .93 * smoothstep(.45, .95, cover)) * (.75 + silver * 5.);
        c = mix(c, col, a * mix(.94, 1., cover));
    }
    var o: FragmentOutput; o.color = vec4(min(c * view.exposure, vec3(60.)), 1.); return o;
}
