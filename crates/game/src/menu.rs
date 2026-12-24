//! Title, new game, pause, settings and the list of keys.

use crate::camera::CameraRig;
use crate::client::{COLORS, Client, Field, Identity, Stage, Streets};
use crate::host::Home;
use crate::hud::rgb;
use crate::input::{Controls, Device};
use crate::settings::{Line, Settings};
use crate::ui::*;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use catsim::protocol::ClientMsg;

#[derive(Component)]
pub struct MenuRoot;

type Shown = (Stage, Settings, String, Option<Field>, [bool; 2]);

fn blurb(client: &Client) -> String {
    let mut lines = Vec::new();
    if let Some(s) = client.story.as_ref().and_then(|s| s.story.as_ref()) {
        lines.push(match s.mission.title() {
            "" => "The story: act one is done. The town is yours to annoy.".to_owned(),
            title => format!("The story: {title}"),
        });
    }
    if let Some(s) = &client.saved {
        let turf = s.turf.iter().filter(|t| matches!(t, catsim::world::Holder::Me)).count();
        lines.push(format!("{} of {}. Day {}, {turf} blocks, respect {}.", s.name, s.clan, s.day + 1, s.respect));
    }
    if lines.is_empty() {
        lines.push("Sixteen blocks. Nine lives. No plan.".into());
    }
    lines.join("\n")
}

