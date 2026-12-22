// Drives a private headless Edge: opens pages of every competition in three languages and reports what is broken.
//   cargo run -p xtask -- serve     in another window, then
//   node tools/checks/sweep.mjs <folder for pictures> [part of the address]
// Every competition is opened once; its other pages are reached by clicks on links, as readers do.
import { spawn } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
const [dir, only] = [process.argv[2], process.argv[3] ?? ''];
const site = 'http://localhost:5190', base = '/serie-a-reality-check/';
mkdirSync(dir, { recursive: true });
const sleep = ms => new Promise(r => setTimeout(r, ms));

// Every page that exists once, and a spread of clubs, players and games.
const paths = [...readFileSync('dist/sitemap.xml', 'utf8').matchAll(/<loc>https:\/\/[^/]+([^<]+)/g)].map(m => m[1]).filter(p => p !== base);
const words = { matches: ['matches', 'spiele', 'partite'], teams: ['clubs', 'klubs', 'club', 'squadre'], players: ['players', 'spieler', 'giocatori'] };
const jobs = [];
const looks = { en: [1360, 850, 'light'], de: [390, 844, 'light'], it: [390, 844, 'dark'] };
for (const lang of ['en', 'de', 'it']) {
  const mine = paths.filter(p => p.startsWith(base + lang + '/')), groups = new Map();
  for (const p of mine) { const s = p.slice(base.length).split('/').filter(Boolean); const key = s.length > 3 ? s.slice(1, 3).join('/') : 'single'; groups.set(key, [...(groups.get(key) ?? []), p]); }
  const list = [];
  for (const [key, all] of groups) {
    const clubs = words.teams.includes(key.split('/')[1]);
    const n = key === 'single' || (clubs && lang === 'de') ? all.length : clubs ? 3 : 6;
    for (let i = 0; i < Math.min(n, all.length); i++) list.push(all[Math.floor(i * all.length / Math.min(n, all.length))]);
  }
  for (const l of ['serie-a', 'premier-league', 'bundesliga']) { const f = mine.find(p => p.includes(`/${l}/`) && /\/(forecast|prognose|previsione)\/$/.test(p)); if (f) list.push(f + '?play', f + '?history'); }
  list.push(`${base}${lang}/nope/`, `${base}${lang}/serie-a/nope/`);
  jobs.push({ lang, look: looks[lang], list });
  if (lang === 'de') jobs.push({ lang, look: [834, 1112, 'dark'], list: groups.get('single') });
}
for (const j of jobs) j.list = j.list.filter(p => p.includes(only));

