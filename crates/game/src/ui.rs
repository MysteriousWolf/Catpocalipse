//! Building blocks for everything drawn flat on the screen, and one way to press it: mouse, fingers,
//! keys and gamepad all end up as [`Pressed`].

use crate::client::Stage;
use crate::icons::{Icon, Icons};
use crate::input::Device;
use crate::minimap::Filter;
use crate::settings::{Line, Settings};
use crate::style::*;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::ui::{CalculatedClip, UiGlobalTransform};
use catsim::design::Trait;
use catsim::world::{Order, StoryMission};
use std::ops::Sub;

/// Buttons a thumb holds down while playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thumb {
    Leap,
    Swipe,
    Stalk,
    Use,
    Ability,
    /// Tapped, a meow. Held, the wheel.
    Meow,
    Wash,
    Swap,
}

/// What pressing something does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Continue,
    /// Go on with the story, or begin it.
    Story,
    StoryOver,
    /// Play the other half of the duo.
    Swap,
    NewGame,
    ReallyNew,
    Begin,
    Join,
    JoinNow,
    Back,
    Pause,
    Map,
    ShowSettings,
    ShowControls,
    ToTitle,
    /// One part of the cat one is making, and which of its choices.
    Pick(Trait, u8),
    Step(Trait, i32),
    Random,
    PickColor(u8),
    PickMark(u8),
    StepColor(i32),
    StepMark(i32),
    DressUp,
    Chapters,
    Replay(StoryMission),
    KeysFor(Device),
    NextName,
    NextClan,
    EditName,
    EditClan,
    EditAddress,
    Set(Line, i32),
    Order(Order),
    /// One of the screens with tabs.
    Show(Stage),
    /// The next tab, or the one before.
    Turn(i32),
    Filter(Filter),
    Zoom(i32),
    Hold(Thumb),
}

impl Act {
    /// The same step, this far.
    fn by(self, n: i32) -> Self {
        match self {
            Self::Set(line, _) => Self::Set(line, n),
            Self::Step(which, _) => Self::Step(which, n),
            Self::StepColor(_) => Self::StepColor(n),
            Self::StepMark(_) => Self::StepMark(n),
            other => other,
        }
    }
}

/// Marks a node that can be pressed.
#[derive(Component, Clone, Copy)]
pub struct Press(pub Act);
/// Sideways keys on the focused node step this instead of moving on.
#[derive(Component, Clone, Copy)]
pub struct Sideways(pub Act);
/// Part of a row that keys already work as a whole. Only for pointers.
#[derive(Component)]
pub struct Inner;
/// A list that scrolls when it does not fit.
#[derive(Component)]
pub struct Scrolls;

#[derive(Message, Clone, Copy, Debug)]
pub struct Pressed(pub Act);

/// Menu moves from keys or a gamepad this frame.
#[derive(Resource, Default, Clone, Copy)]
pub struct Nav {
    pub down: i32,
    pub right: i32,
    pub ok: bool,
}
/// The focused node, and whether to show it: a mouse needs no marker.
#[derive(Resource, Default)]
pub struct Focus {
    pub on: Option<Entity>,
    pub shown: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub id: u64,
    /// Logical pixels.
    pub at: Vec2,
    pub start: Vec2,
    pub moved: Vec2,
    pub pressed: bool,
    pub released: bool,
}
pub const MOUSE: u64 = u64::MAX;

/// Fingers, and the mouse while its button is down.
#[derive(Resource, Default)]
pub struct Pointers {
    pub all: Vec<Pointer>,
    /// Those that started on something pressable. The rest belong to the game.
    pub taken: HashSet<u64>,
    /// Where the free mouse hovers.
    pub hover: Option<Vec2>,
    pub held: HashSet<Thumb>,
    /// Fingers were seen, so show the thumb controls.
    pub touch: bool,
}

