//! Where a sound is heard from: distance, direction, walls, and the echo of
//! the place.

use crate::queue::Spot;

pub const BLOCK: usize = 32;

/// One-pole low-pass.
#[derive(Clone, Copy, Default)]
pub struct Pole {
    pub y: f32,
    pub a: f32,
}

impl Pole {
    pub fn set(&mut self, hz: f32, sr: f32) {
        self.a = 1.0 - (-std::f32::consts::TAU * hz.min(sr * 0.45) / sr).exp();
    }
    pub fn run(&mut self, x: f32) -> f32 {
        self.y += (x - self.y) * self.a + 1e-15;
        self.y
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub at: [f32; 3],
    /// Unit vector on the ground plane (x, z).
    pub look: [f32; 2],
    /// 0 out in the open, 1 in a room.
    pub inside: f32,
}

/// How a spot sounds from where the player is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub gain: [f32; 2],
    /// Seconds later at each ear.
    pub late: [f32; 2],
    /// Low-pass at each ear in Hz.
    pub cut: [f32; 2],
    pub echo: f32,
    /// Loudness without direction, 0..1.
    pub near: f32,
}

/// Full volume up to here.
const CLOSE: f32 = 1.5;

/// `reach` is the distance in metres at which the sound is gone.
pub fn hear(l: &Listener, s: &Spot, reach: f32) -> Heard {
    let d = [s.at[0] - l.at[0], s.at[1] - l.at[1], s.at[2] - l.at[2]];
    let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let wall = s.wall.clamp(0.0, 1.0);
    // Softer than nature's halving per doubling, so that calls carry a little
    // further, and down to nothing at `reach`.
    let fall = (CLOSE / far.max(CLOSE)).powf(0.85);
    let end = 1.0 - (far / reach).min(1.0).powi(3);
    let near = fall * end * 10f32.powf(-13.0 * wall / 20.0);
    // Y up: right is look x up.
    let right = [-l.look[1], l.look[0]];
    let flat = far.max(0.35);
    // Behind a wall the sound comes through the whole wall, so less sharply placed.
    let side = ((d[0] * right[0] + d[2] * right[1]) / flat).clamp(-1.0, 1.0) * (1.0 - 0.4 * wall);
    let front = (d[0] * l.look[0] + d[2] * l.look[1]) / flat;
    let turn = (side * 0.8 + 1.0) * std::f32::consts::FRAC_PI_4;
    // Air takes the treble, walls take nearly all of it.
    let open = (19_000.0 * (-far / 70.0).exp()).max(1800.0) * 0.035f32.powf(wall) * if front < 0.0 { 1.0 + 0.4 * front } else { 1.0 };
    let shade = |away: f32| open * (1.0 - 0.72 * away.max(0.0));
    Heard {
        gain: [near * turn.cos() * 1.2, near * turn.sin() * 1.2],
        late: [side.max(0.0) * 0.00064, (-side).max(0.0) * 0.00064],
        cut: [shade(side), shade(-side)],
        // The echo stays while the direct sound fades: that is what far away sounds like.
        echo: near.powf(0.55) * (0.10 + 0.22 * l.inside + 0.10 * (far / 25.0).min(1.0)) * end,
        near,
    }
}

const LINE: usize = 128;

/// Puts one mono source into the world, gliding between positions.
pub struct Placer {
    now: Option<Heard>,
    line: [f32; LINE],
    at: usize,
    low: [Pole; 2],
}

impl Placer {
    pub const NEW: Placer = Placer { now: None, line: [0.0; LINE], at: 0, low: [Pole { y: 0.0, a: 0.0 }; 2] };

    pub fn near(&self) -> f32 {
        self.now.map_or(0.0, |h| h.near)
    }

