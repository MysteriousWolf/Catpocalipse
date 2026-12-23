//! Renders one scene to an mp4 film, in software. Needs ffmpeg on the PATH.
//!
//!     cargo run --release -p catbody --example clip -- walktogallop --view side --out walk.mp4
//!
//! Options: --view side|left|front|back|quarter|frontside  --from S  --dur S  --hz FRAMES_PER_SECOND
//! --age 0..1  --build -1..1  --zoom Z  --height M (what the camera looks at)  --skeleton
//! --slow N (times slower)  --frames DIR (also keep the frames as PNG)  --out FILE
mod draw;
use catbody::{CatRig, Shape, demo};
use draw::*;
use glam::{Quat, Vec3, vec3};
use std::io::Write;
use std::process::{Command, Stdio};

fn arg(n: &str) -> Option<String> { let a: Vec<String> = std::env::args().collect(); a.iter().position(|x| x == n).and_then(|i| a.get(i + 1).cloned()) }
fn num(n: &str, d: f32) -> f32 { arg(n).and_then(|s| s.parse().ok()).unwrap_or(d) }
const W: usize = 1280; const H: usize = 720; /// Samples per pixel, each way.
const S: usize = 2;

fn main() {
    let name = std::env::args().nth(1).expect("which scene? see src/demo.rs"); let sc = demo::scene(&name).unwrap_or_else(|| panic!("no scene {name}"));
    let shape = Shape { age: num("--age", 1.0), build: num("--build", 0.0) }; let body = Body::load(shape, std::env::args().any(|a| a == "--skeleton"));
    let new = |seed| { let mut r = CatRig::new(shape, seed); r.scale = shape.size(); r };
    let (mut rig, friend) = (new(7), demo::friend(&name)); let mut other = friend.map(|_| new(11));
    let hz = num("--hz", 60.0); let dt = 1.0 / hz / num("--slow", 1.0); let (from, dur) = (num("--from", sc.warm), num("--dur", sc.dur));
    let out = arg("--out").unwrap_or(format!("{name}.mp4")); let keep = arg("--frames"); if let Some(d) = &keep { std::fs::create_dir_all(d).unwrap(); }
    let mut ff = Command::new("ffmpeg").args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{W}x{H}"), "-r", &hz.to_string(), "-i", "-", "-c:v", "libx264", "-crf", "19", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &out]).stdin(Stdio::piped()).spawn().expect("ffmpeg is needed");
    let mut pipe = ff.stdin.take().unwrap();
    let view = arg("--view").unwrap_or("side".into());
    let dir = match view.as_str() { "side" => vec3(-1.0, -0.12, 0.0), "left" => vec3(1.0, -0.12, 0.0), "front" => vec3(0.0, -0.12, -1.0), "back" => vec3(0.0, -0.25, 1.0), "frontside" => vec3(-0.42, -0.14, -0.9), _ => vec3(-0.75, -0.30, -0.75) }.normalize();
    let mut img = Img { w: W * S, px: vec![[0.0; 3]; W * H * S * S], z: vec![0.0; W * H * S * S] };
    let (mut at, mut n, last) = (None::<Vec3>, 0u32, ((from + dur) / dt) as u32);
    while n < last {
        let t = n as f32 * dt; rig.update(&(sc.pose)(t), dt, &sc.ground); if let (Some(o), Some(f)) = (&mut other, friend) { o.update(&f(t), dt, &sc.ground); }
        n += 1;
        // The camera keeps pace with the cat along the ground and follows heights slowly.
        let goal = rig.pos + rig.rot * vec3(0.0, 0.0, if other.is_some() { 0.10 } else { -0.03 }) * rig.scale; let a = at.get_or_insert(goal);
        a.x = goal.x; a.z = goal.z; a.y += (goal.y - a.y) * (1.0 - (-3.0 * dt).exp());
        if t < from { continue; }
        let yaw = if name == "climb" || name == "turn" { 0.0 } else { rig.rot.to_euler(glam::EulerRot::YXZ).0 };
        let f = Quat::from_rotation_y(yaw) * dir; let r = f.cross(Vec3::Y).normalize(); let u = r.cross(f);
        for (y, row) in img.px.chunks_mut(W * S).enumerate() { let k = y as f32 / (H * S) as f32; row.fill([0.52 + 0.25 * k, 0.62 + 0.18 * k, 0.74 + 0.08 * k]); } img.z.fill(1e9);
        let c = Cam { r, u, f, at: *a + Vec3::Y * num("--height", 0.15) * rig.scale, zoom: num("--zoom", 1.0) * 1500.0 * S as f32 / 1.0 / rig.scale, ox: (W * S) as f32 * 0.5, oy: (H * S) as f32 * 0.5, x0: 0, y0: 0, w: W * S, h: H * S };
        floor(&mut img, &c, &rig, &sc.ground, 1.5 * rig.scale / num("--zoom", 1.0).min(1.0)); cat(&mut img, &c, &rig, &body, TAN); if let Some(o) = &other { cat(&mut img, &c, o, &body, GREY); }
        let mut b = Vec::with_capacity(W * H * 3);
        for y in 0..H { for x in 0..W { let mut s = [0.0f32; 3]; for j in 0..S { for i in 0..S { let p = img.px[(y * S + j) * W * S + x * S + i]; for k in 0..3 { s[k] += p[k]; } } } b.extend(s.map(|v| ((v / (S * S) as f32).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8)); } }
        pipe.write_all(&b).unwrap();
        if let Some(d) = &keep { let mut e = png::Encoder::new(std::fs::File::create(format!("{d}/{n:05}.png")).unwrap(), W as u32, H as u32); e.set_color(png::ColorType::Rgb); e.write_header().unwrap().write_image_data(&b).unwrap(); }
    }
    drop(pipe); assert!(ff.wait().unwrap().success()); println!("{out}");
}
