//! Playing in somebody else's town. The server owns the world; this end guesses where its own cat is
//! going, so that paws answer at once, and shows everybody else a moment late, so that they move smoothly.

use crate::host::{Host, Update};
use catsim::math::{lerp, wrap_angle};
use catsim::movement::{self, Motion};
use catsim::protocol::{ClientMsg, InputMsg, ServerMsg};
use catsim::species::Species;
use catsim::town::Town;
use catsim::view::{CatView, Frame};
use catsim::world::{GameEvent, PlayerInput};
use catsim::TICK;
use std::collections::VecDeque;

pub enum Mail {
    Text(String),
    Closed(String),
}
/// A socket that never blocks.
pub trait Wire: Send + Sync + 'static {
    fn send(&mut self, text: String);
    fn take(&mut self) -> Vec<Mail>;
}

/// Seconds others are shown late: one and a half snapshots.
const LATE: f64 = 0.1;
/// Most inputs kept for replay: two seconds.
const MEMORY: usize = 120;
/// Quiet for this long means gone.
const SILENCE: f64 = 12.0;

pub struct Remote {
    wire: Box<dyn Wire>,
    town: Option<Town>,
    seed: u32,
    /// Snapshots with the time they arrived.
    snaps: VecDeque<(f64, Frame)>,
    clock: f64,
    heard: f64,
    owed: f64,
    seq: u64,
    pending: VecDeque<InputMsg>,
    motion: Motion,
    before: Motion,
    /// How far the shown cat still is from where it should be. Shrinks quickly.
    slip: [f64; 3],
    news: Vec<GameEvent>,
    lost: Option<String>,
}

impl Remote {
    pub fn new(mut wire: Box<dyn Wire>, join: &ClientMsg, seed: u32) -> Self {
        wire.send(serde_json::to_string(join).expect("messages are plain data"));
        Self {
            wire,
            town: None,
            seed,
            snaps: VecDeque::new(),
            clock: 0.0,
            heard: 0.0,
            owed: 0.0,
            seq: 0,
            pending: VecDeque::new(),
            motion: Motion::default(),
            before: Motion::default(),
            slip: [0.0; 3],
            news: Vec::new(),
            lost: None,
        }
    }

    fn hear(&mut self, text: &str) {
        match serde_json::from_str::<ServerMsg>(text) {
            Ok(ServerMsg::Welcome { seed, broken, .. }) => {
                if seed != self.seed {
                    self.lost = Some("That town has other streets. This game cannot walk them yet.".into());
                    return;
                }
                let mut town = Town::first(seed);
                for item in broken {
                    town.set_broken(item, true);
                    self.news.push(GameEvent::Break { item, dx: 0.0, dz: 0.0, v: 0.0, tip: false });
                }
                self.town = Some(town);
            }
            Ok(ServerMsg::Snap { ack, own, mut frame }) => {
                self.follow(&frame.events);
                self.news.append(&mut frame.events);
                self.agree(ack, own, &frame);
                self.snaps.push_back((self.clock, *frame));
                while self.snaps.len() > 6 {
                    self.snaps.pop_front();
                }
            }
            Ok(ServerMsg::No { why }) => self.lost = Some(why),
            Err(e) => self.lost = Some(format!("The server speaks gibberish ({e}).")),
        }
    }
    fn follow(&mut self, events: &[GameEvent]) {
        let Some(town) = &mut self.town else { return };
        for e in events {
            match e {
                GameEvent::Break { item, .. } => town.set_broken(*item, true),
                GameEvent::Restore { item } => town.set_broken(*item, false),
                _ => {}
            }
        }
    }
    /// Takes the server's word for where the cat was, and walks the newer steps again from there.
    fn agree(&mut self, ack: u64, own: Motion, frame: &Frame) {
        let first = self.snaps.is_empty();
        let shown = [self.motion.x, self.motion.y, self.motion.z];
        self.pending.retain(|m| m.seq > ack);
        self.motion = own;
        if let Some(town) = &self.town {
            for m in &self.pending {
                self.before = self.motion.clone();
                walk(&mut self.motion, m, town, frame);
            }
        }
        let now = [self.motion.x, self.motion.y, self.motion.z];
        let off = [shown[0] - now[0], shown[1] - now[1], shown[2] - now[2]];
        let far = off.iter().map(|d| d * d).sum::<f64>().sqrt();
        // A big jump was real: a knock-out, or a wake-up at home.
        if first || far > 2.5 {
            self.slip = [0.0; 3];
            self.before = self.motion.clone();
        } else {
            for (s, o) in self.slip.iter_mut().zip(off) {
                *s += o;
            }
        }
    }

