//! Which button does what, on the device at hand or any other.

use super::Page;
use crate::input::Device;
use crate::style::*;
use crate::ui::{Act, Chosen, Plate, Press};
use bevy::prelude::*;

fn keys(device: Device) -> &'static [(&'static str, &'static str)] {
    match device {
        Device::Pad => &[
            ("Walk", "Left stick"),
            ("Look around", "Right stick"),
            ("Run", "RT or Press stick"),
            ("Sneak", "LT"),
            ("Leap. Hold for more", "A"),
            ("Swipe", "X"),
            ("Eat, mark, pick up", "Y"),
            ("Slow blink. It means love", "B"),
            ("Signature trick", "RB"),
            ("Hiss. Hold for the wheel", "LB"),
            ("Be the other cat", "D-pad ←"),
            ("Clan: come, stay, attack", "D-pad ↑ ↓ →"),
            ("Eyes of a cat", "Press right stick"),
            ("Map", "Select"),
            ("Pause", "Start"),
        ],
        Device::Touch => &[
            ("Walk. Push far to run", "Left thumb"),
            ("Look around", "Right thumb"),
            ("Hold for a bigger leap", "The arrow"),
            ("Claws", "The claw"),
            ("Sneak while held", "The low cat"),
            ("Eat, mark, pick up", "The paw"),
            ("Meow. Hold for more to say", "The head"),
            ("Signature trick", "The star"),
            ("Lick off ticks. Hold still", "The drop"),
            ("Be the other cat", "Tap the portrait"),
        ],
        Device::Keys => &[
            ("Walk", "W  A  S  D"),
            ("Look around", "Mouse"),
            ("Run", "Shift"),
            ("Sneak", "C or Right click"),
            ("Leap. Hold for more", "Space"),
            ("Swipe", "Click or J"),
            ("Eat, mark, pick up", "E"),
            ("Slow blink. It means love", "F"),
            ("Signature trick", "R"),
            ("Hiss", "Q"),
            ("Meow. Hold for the wheel", "V"),
            ("Wash. Gets ticks off", "G"),
            ("Be the other cat", "X"),
            ("Clan: come, stay, attack", "1  2  3"),
            ("Eyes of a cat", "T"),
            ("Map", "Tab or M"),
            ("Pause", "Escape or P"),
        ],
    }
}

const DEVICES: [(Device, &str); 3] = [(Device::Keys, "Keyboard"), (Device::Pad, "Gamepad"), (Device::Touch, "Fingers")];

pub fn draw(p: &mut ChildSpawnerCommands, page: &Page, device: Device) {
    let f = page.f;
    page.head(p, page.slide(), "Keys and buttons");
    p.spawn((page.slide(), Node { column_gap: px(STEP), margin: UiRect::vertical(px(STEP)), flex_shrink: 0.0, ..default() })).with_children(|p| {
        for (which, name) in DEVICES {
            let here = which == device;
            let node = Node { height: px(36.0), padding: pad(14.0, 0.0), align_items: AlignItems::Center, border: UiRect::bottom(px(3.0)), ..default() };
            let act = Act::KeysFor(which);
            let mut plate = p.spawn((Press(act), Plate, node, BackgroundColor(SHADE), BorderColor::all(if here { AMBER } else { Color::NONE })));
            if here {
                plate.insert(Chosen);
            }
            let e = plate.with_child(f.loud(name, SMALL, if here { INK } else { FAINT })).id();
            page.note(e, act);
        }
    });
    // Two columns where there is room.
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(16.0), row_gap: px(7.0), max_width: px(800.0), flex_shrink: 0.0, ..default() }).with_children(|p| {
        for (what, how) in keys(device) {
            p.spawn((page.slide(), Node { width: px(if page.narrow { page.room.x - 60.0 } else { 340.0 }), min_height: px(30.0), align_items: AlignItems::Center, column_gap: px(12.0), flex_shrink: 0.0, ..default() })).with_children(|p| {
                p.spawn(Node { width: px(156.0), column_gap: px(5.0), justify_content: JustifyContent::FlexEnd, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|p| {
                    for (i, or) in how.split(" or ").enumerate() {
                        if i > 0 {
                            p.spawn(f.text("or", NOTE, FAINT));
                        }
                        // A single space keeps words together, two set keys apart.
                        for key in or.split("  ") {
                            let (words, font, color, _) = f.loud(key, SMALL, NIGHT);
                            let node = Node { min_width: px(26.0), height: px(26.0), padding: pad(7.0, 0.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(4.0)), flex_shrink: 0.0, ..default() };
                            p.spawn((node, BackgroundColor(INK), Solid(1.0))).with_child((words, font, color, TextLayout::no_wrap()));
                        }
                    }
                });
                p.spawn(f.text(*what, SMALL, INK));
            });
        }
    });
    p.spawn(Node { height: px(STEP), flex_shrink: 0.0, ..default() });
    page.add(p, page.slide(), "Back", ENTRY, Act::Back);
}
