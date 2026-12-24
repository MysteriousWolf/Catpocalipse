//! Everything that is read rather than played: title, pause, settings. The bigger pages have files of their own.

use crate::camera::CameraRig;
use crate::client::{COLORS, Client, Field, Identity, Stage, Streets};
use crate::host::Home;
use crate::icons::{Icon, Icons, MARKS};
use crate::input::{Controls, Device};
use crate::minimap::clan_look;
use crate::style::*;
use crate::settings::{Line, Settings};
use crate::ui::*;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use catsim::design::{Design, Trait};
use catsim::missions::MISSIONS;
use catsim::protocol::ClientMsg;
use catsim::world::{Order, PartnerMood, StoryMission};
use std::cell::{Cell, RefCell};

mod chapters;
mod create;
mod keys;

#[derive(Component)]
pub struct MenuRoot;
/// One line of advice at the bottom of the title. Changes by itself.
#[derive(Component)]
pub struct Advice(f32, usize);

const ADVICE: [&str; 12] = [
    "A slow blink costs nothing and means everything.",
    "Every bin is somebody’s lunch. Make it yours.",
    "Dogs can smell fear. And sausage. Mostly sausage.",
    "Lost? You are not lost. You are exploring angrily.",
    "Cat paths keep the ticks off. Tall grass does not.",
    "If you fall off a fence, you meant to.",
    "Wash when it is quiet. Nobody respects a fighter with a leaf on.",
    "Three posts make a street yours. The people who live there will cope.",
    "A hiss is free. A fight costs lunch.",
    "Drainpipes are stairs, if you believe.",
    "The big orange one shouts because he is sad. Still, run.",
    "Naps are part of the plan. They are most of the plan.",
];

/// What every page is written with.
pub struct Page<'a> {
    pub f: &'a Fonts,
    pub icons: &'a Icons,
    made: &'a RefCell<Vec<(Entity, Act)>>,
    /// The page was there a moment ago, so nothing slides in again.
    same: bool,
    wait: Cell<f32>,
    pub room: Vec2,
    pub narrow: bool,
}
impl Page<'_> {
    /// The next thing to slide in, a little after the one before.
    pub fn slide(&self) -> Fader {
        let from = Vec2::new(-46.0, 0.0);
        self.wait.set(self.wait.get() + 0.035);
        if self.same { Fader { now: 1.0, ..Fader::enter(from) } } else { Fader::enter(from).after(self.wait.get()) }
    }
    pub fn add(&self, p: &mut ChildSpawnerCommands, fader: Fader, words: &str, size: f32, act: Act) {
        p.spawn((fader, Node { flex_shrink: 0.0, ..default() })).with_children(|p| self.note(entry(p, self.f, self.icons, words, size, act), act));
    }
    /// Remembers what can be pressed, so that keys find their place again.
    pub fn note(&self, e: Entity, act: Act) {
        self.made.borrow_mut().push((e, act));
    }
    pub fn head(&self, p: &mut ChildSpawnerCommands, fader: Fader, words: &str) {
        p.spawn((fader, Node { flex_shrink: 0.0, ..default() })).with_child(self.f.title(words, HEAD, INK));
    }
    pub fn say(&self, p: &mut ChildSpawnerCommands, fader: Fader, words: String, color: Color) {
        p.spawn((fader, Node { max_width: px(420.0), margin: UiRect::bottom(px(STEP)), flex_shrink: 0.0, ..default() })).with_child(self.f.text(words, BODY, color));
    }
}

type Shown = (Stage, Settings, String, Option<Field>, [bool; 3]);

/// The screens that hang together while a game is open.
const TABS: [(Stage, Icon, &str); 5] =
    [(Stage::Map, Icon::Map, "Map"), (Stage::Paused, Icon::Job, "Missions"), (Stage::Clan, Icon::Cat, "Clan"), (Stage::Stats, Icon::Star, "Stats"), (Stage::Settings, Icon::Gear, "Settings")];

/// Faces already painted, by the seed of the cat.
#[derive(Resource, Default)]
pub struct Portraits(HashMap<u32, Handle<Image>>);
impl Portraits {
    pub fn get(&mut self, seed: u32, images: &mut Assets<Image>) -> Handle<Image> {
        self.0.entry(seed).or_insert_with(|| images.add(crate::portrait::of(seed))).clone()
    }
}

/// The name of the game. Its O is a cat, if one looks.
pub fn logo(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, size: f32) {
    p.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|p| {
        p.spawn(f.title("Catp", size, INK)).with_children(|p| {
            p.spawn(f.heavy("O", size, AMBER));
            p.spawn(f.heavy("CALYPSE", size, INK));
        });
        // Where the O stands in these letters.
        let wide = size * 0.50;
        let node = Node { width: px(wide), height: px(wide * 0.6), ..at(size * 2.215 - wide * 0.5, OPEN, size * 0.335 - wide * 0.5, OPEN, default()) };
        p.spawn((node, icons.on(Icon::Ears, AMBER)));
    });
}

