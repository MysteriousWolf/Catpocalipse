export interface Quality { level: 0 | 1 | 2; name: string; shells: [number, number, number, number]; strands: number; shadow: number; shadowR: number; view: number; grass: number; normals: boolean; pixel: number; aa: boolean; lights: number; aniso: number; cats: number }
export const PRESETS: Quality[] = [
  { level: 0, name: 'Low', shells: [12, 7, 4, 2], strands: 2600, shadow: 1024, shadowR: 11, view: 0.6, grass: 5000, normals: true, pixel: 1.25, aa: true, lights: 2, aniso: 2, cats: 9 },
  { level: 1, name: 'Medium', shells: [18, 11, 6, 3], strands: 10000, shadow: 2048, shadowR: 17, view: 0.85, grass: 16000, normals: true, pixel: 1.5, aa: true, lights: 4, aniso: 4, cats: 16 },
  { level: 2, name: 'High', shells: [26, 15, 8, 4], strands: 24000, shadow: 3072, shadowR: 24, view: 1.2, grass: 42000, normals: true, pixel: 2, aa: true, lights: 6, aniso: 8, cats: 26 },
];
export const isTouch = () => matchMedia('(pointer: coarse)').matches;
/** A first guess from the device. Dynamic resolution handles the rest, and the player can override it. */
export function autoQuality(): 0 | 1 | 2 { if (isTouch()) return 0; const n = navigator as Navigator & { deviceMemory?: number }; return (n.hardwareConcurrency ?? 4) >= 8 && (n.deviceMemory ?? 8) >= 8 ? 2 : 1; }
