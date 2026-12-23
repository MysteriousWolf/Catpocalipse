/**
 * Coats are expressed as (simplified) feline coat genetics, then turned into shader
 * parameters. Alleles follow the usual loci: B (eumelanin), D (dilution), A (agouti),
 * T (tabby pattern: Ticked / Mackerel / Blotched), O (orange, X-linked, so tortoiseshell
 * needs two X), S (white spotting), C (colourpoint), L (hair length).
 */
export interface Coat {
  base: number; stripe: number; band: number; alt: number;
  /** 0 solid, 1 mackerel, 2 blotched, 3 ticked */
  pattern: number;
  tabby: number; white: number; tortie: number; point: number;
  furLength: number; eye: number; nose: number; pad: number;
}
const rng = (seed: number) => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };

export function coatFromSeed(seed: number): Coat {
  const r = rng(seed * 7919 + 13);
  const dilute = r() < 0.24, orange = r() < 0.26, agouti = orange || r() < 0.58;
  const female = r() < 0.5, tortie = !orange && female && r() < 0.24, point = !orange && !tortie && r() < 0.06;
  const choc = !orange && r() < 0.08, pt = r();
  const white = r() < 0.5 ? 0 : r() < 0.6 ? 0.18 + r() * 0.25 : 0.45 + r() * 0.4;
  let base: number, stripe: number, band: number;
  if (orange) [base, stripe, band] = dilute ? [0xcfae8c, 0xb58b62, 0xe6d3ba] : [0xc07a3a, 0x8f4a18, 0xe0ac70];
  else if (agouti) [base, stripe, band] = dilute ? [0x8c8a88, 0x55575c, 0xb9b2a6] : choc ? [0x86654a, 0x46301f, 0xb79a78] : [0x65533f, 0x17120f, 0xa08763];
  else { base = dilute ? 0x565a63 : choc ? 0x3b271c : 0x131212; stripe = dilute ? 0x4b4f58 : choc ? 0x2e1e15 : 0x0c0b0b; band = dilute ? 0x6d727c : choc ? 0x4e3527 : 0x221f1e; }
  if (point) { base = 0xcbb9a0; stripe = dilute ? 0x6a6a72 : 0x35271f; band = 0xe0d4c0; }
  const eyes = [0x9aa63c, 0xb98a2a, 0x86a35a, 0xc27a1e, 0xa3a043];
  return {
    base, stripe, band, alt: dilute ? 0xc9a684 : 0xb56a2c,
    pattern: pt < 0.55 ? 1 : pt < 0.88 ? 2 : 3, tabby: point ? 0 : agouti ? 1 : 0.1, white, tortie: tortie ? 1 : 0, point: point ? 1 : 0,
    furLength: r() < 0.16 ? 1.55 + r() * 0.3 : 0.9 + r() * 0.25,
    eye: point ? 0x5b86c4 : eyes[Math.floor(r() * eyes.length)],
    nose: orange || white > 0.4 ? 0xc98078 : agouti ? 0x8e4f48 : 0x2a2322, pad: orange || white > 0.4 ? 0xb87870 : 0x2d2422,
  };
}
export const BROWN_TABBY: Coat = { base: 0x65533f, stripe: 0x17120f, band: 0xa08763, alt: 0xb56a2c, pattern: 1, tabby: 1, white: 0.14, tortie: 0, point: 0, furLength: 1, eye: 0x8f9a3a, nose: 0x6e403a, pad: 0x2d2422 };
