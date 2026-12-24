//! The ear of the game: tells the band what is going on, and gives every animal its voice.
//!
//! `catmusic` plays the music, `catsound` the animals, paws, things and weather.

use crate::actors::{Steps, is_foe, place_of};
use crate::camera::Eye;
use crate::client::{Client, Stage, Streets};
use crate::settings::{Settings, Tune};
use bevy::prelude::*;
use catmusic::{Control, District, Music, Quality, State, Stinger, Style};
use catsim::movement::Mode;
use catsim::world::{GameEvent, Tone};

/// Open once there is sound.
#[derive(Resource, Default)]
pub struct Band {
    music: Option<Control>,
    #[cfg(feature = "sounds")]
    voices: Option<voices::Choir>,
    /// Every recording and made sound, ready to play.
    #[cfg(feature = "sounds")]
    bank: Option<std::sync::Arc<catsound::Bank>>,
    /// Trying again would only fail again.
    broken: bool,
    danger: f32,
    was_down: bool,
    foes: usize,
    /// Fades in from the title.
    level: f32,
}

/// What the audio callback owns.
struct Desk {
    music: Music,
    #[cfg(feature = "sounds")]
    voices: catsound::Engine,
    #[cfg(feature = "sounds")]
    make_way: (Control, catsound::Duck),
    /// Voices before their volume is applied.
    #[cfg(feature = "sounds")]
    apart: Vec<f32>,
    #[cfg(feature = "sounds")]
    volume: std::sync::Arc<std::sync::atomic::AtomicU32>,
}
/// What the game keeps to steer it.
struct Knobs {
    music: Control,
    #[cfg(feature = "sounds")]
    voices: voices::Choir,
}
/// Most stereo frames handled in one go.
const BLOCK: usize = 8192;

/// Leaves normal levels alone and rounds off what would clip.
#[cfg(feature = "sounds")]
fn soft(x: f32) -> f32 {
    const KNEE: f32 = 0.8;
    let over = x.abs() - KNEE;
    if over <= 0.0 { x } else { x.signum() * (KNEE + (1.0 - KNEE) * (over / (1.0 - KNEE)).tanh()) }
}

impl Desk {
    fn new(rate: f32, quality: u8, #[cfg(feature = "sounds")] bank: std::sync::Arc<catsound::Bank>) -> (Self, Knobs) {
        let start = State { volume: 0.0, ..State::default() };
        let grade = if quality == 0 { Quality::Low } else { Quality::High };
        let (music, control) = Music::new(rate, 20_260, grade, start);
        #[cfg(feature = "sounds")]
        {
            let (engine, sounds) = catsound::new(rate, bank, 7);
            let make_way = (control.clone(), sounds.duck());
            let volume = std::sync::Arc::default();
            let knobs = Knobs { music: control, voices: voices::Choir::new(sounds, &volume) };
            (Self { music, voices: engine, make_way, apart: vec![0.0; BLOCK * 2], volume }, knobs)
        }
        #[cfg(not(feature = "sounds"))]
        (Self { music }, Knobs { music: control })
    }
    fn fill(&mut self, out: &mut [f32]) {
        self.music.fill(out);
        #[cfg(feature = "sounds")]
        {
            let volume = self.volume.load(std::sync::atomic::Ordering::Relaxed) as f32 / 100.0;
            self.make_way.0.duck(self.make_way.1.get() * volume);
            for chunk in out.chunks_mut(BLOCK * 2) {
                let voices = &mut self.apart[..chunk.len()];
                self.voices.fill(voices);
                for (o, v) in chunk.iter_mut().zip(voices) {
                    *o = soft(*o + *v * volume);
                }
            }
        }
    }
}

