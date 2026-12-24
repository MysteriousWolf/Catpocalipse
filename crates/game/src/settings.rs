//! What the player prefers. Saved apart from the game, so a fresh start keeps it.

use crate::store;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tune {
    /// Each district has its own.
    #[default]
    Local,
    Rock,
    Synthwave,
    Pop,
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 0 phone, 1 laptop, 2 desktop.
    pub quality: u8,
    /// The game picks the quality by how quickly frames come.
    pub auto: bool,
    /// It was too slow above this, so it does not try again by itself.
    pub ceiling: u8,
    /// Percent.
    pub text_size: u32,
    pub subtitles: bool,
    pub music: u32,
    pub sounds: u32,
    pub tune: Tune,
    /// Percent.
    pub look_speed: u32,
    pub flip_look: bool,
    pub first_person: bool,
    /// Percent of the shaking that hits cause.
    pub shake: u32,
    /// Nothing slides, pulses or scrolls by itself.
    pub calm: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: 1,
            auto: true,
            ceiling: 2,
            text_size: 100,
            subtitles: true,
            music: 60,
            sounds: 80,
            tune: Tune::Local,
            look_speed: 100,
            flip_look: false,
            first_person: false,
            shake: 100,
            calm: false,
        }
    }
}

/// One line of the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    Subtitles,
    TextSize,
    Music,
    Tune,
    Sounds,
    LookSpeed,
    FlipLook,
    FirstPerson,
    Shake,
    Calm,
    Quality,
}

impl Line {
    pub const GROUPS: [(&'static str, &'static [Self]); 4] = [
        ("Picture", &[Self::Quality, Self::Shake, Self::Calm]),
        ("Sound", &[Self::Music, Self::Tune, Self::Sounds]),
        ("Controls", &[Self::LookSpeed, Self::FlipLook, Self::FirstPerson]),
        ("Reading", &[Self::Subtitles, Self::TextSize]),
    ];
    /// What it does, in one line.
    pub fn why(self) -> &'static str {
        match self {
            Self::Subtitles => "Say in words what the animals mean",
            Self::TextSize => "Bigger words, and everything around them",
            Self::Music => "How loud the band plays",
            Self::Tune => "Local means whatever each street plays",
            Self::Sounds => "Paws, claws, rain and opinions",
            Self::LookSpeed => "How quickly you turn your head",
            Self::FlipLook => "Push up to look down, like a pilot",
            Self::FirstPerson => "Low, close, and full of whiskers",
            Self::Shake => "How much a hit rattles the picture",
            Self::Calm => "Menus and maps hold still",
            Self::Quality => "Fur changes now, the town at the next start",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Subtitles => "Translate animals",
            Self::TextSize => "Text size",
            Self::Music => "Music",
            Self::Tune => "Band",
            Self::Sounds => "Sounds",
            Self::LookSpeed => "Look speed",
            Self::FlipLook => "Flip up and down",
            Self::FirstPerson => "See through cat eyes",
            Self::Shake => "Camera shake",
            Self::Calm => "Less motion",
            Self::Quality => "Quality",
        }
    }
}

fn on(b: bool) -> String {
    if b { "On" } else { "Off" }.into()
}
fn stepped(value: u32, by: i32, step: i32, min: i32, max: i32) -> u32 {
    (value as i32 + by * step).clamp(min, max) as u32
}

impl Settings {
    pub fn load() -> Option<Self> {
        serde_json::from_str(&store::read(store::SETTINGS)?).ok()
    }
    pub fn value(&self, line: Line) -> String {
        match line {
            Line::Subtitles if !self.subtitles => "Off (fun mode)".into(),
            Line::Subtitles => "On".into(),
            Line::TextSize => format!("{}%", self.text_size),
            Line::Music => format!("{}%", self.music),
            Line::Sounds => format!("{}%", self.sounds),
            Line::Tune => match self.tune {
                Tune::Local => "Local",
                Tune::Rock => "Rock",
                Tune::Synthwave => "Synthwave",
                Tune::Pop => "Pop",
            }
            .into(),
            Line::LookSpeed => format!("{}%", self.look_speed),
            Line::FlipLook => on(self.flip_look),
            Line::FirstPerson => on(self.first_person),
            Line::Shake => format!("{}%", self.shake),
            Line::Calm => on(self.calm),
            Line::Quality => {
                let name = ["Potato", "Decent", "Fancy"][self.quality.min(2) as usize];
                if self.auto { format!("Auto: {name}") } else { name.into() }
            }
        }
    }
    pub fn step(&mut self, line: Line, by: i32) {
        match line {
            Line::Subtitles => self.subtitles ^= true,
            Line::TextSize => self.text_size = stepped(self.text_size, by, 25, 75, 200),
            Line::Music => self.music = stepped(self.music, by, 10, 0, 100),
            Line::Sounds => self.sounds = stepped(self.sounds, by, 10, 0, 100),
            Line::Tune => {
                let all = [Tune::Local, Tune::Rock, Tune::Synthwave, Tune::Pop];
                let at = all.iter().position(|t| *t == self.tune).unwrap_or(0) as i32;
                self.tune = all[(at + by).rem_euclid(4) as usize];
            }
            Line::LookSpeed => self.look_speed = stepped(self.look_speed, by, 20, 20, 300),
            Line::FlipLook => self.flip_look ^= true,
            Line::FirstPerson => self.first_person ^= true,
            Line::Shake => self.shake = stepped(self.shake, by, 25, 0, 100),
            Line::Calm => self.calm ^= true,
            Line::Quality => {
                let at = if self.auto { 0 } else { i32::from(self.quality) + 1 };
                let to = (at + by).rem_euclid(4);
                self.auto = to == 0;
                // Asked again, it tries again.
                self.ceiling = 2;
                if to > 0 {
                    self.quality = to as u8 - 1;
                }
            }
        }
    }
}

pub fn keep(settings: Res<Settings>, mut kept: Local<Option<Settings>>) {
    if kept.as_ref() == Some(&*settings) {
        return;
    }
    if kept.is_some()
        && let Ok(text) = serde_json::to_string(&*settings)
        && let Err(why) = store::write(store::SETTINGS, &text)
    {
        warn!("settings not saved: {why}");
    }
    *kept = Some(settings.clone());
}
