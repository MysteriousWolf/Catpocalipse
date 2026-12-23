//! One way to start every binary and example: a window, a browser canvas, or a headless picture.
//!
//! Native flags: `--shot out.png [--size 1280x720] [--t 2.0] [--strip 8 --dt 0.06]`.
//! A shot runs on a fixed 1/60 s clock, so the same flags always give the same picture. With
//! `--strip`, numbered frames `out.0.png`, `out.1.png`, ... are written `dt` seconds apart.
//! Anything else on the command line (or in the page's query string) is read with [`Args`].
use bevy::prelude::*;

/// `--key value` pairs on native, `?key=value` pairs on the web.
#[derive(Resource, Clone, Default, Debug)]
pub struct Args(pub Vec<(String, String)>);
impl Args {
    pub fn read() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut out = Vec::new();
            let mut it = std::env::args().skip(1).peekable();
            while let Some(a) = it.next() {
                if let Some(k) = a.strip_prefix("--") {
                    let v = it.next_if(|n| !n.starts_with("--")).unwrap_or_default();
                    out.push((k.to_string(), v));
                }
            }
            Self(out)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let q = web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default();
            Self(q.trim_start_matches('?').split('&').filter(|s| !s.is_empty()).map(|p| { let (k, v) = p.split_once('=').unwrap_or((p, "")); (k.to_string(), v.to_string()) }).collect())
        }
    }
    pub fn get(&self, k: &str) -> Option<&str> { self.0.iter().find(|p| p.0 == k).map(|p| p.1.as_str()) }
    pub fn has(&self, k: &str) -> bool { self.get(k).is_some() }
    pub fn num(&self, k: &str, default: f32) -> f32 { self.get(k).and_then(|v| v.parse().ok()).unwrap_or(default) }
    pub fn vec3(&self, k: &str, default: Vec3) -> Vec3 {
        let v: Vec<f32> = self.get(k).map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
        if v.len() == 3 { Vec3::new(v[0], v[1], v[2]) } else { default }
    }
}

/// Where cameras must draw. Add `view.target()` to every camera you spawn.
#[derive(Resource, Clone, Default)]
pub struct View(pub Option<Handle<Image>>);
impl View {
    pub fn target(&self) -> bevy::camera::RenderTarget {
        match &self.0 { Some(h) => h.clone().into(), None => bevy::camera::RenderTarget::default() }
    }
}

pub fn app(title: &str) -> App {
    let args = Args::read();
    let mut app = App::new();
    #[cfg(not(target_arch = "wasm32"))]
    if args.has("shot") {
        shot::install(&mut app, &args);
        app.insert_resource(args);
        return app;
    }
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window { title: title.into(), canvas: Some("#game".into()), fit_canvas_to_parent: true, prevent_default_event_handling: true, ..default() }),
        ..default()
    }));
    app.insert_resource(View::default()).insert_resource(args);
    app
}

#[cfg(not(target_arch = "wasm32"))]
mod shot {
    use super::*;
    use bevy::{app::ScheduleRunnerPlugin, render::{RenderPlugin, render_resource::TextureFormat, view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk}}, time::TimeUpdateStrategy, window::ExitCondition, winit::WinitPlugin};
    use std::time::Duration;

    #[derive(Resource)]
    struct Plan { out: String, left: u32, step: u32, count: u32, taken: u32, saved: u32 }

    pub fn install(app: &mut App, a: &Args) {
        let (w, h) = a.get("size").and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((960, 540));
        app.add_plugins(DefaultPlugins
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .disable::<WinitPlugin>());
        app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
        let img = Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None);
        let img = app.world_mut().resource_mut::<Assets<Image>>().add(img);
        app.insert_resource(View(Some(img)));
        let frames = |s: f32| (s * 60.0).round().max(1.0) as u32;
        app.insert_resource(Plan { out: a.get("shot").filter(|s| !s.is_empty()).unwrap_or("shot.png").into(), left: frames(a.num("t", 0.5)), step: frames(a.num("dt", 0.06)), count: a.num("strip", 1.0) as u32, taken: 0, saved: 0 });
        app.add_systems(Last, tick);
    }

    fn tick(mut c: Commands, mut p: ResMut<Plan>, view: Res<View>, mut exit: MessageWriter<AppExit>) {
        if p.saved == p.count { exit.write(AppExit::Success); return; }
        if p.taken == p.count { return; }
        p.left -= 1;
        if p.left > 0 { return; }
        let path = if p.count == 1 { p.out.clone() } else { format!("{}.{}.png", p.out.trim_end_matches(".png"), p.taken) };
        p.taken += 1; p.left = p.step;
        c.spawn(Screenshot::image(view.0.clone().unwrap())).observe(save_to_disk(path)).observe(|_: On<ScreenshotCaptured>, mut p: ResMut<Plan>| p.saved += 1);
    }
}
