//! Film strips of the cat, drawn in software so that they take a second and need no graphics card.
//!
//!     cargo run --release -p catbody --example strip -- walk --view side,front,quarter --out /tmp/walk.png
//!     cargo run --release -p catbody --example strip -- gallop --skeleton --frames 10
//!
//! Options: --view side|front|back|quarter|top  --frames N  --size PX  --skeleton (bones inside a
//! ghost of the skin)  --dog terrier|mongrel|guard|SEED  --at BONE (look at one bone)  --age 0..1  --build -1..1  --zoom Z  --hz FRAMES_PER_SECOND  --out FILE
mod draw;
use catbody::Shape;
use draw::*;
use glam::{Vec3, vec3};

fn arg(n: &str) -> Option<String> { let a: Vec<String> = std::env::args().collect(); a.iter().position(|x| x == n).and_then(|i| a.get(i + 1).cloned()) }
fn num(n: &str, d: f32) -> f32 { arg(n).and_then(|s| s.parse().ok()).unwrap_or(d) }

fn main() {
    let names = std::env::args().nth(1).expect("which scene? see src/demo.rs");
    let views = arg("--view").unwrap_or("side".into()); let views: Vec<&str> = views.split(',').collect();
    let frames = num("--frames", 8.0) as usize; let bones_on = std::env::args().any(|a| a == "--skeleton");
    let shape = Shape { age: num("--age", 1.0), build: num("--build", 0.0) };
    let kinds: Vec<Option<catbody::DogShape>> = arg("--dog").map_or(vec![None], |d| d.split(',').map(|n| { let d = dog(n); Some(catbody::DogShape { age: num("--age", d.age), build: num("--build", d.build), ..d }) }).collect());
    let bodies: Vec<Body> = kinds.iter().map(|k| Body::load(&new_rig(*k, shape, 7), bones_on)).collect();
    let (cw, ch) = { let s = num("--size", 300.0); (s as usize, (s * 0.72) as usize) };
    let focus = arg("--at").map(|b| catbody::anatomy::bone(&b));
    let scenes: Vec<(&str, usize)> = names.split(',').flat_map(|n| (0..kinds.len()).map(move |k| (n, k))).collect();
    let rows = scenes.len() * views.len(); let (w, h) = (cw * frames, ch * rows);
    let mut img = Img { w, px: vec![[0.80, 0.83, 0.86]; w * h], z: vec![1e9; w * h] };
    for (sn, (name, kind)) in scenes.iter().enumerate() {
        let (kind, body) = (kinds[*kind], &bodies[*kind]); let sc = Take::find(name, kind.is_some());
        let mut rig = new_rig(kind, shape, 7);
        let hz = num("--hz", 60.0); let dt = 1.0 / hz; let warm = num("--from", sc.warm); let dur = num("--dur", sc.dur);
        let friend = sc.friend; let mut other = friend.map(|_| new_rig(kind, shape, 11));
        let mut n = 0u32;
        for k in 0..frames {
            let t = warm + dur * k as f32 / frames as f32;
            while n as f32 * dt <= t { let t = n as f32 * dt; sc.play(&mut rig, t, dt); if let (Some(o), Some(f)) = (&mut other, friend) { o.update(&f(t), dt, &sc.ground); } n += 1; }
            for (vn, view) in views.iter().enumerate() {
                let (x0, y0) = (k * cw, (sn * views.len() + vn) * ch);
                let zoom = num("--zoom", 1.0) * cw as f32 / 0.80 / rig.scale;
                let dir = match *view { "side" => vec3(-1.0, -0.10, 0.0), "left" => vec3(1.0, -0.1, 0.0), "front" => vec3(0.0, -0.12, -1.0), "back" => vec3(0.0, -0.2, 1.0), "top" => vec3(-0.01, -1.0, 0.0), _ => vec3(-0.75, -0.35, -0.75) }.normalize();
                // Cameras follow the root over the ground, but not the bob.
                let turned = !matches!(*name, "turn"); let yaw = if turned { rig.rot.to_euler(glam::EulerRot::YXZ).0 } else { 0.0 };
                let yaw = if *name == "climb" { 0.0 } else { yaw };
                let rot = glam::Quat::from_rotation_y(yaw); let f = rot * dir; let r = f.cross(Vec3::Y).normalize(); let u = r.cross(f);
                let c = Cam { r, u, f, at: focus.map_or(rig.pos, |b| rig.joint(b)), zoom: zoom * if rig.is_dog() { rig.scale / num("--real", rig.scale) } else { 1.0 }, ox: x0 as f32 + cw as f32 * if *view == "side" && focus.is_none() { 0.55 } else { 0.5 }, oy: y0 as f32 + ch as f32 * if *view == "top" || focus.is_some() { 0.5 } else { 0.86 }, x0, y0, w: cw, h: ch };
                floor(&mut img, &c, &rig, &sc.ground, 0.8 * rig.scale.max(0.6)); cat(&mut img, &c, &rig, body, TAN); if let Some(o) = &other { cat(&mut img, &c, o, body, GREY); }
                for y in y0..y0 + ch { img.px[y * w + x0] = [0.3; 3]; } for x in x0..x0 + cw { img.px[y0 * w + x] = [0.3; 3]; }
            }
        }
    }
    let out = arg("--out").unwrap_or("strip.png".into());
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&out).unwrap()), w as u32, h as u32); e.set_color(png::ColorType::Rgb);
    let b: Vec<u8> = img.px.iter().flatten().map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8).collect();
    e.write_header().unwrap().write_image_data(&b).unwrap(); println!("{out} {w}x{h}");
}
