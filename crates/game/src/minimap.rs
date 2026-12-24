//! The small map in the corner, shaped like a cat's head. It turns with the camera, and its rim shows health,
//! breath and the trick. Also the blips, which the big map shares.

use crate::actors::is_foe;
use crate::camera::CameraRig;
use crate::chart::{BLOCKS, Chart, ChartMaterial, Lens, Look, NORTH};
use crate::client::{Client, Stage, Streets};
use crate::guide::Guide;
use crate::icons::{Icon, Icons, mark_of};
use crate::settings::Settings;
use crate::style::*;
use bevy::prelude::*;
use catsim::cat::Role;
use catsim::view::Frame;

/// Side of its node, UI pixels.
pub const SIDE: f32 = 184.0;
/// Radius of the picture inside the rim, and how far its middle lies below that of the node.
const GLASS: f32 = SIDE * 0.5 * 0.755;
const DOWN: f32 = SIDE * 0.5 * 0.10;
const BLIPS: usize = 48;
/// Metres from the middle to the rim, walking and running.
const NEAR: f32 = 27.0;
const WIDE: f32 = 42.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blip {
    pub icon: Icon,
    pub color: Color,
    pub size: f32,
    pub at: Vec2,
    /// Stays at the rim when it is far.
    pub held: bool,
    /// Yaw of what it stands for, if that shows.
    pub yaw: Option<f32>,
}

/// What the big map can leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    Cats,
    Food,
    Posts,
    Roofs,
    Names,
}

/// Everything worth a mark, least important first. `all` for the big map: what could be there, not just what matters now.
pub fn blips(client: &Client, guide: &Guide, town: &catsim::town::Town, all: Option<&[Filter]>) -> Vec<Blip> {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return Vec::new() };
    let here = Vec2::new(me.x as f32, me.z as f32);
    let shows = |f: Filter| all.is_none_or(|a| a.contains(&f));
    let big = all.is_some();
    let color_of = |id: Option<u32>| id.and_then(|id| frame.clans.iter().find(|c| c.id == id)).map_or(FAINT, |c| bright(c.color));
    let mut out = Vec::new();
    let mut add = |icon, color, size, at: Vec2, held, yaw| out.push(Blip { icon, color, size, at, held, yaw });
    if shows(Filter::Food) && (big || me.hunger > 0.5) {
        let mut spots: Vec<_> = town.food.iter().map(|f| Vec2::new(f.x as f32, f.z as f32)).collect();
        spots.sort_by(|a, b| a.distance(here).total_cmp(&b.distance(here)));
        for at in spots.into_iter().take(if big { 200 } else { 5 }) {
            add(Icon::Bin, FAINT, if big { 13.0 } else { 14.0 }, at, false, None);
        }
    }
    if big && shows(Filter::Roofs) {
        for p in &town.shelters {
            add(Icon::Roof, COOL, 13.0, Vec2::new(p.x as f32, p.z as f32), false, None);
        }
    }
    if shows(Filter::Posts) {
        for (block, turf) in town.blocks.iter().zip(&frame.turf) {
            let near = Vec2::new(block.x as f32, block.z as f32).distance(here) < 45.0;
            for (p, mark) in block.posts.iter().zip(turf.marks) {
                if big || (near && mark != Some(frame.me.clan)) {
                    add(Icon::Post, color_of(mark), if big { 16.0 } else { 14.0 }, Vec2::new(p.x as f32, p.z as f32), false, None);
                }
            }
        }
    }
    if big && shows(Filter::Names) {
        // Whoever holds a block has their mark on it, above its name.
        for (block, turf) in town.blocks.iter().zip(&frame.turf) {
            if let Some((icon, color, _)) = clan_look(frame, turf.owner) {
                add(icon, color, 30.0, Vec2::new(block.x as f32, block.z as f32 - 7.5), false, None);
            }
        }
    }
    for l in &frame.loot {
        add(Icon::Fish, INK, 15.0, Vec2::new(l.x as f32, l.z as f32), false, None);
    }
    if shows(Filter::Cats) {
        for c in &frame.cats {
            let at = Vec2::new(c.x as f32, c.z as f32);
            let mate = c.clan == Some(frame.me.clan);
            if c.id == me.id || frame.me.partner.as_ref().is_some_and(|p| p.id == c.id) || c.mode == catsim::movement::Mode::Down {
                continue;
            }
            if c.role == Role::Dog {
                add(Icon::Dog, if c.feelings.anger > 0.4 { BAD } else { INK }, 17.0, at, false, None);
            } else if is_foe(c, frame) {
                // Only those who noticed the player, or stand in plain sight.
                if c.look == Some(me.id) || c.feelings.anger > 0.3 || at.distance(here) < 9.0 {
                    add(Icon::Cat, BAD, 15.0, at, false, None);
                }
            } else if mate {
                add(Icon::Cat, color_of(c.clan), 14.0, at, false, None);
            } else {
                add(Icon::Cat, INK, 13.0, at, false, None);
            }
        }
    }
    if let Some(p) = &frame.me.partner {
        add(Icon::Heart, if p.health <= 0.0 { BAD } else { GOOD }, 18.0, Vec2::new(p.at[0] as f32, p.at[2] as f32), true, None);
    }
    if let Some(g) = guide.goal {
        add(Icon::Job, AMBER, 22.0, g.xz(), true, None);
    }
    if let Some(pin) = guide.pin {
        add(Icon::Pin, INK, 22.0, pin, true, None);
    }
    add(Icon::Arrow, Color::WHITE, 24.0, here, true, Some(me.yaw as f32));
    out
}