mod device {
    use super::{BLOCK, Desk};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    /// Opens the default output and keeps it playing for as long as the stream lives.
    pub fn open(make: impl FnOnce(f32) -> Desk) -> Result<cpal::Stream, String> {
        let device = cpal::default_host().default_output_device().ok_or("no sound output")?;
        let found = device.default_output_config().map_err(|e| e.to_string())?;
        // The band only knows these two rates.
        let rate = if found.sample_rate() == 44_100 { 44_100 } else { 48_000 };
        let channels = found.channels().max(1);
        let config = cpal::StreamConfig { channels, sample_rate: rate, buffer_size: cpal::BufferSize::Default };
        let mut desk = make(rate as f32);
        let mut stereo = vec![0.0f32; BLOCK * 2];
        let play = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
            if channels == 2 {
                desk.fill(out);
                return;
            }
            let wide = usize::from(channels);
            for chunk in out.chunks_mut(BLOCK * wide) {
                let frames = chunk.len() / wide;
                let pair = &mut stereo[..frames * 2];
                desk.fill(pair);
                for (frame, lr) in chunk.chunks_mut(wide).zip(pair.chunks(2)) {
                    frame.fill(0.0);
                    if wide == 1 {
                        frame[0] = (lr[0] + lr[1]) * 0.5;
                    } else {
                        frame[..2].copy_from_slice(lr);
                    }
                }
            }
        };
        let stream = device
            .build_output_stream(&config, play, |e| bevy::log::warn!("sound: {e}"), None)
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }
}

