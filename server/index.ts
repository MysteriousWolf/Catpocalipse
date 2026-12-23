/** Authoritative multiplayer host. Run with: npm run server   (PORT, SEED, MAX_PLAYERS) */
import { createServer } from 'node:http';
import { WebSocketServer, type WebSocket } from 'ws';
import { Room, type Peer } from './room';

const port = Number(process.env.PORT ?? 8787), room = new Room(Number(process.env.SEED ?? 9), Number(process.env.MAX_PLAYERS ?? 16));
const http = createServer((_q, r) => { r.writeHead(200, { 'content-type': 'application/json' }); r.end(JSON.stringify({ ok: true, players: room.size, max: room.max })); });
const wss = new WebSocketServer({ server: http, maxPayload: 8192 });
wss.on('connection', (ws: WebSocket) => { const p: Peer = { send: (s) => { if (ws.readyState === 1 && ws.bufferedAmount < 1 << 20) ws.send(s); }, close: () => ws.close() }; ws.on('message', (d) => room.message(p, String(d))); ws.on('close', () => room.leave(p)); ws.on('error', () => ws.close()); });
let next = performance.now(); const loop = () => { const now = performance.now(); if (now - next > 500) next = now; while (next <= now) { if (room.size) room.tick(); next += 1000 / 60; } setTimeout(loop, 4); }; loop();
http.listen(port, () => console.log(`Catpocalipse server on :${port}`));