/// Builds the menu for the current screen whenever something on it changed.
pub fn draw(
    mut commands: Commands,
    (fonts, icons, built): (Res<Fonts>, Res<Icons>, Res<crate::pace::Built>),
    client: Res<Client>,
    settings: Res<Settings>,
    controls: Res<Controls>,
    windows: Query<&Window>,
    args: Res<harness::Args>,
    scale: Res<UiScale>,
    mut focus: ResMut<Focus>,
    mut portraits: ResMut<Portraits>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<MenuRoot>>,
    presses: Query<&Press>,
    lists: Query<&ScrollPosition, With<Scrolls>>,
    mut shown: Local<Option<Shown>>,
) {
    let who = &client.who;
    let order = client.frame.as_ref().map(|f| f.me.order);
    let room = screen(&windows, &args) / scale.0;
    let narrow = room.x < 560.0;
    let state = format!("{}|{}|{}|{}|{}|{}|{:?}|{order:?}|{:?}|{}", who.name, who.clan, who.color, who.look, who.address, client.sorry, controls.device, client.keys_of, who.mark);
    let now = (client.stage, settings.clone(), state, client.typing, [client.saved.is_some(), client.story.is_some(), narrow]);
    if shown.as_ref() == Some(&now) {
        return;
    }
    let before = shown.as_ref().map(|s| s.0);
    let same = before == Some(now.0);
    *shown = Some(now);
    for e in &old {
        commands.entity(e).despawn();
    }
    let act = focus.on.and_then(|e| presses.get(e).ok()).map(|p| p.0).filter(|_| same);
    let scrolled = lists.iter().next().map_or(Vec2::ZERO, |s| s.0);
    focus.on = None;
    let stage = client.stage;
    if stage == Stage::Play {
        focus.shown = false;
        return;
    }
    let f = &*fonts;
    let icons = &*icons;
    let made = RefCell::new(Vec::<(Entity, Act)>::new());
    let tabbed = client.is_real && (stage.in_game() || stage == Stage::Settings);
    // Coming from another tab, only what is below the tabs moves.
    let from_tab = before.is_some_and(|b| TABS.iter().any(|t| t.0 == b));
    let fresh = |from: Vec2, wait: f32| if same { Fader { now: 1.0, ..Fader::enter(from) } } else { Fader::enter(from).after(wait) };
    let map = stage == Stage::Map;
    commands.spawn((MenuRoot, full(), GlobalZIndex(8))).with_children(|p| {
        // What is behind stays in sight on the right.
        let broad = matches!(stage, Stage::Controls | Stage::Settings);
        let picture = matches!(stage, Stage::Title | Stage::Create(_));
        if !map && (tabbed || broad || narrow && !picture) {
            p.spawn((full(), BackgroundColor(Color::srgba(0.03, 0.028, 0.035, 0.72))));
        }
        if !map {
            let width = if narrow { 100.0 } else if tabbed { 86.0 } else { 52.0 };
            let up = narrow && matches!(stage, Stage::Title | Stage::Create(_));
            p.spawn((Node { width: Val::Percent(width), ..full() }, scrim(if up { TO_TOP } else { TO_RIGHT }, if tabbed || narrow { 0.96 } else { 0.93 })));
        }
        if tabbed {
            p.spawn((Node { height: px(96.0), width: Val::Percent(100.0), ..at(0.0, OPEN, 0.0, OPEN, default()) }, scrim(TO_BOTTOM, 0.97)));
            let fader = if from_tab { Fader { now: 1.0, ..Fader::enter(Vec2::ZERO) } } else { fresh(Vec2::new(0.0, -20.0), 0.0) };
            p.spawn((fader, at(EDGE, OPEN, 12.0, OPEN, Node { align_items: AlignItems::Center, column_gap: px(if narrow { ROOM } else { 26.0 }), ..default() }))).with_children(|p| {
                let hint = |p: &mut ChildSpawnerCommands, keys, pad| {
                    let words = match controls.device {
                        Device::Keys => keys,
                        Device::Pad => pad,
                        Device::Touch => return,
                    };
                    p.spawn(f.loud(words, SMALL, FAINT));
                };
                hint(p, "Q", "LB");
                for (to, icon, name) in TABS {
                    let here = to == stage;
                    let node = Node { padding: UiRect::vertical(px(6.0)), column_gap: px(5.0), border: UiRect::bottom(px(3.0)), align_items: AlignItems::Center, min_height: px(38.0), ..default() };
                    let mut tab = p.spawn((Press(Act::Show(to)), Entry { calm: FAINT }, node, BorderColor::all(if here { AMBER } else { Color::NONE })));
                    if here {
                        tab.insert(Chosen);
                    }
                    let tab = tab.with_children(|p| {
                        if narrow {
                            p.spawn((Node { width: px(30.0), ..default() }, UiTransform::default())).with_child(icons.node(icon, 30.0, if here { AMBER } else { INK }));
                        } else {
                            p.spawn((f.title(name, ENTRY - 5.0, FAINT), UiTransform::default()));
                        }
                    });
                    made.borrow_mut().push((tab.id(), Act::Show(to)));
                }
                hint(p, "E", "RB");
            });
            if controls.device == Device::Touch || !map {
                let node = at(OPEN, EDGE - 6.0, if narrow { 58.0 } else { 10.0 }, OPEN, Node { width: px(42.0), height: px(42.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::MAX, ..default() });
                p.spawn((Press(Act::Back), Plate, node, BackgroundColor(SHADE))).with_child(icons.node(Icon::Left, 22.0, INK));
            }
        }
        if map {
            return;
        }
        // Trying things on needs the cat in sight, and the way out always at hand.
        let dressing = matches!(stage, Stage::Create(_));
        let top = if tabbed { 84.0 } else if dressing && narrow { (room.y * 0.40).round() } else { 0.0 };
        let foot = if dressing { 58.0 } else { 0.0 };
        if let Stage::Create(online) = stage {
            let page = Page { f, icons, made: &made, same, wait: Cell::new(0.1), room, narrow };
            create::foot(p, &page, online);
        }
        let list = Node {
            top: px(top),
            height: px(room.y - top - foot),
            width: if narrow { Val::Percent(100.0) } else if tabbed || broad { Val::Percent(82.0) } else { px((room.x * 0.44).max(330.0)) },
            padding: UiRect::new(px(EDGE + 14.0), px(EDGE), px(ROOM), px(EDGE + 14.0)),
            overflow: Overflow::scroll_y(),
            ..at(0.0, OPEN, top, OPEN, column(3.0))
        };
        p.spawn((Scrolls, list, ScrollPosition(if same { scrolled } else { Vec2::ZERO }))).with_children(|p| {
            let page = Page { f, icons, made: &made, same, wait: Cell::new(0.0), room, narrow };
            let mut slide = || page.slide();
            let held = |fader| (fader, Node { flex_shrink: 0.0, ..default() });
            let add = |p: &mut ChildSpawnerCommands, fader: Fader, words: &str, size: f32, act: Act| page.add(p, fader, words, size, act);
            let head = |p: &mut ChildSpawnerCommands, fader: Fader, words: &str| page.head(p, fader, words);
            let say = |p: &mut ChildSpawnerCommands, fader: Fader, words: String, color: Color| page.say(p, fader, words, color);
            // Room above and below, if there is any. A list too long for the screen begins at its beginning.
            let air = |p: &mut ChildSpawnerCommands| _ = p.spawn(Node { flex_grow: 1.0, ..default() });
            // The title stands at the bottom of a tall screen, under the animals.
            if stage == Stage::Title || !(tabbed || narrow || dressing) {
                air(p);
            }
            match stage {
                Stage::Title => {
                    let size = HUGE.min((room.x - 2.0 * EDGE - 14.0) / 5.9);
                    p.spawn(held(slide())).with_children(|p| logo(p, f, icons, size));
                    say(p, slide(), "Sixteen blocks. Nine lives. No plan.".into(), INK);
                    if !client.sorry.is_empty() {
                        say(p, slide(), client.sorry.clone(), BAD);
                    }
                    let act_one = client.story.as_ref().and_then(|s| s.story.as_ref()).map(|s| s.mission.title()).filter(|t| !t.is_empty());
                    add(p, slide(), if client.story.is_some() { "Go on with the story" } else { "Play the story" }, ENTRY, Act::Story);
                    if let Some(title) = act_one {
                        p.spawn((slide(), Node { padding: UiRect::new(px(24.0), px(0.0), px(0.0), px(GAP)), flex_shrink: 0.0, ..default() })).with_child(f.text(format!("Act one: {title}"), SMALL, FAINT));
                    }
                    if client.story.is_some() {
                        add(p, slide(), "Choose a chapter", ENTRY, Act::Chapters);
                    }
                    if let Some(s) = &client.saved {
                        add(p, slide(), &format!("Go on as {}", s.name), ENTRY, Act::Continue);
                        let turf = s.turf.iter().filter(|t| matches!(t, catsim::world::Holder::Me)).count();
                        p.spawn((slide(), Node { padding: UiRect::new(px(24.0), px(0.0), px(0.0), px(GAP)), flex_shrink: 0.0, ..default() })).with_child(f.text(format!("{}, day {}, {turf} blocks, respect {}", s.clan, s.day + 1, s.respect), SMALL, FAINT));
                    }
                    add(p, slide(), if client.saved.is_some() { "A new cat of your own" } else { "A cat of your own" }, ENTRY, Act::NewGame);
                    add(p, slide(), "Join a friend’s town", ENTRY, Act::Join);
                    add(p, slide(), "Settings", ENTRY, Act::ShowSettings);
                    add(p, slide(), "Keys and buttons", ENTRY, Act::ShowControls);
                }
                Stage::Sure(story) => {
                    head(p, slide(), "Start over?");
                    let what = if story { "Jinx will wake up hungry again, and remember nothing. So, as always." } else { "Your old cat will be forgotten. They will pretend not to care." };
                    say(p, slide(), what.into(), INK);
                    add(p, slide(), "Better not", ENTRY, Act::Back);
                    add(p, slide(), "Start over", ENTRY, Act::ReallyNew);
                }
                Stage::Create(online) => create::draw(p, &page, &client, online),
                Stage::Join => create::join(p, &page, &client, portraits.get(client.who.look, &mut images)),
                Stage::Chapters => chapters::draw(p, &page, &client),
                Stage::Paused => {
                    let two = Node { column_gap: px(44.0), row_gap: px(ROOM), flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..default() };
                    p.spawn(two).with_children(|p| {
                        p.spawn(Node { width: px(250.0), ..column(3.0) }).with_children(|p| {
                            add(p, slide(), "Keep going", ENTRY, Act::Back);
                            add(p, slide(), "Keys and buttons", ENTRY, Act::ShowControls);
                            add(p, slide(), "Save and leave", ENTRY, Act::ToTitle);
                            say(p, slide(), if client.host.can_pause() { "The town waits. It has no choice." } else { "The town does not wait. Hurry." }.into(), FAINT);
                            if !client.sorry.is_empty() {
                                say(p, slide(), client.sorry.clone(), BAD);
                            }
                        });
                        p.spawn(Node { width: px(if narrow { room.x - 60.0 } else { 400.0 }), ..column(STEP) }).with_children(|p| missions(p, f, icons, &client, &mut slide));
                    });
                }
                Stage::Clan => {
                    let two = Node { column_gap: px(44.0), row_gap: px(ROOM), flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..default() };
                    let Some(frame) = &client.frame else { return };
                    p.spawn(two).with_children(|p| {
                        p.spawn(Node { width: px(250.0), ..column(3.0) }).with_children(|p| {
                            if let Some((mark, color, name)) = clan_look(frame, Some(frame.me.clan)) {
                                p.spawn((slide(), row(STEP))).with_children(|p| {
                                    p.spawn(icons.node(mark, 40.0, color));
                                    p.spawn(f.title(name, ENTRY, INK));
                                });
                            }
                            for (words, o) in [("Follow me", Order::Follow), ("Stay", Order::Hold), ("Get them", Order::Attack)] {
                                add(p, slide(), words, ENTRY, Act::Order(o));
                            }
                            let state = match frame.me.order {
                                Order::Follow => "They are following you.",
                                Order::Hold => "They are staying put.",
                                Order::Attack => "They are picking a fight.",
                            };
                            say(p, slide(), state.into(), FAINT);
                        });
                        p.spawn(Node { width: px(if narrow { room.x - 60.0 } else { 400.0 }), ..column(STEP) }).with_children(|p| clan(p, f, icons, &client, &mut slide, &mut portraits, &mut images));
                    });
                }
                Stage::Stats => stats(p, f, icons, &client, &mut slide),
                Stage::Settings => {
                    if !tabbed {
                        head(p, slide(), "Settings");
                    }
                    for (group, lines) in Line::GROUPS {
                        p.spawn((slide(), Node { margin: UiRect::top(px(STEP)), flex_shrink: 0.0, ..default() })).with_child(f.title(group, SMALL, AMBER));
                        for line in lines {
                            let act = Act::Set(*line, 1);
                            let node = Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, max_width: px(560.0), min_height: px(38.0), column_gap: px(ROOM), flex_shrink: 0.0, border: UiRect::bottom(px(1.0)), ..default() };
                            let fader = slide();
                            let edge = BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.10));
                            p.spawn((fader, Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, ..default() })).with_children(|p| {
                                let e = p
                                    .spawn((Press(act), Sideways(act), Entry { calm: INK }, node, edge))
                                    .with_children(|p| {
                                        p.spawn((Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, ..default() }, UiTransform::default())).with_children(|p| {
                                            p.spawn(f.loud(line.label(), BODY, INK));
                                            let late = *line == Line::Quality && built.0 != settings.quality;
                                            p.spawn(if late { f.text("Fur has changed. The town follows at the next start", NOTE, AMBER) } else { f.text(line.why(), NOTE, FAINT) });
                                        });
                                        p.spawn(row(STEP)).with_children(|p| {
                                            let step = |p: &mut ChildSpawnerCommands, by: i32| {
                                                let node = Node { width: px(34.0), height: px(34.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
                                                p.spawn((Press(Act::Set(*line, by)), Inner, Lit::default(), node)).with_child((icons.node(Icon::Left, 17.0, INK), UiTransform::from_rotation(Rot2::radians(if by > 0 { std::f32::consts::PI } else { 0.0 }))));
                                            };
                                            step(p, -1);
                                            p.spawn(Node { min_width: px(if narrow { 62.0 } else { 96.0 }), justify_content: JustifyContent::Center, ..default() }).with_child((f.loud(settings.value(*line), BODY, AMBER), TextLayout::justify(Justify::Center)));
                                            step(p, 1);
                                        });
                                    })
                                    .id();
                                made.borrow_mut().push((e, act));
                            });
                        }
                    }
                    if !tabbed {
                        p.spawn(Node { height: px(STEP), flex_shrink: 0.0, ..default() });
                        p.spawn(held(slide())).with_children(|p| made.borrow_mut().push((entry(p, f, icons, "Back", ENTRY, Act::Back), Act::Back)));
                    }
                }
                Stage::Controls => keys::draw(p, &page, client.keys_of.unwrap_or(controls.device)),
                Stage::Knocking => {
                    head(p, slide(), "Knocking...");
                    say(p, slide(), "Someone will open. Or not. Cats.".into(), INK);
                    add(p, slide(), "Give up", ENTRY, Act::Back);
                }
                Stage::Play | Stage::Map => {}
            }
            if !(tabbed || narrow || dressing) {
                air(p);
            }
        });
        if stage == Stage::Title && !narrow && room.y > 560.0 {
            p.spawn((Node { width: Val::Percent(100.0), height: px(74.0), ..at(0.0, OPEN, OPEN, 0.0, default()) }, scrim(TO_TOP, 0.85)));
            p.spawn((Advice(0.0, usize::MAX), fresh(Vec2::new(0.0, 14.0), 0.4), at(EDGE + 14.0, OPEN, OPEN, 14.0, row(STEP)))).with_children(|p| {
                p.spawn(icons.node(Icon::Paw, 18.0, AMBER));
                p.spawn(f.text("", SMALL, INK));
            });
        }
    });
    let made = made.into_inner();
    // Rebuilding must not lose the place of whoever uses keys.
    let first = made.iter().find(|m| !matches!(m.1, Act::Show(_)));
    let again = made.iter().find(|m| Some(m.1) == act).or(first).filter(|_| !map);
    focus.on = again.map(|m| m.0);
    if !same {
        focus.shown = controls.device != Device::Touch && !map;
    }
}

