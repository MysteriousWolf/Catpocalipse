//! Catpocalypse, as played. Every screen, key and sound; the world itself lives in `catsim`.
//!
//! Flags, besides those of `harness`: `--quality 0..2`, `--plain` (stand-ins for cats and town),
//! `--mission lunch|bin|order|night|free` (start the story there),
//! `--plain-cats`, `--plain-town`, `--fresh` (ignore the save), `--play` (skip the title), `--script tour|dogs|story`,
//! `--screen settings|keys|create|map|pause|clan|stats|wheel`, `--zoom metres` (per pixel of the map), `--touch` (thumb controls), `--first` (cat's eyes),
//! `--scale percent`, `--hour 0..24`, `--rain 0..1`, `--join ws://...`, `--mute`, `--fast` (with `--shot`:
//! draw only what the pictures need).
#![cfg_attr(not(all(feature = "fur", feature = "town", feature = "sounds")), allow(unused))]

mod actors;
mod audio;
mod camera;
mod chart;
mod client;
mod critters;
mod effects;
mod guide;
mod host;
mod hud;
mod icons;
mod input;
mod looks;
mod map;
mod menu;
mod minimap;
mod net;
mod portrait;
mod scenery;
mod script;
mod settings;
#[cfg(all(feature = "fur", feature = "town"))]
mod stage;
mod store;
mod style;
mod subtitles;
mod ui;

use bevy::prelude::*;
use catsim::town::Town;
use catsim::world::StoryMission;
use client::{Client, Streets};
use harness::Args;
use settings::Settings;
use std::sync::Arc;

fn main() {
    let mut app = harness::app("Catpocalypse");
    let args = app.world().resource::<Args>().clone();

    let mut settings = Settings::load().unwrap_or_else(|| Settings { quality: best_guess(), ..Settings::default() });
    settings.quality = args.num("quality", f32::from(settings.quality)).clamp(0.0, 2.0) as u8;
    settings.text_size = args.num("scale", settings.text_size as f32) as u32;
    settings.first_person |= args.has("first");
    let quality = settings.quality;

    let mut client = Client::new(Town::DEFAULT_SEED, luck(&args));
    if args.has("fresh") || args.has("script") {
        client.saved = None;
        client.story = None;
        client.host = Box::new(host::Home::new(Town::DEFAULT_SEED, &client.who.join()));
    }
    if let Some(name) = args.get("mission") {
        client.story = None;
        client.mission = Some(match name {
            "bin" => StoryMission::WhoseBin,
            "order" => StoryMission::TheOrder,
            "night" => StoryMission::BrickByBrick,
            "free" => StoryMission::Free,
            _ => StoryMission::Lunch,
        });
    }
    let seed = client.story.as_ref().or(client.saved.as_ref()).map_or(Town::DEFAULT_SEED, |s| s.seed);
    if let Some(address) = args.get("join") {
        client.who.address = address.replace("%3A", ":").replace("%2F", "/");
    }
    let town = Town::first(seed);
    let shared = Arc::new(town.clone());

    app.insert_resource(settings)
        .insert_resource(client)
        .insert_resource(Streets(town))
        .init_resource::<style::Fonts>()
        .init_resource::<icons::Icons>()
        .init_resource::<guide::Guide>()
        .init_resource::<map::MapView>()
        .init_resource::<menu::Portraits>()
        .init_resource::<hud::cards::Cards>()
        .init_resource::<ui::Nav>()
        .init_resource::<ui::Focus>()
        .init_resource::<ui::Pointers>()
        .init_resource::<input::Controls>()
        .init_resource::<camera::CameraRig>()
        .init_resource::<actors::Cast>()
        .init_resource::<actors::Steps>()
        .init_resource::<critters::Toybox>()
        .init_resource::<effects::Dustbin>()
        .init_resource::<subtitles::Subtitles>()
        .init_resource::<audio::Band>()
        .init_resource::<script::Tour>()
        .add_message::<ui::Pressed>();
    if !args.has("shot") {
        app.add_plugins(bevy_gilrs::GilrsPlugin);
    }
    let plain = args.has("plain");
    scenery::install(&mut app, &shared, quality, plain || args.has("plain-town"));
    chart::install(&mut app);
    looks::install(&mut app, plain || args.has("plain-cats"));

    app.add_systems(Startup, ((scenery::open_eye, draw_town, hud::build, map::build).chain(), script::start, audio::prepare));
    let hands = (
        ui::fit,
        ui::read_pointers,
        input::gather,
        ui::press,
        menu::type_in,
        script::drive,
        menu::decide,
        input::mouse_lock,
        tweak,
        client::advance,
    );
    let stage = (
        actors::cast,
        actors::act,
        camera::follow,
        scenery::uncover,
        critters::play,
        effects::kick_up,
        effects::drift,
        effects::scents,
    );
    let screen = (
        (subtitles::listen, hud::cards::listen, guide::plan, map::steer).chain(),
        (hud::troubles, hud::corner, hud::place, hud::friend, hud::middle, hud::arrange, hud::news, hud::talk).chain(),
        (hud::cards::draw, hud::goal, hud::tags::draw, hud::thumbs::draw, hud::wheel::draw, hud::show, hud::veil).chain(),
        (minimap::draw, map::draw, map::tell).chain(),
        (menu::draw, menu::advise, style::fade, ui::light_up, ui::scroll).chain(),
    );
    let ears = (audio::open, audio::conduct, audio::cues, settings::keep, script::blink, save_when_hidden);
    // Without real cats and a real town there is nobody to film.
    #[cfg(all(feature = "fur", feature = "town"))]
    if !(plain || args.has("plain-cats") || args.has("plain-town")) {
        app.add_plugins(stage::StagePlugin).add_systems(Update, raise_curtain.after(client::advance).before(actors::cast));
        app.add_systems(Update, (hands.chain(), stage.chain().run_if(stage::is_off), screen.chain(), ears.chain()).chain());
        app.run();
        return;
    }
    app.add_systems(Update, (hands.chain(), stage.chain(), screen.chain(), ears.chain()).chain());
    app.run();
}

