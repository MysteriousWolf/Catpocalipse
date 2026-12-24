//! What lies over the picture while playing. The small map stays; everything else comes when it matters, sits
//! right on the picture, and goes again.

pub mod cards;
pub mod tags;
pub mod thumbs;
pub mod wheel;

use crate::actors::is_foe;
use crate::camera::Eye;
use crate::chart::{Chart, ChartMaterial};
use crate::client::{Client, Stage, Streets};
use crate::guide::Guide;
use crate::icons::{Icon, Icons};
use crate::input::{Controls, Device};
use crate::minimap::{self, clan_look};
use crate::settings::Settings;
use crate::style::*;
use crate::subtitles::Subtitles;
use crate::ui::{Act, Press, Thumb, screen};
use bevy::prelude::*;
use catsim::cat::Role;
use catsim::missions::MISSIONS;
use catsim::view::{CatView, Frame, PartnerView};
use catsim::world::{GameEvent, PartnerMood, Tone};

#[derive(Component)]
pub struct HudRoot;
/// What moves when the screen is narrow or thumbs are on it.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// Bottom left, or top left when thumbs rule the bottom.
    Map,
    Status,
    News,
    /// What to do, what can be done here, and who says what.
    Middle,
    /// Attention and respect, top right.
    Corner,
    Friend,
    Place,
    Pause,
    /// The round buttons as one.
    Keys,
}
/// Names keep off these.
#[derive(Component)]
pub struct Wall;

/// A bother, with a picture and a few words that leave sooner than the picture.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    Hungry,
    Ticks,
    Hurt,
    Wet,
    Scared,
}
const TROUBLES: [(Trouble, Icon, Color); 5] = [
    (Trouble::Hungry, Icon::Belly, AMBER),
    (Trouble::Ticks, Icon::Tick, BAD),
    (Trouble::Hurt, Icon::Bandage, BAD),
    (Trouble::Wet, Icon::Drop, COOL),
    (Trouble::Scared, Icon::Fear, INK),
];
#[derive(Component)]
pub struct TroubleWords(Trouble, f32);

#[derive(Component)]
pub struct Prompt;
#[derive(Component)]
pub struct PromptWords;
#[derive(Component)]
pub struct Cap;
#[derive(Component)]
pub struct CapWords;
#[derive(Component)]
pub struct Task;
#[derive(Component)]
pub struct TaskWords;
/// How far a scent mark is.
#[derive(Component)]
pub struct MarkBar;
#[derive(Component)]
pub struct MarkFill;
#[derive(Component)]
pub struct Paws;
#[derive(Component)]
pub struct OnePaw(usize);
#[derive(Component)]
pub struct Respect;
#[derive(Component)]
pub struct RespectWords;
#[derive(Component)]
pub struct Friend;
#[derive(Component)]
pub struct FriendFace;
#[derive(Component)]
pub struct FriendWords;
#[derive(Component)]
pub struct FriendCap;
#[derive(Component)]
pub struct PlaceBox;
#[derive(Component)]
pub struct PlaceWords(bool);
#[derive(Component)]
pub struct PlaceMark;
#[derive(Component)]
pub struct NewsList;
#[derive(Component)]
pub struct News(f32);
#[derive(Component)]
pub struct TalkList;
#[derive(Component)]
pub struct Line(u64);
/// Points at where the story, or a sulking friend, wants the player.
#[derive(Component)]
pub struct Marker;
#[derive(Component)]
pub struct MarkerWords;
#[derive(Component)]
pub struct MarkerPlate;
/// Beside the marker when the place is out of the picture: which way to turn.
#[derive(Component)]
pub struct MarkerArrow;

const FACE: f32 = 58.0;

/// A key as it looks on the board.
fn cap(p: &mut ChildSpawnerCommands, f: &Fonts, label: &str, size: f32) -> Entity {
    let node = Node { min_width: px(size * 1.35), height: px(size * 1.35), padding: pad(6.0, 0.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(4.0)), flex_shrink: 0.0, ..default() };
    let (words, font, color, _) = f.loud(label, size, NIGHT);
    p.spawn((node, BackgroundColor(INK), Solid(1.0))).with_child((CapWords, words, font, color)).id()
}