/// A new piece of advice every few seconds.
pub fn advise(time: Res<Time<Real>>, mut boxes: Query<(&mut Advice, &mut Fader, &Children)>, mut texts: Query<&mut Text>) {
    for (mut a, mut f, children) in &mut boxes {
        a.0 += time.delta_secs();
        let new = a.1 == usize::MAX;
        if a.0 > 8.0 {
            f.on = false;
        }
        if new || (a.0 > 8.0 && f.now <= 0.0) {
            a.1 = if new { time.elapsed_secs() as usize % ADVICE.len() } else { (a.1 + 5) % ADVICE.len() };
            a.0 = 0.0;
            f.on = true;
            for c in children {
                if let Ok(mut t) = texts.get_mut(*c) {
                    t.0 = ADVICE[a.1].into();
                }
            }
        }
    }
}

/// What there is to do, what is done, and how it went.
fn missions(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, client: &Client, slide: &mut impl FnMut() -> Fader) {
    let Some(frame) = &client.frame else { return };
    let title = match (&frame.me.story, MISSIONS.get(frame.me.mission)) {
        (Some(s), _) => s.title.clone(),
        (None, Some(m)) => m.title.to_owned(),
        (None, None) => "Yours. All of it".to_owned(),
    };
    p.spawn((slide(), column(2.0))).with_children(|p| {
        p.spawn(f.title("Now", SMALL, AMBER));
        p.spawn(f.title(title, HEAD, INK));
        p.spawn(f.loud("", BODY, INK)).with_children(|p| {
            for (piece, loud) in marked(&crate::hud::job(frame)) {
                p.spawn(f.span(piece, BODY, if loud { AMBER } else { INK }));
            }
        });
    });
    p.spawn(Node { height: px(STEP), ..default() });
    let mut one = |icon, color, title: &str, note: String, ink: Color| {
        p.spawn((slide(), Node { min_height: px(28.0), ..row(10.0) })).with_children(|p| {
            p.spawn(icons.node(icon, 20.0, color));
            p.spawn(Node { width: px(190.0), flex_shrink: 0.5, ..default() }).with_child(f.loud(title, BODY, ink));
            p.spawn(f.text(note, SMALL, FAINT));
        });
    };
    if client.in_story {
        use StoryMission::*;
        let saved = client.story.as_ref().and_then(|s| s.story.as_ref());
        for m in [Lunch, WhoseBin, TheOrder, BrickByBrick] {
            let record = saved.and_then(|s| s.record.iter().find(|r| r.mission == m));
            let now = frame.me.story.as_ref().is_some_and(|s| s.title == m.title());
            let last = record.is_none() && !now;
            match record {
                Some(r) => one(Icon::Star, AMBER, m.title(), format!("{}, {}", if r.loud { "loud" } else { "quiet" }, if r.rough { "rough" } else { "clean" }), INK),
                None if now => one(Icon::Job, AMBER, m.title(), "Now".into(), INK),
                None => one(Icon::Paw, FAINT, "?", "Later. If you live.".into(), FAINT),
            }
            // What comes after that is nobody's business yet.
            if last {
                break;
            }
        }
    } else {
        for (i, m) in MISSIONS.iter().enumerate() {
            let at = frame.me.mission;
            match i {
                i if i < at => one(Icon::Star, AMBER, m.title, format!("+{} respect", m.reward), INK),
                i if i == at => one(Icon::Job, AMBER, m.title, frame.me.progress.map_or(String::new(), |p| format!("{} of {}", p.0, p.1)), INK),
                i if i == at + 1 => one(Icon::Paw, FAINT, m.title, "Next".into(), FAINT),
                _ => {}
            }
        }
    }
}

