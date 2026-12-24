//! The audio side. Everything is allocated in `new`; `fill` never is.

use crate::bank::{Bank, Clip, Kind, RATE, Shape};
use crate::made::Effect;
use crate::mood::Call;
use crate::queue::{Message, Reader, Spot};
use crate::rng::Rng;
use crate::space::{BLOCK, Echo, Listener, Placer, Pole, hear};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

type Mono = [f32; BLOCK];

const PLAYERS: usize = 28;
const PIECES: usize = 8;
const PURRS: usize = 6;

/// Weather and water, played all around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Bed {
    Rain,
    Wind,
    Waves,
}
const BEDS: [Kind; 3] = [Kind::Rain, Kind::Wind, Kind::Waves];

/// Reads a recording between its samples (Catmull-Rom).
fn read(d: &[f32], at: f64) -> f32 {
    let i = at.floor();
    let f = (at - i) as f32;
    let i = i as i64;
    let g = |n: i64| if n < 0 { 0.0 } else { d.get(n as usize).copied().unwrap_or(0.0) };
    let (a, b, c, e) = (g(i - 1), g(i), g(i + 1), g(i + 2));
    b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - e + f * (3.0 * (b - c) + e - a)))
}

/// One wave cut out of a recording, faded at both ends.
#[derive(Clone, Copy)]
struct Piece {
    on: bool,
    /// Middle of the piece in the recording.
    mid: f64,
    /// Where we are, from `-half` to `half`.
    x: f32,
    half: f32,
    gain: f32,
}

struct Player {
    on: bool,
    from: u32,
    spot: Spot,
    reach: f32,
    call: Call,
    clip: usize,
    wait: f32,
    /// Position in the recording, and where to stop.
    pos: f64,
    start: f64,
    end: f64,
    pieces: [Piece; PIECES],
    /// Samples until the next piece.
    next: f32,
    mark: usize,
    odd: bool,
    roll: f32,
    shake: f32,
    drift: f32,
    /// 1 while playing, falls to 0 when hushed.
    fade: f32,
    hush: bool,
    low: Pole,
    placer: Placer,
}

/// How far a kind of sound carries, in metres.
fn reach(c: &Clip) -> f32 {
    match c.kind {
        Kind::Made => Effect::ALL.get(c.who as usize).map_or(20.0, |e| e.level().1),
        Kind::Purr => 9.0,
        Kind::StepHard | Kind::StepGravel | Kind::StepGrass => 16.0,
        Kind::Trill | Kind::Chatter => 28.0,
        Kind::Hiss | Kind::Growl => 30.0,
        Kind::Meow | Kind::Mew | Kind::Whine | Kind::DogGrowl | Kind::Pigeon => 45.0,
        Kind::Yowl | Kind::Songbird => 90.0,
        Kind::Thunder => 5000.0,
        _ => 140.0,
    }
}

