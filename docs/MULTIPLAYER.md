# Multiplayer

The client only talks to the `Host` interface in `src/net/host.ts`.

- `LocalHost` runs the world in the tab. This is the default, and it needs no network.
- `RemoteHost` talks to a server that owns the world. It predicts your own cat with the same `stepMove` code, corrects it on each snapshot, and shows everyone else 130 ms in the past.

The server simulates at 60 Hz, sends snapshots at 15 Hz limited to what is near each player, validates every input, and rate-limits movement so that sending faster does not move you faster.

## Run a server

```fish
npm ci
env PORT=8787 SEED=9 MAX_PLAYERS=16 npm run server
```

Then choose **Play on a server** on the title screen and enter `ws://localhost:8787`. `GET /` on the same port returns a health check.

GitHub Pages is served over HTTPS, so browsers will only connect from it to `wss://`. Put the server behind a TLS proxy such as Caddy:

```
cats.example.org {
  reverse_proxy localhost:8787
}
```

## Not built yet

Accounts, server-side saves, several rooms per process, and lag compensation for hits. A hosted world lasts as long as the process does. Snapshots are JSON (about 9 kB with a dozen cats nearby), so a binary delta format is the first thing to add before hosting many players.