fn clan(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, client: &Client, slide: &mut impl FnMut() -> Fader, portraits: &mut Portraits, images: &mut Assets<Image>) {
    let Some(frame) = &client.frame else { return };
    let partner = frame.me.partner.as_ref();
    let mut mates: Vec<_> = frame.cats.iter().filter(|c| c.clan == Some(frame.me.clan) || partner.is_some_and(|p| p.id == c.id)).collect();
    mates.sort_by_key(|c| (c.id != frame.me.cat, partner.is_none_or(|p| p.id != c.id), c.id));
    p.spawn(slide()).insert(Node::default()).with_child(f.text(format!("{} cats. Food for {}.", mates.len(), frame.me.cap), BODY, FAINT));
    for c in mates.iter().take(10) {
        let me = c.id == frame.me.cat;
        let friend = partner.filter(|p| p.id == c.id);
        let what = match (me, friend.map(|p| p.mood)) {
            (true, _) => "You".to_owned(),
            (_, Some(PartnerMood::Fond)) => "Likes you. Do not mention it".into(),
            (_, Some(PartnerMood::Fine)) => "With you. For now, she says".into(),
            (_, Some(PartnerMood::Sulking)) => "Sulking. Try a slow blink".into(),
            (_, Some(PartnerMood::Gone)) => "Walked out. Go and make up".into(),
            _ if c.hunger > 0.7 => "Hungry. Looking at you".into(),
            _ if c.health < 50.0 => "Hurt. Being brave about it".into(),
            _ => ["Fine. Suspiciously", "Asleep on the inside", "Ready. For lunch", "Knows a shortcut"][c.seed as usize % 4].into(),
        };
        p.spawn((slide(), row(12.0))).with_children(|p| {
            p.spawn((Node { width: px(50.0), height: px(50.0), flex_shrink: 0.0, ..default() }, ImageNode::new(portraits.get(c.seed, images))));
            p.spawn(Node { min_width: px(230.0), ..column(1.0) }).with_children(|p| {
                p.spawn(f.loud(c.name.clone(), BODY, INK));
                p.spawn(f.text(what, SMALL, FAINT));
                p.spawn((Node { width: px(130.0), height: px(4.0), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.18)))).with_child((Node { width: Val::Percent(c.health.clamp(0.0, 100.0) as f32), height: Val::Percent(100.0), ..default() }, BackgroundColor(if c.health < 40.0 { BAD } else { GOOD })));
            });
        });
    }
    if !frame.me.fallen.is_empty() {
        p.spawn((slide(), row(10.0))).with_children(|p| {
            p.spawn(icons.node(Icon::Heart, 20.0, FAINT));
            p.spawn(f.text(format!("Gone, not forgotten: {}.", frame.me.fallen.join(", ")), SMALL, FAINT));
        });
    }
}

