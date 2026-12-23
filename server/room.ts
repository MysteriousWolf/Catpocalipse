import { cleanInput, cleanText, BTN, PROTOCOL, type ClientMsg, type InputMsg, type ServerMsg } from '../src/net/protocol';
import { frameFor } from '../src/net/view';
import { TICK, World } from '../src/sim/world';

/** One shared neighbourhood. Transport-agnostic: give it anything that can send strings. */
export interface Peer { send(s: string): void; close(): void }
interface Seat { peer: Peer; pid: number; queue: InputMsg[]; ack: number; ev: World['events'] }
const SNAP = 4; // ticks between snapshots: 15 Hz
export class Room {
  readonly world: World; private seats = new Map<Peer, Seat>(); private n = 0;
  constructor(seed = 9, readonly max = 16) { this.world = new World(seed); }
  get size() { return this.seats.size; }
  message(peer: Peer, raw: string) {
    let m: ClientMsg; try { if (raw.length > 8192) throw 0; m = JSON.parse(raw) as ClientMsg; } catch { return this.refuse(peer, 'Bad message.'); }
    const s = this.seats.get(peer);
    if (!s) {
      if (m?.t !== 'join') return this.refuse(peer, 'Join first.'); if (m.v !== PROTOCOL) return this.refuse(peer, 'This server runs a different version.'); if (this.seats.size >= this.max) return this.refuse(peer, 'That neighbourhood is full.');
      const col = Number.isInteger(m.color) ? m.color & 0xffffff : 0xe0a030, look = Number.isSafeInteger(m.look) ? Math.abs(m.look) % 1e6 : 1, p = this.world.addPlayer(cleanText(m.name, 'Stray'), cleanText(m.clan, 'Strays'), col, look), seat: Seat = { peer, pid: p.id, queue: [], ack: 0, ev: [] }; this.seats.set(peer, seat);
      this.tell(peer, { t: 'welcome', v: PROTOCOL, seed: this.world.town.seed, you: p.id, cat: p.cat, dead: this.world.town.items.filter((i) => i.dead).map((i) => i.id) }); this.snap(seat); return;
    }
    if (m.t === 'in' && Array.isArray(m.q)) for (const q of m.q.slice(0, 12)) { const i = cleanInput(q); if (i && i.seq > (s.queue.at(-1)?.seq ?? s.ack) && s.queue.length < 30) s.queue.push(i); }
    else if (m.t === 'order' && (m.o === 'follow' || m.o === 'hold' || m.o === 'attack')) this.world.order(this.world.players.get(s.pid)!, m.o);
  }
  leave(peer: Peer) { const s = this.seats.get(peer); if (s) { this.seats.delete(peer); this.world.removePlayer(s.pid); } }
  /** One simulation tick. One queued input per player per tick, so nobody can run faster than time. */
  tick() {
    for (const s of this.seats.values()) { const i = s.queue.shift(), p = this.world.players.get(s.pid)!; if (!i) continue; s.ack = i.seq; const q = p.input, b = i.b; q.mx = i.mx; q.mz = i.mz; q.sprint = !!(b & BTN.sprint); q.crouch = !!(b & BTN.crouch); q.jump = !!(b & BTN.jump); q.interact = !!(b & BTN.interact); if (b & BTN.attack) q.attack = true; if (b & BTN.hiss) q.hiss = true; if (b & BTN.blink) q.blink = true; if (b & BTN.meow) q.meow = true; }
    this.world.step(TICK); for (const s of this.seats.values()) s.ev.push(...this.world.events.filter((e) => !('to' in e) || e.to === s.pid)); this.world.events = [];
    if (++this.n % SNAP === 0) for (const s of this.seats.values()) this.snap(s);
  }
  private snap(s: Seat) { const f = frameFor(this.world, s.pid, 1, 85); f.events = s.ev; s.ev = []; this.tell(s.peer, { t: 'snap', ack: s.ack, self: this.world.cat(f.me.cat)!.m, f }); }
  private tell(p: Peer, m: ServerMsg) { p.send(JSON.stringify(m, (_k, v: unknown) => (typeof v === 'number' && !Number.isInteger(v) ? Math.round(v * 1e4) / 1e4 : v))); }
  private refuse(p: Peer, why: string) { this.tell(p, { t: 'no', why }); p.close(); }
}
