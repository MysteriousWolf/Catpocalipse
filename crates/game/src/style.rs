//! One look for everything flat: colours, letter sizes, spacings and movement. Nothing on the screen may use a
//! number of its own where one of these will do.

use crate::settings::Settings;
use bevy::prelude::*;

pub const INK: Color = Color::srgb(0.97, 0.95, 0.90);
pub const FAINT: Color = Color::srgb(0.74, 0.72, 0.67);
/// The one accent.
pub const AMBER: Color = Color::srgb(1.0, 0.74, 0.22);
pub const GOOD: Color = Color::srgb(0.62, 0.86, 0.52);
pub const BAD: Color = Color::srgb(1.0, 0.42, 0.34);
pub const COOL: Color = Color::srgb(0.58, 0.82, 0.94);
/// Letters on the accent.
pub const NIGHT: Color = Color::srgb(0.055, 0.052, 0.06);
/// Behind what has to be read over anything.
pub const SHADE: Color = Color::srgba(0.045, 0.043, 0.05, 0.80);

// Letter sizes, for a screen 600 units high.
pub const NOTE: f32 = 14.0;
pub const SMALL: f32 = 17.0;
pub const BODY: f32 = 20.0;
pub const ENTRY: f32 = 27.0;
pub const HEAD: f32 = 38.0;
pub const HUGE: f32 = 74.0;

// Spacings.
pub const GAP: f32 = 4.0;
pub const STEP: f32 = 8.0;
pub const ROOM: f32 = 16.0;
/// From the edge of the screen.
pub const EDGE: f32 = 22.0;

#[derive(Resource, Clone)]
pub struct Fonts {
    plain: Handle<Font>,
    bold: Handle<Font>,
    black: Handle<Font>,
}
impl FromWorld for Fonts {
    fn from_world(world: &mut World) -> Self {
        let mut fonts = world.resource_mut::<Assets<Font>>();
        let mut add = |bytes: &[u8]| fonts.add(Font::from_bytes(bytes.to_vec()));
        Self {
            plain: add(include_bytes!("../assets/BarlowCondensed-Medium.ttf")),
            bold: add(include_bytes!("../assets/BarlowCondensed-Bold.ttf")),
            black: add(include_bytes!("../assets/BarlowCondensed-Black.ttf")),
        }
    }
}

/// Letters with a shadow of their own, so they need no box behind them.
pub type Lettering = (Text, TextFont, TextColor, TextShadow);
fn lettering(font: &Handle<Font>, words: String, size: f32, color: Color) -> Lettering {
    let shadow = TextShadow { offset: Vec2::splat((size * 0.05).clamp(1.0, 3.0)), color: Color::srgba(0.0, 0.0, 0.0, SHADOW) };
    (Text::new(words), TextFont::from_font_size(size).with_font(font.clone()), TextColor(color), shadow)
}
const SHADOW: f32 = 0.8;

impl Fonts {
    /// Plain words.
    pub fn text(&self, words: impl Into<String>, size: f32, color: Color) -> Lettering {
        lettering(&self.plain, words.into(), size, color)
    }
    /// Labels, names and numbers.
    pub fn loud(&self, words: impl Into<String>, size: f32, color: Color) -> Lettering {
        lettering(&self.bold, words.into(), size, color)
    }
    /// Titles: heavy capitals.
    pub fn title(&self, words: impl AsRef<str>, size: f32, color: Color) -> Lettering {
        lettering(&self.black, words.as_ref().to_uppercase(), size, color)
    }
    /// A piece of a title in another colour.
    pub fn heavy(&self, words: &str, size: f32, color: Color) -> (TextSpan, TextFont, TextColor) {
        (TextSpan::new(words), TextFont::from_font_size(size).with_font(self.black.clone()), TextColor(color))
    }
    /// A piece of a line in another colour.
    pub fn span(&self, words: impl Into<String>, size: f32, color: Color) -> (TextSpan, TextFont, TextColor) {
        (TextSpan::new(words), TextFont::from_font_size(size).with_font(self.bold.clone()), TextColor(color))
    }
}

pub fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
/// A clan's colour, light enough to read as letters.
pub fn bright(hex: u32) -> Color {
    rgb(hex).mix(&Color::WHITE, 0.32)
}

/// Splits a line at its `*marks*`: pieces, and whether each stands out.
pub fn marked(line: &str) -> impl Iterator<Item = (&str, bool)> {
    line.split('*').enumerate().map(|(i, s)| (s, i % 2 == 1)).filter(|(s, _)| !s.is_empty())
}

pub fn pad(x: f32, y: f32) -> UiRect {
    UiRect::axes(Val::Px(x), Val::Px(y))
}
pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}
pub fn row(gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: px(gap), ..default() }
}
pub fn full() -> Node {
    Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }
}
/// Anywhere: left, right, top, bottom. NAN leaves a side open.
pub fn at(left: f32, right: f32, top: f32, bottom: f32, node: Node) -> Node {
    let v = |x: f32| if x.is_nan() { Val::Auto } else { px(x) };
    Node { position_type: PositionType::Absolute, left: v(left), right: v(right), top: v(top), bottom: v(bottom), ..node }
}
pub const OPEN: f32 = f32::NAN;