fn stats(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, client: &Client, slide: &mut impl FnMut() -> Fader) {
    let Some(frame) = &client.frame else { return };
    let s = &frame.me.stats;
    let held = frame.turf.iter().filter(|t| t.owner == Some(frame.me.clan)).count() as u32;
    let all: [(Icon, u32, &str, &str); 9] = [
        (Icon::Star, frame.me.respect, "Respect", "They nod when you pass"),
        (Icon::Map, held, "Blocks held", "The people think they own them"),
        (Icon::Belly, s.eaten, "Things eaten", "Some of them were food"),
        (Icon::Heart, s.friends, "Strays won over", "One blink at a time"),
        (Icon::Post, s.posts, "Posts marked", "Signed, sealed, sprayed"),
        (Icon::Fish, s.caught, "Prey caught", "Fair and square and small"),
        (Icon::Claw, s.takeovers, "Takeovers", "They had it coming"),
        (Icon::Paw, s.defended, "Streets defended", "Not on your watch"),
        (Icon::Bin, s.broken, "Things broken", "It was like that already"),
    ];
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(ROOM), row_gap: px(ROOM + 4.0), max_width: px(790.0), flex_shrink: 0.0, ..default() }).with_children(|p| {
        for (icon, n, name, joke) in all {
            p.spawn((slide(), Node { width: px(224.0), align_items: AlignItems::FlexStart, ..row(12.0) })).with_children(|p| {
                p.spawn((Node { width: px(34.0), height: px(34.0), margin: UiRect::top(px(14.0)), flex_shrink: 0.0, ..default() }, icons.on(icon, AMBER)));
                p.spawn(column(0.0)).with_children(|p| {
                    p.spawn(f.title(n.to_string(), HEAD + 8.0, INK));
                    p.spawn(f.loud(name, BODY, INK));
                    p.spawn(f.text(joke, NOTE + 1.0, FAINT));
                });
            });
        }
    });
}

