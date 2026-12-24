//! Animals make animal sounds. This says what they mean, unless the player likes to guess.

use crate::actors::{is_foe, place_of};
use crate::client::Client;
use crate::settings::Settings;
use crate::style::{AMBER, BAD, COOL, GOOD};
use std::borrow::Cow;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use catsim::cat::{LifeStage, Role};
use catsim::species::Species;
use catsim::view::{CatView, Frame};
use catsim::world::{GameEvent, SoundKind};

pub struct Said {
    pub id: u64,
    pub who: String,
    pub words: Cow<'static, str>,
    pub color: Color,
    /// Seconds until it goes.
    left: f32,
    story: bool,
}

#[derive(Resource, Default)]
pub struct Subtitles {
    pub lines: Vec<Said>,
    count: u64,
    /// When each animal last got a line.
    spoke: HashMap<u32, f32>,
}

impl Subtitles {
    /// A line of the story is on the screen.
    pub fn in_story(&self) -> bool {
        self.lines.iter().any(|l| l.story)
    }
}

const SHOWN: f32 = 3.4;
/// Nobody is translated twice within this many seconds.
const PAUSE: f32 = 2.6;
const EARSHOT: f32 = 18.0;

/// What a sound means, given who makes it and how they feel. `n` picks among equals.
fn meaning(c: &CatView, sound: SoundKind, frame: &Frame, n: u64) -> Option<&'static str> {
    let me = c.id == frame.me.cat;
    let foe = is_foe(c, frame);
    let mine = c.clan == Some(frame.me.clan);
    let f = &c.feelings;
    let lines: &[&str] = match sound {
        SoundKind::Hiss if me => &["Back off!", "I am much bigger than I look!", "Last warning. Probably."],
        SoundKind::Hiss if f.fear > f.anger => &["Go away! Please!", "I bite! I have never tried, but I bite!"],
        SoundKind::Hiss if foe => &["Our street. Leave.", "You smell like trouble.", "Turn around, whiskers."],
        SoundKind::Hiss => &["Personal space!", "Not today."],
        SoundKind::Meow if me && c.hunger > 0.7 => &["Food. Now-ish.", "I have not eaten in minutes!"],
        SoundKind::Meow if me => &["Hello? It is me.", "I have something to say. That was it.", "Attention, please."],
        SoundKind::Meow if LifeStage::at(c.age) == LifeStage::Kitten => &["Look! Look! Look!", "What is that? What is THAT?"],
        SoundKind::Meow if mine => &["Right behind you.", "Are we there yet?", "Boss? Boss. Boss!", "I knew that already."],
        SoundKind::Meow if foe => &["Intruder!", "Boys! We have a visitor!"],
        SoundKind::Meow if c.role == Role::Stray && c.trust > 0.5 => &["You again. Good.", "You may sit near me."],
        SoundKind::Meow => &["Do I know you?", "This spot is taken.", "Nice weather for sitting."],
        SoundKind::Bark if f.fear > 0.4 => &["Too close! Too close!", "Is that a CAT?"],
        SoundKind::Bark if f.anger > 0.5 => &["OUT! OUT! OUT!", "MY YARD! MINE!", "I WILL TELL EVERYONE!"],
        SoundKind::Bark => &["Hey! Hey! Hey!", "Run! I love it when you run!", "Friend? Lunch? Friend?"],
        SoundKind::Whine => &["The cat is looking at me.", "I want to go home. I am home."],
        SoundKind::Purr if me => &["Fine. This is nice.", "Tell no one."],
        SoundKind::Purr => &["Do not move. Ever.", "This. More of this."],
        SoundKind::Squeak => &["Oh no.", "Not again!"],
        _ => return None,
    };
    Some(lines[n as usize % lines.len()])
}

pub fn listen(time: Res<Time>, client: Res<Client>, settings: Res<Settings>, mut out: ResMut<Subtitles>) {
    let now = time.elapsed_secs();
    for l in &mut out.lines {
        l.left -= time.delta_secs();
    }
    // The last line waits with the button that answers it.
    if client.frame.as_ref().is_some_and(|f| f.me.prompt == "Next")
        && let Some(l) = out.lines.iter_mut().rfind(|l| l.story)
    {
        l.left = l.left.max(0.3);
    }
    let keep = settings.subtitles && client.stage.in_game();
    out.lines.retain(|l| keep && l.left > 0.0);
    let (Some(frame), Some(me)) = (&client.frame, client.me()) else { return };
    if !keep {
        return;
    }
    let here = place_of(me);
    for event in &client.news {
        let GameEvent::Say { id, name, text, seconds, .. } = event else { continue };
        // What was said before has been read by now.
        for l in &mut out.lines {
            l.left = l.left.min(if l.story { 1.6 } else { 0.0 });
        }
        let color = match client.cat(*id) {
            _ if *id == me.id => AMBER,
            Some(c) if is_foe(c, frame) => BAD,
            Some(c) if c.clan == Some(frame.me.clan) => GOOD,
            _ => COOL,
        };
        let n = out.count;
        out.count += 1;
        out.lines.push(Said { id: n, who: name.clone(), words: text.clone().into(), color, left: *seconds as f32 + 0.6, story: true });
    }
    // Nobody talks over a scene.
    if out.in_story() {
        return;
    }
    for event in &client.news {
        let GameEvent::Sound { sound, id, at, .. } = event else {
            continue;
        };
        let far = Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32).distance(here);
        if far > EARSHOT || out.spoke.get(id).is_some_and(|t| now - t < PAUSE) {
            continue;
        }
        let speaker = client.cat(*id);
        let n = out.count;
        let (who, words, color) = match speaker {
            Some(c) => {
                let Some(words) = meaning(c, *sound, frame, n) else { continue };
                let color = if c.id == me.id {
                    AMBER
                } else if is_foe(c, frame) {
                    BAD
                } else if c.clan == Some(frame.me.clan) {
                    GOOD
                } else {
                    COOL
                };
                let who = if c.id == me.id {
                    "You".to_owned()
                } else if c.species == Species::Dog {
                    format!("{} (dog)", c.name)
                } else {
                    c.name.clone()
                };
                (who, words, color)
            }
            None if *sound == SoundKind::Squeak => ("Mouse".into(), ["Oh no.", "Not again!"][n as usize % 2], COOL),
            None => continue,
        };
        out.spoke.insert(*id, now);
        out.count += 1;
        out.lines.push(Said { id: n, who, words: words.into(), color, left: SHOWN, story: false });
        if out.lines.len() > 3 {
            out.lines.remove(0);
        }
    }
}