    /// The world a moment ago, between two snapshots.
    fn picture(&self) -> Option<Frame> {
        let when = self.clock - LATE;
        let next = self.snaps.iter().position(|(t, _)| *t >= when).unwrap_or(self.snaps.len().checked_sub(1)?);
        let (tb, b) = &self.snaps[next];
        let mut out = b.clone();
        if next > 0 {
            let (ta, a) = &self.snaps[next - 1];
            let k = ((when - ta) / (tb - ta).max(1e-3)).clamp(0.0, 1.0);
            for c in &mut out.cats {
                if let Some(old) = a.cats.iter().find(|o| o.id == c.id) {
                    between(c, old, k);
                }
            }
            for p in &mut out.prey {
                if let Some(old) = a.prey.iter().find(|o| o.id == p.id) {
                    (p.x, p.y, p.z) = (lerp(old.x, p.x, k), lerp(old.y, p.y, k), lerp(old.z, p.z, k));
                }
            }
            for c in &mut out.traffic {
                if let Some(old) = a.traffic.iter().find(|o| o.id == c.id)
                    && (old.x - c.x).abs() + (old.z - c.z).abs() < 8.0
                {
                    (c.x, c.z) = (lerp(old.x, c.x, k), lerp(old.z, c.z, k));
                }
            }
        }
        // What the player itself reads should be fresh.
        let newest = &self.snaps.back()?.1;
        out.me = newest.me.clone();
        let blend = self.owed / TICK;
        let (m, l) = (&self.motion, &self.before);
        if let Some(me) = out.cats.iter_mut().find(|c| c.id == out.me.cat) {
            if let Some(fresh) = newest.cats.iter().find(|c| c.id == me.id) {
                me.clone_from(fresh);
            }
            me.x = lerp(l.x, m.x, blend) + self.slip[0];
            me.y = lerp(l.y, m.y, blend) + self.slip[1];
            me.z = lerp(l.z, m.z, blend) + self.slip[2];
            me.yaw = l.yaw + wrap_angle(m.yaw - l.yaw) * blend;
            (me.vx, me.vy, me.vz) = (m.vx, m.vy, m.vz);
            (me.mode, me.nx, me.nz) = (m.mode, m.nx, m.nz);
            (me.crouch, me.charge, me.roll, me.stamina) = (m.crouch, m.charge, m.roll, m.stamina);
        }
        Some(out)
    }
}

fn between(c: &mut CatView, old: &CatView, k: f64) {
    // Whoever moved this far in one snapshot did not walk.
    if (old.x - c.x).abs() + (old.z - c.z).abs() > 3.0 {
        return;
    }
    (c.x, c.y, c.z) = (lerp(old.x, c.x, k), lerp(old.y, c.y, k), lerp(old.z, c.z, k));
    c.yaw = old.yaw + wrap_angle(c.yaw - old.yaw) * k;
    (c.crouch, c.roll) = (lerp(old.crouch, c.crouch, k), lerp(old.roll, c.roll, k));
    if let (Some(a), Some(b)) = (old.action, &mut c.action)
        && a.kind == b.kind
        && a.progress < b.progress
    {
        b.progress = lerp(a.progress, b.progress, k);
    }
}

fn walk(motion: &mut Motion, msg: &InputMsg, town: &Town, frame: &Frame) {
    let body = &Species::Cat.data().body;
    movement::step(motion, &msg.input().steer, &town.collision, body, frame.me.fitness, &mut Vec::new());
}

impl Host for Remote {
    fn send(&mut self, msg: ClientMsg) {
        self.wire.send(serde_json::to_string(&msg).expect("messages are plain data"));
    }

    fn advance(&mut self, seconds: f64, input: &PlayerInput) -> Update {
        self.clock += seconds;
        for mail in self.wire.take() {
            self.heard = self.clock;
            match mail {
                Mail::Text(text) => self.hear(&text),
                Mail::Closed(why) => {
                    self.lost.get_or_insert(why);
                }
            }
        }
        if self.clock - self.heard > SILENCE {
            self.lost.get_or_insert("Nobody answers. The server may be asleep.".into());
        }
        if let Some(why) = self.lost.take() {
            return Update::Lost(why);
        }
        if self.snaps.is_empty() {
            return Update::Waiting;
        }
        self.owed += seconds;
        let mut batch = Vec::new();
        let mut taps = *input;
        while self.owed >= TICK {
            self.owed -= TICK;
            self.seq += 1;
            let msg = InputMsg::new(self.seq, &taps);
            // One tap is one tap, however many ticks this frame has.
            taps = PlayerInput { steer: input.steer, interact: input.interact, ..PlayerInput::default() };
            self.before = self.motion.clone();
            if let (Some(town), Some((_, frame))) = (&self.town, self.snaps.back()) {
                walk(&mut self.motion, &msg, town, frame);
            }
            batch.push(serde_json::to_value(msg).expect("inputs are plain data"));
            self.pending.push_back(msg);
            if self.pending.len() > MEMORY {
                self.pending.pop_front();
            }
        }
        if batch.is_empty() && (input.attack || input.hiss || input.blink || input.meow || input.groom || input.ability) {
            // Too quick a frame for a tick: borrow one, so that the tap is not lost.
            self.owed += TICK;
            self.clock -= seconds;
            return self.advance(seconds, input);
        }
        if !batch.is_empty() {
            self.send(ClientMsg::In { q: batch });
        }
        let settle = (-14.0 * seconds).exp();
        self.slip = self.slip.map(|s| s * settle);
        let Some(mut frame) = self.picture() else {
            return Update::Waiting;
        };
        frame.events = std::mem::take(&mut self.news);
        Update::Frame(Box::new(frame))
    }