fn smooth(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t * t * (3.0 - 2.0 * t)
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

impl Player {
    const OFF: Player = Player {
        on: false,
        from: 0,
        spot: Spot { at: [0.0; 3], wall: 0.0 },
        reach: 1.0,
        call: Call {
            clip: 0,
            wait: 0.0,
            gain: 0.0,
            pitch: [1.0; 3],
            body: 1.0,
            stretch: 1.0,
            lilt: 1.0,
            rough: 0.0,
            tone: 0.0,
            tremble: 0.0,
            roll: 0.0,
            part: [0.0, 1.0],
            weight: 0.0,
        },
        clip: 0,
        wait: 0.0,
        pos: 0.0,
        start: 0.0,
        end: 0.0,
        pieces: [Piece { on: false, mid: 0.0, x: 0.0, half: 1.0, gain: 0.0 }; PIECES],
        next: 0.0,
        mark: 0,
        odd: false,
        roll: 0.0,
        shake: 0.0,
        drift: 0.0,
        fade: 1.0,
        hush: false,
        low: Pole { y: 0.0, a: 0.0 },
        placer: Placer::NEW,
    };

    fn begin(&mut self, clips: &[Clip], from: u32, spot: Spot, call: Call, sr: f32) {
        let clip = call.clip as usize;
        let len = clips[clip].len() as f64;
        *self = Player {
            on: true,
            from,
            spot,
            reach: reach(&clips[clip]),
            wait: call.wait.max(0.0) * sr,
            pos: call.part[0] as f64 * len,
            start: call.part[0] as f64 * len,
            end: call.part[1] as f64 * len,
            clip,
            call,
            ..Player::OFF
        };
        self.low.set(2200.0, sr);
    }

    /// Pitch against the recording at this moment.
    fn pitch(&self) -> f32 {
        let p = ((self.pos - self.start) / (self.end - self.start)).clamp(0.0, 1.0) as f32;
        let [a, b, c] = self.call.pitch;
        if p < 0.5 { smooth(a, b, p * 2.0) } else { smooth(b, c, p * 2.0 - 1.0) }
    }

    /// Starts the next piece and says how many samples later the one after it
    /// is due. Moving the pieces apart or together changes the pitch, playing
    /// each one faster or slower changes the size of the throat, and choosing
    /// how quickly to walk through the recording changes the length.
    fn cut(&mut self, c: &Clip, sr: f32, rng: &mut Rng) -> f32 {
        let marks = &c.marks;
        while self.mark + 1 < marks.len()
            && (marks[self.mark + 1].at as f64 - self.pos).abs() <= (marks[self.mark].at as f64 - self.pos).abs()
        {
            self.mark += 1;
        }
        let m = marks[self.mark];
        let rate = self.call.body * RATE / sr;
        self.odd = !self.odd;
        // The voice is never quite steady.
        self.drift += rng.bell() * 0.004 - self.drift * 0.08;
        let (gap, half, gain, mid);
        if m.voiced {
            let own = (c.period / m.period).clamp(0.4, 2.5);
            let shiver = (self.shake * TAU).sin() * 0.045 * self.call.tremble;
            let r = (self.pitch() * own.powf(self.call.lilt - 1.0) * (1.0 + self.drift + shiver)).clamp(0.35, 3.0);
            gap = m.period / r * sr / RATE;
            half = m.period * (self.call.body / r).clamp(1.0, 1.4);
            // More pieces per second would be louder.
            let more = (half / rate / gap).powf(-0.7);
            // A hoarse voice swings at half the pitch: every second wave is weaker.
            gain = more * if self.odd { 1.0 - 0.65 * self.call.rough } else { 1.0 };
            mid = m.at as f64;
        } else {
            half = m.period;
            gap = half / rate;
            // Pieces of noise must not repeat exactly, or they start to ring.
            // At natural speed they are left alone and join up perfectly.
            let bent = ((self.call.stretch * self.call.body - 1.0).abs() * 8.0).min(1.0);
            mid = self.pos + (rng.bell() * 0.35 * half * bent) as f64;
            gain = 1.0 + 0.15 * bent;
        }
        let late = -self.next;
        if let Some(p) = self.pieces.iter_mut().find(|p| !p.on) {
            *p = Piece { on: true, mid, x: -half + late * rate, half, gain };
        }
        gap.max(8.0)
    }

    /// Writes the bare sound. False when it is over.
    fn sound(&mut self, clips: &[Clip], sr: f32, rng: &mut Rng, out: &mut Mono) -> bool {
        let c = &clips[self.clip];
        let step = (RATE / sr / self.call.stretch.max(0.1)) as f64;
        let rate = self.call.body * RATE / sr;
        let sink = 1.0 / (0.035 * sr);
        // Ramps at both ends in samples of the recording. A call that stops
        // before its natural end is let go slowly, as a closing mouth would.
        let hit = c.shape == Shape::Hit;
        let first = if self.start > 0.0 && !hit { 0.020 } else { 0.003 } * RATE as f64;
        let short = self.end < c.len() as f64 - 1.0;
        let last = if hit { 0.006 } else if short { 0.110 } else { 0.030 } * RATE as f64;
        let bright = 10f32.powf(self.call.tone.clamp(-12.0, 12.0) / 20.0);
        let mut alive = true;
        for o in out.iter_mut() {
            if self.wait > 0.0 {
                self.wait -= 1.0;
                if self.hush {
                    return false;
                }
                continue;
            }
            let mut v = 0.0;
            if hit {
                v = read(&c.data, self.pos);
                self.pos += (rate * self.pitch()) as f64;
                if self.pos >= self.end {
                    alive = false;
                }
            } else {
                if self.pos < self.end {
                    self.next -= 1.0;
                    if self.next <= 0.0 {
                        self.next += self.cut(c, sr, rng);
                    }
                }
                self.pos += step;
                let mut any = false;
                for p in self.pieces.iter_mut().filter(|p| p.on) {
                    any = true;
                    v += read(&c.data, p.mid + p.x as f64) * (0.5 + 0.5 * (PI * p.x / p.half).cos()) * p.gain;
                    p.x += rate;
                    p.on = p.x < p.half;
                }
                alive = any || self.pos < self.end;
            }
            let ramp = ((self.pos - self.start) / first).min((self.end - self.pos) / last).clamp(0.0, 1.0) as f32;
            if self.hush {
                self.fade -= sink;
            }
            self.shake = (self.shake + 6.3 * (1.0 + 4.0 * self.drift) / sr).fract();
            v *= ramp * self.fade.max(0.0);
            v *= 1.0 - 0.35 * self.call.tremble.min(1.0) * (0.5 + 0.5 * (self.shake * TAU).cos());
            if self.call.roll > 0.0 {
                self.roll = (self.roll + 27.0 * (1.0 + 6.0 * self.drift) / sr).fract();
                v *= 1.0 - self.call.roll * (0.5 + 0.5 * (self.roll * TAU).cos()).powi(2);
            }
            let l = self.low.run(v);
            v = l + (v - l) * bright;
            if self.call.rough > 0.0 && c.shape != Shape::Voiced {
                let d = 1.0 + 3.0 * self.call.rough;
                v = soft(v * d) / d.sqrt();
            }
            *o = v * self.call.gain;
            if !alive || self.fade <= 0.0 {
                return false;
            }
        }
        true
    }
}

/// Plays a recording without end: pieces of several seconds from anywhere in
/// it, faded into each other, so that it never repeats the same way.
struct Endless {
    clip: [usize; 2],
    pos: [f64; 2],
    /// Samples until the other head takes over.
    left: f32,
    turn: usize,
    /// 0..1 while fading over.
    over: f32,
}

impl Endless {
    const OFF: Endless = Endless { clip: [0; 2], pos: [0.0; 2], left: 0.0, turn: 0, over: 1.0 };

    fn begin(&mut self, clips: &[Clip], pick: impl Fn(&mut Rng) -> usize, rate: f32, fade: f32, rng: &mut Rng) {
        self.turn = 0;
        self.over = 1.0;
        self.jump(clips, pick, rate, fade, rng);
        self.over = 1.0;
    }

    /// `fade` in samples.
    fn jump(&mut self, clips: &[Clip], pick: impl Fn(&mut Rng) -> usize, rate: f32, fade: f32, rng: &mut Rng) {
        self.turn ^= 1;
        let c = pick(rng);
        let len = clips[c].len() as f32 / rate;
        // Play between 40 and 100 % of what is there, fades included.
        let play = (len * rng.between(0.4, 1.0)).max(fade * 2.0).min(len - 4.0);
        self.clip[self.turn] = c;
        self.pos[self.turn] = ((len - play) * rng.unit() * rate) as f64;
        self.left = play - fade;
        self.over = 0.0;
    }

    fn next(&mut self, clips: &[Clip], pick: impl Fn(&mut Rng) -> usize, rate: f32, fade: f32, rng: &mut Rng) -> f32 {
        self.left -= 1.0;
        if self.left <= 0.0 {
            self.jump(clips, pick, rate, fade, rng);
        }
        let mut v = 0.0;
        if self.over < 1.0 {
            self.over = (self.over + 1.0 / fade).min(1.0);
            let o = self.turn ^ 1;
            v += read(&clips[self.clip[o]].data, self.pos[o]) * (self.over * PI * 0.5).cos();
            self.pos[o] += rate as f64;
        }
        let t = self.turn;
        v += read(&clips[self.clip[t]].data, self.pos[t]) * (self.over * PI * 0.5).sin();
        self.pos[t] += rate as f64;
        v
    }
}

struct Purr {
    on: bool,
    from: u32,
    spot: Spot,
    clip: usize,
    level: f32,
    goal: f32,
    speed: f32,
    tone: f32,
    source: Endless,
    low: Pole,
    bass: Pole,
    placer: Placer,
}

struct Weather {
    level: f32,
    goal: f32,
    sides: [Endless; 2],
    low: [Pole; 2],
    /// Which recordings belong to it.
    first: Vec<usize>,
}

/// Keeps the sum under the ceiling by turning down a moment before the peak.
struct Limiter {
    line: Vec<[f32; 2]>,
    at: usize,
    gain: f32,
    hold: usize,
    aim: f32,
}

const CEILING: f32 = 0.89;

impl Limiter {
    fn new(sr: f32) -> Limiter {
        Limiter { line: vec![[0.0; 2]; (0.004 * sr) as usize], at: 0, gain: 1.0, hold: 0, aim: 1.0 }
    }
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let n = self.line.len();
        let peak = x[0].abs().max(x[1].abs());
        let need = if peak > CEILING { CEILING / peak } else { 1.0 };
        if need <= self.aim {
            self.aim = need;
            self.hold = n;
        } else if self.hold > 0 {
            self.hold -= 1;
        } else {
            self.aim += (1.0 - self.aim) * 1.0 / (n as f32 * 25.0);
            self.aim = self.aim.min(need);
        }
        // Down within the look-ahead, up gently.
        self.gain += (self.aim - self.gain) * if self.aim < self.gain { 6.0 / n as f32 } else { 1.0 };
        let old = std::mem::replace(&mut self.line[self.at], x);
        self.at = (self.at + 1) % n;
        old.map(|v| (v * self.gain).clamp(-0.98, 0.98))
    }
}

