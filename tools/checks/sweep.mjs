// Drives a private headless Edge: visits every page in three languages and reports what is broken.
import { spawn } from 'node:child_process';
import { writeFileSync, mkdirSync } from 'node:fs';
const [base, dir, only] = [process.argv[2], process.argv[3], Number(process.argv[4])];
const [out, port] = [`${dir}/${only}`, 9340 + only];
mkdirSync(out, { recursive: true });
const edge = spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', '--disable-gpu', '--no-first-run', `--user-data-dir=${out}/profile`, `--remote-debugging-port=${port}`, '--window-size=1360,850', 'about:blank'], { stdio: 'ignore' });
const sleep = ms => new Promise(r => setTimeout(r, ms));
let targets; for (let i = 0; i < 60 && !targets; i++) { await sleep(250); targets = await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json()).catch(() => null); }
const teams = 'ATA BOL CAG COM FIO FRO GEN INT JUV LAZ LEC MIL MON NAP PAR ROM SAS TOR UDI VEN'.split(' ');
const pages = ['matches', 'season', 'forecast', 'forecast/play', 'forecast/history', 'players', 'transfers', 'moments', 'duel', 'method', 'match/COM-LEC', 'player/ROM%3ADonyell_Malen', 'nope', ''];
const jobs = [['de', 390, 844, 'light', [...teams.map(t => 'team/' + t), ...pages]], ['it', 390, 844, 'dark', [...pages, 'team/COM', 'team/FRO', 'team/SAS']], ['en', 1360, 850, 'light', [...pages, 'team/COM', 'team/FRO']], ['de', 834, 1112, 'dark', pages]];
const run = async ([lang, w, h, scheme, routes], nr) => {
  const t = targets.find(t => t.type === 'page');
  const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
  let id = 0; const open = new Map(), errors = [];
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { open.get(d.id)(d); open.delete(d.id); }
    if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description?.slice(0, 200) || d.params.exceptionDetails.text);
    if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') errors.push(d.params.args.map(a => a.value || a.description).join(' ').slice(0, 200));
    if (d.method === 'Network.responseReceived' && d.params.response.status >= 400) errors.push(d.params.response.status + ' ' + d.params.response.url);
    if (d.method === 'Network.loadingFailed' && !d.params.canceled) errors.push('failed ' + d.params.errorText + ' ' + d.params.type); };
  const send = (method, params = {}) => new Promise(r => { open.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  const js = async code => { const r = await send('Runtime.evaluate', { expression: `(async()=>{${code}})()`, awaitPromise: true, returnByValue: true }); return r.result?.exceptionDetails ? 'FEHLER ' + JSON.stringify(r.result.exceptionDetails).slice(0, 300) : r.result?.result?.value; };
  await send('Runtime.enable'); await send('Network.enable'); await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: w < 700 });
  await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }] });
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `localStorage.setItem('lang','${lang}')` });
  await send('Page.navigate', { url: base + '#/season' });
  await js(`for(let i=0;i<120&&!document.querySelector('main h1');i++) await new Promise(r=>setTimeout(r,100));`);
  const bad = [], titles = []; const began = Date.now();
  for (const r of routes) {
    if (Date.now() - began > 60000) { bad.push(['zu langsam, ab hier nicht geprüft', r]); break; }
    const res = await js(`const wait=ms=>new Promise(r=>setTimeout(r,ms)); location.hash='#/${r}'; const ok=true; await wait(${r === 'forecast/play' ? 2200 : 420});
      const seen=[]; const look=tag=>{const w=document.documentElement.scrollWidth, broken=[...document.images].filter(i=>i.complete&&!i.naturalWidth).map(i=>i.src), h=document.querySelector('main h1')?.textContent; const cut=[...document.querySelectorAll('.lineup text')].filter(t=>{const b=t.getBoundingClientRect();return b.left<0||b.right>innerWidth}).map(t=>t.textContent); if(!ok||w>innerWidth||broken.length||!h||cut.length) seen.push([tag,ok,w,broken,h,cut]);}; look('${r}');
      if('${r}'.startsWith('team/')) for(const i of [1,2]){document.querySelectorAll('main header .choice button')[i].click(); await wait(200); look('${r} tab '+i);}
      return JSON.stringify([seen,document.title,'${r}'==='forecast/play'?[...document.querySelectorAll('main .fine')].map(e=>e.textContent).join(' | '):''])`);
    if (!res || res.startsWith('FEHLER')) { bad.push([r, res]); continue; }
    const [seen, title, note] = JSON.parse(res); bad.push(...seen); titles.push(title.split(' | ')[0]); if (note) titles.push('[' + note + ']');
  }
  const shot = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${out}/${nr}-${lang}-${w}.png`, Buffer.from(shot.result.data, 'base64'));
  await Promise.race([send('Browser.close'), sleep(1500)]);
  return { lang, w, scheme, seiten: routes.length, bad, errors: [...new Set(errors)], titles: titles.join(', ') };
};
try { console.log(JSON.stringify(await run(jobs[only], only))); } finally { edge.kill(); }
process.exit(0);
