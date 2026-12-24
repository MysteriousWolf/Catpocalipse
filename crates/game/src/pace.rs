//! Picks the picture quality by itself: starts light, and goes up one step only while frames come quickly.

use crate::client::{Client, Stage};
use crate::settings::Settings;
use bevy::prelude::*;

/// Frames to judge by, about ten seconds of play.
const ENOUGH: usize = 600;
/// Seconds that do not count after a change, for new pipelines and new fur.
const SETTLE: f32 = 6.0;

/// What the town was built with. It cannot change while it stands.
#[derive(Resource)]
pub struct Built(pub u8);

#[derive(Debug, PartialEq)]
enum Verdict {
    Quick,
    Fine,
    Slow,
}

/// `frames` in seconds. A screen seldom shows more than 60 a second, so keeping up with that is all one can see.
fn judge(frames: &mut [f32]) -> Verdict {
    frames.sort_by(f32::total_cmp);
    let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize];
    if at(0.5) > 0.024 {
        Verdict::Slow
    } else if at(0.5) < 0.0175 && at(0.95) < 0.025 {
        Verdict::Quick
    } else {
        Verdict::Fine
    }
}

/// The best that is worth trying without being asked.
fn most() -> u8 {
    #[cfg(target_arch = "wasm32")]
    {
        // A phone would manage more for a minute, and then be too hot to hold.
        let side = |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64()).unwrap_or(1000.0);
        return web_sys::window().map_or(0, |w| {
            let small = side(w.inner_width()).min(side(w.inner_height())) < 520.0;
            u8::from(!(small && w.navigator().max_touch_points() > 0))
        });
    }
    #[allow(unreachable_code)]
    2
}

pub fn choose(time: Res<Time<Real>>, client: Res<Client>, args: Res<harness::Args>, mut settings: ResMut<Settings>, mut frames: Local<Vec<f32>>, mut wait: Local<f32>, mut last: Local<Option<u8>>) {
    if !settings.auto || client.stage != Stage::Play || args.has("quality") || args.has("shot") {
        return;
    }
    let dt = time.delta_secs();
    if *last != Some(settings.quality) {
        *last = Some(settings.quality);
        *wait = SETTLE;
        frames.clear();
    }
    *wait -= dt;
    // A hidden page or a dragged window says nothing about the graphics card.
    if *wait > 0.0 || dt > 0.25 {
        return;
    }
    frames.push(dt);
    if frames.len() < ENOUGH {
        return;
    }
    let now = settings.quality;
    match judge(&mut frames) {
        Verdict::Quick if now < settings.ceiling.min(most()) => settings.quality = now + 1,
        Verdict::Slow if now > 0 => {
            settings.quality = now - 1;
            settings.ceiling = now - 1;
        }
        _ => {}
    }
    frames.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_steady_quick_frames_earn_a_better_picture() {
        let run = |usual: f32, hitch: f32, every: usize| {
            let mut all: Vec<f32> = (0..ENOUGH).map(|i| if i % every == 0 { hitch } else { usual }).collect();
            judge(&mut all)
        };
        assert_eq!(run(0.0167, 0.05, 100), Verdict::Quick);
        assert_eq!(run(0.0167, 0.05, 10), Verdict::Fine);
        assert_eq!(run(0.020, 0.03, 10), Verdict::Fine);
        assert_eq!(run(0.033, 0.033, 10), Verdict::Slow);
    }
}
