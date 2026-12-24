//! The way from the game to the audio thread: a ring of plain numbers. One
//! side writes, one side reads, nobody ever waits.

use crate::mood::Call;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::*};

const SLOTS: usize = 256;
const WORDS: usize = 26;

/// Where a sound is.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Spot {
    /// Metres, Y up.
    pub at: [f32; 3],
    /// How much stands between it and the player: 0 nothing, 1 a closed wall.
    pub wall: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Message {
    Call { from: u32, spot: Spot, call: Call },
    Move { from: u32, spot: Spot },
    Hush { from: u32 },
    Purr { from: u32, spot: Spot, clip: u16, level: f32, speed: f32, tone: f32 },
    Listen { at: [f32; 3], look: [f32; 2], inside: f32 },
    Bed { bed: u32, level: f32 },
}

struct Ring {
    head: AtomicU32,
    tail: AtomicU32,
    data: [[AtomicU32; WORDS]; SLOTS],
    duck: AtomicU32,
}

pub(crate) struct Writer(Arc<Ring>);
pub(crate) struct Reader(Arc<Ring>);

/// Tells the music how far to step back. Cheap to copy, usable anywhere.
#[derive(Clone)]
pub struct Duck(Arc<Ring>);

impl Duck {
    /// 0 not at all, 1 fully. Hand it to `catmusic::Control::duck`.
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.duck.load(Relaxed))
    }
}

pub(crate) fn ring() -> (Writer, Reader) {
    let r = Arc::new(Ring {
        head: AtomicU32::new(0),
        tail: AtomicU32::new(0),
        data: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU32::new(0))),
        duck: AtomicU32::new(0),
    });
    (Writer(r.clone()), Reader(r))
}

impl Writer {
    pub fn duck(&self) -> Duck {
        Duck(self.0.clone())
    }

    /// False when the ring is full: the sound is lost, the game goes on.
    pub fn send(&mut self, m: Message) -> bool {
        let r = &*self.0;
        let head = r.head.load(Relaxed);
        if head.wrapping_sub(r.tail.load(Acquire)) as usize >= SLOTS {
            return false;
        }
        let mut w = [0u32; WORDS];
        pack(m, &mut w);
        for (a, v) in r.data[head as usize % SLOTS].iter().zip(w) {
            a.store(v, Relaxed);
        }
        r.head.store(head.wrapping_add(1), Release);
        true
    }
}

impl Reader {
    pub fn set_duck(&self, x: f32) {
        self.0.duck.store(x.to_bits(), Relaxed);
    }

    pub fn take(&mut self) -> Option<Message> {
        let r = &*self.0;
        let tail = r.tail.load(Relaxed);
        if tail == r.head.load(Acquire) {
            return None;
        }
        let w: [u32; WORDS] = std::array::from_fn(|i| r.data[tail as usize % SLOTS][i].load(Relaxed));
        r.tail.store(tail.wrapping_add(1), Release);
        Some(unpack(&w))
    }
}

fn pack(m: Message, w: &mut [u32; WORDS]) {
    let mut f = |i: usize, xs: &[f32]| {
        for (a, x) in w[i..].iter_mut().zip(xs) {
            *a = x.to_bits();
        }
    };
    let spot = |s: Spot| [s.at[0], s.at[1], s.at[2], s.wall];
    match m {
        Message::Call { from, spot: s, call: c } => {
            f(2, &spot(s));
            f(6, &[c.wait, c.gain, c.pitch[0], c.pitch[1], c.pitch[2], c.body, c.stretch, c.lilt]);
            f(14, &[c.rough, c.tone, c.tremble, c.roll, c.part[0], c.part[1], c.weight]);
            (w[0], w[1], w[25]) = (0, from, c.clip as u32);
        }
        Message::Move { from, spot: s } => {
            f(2, &spot(s));
            (w[0], w[1]) = (1, from);
        }
        Message::Hush { from } => (w[0], w[1]) = (2, from),
        Message::Purr { from, spot: s, clip, level, speed, tone } => {
            f(2, &spot(s));
            f(6, &[level, speed, tone]);
            (w[0], w[1], w[25]) = (3, from, clip as u32);
        }
        Message::Listen { at, look, inside } => {
            f(2, &[at[0], at[1], at[2], look[0], look[1], inside]);
            w[0] = 4;
        }
        Message::Bed { bed, level } => {
            f(2, &[level]);
            (w[0], w[1]) = (5, bed);
        }
    }
}

fn unpack(w: &[u32; WORDS]) -> Message {
    let f = |i: usize| f32::from_bits(w[i]);
    let from = w[1];
    let spot = Spot { at: [f(2), f(3), f(4)], wall: f(5) };
    match w[0] {
        0 => Message::Call {
            from,
            spot,
            call: Call {
                clip: w[25] as u16,
                wait: f(6),
                gain: f(7),
                pitch: [f(8), f(9), f(10)],
                body: f(11),
                stretch: f(12),
                lilt: f(13),
                rough: f(14),
                tone: f(15),
                tremble: f(16),
                roll: f(17),
                part: [f(18), f(19)],
                weight: f(20),
            },
        },
        1 => Message::Move { from, spot },
        2 => Message::Hush { from },
        3 => Message::Purr { from, spot, clip: w[25] as u16, level: f(6), speed: f(7), tone: f(8) },
        4 => Message::Listen { at: [f(2), f(3), f(4)], look: [f(5), f(6)], inside: f(7) },
        _ => Message::Bed { bed: from, level: f(2) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_trip() {
        let spot = Spot { at: [1.0, 2.0, 3.0], wall: 0.25 };
        let call = Call {
            clip: 9,
            wait: 0.1,
            gain: 0.2,
            pitch: [0.3, 0.4, 0.5],
            body: 0.6,
            stretch: 0.7,
            lilt: 0.8,
            rough: 0.9,
            tone: 1.0,
            tremble: 1.1,
            roll: 1.2,
            part: [1.3, 1.4],
            weight: 1.5,
        };
        let (mut w, mut r) = ring();
        let all = [
            Message::Call { from: 7, spot, call },
            Message::Move { from: 1, spot },
            Message::Hush { from: 2 },
            Message::Purr { from: 3, spot, clip: 4, level: 0.5, speed: 0.6, tone: 0.7 },
            Message::Listen { at: [1.0, 2.0, 3.0], look: [4.0, 5.0], inside: 6.0 },
            Message::Bed { bed: 2, level: 0.3 },
        ];
        for m in all {
            assert!(w.send(m));
            assert_eq!(r.take(), Some(m));
        }
        assert_eq!(r.take(), None);
    }

    #[test]
    fn a_full_ring_says_no() {
        let (mut w, mut r) = ring();
        assert_eq!((0..1000).filter(|_| w.send(Message::Hush { from: 1 })).count(), SLOTS);
        r.take();
        assert!(w.send(Message::Hush { from: 1 }));
    }
}
