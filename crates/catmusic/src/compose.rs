//! The composer: decides song, section, chords and every note, one bar ahead
//! of the synthesiser. Plain numbers in fixed arrays, no allocation.

use crate::motif::Motif;
use crate::rng::Rng;
use crate::state::{State, Stinger, Style};
use crate::theory::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inst {
    Kick,
    Snare,
    Clap,
    Tom,
    HatClosed,
    HatOpen,
    Ride,
    Crash,
    Bass,
    Pad,
    Arp,
    Stab,
    Clean,
    GuitarL,
    GuitarR,
    Lead,
    Bell,
    Pulse,
    Riser,
    /// Stingers have a voice of their own so that they are never masked.
    Comment,
}

/// Groups of instruments that fade in and out together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Layer {
    Beat,
    Hats,
    Bass,
    Pad,
    Arp,
    Stab,
    Clean,
    GuitarL,
    GuitarR,
    Lead,
    Bell,
    Danger,
    Comment,
}
pub const LAYERS: usize = 13;

impl Layer {
    pub const ALL: [Layer; LAYERS] = [
        Layer::Beat,
        Layer::Hats,
        Layer::Bass,
        Layer::Pad,
        Layer::Arp,
        Layer::Stab,
        Layer::Clean,
        Layer::GuitarL,
        Layer::GuitarR,
        Layer::Lead,
        Layer::Bell,
        Layer::Danger,
        Layer::Comment,
    ];
}

impl Inst {
    pub fn layer(self) -> Layer {
        match self {
            Inst::Kick | Inst::Snare | Inst::Clap | Inst::Tom | Inst::Crash => Layer::Beat,
            Inst::HatClosed | Inst::HatOpen | Inst::Ride => Layer::Hats,
            Inst::Bass => Layer::Bass,
            Inst::Pad => Layer::Pad,
            Inst::Arp => Layer::Arp,
            Inst::Stab => Layer::Stab,
            Inst::Clean => Layer::Clean,
            Inst::GuitarL => Layer::GuitarL,
            Inst::GuitarR => Layer::GuitarR,
            Inst::Lead => Layer::Lead,
            Inst::Bell => Layer::Bell,
            Inst::Pulse | Inst::Riser => Layer::Danger,
            Inst::Comment => Layer::Comment,
        }
    }
}

/// Palm-muted string.
pub const MUTE: u8 = 1;
/// Slide from the previous note instead of a new attack.
pub const GLIDE: u8 = 2;
/// Sung by the meow synth.
pub const MEOW: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// Written position in quarter notes from the start of the bar.
    pub beat: f32,
    /// Human error in milliseconds, added to the written position.
    pub off_ms: f32,
    /// Length in quarter notes.
    pub dur: f32,
    pub inst: Inst,
    /// MIDI note number. For drums, the pitch of toms; otherwise unused.
    pub key: i32,
    /// 0..1
    pub vel: f32,
    pub flags: u8,
}

pub const MAX_EVENTS: usize = 256;

#[derive(Clone)]
pub struct Events {
    list: [Event; MAX_EVENTS],
    len: usize,
}

impl Events {
    pub fn new() -> Self {
        let e = Event { beat: 0.0, off_ms: 0.0, dur: 0.0, inst: Inst::Kick, key: 0, vel: 0.0, flags: 0 };
        Events { list: [e; MAX_EVENTS], len: 0 }
    }
    pub fn clear(&mut self) {
        self.len = 0;
    }
    fn push(&mut self, e: Event) {
        if self.len < MAX_EVENTS {
            self.list[self.len] = e;
            self.len += 1;
        }
    }
    /// In playing order.
    fn sort(&mut self, tempo: f32) {
        let ms = 60_000.0 / tempo;
        let t = |e: &Event| e.beat * ms + e.off_ms;
        self.list[..self.len].sort_unstable_by(|a, b| t(a).total_cmp(&t(b)));
    }
    pub fn as_slice(&self) -> &[Event] {
        &self.list[..self.len]
    }
}

impl Default for Events {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Intro,
    /// Hardly any energy: chords, bells, air.
    Drift,
    Verse,
    Pre,
    Chorus,
    Bridge,
    Chase,
    Outro,
    /// One bar that leads into a song of another style.
    Turn,
}

impl Section {
    fn bars(self) -> u32 {
        match self {
            Section::Intro | Section::Pre | Section::Outro => 4,
            Section::Turn => 1,
            _ => 8,
        }
    }
}

/// One composed bar of 4/4.
#[derive(Clone)]
pub struct Bar {
    pub events: Events,
    pub tempo: f32,
    /// Pitch class of the key, 0 = C.
    pub tonic: i32,
    pub mode: Mode,
    pub style: Style,
    pub section: Section,
    /// Bar number inside the section and the section's length.
    pub index: u32,
    pub of: u32,
    pub song: u32,
    /// Chord of each half of the bar.
    pub chords: [Chord; 2],
    pub energy: f32,
    /// Where each layer's volume should be by the end of this bar.
    pub layers: [f32; LAYERS],
    /// Sound choices of this song, 0..3.
    pub patch: u8,
}

const fn pat(s: &str) -> u16 {
    let b = s.as_bytes();
    let mut m = 0u16;
    let mut i = 0;
    while i < 16 {
        if b[i] == b'x' {
            m |= 1 << i;
        }
        i += 1;
    }
    m
}

fn hit(p: u16, i: usize) -> bool {
    p >> i & 1 == 1
}

// Kick patterns. Between one and three syncopated hits: enough to pull,
// not enough to lose the beat.
const ROCK_KICK: [u16; 5] = [
    pat("x.......x.x....."),
    pat("x.....x.x......."),
    pat("x..x....x.x....."),
    pat("x.x.....x.....x."),
    pat("x......xx.x....."),
];
const ROCK_KICK_BIG: [u16; 3] = [pat("x.x...x.x.x...x."), pat("x.....x.x.x..x.."), pat("x.x..x..x.x....."),];
const WAVE_KICK: [u16; 4] = [
    pat("x.......x......."),
    pat("x.....x.x......."),
    pat("x...x...x...x..."),
    pat("x.........x....."),
];
const POP_KICK: [u16; 4] = [
    pat("x...x...x...x..."),
    pat("x..x..x...x....."),
    pat("x.....x...x....."),
    pat("x..x....x..x...."),
];
const FOUR: u16 = pat("x...x...x...x...");
const BACKBEAT: u16 = pat("....x.......x...");