/// Keeps a spot within a circle. True if it had to be moved.
pub fn hold_round(p: Vec2, radius: f32) -> (Vec2, bool) {
    if p.length() > radius { (p.normalize() * radius, true) } else { (p, false) }
}

/// Owner's colours for both maps.
pub fn tint(look: &mut Look, frame: &Frame) {
    for (i, (slot, turf)) in look.turf.iter_mut().zip(&frame.turf).enumerate().take(BLOCKS) {
        let owner = turf.owner.and_then(|id| frame.clans.iter().find(|c| c.id == id));
        let war = frame.wars.iter().any(|w| w.block == i);
        let c = owner.map_or(LinearRgba::BLACK, |c| rgb(c.color).to_linear());
        *slot = Vec4::new(c.red, c.green, c.blue, if war { 2.0 } else if owner.is_some() { 1.0 } else { 0.0 });
    }
}

/// One mark of a map: which map, and its number.
#[derive(Component, Clone, Copy)]
pub struct Mark {
    pub big: bool,
    pub n: usize,
}
const MARK: f32 = 32.0;

/// Nodes that never change their layout, only their picture and where they are drawn.
pub fn spawn_marks(p: &mut ChildSpawnerCommands, icons: &Icons, big: bool, count: usize, down: f32) {
    for n in 0..count {
        let node = Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            margin: UiRect::new(px(-MARK * 0.5), px(0.0), px(down - MARK * 0.5), px(0.0)),
            width: px(MARK),
            height: px(MARK),
            ..default()
        };
        p.spawn((Mark { big, n }, node, icons.on(Icon::Paw, INK), UiTransform::default(), Visibility::Hidden));
    }
}

pub type Marks<'w, 's> = Query<'w, 's, (&'static Mark, &'static mut ImageNode, &'static mut UiTransform, &'static mut Visibility)>;

/// Puts the blips of one map where they belong. `hold` moves a spot back into the picture, or drops it.
pub fn put(marks: &mut Marks, icons: &Icons, big: bool, blips: &[Blip], lens: &Lens, hold: impl Fn(Vec2, bool) -> Option<Vec2>) {
    let mut seen = blips.iter().filter_map(|b| Some((b, hold(lens.project(b.at), b.held)?)));
    // Nodes come in the order they were made, so what comes last lies on top.
    for (mark, mut picture, mut place, mut visible) in marks.iter_mut().filter(|m| m.0.big == big) {
        let Some((b, spot)) = seen.next() else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        debug_assert!(mark.n < 1000);
        visible.set_if_neq(Visibility::Inherited);
        let image = icons.get(b.icon);
        if picture.image != image || picture.color != b.color {
            (picture.image, picture.color) = (image, b.color);
        }
        let turn = b.yaw.map_or(0.0, |yaw| lens.yaw - yaw);
        place.set_if_neq(UiTransform { translation: Val2::px(spot.x, spot.y), scale: Vec2::splat(b.size / MARK), rotation: Rot2::radians(turn) });
    }
}

#[derive(Component)]
pub struct SmallMap;
#[derive(Component)]
pub struct Face;
#[derive(Component)]
pub struct North;

