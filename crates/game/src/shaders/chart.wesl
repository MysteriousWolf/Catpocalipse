// The town map, see chart.rs. Lengths are metres.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Look {
    centre: vec2<f32>,
    up: vec2<f32>,
    reach: vec2<f32>,
    limit: vec2<f32>,
    edge: vec2<f32>,
    blocks: vec2<u32>,
    cells: vec2<u32>,
    round: f32,
    corners: f32,
    chosen: f32,
    time: f32,
    bars: vec4<f32>,
    health: vec4<f32>,
    turf: array<vec4<f32>, 64>,
    route: array<vec4<f32>, 32>,
};
@group(1) @binding(0) var<uniform> look: Look;
@group(1) @binding(1) var shapes: texture_2d<f32>;
@group(1) @binding(2) var cells: texture_2d<u32>;
@group(1) @binding(3) var ground: texture_2d<f32>;
@group(1) @binding(4) var smoothly: sampler;

const CELL = 2.0;
const WIDTH = 512u;
const PITCH = 54.0;
const HALF_ROAD = 3.2;
const TAU = 6.2831853;

fn number(i: u32) -> u32 { return textureLoad(cells, vec2<u32>(i % WIDTH, i / WIDTH), 0).r; }
fn shape(i: u32) -> vec4<f32> { return textureLoad(shapes, vec2<u32>(i % WIDTH, i / WIDTH), 0); }

/// Colours are given as they look, and worked with as light.
fn c(r: f32, g: f32, b: f32) -> vec3<f32> { return pow(vec3<f32>(r, g, b), vec3<f32>(2.2)); }
/// How much of a pixel lies inside an edge.
fn cover(d: f32, px: f32) -> f32 { return clamp(0.5 - d / px, 0.0, 1.0); }

fn box(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}
/// Distance to a line, and how far along it.
fn line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let e = b - a;
    let l = max(dot(e, e), 1e-6);
    let t = clamp(dot(p - a, e) / l, 0.0, 1.0);
    return vec2<f32>(length(p - a - e * t), t * sqrt(l));
}
fn turned(p: vec2<f32>, yaw: f32) -> vec2<f32> {
    let s = sin(yaw);
    let k = cos(yaw);
    return vec2<f32>(p.x * k - p.y * s, p.x * s + p.y * k);
}

fn block_of(w: vec2<f32>) -> i32 {
    let ij = vec2<i32>(floor((w + look.edge) / PITCH));
    if any(ij < vec2<i32>(0)) || any(ij >= vec2<i32>(look.blocks)) { return -1; }
    return ij.y * i32(look.blocks.x) + ij.x;
}
fn turf_of(block: i32) -> vec4<f32> {
    if block < 0 || block >= 64 { return vec4<f32>(0.0); }
    return look.turf[block];
}