// Rhythm guitar.
const CHUG: [u16; 4] =
    [pat("x.x.x.x.x.x.x.x."), pat("x.xxx.xxx.xxx.xx"), pat("x.x.x.xx.xx.x.x."), pat("x..x..x.x..x..x.")];
const STRUM: [u16; 4] =
    [pat("x.....x...x....."), pat("x..x..x.x..x..x."), pat("x.......x.....x."), pat("x...x.x...x.x...")];
const FUNK: [u16; 3] = [pat("..x..x...xx..x.."), pat("..x...x...x..xx."), pat("...x..x....x..x.")];

/// Everything that is decided once per song.
#[derive(Clone)]
struct Song {
    number: u32,
    style: Style,
    tempo: f32,
    tonic: i32,
    mode: Mode,
    verse: [u8; 4],
    pre: [u8; 4],
    chorus: [u8; 4],
    bridge: [u8; 4],
    colour: Colour,
    /// The tune of the chorus: the song's own, or someone's leitmotif.
    hook: Motif,
    own: Motif,
    tune: Motif,
    kick: u16,
    kick_big: u16,
    chug: u16,
    strum: u16,
    funk: u16,
    bass: u8,
    arp: u8,
    patch: u8,
    swing: f32,
    lift: bool,
}

const POP_LOOPS: [[u8; 4]; 6] = [[0, 4, 5, 3], [5, 3, 0, 4], [0, 5, 3, 4], [0, 3, 5, 4], [3, 0, 4, 5], [0, 3, 0, 4]];
const ROCK_LOOPS: [[u8; 4]; 5] =
    [[0, 3, 4, 3], [0, FLAT_SEVEN, 3, 0], [0, 3, 0, 4], [0, 4, 3, 3], [0, FLAT_SEVEN, 3, 3]];
const MIXO_LOOPS: [[u8; 4]; 4] = [[0, 6, 3, 0], [0, 6, 3, 3], [0, 3, 6, 3], [0, 0, 6, 3]];
const MINOR_LOOPS: [[u8; 4]; 6] = [[0, 5, 2, 6], [0, 6, 5, 6], [5, 6, 0, 0], [0, 5, 3, 6], [0, 2, 6, 3], [5, 6, 0, 2]];
const DORIAN_LOOPS: [[u8; 4]; 3] = [[0, 3, 0, 6], [0, 6, 3, 3], [0, 3, 6, 3]];

impl Song {
    fn compose(number: u32, seed: u64, st: &State, prev: Option<(i32, Mode)>) -> Song {
        // The district picks the family of songs, the number picks the song.
        let mut rng = Rng::new(seed ^ (st.district.id as u64) << 40 ^ (st.style as u64) << 52 ^ (number as u64) << 20);
        let style = st.style;
        let bright = st.mood - st.night * 0.3 + rng.bi() * 0.35;
        let mode = match style {
            Style::Rock if bright > 0.35 => rng.pick(&[Mode::Ionian, Mode::Mixolydian]),
            Style::Rock if bright > -0.2 => rng.pick(&[Mode::Mixolydian, Mode::Dorian, Mode::Aeolian]),
            Style::Rock => Mode::Aeolian,
            Style::Synthwave if bright > 0.6 => Mode::Ionian,
            Style::Synthwave => rng.pick(&[Mode::Aeolian, Mode::Aeolian, Mode::Dorian]),
            Style::Pop if bright > -0.15 => Mode::Ionian,
            Style::Pop => Mode::Aeolian,
        };
        // Keys that sit well on a guitar neck; otherwise a near neighbour of
        // the previous key, so that songs join without a jolt.
        let tonic = match prev {
            Some((t, _)) => (t + rng.pick(&[0, 5, 7, 2, 10])).rem_euclid(12),
            None => rng.pick(&[4, 9, 2, 7, 5, 0]),
        };
        let (lo, hi) = match style {
            Style::Rock => (112.0, 146.0),
            Style::Synthwave => (86.0, 116.0),
            Style::Pop => (102.0, 124.0),
        };
        let place = (rng.unit() * 0.7 + st.intensity * 0.45 - st.night * 0.15).clamp(0.0, 1.0);
        let tempo = (lo + (hi - lo) * place).round();

        let chorus = match (style, mode) {
            (Style::Rock, Mode::Ionian) => rng.pick(&ROCK_LOOPS),
            (_, Mode::Ionian) => rng.pick(&POP_LOOPS),
            (_, Mode::Mixolydian) => rng.pick(&MIXO_LOOPS),
            (_, Mode::Dorian) => rng.pick(&DORIAN_LOOPS),
            _ => rng.pick(&MINOR_LOOPS),
        };
        // Verses wander more than choruses: of a few walks keep the one about
        // one bit more surprising than the chorus.
        let aim = surprise(&chorus) + 0.8;
        let mut verse = chorus;
        let mut miss = f32::MAX;
        for _ in 0..12 {
            let p = walk(mode, &mut rng);
            let d = surprise(&p) - aim;
            // Falling short is worse than overshooting.
            let m = if d < -0.5 { -d * 4.0 } else { d.abs() };
            if m < miss && p != chorus {
                miss = m;
                verse = p;
            }
        }
        let minor = mode.is_minor();
        let pre = match mode {
            Mode::Ionian => rng.pick(&[[1, 3, 4, 4], [3, 4, 5, 4], [5, 3, 1, 4]]),
            Mode::Mixolydian => rng.pick(&[[3, 3, 6, 6], [1, 3, 6, 6]]),
            _ => rng.pick(&[[3, 5, 6, 6], [5, 5, 3, MAJOR_FIVE], [3, 3, MAJOR_FIVE, MAJOR_FIVE]]),
        };
        let pre = pre.map(|d| if usable(mode, d) { d } else { 3 });
        let bridge = if minor {
            rng.pick(&[[3, 3, 6, 6], [5, 5, 6, 6], [3, 6, 2, MAJOR_FIVE]])
        } else {
            rng.pick(&[[5, 5, 3, 3], [3, MINOR_FOUR, 0, 4], [5, 4, 3, 3]])
        };
        let bridge = bridge.map(|d| if usable(mode, d) { d } else { 3 });

        let own = Motif::compose(&mut rng, 0.75);
        let (kicks, big): (&[u16], &[u16]) = match style {
            Style::Rock => (&ROCK_KICK, &ROCK_KICK_BIG),
            Style::Synthwave => (&WAVE_KICK, &[FOUR]),
            Style::Pop => (&POP_KICK, &[FOUR]),
        };
        Song {
            number,
            style,
            tempo,
            tonic,
            mode,
            verse,
            pre,
            chorus,
            bridge,
            colour: match style {
                Style::Rock => Colour::Triad,
                Style::Synthwave => rng.pick(&[Colour::Seventh, Colour::Triad, Colour::Sus2]),
                Style::Pop => rng.pick(&[Colour::Add9, Colour::Triad, Colour::Seventh]),
            },
            hook: own,
            own,
            tune: Motif::compose(&mut rng, 0.4),
            kick: rng.pick(kicks),
            kick_big: rng.pick(big),
            chug: rng.pick(&CHUG),
            strum: rng.pick(&STRUM),
            funk: rng.pick(&FUNK),
            bass: rng.below(3) as u8,
            arp: rng.below(4) as u8,
            patch: rng.below(3) as u8,
            swing: if style == Style::Pop && rng.chance(0.4) { 0.08 } else { 0.0 },
            lift: style == Style::Pop && rng.chance(0.7),
        }
    }
}