/// Builds the menu for the current screen whenever something on it changed.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    fonts: Res<Fonts>,
    client: Res<Client>,
    settings: Res<Settings>,
    controls: Res<Controls>,
    mut focus: ResMut<Focus>,
    old: Query<Entity, With<MenuRoot>>,
    presses: Query<&Press>,
    lists: Query<&ScrollPosition, (With<Scrolls>, Without<crate::hud::MapRoot>)>,
    mut shown: Local<Option<Shown>>,
) {
    let who = &client.who;
    let state = format!("{}|{}|{}|{}|{}|{}|{:?}", who.name, who.clan, who.color, who.look, who.address, client.sorry, controls.device);
    let now = (client.stage, settings.clone(), state, client.typing, [client.saved.is_some(), client.story.is_some()]);
    if shown.as_ref() == Some(&now) {
        return;
    }
    let same = shown.as_ref().is_some_and(|s| s.0 == now.0);
    *shown = Some(now);
    for e in &old {
        commands.entity(e).despawn();
    }
    let act = focus.on.and_then(|e| presses.get(e).ok()).map(|p| p.0).filter(|_| same);
    let scrolled = lists.iter().next().map_or(Vec2::ZERO, |s| s.0);
    focus.on = None;
    if matches!(client.stage, Stage::Play | Stage::Map) {
        return;
    }
    let f = &*fonts;
    let mut made = Vec::new();
    let root = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        padding: pad(18.0, 12.0),
        align_items: AlignItems::Center,
        ..default()
    };
    let title = client.stage == Stage::Title;
    let shade = Color::srgba(0.03, 0.03, 0.05, if title || matches!(client.stage, Stage::Create(_)) { 0.0 } else { 0.45 });
    commands.spawn((MenuRoot, root, BackgroundColor(shade), GlobalZIndex(8))).with_children(|p| {
        let list = Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(6.0),
            padding: pad(18.0, 14.0),
            width: px(if client.stage == Stage::Settings || client.stage == Stage::Controls { 380.0 } else { 292.0 }),
            max_width: Val::Percent(100.0),
            max_height: Val::Percent(100.0),
            overflow: Overflow::scroll_y(),
            border_radius: BorderRadius::all(px(10.0)),
            ..default()
        };
        let at = ScrollPosition(if same { scrolled } else { Vec2::ZERO });
        p.spawn((Scrolls, list, at, BackgroundColor(SHADE))).with_children(|p| {
            let mut add = |p: &mut ChildSpawnerCommands, words: &str, act: Act| {
                let e = button(p, f, words, act);
                made.push((e, act));
                e
            };
            match client.stage {
                Stage::Title => {
                    p.spawn(f.loud("CATPOCALYPSE", 42.0, AMBER));
                    p.spawn(f.text(blurb(&client), 17.0, INK));
                    if !client.sorry.is_empty() {
                        p.spawn(f.text(client.sorry.clone(), 16.0, BAD));
                    }
                    add(p, if client.story.is_some() { "Go on with the story" } else { "Play the story" }, Act::Story);
                    if let Some(s) = &client.saved {
                        add(p, &format!("Go on as {}", s.name), Act::Continue);
                    }
                    add(p, if client.saved.is_some() { "A new cat of your own" } else { "A cat of your own" }, Act::NewGame);
                    add(p, "Join a friend's town", Act::Join);
                    add(p, "Settings", Act::ShowSettings);
                    add(p, "Keys and buttons", Act::ShowControls);
                    if client.story.is_some() {
                        add(p, "Start the story over", Act::StoryOver);
                    }
                }
                Stage::Sure(story) => {
                    p.spawn(f.loud("Start over?", 28.0, AMBER));
                    let what = if story { "Jinx will wake up hungry again, and remember nothing. So, as always." } else { "Your old cat will be forgotten. They will pretend not to care." };
                    p.spawn(f.text(what, 17.0, INK));
                    add(p, "Better not", Act::Back);
                    add(p, "Start over", Act::ReallyNew);
                }
                Stage::Create(online) => {
                    p.spawn(f.loud(if online { "Who is knocking?" } else { "Who are you?" }, 28.0, AMBER));
                    let field = |field, label: &str, value: &str| {
                        let cursor = if client.typing == Some(field) { "_" } else { "" };
                        format!("{label}: {value}{cursor}")
                    };
                    add(p, &field(Field::Name, "Name", &who.name), Act::EditName);
                    add(p, &field(Field::Clan, "Clan", &who.clan), Act::EditClan);
                    p.spawn(Node { column_gap: px(6.0), row_gap: px(6.0), flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..default() }).with_children(|p| {
                        add(p, "Other name", Act::NextName);
                        add(p, "Other clan", Act::NextClan);
                    });
                    p.spawn(Node { column_gap: px(6.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|p| {
                        add(p, "<", Act::NextLook(-1));
                        p.spawn(f.text("Another coat", 17.0, INK));
                        add(p, ">", Act::NextLook(1));
                        let c = COLORS[who.color % COLORS.len()];
                        p.spawn((Node { width: px(20.0), height: px(20.0), border_radius: BorderRadius::all(px(10.0)), margin: UiRect::left(px(10.0)), ..default() }, BackgroundColor(rgb(c))));
                        add(p, "Clan colour", Act::NextColor(1));
                    });
                    if online {
                        let address = if who.address.is_empty() { "ws://..." } else { &who.address };
                        add(p, &field(Field::Address, "Address", address), Act::EditAddress);
                        add(p, "Knock", Act::JoinNow);
                    } else {
                        add(p, "Out you go", Act::Begin);
                    }
                    add(p, "Back", Act::Back);
                }
                Stage::Paused => {
                    p.spawn(f.loud("Nap time", 28.0, AMBER));
                    p.spawn(f.text(if client.host.can_pause() { "The town waits. It has no choice." } else { "The town does not wait. Hurry." }, 17.0, INK));
                    add(p, "Keep going", Act::Back);
                    add(p, "Settings", Act::ShowSettings);
                    add(p, "Keys and buttons", Act::ShowControls);
                    add(p, "Save and leave", Act::ToTitle);
                    if !client.sorry.is_empty() {
                        p.spawn(f.text(client.sorry.clone(), 16.0, BAD));
                    }
                }
                Stage::Settings => {
                    p.spawn(f.loud("Settings", 28.0, AMBER));
                    for line in Line::ALL {
                        let act = Act::Set(line, 1);
                        let e = p
                            .spawn((Press(act), Row(line), Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: pad(12.0, 6.0), min_height: px(34.0), column_gap: px(12.0), border_radius: BorderRadius::all(px(6.0)), flex_shrink: 0.0, ..default() }, BackgroundColor(SHADE)))
                            .with_children(|p| {
                                p.spawn(f.loud(line.label(), 17.0, INK));
                                p.spawn(Node { column_gap: px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|p| {
                                    p.spawn(f.text(settings.value(line), 17.0, AMBER));
                                    p.spawn((Press(Act::Set(line, -1)), Node { padding: pad(9.0, 2.0), border_radius: BorderRadius::all(px(5.0)), ..default() }, BackgroundColor(SHADE))).with_child(f.loud("-", 17.0, INK));
                                    p.spawn((Press(Act::Set(line, 1)), Node { padding: pad(9.0, 2.0), border_radius: BorderRadius::all(px(5.0)), ..default() }, BackgroundColor(SHADE))).with_child(f.loud("+", 17.0, INK));
                                });
                            })
                            .id();
                        made.push((e, act));
                    }
                    p.spawn(f.text("A new picture setting counts from the next start.", 15.0, FAINT));
                    let e = button(p, f, "Back", Act::Back);
                    made.push((e, Act::Back));
                }
                Stage::Controls => {
                    p.spawn(f.loud("Keys and buttons", 28.0, AMBER));
                    for (what, how) in keys(controls.device) {
                        p.spawn(Node { column_gap: px(10.0), flex_shrink: 0.0, ..default() }).with_children(|p| {
                            p.spawn(Node { width: px(130.0), flex_shrink: 0.0, ..default() }).with_child(f.loud(*how, 16.0, AMBER));
                            p.spawn(f.text(*what, 16.0, INK));
                        });
                    }
                    add(p, "Back", Act::Back);
                }
                Stage::Knocking => {
                    p.spawn(f.loud("Knocking...", 28.0, AMBER));
                    p.spawn(f.text("Someone will open. Or not. Cats.", 17.0, INK));
                    add(p, "Give up", Act::Back);
                }
                Stage::Play | Stage::Map => {}
            }
        });
    });
    // Rebuilding must not lose the place of whoever uses keys.
    let again = made.iter().find(|m| Some(m.1) == act).or(made.first());
    focus.on = again.map(|m| m.0);
}

