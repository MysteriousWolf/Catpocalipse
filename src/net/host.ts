import type { Town } from '../sim/town';
import { World, TICK, type Order, type PlayerInput, type SaveData } from '../sim/world';
import type { Frame } from './protocol';
import { frameFor } from './view';

/** Whoever owns the truth. The game client only ever talks to this. */
export interface Host {
  readonly kind: 'local' | 'remote'; readonly town: Town;
  /** Advances by real time and returns what to draw. Consumes one-shot buttons in `input`. */
  update(dt: number, input: PlayerInput): Frame;
  order(o: Order): void;
  save(): SaveData | null;
  close(): void;
}
export interface Profile { name: string; clan: string; color: number; look: number }

/** Your own world, running in this tab: missions, clans and wars all work offline. */
export class LocalHost implements Host {
  readonly kind = 'local'; readonly world: World; private acc = 0; private pid: number; paused = false;
  constructor(p: Profile, save?: SaveData) { this.world = new World(save?.seed ?? 9); this.pid = this.world.addPlayer(save?.name ?? p.name, save?.clan ?? p.clan, save?.color ?? p.color, save?.look ?? p.look, save).id; }
  get town() { return this.world.town; }
  update(dt: number, input: PlayerInput): Frame {
    const w = this.world; w.players.get(this.pid)!.input = input;
    if (!this.paused) { this.acc = Math.min(this.acc + dt, 0.1); while (this.acc >= TICK) { w.step(TICK); this.acc -= TICK; } }
    const f = frameFor(w, this.pid, this.acc / TICK); w.events = []; return f;
  }
  order(o: Order) { this.world.order(this.world.players.get(this.pid)!, o); }
  save() { return this.world.save(this.pid); }
  close() {}
}