    fn can_pause(&self) -> bool {
        false
    }
}

/// Opens a connection to `address` and asks to join.
pub fn knock(address: &str, join: ClientMsg, seed: u32) -> Result<Box<dyn Host>, String> {
    let address = address.trim();
    if !(address.starts_with("ws://") || address.starts_with("wss://")) {
        return Err("An address starts with ws:// or wss://".into());
    }
    let wire = socket::open(address)?;
    Ok(Box::new(Remote::new(wire, &join, seed)))
}

#[cfg(not(target_arch = "wasm32"))]
mod socket {
    use super::{Mail, Wire};
    use std::io::ErrorKind;
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
    use std::time::Duration;
    use tungstenite::stream::MaybeTlsStream;
    use tungstenite::{Error, Message};

    struct Line {
        out: Sender<String>,
        inbox: Mutex<Receiver<Mail>>,
    }
    impl Wire for Line {
        fn send(&mut self, text: String) {
            // If the other end is gone, the inbox says so.
            let _ = self.out.send(text);
        }
        fn take(&mut self) -> Vec<Mail> {
            self.inbox.get_mut().map(|i| i.try_iter().collect()).unwrap_or_default()
        }
    }

    pub fn open(address: &str) -> Result<Box<dyn Wire>, String> {
        let (out, to_send) = channel::<String>();
        let (deliver, inbox) = channel();
        let address = address.to_owned();
        // Connecting may take a while, so it happens over there too.
        std::thread::Builder::new()
            .name("socket".into())
            .spawn(move || {
                let why = talk(&address, &to_send, &deliver);
                let _ = deliver.send(Mail::Closed(why));
            })
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Line { out, inbox: Mutex::new(inbox) }))
    }

    /// Runs until either end hangs up. Returns why.
    fn talk(address: &str, to_send: &Receiver<String>, deliver: &Sender<Mail>) -> String {
        let mut socket = match tungstenite::connect(address) {
            Ok((socket, _)) => socket,
            Err(e) => return format!("Nobody home at that address ({e})."),
        };
        if let MaybeTlsStream::Plain(s) = socket.get_ref() {
            let _ = s.set_read_timeout(Some(Duration::from_millis(4)));
            let _ = s.set_nodelay(true);
        }
        loop {
            loop {
                match to_send.try_recv() {
                    Ok(text) => {
                        if socket.send(Message::text(text)).is_err() {
                            return "The line went dead.".into();
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        let _ = socket.close(None);
                        return String::new();
                    }
                }
            }
            match socket.read() {
                Ok(Message::Text(text)) => {
                    if deliver.send(Mail::Text(text.to_string())).is_err() {
                        return String::new();
                    }
                }
                Ok(Message::Close(_)) => return "The server closed the door.".into(),
                Ok(_) => {}
                Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return "The line went dead.".into(),
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod socket {
    use super::{Mail, Wire};
    use std::sync::{Arc, Mutex};
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use web_sys::{MessageEvent, WebSocket};

    #[derive(Default)]
    struct Box_ {
        open: bool,
        waiting: Vec<String>,
        mail: Vec<Mail>,
    }
    struct Line {
        socket: WebSocket,
        shared: Arc<Mutex<Box_>>,
        _hooks: [Closure<dyn FnMut(MessageEvent)>; 3],
    }
    // The browser runs the game on one thread, so nothing here is ever shared between two.
    unsafe impl Send for Line {}
    unsafe impl Sync for Line {}

    impl Wire for Line {
        fn send(&mut self, text: String) {
            let Ok(mut b) = self.shared.lock() else { return };
            if b.open {
                let _ = self.socket.send_with_str(&text);
            } else {
                b.waiting.push(text);
            }
        }
        fn take(&mut self) -> Vec<Mail> {
            self.shared.lock().map(|mut b| std::mem::take(&mut b.mail)).unwrap_or_default()
        }
    }
    impl Drop for Line {
        fn drop(&mut self) {
            self.socket.set_onmessage(None);
            self.socket.set_onopen(None);
            self.socket.set_onclose(None);
            let _ = self.socket.close();
        }
    }

    pub fn open(address: &str) -> Result<Box<dyn Wire>, String> {
        let socket = WebSocket::new(address).map_err(|_| "The browser refuses that address. From a secure page it must be wss://.".to_owned())?;
        let shared = Arc::new(Mutex::new(Box_::default()));
        let (a, b, c, line) = (shared.clone(), shared.clone(), shared.clone(), socket.clone());
        let on_open = Closure::<dyn FnMut(MessageEvent)>::new(move |_| {
            if let Ok(mut b) = a.lock() {
                b.open = true;
                for text in std::mem::take(&mut b.waiting) {
                    let _ = line.send_with_str(&text);
                }
            }
        });
        let on_text = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
            if let (Some(text), Ok(mut b)) = (e.data().as_string(), b.lock()) {
                b.mail.push(Mail::Text(text));
            }
        });
        let on_close = Closure::<dyn FnMut(MessageEvent)>::new(move |_| {
            if let Ok(mut b) = c.lock() {
                let why = if b.open { "The server closed the door." } else { "Nobody home at that address." };
                b.mail.push(Mail::Closed(why.into()));
            }
        });
        socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        socket.set_onmessage(Some(on_text.as_ref().unchecked_ref()));
        socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
        Ok(Box::new(Line { socket, shared, _hooks: [on_open, on_text, on_close] }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use catsim::protocol::PROTOCOL;
    use catsim::room::{Outgoing, Room};
    use std::sync::{Arc, Mutex};

    /// A server at the other end of a rope: messages take `delay` ticks each way.
    #[derive(Default)]
    struct Rope {
        up: VecDeque<(u64, String)>,
        down: VecDeque<(u64, String)>,
        now: u64,
        delay: u64,
    }
    struct End(Arc<Mutex<Rope>>);
    impl Wire for End {
        fn send(&mut self, text: String) {
            let mut r = self.0.lock().unwrap();
            let at = r.now + r.delay;
            r.up.push_back((at, text));
        }
        fn take(&mut self) -> Vec<Mail> {
            let mut r = self.0.lock().unwrap();
            let now = r.now;
            let mut out = Vec::new();
            while r.down.front().is_some_and(|m| m.0 <= now) {
                out.push(Mail::Text(r.down.pop_front().unwrap().1));
            }
            out
        }
    }

    #[test]
    fn the_own_cat_answers_at_once_and_agrees_with_the_server() {
        let rope = Arc::new(Mutex::new(Rope { delay: 5, ..Rope::default() }));
        let mut room = Room::new(9, 4);
        let join = ClientMsg::Join { v: PROTOCOL, name: "Far".into(), clan: "Away".into(), color: 1, look: 3 };
        let mut host = Remote::new(Box::new(End(rope.clone())), &join, 9);
        let mut seen: Vec<(f64, f64)> = Vec::new();
        for tick in 0..240u64 {
            rope.lock().unwrap().now = tick;
            loop {
                let mut r = rope.lock().unwrap();
                if r.up.front().is_none_or(|m| m.0 > tick) {
                    break;
                }
                let text = r.up.pop_front().unwrap().1;
                drop(r);
                room.message(1, &text);
            }
            room.tick();
            for (_, out) in room.take_outbox() {
                if let Outgoing::Send(text) = out {
                    let mut r = rope.lock().unwrap();
                    let at = tick + r.delay;
                    r.down.push_back((at, text));
                }
            }
            let mut input = PlayerInput::default();
            if tick > 60 && tick < 180 {
                input.steer.x = 1.0;
            }
            if let Update::Frame(f) = host.advance(TICK, &input) {
                let me = f.cats.iter().find(|c| c.id == f.me.cat).expect("me");
                seen.push((me.x, me.z));
            }
        }
        let widest = seen.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).fold(0.0, f64::max);
        assert!(widest < 0.12, "jumped {widest} m in one frame");
        let moved = (seen.last().unwrap().0 - seen[0].0).abs();
        assert!(moved > 0.8, "walked only {moved} m");
        let truth = &room.world.cats.iter().find(|c| c.name == "Far").unwrap().motion;
        let end = seen.last().unwrap();
        assert!((end.0 - truth.x).hypot(end.1 - truth.z) < 0.05, "{end:?} is not {} {}", truth.x, truth.z);
    }
}