/// Lives in the audio callback.
pub struct Engine {
    sr: f32,
    bank: Arc<Bank>,
    inbox: Reader,
    rng: Rng,
    me: Listener,
    inside: f32,
    players: Vec<Player>,
    purrs: Vec<Purr>,
    weather: Vec<Weather>,
    echo: Echo,
    limiter: Limiter,
    duck: f32,
    out: [Mono; 2],
    used: usize,
}

impl Engine {
    pub(crate) fn new(sr: f32, bank: Arc<Bank>, inbox: Reader, seed: u64) -> Engine {
        let weather = BEDS
            .iter()
            .map(|&k| Weather {
                level: 0.0,
                goal: 0.0,
                sides: [Endless::OFF; 2],
                low: [Pole::default(); 2],
                first: bank.of(k).map(|(i, _)| i).collect(),
            })
            .collect();
        Engine {
            sr,
            bank,
            inbox,
            rng: Rng::new(seed ^ 0xA0D10),
            me: Listener { at: [0.0; 3], look: [0.0, 1.0], inside: 0.0 },
            inside: 0.0,
            players: (0..PLAYERS).map(|_| Player::OFF).collect(),
            purrs: (0..PURRS)
                .map(|_| Purr {
                    on: false,
                    from: 0,
                    spot: Spot::default(),
                    clip: 0,
                    level: 0.0,
                    goal: 0.0,
                    speed: 1.0,
                    tone: 0.0,
                    source: Endless::OFF,
                    low: Pole::default(),
                    bass: Pole::default(),
                    placer: Placer::NEW,
                })
                .collect(),
            weather,
            echo: Echo::new(sr),
            limiter: Limiter::new(sr),
            duck: 0.0,
            out: [[0.0; BLOCK]; 2],
            used: BLOCK,
        }
    }

