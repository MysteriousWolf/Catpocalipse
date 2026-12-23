//! One shared town over WebSocket.
//!
//!     cargo run --release -p game --bin server -- [--port 8787] [--max 12] [--seed 9]
//!
//! Plain ws://. Put a web server with a certificate in front of it for wss://.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::io::Result<()> {
    native::main()
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use catsim::TICK;
    use catsim::room::{Outgoing, PeerId, Room};
    use catsim::town::Town;
    use std::collections::HashMap;
    use std::io::ErrorKind;
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
    use std::time::{Duration, Instant};
    use tungstenite::{Error, Message};

    enum Knock {
        Hello(PeerId, Sender<Outgoing>),
        Says(PeerId, String),
        Gone(PeerId),
    }

    fn option(name: &str, fallback: u32) -> u32 {
        let args: Vec<_> = std::env::args().collect();
        let at = args.iter().position(|a| *a == format!("--{name}"));
        at.and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(fallback)
    }

    pub fn main() -> std::io::Result<()> {
        let (port, max) = (option("port", 8787), option("max", 12));
        let listener = TcpListener::bind(("0.0.0.0", port as u16))?;
        println!("The town is open on port {port}, for {max} cats.");
        let (door, knocks) = channel();
        std::thread::spawn(move || {
            for (id, stream) in listener.incoming().flatten().enumerate() {
                let door = door.clone();
                std::thread::spawn(move || serve(id as PeerId, stream, &door));
            }
        });
        run(Room::new(option("seed", Town::DEFAULT_SEED), max as usize), &knocks);
        Ok(())
    }

    fn run(mut room: Room, knocks: &Receiver<Knock>) {
        let mut peers: HashMap<PeerId, Sender<Outgoing>> = HashMap::new();
        let tick = Duration::from_secs_f64(TICK);
        let mut next = Instant::now();
        loop {
            for knock in knocks.try_iter() {
                match knock {
                    Knock::Hello(id, out) => {
                        peers.insert(id, out);
                    }
                    Knock::Says(id, text) => {
                        // A panic over one odd message must not take the town down with it.
                        room.message(id, &text);
                    }
                    Knock::Gone(id) => {
                        room.leave(id);
                        peers.remove(&id);
                    }
                }
            }
            // An empty town sleeps.
            if room.size() > 0 {
                room.tick();
            }
            for (id, out) in room.take_outbox() {
                if let Some(peer) = peers.get(&id) {
                    let _ = peer.send(out);
                }
            }
            next += tick;
            let now = Instant::now();
            if let Some(rest) = next.checked_duration_since(now) {
                std::thread::sleep(rest);
            } else if now - next > Duration::from_millis(250) {
                next = now;
            }
        }
    }

    fn serve(id: PeerId, stream: TcpStream, door: &Sender<Knock>) {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let config = tungstenite::protocol::WebSocketConfig::default().max_message_size(Some(16 << 10)).max_frame_size(Some(16 << 10));
        let Ok(mut socket) = tungstenite::accept_with_config(stream, Some(config)) else {
            return;
        };
        let _ = socket.get_ref().set_read_timeout(Some(Duration::from_millis(4)));
        let _ = socket.get_ref().set_write_timeout(Some(Duration::from_secs(5)));
        let (out, mail) = channel();
        if door.send(Knock::Hello(id, out)).is_err() {
            return;
        }
        let mut heard = Instant::now();
        'open: loop {
            loop {
                match mail.try_recv() {
                    Ok(Outgoing::Send(text)) => {
                        if socket.send(Message::text(text)).is_err() {
                            break 'open;
                        }
                    }
                    Ok(Outgoing::Close) | Err(TryRecvError::Disconnected) => {
                        let _ = socket.close(None);
                        let _ = socket.flush();
                        break 'open;
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }
            match socket.read() {
                Ok(Message::Text(text)) => {
                    heard = Instant::now();
                    if door.send(Knock::Says(id, text.to_string())).is_err() {
                        break;
                    }
                }
                Ok(Message::Close(_)) => break,
                Ok(_) => {}
                Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => break,
            }
            if heard.elapsed() > Duration::from_secs(30) {
                break;
            }
        }
        let _ = door.send(Knock::Gone(id));
    }
}
