// Drives a private headless Edge: visits every page in three languages and reports what is broken.
import { spawn } from 'node:child_process';
import { writeFileSync, mkdirSync } from 'node:fs';
const [base, dir, only] = [process.argv[2], process.argv[3], Number(process.argv[4])];
const [out, port] = [`${dir}/${only}`, 9380 + only];
mkdirSync(out, { recursive: true });
const edge = spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', '--disable-gpu', '--no-first-run', `--user-data-dir=${out}/profile`, `--remote-debugging-port=${port}`, '--window-size=1360,850', 'about:blank'], { stdio: 'ignore' });
const sleep = ms => new Promise(r => setTimeout(r, ms));
let targets; for (let i = 0; i < 60 && !targets; i++) { await sleep(250); targets = await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json()).catch(() => null); }
const teams = 'ATA BOL CAG COM FIO FRO GEN INT JUV LAZ LEC MIL MON NAP PAR ROM SAS TOR UDI VEN'.split(' ');
const pages = ['season', 'forecast', 'forecast/play', 'forecast/history', 'players', 'transfers', 'moments', 'duel', 'method', 'match/COM-LEC', 'player/ROM%3ADonyell_Malen', 'nope', ''];
const jobs = [['de',1841,1000,'dark',[]],['de',1148,900,'light',[]],['it',390,844,'light',[]]]; const old = [['de', 390, 844, 'light', [...teams.map(t => 'team/' + t), ...pages]], ['it', 390, 844, 'dark', [...pages, 'team/COM', 'team/FRO', 'team/SAS']], ['en', 1360, 850, 'light', [...pages, 'team/COM', 'team/FRO']], ['de', 834, 1112, 'dark', pages]];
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
  const bad = [], titles = [];
  for (const page of ['moments', '']) {
  await send('Page.navigate', { url: base + '?x=' + page.length + '#/' + page });
  await js(`for(let i=0;i<120&&!document.querySelector('.reel');i++) await new Promise(r=>setTimeout(r,100)); await new Promise(r=>setTimeout(r,900));`);
  titles.push(page + ' ' + await js(`const w=ms=>new Promise(r=>setTimeout(r,ms)); const out=[];
    for(const reel of document.querySelectorAll('.reel')){ const box=reel.previousElementSibling?.querySelector('.steps')||reel.nextElementSibling?.querySelector('.steps'); const [l,r]=box.querySelectorAll('button');
      reel.scrollIntoView({block:'center'}); await w(200); let n=0; const start=[l.disabled,r.disabled]; while(!r.disabled&&n<30){r.click();n++;await w(650);} const k=reel.lastElementChild.getBoundingClientRect(); const end=[l.disabled,r.disabled]; const vis=k.left>=-1&&k.right<=innerWidth+1; let m=0; while(!l.disabled&&m<30){l.click();m++;await w(650);}
      const h=r.getBoundingClientRect(); out.push([reel.children.length+' Videos',getComputedStyle(box).display,start.join('/'),n+' Klicks',end.join('/'),vis?'letztes ganz sichtbar':'LETZTES ABGESCHNITTEN',m+' zurück',Math.round(reel.scrollLeft),Math.round(h.width)].join(' ')); }
    return out.join(' || ')+' quer:'+(document.documentElement.scrollWidth>innerWidth)`));
  await js(page?`scrollTo(0,0); await new Promise(r=>setTimeout(r,300))`:`document.querySelector('.reel').scrollIntoView({block:'center'}); await new Promise(r=>setTimeout(r,500))`);
  const s = await send('Page.captureScreenshot', { format: 'jpeg', quality: 80 }); writeFileSync(`${out}/${page||'home'}.jpg`, Buffer.from(s.result.data, 'base64')); }
  await Promise.race([send('Browser.close'), sleep(1500)]);
  return { lang, w, scheme, seiten: routes.length, bad, errors: [...new Set(errors)], titles: titles.join(', ') };
};
try { console.log(JSON.stringify(await run(jobs[only], only))); } finally { edge.kill(); }
process.exit(0);
