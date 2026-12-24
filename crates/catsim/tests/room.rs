use catsim::movement::{Motion, Steer, step};
use catsim::protocol::{InputMsg, PROTOCOL, ServerMsg, button};
use catsim::room::{Outgoing, PeerId, Room};
use catsim::species::Species;
use catsim::town::Town;
use catsim::view::Frame;
use serde_json::{Value, json};

struct Server {
    room: Room,
    log: Vec<(PeerId, Outgoing)>,
}

impl Server {
    fn new() -> Self {
        Self {
            room: Room::new(9, 16),
            log: Vec::new(),
        }
    }
    fn say(&mut self, peer: PeerId, msg: Value) {
        self.shout(peer, &msg.to_string());
    }
    fn shout(&mut self, peer: PeerId, raw: &str) {
        self.room.message(peer, raw);
        self.log.extend(self.room.take_outbox());
    }
    fn join(&mut self, peer: PeerId, name: &str) {
        self.say(
            peer,
            json!({"t": "join", "v": PROTOCOL, "name": name, "clan": "B", "color": 1, "look": 3}),
        );
    }
    fn tick(&mut self, n: u32) {
        for _ in 0..n {
            self.room.tick();
            self.log.extend(self.room.take_outbox());
        }
    }
    fn last(&self, peer: PeerId) -> (u64, Motion, Frame) {
        let texts = self.log.iter().rev().filter_map(|(p, o)| match o {
            Outgoing::Send(text) if *p == peer => serde_json::from_str(text).ok(),
            _ => None,
        });
        texts
            .into_iter()
            .find_map(|m| {
                if let ServerMsg::Snap { ack, own, frame } = m {
                    Some((ack, own, *frame))
                } else {
                    None
                }
            })
            .unwrap()
    }
    fn closed(&self, peer: PeerId) -> bool {
        self.log.contains(&(peer, Outgoing::Close))
    }
}

fn names(frame: &Frame) -> Vec<&str> {
    frame.cats.iter().map(|c| c.name.as_str()).collect()
}

#[test]
fn seats_two_players_who_can_see_each_other_and_frees_the_seat() {
    let mut s = Server::new();
    s.join(1, "A");
    s.join(2, "Zed");
    s.tick(8);
    assert!(names(&s.last(1).2).contains(&"Zed"));
    s.room.leave(2);
    s.tick(8);
    assert!(!names(&s.last(1).2).contains(&"Zed"));
    assert_eq!(s.room.size(), 1);
}

#[test]
fn client_prediction_lands_where_the_server_does() {
    let mut s = Server::new();
    s.join(1, "A");
    let town = Town::first(9);
    let mut m = s.last(1).1;
    let me = s.last(1).2.me.cat;
    s.room.world.cats.retain(|c| c.id == me);
    s.room.world.traffic.clear();
    let fitness = s.room.world.cats[0].fitness();
    for k in 1..=180u64 {
        let jump = k % 90 > 70;
        let b = button::SPRINT | if jump { button::JUMP } else { 0 };
        let input = InputMsg {
            seq: k,
            mx: 0.6,
            mz: -0.8,
            b,
        };
        s.say(1, json!({"t": "in", "q": [input]}));
        s.tick(1);
        let steer = Steer {
            x: 0.6,
            z: -0.8,
            sprint: true,
            crouch: false,
            jump,
        };
        step(
            &mut m,
            &steer,
            &town.collision,
            &Species::Cat.data().body,
            fitness,
            &mut Vec::new(),
        );
    }
    let (ack, own, _) = s.last(1);
    assert_eq!(ack, 180);
    assert!((own.x - m.x).hypot(own.z - m.z) < 0.02);
}

#[test]
fn ignores_hostile_or_malformed_input() {
    let mut s = Server::new();
    s.join(1, "A");
    s.say(1, json!({"t": "in", "q": [{"seq": 1, "mx": 1e9, "mz": "x", "b": 1}, null, {"seq": 2, "mx": 1e300, "mz": 0, "b": 1}]}));
    s.say(1, json!({"t": "order", "o": "explode"}));
    s.tick(120);
    let (ack, own, _) = s.last(1);
    assert_eq!(ack, 2);
    assert!(own.vx.hypot(own.vz) < 9.0);
    s.shout(2, "{nope");
    assert!(s.closed(2));
    s.say(3, json!({"t": "join", "v": 99}));
    assert!(s.closed(3) && !s.closed(1));
}

#[test]
fn flooding_inputs_does_not_speed_a_cat_up() {
    let mut s = Server::new();
    s.join(1, "A");
    let from = s.last(1).1;
    let mut seq = 0;
    for _ in 0..60 {
        let q: Vec<InputMsg> = (0..12)
            .map(|k| InputMsg {
                seq: seq + k + 1,
                mx: 0.0,
                mz: -1.0,
                b: 1,
            })
            .collect();
        seq += 12;
        s.say(1, json!({"t": "in", "q": q}));
        s.tick(1);
    }
    let to = s.last(1).1;
    assert!((to.x - from.x).hypot(to.z - from.z) < 9.0);
}

#[test]
fn a_snapshot_is_small_enough_to_send() {
    let mut s = Server::new();
    s.join(1, "A");
    s.tick(4);
    let longest = s
        .log
        .iter()
        .filter_map(|(_, o)| {
            if let Outgoing::Send(t) = o {
                Some(t.len())
            } else {
                None
            }
        })
        .max();
    println!("largest message: {longest:?} bytes");
    assert!(longest.unwrap() < 64_000);
}