const PAD_LO: i32 = 50;
const PAD_HI: i32 = 77;

/// How many tunes can be taught.
pub const TUNES: usize = 32;

pub struct Composer {
    seed: u64,
    tunes: [(u32, Motif); TUNES],
    rng: Rng,
    song: Option<Song>,
    section: Section,
    bar: u32,
    choruses: u32,
    start_intensity: f32,
    lifted: i32,
    voicing: [i32; VOICES],
    last_lead: i32,
    out: Bar,
}

fn smooth(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Composer {
    pub fn new(seed: u64) -> Self {
        let silent = Chord::new(Mode::Ionian, 0, Colour::Triad);
        Composer {
            seed,
            tunes: [(0, Motif::from_steps(&[])); TUNES],
            rng: Rng::new(seed ^ 0x5EED),
            song: None,
            section: Section::Intro,
            bar: 0,
            choruses: 0,
            start_intensity: 0.0,
            lifted: 0,
            voicing: [55, 60, 64, 67],
            last_lead: 72,
            out: Bar {
                events: Events::new(),
                tempo: 100.0,
                tonic: 0,
                mode: Mode::Ionian,
                style: Style::Pop,
                section: Section::Intro,
                index: 0,
                of: 4,
                song: 0,
                chords: [silent; 2],
                energy: 0.0,
                layers: [0.0; LAYERS],
                patch: 0,
            },
        }
    }

    pub fn current(&self) -> &Bar {
        &self.out
    }

    /// Gives an id a hand-written tune in place of its generated one. False if
    /// the id is 0, the tune is empty or all places are taken.
    pub fn teach(&mut self, id: u32, tune: Motif) -> bool {
        let slot = self.tunes.iter_mut().find(|t| t.0 == id || t.0 == 0);
        match slot {
            Some(s) if id != 0 && tune.len > 0 => {
                *s = (id, tune);
                true
            }
            _ => false,
        }
    }

    fn tune_of(&self, id: u32) -> Motif {
        self.tunes.iter().find(|t| t.0 == id).map_or_else(|| Motif::for_id(id), |t| t.1)
    }

    fn enter(&mut self, s: Section, st: &State) {
        // A new section may belong to someone else.
        let theirs = (st.leitmotif != 0).then(|| self.tune_of(st.leitmotif));
        if let Some(song) = &mut self.song {
            song.hook = theirs.unwrap_or(song.own);
        }
        self.section = s;
        self.bar = 0;
        self.start_intensity = st.intensity;
        if s == Section::Chorus {
            self.choruses += 1;
        }
    }

    fn new_song(&mut self, st: &State) {
        let (number, prev) = match &self.song {
            Some(s) => (s.number + 1, Some((s.tonic + self.lifted, s.mode))),
            None => (0, None),
        };
        self.song = Some(Song::compose(number, self.seed, st, prev));
        self.choruses = 0;
        self.lifted = 0;
        let first = if st.intensity > 0.75 { Section::Pre } else { Section::Intro };
        self.enter(first, st);
    }

    /// Picks up where the last bar ended and reacts to the game.
    fn advance(&mut self, st: &State) {
        let Some(song) = &self.song else {
            self.new_song(st);
            return;
        };
        if self.section == Section::Turn {
            self.new_song(st);
            return;
        }
        if song.style != st.style {
            self.enter(Section::Turn, st);
            return;
        }
        self.bar += 1;
        let done = self.bar >= self.section.bars();
        // Being hunted cannot wait for the end of the verse.
        if st.danger > 0.65 && self.section != Section::Chase {
            self.enter(Section::Chase, st);
            return;
        }
        if self.section == Section::Chase {
            if st.danger < 0.45 && self.bar.is_multiple_of(4) {
                self.enter(if st.intensity > 0.6 { Section::Chorus } else { Section::Verse }, st);
            } else if done {
                self.bar = 0;
            }
            return;
        }
        if self.bar.is_multiple_of(4) && !done {
            let d = st.intensity - self.start_intensity;
            if d > 0.3 && matches!(self.section, Section::Verse | Section::Drift) {
                self.enter(Section::Pre, st);
                return;
            }
            if d < -0.3 && self.section == Section::Chorus {
                self.enter(if st.intensity < 0.18 { Section::Drift } else { Section::Verse }, st);
                return;
            }
        }
        if !done {
            return;
        }
        let next = match self.section {
            Section::Outro => {
                self.new_song(st);
                return;
            }
            Section::Pre => Section::Chorus,
            Section::Bridge => {
                if song.lift && self.lifted == 0 {
                    self.lifted = 2; // the shameless key change
                }
                Section::Chorus
            }
            Section::Chorus if self.choruses >= 3 => Section::Outro,
            _ if st.intensity < 0.18 => Section::Drift,
            Section::Chorus if self.choruses == 2 => Section::Bridge,
            Section::Verse if st.intensity > 0.3 => Section::Pre,
            _ => Section::Verse,
        };
        self.enter(next, st);
    }

    /// Composes the next bar.
    pub fn next_bar(&mut self, st: &State) -> &Bar {
        self.advance(st);
        let song = self.song.clone().expect("advance always leaves a song");
        // Bars differ in their small choices, songs repeat in their large ones.
        let mut w = Writer {
            rng: Rng::new(self.rng.next() as u64),
            style: song.style,
            events: Events::new(),
        };

        let chase = self.section == Section::Chase;
        // A chase darkens the key but keeps its home note.
        let mode = match (chase, song.mode.is_minor()) {
            (false, _) => song.mode,
            (true, true) => Mode::Phrygian,
            (true, false) => Mode::Aeolian,
        };
        let tonic = (song.tonic + self.lifted).rem_euclid(12);
        let prog = match self.section {
            Section::Chorus | Section::Outro | Section::Turn => song.chorus,
            Section::Pre => song.pre,
            Section::Bridge => song.bridge,
            Section::Chase if mode == Mode::Phrygian => [0, 0, 1, 0],
            Section::Chase => [0, 0, 5, 6],
            Section::Intro if song.number.is_multiple_of(2) => song.chorus,
            _ => song.verse,
        };
        let i = (self.bar % 4) as usize;
        let of = self.section.bars();
        let last = self.bar + 1 == of;
        let colour = if chase { Colour::Triad } else { song.colour };
        let fit = |c: Colour, d: u8| {
            // A flat ninth is not a colour, it is an accident.
            let ch = Chord::new(mode, d, c);
            if matches!(c, Colour::Add9 | Colour::Sus2) && ch.tones[..ch.n].contains(&1) {
                Chord::new(mode, d, Colour::Triad)
            } else {
                ch
            }
        };
        let first = fit(colour, prog[i]);
        let next = fit(colour, prog[(i + 1) % 4]);
        // Now and then the next chord arrives half a bar early.
        let push = song.style == Style::Rock && i == 3 && song.patch == 1 && !last && prog[3] == prog[2];
        let chords = [first, if push { next } else { first }];

        let bias = match self.section {
            Section::Intro => -0.18,
            Section::Drift => -0.2,
            Section::Verse => -0.08,
            Section::Pre => 0.04 + 0.03 * self.bar as f32,
            Section::Chorus => 0.16,
            Section::Bridge => -0.12,
            Section::Chase => 0.12,
            Section::Outro => -0.02 - 0.08 * self.bar as f32,
            Section::Turn => 0.0,
        };
        let drive = st.intensity.max(st.danger * 0.8);
        let energy = (drive * 0.88 + bias).clamp(0.0, 1.0);

        let b = &mut self.out;
        b.tempo = song.tempo;
        b.tonic = tonic;
        b.mode = mode;
        b.style = song.style;
        b.section = self.section;
        b.index = self.bar;
        b.of = of;
        b.song = song.number;
        b.chords = chords;
        b.energy = energy;
        b.patch = song.patch;
        b.layers = layers(song.style, self.section, energy, st);

        let cx = Cx { song: &song, section: self.section, bar: self.bar, last, energy, tonic, mode, chords, next, st };
        let on = |l: Layer| b.layers[l as usize] > 0.01;
        w.drums(&cx);
        w.bass(&cx);
        let voicing = w.pad(&cx, self.voicing);
        self.voicing = voicing[1];
        if on(Layer::Arp) {
            w.arp(&cx, &voicing);
        }
        if on(Layer::Stab) {
            w.stab(&cx, &voicing);
        }
        if on(Layer::Clean) {
            w.clean(&cx, &voicing);
        }
        if on(Layer::GuitarL) || on(Layer::GuitarR) {
            w.guitars(&cx);
        }
        if on(Layer::Lead) {
            self.last_lead = w.lead(&cx, self.last_lead);
        }
        if on(Layer::Bell) {
            w.bell(&cx);
        }
        w.danger(&cx);
        w.events.sort(song.tempo);
        b.events = w.events;
        &self.out
    }

    /// Writes a stinger that starts now, on beat `beat` of the current bar.
    pub fn stinger(&mut self, s: Stinger, beat: f32, st: &State, out: &mut Events) {
        out.clear();
        let b = &self.out;
        let ch = b.chords[(beat >= 2.0) as usize];
        let base = 72 + (b.tonic + ch.root).rem_euclid(12) - 12 * ((b.tonic + ch.root).rem_euclid(12) > 6) as i32;
        let third = ch.tones[1];
        let mut note = |beat: f32, dur: f32, key: i32, vel: f32, flags: u8| {
            out.push(Event { beat, off_ms: 0.0, dur, inst: Inst::Comment, key, vel, flags });
        };
        match s {
            Stinger::Found => {
                for (i, t) in [0, third, 7, 12].iter().enumerate() {
                    note(i as f32 * 0.25, 0.5, base + t, 0.7, 0);
                }
            }
            Stinger::Victory => {
                let under = third - 12;
                for (at, dur, t, u) in [
                    (0.0, 0.33, 0, under),
                    (0.33, 0.33, 0, under),
                    (0.66, 0.34, 0, under),
                    (1.0, 1.0, 7, third),
                    (2.0, 2.0, 12, 7),
                ] {
                    note(at, dur, base + t, 0.9, 0);
                    note(at, dur, base + u, 0.6, 0);
                }
            }
            // The sad trombone, sung by a cat.
            Stinger::Fail => {
                let mut p = base + 7;
                for i in 0..4 {
                    let dur = if i == 3 { 2.0 } else { 0.5 };
                    note(i as f32 * 0.5, dur, p, 0.85, MEOW);
                    p = snap(p - 1, b.tonic, b.mode.mask(), -1);
                }
            }
            Stinger::Spotted => {
                // Root and fifth in two octaves, hard and short.
                for (at, dur) in [(0.0, 0.25), (0.5, 1.0)] {
                    for t in [-12, -5, 0, 7] {
                        note(at, dur, base + t, 1.0, 0);
                    }
                }
            }
            Stinger::Meow => note(0.0, 1.5, base + 7, 0.9, MEOW),
            Stinger::Leitmotif => {
                let m = self.tune_of(st.leitmotif);
                for n in m.steps() {
                    let p = degree(b.tonic, b.mode, 7 * 5 + n.step as i32) + 12;
                    let p = snap(p, b.tonic, b.mode.mask(), 0);
                    note(n.at as f32 / 4.0, n.len as f32 / 4.0, p, 0.8, 0);
                }
            }
        }
        out.sort(b.tempo);
    }
}

/// Pitch of a scale step counted from the lowest tonic above MIDI 0.
fn degree(tonic: i32, mode: Mode, step: i32) -> i32 {
    tonic + 12 * step.div_euclid(7) + mode.scale()[step.rem_euclid(7) as usize]
}

/// How loud each layer should be. Every layer has its own window of energy,
/// so turning intensity up brings them in one at a time.
fn layers(style: Style, section: Section, e: f32, st: &State) -> [f32; LAYERS] {
    let up = |a: f32| smooth(e, a, a + 0.12);
    let down = |a: f32| 1.0 - smooth(e, a, a + 0.15);
    let mut l = [0.0; LAYERS];
    let mut set = |k: Layer, v: f32| l[k as usize] = v;
    match style {
        Style::Rock => {
            set(Layer::Beat, up(0.18));
            set(Layer::Hats, up(0.12));
            set(Layer::Bass, up(0.08));
            set(Layer::Pad, down(0.3) * 0.9 + 0.35 * up(0.6));
            set(Layer::Clean, down(0.42));
            set(Layer::GuitarL, up(0.32));
            set(Layer::GuitarR, up(0.42));
            set(Layer::Lead, up(0.28));
            set(Layer::Bell, down(0.12) * 0.6);
        }
        Style::Synthwave => {
            set(Layer::Beat, up(0.2));
            set(Layer::Hats, up(0.3));
            set(Layer::Bass, up(0.1));
            set(Layer::Pad, 1.0 - 0.25 * up(0.6));
            set(Layer::Arp, up(0.06));
            set(Layer::Stab, up(0.6));
            set(Layer::Lead, up(0.26));
            set(Layer::Bell, down(0.25));
        }
        Style::Pop => {
            set(Layer::Beat, up(0.16));
            set(Layer::Hats, up(0.26));
            set(Layer::Bass, up(0.12));
            set(Layer::Pad, 0.8 - 0.2 * up(0.6));
            set(Layer::Arp, up(0.05));
            set(Layer::Stab, up(0.5));
            set(Layer::Clean, up(0.36));
            set(Layer::Lead, up(0.22));
            set(Layer::Bell, down(0.3) + 0.5 * up(0.62));
        }
    }
    match section {
        Section::Drift => {
            set(Layer::Beat, 0.0);
            set(Layer::Hats, 0.0);
            set(Layer::Lead, 0.0);
        }
        Section::Intro => set(Layer::Lead, 0.0),
        Section::Chase => {
            set(Layer::Clean, 0.0);
            set(Layer::Bell, 0.0);
            set(Layer::Hats, 1.0);
            set(Layer::Lead, 0.0);
        }
        Section::Turn => {
            for k in [Layer::Pad, Layer::Arp, Layer::Stab, Layer::Clean, Layer::Lead, Layer::Bell] {
                set(k, 0.0);
            }
        }
        _ => {}
    }
    set(Layer::Danger, smooth(st.danger, 0.2, 0.7).max((section == Section::Pre) as u8 as f32));
    set(Layer::Comment, 1.0);
    l
}

struct Cx<'a> {
    song: &'a Song,
    section: Section,
    bar: u32,
    last: bool,
    energy: f32,
    tonic: i32,
    mode: Mode,
    chords: [Chord; 2],
    /// First chord of the next bar.
    next: Chord,
    st: &'a State,
}