const LIMIT = 100000; // Stops by itself and says what was not checked.
const bad = [], linked = new Set(), began = Date.now(); let done = 0, port = 9340;
async function visit(name, [w, h, scheme], list) {
  const own = port++;
  // A browser of its own, so that no page is in the background, where timers are slow.
  const edge = spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', '--disable-gpu', '--no-first-run', `--user-data-dir=${dir}/profile-${own}`, `--remote-debugging-port=${own}`, 'about:blank'], { stdio: 'ignore' });
  try {
    let t; for (let i = 0; i < 160 && !t; i++) { await sleep(250); t = await fetch(`http://127.0.0.1:${own}/json`).then(r => r.json()).then(l => l.find(t => t.type === 'page')).catch(() => null); }
    const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
    let id = 0, errors = []; const open = new Map();
    ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { open.get(d.id)(d); open.delete(d.id); }
      if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description?.slice(0, 300) || d.params.exceptionDetails.text);
      if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') errors.push(d.params.args.map(a => a.value || a.description).join(' ').slice(0, 300));
      if (d.method === 'Network.responseReceived' && d.params.response.status >= 400 && !d.params.response.url.includes('nope')) errors.push(d.params.response.status + ' ' + d.params.response.url); };
    const send = (method, params = {}) => new Promise(r => { open.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
    const js = async code => { const r = await send('Runtime.evaluate', { expression: `(async()=>{const wait=ms=>new Promise(r=>setTimeout(r,ms));${code}})()`, awaitPromise: true, returnByValue: true }); return r.result?.exceptionDetails ? { fail: JSON.stringify(r.result.exceptionDetails).slice(0, 300) } : r.result?.result?.value; };
    await send('Runtime.enable'); await send('Network.enable'); await send('Page.enable');
    await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: w < 700 });
    await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }, { name: 'prefers-reduced-motion', value: 'reduce' }] });
    let loaded = null; // '#main' is the skip link, which the app handles itself.
    for (const p of list) {
      if (Date.now() - began > LIMIT) break;
      errors = [];
      const league = p.slice(base.length).split('/').slice(0, 2).join('/'), fresh = league !== loaded || p.includes('nope');
      if (fresh) { await send('Page.navigate', { url: site + p }); await sleep(100); }
      else await js(`const a=document.createElement('a'); a.href=${JSON.stringify(p)}; document.querySelector('main').append(a); a.click(); a.remove();`);
      loaded = p.includes('nope') ? null : league;
      const res = await js(`const there=()=>location.pathname${p.includes('?') ? '+location.search' : ''}===${JSON.stringify(encodeURI(p))}&&!document.getElementById('boot')&&document.querySelector('main h1'); for(let i=0;i<250&&!there();i++) await wait(60); if(!there()) return {fail:'did not open: '+location.href};
        await wait(${p.includes('?play') ? 2000 : 130}); const seen=[];
        // Words of the Serie A have no place in another competition.
        const foreign=${/\/(premier-league|bundesliga)\//.test(p)};
        const look=tag=>{const w=document.documentElement.scrollWidth, h=document.querySelector('main h1')?.textContent, broken=[...document.images].filter(i=>i.complete&&!i.naturalWidth&&i.getAttribute('src')).map(i=>i.src);
          const cut=[...document.querySelectorAll('.lineup text')].filter(t=>{const b=t.getBoundingClientRect();return b.left<0||b.right>innerWidth}).map(t=>t.textContent);
          const odd=(document.querySelector('main')?.innerText.match(/.{0,30}\\b(NaN|undefined|null|Infinity|inf)\\b.{0,20}/g)??[]).slice(0,3).concat(foreign?(document.querySelector('main')?.innerText.match(/.{0,40}(Serie [AB]\\b|[Ss]cudett).{0,20}/g)??[]).slice(0,3):[]);
          const dead=[...document.querySelectorAll('a[href]')].map(a=>a.getAttribute('href')).filter(h=>h.startsWith('#')&&h!=='#main'||h.startsWith('/')&&h.includes('//')).slice(0,3);
          if(w>innerWidth||broken.length||!h||cut.length||odd.length||dead.length) seen.push({tag,w,h,broken,cut,odd,dead});};
        look('page'); const n=document.querySelectorAll('main header .choice button').length; for(let i=1;i<n;i++){document.querySelectorAll('main header .choice button')[i].click(); await wait(120); look('tab '+i);}
        return {seen,title:document.title,links:[...document.querySelectorAll('a[href^="${base}"]')].map(a=>a.getAttribute('href').split('?')[0])};`);
      if (!res || res.fail) { bad.push([name, p, res?.fail ?? 'no answer']); loaded = null; }
      else { if (res.seen.length) bad.push([name, p, ...res.seen]); res.links.forEach(l => linked.add(decodeURI(l))); if (/^Calciometro/.test(res.title) && !p.includes('nope') && p.split('/').length > 5) bad.push([name, p, 'title ' + res.title]); }
      if (errors.length) bad.push([name, p, ...new Set(errors)]);
      if (/^(en|de|it)\/([a-z-]+\/)?$/.test(p.slice(base.length))) { const s = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${dir}/${name}${p.slice(base.length).replaceAll('/', '_')}.png`, Buffer.from(s.result.data, 'base64')); }
      done++;
    }
  } finally { edge.kill(); }
}
// One browser per size, language and competition, six at a time.
const work = jobs.flatMap(j => { const by = Map.groupBy(j.list, p => p.slice(base.length).split('/')[1]); return [...by.values()].map(list => () => visit(`${j.lang}-${j.look[0]}-`, j.look, list)); });
const total = jobs.reduce((n, j) => n + j.list.length, 0);
const note = setInterval(() => console.error(`${done} of ${total}, ${bad.length} findings`), 20000);
await Promise.all([1, 2, 3, 4, 5, 6].map(async () => { for (let w; (w = work.shift());) await w().catch(e => bad.push(['stopped', String(e)])); }));
clearInterval(note);
// Every link inside the site must lead to a file the builder wrote. Players who left are not in the sitemap.
const lost = [...linked].filter(l => !l.includes('nope') && !existsSync(`dist/${l.slice(base.length)}index.html`));
console.log(JSON.stringify({ pages: done, of: total, seconds: Math.round((Date.now() - began) / 1000), links: linked.size, lost: lost.slice(0, 20), bad: bad.slice(0, 40), badCount: bad.length }, null, 1));
process.exit(bad.length || lost.length || done < total ? 1 : 0);