/// The open device. Dropping it would end the music.
pub struct Speaker(#[allow(dead_code)] Option<cpal::Stream>);

/// Browsers keep a page silent until someone touches it, so nothing opens before the first press.
pub fn open(world: &mut World) {
    let band = world.resource::<Band>();
    if band.music.is_some() || band.broken || world.resource::<harness::Args>().0.iter().any(|a| a.0 == "mute" || a.0 == "shot") {
        return;
    }
    let pads = |world: &mut World| world.query::<&Gamepad>().iter(world).any(|p| p.get_just_pressed().next().is_some());
    let touched = world.resource::<ButtonInput<KeyCode>>().get_just_pressed().next().is_some()
        || world.resource::<ButtonInput<MouseButton>>().get_just_released().next().is_some()
        || world.resource::<Touches>().iter_just_released().next().is_some()
        || pads(world);
    if cfg!(target_arch = "wasm32") && !touched {
        return;
    }
    let quality = world.resource::<Settings>().quality;
    #[cfg(feature = "sounds")]
    let bank = world.resource_mut::<Band>().bank.take().unwrap_or_else(|| catsound::Bank::builtin().into());
    let mut knobs = None;
    let opened = device::open(|rate| {
        let (desk, k) = Desk::new(
            rate,
            quality,
            #[cfg(feature = "sounds")]
            bank,
        );
        knobs = Some(k);
        desk
    });
    let mut band = world.resource_mut::<Band>();
    match opened {
        Ok(stream) => {
            if let Some(k) = knobs {
                band.music = Some(k.music);
                #[cfg(feature = "sounds")]
                {
                    band.voices = Some(k.voices);
                }
            }
            world.insert_non_send(Speaker(Some(stream)));
        }
        Err(why) => {
            band.broken = true;
            warn!("no sound: {why}");
        }
    }
}

/// How the music of a district leans, by its mood.
fn local_style(mood: &str) -> (Style, District) {
    let (style, id, bright, grit, space) = match mood {
        "industrial" => (Style::Rock, 1, 0.4, 0.85, 0.3),
        "smart" => (Style::Pop, 2, 0.8, 0.15, 0.5),
        "dark" => (Style::Synthwave, 3, 0.2, 0.45, 0.9),
        "seaside" => (Style::Pop, 4, 0.9, 0.2, 0.8),
        "mountain" => (Style::Rock, 5, 0.6, 0.4, 0.95),
        "country" => (Style::Rock, 6, 0.7, 0.5, 0.5),
        _ => (Style::Pop, 0, 0.65, 0.2, 0.4),
    };
    (style, District { id, bright, grit, space })
}

pub fn conduct(time: Res<Time>, client: Res<Client>, streets: Res<Streets>, settings: Res<Settings>, mut band: ResMut<Band>) {
    let band = &mut *band;
    let Some(music) = &band.music else { return };
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    let dt = time.delta_secs();
    let here = place_of(me);
    let playing = client.stage == Stage::Play;

    let mut danger = 0.0f32;
    let mut foes = 0;
    for c in frame.cats.iter().filter(|c| is_foe(c, frame) && c.mode != Mode::Down) {
        let d = place_of(c).distance(here);
        if d < 14.0 && c.look == Some(me.id) && c.feelings.anger > 0.35 {
            foes += 1;
            danger = danger.max((1.0 - d / 14.0) * 0.6 + c.feelings.anger as f32 * 0.4);
        }
    }
    danger = danger.max(me.feelings.fear as f32 * 0.8);
    let war = frame.wars.iter().any(|w| w.involves(frame.me.clan));
    if war {
        danger = danger.max(0.55);
    }
    // Trouble starts at once and dies down slowly.
    let rate = if danger > band.danger { 4.0 } else { 0.35 };
    band.danger += (danger - band.danger) * (1.0 - (-rate * dt).exp());

    let mood = streets.0.district_at(me.x, me.z).map_or("cozy", |d| d.mood.as_str());
    let (local, district) = local_style(mood);
    let style = match settings.tune {
        Tune::Local => local,
        Tune::Rock => Style::Rock,
        Tune::Synthwave => Style::Synthwave,
        Tune::Pop => Style::Pop,
    };
    let speed = me.vx.hypot(me.vz) as f32;
    let hush = if playing { 1.0 } else { 0.55 };
    band.level += (hush - band.level) * (1.0 - (-1.5 * dt).exp());
    let base = if playing { 0.3 } else { 0.2 };
    music.set(State {
        style,
        intensity: (base + 0.25 * (speed / 8.0).min(1.0) + 0.5 * band.danger).min(1.0),
        mood: 0.3 + 0.5 * me.feelings.joy as f32 - 0.5 * frame.rain as f32 - 0.6 * (1.0 - me.health as f32 / 100.0),
        danger: band.danger,
        district,
        night: crate::scenery::darkness(frame.time),
        leitmotif: u32::from(district.id) + 1,
        volume: band.level * settings.music as f32 / 100.0,
    });

    if !playing {
        return;
    }
    let down = me.mode == Mode::Down;
    if down && !band.was_down {
        music.stinger(Stinger::Fail);
    } else if foes > 0 && band.foes == 0 {
        music.stinger(Stinger::Spotted);
    }
    band.was_down = down;
    band.foes = foes;
    for event in &client.news {
        match event {
            GameEvent::Mission { index, .. } if *index > 0 => music.stinger(Stinger::Victory),
            GameEvent::Turf { owner, .. } if *owner == frame.me.clan => music.stinger(Stinger::Victory),
            GameEvent::Toast { tone: Tone::Good, .. } => music.stinger(Stinger::Found),
            _ => {}
        }
    }
}

#[cfg(not(feature = "sounds"))]
pub fn cues() {}
#[cfg(not(feature = "sounds"))]
pub fn prepare() {}

#[cfg(feature = "sounds")]
pub use voices::{cues, prepare};

#[cfg(feature = "sounds")]
mod voices {
    use super::*;
    use bevy::platform::collections::HashMap;
    use catsim::cat::Posture;
    use catsim::species::Species as Kind;
    use catsim::town::Cover;
    use catsim::view::CatView;
    use catsim::world::{PreyKind, SoundKind};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use catsim::town::ItemType;
    use catsound::{Bed, Effect, Ground, Mood, Sounds, Species, Spot, Voice};

    pub struct Choir {
        sounds: Sounds,
        /// Who is heard right now, and for how many seconds more.
        speaking: HashMap<u32, f32>,
        purrs: HashMap<u32, f32>,
        tick: u32,
        volume: Arc<AtomicU32>,
    }
    impl Choir {
        pub fn new(sounds: Sounds, volume: &Arc<AtomicU32>) -> Self {
            Self { sounds, speaking: HashMap::default(), purrs: HashMap::default(), tick: 0, volume: volume.clone() }
        }
    }

    const EARSHOT: f32 = 45.0;
    /// Breaking things carry further than voices.
    const CRASH: f32 = 70.0;
    const HORN: f32 = 160.0;

    /// Making the sounds takes most of a second in a browser. Better while the title loads than at the first click.
    pub fn prepare(args: Res<harness::Args>, mut band: ResMut<Band>) {
        if !args.0.iter().any(|a| a.0 == "mute" || a.0 == "shot") {
            band.bank = Some(catsound::Bank::builtin().into());
        }
    }

    /// Sounds that are not voices: how much of what. `None` for voices.
    fn thing(sound: SoundKind, v: f32) -> Option<(Effect, f32)> {
        Some(match sound {
            SoundKind::Jump => (Effect::Jump, v / 7.0),
            SoundKind::Scratch => (Effect::Scratch, 0.6),
            SoundKind::Ability => (Effect::Ability, 0.7),
            SoundKind::Swipe => (Effect::Swipe, 0.7),
            SoundKind::Grab => (Effect::Grab, 0.6),
            SoundKind::Honk => (Effect::Horn, 0.9),
            SoundKind::Eat => (Effect::Eat, 0.6),
            SoundKind::Squeak => (Effect::Squeak, 0.7),
            SoundKind::Flap => (Effect::Flap, 0.8),
            SoundKind::Mark => (Effect::Mark, 0.5),
            _ => return None,
        })
    }
    fn breaking(kind: ItemType) -> Effect {
        match kind {
            ItemType::Pot | ItemType::Bowl | ItemType::Gnome => Effect::BreakPot,
            ItemType::Bottle | ItemType::Greenhouse => Effect::BreakGlass,
            ItemType::Bin | ItemType::Mailbox => Effect::BreakMetal,
            ItemType::Box => Effect::BreakBox,
            _ => Effect::BreakWood,
        }
    }
    fn ground_at(streets: &Streets, at: Vec3) -> Ground {
        match streets.0.footing(f64::from(at.x), f64::from(at.z)).cover {
            Cover::Road | Cover::Pavement | Cover::Paving => Ground::Hard,
            Cover::Gravel => Ground::Gravel,
            _ => Ground::Grass,
        }
    }

    fn voice(c: &CatView) -> Voice {
        // Cats and dogs count years; a voice is grown at one.
        let kind = if c.species == Kind::Dog { Species::Dog } else { Species::Cat };
        let voice = Voice::new(kind, c.seed, (c.age as f32).min(1.0), c.scale as f32);
        let Some(d) = catsim::design::Design::read(c.seed) else { return voice };
        // Chosen, not drawn: only the choice may move the pitch.
        let high = f32::from(d.voice) - 3.0;
        let old = if d.age == 2 { 0.4 } else { 0.05 };
        Voice { pitch: (high * 0.13).exp2(), body: (high * 0.06).exp2(), rough: old, id: c.id, ..Voice::new(kind, 7, 1.0, 1.0) }
    }

    /// How an animal that makes this sound feels, and how much.
    fn mood(c: &CatView, sound: SoundKind) -> (Mood, f32) {
        let f = &c.feelings;
        let (anger, fear, joy) = (f.anger as f32, f.fear as f32, f.joy as f32);
        match sound {
            SoundKind::Hiss if fear > anger => (Mood::Afraid, 0.6 + 0.4 * fear),
            SoundKind::Hiss => (Mood::Angry, 0.6 + 0.4 * anger),
            SoundKind::Whine => (Mood::Afraid, fear.max(0.5)),
            SoundKind::Bark if anger > 0.4 => (Mood::Angry, anger),
            SoundKind::Bark if fear > 0.4 => (Mood::Afraid, fear),
            SoundKind::Bark => (Mood::Playful, 0.6),
            _ if anger > 0.5 => (Mood::Angry, anger * 0.7),
            _ if fear > 0.5 => (Mood::Afraid, fear),
            _ if c.hunger > 0.75 || c.health < 40.0 => (Mood::Sad, 0.6),
            _ if joy > 0.4 || c.bond > 0.4 => (Mood::Friendly, 0.4 + 0.6 * joy),
            _ => (Mood::Calm, 0.5),
        }
    }

    pub fn cues(
        time: Res<Time>,
        client: Res<Client>,
        streets: Res<Streets>,
        steps: Res<Steps>,
        settings: Res<Settings>,
        mut band: ResMut<Band>,
        eye: Query<&Transform, With<Eye>>,
    ) {
        let Some(choir) = &mut band.voices else { return };
        let (Ok(eye), Some(frame)) = (eye.single(), &client.frame) else { return };
        choir.volume.store(settings.sounds, Ordering::Relaxed);
        let ear = eye.translation;
        let look = eye.forward();
        let town = &streets.0.collision;
        let wide = |v: Vec3| v.as_dvec3().to_array();
        let roof = town.ceiling(f64::from(ear.x), f64::from(ear.z), f64::from(ear.y)) < f64::from(ear.y) + 3.0;
        choir.sounds.listen(ear.to_array(), [look.x, look.z], if roof { 0.5 } else { 0.0 });
        let spot = |at: Vec3| {
            let wall = if town.clear(wide(ear), wide(at + Vec3::Y * 0.2)) { 0.0 } else { 0.7 };
            Spot { at: at.to_array(), wall }
        };
        // Quiet settings and shut menus: say nothing new rather than cut anything off.
        let silent = settings.sounds == 0 || !client.is_real || (client.pace() == 0.0);

        // Whoever chooses a voice wants to hear it, and nothing else.
        let tries = settings.sounds > 0 && matches!(client.stage, Stage::Create(_));
        for event in &client.news {
            let own = matches!(event, GameEvent::Sound { sound: SoundKind::Meow, id, .. } if client.frame.as_ref().is_some_and(|f| f.me.cat == *id));
            if silent && !(tries && own) {
                continue;
            }
            let (sound, id, at, v) = match event {
                GameEvent::Break { item, v, .. } => {
                    let item = &streets.0.items[*item as usize];
                    let at = item.position() + Vec3::Y * 0.2;
                    // No force means it lay there before the player came.
                    if *v > 0.0 && at.distance(ear) < CRASH {
                        choir.sounds.effect(breaking(item.kind), *v as f32 / 8.0, 1.0, spot(at));
                    }
                    continue;
                }
                GameEvent::Hit { id, v, .. } => {
                    if let Some(c) = client.cat(*id).filter(|c| place_of(c).distance(ear) < EARSHOT) {
                        choir.sounds.effect(Effect::Blow, *v as f32 / 20.0, c.scale as f32, spot(place_of(c)));
                    }
                    continue;
                }
                GameEvent::Sound { sound, id, at, v } => (*sound, *id, Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32), *v as f32),
                _ => continue,
            };
            // Mice, birds and cars are no cats, but they make a noise somewhere.
            let c = client.cat(id);
            let size = c.map_or(1.0, |c| c.scale as f32);
            if at.distance(ear) > if sound == SoundKind::Honk { HORN } else { EARSHOT } {
                continue;
            }
            if sound == SoundKind::Land {
                choir.sounds.land(ground_at(&streets, at), v, size, spot(at));
            } else if let Some((effect, much)) = thing(sound, v) {
                choir.sounds.effect(effect, much, size, spot(at));
            } else if let Some(c) = c.filter(|_| sound != SoundKind::Purr) {
                let (mood, much) = mood(c, sound);
                let plan = choir.sounds.say(id, &voice(c), mood, much, spot(at));
                choir.speaking.insert(id, plan.seconds + 0.3);
            }
        }
        if !silent {
            for s in steps.0.iter().filter(|s| s.at.distance(ear) < 9.0) {
                let ground = ground_at(&streets, s.at);
                let c = client.cat(s.cat);
                let sneaks = c.is_some_and(|c| c.crouch > 0.5);
                let press = if sneaks { 0.0 } else { (s.speed / 9.0).clamp(0.05, 1.0) };
                choir.sounds.step(ground, press, c.map_or(1.0, |c| c.scale as f32), Spot { at: s.at.to_array(), wall: 0.0 });
            }
        }

        // Voices move with whoever they come from.
        let dt = time.delta_secs();
        let sounds = &mut choir.sounds;
        choir.speaking.retain(|id, left| {
            *left -= dt;
            let Some(c) = client.cat(*id).filter(|_| *left > 0.0) else { return false };
            sounds.place(*id, spot(place_of(c)));
            true
        });

        choir.tick += 1;
        if !choir.tick.is_multiple_of(10) {
            return;
        }
        for c in frame.cats.iter().filter(|c| c.species == Kind::Cat) {
            let at = place_of(c);
            let content = c.feelings.joy > 0.45 && c.feelings.fear < 0.3 && c.feelings.anger < 0.3;
            let rests = c.posture != Posture::Stand || c.action.is_some_and(|a| matches!(a.kind, catsim::cat::Act::Rub | catsim::cat::Act::GroomOther));
            let level = if content && rests && !silent && at.distance(ear) < 7.0 { c.feelings.joy as f32 } else { 0.0 };
            let old = choir.purrs.get(&c.id).copied().unwrap_or(0.0);
            if level > 0.0 || old > 0.0 {
                choir.sounds.purr(c.id, &voice(c), level, spot(at));
                choir.purrs.insert(c.id, level);
            }
        }
        // Whoever left the picture stops purring in it.
        let gone: Vec<u32> = choir.purrs.iter().filter(|(id, l)| **l > 0.0 && client.cat(**id).is_none()).map(|p| *p.0).collect();
        for id in gone {
            choir.sounds.purr(id, &Voice::new(Species::Cat, id, 1.0, 1.0), 0.0, Spot::default());
            choir.purrs.remove(&id);
        }
        let out = if client.stage == Stage::Title { 0.0 } else { 1.0 };
        let rain = frame.rain as f32;
        // Pigeons with nothing to do talk about it.
        for p in &frame.prey {
            let at = Vec3::new(p.x as f32, p.y as f32, p.z as f32);
            let turn = (choir.tick / 10).wrapping_add(p.id.wrapping_mul(37)) % 90;
            if turn == 0 && !silent && p.kind == PreyKind::Bird && p.y < 0.5 && at.distance(ear) < 20.0 {
                choir.sounds.effect(Effect::Coo, 0.5, 1.0, spot(at));
            }
        }
        let seaside = streets.0.district_at(f64::from(ear.x), f64::from(ear.z)).is_some_and(|d| d.mood == "seaside");
        choir.sounds.bed(Bed::Waves, if seaside { 0.5 * out } else { 0.0 });
        choir.sounds.bed(Bed::Rain, rain * out);
        choir.sounds.bed(Bed::Wind, (0.12 + 0.4 * rain) * out);
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_meow_reaches_the_speakers_and_the_setting_silences_it() {
            let loudest = |volume: u32| {
                let (mut desk, mut knobs) = Desk::new(48_000.0, 1, catsound::Bank::builtin().into());
                knobs.voices.volume.store(volume, Ordering::Relaxed);
                let cat = Voice::new(Species::Cat, 3, 1.0, 1.0);
                knobs.voices.sounds.listen([0.0; 3], [0.0, 1.0], 0.0);
                knobs.voices.sounds.say(3, &cat, Mood::Friendly, 0.8, Spot { at: [0.0, 0.0, 1.0], wall: 0.0 });
                let mut out = vec![0.0; 48_000 * 2];
                desk.fill(&mut out);
                out.iter().fold(0.0f32, |a, x| a.max(x.abs()))
            };
            let loud = loudest(80);
            assert!(loud > 0.02 && loud <= 1.0, "loudest sample {loud}");
            assert!(loudest(0) < 1e-6);
        }
    }
}
