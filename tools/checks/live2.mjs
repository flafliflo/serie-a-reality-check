// Drives a private headless Edge: visits every page in three languages and reports what is broken.
import { spawn } from 'node:child_process';
import { writeFileSync, mkdirSync } from 'node:fs';
const [base, dir, only] = [process.argv[2], process.argv[3], Number(process.argv[4])];
const [out, port] = [`${dir}/${only}`, 9470 + only];
mkdirSync(out, { recursive: true });
const edge = spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', '--ignore-gpu-blocklist','--enable-gpu','--use-angle=d3d11', '--no-first-run', `--user-data-dir=${out}/profile`, `--remote-debugging-port=${port}`, '--window-size=1360,850', 'about:blank'], { stdio: 'ignore' });
const sleep = ms => new Promise(r => setTimeout(r, ms));
let targets; for (let i = 0; i < 60 && !targets; i++) { await sleep(250); targets = await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json()).catch(() => null); }
const teams = 'ATA BOL CAG COM FIO FRO GEN INT JUV LAZ LEC MIL MON NAP PAR ROM SAS TOR UDI VEN'.split(' ');
const pages = ['season', 'forecast', 'forecast/play', 'forecast/history', 'players', 'transfers', 'moments', 'duel', 'method', 'match/COM-LEC', 'player/ROM%3ADonyell_Malen', 'nope', ''];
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
  await send('Page.navigate', { url: base + '#/match/' + process.argv[5] });
  await js(`for(let i=0;i<120&&!document.querySelector('main h1');i++) await new Promise(r=>setTimeout(r,100)); await new Promise(r=>setTimeout(r,2500));`);
  const bad = [], titles = [];
  const shot = async n => { const s = await send('Page.captureScreenshot', { format: 'jpeg', quality: 85 }); writeFileSync(`${out}/${n}.jpg`, Buffer.from(s.result.data, 'base64')); };
  await shot('idle');
  const click = `[...document.querySelectorAll('main button')].find(b=>/Stadion|stadium|stadio/i.test(b.textContent))`;
  titles.push(await js(`const w=ms=>new Promise(r=>setTimeout(r,ms)); const out=[]; const go=()=>${click};
    go().click(); const t0=performance.now(); await w(400); let n=0,run=true,worst=0,last=t0; const f=t=>{n++;if(t-last>60)out.push("Ruckler "+Math.round(t-last)+" ms bei "+((t-t0)/1000).toFixed(1)+" s");worst=Math.max(worst,t-last);last=t;if(run)requestAnimationFrame(f)}; requestAnimationFrame(f);
    while(performance.now()-t0<34000&&!document.querySelector('main iframe')&&!(document.querySelector('.flight-intro')&&!document.querySelector('.flight-skip')))await w(50);
    run=false; const T=performance.now()-t0; out.push('Dauer '+(T/1000).toFixed(1)+' s, '+Math.round(n/T*1000)+' Bilder/s, längstes '+Math.round(worst)+' ms, Video '+(document.querySelector('main iframe')?.src.slice(0,60)||'keins')+', Fläche weg '+!document.querySelector('main canvas'));
    location.hash='#/method'; await w(400); location.hash='#/match/${process.argv[5]}'; await w(700); go().click(); await w(1500); document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true})); await w(300); out.push('Escape '+!document.querySelector('.flight-skip'));
    location.hash='#/method'; await w(400); location.hash='#/match/${process.argv[5]}'; await w(700); go().click(); await w(900); location.hash='#/method'; await w(900); out.push('Verlassen ok '+!!document.querySelector('main h1')); return out.join(' | ')`));
  await Promise.race([send('Browser.close'), sleep(1500)]);
  return { lang, w, scheme, bad, errors: [...new Set(errors)], titles: titles.join(', ') };
};
try { console.log(JSON.stringify(await run(jobs[only], only))); } finally { edge.kill(); }
process.exit(0);
