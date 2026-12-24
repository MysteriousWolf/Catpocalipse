//! Buttons for thumbs: round, with a picture each, under the right one. The left one brings its own stick.

use super::Part;
use crate::client::{Client, Stage};
use crate::icons::{Icon, Icons};
use crate::input::{Controls, STICK};
use crate::style::*;
use crate::ui::{Act, Plate, Pointers, Press, Thumb};
use bevy::prelude::*;

#[derive(Component)]
pub struct Thumbs;
#[derive(Component)]
pub struct StickBase;
#[derive(Component)]
pub struct StickKnob;

fn round(size: f32) -> Node {
    Node { width: px(size), height: px(size), border_radius: BorderRadius::MAX, border: UiRect::all(px(1.5)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, position_type: PositionType::Absolute, ..default() }
}
const RIM: Color = Color::srgba(1.0, 0.97, 0.9, 0.35);

pub fn build(p: &mut ChildSpawnerCommands, icons: &Icons) {
    p.spawn((Thumbs, full(), Visibility::Hidden)).with_children(|p| {
        p.spawn((StickBase, round(STICK * 2.0), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.2)), BorderColor::all(RIM), Visibility::Hidden)).with_child((StickKnob, round(44.0), BackgroundColor(Color::srgba(1.0, 0.95, 0.85, 0.55))));
        let keys = [
            (Thumb::Leap, Icon::Leap, 76.0, 14.0, 14.0),
            (Thumb::Swipe, Icon::Claw, 62.0, 98.0, 16.0),
            (Thumb::Use, Icon::Paw, 58.0, 78.0, 86.0),
            (Thumb::Stalk, Icon::Stalk, 56.0, 10.0, 100.0),
            (Thumb::Meow, Icon::Meow, 52.0, 146.0, 72.0),
            (Thumb::Ability, Icon::Star, 50.0, 170.0, 14.0),
            (Thumb::Wash, Icon::Drop, 46.0, 70.0, 152.0),
        ];
        p.spawn((Part::Keys, full(), UiTransform::default())).with_children(|p| {
            for (thumb, icon, size, right, bottom) in keys {
                p.spawn((Press(Act::Hold(thumb)), Plate, Node { right: px(right), bottom: px(bottom), ..round(size) }, BackgroundColor(SHADE), BorderColor::all(RIM))).with_child(icons.node(icon, size * 0.62, INK));
            }
        });
        p.spawn((Press(Act::Pause), Part::Pause, round(42.0))).with_child(icons.node(Icon::Pause, 26.0, INK));
    });
}

pub fn draw(
    client: Res<Client>,
    controls: Res<Controls>,
    pointers: Res<Pointers>,
    scale: Res<UiScale>,
    args: Res<harness::Args>,
    mut thumbs: Query<&mut Visibility, (With<Thumbs>, Without<StickBase>)>,
    mut stick: Query<(&mut Visibility, &mut Node), (With<StickBase>, Without<StickKnob>)>,
    mut knob: Query<&mut Node, With<StickKnob>>,
) {
    let on = |b: bool| if b { Visibility::Inherited } else { Visibility::Hidden };
    let touch = (pointers.touch || args.has("touch")) && client.stage == Stage::Play;
    for mut v in &mut thumbs {
        v.set_if_neq(on(touch));
    }
    for (mut v, mut n) in &mut stick {
        v.set_if_neq(on(touch && controls.stick.is_some()));
        let Some((start, now)) = controls.stick else { continue };
        (n.left, n.top) = (px(start.x / scale.0 - STICK), px(start.y / scale.0 - STICK));
        for mut k in &mut knob {
            let off = ((now - start) / scale.0).clamp_length_max(STICK * 1.3);
            (k.left, k.top) = (px(STICK - 23.5 + off.x), px(STICK - 23.5 + off.y));
        }
    }
}
