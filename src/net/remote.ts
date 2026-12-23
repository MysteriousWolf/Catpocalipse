import { Collision } from '../sim/collision';
import { lerp, wrapAngle } from '../sim/math';
import { newMove, stepMove, type MoveState } from '../sim/move';
import { buildTown, type Town } from '../sim/town';
import { TICK, type GameEvent, type Order, type PlayerInput } from '../sim/world';
import type { Host, Profile } from './host';
import { BTN, PROTOCOL, type ClientMsg, type Frame, type InputMsg, type ServerMsg } from './protocol';

/**
 * Hosted play. Your own cat is predicted with the same stepMove the server runs and
 * reconciled on every snapshot; everyone else is interpolated slightly in the past.
 */
export class RemoteHost implements Host {
  readonly kind = 'remote'; readonly town: Town; private acc = 0; private seq = 0; private pending: InputMsg[] = []; private out: InputMsg[] = []; private snaps: { at: number; f: Frame }[] = []; private me: MoveState = newMove(0, 0, 0); private prev = { x: 0, y: 0, z: 0, yaw: 0 }; private events: GameEvent[] = []; private err = { x: 0, y: 0, z: 0 };
  onClose?: (why: string) => void;
  private constructor(private ws: WebSocket, w: Extract<ServerMsg, { t: 'welcome' }>, first: Extract<ServerMsg, { t: 'snap' }>) {
    this.town = buildTown(w.seed); for (const id of w.dead) this.mark(id, true); this.take(first);
    ws.onmessage = (e) => { const m = JSON.parse(e.data as string) as ServerMsg; if (m.t === 'snap') this.take(m); }; ws.onclose = () => this.onClose?.('Lost the connection to the server.');
  }
  static connect(url: string, p: Profile): Promise<RemoteHost> {
    return new Promise((ok, no) => {
      const ws = new WebSocket(url); let w: Extract<ServerMsg, { t: 'welcome' }> | null = null; const fail = (s: string) => { ws.onclose = null; ws.close(); no(new Error(s)); }; const timer = setTimeout(() => fail('The server did not answer.'), 8000);
      ws.onopen = () => ws.send(JSON.stringify({ t: 'join', v: PROTOCOL, ...p } satisfies ClientMsg)); ws.onerror = () => { clearTimeout(timer); fail('Could not reach that server.'); };
      ws.onmessage = (e) => { const m = JSON.parse(e.data as string) as ServerMsg; if (m.t === 'no') { clearTimeout(timer); fail(m.why); } else if (m.t === 'welcome') w = m; else if (w) { clearTimeout(timer); ok(new RemoteHost(ws, w, m)); } };
    });
  }
  private mark(item: number, dead: boolean) { const it = this.town.items[item]; if (!it) return; it.dead = dead; for (const id of it.prims) this.town.col.prims[id].dead = dead; }
  private take(m: Extract<ServerMsg, { t: 'snap' }>) {
    this.snaps.push({ at: performance.now(), f: m.f }); if (this.snaps.length > 12) this.snaps.shift(); this.events.push(...m.f.events);
    for (const e of m.f.events) if (e.k === 'break') this.mark(e.item, e.v > 0);
    const b = { ...this.me }; this.pending = this.pending.filter((i) => i.seq > m.ack); this.me = { ...m.self }; for (const i of this.pending) this.sim(i);
    const ex = b.x - this.me.x, ey = b.y - this.me.y, ez = b.z - this.me.z; if (Math.hypot(ex, ey, ez) < 1.5) { this.err.x += ex; this.err.y += ey; this.err.z += ez; } else this.err = { x: 0, y: 0, z: 0 };
  }
  private sim(i: InputMsg) { stepMove(this.me, { mx: i.mx, mz: i.mz, sprint: !!(i.b & BTN.sprint), crouch: !!(i.b & BTN.crouch), jump: !!(i.b & BTN.jump) }, TICK, this.town.col as Collision, this.mods(), []); }
  /** Must match World.move, or prediction drifts. */
  private mods() { const c = this.snaps.at(-1)?.f.cats.find((q) => q.id === this.snaps.at(-1)!.f.me.cat); if (!c) return { speed: 1, jump: 1 }; const lame = Math.max(...c.wounds), big = 1 - c.girth * 12; return { speed: (1 - lame * 0.45) * big * (0.94 + c.scale * 0.06), jump: (1 - lame * 0.4) * big }; }
  update(dt: number, input: PlayerInput): Frame {
    this.acc = Math.min(this.acc + dt, 0.1);
    while (this.acc >= TICK) {
      this.acc -= TICK; let b = 0; for (const k of Object.keys(BTN) as (keyof typeof BTN)[]) if (input[k]) b |= BTN[k]; input.attack = input.hiss = input.blink = input.meow = false;
      const i: InputMsg = { seq: ++this.seq, mx: +input.mx.toFixed(3), mz: +input.mz.toFixed(3), b }; this.prev = { x: this.me.x, y: this.me.y, z: this.me.z, yaw: this.me.yaw }; this.sim(i); this.pending.push(i); this.out.push(i); if (this.pending.length > 180) this.pending.shift();
    }
    if (this.out.length >= 2 && this.ws.readyState === 1) { this.ws.send(JSON.stringify({ t: 'in', q: this.out } satisfies ClientMsg)); this.out = []; }
    const now = performance.now() - 130; let i = this.snaps.length - 1; while (i > 0 && this.snaps[i].at > now) i--; const A = this.snaps[i], C = this.snaps[Math.min(i + 1, this.snaps.length - 1)], t = C.at > A.at ? Math.min(1, Math.max(0, (now - A.at) / (C.at - A.at))) : 1;
    const old = new Map(A.f.cats.map((c) => [c.id, c])), a = this.acc / TICK, k = Math.exp(-dt * 12); this.err.x *= k; this.err.y *= k; this.err.z *= k;
    const cats = C.f.cats.map((c) => { if (c.id === C.f.me.cat) { const m = this.me; return { ...c, ...m, x: lerp(this.prev.x, m.x, a) + this.err.x, y: lerp(this.prev.y, m.y, a) + this.err.y, z: lerp(this.prev.z, m.z, a) + this.err.z, yaw: this.prev.yaw + wrapAngle(m.yaw - this.prev.yaw) * a }; } const o = old.get(c.id); return o ? { ...c, x: lerp(o.x, c.x, t), y: lerp(o.y, c.y, t), z: lerp(o.z, c.z, t), yaw: o.yaw + wrapAngle(c.yaw - o.yaw) * t } : c; });
    const ot = new Map(A.f.traffic.map((q) => [q.id, q])), traffic = C.f.traffic.map((q) => { const o = ot.get(q.id); return o ? { ...q, x: lerp(o.x, q.x, t), z: lerp(o.z, q.z, t), yaw: o.yaw + wrapAngle(q.yaw - o.yaw) * t } : q; });
    const events = this.events; this.events = []; return { ...C.f, cats, traffic, events };
  }
  order(o: Order) { this.ws.send(JSON.stringify({ t: 'order', o } satisfies ClientMsg)); }
  save() { return null; }
  close() { this.ws.onclose = null; this.ws.close(); }
}
