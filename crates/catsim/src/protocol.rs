//! Messages between a client and a server that owns the world, as JSON.

use crate::math::hypot;
use crate::movement::{Motion, Steer};
use crate::view::Frame;
use crate::world::{Order, PlayerInput};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Raised whenever old clients can no longer talk to new servers. 1 was the TypeScript game.
pub const PROTOCOL: u32 = 4;

/// One tick of input. `b` holds the buttons, see [`button`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InputMsg {
    pub seq: u64,
    pub mx: f64,
    pub mz: f64,
    pub b: u32,
}

pub mod button {
    pub const SPRINT: u32 = 1;
    pub const CROUCH: u32 = 2;
    pub const JUMP: u32 = 4;
    pub const ATTACK: u32 = 8;
    pub const INTERACT: u32 = 16;
    pub const HISS: u32 = 32;
    pub const BLINK: u32 = 64;
    pub const MEOW: u32 = 128;
    pub const GROOM: u32 = 256;
    pub const ABILITY: u32 = 512;
}

impl InputMsg {
    pub fn new(seq: u64, input: &PlayerInput) -> Self {
        let s = &input.steer;
        let buttons = [
            (s.sprint, button::SPRINT),
            (s.crouch, button::CROUCH),
            (s.jump, button::JUMP),
            (input.attack, button::ATTACK),
            (input.interact, button::INTERACT),
            (input.hiss, button::HISS),
            (input.blink, button::BLINK),
            (input.meow, button::MEOW),
            (input.groom, button::GROOM),
            (input.ability, button::ABILITY),
        ];
        let b = buttons
            .into_iter()
            .filter(|(down, _)| *down)
            .fold(0, |b, (_, bit)| b | bit);
        Self {
            seq,
            mx: s.x,
            mz: s.z,
            b,
        }
    }

    /// Never trust the wire: a sane input, or `None`.
    pub fn from_wire(value: &Value) -> Option<Self> {
        let msg = Self::deserialize(value).ok()?;
        if !msg.mx.is_finite() || !msg.mz.is_finite() {
            return None;
        }
        // Divide by the larger side first, for squaring a huge number would overflow.
        let big = msg.mx.abs().max(msg.mz.abs()).max(1.0);
        let (x, z) = (msg.mx / big, msg.mz / big);
        let scale = if hypot(x, z) * big > 1.0 {
            1.0 / hypot(x, z)
        } else {
            big
        };
        Some(Self {
            mx: x * scale,
            mz: z * scale,
            ..msg
        })
    }

    pub fn input(&self) -> PlayerInput {
        let down = |bit| self.b & bit != 0;
        PlayerInput {
            steer: Steer {
                x: self.mx,
                z: self.mz,
                sprint: down(button::SPRINT),
                crouch: down(button::CROUCH),
                jump: down(button::JUMP),
            },
            interact: down(button::INTERACT),
            attack: down(button::ATTACK),
            hiss: down(button::HISS),
            blink: down(button::BLINK),
            meow: down(button::MEOW),
            groom: down(button::GROOM),
            ability: down(button::ABILITY),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum ClientMsg {
    Join {
        v: u32,
        #[serde(default)]
        name: String,
        #[serde(default)]
        clan: String,
        #[serde(default)]
        color: u32,
        #[serde(default)]
        look: u32,
    },
    /// Inputs since the last message, checked one by one with [`InputMsg::from_wire`].
    In {
        q: Vec<Value>,
    },
    Order {
        o: Order,
    },
    /// Play the other half of the duo.
    Switch,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum ServerMsg {
    /// `broken` lists the items that do not stand right now.
    Welcome {
        v: u32,
        seed: u32,
        you: u32,
        cat: u32,
        broken: Vec<u32>,
    },
    /// `ack` is the last input used, `own` the exact motion of the player's cat after it.
    Snap {
        ack: u64,
        own: Motion,
        frame: Box<Frame>,
    },
    No {
        why: String,
    },
}

impl ServerMsg {
    /// JSON with numbers cut to four decimals, which is enough and much shorter.
    pub fn to_wire(&self) -> String {
        let mut value = serde_json::to_value(self).expect("messages are plain data");
        shorten(&mut value);
        value.to_string()
    }
}

fn shorten(value: &mut Value) {
    match value {
        Value::Number(n) if n.is_f64() => {
            if let Some(v) = n.as_f64() {
                *value = Value::from((v * 1e4).round() / 1e4);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(shorten),
        Value::Object(fields) => fields.values_mut().for_each(shorten),
        _ => {}
    }
}

/// A name fit to show: letters, digits and a little punctuation, at most 20 characters.
pub fn clean_text(text: &str, fallback: &str) -> String {
    let allowed = |c: &char| c.is_alphanumeric() || " '’.-".contains(*c);
    let clean: String = text.chars().filter(allowed).collect();
    let clean: String = clean.trim().chars().take(20).collect();
    if clean.is_empty() {
        fallback.into()
    } else {
        clean
    }
}
