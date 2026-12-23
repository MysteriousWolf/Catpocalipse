/** Story objectives. Progress lives with the player's own world, so the campaign is fully playable offline. */
export interface Stats { eaten: number; friends: number; posts: number; roof: number; caught: number; takeovers: number; defended: number; leaders: string[]; broken: number }
export const newStats = (): Stats => ({ eaten: 0, friends: 0, posts: 0, roof: 0, caught: 0, takeovers: 0, defended: 0, leaders: [], broken: 0 });
export interface MissionCtx { s: Stats; clan: number; turf: number; total: number }
export interface Mission { id: string; title: string; text: string; goal: number; value: (c: MissionCtx) => number; reward: number }
export const MISSIONS: Mission[] = [
  { id: 'scraps', title: 'Scraps', text: 'You have not eaten since yesterday. Knock over a bin or catch something, then eat.', goal: 1, value: (c) => c.s.eaten, reward: 10 },
  { id: 'blink', title: 'Slow blink', text: 'Find a stray. Creep up, slow blink, bring food if they are nervous. Win one over.', goal: 1, value: (c) => c.s.friends, reward: 20 },
  { id: 'corner', title: 'A corner of your own', text: 'Mark all three scent posts in an unclaimed block to make it yours.', goal: 1, value: (c) => c.turf, reward: 25 },
  { id: 'roof', title: 'High ground', text: 'Get up onto a roof. Try drainpipes, ivy, or a shed and a good leap.', goal: 1, value: (c) => c.s.roof, reward: 15 },
  { id: 'hunt', title: 'Night hunting', text: 'Catch three mice or pigeons. Crouch, wait, pounce.', goal: 3, value: (c) => c.s.caught, reward: 20 },
  { id: 'numbers', title: 'Strength in numbers', text: 'Grow the clan to four cats, counting you.', goal: 4, value: (c) => c.clan, reward: 30 },
  { id: 'war', title: 'First blood', text: 'Mark a rival post to start a turf war, then rout the defenders.', goal: 1, value: (c) => c.s.takeovers, reward: 50 },
  { id: 'hold', title: 'Hold the line', text: 'They will want it back. Win a defence of your own turf.', goal: 1, value: (c) => c.s.defended, reward: 50 },
  { id: 'rusty', title: 'Rusty', text: 'Break the Dockyard Toms: beat Rusty in his yard.', goal: 1, value: (c) => +c.s.leaders.includes('Rusty'), reward: 90 },
  { id: 'duchess', title: 'The Duchess', text: 'Beat Duchess at Belvedere Court.', goal: 1, value: (c) => +c.s.leaders.includes('Duchess'), reward: 90 },
  { id: 'soot', title: 'Lights out', text: 'Beat Soot in Mallow Park.', goal: 1, value: (c) => +c.s.leaders.includes('Soot'), reward: 90 },
  { id: 'all', title: 'Catpocalypse', text: 'Every block. Every post. Yours.', goal: 16, value: (c) => c.turf, reward: 500 },
];
