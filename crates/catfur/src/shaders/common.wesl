// Data shared by the compute pre-pass and the draw shaders. Mirrors `gpu.rs`: every member is a multiple of 16 bytes.

const PTS: u32 = 6u;              // points per guide hair, root included
const FLAG_RESET: u32 = 1u;
const FLAG_SIM: u32 = 2u;

struct Coat {
    base: vec4<f32>,    // w: pattern (0 solid, 1 mackerel, 2 blotched, 3 ticked; dogs: 4 saddle, 5 brindle, 6 patches, 7 sable)
    stripe: vec4<f32>,  // w: tabby strength
    band: vec4<f32>,    // w: white spotting
    alt: vec4<f32>,     // w: tortoiseshell
    nose: vec4<f32>,    // w: colourpoint
    pad: vec4<f32>,     // w: seed
    iris: vec4<f32>,    // w: hair length
    white: vec4<f32>,   // w: how much of a kitten, 0 adult to 1
}
struct Capsule { a: vec4<f32>, b: vec4<f32>, v: vec4<f32> }   // a.w, b.w radii; v.xyz velocity, v.w softness (1 = grass)
struct Scar { p: vec4<f32>, d: vec4<f32> }                    // p.w half length, d.w half width

struct Cat {
    root: array<vec4<f32>, 3>,      // rows, cat space to world relative to `origin`
    origin: vec4<f32>,              // w: body scale
    shift: vec4<f32>,               // last origin minus this one; w: step in seconds
    wind: vec4<f32>,                // m/s; w: time
    count: vec4<u32>,               // skin vertices, guides, all vertices, joints
    mode: vec4<u32>,                // flags, substeps, plane count, capsule count
    fur: vec4<f32>,                 // hackles, gust strength, girth, strand width scale
    wet: array<vec4<f32>, 2>,       // back, belly, head, tail, fore legs, hind legs; [1].z: claws out
    fluff: array<vec4<f32>, 2>,     // [1].zw: swing of the whiskers, radians
    trim: array<vec4<f32>, 2>,      // hair length per region, 1 = natural; [1].z: tongue out
    dense: array<vec4<f32>, 2>,     // share of hairs kept per region; [1].z: 1 for a dog, [1].w: how wiry the coat is
    body: vec4<f32>,                // rest landmarks: back height, belly height, head origin y, z
    face: vec4<f32>,                // rest eye centre (left), head scale
    eye: vec4<f32>,                 // lids left and right, pupil, night
    gaze: vec4<f32>,                // xy, z: muscle tone, w: eye radius
    eyes: array<vec4<f32>, 6>,      // rows, eye space to world relative to origin, left then right
    coat: Coat,
    planes: array<vec4<f32>, 4>,    // normal, offset, relative to origin
    caps: array<Capsule, 16>,       // neighbours first, then this cat's own body
    scars: array<Scar, 6>,
}

struct Vert { pos: vec3<f32>, fur: u32, a: vec4<u32>, b: vec4<u32> }   // a: normal, flow, bones, weights; b: muscles, guides, guides, guide weights
/// A skin vertex after deformation, with the coat's curve over it. Positions relative to `Cat.origin`.
struct Skin {
    pos: vec3<f32>, wet: f32,
    nrm: vec3<f32>, press: f32,
    c1: vec3<f32>, fur: u32,        // fur: density, bare, inner ear, light
          // hair curve at 1/3, 2/3 and the tip, relative to the root
    c2: vec3<f32>, len: f32,
    c3: vec3<f32>, fluff: f32,
}
struct Strand { ab: u32, c: u32, bary: u32, clump: u32, seed: u32, x: f32, y: f32, z: f32 }

fn hash1(n: u32) -> f32 {
    var x = n * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return f32((x >> 22u) ^ x) / 4294967295.0;
}
/// Curve through 0, c1, c2, c3 at h = 0, 1/3, 2/3, 1.
fn curve(c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>, h: f32) -> vec3<f32> {
    let a = h - 1.0 / 3.0; let b = h - 2.0 / 3.0; let c = h - 1.0;
    return c1 * (13.5 * h * b * c) - c2 * (13.5 * h * a * c) + c3 * (4.5 * h * a * b);
}
/// Rest coordinates with this body's back and belly moved to the heights that the coat patterns were drawn on.
fn canon(p: vec3<f32>, body: vec4<f32>) -> vec3<f32> {
    let head = smoothstep(0.17, 0.2, p.z);
    var y = p.y * 0.1205 / body.y;
    if (p.y > body.y) { y = 0.1205 + (p.y - body.y) * (0.2385 - 0.1205) / (body.x - body.y); }
    return vec3(p.x, mix(y, p.y - body.z + 0.251, head), p.z);
}