pub fn read_pointers(
    mut out: ResMut<Pointers>,
    touches: Res<Touches>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
) {
    let out = &mut *out;
    let mouse = windows.iter().next().and_then(Window::cursor_position);
    out.hover = mouse;
    let before = std::mem::take(&mut out.all);
    let known = |id| before.iter().find(|p| p.id == id && !p.released);
    for t in touches.iter() {
        out.touch = true;
        out.all.push(Pointer {
            id: t.id(),
            at: t.position(),
            start: t.start_position(),
            moved: t.delta(),
            pressed: touches.just_pressed(t.id()),
            released: false,
        });
    }
    let ended = touches.iter_just_released().chain(touches.iter_just_canceled());
    for t in ended {
        out.all.push(Pointer {
            id: t.id(),
            at: t.position(),
            start: t.start_position(),
            moved: Vec2::ZERO,
            pressed: false,
            released: true,
        });
    }
    let (down, up) = (
        buttons.pressed(MouseButton::Left),
        buttons.just_released(MouseButton::Left),
    );
    if let Some(at) = mouse
        && (down || up)
    {
        let start = known(MOUSE).map_or(at, |p| p.start);
        out.all.push(Pointer {
            id: MOUSE,
            at,
            start,
            moved: known(MOUSE).map_or(Vec2::ZERO, |p| at - p.at),
            pressed: buttons.just_pressed(MouseButton::Left),
            released: up,
        });
    }
}

type Pressable = (
    Entity,
    &'static Press,
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static InheritedVisibility,
    Option<&'static CalculatedClip>,
);

/// Turns pointers and menu keys into presses.
pub fn press(
    mut pointers: ResMut<Pointers>,
    nodes: Query<Pressable>,
    mut nav: ResMut<Nav>,
    mut focus: ResMut<Focus>,
    sideways: Query<&Sideways>,
    inner: Query<(), With<Inner>>,
    windows: Query<&Window>,
    mut out: MessageWriter<Pressed>,
) {
    let scale = windows.iter().next().map_or(1.0, Window::scale_factor);
    let hit = |at: Vec2| {
        let at = at * scale;
        let on = |(_, _, node, place, seen, clip): &(_, _, &ComputedNode, &UiGlobalTransform, &InheritedVisibility, Option<&CalculatedClip>)| {
            seen.get() && node.contains_point(**place, at) && clip.is_none_or(|c| c.contains_point(at))
        };
        nodes
            .iter()
            .filter(on)
            // Of nested nodes the smallest is meant.
            .min_by(|a, b| a.2.size().element_product().total_cmp(&b.2.size().element_product()))
            .map(|n| (n.0, n.1.0))
    };
    let p = &mut *pointers;
    p.held.clear();
    for pointer in &p.all {
        if pointer.pressed {
            p.taken.remove(&pointer.id);
            if hit(pointer.start).is_some() {
                p.taken.insert(pointer.id);
            }
        }
        if !p.taken.contains(&pointer.id) {
            continue;
        }
        let Some((_, start)) = hit(pointer.start) else {
            continue;
        };
        if let Act::Hold(thumb) = start {
            if !pointer.released {
                p.held.insert(thumb);
            }
        } else if let Act::Pick(which, _) = start {
            // Sliders follow the finger.
            if let Some((_, act @ Act::Pick(there, _))) = hit(pointer.at)
                && there == which
            {
                out.write(Pressed(act));
            }
        } else if pointer.released
            && pointer.at.distance(pointer.start) < 14.0
            && hit(pointer.at).is_some_and(|(_, act)| act == start)
        {
            out.write(Pressed(start));
        }
    }
    if p.all.iter().any(|q| q.pressed) {
        focus.shown = false;
    }

    // Keys walk through what can be pressed, line by line.
    let all: Vec<_> = nodes.iter().filter(|n| n.4.get() && !matches!(n.1.0, Act::Hold(_)) && !inner.contains(n.0)).map(|n| (n.0, n.1.0, n.3.translation / scale)).collect();
    let moves = std::mem::take(&mut *nav);
    let at = all.iter().position(|n| Some(n.0) == focus.on);
    let spots: Vec<_> = all.iter().map(|n| n.2).collect();
    let Some(i) = at else {
        // Still sliding in.
        if focus.on.is_some_and(|e| nodes.contains(e)) {
            return;
        }
        if (moves.down, moves.right) != (0, 0) || focus.on.is_some() {
            focus.on = first(&spots).map(|i| all[i].0);
            focus.shown |= moves.down != 0 || moves.right != 0;
        }
        return;
    };
    let (entity, act, _) = all[i];
    if moves.ok {
        if focus.shown {
            out.write(Pressed(act));
        }
        focus.shown = true;
    }
    let mut to = None;
    if moves.right != 0 {
        focus.shown = true;
        if let Ok(s) = sideways.get(entity) {
            out.write(Pressed(s.0.by(moves.right)));
        } else {
            to = beside(&spots, i, moves.right);
        }
    }
    if moves.down != 0 {
        // The first key press only shows where one is.
        to = if focus.shown { below(&spots, i, moves.down) } else { Some(i) };
        focus.shown = true;
    }
    if let Some(to) = to {
        focus.on = Some(all[to].0);
    }
}

