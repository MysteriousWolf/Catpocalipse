//! What lies over the picture while playing: how the cat is doing, what it could do here, what the
//! others say, and the map.

use crate::actors::{head_of, is_foe};
use crate::camera::Eye;
use crate::client::{Client, Stage, Streets};
use crate::input::{Controls, Device, STICK};
use crate::settings::Settings;
use crate::subtitles::Subtitles;
use crate::ui::*;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use catsim::ability::AbilityKind;
use catsim::cat::Role;
use catsim::missions::MISSIONS;
use catsim::town::{ItemType, Town};
use catsim::view::{Frame, PartnerView};
use catsim::world::{GameEvent, Order, PartnerMood, Tone};

pub fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Text that follows the game.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Words {
    Prompt,
    MissionTitle,
    MissionText,
    Clan,
    Condition,
    Ability,
    Partner,
    MapTitle,
    MapLegend,
    MapNow,
}
/// A bar with its name. Hidden while there is nothing to say.
#[derive(Component)]
pub struct Gauge(Bar);
/// What moves when the screen is narrow or thumbs are on it.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Vitals,
    Job,
    Talk,
    Pause,
    Map,
    Chart,
    Sheet,
    /// The round buttons as one.
    Keys,
}
/// The long text of a mission. Read once, then out of the way.
#[derive(Component)]
pub struct Brief;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    Health,
    Breath,
    Belly,
    Ability,
    Mark,
}
/// Points at where the story, or a sulking friend, wants the player.
#[derive(Component)]
pub struct Marker;
#[derive(Component)]
pub struct MarkerText;
/// The same on the map.
#[derive(Component)]
pub struct MapMarker;
/// The name of a mission, big, for a moment.
#[derive(Component)]
pub struct Banner(f32);
/// Only there when there is a duo.
#[derive(Component)]
pub struct ForTwo;
#[derive(Component)]
pub struct HudRoot;
#[derive(Component)]
pub struct MapRoot;
#[derive(Component)]
pub struct Thumbs;
#[derive(Component)]
pub struct ToastList;
#[derive(Component)]
pub struct Toast(f32);
#[derive(Component)]
pub struct TalkList;
#[derive(Component)]
pub struct PromptBox;
#[derive(Component)]
pub struct MarkBox;
#[derive(Component)]
pub struct StickBase;
#[derive(Component)]
pub struct StickKnob;
/// A floating name with a health bar; the number is its place in the list.
#[derive(Component)]
pub struct Tag(usize);
#[derive(Component)]
pub struct TagFill(usize);
#[derive(Component)]
pub struct Block(usize);
#[derive(Component)]
pub struct Dot(usize);

const TAGS: usize = 4;
const DOTS: usize = 24;
/// Room the two corner panels take.
const LEFT: f32 = 208.0;
const RIGHT: f32 = 240.0;
const MAP: f32 = 290.0;

fn absolute(left: Option<f32>, right: Option<f32>, top: Option<f32>, bottom: Option<f32>) -> Node {
    let v = |x: Option<f32>| x.map_or(Val::Auto, px);
    Node { position_type: PositionType::Absolute, left: v(left), right: v(right), top: v(top), bottom: v(bottom), ..default() }
}
fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}
fn card() -> (BackgroundColor, BorderRadius) {
    (BackgroundColor(SHADE), BorderRadius::all(px(7.0)))
}

