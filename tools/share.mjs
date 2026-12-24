// Draws the pictures that messengers show next to a link: one per club and competition, in `web/share`.
// They carry no numbers and no sentences, so they never grow old and fit every language.
//   node tools/share.mjs     again after a new crest or a new club; needs Microsoft Edge
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const web = pathToFileURL(join(process.cwd(), 'web')).href;
const leagues = { 'serie-a': 'Serie A', 'premier-league': 'Premier League', bundesliga: 'Bundesliga', 'la-liga': 'La Liga', 'champions-league': 'Champions League' };
const text = s => s.replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`);
const jobs = new Map([['calciometro', `<div class="balls">${Object.keys(leagues).map(l => `<img src="${web}/balls/${l}-still.webp">`).join('')}</div>`]]);
for (const [id, name] of Object.entries(leagues)) {
  jobs.set(id, `<img class="ball" src="${web}/balls/${id}-still.webp"><h1>${name}</h1>`);
  for (const t of JSON.parse(readFileSync(`data/${id}/season.json`, 'utf8')).teams) {
    if (jobs.has(t.id) || !existsSync(`web/crests/${t.id}.webp`)) continue;
    const glow = /^#[0-9a-f]{6}$/i.test(t.colors[0] ?? '') ? t.colors[0] : '#0071e3';
    jobs.set(t.id, `<i style="--glow:${glow}"></i><span class="crest ${t.id}"><img src="${web}/crests/${t.id}.webp"></span><h1>${text(t.shortName ?? t.name)}</h1>`);
  }
}
const page = `<!doctype html><meta charset="utf-8"><style>
@font-face{font-family:Inter;src:url("${web}/fonts/inter-latin-opsz-normal.woff2");font-weight:100 900}
body{margin:0;width:1200px;height:630px;overflow:hidden;background:#000;color:#f5f5f7;font-family:Inter;position:relative}
main{position:absolute;inset:0 80px 70px;display:flex;align-items:center;justify-content:center;gap:72px}
h1{position:relative;font-size:92px;line-height:1.05;letter-spacing:-.035em;font-weight:600;margin:0;max-width:620px}
i{position:absolute;inset:-200px;background:radial-gradient(circle at 34% 50%,var(--glow),#0000 46%);opacity:.5}
.crest{position:relative;flex:none;width:300px;height:300px;display:grid;place-items:center}.crest img{max-width:300px;max-height:300px;min-height:220px;object-fit:contain}
.JUV img{filter:invert(1)}.NAP img{background:radial-gradient(circle closest-side,#fff 97%,#fff0)}
.ball{width:340px}.balls{display:flex;gap:28px}.balls img{width:190px}
footer{position:absolute;inset:auto 0 44px;display:flex;justify-content:center;align-items:center;gap:16px;font-size:34px;font-weight:600;letter-spacing:-.02em}footer img{width:46px}
</style><main></main><footer><img src="${web}/favicon.svg">Calciometro</footer>`;

const dir = mkdtempSync(join(tmpdir(), 'share-')), file = join(dir, 'page.html'), port = 9390;
writeFileSync(file, page);
mkdirSync('web/share', { recursive: true });
const edge = spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', '--disable-gpu', '--no-first-run', '--allow-file-access-from-files', `--user-data-dir=${join(dir, 'profile')}`, `--remote-debugging-port=${port}`, pathToFileURL(file).href], { stdio: 'ignore' });
try {
  let tab;
  for (let i = 0; i < 80 && !tab; i++) { await new Promise(r => setTimeout(r, 250)); tab = await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json()).then(l => l.find(t => t.type === 'page')).catch(() => null); }
  const ws = new WebSocket(tab.webSocketDebuggerUrl), open = new Map();
  await new Promise(r => ws.onopen = r);
  let id = 0;
  ws.onmessage = m => { const d = JSON.parse(m.data); open.get(d.id)?.(d.result); open.delete(d.id); };
  const send = (method, params = {}) => new Promise(r => { open.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 630, deviceScaleFactor: 1, mobile: false });
  for (const [name, html] of jobs) {
    const drawn = await send('Runtime.evaluate', { awaitPromise: true, returnByValue: true, expression: `(async()=>{document.querySelector('main').innerHTML=${JSON.stringify(html)};await document.fonts.load('600 92px Inter');await Promise.all([...document.images].map(i=>i.decode()));const h=document.querySelector('h1');for(let s=92;h&&h.scrollWidth>h.clientWidth&&s>50;s-=4)h.style.fontSize=s+'px';await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));return true})()` });
    if (drawn.result?.value !== true) throw new Error(`${name}: ${JSON.stringify(drawn).slice(0, 300)}`);
    const shot = await send('Page.captureScreenshot', { format: 'jpeg', quality: 84 });
    writeFileSync(`web/share/${name}.jpg`, Buffer.from(shot.data, 'base64'));
  }
  console.log(jobs.size, 'pictures');
} finally { edge.kill(); }