fn town(w: vec2<f32>, px: f32) -> vec3<f32> {
    // Lines never get thinner than a pixel can show.
    let hair = max(px, 0.10);
    let far = smoothstep(0.18, 0.5, px);
    let from_road = abs(fract((w + look.edge) / PITCH + 0.5) - 0.5) * PITCH;
    let road = min(from_road.x, from_road.y);
    let outside = max(abs(w.x) - look.edge.x, abs(w.y) - look.edge.y);

    // Ground.
    let g = textureSampleLevel(ground, smoothly, (w + look.limit) / (2.0 * look.limit), 0.0);
    var col = c(0.300, 0.345, 0.255);
    col = mix(col, c(0.350, 0.410, 0.275), smoothstep(0.35, 0.65, g.r));
    col = mix(col, c(0.395, 0.375, 0.330), smoothstep(0.30, 0.60, g.b));
    col = mix(col, c(0.350, 0.300, 0.235), smoothstep(0.35, 0.65, g.a));
    col = mix(col, c(0.255, 0.330, 0.225), smoothstep(0.35, 0.65, g.g));

    // Whose it is.
    let block = block_of(w);
    let mine = turf_of(block);
    let held = min(mine.a, 1.0);
    col = mix(col, mine.rgb * 0.62, held * 0.34);

    // Streets, with a kerb.
    let street = cover(road - HALF_ROAD, px) * cover(outside - HALF_ROAD, px);
    let walk = cover(road - 5.0, px) * cover(outside - 5.0, px);
    col = mix(col, mix(c(0.455, 0.445, 0.425), mine.rgb * 0.6, held * 0.25), walk);
    col = mix(col, c(0.185, 0.188, 0.205), street);
    let along = select(w.y, w.x, from_road.y < from_road.x);
    let dash = cover(abs(fract(along / 6.0) - 0.5) * 6.0 - 1.4, px) * cover(road - 0.09, px);
    let crossing = step(HALF_ROAD + 1.0, max(from_road.x, from_road.y));
    col = mix(col, c(0.62, 0.60, 0.54), dash * crossing * (1.0 - far) * 0.8);

    // What stands there.
    let ij = vec2<i32>(floor((w + look.limit) / CELL));
    if all(ij >= vec2<i32>(0)) && all(ij < vec2<i32>(look.cells)) {
        let cell = u32(ij.y) * look.cells.x + u32(ij.x);
        let start = number(cell);
        let end = min(number(cell + 1u), start + 40u);
        for (var n = start; n < end; n++) {
            let i = number(n) * 2u;
            let a = shape(i);
            let b = shape(i + 1u);
            let kind = u32(b.y + 0.5);
            if kind == 0u {
                // Where cats go: dashes. Those that hang over a fence do not care about the fence.
                let l = line(w, a.xy, a.zw);
                let beat = max(1.6, px * 9.0);
                let on = cover((abs(fract((b.z + l.y) / beat) - 0.5) - 0.27) * beat, px);
                col = mix(col, c(0.93, 0.86, 0.66), cover(l.x - max(0.14, px * 0.62), px) * on * mix(0.75, 0.42, far));
                continue;
            }
            let p = turned(w - a.xy, b.x);
            if kind == 11u {
                let q = w - a.xy;
                let wavy = a.z * (1.0 + 0.10 * sin(atan2(q.y, q.x) * 7.0 + b.z * 40.0));
                let d = length(q) - wavy;
                col = mix(col, col * 0.55, cover(length(q - vec2<f32>(0.35, 0.45)) - wavy, px * 2.0) * 0.8);
                col = mix(col, c(0.275, 0.375, 0.225), cover(d, px));
                col = mix(col, c(0.365, 0.470, 0.285), cover(length(q + a.z * 0.2) - a.z * 0.62, px * 2.0));
                continue;
            }
            if kind == 1u {
                let r = length(p / a.zw);
                let d = (r - 1.0) * min(a.z, a.w);
                col = mix(col, c(0.52, 0.50, 0.42), cover(d - 0.45, px));
                col = mix(col, c(0.235, 0.435, 0.500), cover(d, px));
                col = mix(col, c(0.330, 0.540, 0.590), cover(abs(d + 0.9) - 0.12, px) * 0.7);
                continue;
            }
            if kind == 4u {
                let d = box(p, max(a.zw, vec2<f32>(max(0.09, px * 0.5))), 0.0);
                col = mix(col, c(0.20, 0.175, 0.145), cover(d, px) * mix(0.95, 0.6, far));
                continue;
            }
            if kind == 2u || kind == 3u {
                let d = box(p, a.zw, 0.3);
                col = mix(col, select(c(0.34, 0.27, 0.20), c(0.215, 0.305, 0.180), kind == 3u), cover(d, px));
                continue;
            }
            if kind == 5u {
                let d = box(p, a.zw, 0.4);
                col = mix(col, c(0.36, 0.37, 0.40), cover(d, px) * 0.9);
                col = mix(col, c(0.22, 0.23, 0.26), cover(box(p, a.zw * vec2<f32>(0.8, 0.45), 0.25), px) * 0.9);
                continue;
            }
            // Buildings: a shadow, an edge, and a roof with a lit and a dark side.
            let d = box(p, a.zw, 0.05);
            let tall = select(0.45, 1.0, kind > 7u);
            let lie = box(turned(w - a.xy - vec2<f32>(0.55, 0.75) * tall, b.x), a.zw, 0.05);
            col = mix(col, col * 0.42, cover(lie, max(px, 0.35)));
            var roof = c(0.800, 0.735, 0.615);
            if kind == 9u { roof = c(0.800, 0.665, 0.500); }
            if kind == 10u { roof = c(0.715, 0.695, 0.675); }
            if kind == 7u { roof = c(0.620, 0.565, 0.480); }
            if kind == 6u { roof = c(0.520, 0.480, 0.420); }
            roof = mix(roof, mine.rgb, held * 0.13);
            if kind == 8u || kind == 7u {
                // The ridge runs along the longer side.
                let side = select(p.x, p.y, a.z > a.w);
                roof *= mix(1.0, 0.80, cover(-side, px));
            }
            if kind == 9u || kind == 10u {
                roof = mix(roof, roof * 0.82, cover(-(d + 0.55), px) * (1.0 - far * 0.5));
            }
            col = mix(col, c(0.170, 0.155, 0.145), cover(d - hair * 0.8, px));
            col = mix(col, roof, cover(d, px));
        }
    }

    // Borders: a line on either side of a street that divides two clans.
    let centre_of = (floor((w + look.edge) / PITCH) + 0.5) * PITCH - look.edge;
    let q = w - centre_of;
    if block >= 0 {
        let toward = select(vec2<f32>(0.0, sign(q.y)), vec2<f32>(sign(q.x), 0.0), abs(q.x) > abs(q.y));
        let other = turf_of(block_of(w + toward * 8.0));
        let differs = step(0.01, length(other.rgb * min(other.a, 1.0) - mine.rgb * held));
        let inner = PITCH * 0.5 - max(abs(q.x), abs(q.y));
        let wide = max(0.55, px * 1.6);
        col = mix(col, mine.rgb, cover(abs(inner - wide * 0.7) - wide * 0.5, px) * differs * held);
        let glow = clamp(1.0 - inner / 7.0, 0.0, 1.0);
        col = mix(col, mine.rgb, glow * glow * 0.40 * differs * held);
        if mine.a > 1.5 {
            let band = max(1.5, px * 5.0);
            let s = fract((w.x + w.y) / (band * 2.0) + look.time * 0.25);
            let on = cover((abs(s - 0.5) - 0.25) * band * 2.0, px * 1.4);
            col = mix(col, c(0.95, 0.30, 0.24), on * 0.50 * cover(-inner, px));
        }
        if f32(block) == look.chosen {
            col = mix(col, vec3<f32>(1.0), 0.05);
            let rim = max(0.35, px * 1.4);
            col = mix(col, c(1.0, 0.97, 0.88), cover(abs(max(abs(q.x), abs(q.y)) - 22.6) - rim * 0.5, px));
        }
    }

    // The way to go.
    if look.corners > 1.5 {
        var d = 1e6;
        var gone = 0.0;
        var at = 0.0;
        for (var i = 0u; i + 1u < u32(look.corners + 0.5); i++) {
            let a = look.route[i / 2u];
            let b = look.route[(i + 1u) / 2u];
            let p0 = select(a.xy, a.zw, i % 2u == 1u);
            let p1 = select(b.xy, b.zw, (i + 1u) % 2u == 1u);
            let l = line(w, p0, p1);
            if l.x < d { d = l.x; at = gone + l.y; }
            gone += distance(p0, p1);
        }
        let wide = max(0.55, px * 1.9);
        col = mix(col, c(0.09, 0.08, 0.08), cover(d - wide - max(0.25, px), px) * 0.85);
        let beat = max(5.0, px * 26.0);
        let run = smoothstep(0.55, 1.0, fract(at / beat - look.time * 0.7));
        col = mix(col, mix(c(1.0, 0.74, 0.22), vec3<f32>(1.0), run * 0.55), cover(d - wide, px));
    }

    // The world ends softly.
    let beyond = max(abs(w.x) - look.limit.x, abs(w.y) - look.limit.y);
    return mix(col, c(0.115, 0.118, 0.125), smoothstep(-2.0, 7.0, beyond));
}