    /// Writes stereo, left and right in turn. Never allocates, never waits.
    pub fn fill(&mut self, out: &mut [f32]) {
        self.each(out, |o, v| *o = v);
    }

    /// Adds to what is already there, such as the music, and keeps the sum
    /// from clipping. The music then arrives 4 ms later, together with the calls.
    pub fn mix_into(&mut self, out: &mut [f32]) {
        for f in out.as_chunks_mut::<2>().0 {
            if self.used == BLOCK {
                self.block();
            }
            let i = self.used;
            *f = self.limiter.run([f[0] + self.out[0][i], f[1] + self.out[1][i]]);
            self.used += 1;
        }
    }

    fn each(&mut self, out: &mut [f32], put: impl Fn(&mut f32, f32)) {
        for f in out.as_chunks_mut::<2>().0 {
            if self.used == BLOCK {
                self.block();
            }
            let i = self.used;
            let v = self.limiter.run([self.out[0][i], self.out[1][i]]);
            put(&mut f[0], v[0]);
            put(&mut f[1], v[1]);
            self.used += 1;
        }
    }

    /// Number of sounds playing now, without weather.
    pub fn playing(&self) -> usize {
        self.players.iter().filter(|p| p.on).count() + self.purrs.iter().filter(|p| p.on).count()
    }