/// Nodes less than this apart in height stand in one line.
const LINE: f32 = 12.0;

fn first(spots: &[Vec2]) -> Option<usize> {
    let top = spots.iter().map(|s| s.y).min_by(f32::total_cmp)?;
    (0..spots.len()).filter(|i| spots[*i].y < top + LINE).min_by(|a, b| spots[*a].x.total_cmp(&spots[*b].x))
}
/// The next in the same line.
fn beside(spots: &[Vec2], at: usize, step: i32) -> Option<usize> {
    let from = spots[at];
    let ahead = |s: &Vec2| (s.y - from.y).abs() < LINE && (s.x - from.x) * step as f32 > 0.5;
    (0..spots.len()).filter(|i| ahead(&spots[*i])).min_by(|a, b| spots[*a].x.sub(from.x).abs().total_cmp(&spots[*b].x.sub(from.x).abs()))
}
/// The nearest in the next line down or up. After the last line comes the first.
fn below(spots: &[Vec2], at: usize, step: i32) -> Option<usize> {
    let from = spots[at];
    let sign = step as f32;
    let next = |past: f32| spots.iter().map(|s| s.y * sign).filter(|y| *y > past).min_by(f32::total_cmp);
    let line = next(from.y * sign + LINE).or_else(|| next(f32::MIN))?;
    (0..spots.len()).filter(|i| (spots[*i].y * sign - line).abs() < LINE).min_by(|a, b| (spots[*a].x - from.x).abs().total_cmp(&(spots[*b].x - from.x).abs()))
}

/// How much a pressable node shines, 0 to 1: under the pointer, in focus, or held.
#[derive(Component, Clone, Copy, Default, PartialEq)]
pub struct Lit(pub f32);
/// Plain words that step forward when they shine. The first child is the mark in front, the second the words.
#[derive(Component)]
#[require(Lit)]
pub struct Entry {
    pub calm: Color,
}
/// A round or square button with a ground of its own.
#[derive(Component)]
#[require(Lit)]
pub struct Plate;
/// Marks the tab, filter or swatch that is chosen now.
#[derive(Component)]
pub struct Chosen;

pub fn light_up(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    focus: Res<Focus>,
    pointers: Res<Pointers>,
    windows: Query<&Window>,
    mut nodes: Query<(Entity, &Press, &ComputedNode, &UiGlobalTransform, &mut Lit, Option<&Entry>, Option<&mut BackgroundColor>, Has<Chosen>, &Children)>,
    mut texts: Query<(&mut TextColor, &mut UiTransform), Without<ImageNode>>,
    mut marks: Query<(&mut ImageNode, &mut UiTransform), Without<TextColor>>,
) {
    let scale = windows.iter().next().map_or(1.0, Window::scale_factor);
    let step = if settings.calm { 1.0 } else { ease(16.0, time.delta_secs().min(0.1)) };
    for (e, press, node, place, mut lit, entry, back, chosen, children) in &mut nodes {
        let on = match press.0 {
            Act::Hold(thumb) => pointers.held.contains(&thumb),
            _ => (focus.shown && focus.on == Some(e)) || (!focus.shown && pointers.hover.is_some_and(|at| node.contains_point(*place, at * scale))),
        };
        let goal = if on { 1.0 } else { 0.0 };
        if lit.0 != goal {
            let next = lit.0 + (goal - lit.0) * step;
            lit.0 = if (next - goal).abs() < 0.01 { goal } else { next };
        }
        let k = lit.0;
        if let (Some(mut back), None) = (back, entry) {
            back.set_if_neq(BackgroundColor(SHADE.mix(&AMBER.with_alpha(0.85), k * 0.75)));
        }
        let Some(entry) = entry else { continue };
        for c in children {
            // How solid they are is up to whoever fades them.
            if let Ok((mut color, mut at)) = texts.get_mut(*c) {
                let want = if chosen { AMBER } else { entry.calm.mix(&AMBER, k) };
                color.set_if_neq(TextColor(want.with_alpha(color.0.alpha())));
                at.set_if_neq(UiTransform::from_translation(Val2::px(k * 10.0, 0.0)));
            }
            if let Ok((mut mark, mut at)) = marks.get_mut(*c) {
                let want = mark.color.with_alpha(k);
                if mark.color != want {
                    mark.color = want;
                }
                at.set_if_neq(UiTransform::from_translation(Val2::px((k - 1.0) * 14.0, 0.0)));
            }
        }
    }
}

