//! One shared neighbourhood on a server. Knows nothing of sockets: feed it messages and ticks, and
//! deliver what it puts in the outbox.

use crate::protocol::{ClientMsg, InputMsg, PROTOCOL, ServerMsg, clean_text};
use crate::view::frame_for;
use crate::world::{GameEvent, World};
use std::collections::VecDeque;

/// Whatever the server uses to tell connections apart.
pub type PeerId = u64;

#[derive(Clone, Debug, PartialEq)]
pub enum Outgoing {
    Send(String),
    Close,
}

struct Seat {
    peer: PeerId,
    player: u32,
    queue: VecDeque<InputMsg>,
    ack: u64,
    events: Vec<GameEvent>,
}

/// Ticks between snapshots: 15 Hz.
const SNAP: u64 = 4;
/// How far a player sees, in metres.
const VIEW: f64 = 85.0;
const LONGEST_MESSAGE: usize = 8192;
const LONGEST_QUEUE: usize = 30;
const MOST_INPUTS_PER_MESSAGE: usize = 12;

pub struct Room {
    pub world: World,
    max: usize,
    seats: Vec<Seat>,
    outbox: Vec<(PeerId, Outgoing)>,
    ticks: u64,
}

impl Room {
    pub fn new(seed: u32, max: usize) -> Self {
        let mut world = World::new(seed);
        world.shared = true;
        Self {
            world,
            max,
            seats: Vec::new(),
            outbox: Vec::new(),
            ticks: 0,
        }
    }
    /// Players seated.
    pub fn size(&self) -> usize {
        self.seats.len()
    }
    /// What to deliver, in order.
    pub fn take_outbox(&mut self) -> Vec<(PeerId, Outgoing)> {
        std::mem::take(&mut self.outbox)
    }

    pub fn message(&mut self, peer: PeerId, raw: &str) {
        let value = Some(raw).filter(|r| r.len() <= LONGEST_MESSAGE);
        let Some(value) = value.and_then(|r| serde_json::from_str::<serde_json::Value>(r).ok())
        else {
            self.refuse(peer, "Bad message.");
            return;
        };
        let msg = serde_json::from_value::<ClientMsg>(value).ok();
        let Some(seat) = self.seats.iter_mut().find(|s| s.peer == peer) else {
            self.seat(peer, msg);
            return;
        };
        match msg {
            Some(ClientMsg::In { q }) => {
                for input in q
                    .iter()
                    .take(MOST_INPUTS_PER_MESSAGE)
                    .filter_map(InputMsg::from_wire)
                {
                    let newest = seat.queue.back().map_or(seat.ack, |i| i.seq);
                    if input.seq > newest && seat.queue.len() < LONGEST_QUEUE {
                        seat.queue.push_back(input);
                    }
                }
            }
            Some(ClientMsg::Order { o }) => self.world.order(seat.player, o),
            Some(ClientMsg::Switch) => {
                self.world.switch(seat.player);
            }
            _ => {}
        }
    }

    fn seat(&mut self, peer: PeerId, msg: Option<ClientMsg>) {
        let Some(ClientMsg::Join {
            v,
            name,
            clan,
            color,
            look,
        }) = msg
        else {
            self.refuse(peer, "Join first.");
            return;
        };
        if v != PROTOCOL {
            self.refuse(peer, "This server runs a different version.");
            return;
        }
        if self.seats.len() >= self.max {
            self.refuse(peer, "That neighbourhood is full.");
            return;
        }
        let (name, clan) = (clean_text(&name, "Stray"), clean_text(&clan, "Strays"));
        let player = self
            .world
            .add_player(&name, &clan, color & 0xff_ffff, look % 1_000_000);
        let cat = self.world.player(player).map_or(0, |p| p.cat);
        let broken = self
            .world
            .town
            .items
            .iter()
            .filter(|i| i.broken)
            .map(|i| i.id)
            .collect();
        let welcome = ServerMsg::Welcome {
            v: PROTOCOL,
            seed: self.world.seed(),
            you: player,
            cat,
            broken,
        };
        self.tell(peer, &welcome);
        self.seats.push(Seat {
            peer,
            player,
            queue: VecDeque::new(),
            ack: 0,
            events: Vec::new(),
        });
        self.snap(self.seats.len() - 1);
    }

    /// Frees a seat. The player's clan leaves the town.
    pub fn leave(&mut self, peer: PeerId) {
        if let Some(k) = self.seats.iter().position(|s| s.peer == peer) {
            let seat = self.seats.remove(k);
            self.world.remove_player(seat.player);
        }
    }

    /// One tick. Uses one queued input per player, so nobody can run faster than time.
    pub fn tick(&mut self) {
        for seat in &mut self.seats {
            let Some(msg) = seat.queue.pop_front() else {
                continue;
            };
            seat.ack = msg.seq;
            if let Some(player) = self.world.player_mut(seat.player) {
                let (old, new) = (player.input, msg.input());
                player.input = crate::world::PlayerInput {
                    // Taps wait until the world has used them.
                    attack: old.attack || new.attack,
                    hiss: old.hiss || new.hiss,
                    blink: old.blink || new.blink,
                    meow: old.meow || new.meow,
                    groom: old.groom || new.groom,
                    ability: old.ability || new.ability,
                    ..new
                };
            }
        }
        self.world.step();
        let events = std::mem::take(&mut self.world.events);
        for seat in &mut self.seats {
            let mine = events
                .iter()
                .filter(|e| e.addressee().is_none_or(|to| to == seat.player));
            seat.events.extend(mine.cloned());
        }
        self.ticks += 1;
        if self.ticks.is_multiple_of(SNAP) {
            for k in 0..self.seats.len() {
                self.snap(k);
            }
        }
    }

    fn snap(&mut self, k: usize) {
        let seat = &mut self.seats[k];
        let Some(mut frame) = frame_for(&self.world, seat.player, 1.0, Some(VIEW)) else {
            return;
        };
        let Some(cat) = self.world.cat(frame.me.cat) else {
            return;
        };
        frame.events = std::mem::take(&mut seat.events);
        let (peer, ack) = (seat.peer, seat.ack);
        self.tell(
            peer,
            &ServerMsg::Snap {
                ack,
                own: cat.motion.clone(),
                frame: Box::new(frame),
            },
        );
    }

    fn tell(&mut self, peer: PeerId, msg: &ServerMsg) {
        self.outbox.push((peer, Outgoing::Send(msg.to_wire())));
    }
    fn refuse(&mut self, peer: PeerId, why: &str) {
        self.tell(peer, &ServerMsg::No { why: why.into() });
        self.outbox.push((peer, Outgoing::Close));
    }
}
