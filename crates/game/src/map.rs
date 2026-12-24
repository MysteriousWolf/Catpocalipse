//! The big map: the whole town, drawn sharp at any size, with the names of its streets, who holds what, and a
//! pin to set. Drag, wheel, keys, stick or two fingers move it.

use crate::chart::{Chart, ChartMaterial, Lens, NORTH, PLOT};
use crate::client::{Client, Stage, Streets};
use crate::guide::Guide;
use crate::icons::{Icon, Icons};
use crate::input::{Controls, Device};
use crate::minimap::{self, Filter, Marks, blips, clan_look};
use crate::settings::Settings;
use crate::style::*;
use crate::ui::{Act, Chosen, Focus, MOUSE, Plate, Pointers, Press, Pressed, screen};
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use catsim::cat::Role;
use catsim::town::{Town};
use catsim::view::Frame;

/// Metres per UI pixel: closest.
const CLOSE: f32 = 0.04;
/// Width of what is told about a block.
const PANEL: f32 = 268.0;
const BLIPS: usize = 240;
const FILTERS: [(Filter, Icon, &str); 5] = [
    (Filter::Cats, Icon::Cat, "Cats"),
    (Filter::Food, Icon::Bin, "Food"),
    (Filter::Posts, Icon::Post, "Posts"),
    (Filter::Roofs, Icon::Roof, "Dry spots"),
    (Filter::Names, Icon::Map, "Names"),
];

/// Streets from west to east, then from north to south.
const DOWN: [&str; 5] = ["Larch Road", "Tin Opener Road", "Long Nap Lane", "Harbour Road", "Gull Street"];
const ACROSS: [&str; 5] = ["Chapel Street", "Second Breakfast Street", "Orchard Street", "Curtain Row", "Vet Street"];

#[derive(Resource)]
pub struct MapView {
    /// Where it is going, and what shows now.
    goal: Lens,
    now: Lens,
    /// Block whose story the panel tells.
    chosen: Option<usize>,
    pub hidden: HashSet<Filter>,
    /// Distance between two fingers, last frame.
    pinch: Option<f32>,
}
impl Default for MapView {
    fn default() -> Self {
        let lens = Lens { centre: Vec2::ZERO, yaw: NORTH, scale: 0.3 };
        Self { goal: lens, now: lens, chosen: None, hidden: HashSet::from_iter([Filter::Food, Filter::Roofs]), pinch: None }
    }
}

#[derive(Component)]
pub struct MapRoot;
#[derive(Component)]
pub struct Sheet;
/// Words that lie on the map at a place.
#[derive(Component)]
pub struct Label {
    at: Vec2,
    turn: f32,
    /// Shows between these many metres per pixel.
    between: (f32, f32),
}
/// Where a gamepad sets its pin: the middle of the screen.
#[derive(Component)]
pub struct Cross;
/// The window that shows the map.
#[derive(Component)]
pub struct Glass;
#[derive(Component)]
pub struct Legend;
const LEGEND: [(Icon, Color, &str); 8] = [
    (Icon::Arrow, Color::WHITE, "You"),
    (Icon::Heart, GOOD, "Partner"),
    (Icon::Job, AMBER, "The job"),
    (Icon::Pin, INK, "Your pin"),
    (Icon::Dog, INK, "Dog"),
    (Icon::Dog, BAD, "Angry dog"),
    (Icon::Cat, BAD, "Rival"),
    (Icon::Crown, FAINT, "Clan mark"),
];
#[derive(Component)]
pub struct Panel;
#[derive(Component)]
pub struct Bar;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Name,
    Owner,
    Mood,
    Eats,
    Posts,
    Dry,
    Dogs,
    Way,
}
#[derive(Component)]
pub struct OwnerMark;
#[derive(Component)]
pub struct Tips;

