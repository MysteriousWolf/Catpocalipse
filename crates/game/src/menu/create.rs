//! A cat of one's own: it stands on a turntable while its coat, eyes, build, age and voice are chosen.
//! And the page for visiting somebody else's town.

use super::Page;
use crate::client::{COLORS, Client, Field};
use crate::icons::MARKS;
use crate::looks::coat::{eye, swatch};
use crate::style::*;
use crate::ui::{Act, Entry, Inner, Plate, Press, Sideways};
use bevy::prelude::*;
use catsim::design::Trait;

const COATS: [&str; 8] = ["Ginger", "Cream", "Brown", "Grey", "Black", "Smoke", "Chocolate", "Dark mask"];
const PATTERNS: [&str; 5] = ["Plain", "Stripes", "Swirls", "Flecks", "Patches"];
const WHITES: [&str; 7] = ["None", "Bib", "Bib and socks", "Boots", "Half and half", "Mostly", "All of it"];
const HAIRS: [&str; 3] = ["Short", "Medium", "Long"];
const EYES: [&str; 6] = ["Olive", "Copper", "Amber", "Green", "Blue", "Gold"];
const BUILDS: [&str; 7] = ["Skinny", "Lean", "Slim", "Normal", "Solid", "Round", "Magnificent"];
const AGES: [&str; 3] = ["Young", "Grown", "Old"];
const VOICES: [&str; 7] = ["Gravel", "Deep", "Low", "Normal", "Bright", "High", "Squeaky toy"];

fn word(which: Trait, n: u8) -> &'static str {
    let list: &[&str] = match which {
        Trait::Coat => &COATS,
        Trait::Pattern => &PATTERNS,
        Trait::White => &WHITES,
        Trait::Hair => &HAIRS,
        Trait::Eyes => &EYES,
        Trait::Build => &BUILDS,
        Trait::Age => &AGES,
        Trait::Voice => &VOICES,
    };
    list[usize::from(n) % list.len()]
}
const fn label(which: Trait) -> &'static str {
    match which {
        Trait::Coat => "Coat",
        Trait::Pattern => "Markings",
        Trait::White => "White",
        Trait::Hair => "Hair",
        Trait::Eyes => "Eyes",
        Trait::Build => "Build",
        Trait::Age => "Age",
        Trait::Voice => "Voice",
    }
}

/// A small round button, ringed when chosen.
fn dot(p: &mut ChildSpawnerCommands, act: Act, chosen: bool, colors: [Color; 2], inside: impl FnOnce(&mut ChildSpawnerCommands)) {
    let ring = Node { width: px(27.0), height: px(27.0), padding: UiRect::all(px(2.0)), border: UiRect::all(px(2.0)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() };
    let halves = LinearGradient::to_right(vec![ColorStop::percent(colors[0], 50.0), ColorStop::percent(colors[1], 50.0)]);
    p.spawn((Press(act), Inner, ring, BorderColor::all(if chosen { INK } else { Color::NONE }))).with_children(|p| {
        p.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundGradient::from(halves)));
        p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..at(0.0, 0.0, 0.0, 0.0, default()) }).with_children(inside);
    });
}

