import { readFileSync } from "node:fs";
const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]));
const { start, play } = instance.exports;
for (const [s, name] of ["rock", "synthwave", "pop"].entries()) {
  for (const high of [1, 0]) {
    const t = performance.now();
    start(s, high);
    const boot = performance.now() - t;
    play(2000); // let the compiler warm up
    const n = 15000; // 40 s of music in blocks of 128 frames
    const t2 = [];
    for (let i = 0; i < n; i++) {
      const a = performance.now();
      play(1);
      t2.push(((performance.now() - a) / (128 / 48)) * 100);
    }
    t2.sort((a, b) => a - b);
    const at = (q) => t2[Math.floor(n * q)].toFixed(1);
    console.log(`${name} ${high ? "high" : "low"}: median ${at(0.5)} %, 99 of 100 under ${at(0.99)} %, `
      + `999 of 1000 under ${at(0.999)} % of real time; start ${boot.toFixed(0)} ms`);
  }
}