pub fn build(
    mut commands: Commands,
    fonts: Res<Fonts>,
    icons: Res<Icons>,
    chart: Res<Chart>,
    mut materials: ResMut<Assets<ChartMaterial>>,
) {
    let f = &*fonts;
    let centred = TextLayout::justify(Justify::Center);
    commands.spawn((HudRoot, full(), Visibility::Hidden)).with_children(|p| {
        minimap::build(p, f, &icons, &chart, &mut materials);
        p.spawn((Part::Status, Wall, at(OPEN, OPEN, OPEN, OPEN, column(STEP)))).with_children(|p| {
            for (which, icon, color) in TROUBLES {
                p.spawn((which, Fader::new(Vec2::new(-14.0, 0.0)).folding(), row(STEP))).with_children(|p| {
                    p.spawn(icons.node(icon, 24.0, color));
                    p.spawn((TroubleWords(which, 0.0), Fader::new(Vec2::new(-10.0, 0.0)), Node::default())).with_child((f.text("", SMALL, INK), TextLayout::no_wrap()));
                });
            }
        });
        p.spawn((Part::News, Wall, NewsList, at(OPEN, OPEN, OPEN, OPEN, Node { max_width: px(270.0), ..column(GAP) })));
        p.spawn((Part::Corner, Wall, at(OPEN, EDGE, EDGE - 4.0, OPEN, Node { align_items: AlignItems::FlexEnd, ..column(GAP) }))).with_children(|p| {
            p.spawn((Paws, Fader::new(Vec2::new(0.0, -14.0)).folding(), row(GAP))).with_children(|p| {
                for i in 0..5 {
                    p.spawn((OnePaw(i), icons.node(Icon::Paw, 28.0, INK)));
                }
            });
            p.spawn((Respect, Fader::new(Vec2::new(18.0, 0.0)).folding(), row(STEP))).with_child((RespectWords, f.title("", ENTRY, INK)));
        });
        p.spawn((Part::Place, PlaceBox, Fader { rate: 2.6, ..Fader::new(Vec2::new(30.0, 0.0)) }, at(OPEN, EDGE, OPEN, EDGE, Node { align_items: AlignItems::FlexEnd, ..column(0.0) }))).with_children(|p| {
            p.spawn((PlaceWords(false), f.title("", HEAD, INK), TextLayout::no_wrap()));
            p.spawn(row(6.0)).with_children(|p| {
                p.spawn((PlaceMark, icons.node(Icon::Paw, 18.0, INK)));
                p.spawn((PlaceWords(true), f.loud("", SMALL, FAINT), TextLayout::no_wrap()));
            });
        });
        let hold = Press(Act::Hold(Thumb::Swap));
        p.spawn((Part::Friend, Wall, Friend, hold, Fader::new(Vec2::new(24.0, 0.0)), at(OPEN, EDGE, OPEN, EDGE, row(10.0)))).with_children(|p| {
            p.spawn(Node { align_items: AlignItems::FlexEnd, ..column(2.0) }).with_child((FriendWords, f.text("", SMALL, INK), TextLayout::justify(Justify::Right)));
            let ring = Node { width: px(FACE), height: px(FACE), border: UiRect::all(px(4.0)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() };
            p.spawn((ring, BackgroundColor(SHADE), Solid(0.8), BorderGradient::default())).with_children(|p| {
                p.spawn((FriendFace, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, icons.on(Icon::Cat, INK)));
                p.spawn((FriendCap, at(OPEN, -8.0, OPEN, -8.0, default()))).with_children(|p| _ = cap(p, f, "X", NOTE));
            });
        });
        // Bottom middle.
        p.spawn((Part::Middle, Wall, at(OPEN, OPEN, OPEN, EDGE - 6.0, Node { align_items: AlignItems::Center, ..column(STEP) }))).with_children(|p| {
            p.spawn((MarkBar, Fader::new(Vec2::ZERO).folding(), Node { width: px(170.0), height: px(6.0), ..default() }, BackgroundColor(SHADE), Solid(0.8)))
                .with_child((MarkFill, Node { height: Val::Percent(100.0), ..default() }, BackgroundColor(AMBER), Solid(1.0)));
            p.spawn((Prompt, Fader { rate: 8.0, ..Fader::new(Vec2::new(0.0, 8.0)).folding() }, row(STEP))).with_children(|p| {
                let e = cap(p, f, "E", SMALL);
                p.commands().entity(e).insert(Cap);
                p.spawn((PromptWords, f.loud("", BODY, INK)));
            });
            p.spawn((Task, Fader { rate: 3.0, ..Fader::new(Vec2::new(0.0, 12.0)).folding() }, Node { padding: pad(34.0, 3.0), max_width: Val::Percent(100.0), ..default() }, band(0.62))).with_child((TaskWords, f.loud("", BODY + 1.0, INK), centred));
            p.spawn((TalkList, Node { align_items: AlignItems::Center, ..column(GAP) }));
        });
        p.spawn((Marker, Node { position_type: PositionType::Absolute, align_items: AlignItems::Center, width: px(60.0), ..column(0.0) }, Visibility::Hidden)).with_children(|p| {
            let plate = Node { width: px(46.0), height: px(46.0), border: UiRect::all(px(3.0)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
            p.spawn((MarkerPlate, plate, UiTransform::default(), BackgroundColor(SHADE), BorderColor::all(AMBER))).with_children(|p| {
                p.spawn(icons.node(Icon::Job, 28.0, AMBER));
                p.spawn((MarkerArrow, Node { width: px(26.0), height: px(26.0), ..at(7.0, OPEN, 7.0, OPEN, default()) }, icons.on(Icon::Left, AMBER), UiTransform::default(), Visibility::Hidden));
            });
            p.spawn((MarkerWords, f.loud("", SMALL, INK)));
        });
        tags::build(p, f);
        thumbs::build(p, &icons);
        wheel::build(p, f, &icons);
    });
}

pub fn key(device: Device, keys: &'static str, pad: &'static str, thumb: &'static str) -> &'static str {
    match device {
        Device::Keys => keys,
        Device::Pad => pad,
        Device::Touch => thumb,
    }
}

fn say(text: &mut Mut<Text>, new: &str) {
    if text.0 != new {
        text.0 = new.to_owned();
    }
}

/// Whether the player listens to somebody. Walking off brings everything back.
pub fn scene(time: Res<Time>, subtitles: Res<Subtitles>, cards: Res<cards::Cards>, mut client: ResMut<Client>, mut still: Local<f32>) {
    let speed = client.me().map_or(0.0, |m| m.vx.hypot(m.vz));
    *still = match client.stage {
        Stage::Play if speed > 0.25 => 0.0,
        Stage::Play => *still + time.delta_secs(),
        _ => 1.0,
    };
    let next = client.frame.as_ref().is_some_and(|f| f.me.prompt == "Next");
    let listens = next || (*still > 0.5 && (subtitles.in_story() || cards.is_up()));
    if client.scene != listens {
        client.scene = listens;
    }
}

/// What bothers a cat, in a few words. `None` if it does not.
fn bother(which: Trouble, me: &CatView, frame: &Frame) -> Option<String> {
    match which {
        Trouble::Hungry if me.hunger > 0.85 => Some("Starving. Tell everyone.".into()),
        Trouble::Hungry if me.hunger > 0.6 => Some("Peckish.".into()),
        Trouble::Ticks => match me.care.all_ticks() {
            0 => None,
            1 => Some("One tick. Wash!".into()),
            n if me.care.neck_ticks > 0 => Some(format!("{n} ticks. Ask a friend.")),
            n => Some(format!("{n} ticks. Wash!")),
        },
        Trouble::Hurt if me.wounds.iter().any(|w| *w > 0.35) => Some("Limping.".into()),
        Trouble::Wet if me.wet > 0.4 => Some(if frame.me.traits.hates_rain > 0.5 { "Soaked. Furious." } else { "Soaked. Fine." }.into()),
        Trouble::Scared if me.feelings.fear > 0.5 => Some("Officially just careful.".into()),
        _ => None,
    }
}

pub fn troubles(
    time: Res<Time>,
    client: Res<Client>,
    mut all: Query<(&Trouble, &mut Fader), Without<TroubleWords>>,
    mut words: Query<(&mut TroubleWords, &mut Fader, &Children)>,
    mut texts: Query<&mut Text>,
) {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    for (which, mut f) in &mut all {
        f.on = !client.scene && bother(*which, me, frame).is_some();
    }
    for (mut w, mut f, children) in &mut words {
        let Some(new) = bother(w.0, me, frame) else {
            w.1 = 0.0;
            f.on = false;
            continue;
        };
        if let Some(Ok(mut t)) = children.first().map(|c| texts.get_mut(*c)) {
            // New words get read again.
            if t.0 != new {
                w.1 = 0.0;
            }
            say(&mut t, &new);
        }
        w.1 += time.delta_secs();
        f.on = w.1 < 6.0;
    }
}

/// How many want to have a word with the player, 0 to 5, in paws.
pub fn attention(frame: &Frame, me: &CatView) -> f32 {
    let mut sum = 0.0;
    for c in &frame.cats {
        let foe = is_foe(c, frame);
        let far = (c.x - me.x).hypot(c.z - me.z) as f32;
        if c.look != Some(me.id) || far > 25.0 || !(foe || c.role == Role::Dog) || c.mode == catsim::movement::Mode::Down {
            continue;
        }
        sum += match (c.role, c.feelings.anger as f32) {
            (Role::Dog, a) => 0.8 + a * 1.2,
            (Role::Leader, a) => 1.0 + a,
            (_, a) => 0.6 + a * 0.6,
        };
    }
    if frame.wars.iter().any(|w| w.involves(frame.me.clan)) {
        sum += 1.0;
    }
    sum.min(5.0)
}

#[derive(Default)]
pub struct Memory {
    level: f32,
    respect: Option<u32>,
    gained: u32,
    counted: f32,
}

/// Attention and respect.
pub fn corner(
    time: Res<Time>,
    client: Res<Client>,
    mut now: Local<Memory>,
    mut paws: Query<&mut Fader, (With<Paws>, Without<Respect>)>,
    mut one: Query<(&OnePaw, &mut ImageNode, &mut UiTransform)>,
    mut respect: Query<&mut Fader, With<Respect>>,
    mut words: Query<&mut Text, With<RespectWords>>,
) {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    let dt = time.delta_secs() * client.pace().min(1.0);
    let want = attention(frame, me);
    // They forget slower than they notice.
    now.level = if want > now.level { (now.level + dt * 4.0).min(want) } else { (now.level - dt * 0.45).max(want) };
    let cooling = want + 0.3 < now.level;
    for mut f in &mut paws {
        f.on = now.level > 0.35 && !client.scene;
    }
    for (paw, mut picture, mut place) in &mut one {
        // Filled from the right, as they stand in the corner.
        let lit = now.level > (4 - paw.0) as f32 + 0.25;
        let flash = cooling && (client.clock * 2.4).fract() < 0.4;
        // How solid it is, the fader decides.
        let color = if lit && !flash { AMBER } else { Color::srgb(0.36, 0.35, 0.34) }.with_alpha(picture.color.alpha());
        if picture.color != color {
            picture.color = color;
        }
        place.set_if_neq(UiTransform::from_scale(Vec2::splat(if lit { 1.0 } else { 0.84 })));
    }
    let total = frame.me.respect;
    let before = now.respect.replace(total).unwrap_or(total);
    if total > before {
        now.gained = if now.counted < 4.5 { now.gained } else { 0 } + total - before;
        now.counted = 0.0;
    } else if total < before {
        now.gained = 0;
    }
    now.counted += time.delta_secs();
    let on = now.gained > 0 && now.counted < 4.5;
    for mut f in &mut respect {
        f.on = on;
    }
    if on {
        let up = soft(now.counted / 1.2);
        let shown = total - ((1.0 - up) * now.gained as f32).round() as u32;
        for mut t in &mut words {
            say(&mut t, &format!("+{}  RESPECT  {shown}", now.gained));
        }
    }
}

/// The name of a street on entering it.
pub fn place(
    time: Res<Time>,
    client: Res<Client>,
    streets: Res<Streets>,
    icons: Res<Icons>,
    mut last: Local<(Option<usize>, f32)>,
    mut boxes: Query<&mut Fader, With<PlaceBox>>,
    mut words: Query<(&PlaceWords, &mut Text)>,
    mut mark: Query<&mut ImageNode, With<PlaceMark>>,
) {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    let Some(block) = streets.0.block_at(me.x, me.z) else { return };
    // Not for every step across a street corner.
    let inside = (me.x - block.x).abs().max((me.z - block.z).abs()) < 24.0;
    if last.0 != Some(block.id) && inside {
        *last = (Some(block.id), 0.0);
        let owner = clan_look(frame, frame.turf.get(block.id).and_then(|t| t.owner));
        let who = owner.map_or("Nobody’s yet", |o| o.2);
        for (w, mut t) in &mut words {
            let district = &streets.0.districts[block.district].name;
            say(&mut t, &if w.0 { format!("{who}  ·  {district}") } else { block.name.to_uppercase() });
        }
        for mut m in &mut mark {
            *m = owner.map_or(icons.on(Icon::Paw, FAINT), |o| icons.on(o.0, o.1));
        }
    }
    // It waits until everybody has finished talking.
    last.1 += if client.scene { 0.0 } else { time.delta_secs() };
    for mut f in &mut boxes {
        f.on = last.1 < 4.5 && !client.scene && client.stage == Stage::Play;
    }
}

/// How the other half of the duo is doing, in one line. Nothing when there is nothing to say.
fn partner_words(p: &PartnerView) -> String {
    match p.mood {
        _ if p.health <= 0.0 => format!("{} is down!", p.name),
        PartnerMood::Fond => format!("{} likes you.\nDo not mention it.", p.name),
        PartnerMood::Fine => p.name.clone(),
        PartnerMood::Sulking => format!("{} is sulking.\nBlink slowly. Bring food.", p.name),
        PartnerMood::Gone => format!("{} walked out.\nGo and make up.", p.name),
    }
}

pub fn friend(
    time: Res<Time>,
    client: Res<Client>,
    controls: Res<Controls>,
    mut portraits: ResMut<crate::menu::Portraits>,
    mut images: ResMut<Assets<Image>>,
    mut root: Query<&mut Fader, With<Friend>>,
    mut words: Query<&mut Text, (With<FriendWords>, Without<CapWords>)>,
    mut face: Query<&mut ImageNode, With<FriendFace>>,
    mut ring: Query<&mut BorderGradient>,
    mut caps: Query<(&mut Node, &Children), With<FriendCap>>,
    boxes: Query<&Children>,
    mut letters: Query<&mut Text, With<CapWords>>,
    mut last: Local<(u32, String, f32)>,
) {
    let partner = client.partner().filter(|_| client.stage == Stage::Play);
    for mut f in &mut root {
        f.on = partner.is_some() && !client.scene;
    }
    let Some(p) = partner else { return };
    let seed = client.cat(p.id).map(|c| c.seed);
    if let Some(seed) = seed
        && last.0 != seed + 1
    {
        last.0 = seed + 1;
        for mut f in &mut face {
            *f = ImageNode::new(portraits.get(seed, &mut images));
        }
    }
    // The words leave once read; trouble stays.
    let new = partner_words(p);
    if last.1 != new {
        (last.1, last.2) = (new, 0.0);
    }
    last.2 += time.delta_secs();
    let calm = p.health > 0.0 && matches!(p.mood, PartnerMood::Fond | PartnerMood::Fine);
    let shown = if calm && last.2 > 6.0 { "" } else { &last.1 };
    for mut t in &mut words {
        say(&mut t, shown);
    }
    let health = (p.health as f32 / 100.0).clamp(0.0, 1.0);
    let color = match p.mood {
        PartnerMood::Sulking | PartnerMood::Gone => AMBER,
        _ => GOOD.mix(&BAD, (1.5 - health * 2.2).clamp(0.0, 1.0)),
    };
    let dim = Color::srgba(1.0, 1.0, 1.0, 0.16);
    let turn = health * std::f32::consts::TAU;
    let want = BorderGradient::from(ConicGradient::new(UiPosition::CENTER, vec![AngularColorStop::new(color, 0.0), AngularColorStop::new(color, turn), AngularColorStop::new(dim, turn), AngularColorStop::new(dim, std::f32::consts::TAU)]));
    for mut g in &mut ring {
        if *g != want {
            *g = want.clone();
        }
    }
    for (mut node, children) in &mut caps {
        let on = p.mood != PartnerMood::Gone && p.mood != PartnerMood::Sulking && controls.device != Device::Touch;
        let show = if on { Display::Flex } else { Display::None };
        if node.display != show {
            node.display = show;
        }
        for c in children.iter().filter_map(|c| boxes.get(c).ok()).flatten() {
            if let Ok(mut t) = letters.get_mut(*c) {
                say(&mut t, key(controls.device, "X", "<", ""));
            }
        }
    }
}

/// What can be done here, how far a mark has come, and what the story wants.
pub fn middle(
    mut commands: Commands,
    time: Res<Time>,
    fonts: Res<Fonts>,
    client: Res<Client>,
    controls: Res<Controls>,
    subtitles: Res<Subtitles>,
    cards: Res<cards::Cards>,
    mut prompt: Query<&mut Fader, (With<Prompt>, Without<Task>, Without<MarkBar>)>,
    mut words: Query<&mut Text, (With<PromptWords>, Without<CapWords>)>,
    caps: Query<&Children, With<Cap>>,
    mut letters: Query<&mut Text, With<CapWords>>,
    mut mark: Query<&mut Fader, (With<MarkBar>, Without<Task>)>,
    mut fill: Query<&mut Node, With<MarkFill>>,
    mut task: Query<&mut Fader, With<Task>>,
    line: Query<Entity, With<TaskWords>>,
    mut last: Local<(String, f32, f32)>,
) {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    let down = me.mode == catsim::movement::Mode::Down;
    let new = if down { "Down, not out. Give it a moment." } else { &frame.me.prompt };
    for mut f in &mut prompt {
        f.on = !new.is_empty() && (!client.scene || new == "Next");
    }
    if !new.is_empty() {
        for mut t in &mut words {
            say(&mut t, new);
        }
        for c in caps.iter().flatten() {
            if let Ok(mut t) = letters.get_mut(*c) {
                say(&mut t, if down { "Zz" } else { key(controls.device, "E", "Y", "Use") });
            }
        }
    }
    for mut f in &mut mark {
        f.on = frame.me.mark > 0.01;
    }
    for mut n in &mut fill {
        let want = Val::Percent((frame.me.mark.clamp(0.0, 1.0) * 100.0) as f32);
        if n.width != want {
            n.width = want;
        }
    }
    let job = job(frame);
    if last.0 != job {
        last.0 = job;
        last.1 = 0.0;
        for e in &line {
            commands.entity(e).despawn_related::<Children>();
            commands.entity(e).with_children(|p| {
                for (piece, loud) in marked(&last.0) {
                    let color = if loud { color_of(piece, frame) } else { INK };
                    p.spawn(fonts.span(piece, BODY + 1.0, color));
                }
            });
        }
    }
    let dt = time.delta_secs();
    let talking = !subtitles.lines.is_empty();
    // Read once, it goes. Standing about brings it back.
    last.1 += if talking || cards.is_up() { 0.0 } else { dt };
    last.2 = if me.vx.hypot(me.vz) < 0.2 { last.2 + dt } else { 0.0 };
    for mut f in &mut task {
        f.on = !last.0.is_empty() && !cards.is_up() && !client.scene && (last.1 < 11.0 || (last.2 > 4.0 && !talking));
    }
}

/// The one thing to do now, with its key words marked.
pub fn job(frame: &Frame) -> String {
    if let Some(s) = &frame.me.story {
        return s.task.clone();
    }
    match (MISSIONS.get(frame.me.mission), frame.me.progress) {
        (Some(m), Some((done, all))) if all > 1 => format!("{}  {done}/{all}", m.text),
        (Some(m), _) => m.text.to_owned(),
        (None, _) => "Nothing left to conquer. *Take a nap* in the sun.".into(),
    }
}
/// Red for those to fight, green for friends, the accent for the rest.
fn color_of(word: &str, frame: &Frame) -> Color {
    let who = frame.cats.iter().find(|c| c.name == word);
    match who {
        Some(c) if is_foe(c, frame) => BAD,
        Some(c) if c.id != frame.me.cat && !is_foe(c, frame) => GOOD,
        _ => AMBER,
    }
}

/// Puts every part where it covers no other, from a phone held upright to a wide screen, for any size of letters.
pub fn arrange(
    windows: Query<&Window>,
    args: Res<harness::Args>,
    scale: Res<UiScale>,
    controls: Res<Controls>,
    client: Res<Client>,
    mut parts: Query<(&Part, &mut Node, Option<&mut UiTransform>), Without<Fader>>,
    mut faders: Query<(&Part, &mut Node), With<Fader>>,
    time: Res<Time>,
    settings: Res<Settings>,
    mut away: Local<f32>,
) {
    // The map leaves the picture while somebody has something to say.
    let goal = if client.scene { 1.0 } else { 0.0 };
    *away = if settings.calm { goal } else { *away + (goal - *away) * ease(7.0, time.delta_secs().min(0.1)) };
    // What bothers a cat stands in a pile on the map, and news on top of that.
    let pile = match (&client.frame, client.me()) {
        (Some(frame), Some(me)) => TROUBLES.iter().filter(|t| bother(t.0, me, frame).is_some()).count() as f32 * 32.0,
        _ => 0.0,
    };
    let wide = screen(&windows, &args) / scale.0;
    let narrow = wide.x < 520.0;
    let touch = controls.device == Device::Touch;
    let paired = client.partner().is_some();
    // Big letters must not turn the map or the buttons into a wall.
    let small = (wide.y * 0.34 / minimap::SIDE).min(wide.x * 0.5 / minimap::SIDE).min(1.0);
    let keys = (wide.y * 0.6 / 210.0).min(wide.x * 0.56 / 215.0).min(1.0);
    let map = minimap::SIDE * small;
    let v = |x: f32| if x.is_nan() { Val::Auto } else { px(x) };
    let set = |part: &Part, node: &mut Mut<Node>, shape: Option<Mut<UiTransform>>| {
        // Left, right, top, bottom.
        let (l, r, t, b) = match part {
            Part::Map if touch => (EDGE - 8.0, OPEN, EDGE - 10.0, OPEN),
            Part::Map => (EDGE, OPEN, OPEN, EDGE - 8.0),
            Part::Status if touch => (EDGE + map, OPEN, EDGE, OPEN),
            Part::Status => (EDGE, OPEN, OPEN, EDGE + map + STEP),
            Part::News if touch => (EDGE, OPEN, EDGE + map + STEP, OPEN),
            Part::News => (EDGE, OPEN, OPEN, EDGE + map + STEP + pile),
            Part::Corner if touch && narrow => (OPEN, EDGE - 6.0, EDGE + if paired { 116.0 } else { 40.0 }, OPEN),
            Part::Corner => (OPEN, if touch { EDGE + 52.0 } else { EDGE }, EDGE - 4.0, OPEN),
            Part::Friend if touch => (OPEN, EDGE - 6.0, EDGE + 44.0, OPEN),
            Part::Friend => (OPEN, EDGE, OPEN, EDGE),
            Part::Place if touch && narrow => (OPEN, EDGE, EDGE + map + STEP, OPEN),
            Part::Place if touch => (OPEN, EDGE, EDGE + if paired { 118.0 } else { 48.0 }, OPEN),
            Part::Place => (OPEN, EDGE, OPEN, EDGE + 96.0),
            Part::Pause => (OPEN, EDGE - 10.0, EDGE - 10.0, OPEN),
            Part::Middle if narrow && touch => (10.0, 10.0, OPEN, 226.0 * keys + EDGE),
            Part::Middle if touch => (wide.x * 0.10, 226.0 * keys + EDGE, OPEN, EDGE - 6.0),
            Part::Middle if narrow => (12.0, 12.0, OPEN, EDGE + map.max(FACE) + STEP),
            // Clear of what is in both corners, and in the middle of the picture.
            Part::Middle => {
                let side = (wide.x * 0.2).max(map + EDGE + STEP);
                (side, side, OPEN, EDGE - 6.0)
            }
            Part::Keys => (0.0, OPEN, 0.0, OPEN),
        };
        let want = (v(l), v(r), v(t), v(b));
        if (node.left, node.right, node.top, node.bottom) != want {
            (node.left, node.right, node.top, node.bottom) = want;
        }
        // Shrunk towards the corner they stand in.
        let shape_of = match part {
            Part::Map => {
                let off = minimap::SIDE * 0.5 * (small - 1.0);
                let gone = *away * (map + 60.0);
                Some((Vec2::new(off, if touch { off - gone } else { gone - off }), small))
            }
            Part::Keys => Some((wide * 0.5 * (1.0 - keys), keys)),
            _ => None,
        };
        if let (Some((off, k)), Some(mut shape)) = (shape_of, shape) {
            shape.set_if_neq(UiTransform { translation: Val2::px(off.x, off.y), scale: Vec2::splat(k), ..default() });
        }
    };
    for (part, mut node, shape) in &mut parts {
        set(part, &mut node, shape);
    }
    for (part, mut node) in &mut faders {
        set(part, &mut node, None);
    }
}

/// Small news, on the left above the map. Newest last.
pub fn news(mut commands: Commands, time: Res<Time>, fonts: Res<Fonts>, client: Res<Client>, list: Query<Entity, With<NewsList>>, mut old: Query<(Entity, &mut News, &mut Fader)>) {
    let mut count = 0;
    let mut all: Vec<_> = old.iter_mut().collect();
    all.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    for (entity, news, fader) in &mut all {
        news.0 += time.delta_secs();
        count += 1;
        fader.on = news.0 < 6.0 && count <= 3;
        if !fader.on && fader.now <= 0.0 {
            commands.entity(*entity).despawn();
        }
    }
    let Ok(list) = list.single() else { return };
    if !client.stage.in_game() {
        return;
    }
    for event in &client.news {
        let GameEvent::Toast { text, tone, .. } = event else { continue };
        let color = match tone {
            Tone::Info => INK,
            Tone::Good => GOOD,
            Tone::Bad => BAD,
        };
        let line = commands
            .spawn((News(0.0), Fader::enter(Vec2::new(-30.0, 0.0)), scrim(TO_RIGHT, 0.88), Node { padding: UiRect::new(px(10.0), px(26.0), px(5.0), px(6.0)), column_gap: px(9.0), border: UiRect::left(px(3.0)), ..default() }, BorderColor::all(color)))
            .with_child(fonts.text(text.clone(), SMALL, INK))
            .id();
        commands.entity(list).add_child(line);
    }
}

pub fn talk(mut commands: Commands, fonts: Res<Fonts>, subtitles: Res<Subtitles>, list: Query<Entity, With<TalkList>>, lines: Query<(Entity, &Line)>) {
    let Ok(list) = list.single() else { return };
    for (entity, line) in &lines {
        if !subtitles.lines.iter().any(|l| l.id == line.0) {
            commands.entity(entity).despawn();
        }
    }
    for l in &subtitles.lines {
        if lines.iter().any(|(_, line)| line.0 == l.id) {
            continue;
        }
        let entity = commands
            .spawn((Line(l.id), Node { padding: pad(34.0, 3.0), max_width: Val::Percent(100.0), ..default() }, band(0.78)))
            .with_children(|p| {
                p.spawn((fonts.loud("", BODY, l.color), TextLayout::justify(Justify::Center))).with_children(|p| {
                    p.spawn(fonts.span(format!("{}: ", l.who), BODY, l.color));
                    p.spawn(fonts.span(l.words.clone(), BODY, INK));
                });
            })
            .id();
        commands.entity(list).add_child(entity);
    }
}

/// Where the player should go: on the thing itself, or at the edge of the screen towards it.
pub fn goal(
    client: Res<Client>,
    guide: Res<Guide>,
    scale: Res<UiScale>,
    windows: Query<&Window>,
    args: Res<harness::Args>,
    controls: Res<Controls>,
    eye: Query<(&Camera, &Transform), With<Eye>>,
    mut marker: Query<(&mut Node, &mut Visibility), With<Marker>>,
    mut words: Query<&mut Text, With<MarkerWords>>,
    settings: Res<Settings>,
    mut pieces: Query<(&mut UiTransform, Has<MarkerPlate>, &mut Visibility), (Or<(With<MarkerPlate>, With<MarkerArrow>)>, Without<Marker>)>,
) {
    let (Some(me), Ok((camera, place)), Ok((mut node, mut seen))) = (client.me(), eye.single(), marker.single_mut()) else { return };
    let far = guide.goal.map_or(0.0, |g| g.distance(crate::actors::place_of(me)));
    let Some(goal) = guide.goal.filter(|_| client.stage == Stage::Play && !client.scene && far > 1.6 && controls.wheel.is_none()) else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    seen.set_if_neq(Visibility::Inherited);
    let screen = screen(&windows, &args) / scale.0;
    let up = goal + Vec3::Y * (0.55 + far * 0.02);
    let ahead = (up - place.translation).dot(*place.forward()) > 0.1;
    let shown = camera.world_to_viewport(&GlobalTransform::from(*place), up).ok().filter(|_| ahead).map(|p| p / scale.0);
    let edge = Vec2::new(60.0, 74.0);
    let inside = |p: &Vec2| p.x > edge.x && p.x < screen.x - edge.x && p.y > edge.y && p.y < screen.y - edge.y;
    let here = shown.filter(inside);
    let mut at = here.unwrap_or_else(|| {
        // Off the picture: at the side to turn to, clear of the map in the corner.
        let to = (up - place.translation).normalize_or_zero();
        let right = to.dot(*place.right());
        let x = if ahead { screen.x * (0.5 + right * 0.9) } else { screen.x * (0.5 + right.signum()) };
        Vec2::new(x.clamp(edge.x, screen.x - edge.x), shown.map_or(screen.y * 0.4, |p| p.y).clamp(edge.y, screen.y * 0.55))
    });
    // Below the map where that is at the top.
    if controls.device == Device::Touch && at.x < minimap::SIDE + 40.0 {
        at.y = at.y.max(minimap::SIDE + 62.0);
    }
    let want = (px((at.x - 30.0).round()), px((at.y - 23.0).round()));
    if (node.left, node.top) != want {
        (node.left, node.top) = want;
    }
    // Out of the picture it asks for attention, with an arrow on the side to turn to.
    let side = if at.x < screen.x * 0.5 { -1.0 } else { 1.0 };
    let beat = if here.is_some() || settings.calm { 0.0 } else { (client.clock * 4.0).sin().max(0.0) };
    for (mut shape, plate, mut seen) in &mut pieces {
        if plate {
            shape.set_if_neq(UiTransform::from_scale(Vec2::splat(if here.is_some() { 0.82 } else { 1.0 + 0.12 * beat })));
        } else {
            seen.set_if_neq(if here.is_some() { Visibility::Hidden } else { Visibility::Inherited });
            let turn = if side > 0.0 { std::f32::consts::PI } else { 0.0 };
            shape.set_if_neq(UiTransform { translation: Val2::px(side * (34.0 + 5.0 * beat), 0.0), rotation: Rot2::radians(turn), ..default() });
        }
    }
    for mut t in &mut words {
        say(&mut t, &format!("{far:.0} m"));
    }
}

pub fn show(client: Res<Client>, mut hud: Query<&mut Visibility, With<HudRoot>>) {
    for mut v in &mut hud {
        v.set_if_neq(if client.stage == Stage::Play { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Edge of the screen while hurt, and the cold light of slow time.
#[derive(Component)]
pub struct Veil;
pub fn veil(mut commands: Commands, client: Res<Client>, mut veil: Query<&mut BackgroundGradient, With<Veil>>) {
    let Ok(mut gradient) = veil.single_mut() else {
        commands.spawn((Veil, full(), BackgroundGradient::default(), GlobalZIndex(-1)));
        return;
    };
    let me = client.me().filter(|_| client.stage == Stage::Play);
    let hurt = me.map_or(0.0, |m| (1.0 - m.health as f32 / 45.0).clamp(0.0, 1.0));
    let slow = client.frame.as_ref().is_some_and(|f| f.pace < 0.9) && me.is_some();
    let color = if slow { Color::srgba(0.35, 0.3, 0.75, 0.42) } else { Color::srgba(0.6, 0.05, 0.03, hurt * 0.5) };
    let want = if slow || hurt > 0.01 {
        vec![RadialGradient::new(UiPosition::CENTER, RadialGradientShape::FarthestCorner, vec![ColorStop::percent(color.with_alpha(0.0), 55.0), ColorStop::percent(color, 100.0)]).into()]
    } else {
        Vec::new()
    };
    if gradient.0 != want {
        gradient.0 = want;
    }
}