impl Cx<'_> {
    fn chord(&self, step: usize) -> &Chord {
        &self.chords[(step >= 8) as usize]
    }
    /// The chord's root placed in the octave starting at `lo`.
    fn root(&self, c: &Chord, lo: i32) -> i32 {
        lo + (self.tonic + c.root - lo).rem_euclid(12)
    }
}

struct Writer {
    rng: Rng,
    style: Style,
    events: Events,
}

impl Writer {
    /// Bell-shaped human error, never more than three spreads.
    fn human(&mut self, inst: Inst) -> f32 {
        let machine = self.style == Style::Synthwave;
        // Spreads in milliseconds: tight, below what listeners notice, and
        // centred on the grid (no fixed push or drag of the snare).
        let sd = match inst {
            Inst::Arp | Inst::Pulse | Inst::Riser | Inst::Pad => 0.0,
            Inst::Kick | Inst::Snare | Inst::Clap | Inst::Crash if machine => 0.0,
            Inst::Kick | Inst::Snare | Inst::Clap | Inst::Crash => 2.5,
            Inst::HatClosed | Inst::HatOpen | Inst::Ride | Inst::Tom => 3.5,
            Inst::Bass if machine => 0.0,
            Inst::Bass => 4.0,
            Inst::GuitarL | Inst::GuitarR => 5.0,
            Inst::Clean | Inst::Stab => 4.0,
            _ => 6.0,
        };
        (self.rng.bi() + self.rng.bi() + self.rng.bi()) * sd
    }