    fn listen(&mut self, m: Message) {
        let known = |c: u16, b: &Bank| (c as usize) < b.clips.len();
        match m {
            Message::Call { from, spot, call } => {
                if !known(call.clip, &self.bank) || call.part[0] >= call.part[1] {
                    return;
                }
                // Keep a few players free: the least audible one steps out in time.
                if self.players.iter().filter(|p| p.on && !p.hush).count() > PLAYERS - 5 {
                    let worth = |p: &Player| p.placer.near() * (0.2 + p.call.weight) * p.call.gain;
                    let quiet = self.players.iter_mut().filter(|p| p.on && !p.hush && p.wait <= 0.0);
                    if let Some(p) = quiet.min_by(|a, b| worth(a).total_cmp(&worth(b))) {
                        p.hush = true;
                    }
                }
                if let Some(p) = self.players.iter_mut().find(|p| !p.on) {
                    p.begin(&self.bank.clips, from, spot, call, self.sr);
                }
            }
            Message::Move { from, spot } => {
                self.players.iter_mut().filter(|p| p.on && p.from == from).for_each(|p| p.spot = spot);
                self.purrs.iter_mut().filter(|p| p.on && p.from == from).for_each(|p| p.spot = spot);
            }
            Message::Hush { from } => {
                self.players.iter_mut().filter(|p| p.on && p.from == from).for_each(|p| p.hush = true);
            }
            Message::Purr { from, spot, clip, level, speed, tone } => {
                if !known(clip, &self.bank) {
                    return;
                }
                if let Some(p) = self.purrs.iter_mut().find(|p| p.on && p.from == from) {
                    (p.goal, p.spot, p.speed, p.tone) = (level, spot, speed, tone);
                } else if level > 0.0
                    && let Some(p) = self.purrs.iter_mut().find(|p| !p.on)
                {
                    let clip = clip as usize;
                    (p.on, p.from, p.spot, p.clip) = (true, from, spot, clip);
                    (p.level, p.goal, p.speed, p.tone) = (0.0, level, speed, tone);
                    p.placer = Placer::NEW;
                    p.source.begin(&self.bank.clips, |_| clip, RATE / self.sr, 0.12 * self.sr, &mut self.rng);
                }
            }
            Message::Listen { at, look, inside } => self.me = Listener { at, look, inside },
            Message::Bed { bed, level } => {
                let (sr, bank) = (self.sr, &self.bank);
                if let Some(w) = self.weather.get_mut(bed as usize).filter(|w| !w.first.is_empty()) {
                    if w.level < 1e-4 && level > 0.0 {
                        for s in &mut w.sides {
                            let f = &w.first;
                            s.begin(&bank.clips, |r| f[r.next() as usize % f.len()], RATE / sr, 1.2 * sr, &mut self.rng);
                        }
                    }
                    w.goal = level;
                }
            }
        }
    }