    pub fn run(&mut self, x: &[f32; BLOCK], to: Heard, sr: f32, out: &mut [[f32; BLOCK]; 2], echo: &mut [f32; BLOCK]) {
        let from = self.now.unwrap_or(to);
        let k = 1.0 - (-(BLOCK as f32) / (0.03 * sr)).exp();
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let pair = |a: [f32; 2], b: [f32; 2]| [mix(a[0], b[0]), mix(a[1], b[1])];
        let next = Heard {
            gain: pair(from.gain, to.gain),
            late: pair(from.late, to.late),
            cut: pair(from.cut, to.cut),
            echo: mix(from.echo, to.echo),
            near: mix(from.near, to.near),
        };
        self.now = Some(next);
        for (p, hz) in self.low.iter_mut().zip(next.cut) {
            p.set(hz, sr);
        }
        for i in 0..BLOCK {
            let t = i as f32 / BLOCK as f32;
            self.at = (self.at + 1) % LINE;
            self.line[self.at] = x[i];
            for e in 0..2 {
                let late = ((from.late[e] + (next.late[e] - from.late[e]) * t) * sr).min(LINE as f32 - 3.0);
                let n = late as usize;
                let f = late - n as f32;
                let get = |n: usize| self.line[(self.at + LINE - n) % LINE];
                let v = get(n) + (get(n + 1) - get(n)) * f;
                let g = from.gain[e] + (next.gain[e] - from.gain[e]) * t;
                out[e][i] += self.low[e].run(v) * g;
            }
            echo[i] += x[i] * (from.echo + (next.echo - from.echo) * t);
        }
    }
}

/// A small echo: eight lines that feed each other. Outside it is a short, thin
/// answer from the walls of the street, inside a room.
pub struct Echo {
    lines: [Vec<f32>; 8],
    at: [usize; 8],
    low: [Pole; 8],
    high: Pole,
    pub inside: f32,
}

impl Echo {
    pub fn new(sr: f32) -> Echo {
        let ms = [23.1, 29.7, 34.3, 40.9, 46.1, 53.3, 61.7, 68.9];
        let mut high = Pole::default();
        high.set(180.0, sr);
        Echo { lines: ms.map(|m| vec![0.0; (m * sr / 1000.0) as usize]), at: [0; 8], low: [Pole::default(); 8], high, inside: 0.0 }
    }

    pub fn run(&mut self, x: &[f32; BLOCK], out: &mut [[f32; BLOCK]; 2], sr: f32) {
        let secs = 0.45 + 0.25 * self.inside;
        let cut = 2600.0 + 1800.0 * self.inside;
        let mut back = [0.0; 8];
        for i in 0..8 {
            back[i] = 10f32.powf(-3.0 * self.lines[i].len() as f32 / (secs * sr));
            self.low[i].set(cut, sr);
        }
        for i in 0..BLOCK {
            let v = x[i] - self.high.run(x[i]);
            let mut s = [0.0; 8];
            for n in 0..8 {
                s[n] = self.low[n].run(self.lines[n][self.at[n]]) * back[n];
            }
            let sum = s.iter().sum::<f32>() * 0.25;
            for n in 0..8 {
                let sign = if n % 3 == 0 { -1.0 } else { 1.0 };
                self.lines[n][self.at[n]] = v * sign + s[n] - sum;
                self.at[n] = (self.at[n] + 1) % self.lines[n].len();
            }
            out[0][i] += (s[0] - s[2] + s[4] - s[6]) * 0.7;
            out[1][i] += (s[1] - s[3] + s[5] - s[7]) * 0.7;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: Listener = Listener { at: [0.0; 3], look: [0.0, 1.0], inside: 0.0 };
    fn at(x: f32, z: f32, wall: f32) -> Heard {
        hear(&ME, &Spot { at: [x, 0.0, z], wall }, 60.0)
    }

    #[test]
    fn left_is_left() {
        // Looking along +Z, +X is on the left.
        let h = at(4.0, 0.0, 0.0);
        assert!(h.gain[0] > h.gain[1] * 2.0 && h.late[0] == 0.0 && h.late[1] > 0.0005 && h.cut[1] < h.cut[0]);
        let m = at(-4.0, 0.0, 0.0);
        assert!((m.gain[1] - h.gain[0]).abs() < 1e-5 && (m.gain[0] - h.gain[1]).abs() < 1e-5);
        let f = at(0.0, 4.0, 0.0);
        assert!((f.gain[0] - f.gain[1]).abs() < 1e-5);
    }

    #[test]
    fn far_is_quieter_and_duller_until_it_is_gone() {
        let mut last = at(0.0, 1.0, 0.0);
        for z in [3.0, 8.0, 20.0, 40.0, 59.0] {
            let h = at(0.0, z, 0.0);
            assert!(h.near < last.near && h.cut[0] < last.cut[0]);
            assert!(z > 50.0 || h.echo / h.near > last.echo / last.near, "{z}");
            last = h;
        }
        assert_eq!(at(0.0, 61.0, 0.0).near, 0.0);
    }

    #[test]
    fn walls_muffle() {
        let (o, w) = (at(1.0, 3.0, 0.0), at(1.0, 3.0, 1.0));
        assert!(w.near < o.near * 0.3 && w.cut[0] < 700.0);
    }
}