    fn add(&mut self, inst: Inst, step: f32, dur: f32, key: i32, vel: f32, flags: u8) {
        let off_ms = self.human(inst);
        let vel = (vel * (1.0 + self.rng.bi() * 0.06)).clamp(0.02, 1.0);
        self.events.push(Event { beat: step / 4.0, off_ms, dur: dur / 4.0, inst, key, vel, flags });
    }

    fn swing(&self, cx: &Cx, i: usize) -> f32 {
        i as f32 + if i % 2 == 1 { cx.song.swing * 2.0 } else { 0.0 }
    }

    fn drums(&mut self, cx: &Cx) {
        let e = cx.energy;
        let s = cx.section;
        if s == Section::Drift {
            return;
        }
        let v = 0.62 + 0.38 * e;
        let big = matches!(s, Section::Chorus | Section::Chase);
        let half = s == Section::Bridge && self.style != Style::Pop;
        let kick = match s {
            Section::Chase if self.style == Style::Rock => pat("x.x.x.x.x.x.x.x."),
            Section::Chase => FOUR,
            Section::Bridge => pat("x.........x....."),
            Section::Intro if e < 0.4 => pat("x.......x......."),
            Section::Chorus => cx.song.kick_big,
            _ => cx.song.kick,
        };
        // The end of a phrase: a small fill, or a large one before a change.
        let fill = cx.last || s == Section::Turn;
        let small = !fill && cx.bar % 4 == 3 && self.rng.chance(0.6);
        let cut = if fill { 8 } else if small { 14 } else { 16 };
        let build = s == Section::Pre && cx.bar >= 2;

        if cx.bar == 0 && !matches!(s, Section::Intro | Section::Turn | Section::Bridge) {
            self.add(Inst::Crash, 0.0, 8.0, 0, v, 0);
        } else if big && cx.bar == 4 {
            self.add(Inst::Crash, 0.0, 8.0, 0, v * 0.8, 0);
        }
        for i in 0..cut {
            let at = self.swing(cx, i);
            if hit(kick, i) {
                self.add(Inst::Kick, at, 1.0, 0, v * if i % 4 == 0 { 1.0 } else { 0.88 }, 0);
            }
            let snare = if half { i == 8 } else { hit(BACKBEAT, i) };
            if snare && !build {
                self.add(Inst::Snare, at, 1.0, 0, v, 0);
                if self.style == Style::Pop && e > 0.3 {
                    self.add(Inst::Clap, at, 1.0, 0, v * 0.9, 0);
                }
            }
            if build {
                // Eighths, then sixteenths, getting louder.
                let every = if cx.bar == 3 { 1 } else { 2 };
                if i % every == 0 {
                    let up = (cx.bar - 2) as f32 * 0.5 + i as f32 / 32.0;
                    self.add(Inst::Snare, at, 1.0, 0, 0.3 + 0.6 * up * v, 0);
                }
            }
            // Ghost notes: quiet snare touches that fill the gaps.
            if self.style == Style::Rock && !half && e > 0.45 && matches!(i, 7 | 9 | 15) && self.rng.chance(0.35) {
                self.add(Inst::Snare, at, 1.0, 0, 0.16, 0);
            }
        }
        self.hats(cx, cut, big);
        if fill {
            self.fill(cx, 8, v);
        } else if small {
            self.fill(cx, 14, v * 0.9);
        }
    }