/// Light is mixed as light, so darkness has to be nearly solid before it looks dark.
///
/// Darkness that thins out towards `angle` (radians, clockwise from up), to read letters on any picture.
pub fn scrim(angle: f32, dark: f32) -> BackgroundGradient {
    let shade = |a: f32| Color::srgba(0.03, 0.028, 0.035, a);
    LinearGradient::new(
        angle,
        vec![ColorStop::percent(shade(dark), 0.0), ColorStop::percent(shade(dark * 0.72), 35.0), ColorStop::percent(shade(dark * 0.2), 75.0), ColorStop::percent(shade(0.0), 100.0)],
    )
    .into()
}
/// Like [`scrim`], but nothing shows through until near its end.
pub fn wall(angle: f32) -> BackgroundGradient {
    let shade = |a: f32| Color::srgba(0.045, 0.043, 0.05, a);
    LinearGradient::new(angle, vec![ColorStop::percent(shade(0.995), 0.0), ColorStop::percent(shade(0.985), 80.0), ColorStop::percent(shade(0.0), 100.0)]).into()
}
/// A dark strip that is soft at both ends, for a line of words in the middle.
pub fn band(dark: f32) -> BackgroundGradient {
    let shade = |a: f32| Color::srgba(0.03, 0.028, 0.035, a);
    LinearGradient::new(TO_RIGHT, vec![ColorStop::percent(shade(0.0), 0.0), ColorStop::percent(shade(dark), 22.0), ColorStop::percent(shade(dark), 78.0), ColorStop::percent(shade(0.0), 100.0)]).into()
}
pub const TO_RIGHT: f32 = std::f32::consts::FRAC_PI_2;
pub const TO_BOTTOM: f32 = std::f32::consts::PI;
pub const TO_TOP: f32 = 0.0;

/// How far to go towards a goal in `dt`, the same at any frame rate.
pub fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}
/// Quick at first, soft at the end.
pub fn soft(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

/// Something that comes and goes: it slides in from `from` and its letters and pictures fade with it.
#[derive(Component, Clone, Copy)]
pub struct Fader {
    pub on: bool,
    /// 0 away, 1 there.
    pub now: f32,
    pub from: Vec2,
    pub rate: f32,
    /// Takes no room while it is away.
    pub folds: bool,
}
impl Fader {
    pub fn new(from: Vec2) -> Self {
        Self { on: false, now: 0.0, from, rate: 5.0, folds: false }
    }
    pub fn folding(self) -> Self {
        Self { folds: true, ..self }
    }
    /// Comes at once when it is made.
    pub fn enter(from: Vec2) -> Self {
        Self { on: true, ..Self::new(from) }
    }
    pub fn after(self, wait: f32) -> Self {
        Self { now: -wait * self.rate, ..self }
    }
}
/// How much of a thing in a [`Fader`] shows when it is fully there. For backgrounds; letters are always full.
#[derive(Component, Clone, Copy)]
pub struct Solid(pub f32);

pub fn fade(
    time: Res<Time<Real>>,
    args: Res<harness::Args>,
    settings: Res<Settings>,
    mut faders: Query<(Entity, &mut Fader, &mut UiTransform, &mut Visibility, &mut Node)>,
    children: Query<&Children>,
    mut texts: Query<(&mut TextColor, Option<&mut TextShadow>)>,
    mut pictures: Query<&mut ImageNode>,
    mut backs: Query<(&mut BackgroundColor, &Solid)>,
    nested: Query<(), With<Fader>>,
) {
    let dt = if args.has("shot") { 1.0 / 60.0 } else { time.delta_secs().min(0.1) };
    for (root, mut f, mut place, mut seen, mut node) in &mut faders {
        let goal = if f.on { 1.0 } else { 0.0 };
        let was = f.now;
        let fold = if f.on || f.now > 0.0 { Display::Flex } else { Display::None };
        if f.folds && node.display != fold {
            node.display = fold;
        }
        if f.now != goal {
            let step = f.rate * dt;
            let next = if settings.calm && f.now >= 0.0 { goal } else if f.on { (f.now + step).min(1.0) } else { (f.now.min(1.0) - step).max(0.0) };
            f.now = next;
        }
        let there = f.now > 0.0;
        seen.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
        if !there {
            continue;
        }
        let k = soft(f.now);
        let off = f.from * (1.0 - k);
        if was != f.now || place.translation != Val2::px(off.x, off.y) {
            place.translation = Val2::px(off.x, off.y);
        }
        if was == 1.0 && f.now == 1.0 {
            continue;
        }
        let mut open = vec![root];
        while let Some(e) = open.pop() {
            if let Ok((mut color, shadow)) = texts.get_mut(e) {
                color.0.set_alpha(k);
                if let Some(mut s) = shadow {
                    s.color.set_alpha(k * SHADOW);
                }
            }
            if let Ok(mut picture) = pictures.get_mut(e) {
                picture.color.set_alpha(k);
            }
            if let Ok((mut back, solid)) = backs.get_mut(e) {
                back.0.set_alpha(solid.0 * k);
            }
            if let Ok(more) = children.get(e) {
                open.extend(more.iter().filter(|c| !nested.contains(*c)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_words_are_found_between_asterisks() {
        let got: Vec<_> = marked("Go to *Quince Lane*. There is *a fish*.").collect();
        assert_eq!(got, [("Go to ", false), ("Quince Lane", true), (". There is ", false), ("a fish", true), (".", false)]);
        for m in catsim::missions::MISSIONS {
            assert_eq!(m.text.matches('*').count() % 2, 0, "{}", m.text);
        }
    }
}