/// Part of a ring from angle `from` to `to`, clockwise from the top, in turns. Returns how much of it is there.
fn sweep(turn: f32, lo: f32, hi: f32) -> f32 { return (turn - lo) / (hi - lo); }

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let s = in.uv * 2.0 - 1.0;
    let px = 2.0 * look.reach.y / in.size.y;
    let right = vec2<f32>(-look.up.y, look.up.x);
    // The face of the small one sits below its ears.
    let m0 = s - vec2<f32>(0.0, select(0.0, 0.10, look.round > 0.5));
    let w = look.centre + right * m0.x * look.reach.x - look.up * m0.y * look.reach.y;
    if look.round < 0.5 {
        return vec4<f32>(town(w, px), 1.0);
    }

    // The small one is a cat's head. Its own pixels from here on, 1 being half its width.
    let e = 2.0 / in.size.x;
    let r = length(s - vec2<f32>(0.0, 0.10));
    let p = s - vec2<f32>(0.0, 0.10);
    let R = 0.86;
    let q = vec2<f32>(abs(p.x), p.y);
    // An ear: a corner between two lines, joined to the head.
    let ear_out = dot(q - vec2<f32>(0.76, -0.94), normalize(vec2<f32>(1.0, 0.10)));
    let ear_in = dot(q - vec2<f32>(0.70, -0.96), normalize(vec2<f32>(-0.62, -1.0)));
    let ear = max(max(ear_out, ear_in), max(q.y + 0.2, 0.2 - q.x)) - 0.025;
    let head = min(r - R, ear);
    let soft = 1.0 - smoothstep(0.0, 0.10, head);
    var col = c(0.060, 0.057, 0.066);
    var alpha = max(cover(head, e), soft * soft * 0.5);

    // The ears warm up when the trick is ready.
    let inner = max(ear + 0.075, -(r - R - 0.035));
    let lit = c(1.0, 0.70, 0.20);
    col = mix(col, mix(c(0.17, 0.16, 0.17), lit, look.bars.w), cover(inner, e));

    let glass = 0.755;
    if r < glass + e {
        var m = town(w, px);
        // Darker towards the rim, so that marks there stand out.
        m *= 1.0 - 0.35 * smoothstep(0.55, glass, r);
        // What the camera sees.
        let seen = p - vec2<f32>(0.0, 0.2);
        let cone = cover((abs(seen.x) + seen.y * 0.55) * 0.876, e) * (1.0 - smoothstep(0.0, 0.62, length(seen)));
        m += vec3<f32>(0.10) * cone;
        col = mix(col, m, cover(r - glass, e));
    }

    // Around it: health on the left, breath on the right, both from the bottom up, and the trick on top.
    let turn = fract(atan2(p.x, -p.y) / TAU + 1.0);
    let ring = cover(abs(r - 0.812) - 0.030, e);
    let end = e / (TAU * 0.812);
    var arc = vec4<f32>(0.0);
    let health = sweep(turn, 0.515, 0.86);
    if health > 0.0 && health < 1.0 { arc = vec4<f32>(look.health.rgb, step(health, look.bars.x)); }
    let breath = sweep(turn, 0.485, 0.14);
    if breath > 0.0 && breath < 1.0 { arc = vec4<f32>(c(0.58, 0.82, 0.94), step(breath, look.bars.y)); }
    let trick = sweep(turn + select(0.0, 1.0, turn < 0.5), 0.875, 1.125);
    if trick > 0.0 && trick < 1.0 { arc = vec4<f32>(lit, step(trick, look.bars.z)); }
    let there = step(0.0001, dot(arc.rgb, vec3<f32>(1.0)));
    col = mix(col, mix(c(0.24, 0.235, 0.25), arc.rgb, arc.a), ring * there);
    return vec4<f32>(col, alpha);
}