pub fn build(mut commands: Commands, fonts: Res<Fonts>, icons: Res<Icons>, chart: Res<Chart>, streets: Res<Streets>, mut materials: ResMut<Assets<ChartMaterial>>) {
    let f = &*fonts;
    let town = &streets.0;
    commands.spawn((MapRoot, full(), GlobalZIndex(5), Visibility::Hidden)).with_children(|p| {
        p.spawn((full(), BackgroundColor(Color::srgb(0.045, 0.043, 0.05))));
        // The map has a window of its own. Nothing lies on it but what belongs to it.
        p.spawn((Glass, Node { overflow: Overflow::clip(), ..full() })).with_children(|p| {
            p.spawn((Sheet, full(), MaterialNode(materials.add(chart.material()))));
            // Names of streets, repeated along them, then of blocks, then of districts.
            let (ex, ez) = (town.grid.edge_x() as f32, town.grid.edge_z() as f32);
            let street = |i: usize, all: [&'static str; 5]| all[i % all.len()];
            for i in 0..=town.grid.columns {
                for j in 0..town.grid.rows {
                    let at = Vec2::new(i as f32 * PLOT - ex, (j as f32 + 0.5) * PLOT - ez);
                    label(p, f.loud(street(i, DOWN), NOTE, Color::srgb(0.86, 0.84, 0.78)), at, -std::f32::consts::FRAC_PI_2, (0.0, 0.26));
                }
            }
            for j in 0..=town.grid.rows {
                for i in 0..town.grid.columns {
                    let at = Vec2::new((i as f32 + 0.5) * PLOT - ex, j as f32 * PLOT - ez);
                    label(p, f.loud(street(j, ACROSS), NOTE, Color::srgb(0.86, 0.84, 0.78)), at, 0.0, (0.0, 0.26));
                }
            }
            for b in &town.blocks {
                label(p, f.title(&b.name, SMALL, INK), Vec2::new(b.x as f32, b.z as f32), 0.0, (0.07, 0.36));
            }
            for (d, district) in town.districts.iter().enumerate() {
                let mine: Vec<_> = town.blocks.iter().filter(|b| b.district == d).collect();
                // On the block nearest to the middle of all of them.
                let sum: Vec2 = mine.iter().map(|b| Vec2::new(b.x as f32, b.z as f32)).sum::<Vec2>() / mine.len().max(1) as f32;
                let near = mine.iter().map(|b| Vec2::new(b.x as f32, b.z as f32)).min_by(|a, b| a.distance(sum).total_cmp(&b.distance(sum)));
                label(p, f.title(&district.name, ENTRY + 4.0, INK), near.unwrap_or_default(), 0.0, (0.36, 9.0));
            }
            minimap::spawn_marks(p, &icons, true, BLIPS, 0.0);
            p.spawn((Cross, Node { width: px(30.0), height: px(30.0), left: Val::Percent(50.0), top: Val::Percent(50.0), margin: UiRect::new(px(-15.0), px(0.0), px(-15.0), px(0.0)), position_type: PositionType::Absolute, ..default() }, Visibility::Hidden)).with_children(|p| {
                for (w, h) in [(30.0, 2.0), (2.0, 30.0)] {
                    p.spawn((Node { width: px(w), height: px(h), ..at((30.0 - w) * 0.5, OPEN, (30.0 - h) * 0.5, OPEN, default()) }, BackgroundColor(INK)));
                }
            });
        });
        // About the chosen block.
        p.spawn((Panel, at(OPEN, 0.0, 0.0, 0.0, column(STEP)))).with_children(|p| {
            p.spawn((Say::Name, f.title("", HEAD, INK)));
            p.spawn(row(STEP)).with_children(|p| {
                p.spawn((OwnerMark, icons.node(Icon::Paw, 22.0, INK)));
                p.spawn((Say::Owner, f.loud("", BODY, INK)));
            });
            p.spawn((Say::Mood, f.text("", SMALL, FAINT)));
            for (icon, what) in [(Icon::Bin, Say::Eats), (Icon::Post, Say::Posts), (Icon::Roof, Say::Dry), (Icon::Dog, Say::Dogs), (Icon::Pin, Say::Way)] {
                p.spawn(row(10.0)).with_children(|p| {
                    p.spawn(icons.node(icon, 20.0, AMBER));
                    p.spawn((what, f.text("", SMALL, INK)));
                });
            }
            // What the marks mean that have no button below.
            p.spawn((Legend, Node { flex_wrap: FlexWrap::Wrap, row_gap: px(GAP), margin: UiRect::top(px(STEP)), padding: UiRect::top(px(STEP)), border: UiRect::top(px(1.0)), ..default() }, BorderColor::all(INK.with_alpha(0.18)))).with_children(|p| {
                for (icon, color, words) in LEGEND {
                    p.spawn(Node { width: px(92.0), ..row(6.0) }).with_children(|p| {
                        p.spawn(icons.node(icon, 17.0, color));
                        p.spawn((f.text(words, NOTE, FAINT), TextLayout::no_wrap()));
                    });
                }
            });
        });
        // What to show, how close, and how to work it.
        p.spawn((Bar, at(EDGE, OPEN, OPEN, EDGE - 8.0, column(STEP)))).with_children(|p| {
            p.spawn(Node { column_gap: px(6.0), row_gap: px(6.0), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|p| {
                let plate = |act| (Press(act), Plate, Node { height: px(36.0), min_width: px(36.0), padding: pad(9.0, 0.0), column_gap: px(5.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(3.0)), ..default() }, BackgroundColor(SHADE));
                for (filter, icon, name) in FILTERS {
                    p.spawn(plate(Act::Filter(filter))).with_children(|p| {
                        p.spawn(icons.node(icon, 20.0, INK));
                        p.spawn(f.loud(name, SMALL, INK));
                    });
                }
                for (sign, by) in [("−", -1), ("+", 1)] {
                    p.spawn(plate(Act::Zoom(by))).with_child(f.title(sign, BODY, INK));
                }
            });
            p.spawn((Node { padding: pad(8.0, 2.0), ..default() }, band(0.7))).with_child((Tips, f.text("", SMALL, INK)));
        });
    });
}

fn label(p: &mut ChildSpawnerCommands, words: Lettering, at: Vec2, turn: f32, between: (f32, f32)) {
    // Middle of the words on the middle of the map; where they really lie is up to their transform.
    let node = Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), top: Val::Percent(50.0), width: px(260.0), height: px(40.0), margin: UiRect::new(px(-130.0), px(0.0), px(-20.0), px(0.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
    p.spawn((Label { at, turn, between }, node, UiTransform::default(), Visibility::Hidden)).with_child((words, TextLayout::no_wrap()));
}

/// Where the map is on a screen of this size: below the tabs, clear of the panel and the buttons.
fn glass(room: Vec2) -> Rect {
    if room.x < 560.0 {
        Rect::new(0.0, 176.0, room.x, room.y - 306.0)
    } else {
        Rect::new(0.0, 60.0, room.x - PANEL, room.y - if room.y < 420.0 { 62.0 } else { 86.0 })
    }
}

/// The whole town fits.
fn widest(town: &Town, room: Vec2) -> f32 {
    2.0 * (town.grid.limit_z() as f32 + 6.0) / room.min_element().max(100.0)
}

pub fn steer(
    time: Res<Time<Real>>,
    client: Res<Client>,
    settings: Res<Settings>,
    streets: Res<Streets>,
    controls: Res<Controls>,
    pointers: Res<Pointers>,
    focus: Res<Focus>,
    windows: Query<&Window>,
    args: Res<harness::Args>,
    scale: Res<UiScale>,
    mut pressed: MessageReader<Pressed>,
    mut view: ResMut<MapView>,
    mut guide: ResMut<Guide>,
    mut was: Local<bool>,
) {
    let (Some(me), true) = (client.me(), client.stage == Stage::Map) else {
        *was = false;
        return;
    };
    let town = &streets.0;
    let glass = glass(screen(&windows, &args) / scale.0);
    let room = glass.size();
    let view = &mut *view;
    let here = Vec2::new(me.x as f32, me.z as f32);
    let far = widest(town, room);
    let first = !*was;
    if !*was {
        // It opens on the player, and draws back a little.
        *was = true;
        view.goal = Lens { centre: here, yaw: NORTH, scale: args.num("zoom", (far * 0.55).min(0.26)) };
        view.chosen = town.block_at(me.x, me.z).map(|b| b.id);
    }
    let mut grow = 0.0;
    for Pressed(act) in pressed.read() {
        match act {
            Act::Zoom(by) => grow += *by as f32 * 0.7,
            Act::Filter(f) => view.hidden = &view.hidden ^ &[*f].into(),
            _ => {}
        }
    }
    let middle = glass.center();
    let hover = pointers.hover.map(|h| h / scale.0 - middle).filter(|h| h.abs().cmple(room * 0.5).all());
    // Growing keeps what is under the pointer where it is.
    let anchor = hover.filter(|_| controls.device == Device::Keys && controls.grow != 0.0).unwrap_or_default();
    grow += controls.grow;
    view.goal.centre += Vec2::new(controls.pan.x, controls.pan.y) * room.y * view.goal.scale;

    let free: Vec<_> = pointers.all.iter().filter(|p| !pointers.taken.contains(&p.id) && glass.contains(p.start / scale.0)).collect();
    let mut drag = Vec2::ZERO;
    let mut tap = None;
    match free.as_slice() {
        [a, b, ..] => {
            let wide = a.at.distance(b.at);
            if let Some(before) = view.pinch {
                let spot = (a.at + b.at) * 0.5 / scale.0 - middle;
                view.goal = view.goal.zoomed((view.goal.scale * before / wide.max(1.0)).clamp(CLOSE, far), spot);
            }
            view.pinch = Some(wide.max(1.0));
            drag = (a.moved + b.moved) * 0.5;
        }
        [a] => {
            view.pinch = None;
            drag = a.moved;
            if a.released && a.at.distance(a.start) < if a.id == MOUSE { 6.0 } else { 14.0 } {
                tap = Some(a.at / scale.0 - middle);
            }
        }
        [] => view.pinch = None,
    }
    view.goal.centre -= drag / scale.0 * view.goal.scale;
    if grow != 0.0 {
        view.goal = view.goal.zoomed((view.goal.scale * (-grow).exp2()).clamp(CLOSE, far), anchor);
    }
    let limit = Vec2::new(town.grid.limit_x() as f32, town.grid.limit_z() as f32);
    // Not much of the nothing around the town.
    let roam = (limit + 14.0 - room * 0.5 * view.goal.scale).max(Vec2::ZERO);
    view.goal.centre = view.goal.centre.clamp(-roam, roam);
    if first {
        view.now = if settings.calm || args.has("shot") { view.goal } else { Lens { scale: view.goal.scale * 0.6, ..view.goal } };
    }
    if controls.pin && !focus.shown {
        tap = Some(Vec2::ZERO);
    }
    if let Some(spot) = tap {
        let at = view.now.unproject(spot).clamp(-limit, limit);
        // On the pin itself takes it away.
        let same = guide.pin.is_some_and(|p| view.now.project(p).distance(spot) < 16.0);
        guide.pin = (!same).then_some(at);
    }
    // The panel follows the mouse, or the middle.
    let spot = match controls.device {
        Device::Keys => hover.or(tap),
        Device::Pad => Some(Vec2::ZERO),
        Device::Touch => tap,
    };
    if let Some(b) = spot.filter(|s| s.abs().cmple(room * 0.5).all()).map(|s| view.now.unproject(s)).and_then(|w| town.block_at(f64::from(w.x), f64::from(w.y))) {
        view.chosen = Some(b.id);
    }
    let k = if settings.calm || !drag.eq(&Vec2::ZERO) { 1.0 } else { ease(14.0, time.delta_secs().min(0.1)) };
    view.now.centre += (view.goal.centre - view.now.centre) * k;
    view.now.scale *= (view.goal.scale / view.now.scale).powf(k);
}

pub fn draw(
    client: Res<Client>,
    settings: Res<Settings>,
    streets: Res<Streets>,
    icons: Res<Icons>,
    guide: Res<Guide>,
    view: Res<MapView>,
    windows: Query<&Window>,
    args: Res<harness::Args>,
    scale: Res<UiScale>,
    mut root: Query<&mut Visibility, (With<MapRoot>, Without<Label>, Without<minimap::Mark>)>,
    sheet: Query<&MaterialNode<ChartMaterial>, With<Sheet>>,
    mut materials: ResMut<Assets<ChartMaterial>>,
    mut labels: Query<(&Label, &mut UiTransform, &mut Visibility), Without<minimap::Mark>>,
    mut marks: Marks,
) {
    let open = client.stage == Stage::Map;
    for mut v in &mut root {
        v.set_if_neq(if open { Visibility::Inherited } else { Visibility::Hidden });
    }
    let (Some(frame), true) = (&client.frame, open) else { return };
    let room = glass(screen(&windows, &args) / scale.0).size();
    let lens = view.now;
    if let Some(mut m) = sheet.iter().next().and_then(|h| materials.get_mut(&h.0)) {
        let look = &mut m.look;
        look.aim(&lens, room);
        look.time = if settings.calm { 0.0 } else { client.stage_age };
        look.lead(&guide.route);
        look.chosen = view.chosen.map_or(-1.0, |c| c as f32);
        minimap::tint(look, frame);
    }
    let edge = room * 0.5 + 60.0;
    let names = !view.hidden.contains(&Filter::Names);
    for (label, mut place, mut seen) in &mut labels {
        let at = lens.project(label.at);
        let on = names && lens.scale > label.between.0 && lens.scale <= label.between.1 && at.abs().cmplt(edge).all();
        seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        if on {
            place.set_if_neq(UiTransform { translation: Val2::px(at.x, at.y), rotation: Rot2::radians(label.turn), ..default() });
        }
    }
    let shown: Vec<_> = FILTERS.iter().map(|f| f.0).filter(|f| !view.hidden.contains(f)).collect();
    let all = blips(&client, &guide, &streets.0, Some(&shown));
    let inside = room * 0.5 + 20.0;
    minimap::put(&mut marks, &icons, true, &all, &lens, |p, _| p.abs().cmplt(inside).all().then_some(p));
}

/// The words in the panel and below.
pub fn tell(
    mut commands: Commands,
    client: Res<Client>,
    controls: Res<Controls>,
    streets: Res<Streets>,
    icons: Res<Icons>,
    guide: Res<Guide>,
    view: Res<MapView>,
    (windows, args, scale): (Query<&Window>, Res<harness::Args>, Res<UiScale>),
    mut words: Query<(&Say, &mut Text), Without<Tips>>,
    mut tips: Query<&mut Text, With<Tips>>,
    mut mark: Query<&mut ImageNode, With<OwnerMark>>,
    filters: Query<(Entity, &Press, &Children, Has<Chosen>)>,
    mut pictures: Query<&mut ImageNode, Without<OwnerMark>>,
    mut letters: Query<&mut TextColor>,
    mut panel: Query<&mut Node, (With<Panel>, Without<Bar>)>,
    (mut bar, mut cross, mut frames, mut legend): (Query<&mut Node, With<Bar>>, Query<&mut Visibility, With<Cross>>, Query<&mut Node, (With<Glass>, Without<Panel>, Without<Bar>)>, Query<&mut Node, (With<Legend>, Without<Glass>, Without<Panel>, Without<Bar>)>),
) {
    let (Some(frame), true) = (&client.frame, client.stage == Stage::Map) else { return };
    let town = &streets.0;
    let room = screen(&windows, &args) / scale.0;
    let narrow = room.x < 560.0;
    let window = glass(room);
    for mut node in &mut frames {
        let want = Node { width: px(window.width()), height: px(window.height()), overflow: Overflow::clip(), ..at(window.min.x, OPEN, window.min.y, OPEN, default()) };
        if *node != want {
            *node = want;
        }
    }
    for mut node in &mut legend {
        let show = if room.y < 520.0 { Display::None } else { Display::Flex };
        if node.display != show {
            node.display = show;
        }
    }
    for mut node in &mut panel {
        let want = if narrow {
            Node { left: px(0.0), top: Val::Auto, width: Val::Percent(100.0), height: px(306.0), padding: UiRect::new(px(EDGE), px(EDGE), px(STEP), px(EDGE)), overflow: Overflow::clip(), ..at(0.0, 0.0, OPEN, 0.0, column(3.0)) }
        } else {
            Node { width: px(PANEL), padding: UiRect::new(px(EDGE), px(EDGE), px(66.0), px(ROOM)), overflow: Overflow::clip(), ..at(OPEN, 0.0, 0.0, 0.0, column(STEP)) }
        };
        if *node != want {
            *node = want;
        }
    }
    for mut node in &mut bar {
        let want = if narrow { at(EDGE - 8.0, EDGE - 8.0, 60.0, OPEN, column(0.0)) } else { Node { max_width: px(room.x - PANEL - EDGE), ..at(EDGE, OPEN, OPEN, EDGE - 8.0, column(STEP)) } };
        if *node != want {
            *node = want;
        }
    }
    for mut v in &mut cross {
        v.set_if_neq(if controls.device == Device::Pad { Visibility::Inherited } else { Visibility::Hidden });
    }
    let tip = match controls.device {
        Device::Keys => "Drag to move   ·   Wheel to zoom   ·   Click to set a pin",
        Device::Pad => "Left stick moves   ·   RT and LT zoom   ·   A sets a pin",
        Device::Touch => "Drag, pinch, and tap to set a pin",
    };
    for mut t in &mut tips {
        let tip = if window.height() < 200.0 || room.y < 420.0 { "" } else { tip };
        if t.0 != tip {
            t.0 = tip.into();
        }
    }
    for (e, press, children, chosen) in &filters {
        let Act::Filter(f) = press.0 else { continue };
        let on = !view.hidden.contains(&f);
        if on != chosen {
            if on {
                commands.entity(e).insert(Chosen);
            } else {
                commands.entity(e).remove::<Chosen>();
            }
        }
        let color = if on { INK } else { INK.with_alpha(0.35) };
        for c in children {
            if let Ok(mut p) = pictures.get_mut(*c)
                && p.color != color
            {
                p.color = color;
            }
            if let Ok(mut l) = letters.get_mut(*c) {
                l.set_if_neq(TextColor(color));
            }
        }
    }
    let Some(b) = view.chosen.and_then(|b| town.blocks.get(b)) else { return };
    let district = &town.districts[b.district];
    let turf = &frame.turf[b.id];
    let owner = clan_look(frame, turf.owner);
    let inside = |x: f64, z: f64| town.grid.block_at(x, z) == Some(b.id);
    for (say, mut text) in &mut words {
        let new = match say {
            Say::Name => b.name.to_uppercase(),
            Say::Owner => owner.map_or("Nobody’s yet".to_owned(), |o| o.2.to_owned()),
            Say::Mood => format!("{}. {}\n{}", district.name, vibe(&district.mood), mood(frame, b.id)),
            Say::Eats => count(town.food.iter().filter(|f| inside(f.x, f.z)).count(), "place to eat", "places to eat", "Nothing to eat. Tragic."),
            Say::Posts => match turf.marks.iter().filter(|m| **m == Some(frame.me.clan)).count() {
                3 => "All three posts smell of you".into(),
                n => format!("{n} of 3 posts smell of you"),
            },
            Say::Dry => count(town.shelters.iter().filter(|p| inside(p.x, p.z)).count(), "dry spot", "dry spots", "Nowhere to hide from rain"),
            Say::Dogs => {
                let dogs = frame.cats.iter().filter(|c| c.role == Role::Dog && inside(c.x, c.z)).count();
                count(dogs, "dog. You have been told", "dogs. Do not", "No dogs seen")
            }
            Say::Way => match (guide.pin, guide.route.is_empty()) {
                (None, true) => "No pin yet".into(),
                (Some(_), false) => format!("Your pin: {:.0} m, on foot", guide.length()),
                (Some(_), true) => "Your pin: no way there".into(),
                (None, false) => format!("The job: {:.0} m, on foot", guide.length()),
            },
        };
        let new = if *say == Say::Mood && room.y < 480.0 { String::new() } else { new };
        if text.0 != new {
            text.0 = new;
        }
    }
    for mut m in &mut mark {
        let want = owner.map_or(icons.on(Icon::Paw, FAINT), |o| icons.on(o.0, o.1));
        if m.image != want.image || m.color != want.color {
            *m = want;
        }
    }
}

fn count(n: usize, one: &str, many: &str, none: &str) -> String {
    match n {
        0 => none.to_owned(),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

fn vibe(mood: &str) -> &'static str {
    match mood {
        "industrial" => "Rust, rope and large cats.",
        "smart" => "Balconies, and opinions.",
        "dark" => "Quiet. Then not.",
        "cozy" => "Sheds, sausages, sunny walls.",
        _ => "Smells of adventure.",
    }
}

/// What the owners think of the player.
fn mood(frame: &Frame, block: usize) -> &'static str {
    let mine = frame.me.clan;
    if let Some(war) = frame.wars.iter().find(|w| w.block == block) {
        return if war.involves(mine) { "At war with you. Right now." } else { "Fighting among themselves. Lovely." };
    }
    let Some(owner) = frame.turf[block].owner else { return "Mark three posts and it is yours." };
    if owner == mine {
        return "Yours. Act like it.";
    }
    let angry = frame.cats.iter().any(|c| c.clan == Some(owner) && c.look == Some(frame.me.cat) && c.feelings.anger > 0.4);
    let held = frame.turf.iter().filter(|t| t.owner == Some(mine)).count();
    match (angry, held) {
        (true, _) => "They have seen you. They mind.",
        (_, 0) => "They do not know you. Enjoy it.",
        (_, 1..=3) => "They have heard of you.",
        _ => "They lie awake because of you.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_town_fits_on_every_screen() {
        let town = Town::first(Town::DEFAULT_SEED);
        for room in [Vec2::new(1067.0, 600.0), Vec2::new(340.0, 740.0), Vec2::new(533.0, 300.0)] {
            let lens = Lens { centre: Vec2::ZERO, yaw: NORTH, scale: widest(&town, room) };
            let corner = Vec2::new(town.grid.limit_x() as f32, town.grid.limit_z() as f32);
            assert!(lens.project(corner).abs().cmple(room * 0.5).all());
        }
    }
}
