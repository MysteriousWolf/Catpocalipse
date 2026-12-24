import { readFileSync } from "node:fs";
const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]));
const { start, play } = instance.exports;
let t = performance.now();
const n = start();
console.log(`start: ${n} recordings in ${(performance.now() - t).toFixed(0)} ms`);
for (const cats of [1, 4, 10]) {
  play(2000, cats);
  t = performance.now();
  play(8000, cats);
  const secs = (8000 * 128) / 48000;
  console.log(`${cats} cats: ${(((performance.now() - t) / 1000 / secs) * 100).toFixed(1)} % of real time`);
}
