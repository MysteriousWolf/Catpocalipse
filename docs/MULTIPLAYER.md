# Multiplayer

The client only talks to the `Host` trait in `crates/game/src/host.rs`.

- **Alone:** the world runs in the game itself. This is the default and needs no network. The story is always played this way.
- **In a friend's town:** a server owns the world (`crates/game/src/net.rs`). Your own cat answers at once, using the same movement code as the server, and is corrected by each snapshot. Everyone else is shown 0.1 s late so that they move smoothly.

The server (`crates/catsim/src/room.rs`) steps the world 60 times a second and sends 15 snapshots a second, limited to what is within 85 m of each player.

## Run a server

```fish
cargo run --release -p game --bin server -- --port 8787 --max 12 --seed 9
```

Then choose **Join a friend's town** on the title screen and enter `ws://localhost:8787`.

GitHub Pages is served over HTTPS, so browsers will only connect from it to `wss://`. Put the server behind a web server with a certificate, such as Caddy:

```
cats.example.org {
  reverse_proxy localhost:8787
}
```

## Not built yet

Accounts, server-side saves, several rooms per process, and lag compensation for hits. A town lasts as long as the server runs. Snapshots are text; a compact binary format is the first thing to add before hosting many players.
