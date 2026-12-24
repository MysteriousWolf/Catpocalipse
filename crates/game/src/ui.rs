//! Building blocks for everything drawn flat on the screen, and one way to press it: mouse, fingers,
//! keys and gamepad all end up as [`Pressed`].

use crate::settings::{Line, Settings};
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use bevy::ui::{CalculatedClip, UiGlobalTransform};
use catsim::world::Order;

pub const INK: Color = Color::srgb(0.96, 0.94, 0.88);
pub const FAINT: Color = Color::srgb(0.78, 0.75, 0.68);
pub const AMBER: Color = Color::srgb(1.0, 0.76, 0.32);
pub const GOOD: Color = Color::srgb(0.62, 0.88, 0.5);
pub const BAD: Color = Color::srgb(1.0, 0.5, 0.42);
/// Behind text, dark enough to read over snow.
pub const SHADE: Color = Color::srgba(0.05, 0.045, 0.06, 0.78);
const BUTTON: Color = Color::srgba(0.16, 0.15, 0.19, 0.92);
const BUTTON_LIT: Color = Color::srgba(0.4, 0.29, 0.12, 0.96);

#[derive(Resource, Clone)]
pub struct Fonts {
    pub plain: Handle<Font>,
    pub bold: Handle<Font>,
}
impl FromWorld for Fonts {
    fn from_world(world: &mut World) -> Self {
        let mut fonts = world.resource_mut::<Assets<Font>>();
        let mut add = |bytes: &[u8]| fonts.add(Font::from_bytes(bytes.to_vec()));
        Self {
            plain: add(include_bytes!("../assets/BarlowCondensed-Medium.ttf")),
            bold: add(include_bytes!("../assets/BarlowCondensed-Bold.ttf")),
        }
    }
}
impl Fonts {
    /// Plain words.
    pub fn text(&self, words: impl Into<String>, size: f32, color: Color) -> Lettering {
        lettering(&self.plain, words.into(), size, color)
    }
    pub fn loud(&self, words: impl Into<String>, size: f32, color: Color) -> Lettering {
        lettering(&self.bold, words.into(), size, color)
    }
}

pub type Lettering = (Text, TextFont, TextColor);
fn lettering(font: &Handle<Font>, words: String, size: f32, color: Color) -> Lettering {
    let font = TextFont::from_font_size(size).with_font(font.clone());
    (Text::new(words), font, TextColor(color))
}

/// Buttons a thumb holds down while playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thumb {
    Leap,
    Swipe,
    Stalk,
    Use,
    Blink,
    Ability,
    Hiss,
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
    NextLook(i32),
    NextColor(i32),
    NextName,
    NextClan,
    EditName,
    EditClan,
    EditAddress,
    Set(Line, i32),
    Order(Order),
    Hold(Thumb),
}

/// Marks a node that can be pressed.
#[derive(Component, Clone, Copy)]
pub struct Press(pub Act);
/// Sideways keys on the focused node do this instead.
#[derive(Component, Clone, Copy)]
pub struct Sideways(pub fn(i32) -> Act);
/// A settings row: sideways keys step it.
#[derive(Component, Clone, Copy)]
pub struct Row(pub Line);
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
    rows: Query<&Row>,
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

    // Keys walk through what can be pressed in reading order.
    let mut order: Vec<_> = nodes
        .iter()
        .filter(|n| n.4.get() && !matches!(n.1.0, Act::Hold(_)))
        .map(|n| (n.0, n.1.0, n.3.translation))
        .collect();
    order.sort_by(|a, b| (a.2.y.round(), a.2.x).partial_cmp(&(b.2.y.round(), b.2.x)).unwrap_or(std::cmp::Ordering::Equal));
    let moves = std::mem::take(&mut *nav);
    let at = order.iter().position(|n| Some(n.0) == focus.on);
    if moves.down != 0 && !order.is_empty() {
        let n = order.len() as i32;
        let next = at.map_or(0, |i| (i as i32 + moves.down).rem_euclid(n));
        focus.on = Some(order[next as usize].0);
        focus.shown = true;
    }
    if let Some(i) = at {
        let (entity, act, _) = order[i];
        if moves.ok {
            out.write(Pressed(act));
        }
        if moves.right != 0 {
            if let Ok(row) = rows.get(entity) {
                out.write(Pressed(Act::Set(row.0, moves.right)));
            } else if let Ok(s) = sideways.get(entity) {
                out.write(Pressed((s.0)(moves.right)));
            }
        }
    } else if focus.on.is_some() || moves.ok {
        focus.on = order.first().map(|n| n.0);
    }
}

pub fn light_up(
    focus: Res<Focus>,
    pointers: Res<Pointers>,
    windows: Query<&Window>,
    mut nodes: Query<(Entity, &Press, &ComputedNode, &UiGlobalTransform, &mut BackgroundColor)>,
) {
    let scale = windows.iter().next().map_or(1.0, Window::scale_factor);
    for (e, press, node, place, mut color) in &mut nodes {
        let lit = match press.0 {
            Act::Hold(thumb) => pointers.held.contains(&thumb),
            _ => {
                let over = |at: Vec2| node.contains_point(*place, at * scale);
                (focus.shown && focus.on == Some(e)) || pointers.hover.is_some_and(over)
            }
        };
        let want = if lit { BUTTON_LIT } else { BUTTON };
        color.set_if_neq(BackgroundColor(want));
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
    let want = fit * settings.text_size as f32 / 100.0;
    if (scale.0 - want).abs() > 0.001 {
        scale.0 = want;
    }
}

pub fn pad(x: f32, y: f32) -> UiRect {
    UiRect::axes(Val::Px(x), Val::Px(y))
}

/// A button with words on it.
pub fn button(p: &mut ChildSpawnerCommands, fonts: &Fonts, words: impl Into<String>, act: Act) -> Entity {
    p.spawn((
        Press(act),
        Node {
            padding: pad(14.0, 7.0),
            min_height: px(36.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(6.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(BUTTON),
    ))
    .with_child(fonts.loud(words, 19.0, INK))
    .id()
}
