//! Names over heads, only where they help: who is close, looked at, or looking for a fight. They never cover
//! each other or what else is on the screen.

use super::Wall;
use crate::actors::{head_of, is_foe, place_of};
use crate::camera::Eye;
use crate::client::{Client, Stage};
use crate::input::Controls;
use crate::style::*;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use catsim::cat::Role;

#[derive(Component)]
pub struct Tag(usize);
#[derive(Component)]
pub struct TagFill(usize);

const TAGS: usize = 5;
/// Room for one, with a little air.
const SIZE: Vec2 = Vec2::new(150.0, 30.0);

pub fn build(p: &mut ChildSpawnerCommands, f: &Fonts) {
    for i in 0..TAGS {
        let node = Node { width: px(SIZE.x), height: px(SIZE.y), align_items: AlignItems::Center, justify_content: JustifyContent::FlexEnd, ..at(0.0, OPEN, 0.0, OPEN, column(2.0)) };
        p.spawn((Tag(i), node, UiTransform::default(), Visibility::Hidden)).with_children(|p| {
            p.spawn((f.loud("", SMALL, INK), TextLayout::new(Justify::Center, LineBreak::NoWrap)));
            p.spawn((Node { width: px(58.0), height: px(4.0), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)))).with_child((TagFill(i), Node { height: Val::Percent(100.0), ..default() }, BackgroundColor(BAD)));
        });
    }
}

/// Places boxes whose feet stand on `spots`, the first ones first. One in the way moves up a little, or is left out.
pub fn settle(spots: &[Vec2], size: Vec2, walls: &[Rect], screen: Vec2) -> Vec<Option<Rect>> {
    let mut taken = walls.to_vec();
    let mut out = Vec::with_capacity(spots.len());
    for spot in spots {
        let free = (0..6).map(|step| spot - Vec2::Y * step as f32 * size.y * 0.55).find_map(|foot| {
            let r = Rect::from_corners(foot - Vec2::new(size.x * 0.5, size.y), foot + Vec2::new(size.x * 0.5, 0.0));
            let inside = r.min.x >= 0.0 && r.min.y >= 0.0 && r.max.x <= screen.x && r.max.y <= screen.y;
            (inside && taken.iter().all(|t| t.intersect(r).is_empty())).then_some(r)
        });
        taken.extend(free);
        out.push(free);
    }
    out
}

pub fn draw(
    client: Res<Client>,
    controls: Res<Controls>,
    scale: Res<UiScale>,
    windows: Query<&Window>,
    args: Res<harness::Args>,
    eye: Query<(&Camera, &Transform), With<Eye>>,
    walls: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<Wall>>,
    mut tags: Query<(&Tag, &mut UiTransform, &mut Visibility, &Children)>,
    mut fills: Query<(&TagFill, &mut Node, &mut BackgroundColor)>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
) {
    let (Some(frame), Some(me), Ok((camera, place))) = (&client.frame, client.me(), eye.single()) else { return };
    let here = place_of(me);
    let partner = frame.me.partner.as_ref().map(|p| p.id);
    let calm = client.stage == Stage::Play && !client.scene && controls.wheel.is_none();
    let mut near: Vec<_> = frame
        .cats
        .iter()
        .filter(|c| calm && c.id != me.id && c.mode != catsim::movement::Mode::Down)
        .filter_map(|c| {
            let far = place_of(c).distance(here);
            let foe = is_foe(c, frame);
            let to = (head_of(c) - place.translation).normalize_or_zero();
            let aimed = to.dot(*place.forward()) > 0.992 && far < 12.0;
            let fight = foe && far < 8.0 && (c.look == Some(me.id) || c.feelings.anger > 0.5);
            // The partner has a picture of their own in the corner.
            let close = far < 2.6 && Some(c.id) != partner && c.role != Role::Dog;
            (aimed || fight || close).then_some((far - if fight { 20.0 } else if aimed { 10.0 } else { 0.0 }, c, foe))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let global = GlobalTransform::from(*place);
    let screen = crate::ui::screen(&windows, &args) / scale.0;
    let spots: Vec<_> = near
        .iter()
        .filter_map(|(_, c, foe)| Some((camera.world_to_viewport(&global, head_of(c) + Vec3::Y * 0.17).ok()? / scale.0, *c, *foe)))
        .take(TAGS)
        .collect();
    let walls: Vec<_> = walls
        .iter()
        .filter(|(n, _, seen)| seen.get() && n.size().min_element() > 0.0)
        .map(|(n, t, _)| {
            let (half, k) = (n.size() * 0.5, n.inverse_scale_factor());
            let (a, b) = (t.transform_point2(-half) * k, t.transform_point2(half) * k);
            Rect::from_corners(a, b)
        })
        .collect();
    let feet: Vec<_> = spots.iter().map(|s| s.0).collect();
    let placed = settle(&feet, SIZE, &walls, screen);
    for (tag, mut spot, mut seen, children) in &mut tags {
        let Some((Some(rect), (_, c, foe))) = placed.get(tag.0).copied().zip(spots.get(tag.0)) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        spot.set_if_neq(UiTransform::from_translation(Val2::px(rect.min.x, rect.min.y)));
        let stray = c.role == Role::Stray && !foe;
        if let Some(Ok((mut text, mut color))) = children.first().map(|e| texts.get_mut(*e)) {
            let words = if stray && !client.in_story { format!("{}, {}", c.name, trust(c.trust)) } else { c.name.clone() };
            if text.0 != words {
                text.0 = words;
            }
            color.set_if_neq(TextColor(if *foe { BAD } else { INK }));
        }
        for (_, mut n, mut color) in fills.iter_mut().filter(|f| f.0.0 == tag.0) {
            let (v, paint) = if *foe { (c.health / 100.0, BAD) } else if stray { (c.trust, AMBER) } else { (c.health / 100.0, GOOD) };
            let want = Val::Percent((v.clamp(0.0, 1.0) * 100.0) as f32);
            if n.width != want {
                n.width = want;
            }
            color.set_if_neq(BackgroundColor(paint));
        }
    }
}

fn trust(t: f64) -> &'static str {
    match t {
        t if t < 0.2 => "does not know you",
        t if t < 0.5 => "watching you",
        t if t < 0.8 => "warming up",
        _ => "nearly yours",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cover_neither_each_other_nor_the_corners() {
        let screen = Vec2::new(960.0, 540.0);
        let walls = [Rect::new(20.0, 360.0, 190.0, 530.0), Rect::new(300.0, 480.0, 660.0, 530.0)];
        // A crowd, one behind the map, one outside.
        let spots: Vec<_> = [(480.0, 200.0), (485.0, 204.0), (500.0, 196.0), (470.0, 210.0), (490.0, 201.0), (492.0, 205.0), (100.0, 450.0), (955.0, 100.0)].map(Vec2::from).to_vec();
        let placed = settle(&spots, SIZE, &walls, screen);
        let there: Vec<_> = placed.iter().flatten().collect();
        assert!(there.len() >= 3, "{placed:?}");
        for (i, a) in there.iter().enumerate() {
            for b in there.iter().skip(i + 1).copied().chain(&walls) {
                assert!(a.intersect(*b).is_empty(), "{a:?} covers {b:?}");
            }
        }
        // The nearest stays right where it belongs.
        assert_eq!(placed[0].unwrap().max.y, 200.0);
        assert!(placed[6].is_none() && placed[7].is_none());
    }
}