/// Wheel, a dragging finger, or keeping the focused row in sight.
pub fn scroll(
    wheel: Res<AccumulatedMouseScroll>,
    pointers: Res<Pointers>,
    focus: Res<Focus>,
    scale: Res<UiScale>,
    places: Query<(&ComputedNode, &UiGlobalTransform)>,
    mut lists: Query<(Entity, &mut ScrollPosition), With<Scrolls>>,
) {
    for (list, mut at) in &mut lists {
        let Ok((node, place)) = places.get(list) else {
            continue;
        };
        let mut by = -wheel.delta.y * if wheel.delta.y.abs() < 20.0 { 24.0 } else { 0.6 };
        for p in pointers.all.iter().filter(|p| !p.released) {
            by -= p.moved.y / scale.0;
        }
        if focus.is_changed()
            && focus.shown
            && let Some(Ok((n, t))) = focus.on.map(|e| places.get(e))
        {
            let half = (node.size().y - n.size().y) * 0.5 - 6.0;
            let off = t.translation.y - place.translation.y;
            by += (off - off.clamp(-half.max(0.0), half.max(0.0))) * node.inverse_scale_factor();
        }
        if by != 0.0 {
            let most = (node.content_size().y - node.size().y).max(0.0) * node.inverse_scale_factor();
            at.y = (at.y + by).clamp(0.0, most);
        }
    }
}

/// Size of the window, or of the picture when there is none.
pub fn screen(windows: &Query<&Window>, args: &harness::Args) -> Vec2 {
    let picture = || {
        let (w, h) = args.get("size")?.split_once('x')?;
        Some(Vec2::new(w.parse().ok()?, h.parse().ok()?))
    };
    windows.iter().next().map(|w| w.size()).or_else(picture).unwrap_or(Vec2::new(960.0, 540.0))
}

/// Bigger screens get bigger letters by themselves; the setting goes on top.
pub fn fit(settings: Res<Settings>, windows: Query<&Window>, args: Res<harness::Args>, mut scale: ResMut<UiScale>) {
    let Vec2 { x: wide, y: height } = screen(&windows, &args);
    // A phone held upright is narrow: shrink rather than spill.
    let fit = (height / 600.0).max(1.0) * (wide / 480.0).min(1.0);
    // However big the letters, some lines of them must fit.
    let most = (height / 360.0).max(fit);
    let want = (fit * settings.text_size as f32 / 100.0).min(most);
    if (scale.0 - want).abs() > 0.001 {
        scale.0 = want;
    }
}

/// An entry of a menu: words, and a claw mark that comes in front of them when it shines.
pub fn entry(p: &mut ChildSpawnerCommands, fonts: &Fonts, icons: &Icons, words: &str, size: f32, act: Act) -> Entity {
    let node = Node { align_items: AlignItems::Center, column_gap: px(2.0), padding: UiRect::vertical(px(size * 0.10)), flex_shrink: 0.0, ..default() };
    p.spawn((Press(act), Entry { calm: INK }, node))
        .with_children(|p| {
            p.spawn(icons.node(Icon::Claw, size * 0.8, AMBER.with_alpha(0.0)));
            p.spawn((fonts.title(words, size, INK), UiTransform::from_translation(Val2::ZERO)));
        })
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_walk_line_by_line_and_come_round() {
        // Three tabs, then two entries on the left and one far right.
        let spots: Vec<_> = [(300.0, 20.0), (100.0, 21.0), (200.0, 19.0), (90.0, 100.0), (95.0, 140.0), (600.0, 141.0)].map(Vec2::from).to_vec();
        assert_eq!(first(&spots), Some(1));
        assert_eq!(beside(&spots, 1, 1), Some(2));
        assert_eq!(beside(&spots, 2, 1), Some(0));
        assert_eq!(beside(&spots, 0, 1), None);
        assert_eq!(below(&spots, 0, 1), Some(3));
        assert_eq!(below(&spots, 3, 1), Some(4));
        assert_eq!(beside(&spots, 4, 1), Some(5));
        // Past the end, and back.
        assert_eq!(below(&spots, 4, 1), Some(1));
        assert_eq!(below(&spots, 1, -1), Some(4));
        assert_eq!(first(&[]), None);
    }
}