fn start(client: &mut Client, rig: &mut CameraRig) {
    client.keys_of = None;
    client.is_real = true;
    client.sorry.clear();
    client.go(Stage::Play);
    *rig = CameraRig::default();
}

/// Does what was pressed.
pub fn decide(
    mut said: MessageReader<Pressed>,
    mut client: ResMut<Client>,
    mut settings: ResMut<Settings>,
    mut rig: ResMut<CameraRig>,
    controls: Res<Controls>,
    streets: Res<Streets>,
    time: Res<Time<Real>>,
) {
    if controls.flip_view {
        settings.first_person ^= true;
    }
    let seed = streets.0.seed;
    for Pressed(act) in said.read().copied() {
        let client = &mut *client;
        let mut dressed = false;
        match act {
            Act::Continue => {
                if let Some(save) = &client.saved {
                    client.host = Box::new(Home::resume(save));
                    client.in_story = false;
                    client.replay = false;
                    start(client, &mut rig);
                }
            }
            Act::StoryOver => client.go(Stage::Sure(true)),
            Act::Story => {
                client.host = match (&client.story, client.mission) {
                    (_, Some(mission)) => Box::new(Home::mission(seed, mission)),
                    (Some(save), None) => Box::new(Home::resume(save)),
                    (None, None) => Box::new(Home::story(seed)),
                };
                client.in_story = true;
                client.replay = false;
                start(client, &mut rig);
                client.save();
            }
            Act::ReallyNew if client.stage == Stage::Sure(true) => {
                client.host = Box::new(Home::story(seed));
                client.in_story = true;
                client.replay = false;
                start(client, &mut rig);
                client.save();
            }
            Act::Swap => client.host.send(ClientMsg::Switch),
            Act::NewGame if client.saved.is_some() => client.go(Stage::Sure(false)),
            Act::NewGame | Act::ReallyNew => {
                *rig = CameraRig::default();
                client.go(Stage::Create(false));
                client.host = Box::new(Home::new(seed, &client.who.join()));
            }
            Act::Join => {
                client.sorry.clear();
                client.go(Stage::Join);
            }
            Act::DressUp => {
                client.host = Box::new(Home::new(seed, &client.who.join()));
                *rig = CameraRig::default();
                client.go(Stage::Create(true));
            }
            Act::Chapters => client.go(Stage::Chapters),
            Act::Replay(mission) => {
                client.host = Box::new(Home::mission(seed, mission));
                client.in_story = true;
                client.replay = true;
                start(client, &mut rig);
            }
            Act::KeysFor(device) => client.keys_of = Some(device),
            Act::Begin => {
                client.host = Box::new(Home::new(seed, &client.who.join()));
                client.in_story = false;
                client.replay = false;
                start(client, &mut rig);
                client.save();
            }
            Act::JoinNow => match crate::net::knock(&client.who.address, client.who.join(), seed) {
                Ok(host) => {
                    client.host = host;
                    client.sorry.clear();
                    client.go(Stage::Knocking);
                }
                Err(why) => client.sorry = why,
            },
            Act::Back => {
                let to = match client.stage {
                    Stage::Paused | Stage::Map | Stage::Clan | Stage::Stats => Stage::Play,
                    // As a tab it closes like the others.
                    Stage::Settings if client.is_real => Stage::Play,
                    Stage::Settings | Stage::Controls => client.before,
                    Stage::Knocking => {
                        client.host = Box::new(Home::new(seed, &client.who.join()));
                        Stage::Join
                    }
                    Stage::Create(true) => Stage::Join,
                    Stage::Sure(true) => Stage::Chapters,
                    _ => Stage::Title,
                };
                if client.typing.take().is_none() {
                    client.go(to);
                }
            }
            Act::Pause => {
                client.go(Stage::Paused);
                client.save();
            }
            Act::Map => client.go(Stage::Map),
            Act::Show(to) => client.go(to),
            Act::Turn(by) => {
                if client.is_real
                    && let Some(i) = TABS.iter().position(|t| t.0 == client.stage)
                {
                    client.go(TABS[(i as i32 + by).rem_euclid(TABS.len() as i32) as usize].0);
                }
            }
            Act::ShowSettings | Act::ShowControls => {
                client.before = client.stage;
                client.go(if act == Act::ShowSettings { Stage::Settings } else { Stage::Controls });
            }
            Act::ToTitle => {
                client.save();
                client.leave(seed);
                client.go(Stage::Title);
            }
            Act::Pick(which, value) => dressed = client.who.wear(which, value),
            Act::Step(which, by) => {
                let steps = i32::from(which.steps());
                let now = i32::from(client.who.design().get(which)) + by;
                // Colours go round, sliders end.
                let round = matches!(which, Trait::Coat | Trait::Eyes | Trait::Pattern);
                dressed = client.who.wear(which, if round { now.rem_euclid(steps) } else { now.clamp(0, steps - 1) } as u8);
            }
            Act::Random => {
                let n = time.elapsed().subsec_nanos() ^ time.elapsed().as_secs() as u32;
                client.who.look = Design::random(n).pack();
                dressed = true;
            }
            Act::PickColor(n) => {
                client.who.color = usize::from(n) % COLORS.len();
                dressed = true;
            }
            Act::PickMark(n) => {
                client.who.mark = n % MARKS.len() as u8;
                dressed = true;
            }
            Act::StepColor(by) => {
                client.who.color = (client.who.color as i32 + by).rem_euclid(COLORS.len() as i32) as usize;
                dressed = true;
            }
            Act::StepMark(by) => {
                client.who.mark = (i32::from(client.who.mark) + by).rem_euclid(MARKS.len() as i32) as u8;
                dressed = true;
            }
            Act::NextName => client.who.name = other(&time, &client.who.name, |i| i.name),
            Act::NextClan => client.who.clan = other(&time, &client.who.clan, |i| i.clan),
            Act::EditName => edit(client, Field::Name),
            Act::EditClan => edit(client, Field::Clan),
            Act::EditAddress => edit(client, Field::Address),
            Act::Set(line, by) => settings.step(line, by),
            Act::Order(o) => {
                client.host.send(ClientMsg::Order { o });
            }
            Act::Filter(_) | Act::Zoom(_) | Act::Hold(_) => {}
        }
        if dressed {
            let join = client.who.join();
            client.host.dress(&join);
            // Try it out.
            client.speaks |= matches!(act, Act::Pick(Trait::Voice, _) | Act::Step(Trait::Voice, _));
        }
    }
}