    fn hats(&mut self, cx: &Cx, cut: usize, big: bool) {
        let e = cx.energy;
        let v = 0.45 + 0.35 * e;
        let every = match self.style {
            Style::Rock => if e < 0.3 { 4 } else { 2 },
            Style::Synthwave => if e < 0.4 { 4 } else if e > 0.7 { 1 } else { 2 },
            Style::Pop => if e > 0.62 { 1 } else { 2 },
        };
        let every = if cx.section == Section::Chase { 1 } else { every };
        for i in (0..cut).step_by(every) {
            let at = self.swing(cx, i);
            let accent = if i % 4 == 0 { 1.0 } else if i % 2 == 0 { 0.8 } else { 0.55 };
            let offbeat = i % 4 == 2;
            if self.style == Style::Rock && big {
                self.add(Inst::Ride, at, 1.0, 0, v * accent, 0);
            } else if offbeat && self.style != Style::Rock && e > 0.45 {
                self.add(Inst::HatOpen, at, 1.4, 0, v * 0.9, 0);
            } else if self.style == Style::Rock && i == 14 && e > 0.5 {
                self.add(Inst::HatOpen, at, 1.8, 0, v, 0);
            } else {
                self.add(Inst::HatClosed, at, 0.5, 0, v * accent, 0);
            }
        }
    }

    fn fill(&mut self, cx: &Cx, from: usize, v: f32) {
        let toms = [57, 52, 47, 43];
        let sixteenths = cx.energy > 0.45;
        for i in from..16 {
            if !sixteenths && i % 2 == 1 {
                continue;
            }
            let at = self.swing(cx, i);
            let k = (i - from) * 4 / (16 - from);
            let up = 0.7 + 0.3 * (i - from) as f32 / (16 - from) as f32;
            if k == 0 && from == 8 {
                self.add(Inst::Snare, at, 1.0, 0, v * up, 0);
            } else if i % 4 != 3 || self.rng.chance(0.6) {
                self.add(Inst::Tom, at, 2.0, toms[k.min(3)], v * up, 0);
            }
            if i % 4 == 0 {
                self.add(Inst::Kick, at, 1.0, 0, v * 0.8, 0);
            }
        }
    }

    fn bass(&mut self, cx: &Cx) {
        let lo = 28;
        let v = 0.7 + 0.25 * cx.energy;
        let next = cx.root(&cx.next, lo);
        if cx.section == Section::Drift || cx.energy < 0.2 {
            let r = cx.root(&cx.chords[0], lo);
            self.add(Inst::Bass, 0.0, 15.5, r, v * 0.8, 0);
            return;
        }
        let busy = matches!(cx.section, Section::Chorus | Section::Chase | Section::Pre);
        let walk_up = |r: i32| {
            // A scale tone between here and the next root.
            let toward = if next > r { next - 1 } else { next + 1 };
            snap(toward, cx.tonic, cx.mode.mask(), r - next)
        };
        match (self.style, cx.song.bass) {
            (Style::Rock, kind) => {
                let steady = busy || kind == 0;
                for i in 0..16usize {
                    let play = if steady { i % 2 == 0 } else { hit(cx.song.kick, i) || i == 14 };
                    if !play {
                        continue;
                    }
                    let r = cx.root(cx.chord(i), lo);
                    let k = if i == 14 && next != r {
                        walk_up(r)
                    } else if i == 10 && kind == 2 && busy {
                        r + 7
                    } else {
                        r
                    };
                    let dur = if steady { 1.8 } else { 3.0 };
                    self.add(Inst::Bass, i as f32, dur, k, v * if i % 4 == 0 { 1.0 } else { 0.85 }, 0);
                }
            }
            (Style::Synthwave, kind) => {
                for i in 0..16usize {
                    let r = cx.root(cx.chord(i), lo);
                    let (play, k) = match kind {
                        0 => (i % 2 == 0, r + 12 * (i % 4 == 2) as i32),
                        1 => (i % 4 != 0 || i == 0, r + 12 * (i % 4 == 3) as i32),
                        _ => (i % 2 == 0 || busy, r),
                    };
                    if play {
                        let accent = if i % 4 == 0 { 1.0 } else { 0.8 };
                        self.add(Inst::Bass, i as f32, 0.9, k, v * accent, 0);
                    }
                }
            }
            (Style::Pop, kind) => {
                let p = match kind {
                    0 => pat("x..x..x...x..x.."),
                    1 => pat("x.....xx..x...x."),
                    _ => pat("..x...x...x...x."),
                };
                let p = if busy && kind != 2 { p | pat("x.......x.......") } else { p };
                for i in 0..16usize {
                    if !hit(p, i) {
                        continue;
                    }
                    let r = cx.root(cx.chord(i), lo);
                    let k = if i >= 14 && next != r {
                        walk_up(r)
                    } else if i == 7 || (i == 13 && self.rng.chance(0.5)) {
                        r + 12
                    } else {
                        r
                    };
                    let mut len = 1;
                    while i + len < 16 && !hit(p, i + len) {
                        len += 1;
                    }
                    let at = self.swing(cx, i);
                    self.add(Inst::Bass, at, len as f32 * 0.8, k, v, 0);
                }
            }
        }
    }