fn bar(p: &mut ChildSpawnerCommands, fonts: &Fonts, name: &str, kind: Bar, color: Color) {
    p.spawn((Gauge(kind), Node { align_items: AlignItems::Center, column_gap: px(7.0), ..default() })).with_children(|p| {
        p.spawn(Node { width: px(42.0), ..default() }).with_child(fonts.text(name, 15.0, INK));
        p.spawn((
            Node { width: px(112.0), height: px(8.0), border_radius: BorderRadius::all(px(4.0)), overflow: Overflow::clip(), ..default() },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
        ))
        .with_child((kind, Node { width: Val::Percent(50.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(color)));
    });
}

pub fn build(mut commands: Commands, fonts: Res<Fonts>, streets: Res<Streets>, mut images: ResMut<Assets<Image>>) {
    let f = &*fonts;
    let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
    commands.spawn((HudRoot, full(), Visibility::Hidden)).with_children(|p| {
        // The cat, top left, where no thumb goes.
        let (back, corners) = card();
        p.spawn((Part::Vitals, Node { padding: pad(10.0, 8.0), border_radius: corners, ..with(absolute(Some(10.0), None, Some(10.0), None), column(3.0)) }, back)).with_children(|p| {
            p.spawn((Words::Clan, f.loud("", 17.0, AMBER)));
            bar(p, f, "Health", Bar::Health, GOOD);
            bar(p, f, "Breath", Bar::Breath, Color::srgb(0.55, 0.8, 0.95));
            bar(p, f, "Belly", Bar::Belly, Color::srgb(0.95, 0.7, 0.4));
            p.spawn(Node { align_items: AlignItems::Center, column_gap: px(7.0), ..default() }).with_children(|p| {
                p.spawn(Node { width: px(161.0), height: px(20.0), border_radius: BorderRadius::all(px(4.0)), overflow: Overflow::clip(), margin: UiRect::top(px(2.0)), ..default() })
                    .insert(BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)))
                    .with_children(|p| {
                        p.spawn((Bar::Ability, Node { position_type: PositionType::Absolute, height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::srgba(0.75, 0.5, 1.0, 0.55))));
                        p.spawn(Node { padding: pad(6.0, 0.0), ..default() }).with_child((Words::Ability, f.loud("", 15.0, INK)));
                    });
            });
            p.spawn(Node { max_width: px(165.0), ..default() }).with_child((Words::Condition, f.text("", 15.0, BAD)));
            p.spawn((ForTwo, Node { max_width: px(165.0), display: Display::None, ..default() })).with_child((Words::Partner, f.text("", 15.0, GOOD)));
        });
        // The job, top right.
        let (back, corners) = card();
        p.spawn((Part::Job, Node { padding: pad(10.0, 8.0), border_radius: corners, max_width: px(225.0), ..with(absolute(None, Some(10.0), Some(10.0), None), column(2.0)) }, back)).with_children(|p| {
            p.spawn((Words::MissionTitle, f.loud("", 18.0, AMBER)));
            p.spawn((Brief, Node::default())).with_child((Words::MissionText, f.text("", 15.5, INK)));
        });
        // News, top middle.
        p.spawn((Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..with(absolute(Some(0.0), None, Some(12.0), None), column(5.0)) }, ToastList));
        // Words, bottom middle.
        p.spawn((Part::Talk, Node { width: Val::Percent(100.0), align_items: AlignItems::Center, padding: UiRect::horizontal(Val::Percent(20.0)), ..with(absolute(Some(0.0), None, None, Some(14.0)), column(6.0)) })).with_children(|p| {
            p.spawn((MarkBox, Node { width: px(150.0), height: px(9.0), border_radius: BorderRadius::all(px(4.0)), overflow: Overflow::clip(), display: Display::None, ..default() }, BackgroundColor(SHADE)))
                .with_child((Bar::Mark, Node { height: Val::Percent(100.0), ..default() }, BackgroundColor(AMBER)));
            let (back, corners) = card();
            p.spawn((PromptBox, Node { padding: pad(12.0, 5.0), border_radius: corners, ..default() }, back)).with_child((Words::Prompt, f.loud("", 19.0, INK)));
            p.spawn((TalkList, Node { align_items: AlignItems::Center, ..column(3.0) }));
        });
        p.spawn((Marker, Node { position_type: PositionType::Absolute, align_items: AlignItems::Center, width: px(60.0), ..column(3.0) }, Visibility::Hidden)).with_children(|p| {
            p.spawn((Node { width: px(11.0), height: px(11.0), border: UiRect::all(px(1.5)), ..default() }, UiTransform::from_rotation(Rot2::degrees(45.0)), BackgroundColor(AMBER), BorderColor::all(Color::BLACK)));
            p.spawn((MarkerText, f.loud("", 14.0, AMBER), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        });
        for i in 0..TAGS {
            p.spawn((Tag(i), Node { position_type: PositionType::Absolute, align_items: AlignItems::Center, width: px(120.0), ..column(2.0) }, Visibility::Hidden)).with_children(|p| {
                p.spawn((f.loud("", 15.0, INK), TextLayout::new(Justify::Center, LineBreak::NoWrap), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
                p.spawn((Node { width: px(54.0), height: px(5.0), border_radius: BorderRadius::all(px(2.0)), overflow: Overflow::clip(), ..default() }, BackgroundColor(SHADE)))
                    .with_child((TagFill(i), Node { height: Val::Percent(100.0), ..default() }, BackgroundColor(BAD)));
            });
        }
        thumbs(p, f);
    });

    // The map.
    let picture = images.add(picture(&streets.0));
    commands.spawn((MapRoot, Part::Sheet, Scrolls, Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: px(14.0), ..full() }, BackgroundColor(Color::srgba(0.03, 0.03, 0.045, 0.86)), GlobalZIndex(5), Visibility::Hidden)).with_children(|p| {
        let (gx, gz) = (reach(&streets.0), reach(&streets.0));
        p.spawn((Part::Chart, Node { width: px(MAP), height: px(MAP), flex_shrink: 0.0, border_radius: BorderRadius::all(px(8.0)), overflow: Overflow::clip(), ..default() }, ImageNode::new(picture))).with_children(|p| {
            for (i, b) in streets.0.blocks.iter().enumerate() {
                let side = catsim::town::BLOCK as f32 / (2.0 * gx) * 100.0;
                let at = Vec2::new(b.x as f32 / gx, b.z as f32 / gz) * 50.0 + 50.0;
                p.spawn((Block(i), Node { left: Val::Percent(at.x - side * 0.5), top: Val::Percent(at.y - side * 0.5), width: Val::Percent(side), height: Val::Percent(side), border: UiRect::all(px(2.0)), border_radius: BorderRadius::all(px(4.0)), position_type: PositionType::Absolute, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
                    .with_child((f.loud(b.name.clone(), 11.5, INK), TextLayout::justify(Justify::Center), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
            }
            for i in 0..DOTS {
                p.spawn((Dot(i), Node { position_type: PositionType::Absolute, width: px(8.0), height: px(8.0), border: UiRect::all(px(1.0)), border_radius: BorderRadius::all(px(5.0)), ..default() }, BackgroundColor(INK), BorderColor::all(Color::BLACK), Visibility::Hidden));
            }
            p.spawn((MapMarker, Node { position_type: PositionType::Absolute, width: px(11.0), height: px(11.0), border: UiRect::all(px(1.5)), ..default() }, UiTransform::from_rotation(Rot2::degrees(45.0)), BackgroundColor(AMBER), BorderColor::all(Color::BLACK), Visibility::Hidden));
        });
        p.spawn(Node { width: px(250.0), ..column(7.0) }).with_children(|p| {
            p.spawn((Words::MapTitle, f.loud("", 24.0, AMBER)));
            p.spawn((Words::MapNow, f.text("", 16.0, INK)));
            p.spawn((Words::MapLegend, f.text("", 16.0, INK)));
            p.spawn(Node { column_gap: px(6.0), row_gap: px(6.0), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|p| {
                button(p, f, "Follow me", Act::Order(Order::Follow));
                button(p, f, "Stay", Act::Order(Order::Hold));
                button(p, f, "Get them", Act::Order(Order::Attack));
                button(p, f, "Close", Act::Back);
            });
        });
    });
}

fn with(place: Node, inside: Node) -> Node {
    Node { flex_direction: inside.flex_direction, row_gap: inside.row_gap, ..place }
}

fn thumbs(p: &mut ChildSpawnerCommands, f: &Fonts) {
    p.spawn((Thumbs, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, Visibility::Hidden)).with_children(|p| {
        let round = |size: f32| Node { width: px(size), height: px(size), border_radius: BorderRadius::all(px(size * 0.5)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, position_type: PositionType::Absolute, ..default() };
        p.spawn((StickBase, round(STICK * 2.0), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1)), Visibility::Hidden))
            .with_child((StickKnob, round(44.0), BackgroundColor(Color::srgba(1.0, 0.95, 0.85, 0.5))));
        let keys = [
            (Thumb::Leap, "Leap", 72.0, 14.0, 14.0),
            (Thumb::Swipe, "Swipe", 60.0, 94.0, 18.0),
            (Thumb::Use, "Use", 56.0, 74.0, 86.0),
            (Thumb::Stalk, "Stalk", 54.0, 10.0, 96.0),
            (Thumb::Blink, "Blink", 48.0, 160.0, 14.0),
            (Thumb::Ability, "Trick", 48.0, 138.0, 72.0),
            (Thumb::Hiss, "Hiss", 44.0, 12.0, 158.0),
            (Thumb::Meow, "Meow", 44.0, 64.0, 150.0),
            (Thumb::Wash, "Wash", 44.0, 114.0, 128.0),
            (Thumb::Swap, "Swap", 44.0, 166.0, 122.0),
        ];
        p.spawn((Part::Keys, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() })).with_children(|p| {
            for (thumb, name, size, right, bottom) in keys {
                let mut key = p.spawn((Press(Act::Hold(thumb)), Node { right: px(right), bottom: px(bottom), ..round(size) }, BackgroundColor(SHADE)));
                key.with_child(f.loud(name, 15.0, INK));
                if thumb == Thumb::Swap {
                    key.insert(ForTwo);
                }
            }
        });
        for (act, name, part) in [(Act::Pause, "Pause", Part::Pause), (Act::Map, "Map", Part::Map)] {
            p.spawn((Press(act), part, Node { top: px(10.0), padding: pad(9.0, 6.0), min_width: px(52.0), justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(6.0)), position_type: PositionType::Absolute, ..default() }, BackgroundColor(SHADE))).with_child(f.loud(name, 15.0, INK));
        }
    });
}

/// Half the side of the square the map shows, metres.
fn reach(town: &Town) -> f32 {
    town.grid.limit_x().max(town.grid.limit_z()) as f32 + 4.0
}

/// The town from above: north up.
fn picture(town: &Town) -> Image {
    const N: usize = 440;
    let r = f64::from(reach(town));
    let mut px = vec![[34u8, 38, 34]; N * N];
    let world = |i: usize| ((i as f64 + 0.5) / N as f64 * 2.0 - 1.0) * r;
    let edge = (town.grid.edge_x(), town.grid.edge_z());
    for j in 0..N {
        for i in 0..N {
            let (x, z) = (world(i), world(j));
            if x.abs() > edge.0 + 4.0 || z.abs() > edge.1 + 4.0 {
                continue;
            }
            px[j * N + i] = if town.grid.road_distance(x, z) < 3.2 { [74, 74, 80] } else { [70, 88, 56] };
        }
    }
    for item in &town.items {
        use ItemType::*;
        let color = match item.kind {
            House | Extension => [150, 108, 84],
            Shop | Flats | Stall => [148, 128, 104],
            Shed | Greenhouse | Container | Porch | Gazebo => [118, 96, 78],
            Tree => [40, 72, 38],
            Bush | Hedge => [48, 80, 44],
            Pond => [58, 104, 124],
            Fence | Picket | Wall => [96, 84, 66],
            _ => continue,
        };
        let (hw, hd) = if item.kind == Tree { (1.7, 1.7) } else { (item.w.max(0.6) * 0.5, item.d.max(0.6) * 0.5) };
        let (s, c) = item.yaw.sin_cos();
        let out = hw.hypot(hd);
        let cell = |v: f64| (((v / r + 1.0) * 0.5 * N as f64) as isize).clamp(0, N as isize - 1) as usize;
        for j in cell(item.z - out)..=cell(item.z + out) {
            for i in cell(item.x - out)..=cell(item.x + out) {
                let (dx, dz) = (world(i) - item.x, world(j) - item.z);
                let (lx, lz) = (dx * c - dz * s, dx * s + dz * c);
                if lx.abs() <= hw && lz.abs() <= hd {
                    px[j * N + i] = color;
                }
            }
        }
    }
    let data = px.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn key(device: Device, keys: &'static str, pad: &'static str, thumb: &'static str) -> &'static str {
    match device {
        Device::Keys => keys,
        Device::Pad => pad,
        Device::Touch => thumb,
    }
}

fn condition(client: &Client, frame: &Frame) -> String {
    let Some(me) = client.me() else { return String::new() };
    let mut all = Vec::new();
    if me.hunger > 0.85 {
        all.push("Starving. Tell everyone.".to_owned());
    }
    match me.care.all_ticks() {
        0 => {}
        1 => all.push("One tick. Wash!".into()),
        n if me.care.neck_ticks > 0 => all.push(format!("{n} ticks. Ask a friend.")),
        n => all.push(format!("{n} ticks. Wash!")),
    }
    if me.wet > 0.4 {
        all.push(if frame.me.traits.hates_rain > 0.5 { "Soaked. Furious.".into() } else { "Soaked. Fine.".into() });
    }
    if me.wounds.iter().any(|w| *w > 0.35) {
        all.push("Limping.".into());
    }
    if me.feelings.fear > 0.5 {
        all.push("Scared. Officially just careful.".into());
    }
    all.join("\n")
}

/// How the other half of the duo is doing, in one line.
fn partner(p: &PartnerView, device: Device) -> String {
    let swap = key(device, "[X]", "(D-pad left)", "");
    let state = match p.mood {
        _ if p.health <= 0.0 => return format!("{} is down!", p.name),
        PartnerMood::Fond => "likes you. Do not mention it.",
        PartnerMood::Fine => "is with you.",
        PartnerMood::Sulking => return format!("{} is sulking. Blink slowly. Bring food.", p.name),
        PartnerMood::Gone => return format!("{} walked out. Go and make up.", p.name),
    };
    format!("{} {state} {swap}", p.name)
}

fn legend(frame: &Frame) -> String {
    let of = |id: u32| frame.turf.iter().filter(|t| t.owner == Some(id)).count();
    let mut out = String::new();
    let mut clans: Vec<_> = frame.clans.iter().filter(|c| c.id == frame.me.clan || of(c.id) > 0).collect();
    clans.sort_by_key(|c| (c.id != frame.me.clan, std::cmp::Reverse(of(c.id))));
    for c in clans.iter().take(6) {
        let you = if c.id == frame.me.clan { " (you)" } else { "" };
        let n = of(c.id);
        out += &format!("{}{you}: {n} block{}\n", c.name, if n == 1 { "" } else { "s" });
    }
    let mates = frame.cats.iter().filter(|c| c.clan == Some(frame.me.clan)).count();
    out += &format!("Cats with you: {mates}. Food for {}.\n", frame.me.cap);
    let order = match frame.me.order {
        Order::Follow => "following you",
        Order::Hold => "staying put",
        Order::Attack => "picking a fight",
    };
    out += &format!("The clan is {order}.");
    if !frame.me.fallen.is_empty() {
        out += &format!("\nGone, not forgotten: {}.", frame.me.fallen.join(", "));
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn write(
    client: Res<Client>,
    controls: Res<Controls>,
    streets: Res<Streets>,
    mut words: Query<(&Words, &mut Text)>,
    mut bars: Query<(&Bar, &mut Node, &mut BackgroundColor), (Without<PromptBox>, Without<MarkBox>)>,
    mut prompt_box: Query<&mut Node, (With<PromptBox>, Without<Bar>, Without<MarkBox>)>,
    mut mark_box: Query<&mut Node, (With<MarkBox>, Without<Bar>, Without<PromptBox>)>,
) {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    let mission = MISSIONS.get(frame.me.mission);
    let story = frame.me.story.as_ref();
    let device = controls.device;
    let prompt = if me.mode == catsim::movement::Mode::Down {
        "Down, not out. Give it a moment.".to_owned()
    } else if frame.me.prompt.is_empty() {
        String::new()
    } else {
        format!("{}  {}", key(device, "[E]", "(Y)", "Use:"), frame.me.prompt)
    };
    let place = streets.0.block_at(me.x, me.z);
    for (which, mut text) in &mut words {
        let new = match which {
            Words::Prompt => prompt.clone(),
            Words::MissionTitle if story.is_some() => story.map_or(String::new(), |s| s.title.clone()),
            Words::MissionText if story.is_some() => story.map_or(String::new(), |s| s.task.clone()),
            Words::Partner => client.partner().map_or(String::new(), |p| partner(p, device)),
            Words::MissionTitle => match (mission, frame.me.progress) {
                (Some(m), Some((done, all))) if all > 1 => format!("{}  {done}/{all}", m.title),
                (Some(m), _) => m.title.to_owned(),
                (None, _) => "Yours. All of it.".into(),
            },
            Words::MissionText => mission.map_or("Nothing left to conquer. Take a nap in the sun.", |m| m.text).to_owned(),
            Words::Clan => {
                let clan = frame.clans.iter().find(|c| c.id == frame.me.clan);
                format!("{}  ·  respect {}", clan.map_or("", |c| c.name.as_str()), frame.me.respect)
            }
            Words::Condition => condition(&client, frame),
            Words::Ability => frame.me.ability.map_or(String::new(), |a| {
                let name = match a.kind {
                    AbilityKind::SlowTime => "Slow time",
                    AbilityKind::Unshakable => "Unshakable",
                };
                let state = if a.active {
                    "now!"
                } else if a.is_ready() {
                    key(device, "[R]", "(RB)", "ready")
                } else {
                    "resting"
                };
                format!("{name}  {state}")
            }),
            Words::MapTitle => place.map_or("The street".into(), |b| b.name.clone()),
            Words::MapNow => {
                let district = streets.0.district_at(me.x, me.z).map_or("", |d| d.name.as_str());
                let (h, m) = (frame.time as u32, (frame.time.fract() * 60.0) as u32);
                let sky = if frame.rain > 0.5 {
                    "pouring"
                } else if frame.rain > 0.1 {
                    "wet"
                } else {
                    "dry"
                };
                let job = story.map_or(mission.map_or("", |m| m.text), |s| &s.task);
                format!("{district}. {h:02}:{m:02} and {sky}.\n{job}")
            }
            Words::MapLegend => legend(frame),
        };
        if text.0 != new {
            text.0 = new;
        }
    }
    let show = |on: bool| if on { Display::Flex } else { Display::None };
    for mut n in &mut prompt_box {
        n.display = show(!prompt.is_empty());
    }
    for mut n in &mut mark_box {
        n.display = show(frame.me.mark > 0.01);
    }
    for (bar, mut node, mut color) in &mut bars {
        let v = match bar {
            Bar::Health => {
                color.0 = GOOD.mix(&BAD, (1.4 - me.health as f32 / 100.0 * 2.0).clamp(0.0, 1.0));
                me.health / 100.0
            }
            Bar::Breath => me.stamina,
            Bar::Belly => 1.0 - me.hunger,
            Bar::Ability => frame.me.ability.map_or(0.0, |a| a.charge),
            Bar::Mark => frame.me.mark,
        };
        let want = Val::Percent((v.clamp(0.0, 1.0) * 100.0) as f32);
        if node.width != want {
            node.width = want;
        }
    }
}

/// Puts every panel where it covers no other, from a phone held upright to a wide screen.
pub fn arrange(
    windows: Query<&Window>,
    args: Res<harness::Args>,
    scale: Res<UiScale>,
    device: Res<Controls>,
    client: Res<Client>,
    mut parts: Query<(&Part, &mut Node, &ComputedNode, &mut UiTransform), Without<ToastList>>,
    mut toasts: Query<&mut Node, With<ToastList>>,
) {
    let screen = crate::ui::screen(&windows, &args) / scale.0;
    let narrow = screen.x < 520.0;
    let touch = device.device == Device::Touch;
    let tall = |part: Part| {
        let found = parts.iter().find(|p| *p.0 == part);
        found.map_or(0.0, |p| p.2.size().y * p.2.inverse_scale_factor())
    };
    let below = 10.0 + tall(Part::Vitals) + 6.0;
    let news = if narrow { below + tall(Part::Job) + 6.0 } else if screen.x < LEFT + RIGHT + 180.0 { below } else { 12.0 };
    let playing = client.stage == Stage::Play;
    // Big letters must not turn the thumb buttons into a wall.
    let small = (screen.y * 0.6 / 210.0).min(screen.x * 0.56 / 215.0).min(1.0);
    for (part, mut node, _, mut shape) in &mut parts {
        let mut want = node.clone();
        match part {
            Part::Vitals => {}
            Part::Keys => {
                let corner = Val2::new(px(screen.x * 0.5 * (1.0 - small)), px(screen.y * 0.5 * (1.0 - small)));
                let moved = UiTransform { translation: corner, scale: Vec2::splat(small), ..default() };
                if *shape != moved {
                    *shape = moved;
                }
            }
            // The map has the text too.
            Part::Job if narrow => {
                want.display = if screen.y < 300.0 { Display::None } else { Display::Flex };
                (want.left, want.right, want.top) = (px(10.0), Val::Auto, px(below));
            }
            Part::Job => (want.display, want.left, want.right, want.top) = (Display::Flex, Val::Auto, px(10.0), px(10.0)),
            Part::Talk if touch && narrow => (want.bottom, want.padding) = (px(218.0 * small), UiRect::horizontal(px(10.0))),
            // Clear of the buttons under the right thumb.
            Part::Talk if touch => want.padding = UiRect::new(px(40.0), px(215.0), px(0.0), px(0.0)),
            Part::Talk => (want.bottom, want.padding) = (px(14.0), UiRect::horizontal(Val::Percent(if narrow { 4.0 } else { 20.0 }))),
            Part::Pause => want.right = px(if narrow { 10.0 } else { 246.0 }),
            Part::Map => want.right = px(if narrow { 68.0 } else { 306.0 }),
            Part::Chart => {
                let side = MAP.min(screen.y - 16.0).min(screen.x - 16.0);
                (want.width, want.height) = (px(side), px(side));
            }
            Part::Sheet => {
                let stack = screen.x < MAP + 250.0 + 24.0;
                want.flex_direction = if stack { FlexDirection::Column } else { FlexDirection::Row };
                want.justify_content = if stack && screen.y < 520.0 { JustifyContent::FlexStart } else { JustifyContent::Center };
                want.row_gap = px(10.0);
                want.padding = pad(8.0, 8.0);
                want.overflow = Overflow::scroll_y();
            }
        }
        // Writing it lays the page out again, so only when it differs.
        if *node != want {
            *node = want;
        }
    }
    // In the middle if that is free, else in the gap between the panels.
    let sides = if news == 12.0 && screen.x < 2.0 * RIGHT + 330.0 { UiRect::new(px(LEFT), px(RIGHT), px(0.0), px(0.0)) } else { UiRect::ZERO };
    if playing && let Ok(mut node) = toasts.single_mut() && (node.top, node.padding) != (px(news), sides) {
        (node.top, node.padding) = (px(news), sides);
    }
}

/// Keeps the corners empty when all is well.
pub fn tidy(
    time: Res<Time>,
    client: Res<Client>,
    mut gauges: Query<(&Gauge, &mut Node), (Without<Brief>, Without<ForTwo>)>,
    mut brief: Query<&mut Node, (With<Brief>, Without<ForTwo>)>,
    mut for_two: Query<&mut Node, (With<ForTwo>, Without<Gauge>)>,
    mut news: Local<(usize, f32)>,
    mut calm: Local<[f32; 3]>,
) {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    if client.stage != Stage::Play {
        return;
    }
    let dt = time.delta_secs();
    let show = |node: &mut Mut<Node>, on: bool| {
        let want = if on { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    };
    if news.0 != frame.me.mission + 1 {
        *news = (frame.me.mission + 1, 0.0);
    }
    news.1 += dt;
    for mut node in &mut brief {
        show(&mut node, news.1 < 10.0 || frame.me.story.is_some());
    }
    for mut node in &mut for_two {
        show(&mut node, frame.me.partner.is_some());
    }
    let matter = [me.health < 99.0, me.stamina < 0.98, me.hunger > 0.6];
    for (c, m) in calm.iter_mut().zip(matter) {
        *c = if m { 0.0 } else { *c + dt };
    }
    for (gauge, mut node) in &mut gauges {
        let i = match gauge.0 {
            Bar::Health => 0,
            Bar::Breath => 1,
            _ => 2,
        };
        show(&mut node, calm[i] < 2.5);
    }
}

pub fn toasts(
    mut commands: Commands,
    time: Res<Time>,
    fonts: Res<Fonts>,
    client: Res<Client>,
    windows: Query<&Window>,
    args: Res<harness::Args>,
    scale: Res<UiScale>,
    list: Query<Entity, With<ToastList>>,
    mut old: Query<(Entity, &mut Toast)>,
) {
    let mut count = 0;
    let mut all: Vec<_> = old.iter_mut().collect();
    all.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    for (entity, toast) in &mut all {
        toast.0 += time.delta_secs();
        count += 1;
        // Newest first; three are enough to read.
        if toast.0 > 5.5 || count > 3 {
            commands.entity(*entity).despawn();
        }
    }
    let Ok(list) = list.single() else { return };
    if !client.stage.in_game() {
        return;
    }
    // Between the two corner panels if there is room, else below them.
    let wide = crate::ui::screen(&windows, &args).x / scale.0;
    let between = wide - LEFT - RIGHT;
    let most = if between >= 180.0 { between } else { wide - 24.0 }.min(330.0);
    let mut say = |text: &str, color: Color| {
        let (back, corners) = card();
        let line = commands.spawn((Toast(0.0), Node { padding: pad(12.0, 5.0), max_width: px(most), border_radius: corners, ..default() }, back, children![(fonts.loud(text, 17.0, color), TextLayout::justify(Justify::Center))])).id();
        commands.entity(list).add_child(line);
    };
    for event in &client.news {
        match event {
            GameEvent::Toast { text, tone, .. } => say(text, match tone {
                Tone::Info => INK,
                Tone::Good => GOOD,
                Tone::Bad => BAD,
            }),
            GameEvent::Mission { index, .. } if *index > 0 => {
                if let Some(m) = MISSIONS.get(index - 1) {
                    say(&format!("Done: {}. Your legend grows.", m.title), AMBER);
                }
            }
            _ => {}
        }
    }
}

#[derive(Component)]
pub struct Line(u64);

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
        let (back, corners) = card();
        let entity = commands
            .spawn((Line(l.id), Node { padding: pad(10.0, 3.0), column_gap: px(7.0), border_radius: corners, ..default() }, back))
            .with_children(|p| {
                p.spawn((fonts.loud(format!("{}:", l.who), 18.0, l.color), Node { flex_shrink: 0.0, ..default() }));
                p.spawn(fonts.text(l.words.clone(), 18.0, INK));
            })
            .id();
        commands.entity(list).add_child(entity);
    }
}

/// The name of a mission as it begins.
pub fn title(mut commands: Commands, time: Res<Time>, fonts: Res<Fonts>, client: Res<Client>, mut old: Query<(Entity, &mut Banner)>) {
    for (entity, mut b) in &mut old {
        b.0 += time.delta_secs();
        if b.0 > 4.0 || !client.stage.in_game() {
            commands.entity(entity).despawn();
        }
    }
    let new = client.news.iter().rev().find_map(|e| match e {
        GameEvent::Title { text, .. } => Some(text),
        _ => None,
    });
    let Some(text) = new.filter(|_| client.stage.in_game()) else { return };
    for (entity, _) in &old {
        commands.entity(entity).try_despawn();
    }
    let place = Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, top: Val::Percent(30.0), padding: pad(20.0, 0.0), position_type: PositionType::Absolute, ..default() };
    let look = (fonts.loud(text.clone(), 40.0, AMBER), TextLayout::justify(Justify::Center), TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK });
    commands.spawn((Banner(0.0), place, children![look]));
}

/// Where the player should go: on the thing itself, or at the edge of the screen towards it.
#[allow(clippy::type_complexity)]
pub fn goal(
    client: Res<Client>,
    streets: Res<Streets>,
    scale: Res<UiScale>,
    windows: Query<&Window>,
    args: Res<harness::Args>,
    eye: Query<(&Camera, &Transform), With<Eye>>,
    mut marker: Query<(&mut Node, &mut Visibility), (With<Marker>, Without<MapMarker>)>,
    mut on_map: Query<(&mut Node, &mut Visibility), (With<MapMarker>, Without<Marker>)>,
    mut words: Query<&mut Text, With<MarkerText>>,
) {
    let (Some(frame), Some(me), Ok((camera, place))) = (&client.frame, client.me(), eye.single()) else { return };
    let gone = client.partner().filter(|p| p.mood == PartnerMood::Gone).map(|p| p.at);
    let goal = frame.me.story.as_ref().and_then(|s| s.goal).or(gone);
    let goal = goal.map(|g| Vec3::new(g[0] as f32, g[1] as f32, g[2] as f32));
    for (mut node, mut seen) in &mut on_map {
        seen.set_if_neq(if goal.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(g) = goal {
            let r = reach(&streets.0);
            node.left = Val::Percent((g.x / r * 0.5 + 0.5) * 100.0);
            node.top = Val::Percent((g.z / r * 0.5 + 0.5) * 100.0);
        }
    }
    let Ok((mut node, mut seen)) = marker.single_mut() else { return };
    let far = goal.map_or(0.0, |g| g.distance(crate::actors::place_of(me)));
    let Some(goal) = goal.filter(|_| client.stage == Stage::Play && far > 1.6) else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    seen.set_if_neq(Visibility::Inherited);
    let screen = crate::ui::screen(&windows, &args) / scale.0;
    let up = goal + Vec3::Y * (0.55 + far * 0.02);
    let ahead = (up - place.translation).dot(*place.forward()) > 0.1;
    let shown = camera.world_to_viewport(&GlobalTransform::from(*place), up).ok().filter(|_| ahead).map(|p| p / scale.0);
    let edge = Vec2::new(34.0, 60.0);
    let inside = |p: &Vec2| p.x > edge.x && p.x < screen.x - edge.x && p.y > edge.y && p.y < screen.y - edge.y;
    let at = shown.filter(inside).unwrap_or_else(|| {
        // Off the picture: at the side to turn to.
        let to = (up - place.translation).normalize_or_zero();
        let right = to.dot(*place.right());
        let x = if ahead { screen.x * (0.5 + right * 0.9) } else { screen.x * (0.5 + right.signum()) };
        Vec2::new(x.clamp(edge.x, screen.x - edge.x), shown.map_or(screen.y * 0.45, |p| p.y).clamp(edge.y, screen.y - edge.y))
    });
    (node.left, node.top) = (px(at.x - 30.0), px(at.y - 14.0));
    for mut t in &mut words {
        let new = format!("{far:.0} m");
        if t.0 != new {
            t.0 = new;
        }
    }
}

/// Names over the heads that matter: whoever wants to fight, and whoever might become a friend.
pub fn tags(
    client: Res<Client>,
    scale: Res<UiScale>,
    eye: Query<(&Camera, &Transform), With<Eye>>,
    mut tags: Query<(&Tag, &mut Node, &mut Visibility, &Children), Without<TagFill>>,
    mut fills: Query<(&TagFill, &mut Node, &mut BackgroundColor), Without<Tag>>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
) {
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    let Ok((camera, place)) = eye.single() else { return };
    let at = crate::actors::place_of(me);
    let mut near: Vec<_> = frame
        .cats
        .iter()
        .filter(|c| c.id != me.id && !c.truce && c.mode != catsim::movement::Mode::Down)
        .filter_map(|c| {
            let d = crate::actors::place_of(c).distance(at);
            let foe = is_foe(c, frame);
            let reach = if foe { 9.0 } else { 4.0 };
            (d < reach && (foe || c.role != Role::Dog)).then_some((d, c, foe))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let global = GlobalTransform::from(*place);
    for (tag, mut node, mut seen, children) in &mut tags {
        let spot = near.get(tag.0).and_then(|(_, c, foe)| {
            let up = head_of(c) + Vec3::Y * 0.2;
            Some((camera.world_to_viewport(&global, up).ok()? / scale.0, c, *foe))
        });
        let Some((spot, c, foe)) = spot.filter(|_| client.stage == Stage::Play) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        node.left = px(spot.x - 60.0);
        node.top = px(spot.y - 26.0);
        if let Some(Ok((mut text, mut color))) = children.first().map(|e| texts.get_mut(*e)) {
            let words = match (foe, c.role) {
                (false, Role::Stray) => format!("{} · {}", c.name, trust(c.trust)),
                _ => c.name.clone(),
            };
            if text.0 != words {
                text.0 = words;
            }
            color.set_if_neq(TextColor(if foe { BAD } else { INK }));
        }
        for (fill, mut n, mut color) in &mut fills {
            if fill.0 == tag.0 {
                let (v, paint) = if foe { (c.health / 100.0, BAD) } else if c.role == Role::Stray { (c.trust, AMBER) } else { (c.health / 100.0, GOOD) };
                n.width = Val::Percent((v.clamp(0.0, 1.0) * 100.0) as f32);
                color.0 = paint;
            }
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    client: Res<Client>,
    controls: Res<Controls>,
    pointers: Res<Pointers>,
    scale: Res<UiScale>,
    args: Res<harness::Args>,
    mut hud: Query<&mut Visibility, (With<HudRoot>, Without<MapRoot>, Without<Thumbs>, Without<StickBase>)>,
    mut map: Query<&mut Visibility, (With<MapRoot>, Without<Thumbs>, Without<StickBase>)>,
    mut thumbs: Query<&mut Visibility, (With<Thumbs>, Without<StickBase>)>,
    mut stick: Query<(&mut Visibility, &mut Node), (With<StickBase>, Without<StickKnob>)>,
    mut knob: Query<&mut Node, (With<StickKnob>, Without<StickBase>)>,
) {
    let on = |b: bool| if b { Visibility::Inherited } else { Visibility::Hidden };
    let playing = client.stage == Stage::Play;
    for mut v in &mut hud {
        v.set_if_neq(on(playing));
    }
    for mut v in &mut map {
        v.set_if_neq(on(client.stage == Stage::Map));
    }
    let touch = (pointers.touch || args.has("touch")) && playing;
    for mut v in &mut thumbs {
        v.set_if_neq(on(touch));
    }
    for (mut v, mut n) in &mut stick {
        v.set_if_neq(on(touch && controls.stick.is_some()));
        if let Some((start, now)) = controls.stick {
            n.left = px(start.x / scale.0 - STICK);
            n.top = px(start.y / scale.0 - STICK);
            for mut k in &mut knob {
                let off = ((now - start) / scale.0).clamp_length_max(STICK * 1.3);
                k.left = px(STICK - 22.0 + off.x);
                k.top = px(STICK - 22.0 + off.y);
            }
        }
    }
}

pub fn map(
    client: Res<Client>,
    streets: Res<Streets>,
    mut blocks: Query<(&Block, &mut BackgroundColor, &mut BorderColor), Without<Dot>>,
    mut dots: Query<(&Dot, &mut Node, &mut BackgroundColor, &mut Visibility), Without<Block>>,
) {
    let Some(frame) = client.frame.as_ref().filter(|_| client.stage == Stage::Map) else { return };
    let color = |id: Option<u32>| id.and_then(|id| frame.clans.iter().find(|c| c.id == id)).map(|c| rgb(c.color));
    for (b, mut fill, mut edge) in &mut blocks {
        let owner = frame.turf.get(b.0).and_then(|t| color(t.owner));
        fill.0 = owner.map_or(Color::NONE, |c| c.with_alpha(0.3));
        let war = frame.wars.iter().any(|w| w.block == b.0);
        *edge = BorderColor::all(if war { BAD } else { owner.map_or(Color::NONE, |c| c.with_alpha(0.9)) });
    }
    let r = reach(&streets.0);
    // The player last, so that nothing covers them.
    let mut who: Vec<_> = frame.cats.iter().filter(|c| c.clan == Some(frame.me.clan)).collect();
    who.sort_by_key(|c| c.id == frame.me.cat);
    let skip = who.len().saturating_sub(DOTS);
    for (dot, mut node, mut fill, mut seen) in &mut dots {
        let Some(c) = who.get(dot.0 + skip) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        let me = c.id == frame.me.cat;
        let size = if me { 13.0 } else { 8.0 };
        node.width = px(size);
        node.height = px(size);
        node.border_radius = BorderRadius::all(px(size));
        node.left = px((c.x as f32 / r * 0.5 + 0.5) * MAP - size * 0.5);
        node.top = px((c.z as f32 / r * 0.5 + 0.5) * MAP - size * 0.5);
        fill.0 = if me { Color::WHITE } else { color(c.clan).unwrap_or(INK) };
    }
}

/// Edge of the screen while hurt, and the cold light of slow time.
#[derive(Component)]
pub struct Veil;
pub fn veil(mut commands: Commands, client: Res<Client>, settings: Res<Settings>, mut veil: Query<&mut BackgroundGradient, With<Veil>>) {
    let _ = &settings;
    let Ok(mut gradient) = veil.single_mut() else {
        commands.spawn((Veil, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundGradient::default(), GlobalZIndex(-1)));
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