/// The film runs behind the title and whatever is opened from it. Choosing a coat shows the cat itself.
#[cfg(all(feature = "fur", feature = "town"))]
fn raise_curtain(mut commands: Commands, client: Res<Client>, mut film: ResMut<stage::Stage>, mut cast: ResMut<actors::Cast>) {
    use client::Stage;
    let on = !client.is_real && !client.stage.in_game() && !matches!(client.stage, Stage::Create(_));
    if film.on != on {
        film.on = on;
        // The animals of the last game have gone home.
        cast.0.drain().filter(|_| on).for_each(|(_, e)| commands.entity(e).despawn());
    }
    film.dim = if client.stage == Stage::Title { 0.0 } else { 0.5 };
}

/// The town as a map, once.
fn draw_town(mut commands: Commands, streets: Res<Streets>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(chart::Chart::new(&streets.0, &mut images));
}

/// Forces hour and weather, for pictures.
fn tweak(args: Res<Args>, mut client: ResMut<Client>, mut done: Local<bool>) {
    if *done || !(args.has("hour") || args.has("rain")) || !client.is_real {
        return;
    }
    *done = true;
    client.host.set_sky(args.get("hour").and_then(|h| h.parse().ok()), args.get("rain").and_then(|r| r.parse().ok()));
}

fn save_when_hidden(mut exit: MessageReader<AppExit>, mut client: ResMut<Client>, mut hidden: Local<bool>) {
    #[cfg(target_arch = "wasm32")]
    let now = web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.visibility_state() == web_sys::VisibilityState::Hidden);
    #[cfg(not(target_arch = "wasm32"))]
    let now = false;
    if exit.read().next().is_some() || (now && !*hidden) {
        client.save();
    }
    *hidden = now;
}

/// Phones get the light version, everything else the middle one.
fn best_guess() -> u8 {
    #[cfg(target_arch = "wasm32")]
    {
        let fingers = web_sys::window().map_or(0, |w| w.navigator().max_touch_points());
        return if fingers > 0 { 0 } else { 1 };
    }
    #[allow(unreachable_code)]
    1
}

/// A number that differs from start to start, except for pictures.
fn luck(args: &Args) -> u32 {
    if args.has("shot") || args.has("script") {
        return args.num("look", 12.0) as u32;
    }
    #[cfg(target_arch = "wasm32")]
    {
        return js_sys::Date::now() as u64 as u32;
    }
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() ^ d.as_secs() as u32)
}