    /// Returns the voicing of each half of the bar.
    fn pad(&mut self, cx: &Cx, prev: [i32; VOICES]) -> [[i32; VOICES]; 2] {
        let split = cx.chords[0] != cx.chords[1];
        let v = voice_lead(&prev, cx.tonic, &cx.chords[0], PAD_LO, PAD_HI);
        let len = if split { 8.0 } else { 16.0 };
        for k in v {
            self.add(Inst::Pad, 0.0, len, k, 0.7, 0);
        }
        if split {
            let w = voice_lead(&v, cx.tonic, &cx.chords[1], PAD_LO, PAD_HI);
            for k in w {
                self.add(Inst::Pad, 8.0, 8.0, k, 0.7, 0);
            }
            return [v, w];
        }
        [v, v]
    }

    fn arp(&mut self, cx: &Cx, v: &[[i32; VOICES]; 2]) {
        let e = cx.energy;
        let seq: [usize; 8] = match cx.song.arp {
            0 => [0, 1, 2, 3, 4, 3, 2, 1],
            1 => [0, 2, 1, 3, 2, 4, 3, 1],
            2 => [4, 3, 2, 1, 0, 1, 2, 3],
            _ => [0, 4, 2, 4, 1, 4, 3, 4],
        };
        let sixteenths = self.style == Style::Synthwave && e > 0.3;
        // Pop plucks sit on a 3-3-2 pattern, twice a bar.
        let pop = pat("x..x..x.x..x..x.");
        let mut n = (cx.bar as usize % 2) * 4 * (cx.song.arp == 1) as usize;
        for i in 0..16usize {
            let play = if self.style == Style::Pop { hit(pop, i) } else { sixteenths || i % 2 == 0 };
            if !play {
                continue;
            }
            let v = v[i / 8];
            let k = seq[n % 8];
            n += 1;
            let key = if k == 4 { v[0] + 24 } else { v[k] + 12 };
            let accent = if i % 4 == 0 { 0.85 } else { 0.6 };
            let at = self.swing(cx, i);
            self.add(Inst::Arp, at, 0.8, key, accent * (0.75 + 0.25 * e), 0);
        }
    }

    fn stab(&mut self, cx: &Cx, v: &[[i32; VOICES]; 2]) {
        let p = match (self.style, cx.song.patch) {
            (Style::Pop, _) => pat("..x...x...x...x."),
            (_, 0) => pat("x.....x........."),
            (_, 1) => pat("x..x..x........."),
            _ => pat("..x..x....x....."),
        };
        for i in 0..16usize {
            if hit(p, i) {
                for k in &v[i / 8] {
                    let at = self.swing(cx, i);
                    self.add(Inst::Stab, at, 1.2, *k + 12 * (*k < 60) as i32, 0.7, 0);
                }
            }
        }
    }

    fn clean(&mut self, cx: &Cx, v: &[[i32; VOICES]; 2]) {
        if self.style == Style::Pop {
            // Muted funk strokes, high on the neck.
            for i in 0..16usize {
                if hit(cx.song.funk, i) {
                    let at = self.swing(cx, i);
                    let off = self.human(Inst::Clean);
                    for (n, k) in v[i / 8][1..].iter().enumerate() {
                        // One sweep of the hand across the strings.
                        let off_ms = off + n as f32 * 4.0;
                        let key = k + 12 * (*k < 60) as i32;
                        self.events.push(Event { beat: at / 4.0, off_ms, dur: 0.2, inst: Inst::Clean, key, vel: 0.6, flags: MUTE });
                    }
                }
            }
            return;
        }
        // Picked chord, let ring.
        let order = [0, 2, 1, 3, 2, 1, 3, 2];
        for (n, k) in order.iter().enumerate() {
            let soft = if n % 4 == 0 { 0.7 } else { 0.52 };
            self.add(Inst::Clean, n as f32 * 2.0, 6.0, v[n / 4][*k], soft, 0);
        }
    }

    fn guitars(&mut self, cx: &Cx) {
        let v = 0.72 + 0.28 * cx.energy;
        let open = matches!(cx.section, Section::Chorus | Section::Outro | Section::Bridge | Section::Turn);
        let p = match cx.section {
            Section::Chase => pat("x.xxx.xxx.xxx.xx"),
            Section::Bridge | Section::Turn | Section::Outro => pat("x..............."),
            _ if open => cx.song.strum,
            Section::Pre => pat("x.......x......."),
            _ => cx.song.chug,
        };
        let ring = open || cx.section == Section::Pre;
        for i in 0..16usize {
            if !hit(p, i) {
                continue;
            }
            let mut len = 1;
            while i + len < 16 && !hit(p, i + len) {
                len += 1;
            }
            let c = *cx.chord(i);
            // Low E is the bottom of the instrument.
            let r = cx.root(&c, 40);
            // Accents of the chug ring out, the rest is muted.
            let accent = ring || (i == 0 && cx.bar.is_multiple_of(2)) || (hit(p, i) && i == 6 && cx.bar % 2 == 1);
            let flags = if accent { 0 } else { MUTE };
            let dur = if accent { len as f32 * 0.97 } else { 0.9 };
            for (g, inst) in [Inst::GuitarL, Inst::GuitarR].into_iter().enumerate() {
                // Both players mean the same rhythm; each errs in its own way.
                let off = self.human(inst);
                let down = i % 4 != 2 || ring;
                let shape: [i32; 3] = if g == 1 && open && r < 47 { [7, 12, 19] } else { [0, 7, 12] };
                for (n, up) in shape.into_iter().enumerate() {
                    if flags & MUTE != 0 && n == 2 {
                        continue;
                    }
                    let order = if down { n } else { 2 - n };
                    let vel = (v * if i % 4 == 0 { 1.0 } else { 0.86 } * (1.0 + self.rng.bi() * 0.05)).min(1.0);
                    self.events.push(Event {
                        beat: i as f32 / 4.0,
                        off_ms: off + order as f32 * if accent { 5.0 } else { 2.0 },
                        dur: dur / 4.0,
                        inst,
                        key: r + up,
                        vel,
                        flags,
                    });
                }
            }
        }
    }

