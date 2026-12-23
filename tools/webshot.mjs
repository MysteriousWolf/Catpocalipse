// Picture of the browser build: node tools/webshot.mjs <folder with index.html> <out.png> [query] [seconds]
// Only this set of flags presents a WebGPU canvas in headless Chromium without a graphics card.
import { createServer } from 'node:http'; import { readFile } from 'node:fs/promises'; import { extname, join, normalize } from 'node:path'; import { createRequire } from 'node:module';
const pw = createRequire('/opt/node22/lib/node_modules/')('playwright'), [dir, out, query = '', secs = '15'] = process.argv.slice(2);
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const srv = createServer(async (q, r) => { try { const f = normalize(new URL(q.url, 'http://x').pathname); const d = await readFile(join(dir, f === '/' ? 'index.html' : f)); r.writeHead(200, { 'content-type': types[extname(f === '/' ? '.html' : f) || '.html'] ?? 'application/octet-stream' }); r.end(d); } catch { r.writeHead(404); r.end(); } }).listen(0, '127.0.0.1');
await new Promise((r) => srv.once('listening', r));
const b = await pw.chromium.launch({ args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan,VulkanFromANGLE,DefaultANGLEVulkan', '--use-angle=vulkan'] });
const p = await b.newPage({ viewport: { width: 640, height: 360 } }); let bad = 0;
p.on('console', (m) => { const t = m.text(); if (/ERROR|panicked|LOST/.test(t)) { bad++; console.log(t.slice(0, 700)); } }); p.on('pageerror', (e) => { bad++; console.log('page error:', e.message.slice(0, 400)); });
await p.goto(`http://127.0.0.1:${srv.address().port}/?${query}`); await p.waitForTimeout(+secs * 1000); await p.screenshot({ path: out }); await b.close(); srv.close(); console.log(bad ? `${bad} errors` : 'no errors'); process.exit(bad ? 1 : 0);
