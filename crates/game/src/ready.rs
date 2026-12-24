//! From the first frame to a picture worth showing. Until then a loading screen covers the holes: in the
//! browser the page has one of its own, which goes when this says so.

use crate::icons::Icons;
use crate::style::*;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp};
use harness::Args;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Pipelines that the graphics card still waits for.
#[derive(Resource, Clone, Default)]
struct Waiting(Arc<AtomicUsize>);
#[derive(Component)]
struct Curtain;

/// Frames in a row without a missing pipeline.
const CALM: u32 = 6;
/// Better an unfinished picture than a loading screen for ever. Seconds.
const PATIENCE: f32 = 25.0;

pub fn install(app: &mut App) {
    if app.world().resource::<Args>().has("shot") {
        return;
    }
    let waiting = Waiting::default();
    app.insert_resource(waiting.clone()).add_systems(Startup, hang.after(crate::hud::build)).add_systems(Last, lift);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(waiting).add_systems(Render, |cache: Res<PipelineCache>, waiting: Res<Waiting>| {
            waiting.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
        });
    }
}

fn hang(mut commands: Commands, fonts: Res<Fonts>, icons: Res<Icons>) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
    let node = Node { flex_direction: FlexDirection::Column, justify_content: JustifyContent::FlexEnd, padding: UiRect::all(px(EDGE * 2.0)), ..full() };
    commands.spawn((Curtain, node, GlobalZIndex(20), BackgroundColor(NIGHT))).with_children(|p| {
        crate::menu::logo(p, &fonts, &icons, HUGE);
        p.spawn(fonts.text("Waking the cat. It does this at its own pace.", BODY, FAINT));
    });
}

fn lift(mut commands: Commands, time: Res<Time<Real>>, waiting: Res<Waiting>, curtain: Query<Entity, With<Curtain>>, mut calm: Local<u32>, mut age: Local<f32>) {
    if *calm > CALM {
        return;
    }
    *age += time.delta_secs();
    *calm = if waiting.0.load(Ordering::Relaxed) == 0 { *calm + 1 } else { 0 };
    if *age > PATIENCE {
        *calm = CALM + 1;
    }
    if *calm > CALM {
        curtain.iter().for_each(|e| commands.entity(e).despawn());
        #[cfg(target_arch = "wasm32")]
        if let Some(page) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element()) {
            _ = page.set_attribute("data-ready", "yes");
        }
    }
}