    fn block(&mut self) {
        while let Some(m) = self.inbox.take() {
            self.listen(m);
        }
        let sr = self.sr;
        let clips = &self.bank.clips;
        let mut out = [[0.0; BLOCK]; 2];
        let mut echo = [0.0; BLOCK];
        let mut need: f32 = 0.0;
        for p in self.players.iter_mut().filter(|p| p.on) {
            let mut x = [0.0; BLOCK];
            p.on = p.sound(clips, sr, &mut self.rng, &mut x);
            if p.wait > 0.0 {
                continue;
            }
            let h = hear(&self.me, &p.spot, p.reach);
            p.placer.run(&x, h, sr, &mut out, &mut echo);
            if !p.hush {
                need = need.max(p.call.weight * (h.near * 1.6).min(1.0));
            }
        }
        let per = |secs: f32| 1.0 - (-(BLOCK as f32) / (secs * sr)).exp();
        for p in self.purrs.iter_mut().filter(|p| p.on) {
            let from = p.level;
            p.level += (p.goal - p.level) * per(if p.goal > p.level { 0.9 } else { 0.45 });
            // A purr that deepens gets louder, slower and fuller.
            let rate = RATE / sr * p.speed * (1.05 - 0.09 * p.level);
            p.low.set(900.0 + 5000.0 * p.level, sr);
            p.bass.set(170.0, sr);
            let (b, t) = (1.6 * p.level, 10f32.powf(p.tone / 20.0));
            let loud = |l: f32| l.max(0.0).powf(0.8) * 0.9;
            let (g0, g1) = (loud(from), loud(p.level));
            let clip = p.clip;
            let mut x = [0.0; BLOCK];
            for (i, o) in x.iter_mut().enumerate() {
                let v = p.source.next(clips, |_| clip, rate, 0.12 * sr, &mut self.rng);
                let v = p.low.run(v);
                let d = p.bass.run(v);
                *o = (d * (1.0 + b) + (v - d) * t) * (g0 + (g1 - g0) * i as f32 / BLOCK as f32);
            }
            p.placer.run(&x, hear(&self.me, &p.spot, reach(&clips[p.clip])), sr, &mut out, &mut echo);
            p.on = p.goal > 0.0 || p.level > 0.002;
        }
        self.inside += (self.me.inside.clamp(0.0, 1.0) - self.inside) * per(0.25);
        self.duck += (need - self.duck) * per(if need > self.duck { 0.03 } else { 0.35 });
        for w in self.weather.iter_mut().filter(|w| w.goal > 0.0 || w.level > 1e-4) {
            let from = w.level;
            w.level += (w.goal - w.level) * per(1.5);
            let shut = self.inside;
            let g = (1.0 - 0.75 * shut) * (1.0 - 0.35 * self.duck) * 0.5;
            for e in 0..2 {
                w.low[e].set(16_000.0 * 0.05f32.powf(shut), sr);
                for (i, o) in out[e].iter_mut().enumerate() {
                    let f = &w.first;
                    let pick = |r: &mut Rng| f[r.next() as usize % f.len()];
                    let v = w.sides[e].next(clips, pick, RATE / sr, 1.2 * sr, &mut self.rng);
                    let l = from + (w.level - from) * i as f32 / BLOCK as f32;
                    *o += w.low[e].run(v) * l * g;
                }
            }
        }
        self.echo.inside = self.inside;
        self.echo.run(&echo, &mut out, sr);
        self.inbox.set_duck(self.duck);
        self.out = out;
        self.used = 0;
    }
}