/// A random pick that is not the current one.
fn other(time: &Time<Real>, old: &str, part: fn(Identity) -> String) -> String {
    let start = time.elapsed().subsec_nanos() ^ time.elapsed().as_secs() as u32;
    let picks = (0..8u32).map(|k| part(Identity::random(start.wrapping_add(k * 7_919_113))));
    picks.into_iter().find(|p| p != old).unwrap_or_else(|| old.to_owned())
}

fn text_of(who: &mut Identity, field: Field) -> &mut String {
    match field {
        Field::Name => &mut who.name,
        Field::Clan => &mut who.clan,
        Field::Address => &mut who.address,
    }
}
const LONGEST: [usize; 3] = [20, 20, 120];

#[cfg(target_arch = "wasm32")]
fn edit(client: &mut Client, field: Field) {
    // The browser's own box, for it brings up the keyboard on phones.
    let label = ["Name", "Clan", "Address"][field as usize];
    let text = text_of(&mut client.who, field);
    let answer = web_sys::window().and_then(|w| w.prompt_with_message_and_default(label, text).ok()).flatten();
    if let Some(new) = answer {
        *text = new.trim().chars().take(LONGEST[field as usize]).collect();
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn edit(client: &mut Client, field: Field) {
    client.typing = if client.typing == Some(field) { None } else { Some(field) };
}

/// Typing into the open field.
pub fn type_in(mut keys: MessageReader<KeyboardInput>, mut client: ResMut<Client>) {
    let Some(field) = client.typing else {
        keys.clear();
        return;
    };
    for key in keys.read().filter(|k| k.state == ButtonState::Pressed) {
        let text = text_of(&mut client.who, field);
        match &key.logical_key {
            Key::Backspace => {
                text.pop();
            }
            Key::Space => text.push(' '),
            Key::Character(c) => text.push_str(c),
            _ => continue,
        }
        *text = text.chars().take(LONGEST[field as usize]).collect();
    }
}