fn keys(device: Device) -> &'static [(&'static str, &'static str)] {
    match device {
        Device::Pad => &[
            ("Walk", "Left stick"),
            ("Look around", "Right stick"),
            ("Run", "RT, or press the stick"),
            ("Sneak", "LT"),
            ("Leap. Hold for more", "A"),
            ("Swipe", "X"),
            ("Eat, mark, pick up", "Y"),
            ("Slow blink. It means love", "B"),
            ("Signature trick", "RB"),
            ("Hiss", "LB"),
            ("Meow, or be the other cat", "D-pad left"),
            ("Clan: come, stay, attack", "D-pad up, down, right"),
            ("Eyes of a cat", "Press right stick"),
            ("Map", "Select"),
            ("Pause", "Start"),
        ],
        Device::Touch => &[
            ("Walk. Push far to run", "Left thumb"),
            ("Look around", "Right thumb"),
            ("Hold for a bigger leap", "Leap"),
            ("Claws", "Swipe"),
            ("Sneak while held", "Stalk"),
            ("Eat, mark, pick up", "Use"),
            ("Slow blink. It means love", "Blink"),
            ("Signature trick", "Trick"),
            ("Lick off ticks. Hold still", "Wash"),
            ("Be the other cat", "Swap"),
        ],
        Device::Keys => &[
            ("Walk", "W A S D"),
            ("Look around", "Mouse"),
            ("Run", "Shift"),
            ("Sneak", "C or right click"),
            ("Leap. Hold for more", "Space"),
            ("Swipe", "Click or J"),
            ("Eat, mark, pick up", "E"),
            ("Slow blink. It means love", "F"),
            ("Signature trick", "R"),
            ("Hiss", "Q"),
            ("Meow", "V"),
            ("Wash. Gets ticks off", "G"),
            ("Be the other cat", "X"),
            ("Clan: come, stay, attack", "1  2  3"),
            ("Eyes of a cat", "T"),
            ("Map", "Tab or M"),
            ("Pause", "Escape or P"),
        ],
    }
}

fn start(client: &mut Client, rig: &mut CameraRig) {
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
                start(client, &mut rig);
                client.save();
            }
            Act::ReallyNew if client.stage == Stage::Sure(true) => {
                client.host = Box::new(Home::story(seed));
                client.in_story = true;
                start(client, &mut rig);
                client.save();
            }
            Act::Swap => client.host.send(ClientMsg::Switch),
            Act::NewGame if client.saved.is_some() => client.go(Stage::Sure(false)),
            Act::NewGame | Act::ReallyNew => {
                client.go(Stage::Create(false));
                client.host = Box::new(Home::new(seed, &client.who.join()));
            }
            Act::Join => client.go(Stage::Create(true)),
            Act::Begin => {
                client.host = Box::new(Home::new(seed, &client.who.join()));
                client.in_story = false;
                start(client, &mut rig);
                client.save();
            }
            Act::JoinNow => match crate::net::knock(&client.who.address, client.who.join(), seed) {
                Ok(host) => {
                    client.host = host;
                    client.sorry.clear();
                    client.go(Stage::Knocking);
                }
                Err(why) => {
                    client.sorry = why;
                    client.go(Stage::Title);
                }
            },
            Act::Back => {
                let to = match client.stage {
                    Stage::Paused | Stage::Map => Stage::Play,
                    Stage::Settings | Stage::Controls => client.before,
                    Stage::Knocking => {
                        client.host = Box::new(Home::new(seed, &client.who.join()));
                        Stage::Title
                    }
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
            Act::ShowSettings | Act::ShowControls => {
                client.before = client.stage;
                client.go(if act == Act::ShowSettings { Stage::Settings } else { Stage::Controls });
            }
            Act::ToTitle => {
                client.save();
                client.is_real = false;
                client.host = crate::client::backdrop(client.story.as_ref().or(client.saved.as_ref()), seed, &client.who);
                client.go(Stage::Title);
            }
            Act::NextLook(by) => {
                client.who.look = (client.who.look as i32 + by).rem_euclid(1000) as u32;
                dressed = true;
            }
            Act::NextColor(by) => {
                client.who.color = (client.who.color as i32 + by).rem_euclid(COLORS.len() as i32) as usize;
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
                if client.stage == Stage::Map {
                    client.go(Stage::Play);
                }
            }
            Act::Hold(_) => {}
        }
        if dressed {
            let join = client.who.join();
            client.host.dress(&join);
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