/// One line: what it is, the choices, and the name of the chosen one.
fn line(p: &mut ChildSpawnerCommands, page: &Page, act: Act, name: &str, chosen: &str, choices: impl FnOnce(&mut ChildSpawnerCommands)) {
    let f = page.f;
    p.spawn((page.slide(), Node { flex_shrink: 0.0, ..default() })).with_children(|p| {
        let node = Node { min_height: px(33.0), column_gap: px(STEP), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() };
        let e = p
            .spawn((Press(act), Sideways(act), Entry { calm: INK }, node))
            .with_children(|p| {
                p.spawn(Node { width: px(68.0), flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
                    p.spawn(f.loud(name, SMALL, INK));
                    if page.narrow && !chosen.is_empty() {
                        p.spawn((f.text(chosen, NOTE - 2.0, FAINT), TextLayout::no_wrap()));
                    }
                });
                p.spawn((Node { width: px(222.0), column_gap: px(1.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }, UiTransform::default())).with_children(choices);
                if !page.narrow {
                    p.spawn((f.text(chosen, NOTE, FAINT), TextLayout::no_wrap()));
                }
            })
            .id();
        page.note(e, act);
    });
}

fn slider(p: &mut ChildSpawnerCommands, page: &Page, which: Trait, now: u8) {
    let steps = which.steps();
    line(p, page, Act::Step(which, 1), label(which), word(which, now), |p| {
        // Where it says how much, everything up to here is lit. Where it only says which, just this one.
        let much = matches!(which, Trait::White | Trait::Build | Trait::Voice);
        for n in 0..steps {
            let lit = if much { n <= now } else { n == now };
            let tall = if n == now { 16.0 } else { 7.0 };
            // The finger gets more to hit than the eye gets to see.
            p.spawn((Press(Act::Pick(which, n)), Inner, Node { flex_grow: 1.0, height: px(31.0), align_items: AlignItems::Center, padding: pad(1.0, 0.0), ..default() })).with_child((
                Node { width: Val::Percent(100.0), height: px(tall), border_radius: BorderRadius::all(px(2.0)), ..default() },
                BackgroundColor(if lit { AMBER } else { INK.with_alpha(0.22) }),
            ));
        }
    });
}

fn group(p: &mut ChildSpawnerCommands, page: &Page, words: &str) {
    p.spawn((page.slide(), Node { margin: UiRect::top(px(STEP)), flex_shrink: 0.0, ..default() })).with_child(page.f.title(words, SMALL, AMBER));
}

/// A name that can be typed, and a button for whoever cannot think of one.
fn typed(p: &mut ChildSpawnerCommands, page: &Page, client: &Client, (field, name, value): (Field, &str, &str), edit: Act, other: Act) {
    let f = page.f;
    p.spawn((page.slide(), Node { min_height: px(36.0), column_gap: px(STEP), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() })).with_children(|p| {
        let open = client.typing == Some(field);
        let e = p
            .spawn((Press(edit), Entry { calm: INK }, Node { column_gap: px(STEP), align_items: AlignItems::Center, ..default() }))
            .with_children(|p| {
                p.spawn((f.loud(name, SMALL, INK), Node { width: px(68.0), flex_shrink: 0.0, ..default() }));
                let edge = if open { AMBER } else { INK.with_alpha(0.35) };
                p.spawn((Node { width: px(if page.narrow { 146.0 } else { 222.0 }), padding: pad(6.0, 3.0), border: UiRect::bottom(px(2.0)), overflow: Overflow::clip(), ..default() }, UiTransform::default(), BorderColor::all(edge), BackgroundColor(SHADE)))
                    .with_child((f.loud(format!("{value}{}", if open { "_" } else { "" }), BODY, INK), TextLayout::no_wrap()));
            })
            .id();
        page.note(e, edit);
        let node = Node { height: px(30.0), padding: pad(9.0, 0.0), align_items: AlignItems::Center, border_radius: BorderRadius::all(px(4.0)), ..default() };
        let e = p.spawn((Press(other), Plate, node, BackgroundColor(SHADE))).with_child((f.text("Another", NOTE, INK), TextLayout::no_wrap())).id();
        page.note(e, other);
    });
}

pub fn draw(p: &mut ChildSpawnerCommands, page: &Page, client: &Client, online: bool) {
    let who = &client.who;
    let design = who.design();
    page.head(p, page.slide(), if online { "Who is knocking?" } else { "Who are you?" });
    group(p, page, "Fur");
    line(p, page, Act::Step(Trait::Coat, 1), "Coat", word(Trait::Coat, design.coat), |p| {
        for n in 0..Trait::Coat.steps() {
            dot(p, Act::Pick(Trait::Coat, n), n == design.coat, swatch(n), |_| {});
        }
    });
    for which in [Trait::Pattern, Trait::White, Trait::Hair] {
        slider(p, page, which, design.get(which));
    }
    group(p, page, "The rest of the cat");
    line(p, page, Act::Step(Trait::Eyes, 1), "Eyes", word(Trait::Eyes, design.eyes), |p| {
        for n in 0..Trait::Eyes.steps() {
            dot(p, Act::Pick(Trait::Eyes, n), n == design.eyes, [eye(n); 2], |p| {
                p.spawn((Node { width: px(5.0), height: px(15.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(NIGHT)));
            });
        }
    });
    for which in [Trait::Build, Trait::Age, Trait::Voice] {
        slider(p, page, which, design.get(which));
    }
    group(p, page, "Name and clan");
    typed(p, page, client, (Field::Name, "Name", &who.name), Act::EditName, Act::NextName);
    typed(p, page, client, (Field::Clan, "Clan", &who.clan), Act::EditClan, Act::NextClan);
    let color = who.color % COLORS.len();
    line(p, page, Act::StepColor(1), "Colour", "", |p| {
        for (n, c) in COLORS.into_iter().enumerate() {
            dot(p, Act::PickColor(n as u8), n == color, [rgb(c); 2], |_| {});
        }
    });
    line(p, page, Act::StepMark(1), "Mark", "", |p| {
        for (n, icon) in MARKS.into_iter().enumerate() {
            let here = n == usize::from(who.mark) % MARKS.len();
            dot(p, Act::PickMark(n as u8), here, [SHADE; 2], |p| {
                p.spawn(page.icons.node(icon, 18.0, if here { bright(COLORS[color]) } else { FAINT }));
            });
        }
    });
}

/// The way out, always in sight below the list.
pub fn foot(p: &mut ChildSpawnerCommands, page: &Page, online: bool) {
    let node = Node { height: px(58.0), column_gap: px(if page.narrow { 4.0 } else { 22.0 }), align_items: AlignItems::Center, ..at(EDGE + 14.0, OPEN, OPEN, 6.0, default()) };
    let (big, small) = if page.narrow { (BODY + 2.0, SMALL) } else { (ENTRY, BODY) };
    p.spawn(node).with_children(|p| {
        page.add(p, page.slide(), if online { "That is me" } else { "Out you go" }, big, if online { Act::Back } else { Act::Begin });
        page.add(p, page.slide(), "Surprise me", small, Act::Random);
        if !online {
            page.add(p, page.slide(), "Back", small, Act::Back);
        }
    });
}

/// Whose town. Says plainly what it takes, for nobody runs a public one.
pub fn join(p: &mut ChildSpawnerCommands, page: &Page, client: &Client, face: Handle<Image>) {
    let f = page.f;
    let who = &client.who;
    page.head(p, page.slide(), "Join a friend’s town");
    page.say(p, page.slide(), "There is no public town yet. A friend has to run the server program on their computer and give you its address.".into(), INK);
    if cfg!(target_arch = "wasm32") {
        page.say(p, page.slide(), "From this web page the address has to begin with wss://. The browser allows nothing else.".into(), FAINT);
    }
    p.spawn((page.slide(), row(12.0))).with_children(|p| {
        p.spawn((Node { width: px(56.0), height: px(56.0), flex_shrink: 0.0, ..default() }, ImageNode::new(face)));
        p.spawn(column(0.0)).with_children(|p| {
            p.spawn(f.loud(format!("{}, {}", who.name, who.clan), BODY, INK));
            page.add(p, page.slide(), "Change the cat", SMALL, Act::DressUp);
        });
    });
    let open = client.typing == Some(Field::Address);
    let words = match (&*who.address, open) {
        (now, true) => format!("{now}_"),
        ("", false) => "Write the address here".into(),
        (now, false) => now.to_owned(),
    };
    p.spawn((page.slide(), Node { margin: UiRect::vertical(px(STEP)), flex_shrink: 0.0, ..default() })).with_children(|p| {
        let node = Node { width: px(330.0), padding: pad(10.0, 8.0), border: UiRect::bottom(px(2.0)), overflow: Overflow::clip(), ..default() };
        let e = p
            .spawn((Press(Act::EditAddress), Plate, node, BackgroundColor(SHADE), BorderColor::all(if open { AMBER } else { INK.with_alpha(0.35) })))
            .with_child((f.loud(words, SMALL, if who.address.is_empty() { FAINT } else { INK }), TextLayout::no_wrap()))
            .id();
        page.note(e, Act::EditAddress);
    });
    if !client.sorry.is_empty() {
        page.say(p, page.slide(), client.sorry.clone(), BAD);
    }
    page.add(p, page.slide(), "Knock", ENTRY, Act::JoinNow);
    page.add(p, page.slide(), "Back", ENTRY, Act::Back);
}
