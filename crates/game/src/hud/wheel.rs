//! Hold a key, point, let go: everything a cat can say, and what it tells its clan.

use crate::client::{Client, Stage};
use crate::icons::{Icon, Icons};
use crate::input::Controls;
use crate::style::*;
use bevy::prelude::*;
use catsim::world::Order;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    Meow,
    Hiss,
    Blink,
    Order(Order),
}

/// Clockwise from the top.
pub const SLOTS: [(Say, Icon, &str, &str); 6] = [
    (Say::Meow, Icon::Meow, "Meow", "About nothing in particular"),
    (Say::Order(Order::Follow), Icon::Follow, "Follow", "Everybody after you"),
    (Say::Order(Order::Attack), Icon::Attack, "Get them", "No survivors. Well. Some."),
    (Say::Hiss, Icon::Hiss, "Hiss", "Mostly bluff"),
    (Say::Order(Order::Hold), Icon::Stay, "Stay", "They will sit. They are good at it"),
    (Say::Blink, Icon::Eye, "Slow blink", "It means love. Tell no one"),
];

/// How far one has to point before it counts. Of a full push.
const DEAD: f32 = 0.35;

/// Which slot a push of the stick, mouse or thumb means: x right, y down, 1 is a full push.
pub fn pick(aim: Vec2) -> Option<usize> {
    let turn = std::f32::consts::TAU / SLOTS.len() as f32;
    (aim.length() > DEAD).then(|| (aim.x.atan2(-aim.y) / turn).round().rem_euclid(SLOTS.len() as f32) as usize % SLOTS.len())
}

#[derive(Component)]
pub struct WheelRoot;
#[derive(Component)]
pub struct Slot(usize);
#[derive(Component)]
pub struct SlotIcon(usize);
#[derive(Component)]
pub struct WheelWords(bool);

const RADIUS: f32 = 112.0;
const PLATE: f32 = 66.0;

pub fn build(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons) {
    let shade = |a: f32| Color::srgba(0.03, 0.028, 0.035, a);
    let dark = RadialGradient::new(UiPosition::CENTER, RadialGradientShape::ClosestSide, vec![ColorStop::percent(shade(0.82), 0.0), ColorStop::percent(shade(0.62), 60.0), ColorStop::percent(shade(0.0), 100.0)]);
    p.spawn((WheelRoot, Fader { rate: 9.0, ..Fader::new(Vec2::ZERO) }, Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..full() })).with_children(|p| {
        p.spawn((Node { width: px(430.0), height: px(430.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_shrink: 0.0, border_radius: BorderRadius::MAX, ..default() }, BackgroundGradient::from(dark))).with_children(|p| {
            p.spawn(Node { width: px(130.0), align_items: AlignItems::Center, ..column(2.0) }).with_children(|p| {
                p.spawn((WheelWords(false), f.title("", ENTRY - 3.0, AMBER), TextLayout::justify(Justify::Center)));
                p.spawn((WheelWords(true), f.text("", NOTE, INK), TextLayout::justify(Justify::Center)));
            });
            for (i, (_, icon, ..)) in SLOTS.iter().enumerate() {
                let (s, c) = (i as f32 / SLOTS.len() as f32 * std::f32::consts::TAU).sin_cos();
                let spot = Vec2::new(s, -c) * (RADIUS + 18.0) - PLATE * 0.5 + 215.0;
                let node = Node { width: px(PLATE), height: px(PLATE), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: BorderRadius::MAX, ..at(spot.x, OPEN, spot.y, OPEN, default()) };
                p.spawn((Slot(i), node, UiTransform::default(), BackgroundColor(SHADE), Solid(0.8))).with_child((SlotIcon(i), icons.node(*icon, 42.0, INK)));
            }
        });
    });
}

pub fn draw(
    client: Res<Client>,
    controls: Res<Controls>,
    mut root: Query<&mut Fader, With<WheelRoot>>,
    mut slots: Query<(&Slot, &mut UiTransform, &mut BackgroundColor)>,
    mut pictures: Query<(&SlotIcon, &mut ImageNode)>,
    mut words: Query<(&WheelWords, &mut Text)>,
) {
    let aim = controls.wheel.filter(|_| client.stage == Stage::Play);
    for mut f in &mut root {
        f.on = aim.is_some();
    }
    let Some(aim) = aim else { return };
    let chosen = pick(aim);
    for (slot, mut place, mut back) in &mut slots {
        let lit = chosen == Some(slot.0);
        place.set_if_neq(UiTransform::from_scale(Vec2::splat(if lit { 1.16 } else { 1.0 })));
        back.set_if_neq(BackgroundColor(if lit { AMBER } else { SHADE }));
    }
    for (slot, mut picture) in &mut pictures {
        let want = if chosen == Some(slot.0) { NIGHT } else { INK };
        if picture.color != want {
            picture.color = want;
        }
    }
    for (small, mut text) in &mut words {
        let new = match chosen {
            Some(i) if small.0 => SLOTS[i].3.to_owned(),
            Some(i) => SLOTS[i].2.to_uppercase(),
            None if small.0 => "Point, then let go".into(),
            None => "SAY WHAT?".into(),
        };
        if text.0 != new {
            text.0 = new;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointing_picks_the_slot_that_is_there() {
        assert_eq!(pick(Vec2::ZERO), None);
        assert_eq!(pick(Vec2::new(0.0, -1.0)), Some(0));
        assert_eq!(pick(Vec2::new(0.0, 1.0)), Some(3));
        for (i, _) in SLOTS.iter().enumerate() {
            let (s, c) = (i as f32 / 6.0 * std::f32::consts::TAU + 0.4).sin_cos();
            assert_eq!(pick(Vec2::new(s, -c)), Some(i));
        }
    }
}
