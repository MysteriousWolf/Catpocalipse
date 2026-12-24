//! The story so far: every mission that was reached, and how it went. Any of them can be played again.

use super::Page;
use crate::client::Client;
use crate::icons::Icon;
use crate::style::*;
use crate::ui::{Act, Entry, Press};
use bevy::prelude::*;
use catsim::world::StoryMission::{self, *};

const ALL: [(StoryMission, Icon, &str); 4] = [
    (Lunch, Icon::Fish, "One fish. One guard. No plan."),
    (WhoseBin, Icon::Bin, "Somebody signed a bin with your name."),
    (TheOrder, Icon::Nose, "A cat with a list, and you are on it."),
    (BrickByBrick, Icon::Claw, "He is big. The shed is his."),
];

pub fn draw(p: &mut ChildSpawnerCommands, page: &Page, client: &Client) {
    let f = page.f;
    let saved = client.story.as_ref().and_then(|s| s.story.as_ref());
    page.head(p, page.slide(), "Act one");
    let done = |m| saved.and_then(|s| s.record.iter().find(|r| r.mission == m));
    for (n, (mission, icon, line)) in ALL.into_iter().enumerate() {
        let record = done(mission);
        let now = saved.is_some_and(|s| s.mission == mission);
        let act = if now { Act::Story } else { Act::Replay(mission) };
        let known = record.is_some() || now;
        let node = Node { column_gap: px(ROOM), align_items: AlignItems::Center, padding: pad(0.0, 5.0), max_width: px(520.0), flex_shrink: 0.0, ..default() };
        p.spawn((page.slide(), Node { flex_shrink: 0.0, ..default() })).with_children(|p| {
            let mut row = p.spawn(node);
            if known {
                row.insert((Press(act), Entry { calm: INK }));
            }
            let e = row
                .with_children(|p| {
                    let tint = if now { AMBER } else if known { INK } else { FAINT.with_alpha(0.5) };
                    let plate = Node { width: px(52.0), height: px(52.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_shrink: 0.0, border: UiRect::left(px(4.0)), ..default() };
                    p.spawn((plate, BackgroundColor(SHADE), Solid(0.8), BorderColor::all(if now { AMBER } else { Color::NONE }))).with_child(page.icons.node(if known { icon } else { Icon::Paw }, 32.0, tint));
                    p.spawn((column(0.0), UiTransform::default())).with_children(|p| {
                        p.spawn(f.title(if known { mission.title().to_owned() } else { format!("Chapter {}", n + 1) }, ENTRY - 3.0, if known { INK } else { FAINT }));
                        let manners = record.map(|r| format!("{}, {}. ", if r.loud { "Loud" } else { "Quiet" }, if r.rough { "rough" } else { "clean" }));
                        let words = match manners {
                            _ if now => format!("You are here. {line}"),
                            Some(m) => format!("{m}{line}"),
                            None => "Not yet. Eat something first.".into(),
                        };
                        p.spawn(f.text(words, SMALL, FAINT));
                    });
                })
                .id();
            if known {
                page.note(e, act);
            }
        });
    }
    page.say(p, page.slide(), "Playing a chapter again changes nothing in your story.".into(), FAINT);
    page.add(p, page.slide(), "Start the story over", BODY + 2.0, Act::StoryOver);
    page.add(p, page.slide(), "Back", ENTRY, Act::Back);
}