pub fn build(p: &mut ChildSpawnerCommands, f: &Fonts, icons: &Icons, chart: &Chart, materials: &mut Assets<ChartMaterial>) {
    let mut material = chart.material();
    material.look.round = 1.0;
    p.spawn((SmallMap, crate::hud::Part::Map, crate::hud::Wall, Node { width: px(SIDE), height: px(SIDE), ..at(EDGE, OPEN, OPEN, EDGE - 8.0, default()) })).with_children(|p| {
        p.spawn((Face, full(), MaterialNode(materials.add(material))));
        spawn_marks(p, icons, false, BLIPS, DOWN);
        let node = Node { left: Val::Percent(50.0), top: Val::Percent(50.0), width: px(20.0), margin: UiRect::new(px(-10.0), px(0.0), px(DOWN - 9.0), px(0.0)), justify_content: JustifyContent::Center, ..at(OPEN, OPEN, OPEN, OPEN, default()) };
        p.spawn((North, node, UiTransform::default())).with_child(f.loud("N", NOTE, INK));
        // What the two arcs stand for.
        for (icon, x) in [(Icon::Heart, -1.0), (Icon::Lungs, 1.0)] {
            let spot = Vec2::new(x * 0.115, 0.975) * SIDE * 0.5;
            let node = Node { position_type: PositionType::Absolute, left: px(SIDE * 0.5 + spot.x - 9.0), top: px(SIDE * 0.5 + spot.y - 9.0), width: px(18.0), height: px(18.0), ..default() };
            p.spawn((node, icons.on(icon, if x < 0.0 { GOOD } else { COOL })));
        }
    });
}

pub fn draw(
    time: Res<Time<Real>>,
    client: Res<Client>,
    settings: Res<Settings>,
    streets: Res<Streets>,
    rig: Res<CameraRig>,
    guide: Res<Guide>,
    icons: Res<Icons>,
    faces: Query<&MaterialNode<ChartMaterial>, With<Face>>,
    mut materials: ResMut<Assets<ChartMaterial>>,
    mut marks: Marks,
    mut north: Query<&mut UiTransform, (With<North>, Without<Mark>)>,
    mut wide: Local<f32>,
) {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    if client.stage != Stage::Play {
        return;
    }
    let speed = me.vx.hypot(me.vz) as f32;
    let want = NEAR + (WIDE - NEAR) * ((speed - 2.0) / 5.0).clamp(0.0, 1.0);
    *wide = if *wide == 0.0 { want } else { *wide + (want - *wide) * ease(1.2, time.delta_secs().min(0.1)) };
    let here = Vec2::new(me.x as f32, me.z as f32);
    // Eased by the camera already. The player sits low, to see more of what is ahead.
    let ahead = Vec2::new(rig.yaw.sin(), rig.yaw.cos());
    let lens = Lens { centre: here + ahead * *wide * 0.265, yaw: rig.yaw, scale: *wide / GLASS };
    if let Some(mut m) = faces.iter().next().and_then(|h| materials.get_mut(&h.0)) {
        let look = &mut m.look;
        look.aim(&lens, Vec2::splat(SIDE));
        look.time = if settings.calm { 0.0 } else { client.clock % 600.0 };
        look.lead(&guide.route);
        tint(look, frame);
        let trick = frame.me.ability;
        let ready = trick.is_some_and(|a| a.active || a.is_ready());
        let health = (me.health / 100.0).clamp(0.0, 1.0) as f32;
        look.bars = Vec4::new(health, me.stamina as f32, trick.map_or(0.0, |a| a.charge as f32), f32::from(u8::from(ready)));
        let c = GOOD.mix(&BAD, (1.5 - health * 2.2).clamp(0.0, 1.0)).to_linear();
        look.health = Vec4::new(c.red, c.green, c.blue, 1.0);
    }
    let all = blips(&client, &guide, &streets.0, None);
    put(&mut marks, &icons, false, &all, &lens, |p, held| {
        let (inside, moved) = hold_round(p, GLASS - 9.0);
        (held || !moved).then_some(inside)
    });
    for mut n in &mut north {
        let to = Lens { centre: Vec2::ZERO, yaw: rig.yaw, scale: 1.0 }.project(Vec2::new(NORTH.sin(), NORTH.cos()));
        n.set_if_neq(UiTransform::from_translation(Val2::px(to.x * (GLASS - 4.0), to.y * (GLASS - 4.0))));
    }
}

/// The colour and mark of a clan by its id.
pub fn clan_look(frame: &Frame, id: Option<u32>) -> Option<(Icon, Color, &str)> {
    let clan = frame.clans.iter().find(|c| Some(c.id) == id)?;
    Some((mark_of(&clan.name, clan.color), bright(clan.color), &clan.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_blips_stay_on_the_rim_in_the_right_direction() {
        assert_eq!(hold_round(Vec2::new(3.0, 4.0), 10.0), (Vec2::new(3.0, 4.0), false));
        let (p, moved) = hold_round(Vec2::new(-300.0, 400.0), 10.0);
        assert!(moved && p.distance(Vec2::new(-6.0, 8.0)) < 1e-4);
        assert_eq!(hold_round(Vec2::ZERO, 10.0), (Vec2::ZERO, false));
    }
}