    /// The tune. Eight bars are A A' A B: the motif, the motif with an open
    /// ending, the motif again, and a higher start that closes on the home
    /// note.
    fn lead(&mut self, cx: &Cx, mut last: i32) -> i32 {
        let (motif, home) = match cx.section {
            Section::Chorus | Section::Outro => (&cx.song.hook, 72),
            Section::Bridge => (&cx.song.hook, 69),
            Section::Verse => (&cx.song.tune, 65),
            // Climbs one step per bar on the opening of the verse tune.
            Section::Pre if cx.energy > 0.4 => (&cx.song.tune, 65),
            _ => return last,
        };
        let unit = cx.bar / 2;
        // Leave room in verses: say something, then listen.
        if cx.section == Section::Verse && unit % 2 == 1 && cx.energy < 0.75 {
            return last;
        }
        let pre = cx.section == Section::Pre;
        let half = if pre { 0 } else { (cx.bar % 2) as u8 };
        // The last round starts higher before it comes home.
        let lift = if pre { cx.bar as i32 } else if unit % 4 == 3 && half == 0 { 2 } else { 0 };
        // Anchor: the tonic (or in verses the fifth) nearest to `home`.
        let anchor = {
            let d = if cx.section == Section::Verse || pre { 4 } else { 0 };
            let mut best = 0;
            for oct in 3..8 {
                let s = oct * 7 + d;
                if (degree(cx.tonic, cx.mode, s) - home).abs() < (degree(cx.tonic, cx.mode, best) - home).abs() {
                    best = s;
                }
            }
            best
        };
        let penta = self.style == Style::Rock;
        let mut prev_step: Option<i32> = None;
        let count = motif.steps().iter().filter(|n| n.at / 16 == half).count();
        for (i, n) in motif.steps().iter().filter(|n| n.at / 16 == half).enumerate() {
            let at = (n.at % 16) as usize;
            let mut len = n.len.min(16 - at as u8) as f32;
            let c = *cx.chord(at);
            let step = n.step as i32 + lift;
            let lean = prev_step.map_or(0, |p| step - p);
            prev_step = Some(step);
            let mut p = degree(cx.tonic, cx.mode, anchor + step);
            let strong = at.is_multiple_of(8);
            // Held notes may lie outside the chord, but not right on top of
            // one of its notes.
            let below = 1 << (p - 1 - cx.tonic).rem_euclid(12);
            let rub = len >= 3.0 && c.mask() & below != 0 && c.mask() & (1 << (p - cx.tonic).rem_euclid(12)) == 0;
            let end = half == 1 && i + 1 == count;
            if strong || rub {
                p = snap(p, cx.tonic, c.mask(), lean);
            } else if penta {
                p = snap(p, cx.tonic, cx.mode.pentatonic(), lean);
            }
            // A borrowed chord changes the scale under the tune.
            if c.borrowed() && !strong {
                let clash = (0..12).any(|s| c.mask() >> s & 1 == 1 && cx.mode.mask() >> s & 1 == 0);
                if clash {
                    p = snap(p, cx.tonic, c.mask(), lean);
                }
            }
            if end && !pre && unit % 4 == 1 {
                // Question: stop on the chord's fifth, away from home.
                p = snap(p + 1, cx.tonic, 1 << ((c.root + 7) % 12), 1);
            }
            if end && !pre && unit % 4 == 3 {
                // Answer: home if the chord allows it, else its root.
                let target = if c.mask() & 1 == 1 { 1 } else { 1 << c.root };
                p = snap(p, cx.tonic, target, -1);
                len = (16 - at) as f32 - 1.0;
            }
            // Keep the line singable.
            while p - last > 9 {
                p -= 12;
            }
            while last - p > 9 {
                p += 12;
            }
            while p > 86 {
                p -= 12;
            }
            while p < 57 {
                p += 12;
            }
            let near = (p - last).abs() <= 2 && i > 0 && len >= 2.0;
            let glide = if near && self.rng.chance(0.4) { GLIDE } else { 0 };
            let meow = if self.style == Style::Pop && cx.song.patch == 2 { MEOW } else { 0 };
            let v = 0.68 + 0.2 * cx.energy + if at == 0 { 0.08 } else { 0.0 };
            let t = self.swing(cx, at);
            self.add(Inst::Lead, t, len * 0.94, p, v, glide | meow);
            last = p;
        }
        last
    }

    /// The hook from far away: half speed, high, soft.
    fn bell(&mut self, cx: &Cx) {
        let phase = (cx.bar % 4) as u8;
        for n in cx.song.hook.steps() {
            let at = n.at as u32 * 2;
            if (at / 16) as u8 != phase {
                continue;
            }
            let at = (at % 16) as usize;
            let c = *cx.chord(at);
            let p = degree(cx.tonic, cx.mode, 7 * 6 + n.step as i32);
            let mask = if at.is_multiple_of(8) || c.borrowed() { c.mask() } else { cx.mode.pentatonic() };
            let p = snap(p, cx.tonic, mask, 0);
            self.add(Inst::Bell, at as f32, 4.0, p, 0.55, 0);
        }
    }

    fn danger(&mut self, cx: &Cx) {
        if cx.section == Section::Pre && cx.bar == 2 {
            self.add(Inst::Riser, 0.0, 32.0, 60, 0.7, 0);
        }
        let d = cx.st.danger;
        if d <= 0.2 {
            return;
        }
        // Low repeated home note with the scale's nearest sore spot above it.
        let r = cx.root(&cx.chords[0], 47);
        let sore = snap(r + 1, cx.tonic, cx.mode.mask(), 1);
        let every = if d > 0.5 { 1 } else { 2 };
        for i in (0..16usize).step_by(every) {
            let k = if matches!(i, 6 | 14) { sore } else { r };
            let accent = if i % 4 == 0 { 0.95 } else { 0.6 };
            self.add(Inst::Pulse, i as f32, 0.7, k, accent * (0.5 + 0.5 * d), 0);
        }
    }
}
