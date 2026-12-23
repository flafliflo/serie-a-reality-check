// The opening of the front page. The same points form a football, the simulated champions, the prediction
// against the table and one world for each competition. Scrolling moves one number, `at`, from 0 to 3.
// Words, numbers and links are ordinary elements written by the app; this file only draws and moves.
import {
  BufferAttribute, BufferGeometry, CanvasTexture, Color, Euler, Matrix4, Matrix3, PerspectiveCamera, Points, Scene,
  ShaderMaterial, Sprite, SpriteMaterial, SRGBColorSpace, Vector3, Vector4, WebGLRenderer, gsap, ScrollTrigger,
} from './libraries.js';

const MANY = 10000, FEW = 5000;
const WORLDS = ['#2997ff', '#b45cff', '#ff4b3e', '#ffd60a'];
const ABOVE = '#2997ff', BELOW = '#f0733a', LEVEL = '#8e8e93';
const FAR = 10, ANGLE = 35, REACH = Math.tan(ANGLE / 2 * Math.PI / 180) * FAR;
const GOLDEN = Math.PI * (3 - Math.sqrt(5));
const clamp = gsap.utils.clamp(0, 1);

// ---- the leather of a football: 12 five-sided and 20 six-sided faces
const faces = (() => {
  const g = (1 + Math.sqrt(5)) / 2, out = [];
  for (const a of [-1, 1]) for (const b of [-g, g]) out.push([0, a, b, 1], [a, b, 0, 1], [b, 0, a, 1]);
  for (const a of [-1, 1]) for (const b of [-1, 1]) {
    for (const c of [-1, 1]) out.push([a, b, c, 0]);
    out.push([0, a / g, b * g, 0], [a / g, b * g, 0, 0], [a * g, 0, b / g, 0]);
  }
  return out.map(([x, y, z, five]) => {
    const long = Math.hypot(x, y, z) * (five ? 2.3274 : 2.2673);
    return [x / long, y / long, z / long, five];
  });
})();

/** How bright the ball is in a direction: dark seams and fives, light sixes. */
function leather(x, y, z) {
  let best = -9, second = -9, five = 0;
  for (const f of faces) {
    const d = f[0] * x + f[1] * y + f[2] * z;
    if (d > best) { second = best; best = d; five = f[3]; } else if (d > second) second = d;
  }
  return best - second < .0085 ? .1 : five ? .2 : 1;
}

// ---- colours that can be seen on black
const color = new Color(), hsl = {};
const parts = hex => color.set(hex).getHSL(hsl);
function bright(hexes) {
  const sorted = [...hexes].sort((a, b) => { const l = parts(b).l; return l - parts(a).l; });
  parts(sorted.find(h => parts(h).s > .25) ?? '#d8d8dc');
  if (hsl.l < .55) color.setHSL(hsl.h, hsl.s, .55 + (.55 - hsl.l) * .3);
  return color.clone();
}

/** A crest for the dark: black ones turn white, dark ones get a thin light edge. */
function crest(image) {
  const size = 128, canvas = document.createElement('canvas');
  canvas.width = canvas.height = size;
  const g = canvas.getContext('2d', { willReadFrequently: true });
  const k = (size - 10) / Math.max(image.naturalWidth || size, image.naturalHeight || size);
  const w = (image.naturalWidth || size) * k, h = (image.naturalHeight || size) * k, x = (size - w) / 2, y = (size - h) / 2;
  g.drawImage(image, x, y, w, h);
  const { data } = g.getImageData(0, 0, size, size);
  let n = 0, light = 0, vivid = 0;
  for (let i = 0; i < data.length; i += 4) if (data[i + 3] > 128) {
    n++;
    light += (data[i] + data[i + 1] + data[i + 2]) / 3;
    vivid += Math.max(data[i], data[i + 1], data[i + 2]) - Math.min(data[i], data[i + 1], data[i + 2]);
  }
  if (light / n < 82) {
    g.clearRect(0, 0, size, size);
    if (vivid / n < 14) g.filter = 'invert(1)';
    else for (let a = 0; a < 12; a++) g.drawImage(image, x + 2.5 * Math.cos(a * Math.PI / 6), y + 2.5 * Math.sin(a * Math.PI / 6), w, h);
    if (vivid / n >= 14) {
      g.globalCompositeOperation = 'source-in';
      g.fillStyle = '#ebebf0';
      g.fillRect(0, 0, size, size);
      g.globalCompositeOperation = 'source-over';
    }
    g.drawImage(image, x, y, w, h);
  }
  const texture = new CanvasTexture(canvas);
  texture.colorSpace = SRGBColorSpace;
  return texture;
}

const VERTEX = `
attribute vec3 bar, flow, inkBall, inkBar, inkFlow, inkWorld; attribute vec4 world; attribute float chance;
uniform float at, time, size, radius, span, middle, chosen, zoom, arrived;
uniform vec4 ball; uniform mat3 turn; uniform vec3 pointer, centres[WORLDS];
varying vec3 ink; varying float seen;
float go(float from) { float x = clamp((at - from) * 1.7 - chance * .7, 0., 1.); return x * x * (3. - 2. * x); }
void main() {
  float one = go(0.), two = go(1.), three = go(2.);
  // The ball makes way for the pointer and gathers from all sides at the start.
  vec3 n = turn * position, a = ball.xyz + n * ball.w, off = a - pointer;
  a += normalize(off + 1e-4) * exp(-dot(off.xy, off.xy) * 5.) * step(0., n.z) * .34 + n * (1. - arrived) * (2. + chance * 7.);
  // From the predicted place to the real one.
  float t = fract(flow.x + time * .035);
  vec3 c = vec3(middle + (t - .5) * 2. * span, mix(flow.y, flow.z, smoothstep(.12, .88, t)), 0.);
  float spin = time * (.16 + .03 * world.w), co = cos(spin), si = sin(spin);
  vec3 m = vec3(world.x * co + world.z * si, world.y, world.z * co - world.x * si), d = centres[int(world.w + .5)] + m * radius;
  vec3 p = mix(mix(mix(a, bar, one), c, two), d, three);
  float air = sin(3.14159 * one) + sin(3.14159 * two) + sin(3.14159 * three);
  p += air * vec3(sin(chance * 91. + time * .6), cos(chance * 57. + time * .5), sin(chance * 33.)) * vec3(.9, .7, 1.5) * (.35 + chance);
  vec3 sun = normalize(vec3(-.48, .6, .63));
  ink = mix(mix(mix(inkBall * (.35 + .75 * max(0., dot(n, sun))), inkBar, one), inkFlow, two), inkWorld * (.45 + .7 * max(0., dot(m, sun))), three);
  float front = mix(mix(smoothstep(-.12, .12, n.z), 1., one), mix(.1, 1., smoothstep(-.1, .15, m.z)), three);
  float ends = mix(1., smoothstep(0., .05, t) * smoothstep(1., .95, t), two * (1. - three));
  float mine = chosen < -.5 || abs(world.w - chosen) < .5 ? 1. : 1. - zoom;
  seen = front * ends * mine * smoothstep(0., .5, arrived);
  vec4 view = modelViewMatrix * vec4(p, 1.);
  gl_Position = projectionMatrix * view;
  gl_PointSize = size * mix(mix(1.15, .82, one), 1.05, three) * (10. / -view.z);
}`;
const FRAGMENT = `
varying vec3 ink; varying float seen;
void main() {
  float a = smoothstep(.5, .32, length(gl_PointCoord - .5)) * seen;
  if (a < .01) discard;
  gl_FragColor = vec4(pow(ink, vec3(.4545)), a);
}`;

/** Brings the opening to life. Gives back a function that removes everything again. */
export function start(root) {
  gsap.registerPlugin(ScrollTrigger);
  const $ = q => root.querySelector(q), $$ = q => [...root.querySelectorAll(q)];
  const stage = $('.journey-stage'), canvas = $('canvas'), tells = $$('.tell');
  const champions = $$('.champions li'), actual = $$('.actual li'), worlds = $$('.worlds a'), arrivals = $$('.arrival');
  const ahead = $('.ahead'), lists = [[$('.champions'), 1], [$('.expected'), 2], [$('.actual'), 2], [$('.worlds'), 3]].map(([el, stop]) => ({ el, stop, last: -1 }));
  const chances = champions.map(li => +li.dataset.chance), inks = champions.map(li => bright(li.dataset.colors.split(',')));
  const places = actual.map(li => [+li.dataset.then, +li.dataset.now]);
  const draws = +root.dataset.draws, comma = root.dataset.comma;
  const grouped = n => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, comma);

  const gl = new WebGLRenderer({ canvas, antialias: false, alpha: false, powerPreference: 'high-performance' });
  const scene = new Scene(), camera = new PerspectiveCamera(ANGLE, 1, .1, 60);
  const state = { at: 0, chosen: -1 }, view = { x: 0, y: 0, z: FAR }, tilt = { x: 0, y: 0 };
  const leaving = new AbortController(), { signal } = leaving;
  let width = 1, height = 1, wide = true, half = 5, count = MANY;

  // ---- four arrangements of the same points
  const geometry = new BufferGeometry(), attribute = {};
  for (const [name, n] of [['position', 3], ['bar', 3], ['flow', 3], ['world', 4], ['inkBall', 3], ['inkBar', 3], ['inkFlow', 3], ['inkWorld', 3], ['chance', 1]])
    geometry.setAttribute(name, attribute[name] = new BufferAttribute(new Float32Array(MANY * n), n));
  const { chance } = attribute;
  for (let i = 0; i < MANY; i++) chance.array[i] = Math.random();
  const uniforms = Object.fromEntries(Object.entries({
    at: 0, time: 0, size: 1, radius: 1, span: 4, middle: 0, chosen: -1, zoom: 0, arrived: 0,
    ball: new Vector4(), turn: new Matrix3(), pointer: new Vector3(99, 0, 0), centres: worlds.map(() => new Vector3()),
  }).map(([k, value]) => [k, { value }]));
  const centres = uniforms.centres.value;
  const material = new ShaderMaterial({ uniforms, defines: { WORLDS: worlds.length }, vertexShader: VERTEX, fragmentShader: FRAGMENT, transparent: true, depthTest: false, depthWrite: false });
  const cloud = new Points(geometry, material);
  cloud.frustumCulled = false;
  scene.add(cloud);

  const put = (el, x, y) => { el.style.transform = `translate(${(1 + x / half) / 2 * width}px,${(1 - y / REACH) / 2 * height}px)`; };

  function arrange() {
    const { position, bar, flow, world, inkBall, inkBar, inkFlow, inkWorld } = attribute, r = chance.array;
    for (let i = 0; i < count; i++) {
      const y = 1 - 2 * (i + .5) / count, q = Math.sqrt(1 - y * y), x = Math.cos(i * GOLDEN) * q, z = Math.sin(i * GOLDEN) * q, k = leather(x, y, z);
      position.setXYZ(i, x, y, z);
      inkBall.setXYZ(i, k, k, k * 1.02);
    }
    // The simulated seasons, stacked on the club that wins them.
    const pitch = Math.min(1.1, half * (wide ? 1.22 : 1.86) / champions.length), across = Math.round((wide ? 40 : 30) * Math.sqrt(count / MANY));
    const floor = -1.75, tall = wide ? 3.9 : 3.1, rows = Math.max(...chances) * count / across, sum = chances.reduce((a, b) => a + b, 0);
    let i = 0, share = 0;
    champions.forEach((li, n) => {
      share += chances[n];
      const end = Math.round(share / sum * count), x = (wide ? half * .33 : 0) + (n - (champions.length - 1) / 2) * pitch, ink = inks[n];
      put(li, x, floor - .12);
      for (let j = 0; i < end; i++, j++) {
        const v = .75 + r[i] * .35;
        bar.setXYZ(i, x + ((j % across + .5) / across - .5) * pitch * .74, floor + Math.floor(j / across) / rows * tall, 0);
        inkBar.setXYZ(i, ink.r * v, ink.g * v, ink.b * v);
      }
    });
    // The predicted place on the left, the real one on the right.
    const low = height < 500, top = wide ? (low ? 1.95 : 2.35) : 1.45, step = (wide ? (low ? 4.3 : 4.8) : 3.85) / (places.length - 1);
    for (let i = 0; i < count; i++) {
      const [then, now] = places[i % places.length], up = then - now, thick = (r[i] + r[(i * 7 + 3) % count] - 1) * .05, v = Math.min(1, .35 + Math.abs(up) * .11);
      flow.setXYZ(i, r[(i * 13 + 5) % count], top - (then - 1) * step + thick, top - (now - 1) * step + thick);
      color.set(up > 0 ? ABOVE : up < 0 ? BELOW : LEVEL);
      inkFlow.setXYZ(i, color.r * v, color.g * v, color.b * v);
    }
    root.style.setProperty('--step', step / (2 * REACH) * height + 'px');
    put(lists[1].el, uniforms.middle.value - uniforms.span.value, top);
    put(lists[2].el, uniforms.middle.value + uniforms.span.value, top);
    for (let i = 0; i < count; i++) {
      const g = i % worlds.length, j = Math.floor(i / worlds.length), y = 1 - 2 * (j + .5) / Math.ceil(count / worlds.length), q = Math.sqrt(Math.max(0, 1 - y * y));
      const x = Math.cos(j * GOLDEN) * q, z = Math.sin(j * GOLDEN) * q, v = leather(x, y, z) > .5 ? 1.15 : .3;
      world.setXYZW(i, x, y, z, g);
      color.set(WORLDS[g % WORLDS.length]);
      inkWorld.setXYZ(i, color.r * v, color.g * v, color.b * v);
    }
    for (const a of Object.values(attribute)) a.needsUpdate = true;
    geometry.setDrawRange(0, count);
    for (const el of $$('.each')) el.textContent = grouped(draws / count);
  }

  function size() {
    width = stage.clientWidth;
    height = stage.clientHeight;
    wide = width / height > .9;
    const dense = Math.min(devicePixelRatio, 2), n = worlds.length;
    gl.setPixelRatio(dense);
    gl.setSize(width, height, false);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    half = REACH * camera.aspect;
    uniforms.size.value = dense * height / 900 * (wide ? 4.6 : 3.3) * Math.sqrt(MANY / count);
    uniforms.ball.value.set(wide ? half * .45 : 0, wide ? -.1 : -.95, 0, wide ? Math.min(1.9, half * .46) : Math.min(1.25, half * .86));
    uniforms.span.value = half * (wide ? .3 : .42);
    uniforms.middle.value = half * (wide ? .33 : -.2);
    uniforms.radius.value = wide ? Math.min(1.12, half * .6 / n) : (4.9 / n - .513) / 2; // leaves the same room for the name under each world
    centres.forEach((c, g) => {
      if (wide) c.set((g - (n - 1) / 2) * half * 1.86 / n, .1, 0); else c.set(0, 1.35 - g * 4.9 / n, 0);
      put(worlds[g].parentElement, c.x, c.y - uniforms.radius.value * (wide ? 1.62 : 1.1));
    });
    arrange();
  }

  // ---- crests that circle their world, fetched when the journey has begun
  let moons = [], launched = false;
  async function launch() {
    const sets = worlds.map(a => a.dataset.crests.split(' '));
    await Promise.all(sets.flatMap((set, g) => set.map(async (src, i) => {
      const image = new Image();
      image.src = src;
      try { await image.decode(); } catch { return; }
      if (signal.aborted) return;
      const moon = new Sprite(new SpriteMaterial({ map: crest(image), transparent: true, opacity: 0, depthTest: false }));
      moon.visible = false;
      moon.userData = { g, angle: i / set.length * Math.PI * 2 };
      scene.add(moon);
      moons.push(moon);
    })));
  }

  function orbit(shown) {
    const r = uniforms.radius.value, k = r * .27;
    for (const m of moons) {
      const { g, angle } = m.userData, a = angle + uniforms.time.value * .22, x = Math.cos(a), z = Math.sin(a), c = centres[g];
      const mine = state.chosen < 0 || state.chosen === g ? 1 : 1 - uniforms.zoom.value;
      const behind = z < 0 && Math.abs(x) * 1.5 < .98;
      m.material.opacity = shown * mine * (behind ? 0 : z < 0 ? .45 : 1);
      m.visible = m.material.opacity > .01;
      m.renderOrder = z > 0 ? 2 : -1;
      m.position.set(c.x + x * r * 1.5, c.y + z * r * .36, z * r * 1.5);
      m.scale.set(k, k, 1);
    }
  }

  // ---- the journey
  const journey = gsap.timeline({ defaults: { ease: 'none' }, scrollTrigger: { trigger: root, start: 'top top', end: 'bottom bottom', scrub: .8 } });
  const number = $('.count'), counted = { n: 0 };
  journey.to({}, { duration: .35 });
  for (let i = 1; i < tells.length; i++) {
    journey.to(tells[i - 1], { autoAlpha: 0, y: -40, duration: .3 })
      .to(state, { at: i, duration: 1.1 }, '<')
      .fromTo(tells[i], { autoAlpha: 0, y: 40 }, { autoAlpha: 1, y: 0, duration: .35 }, '>-.35');
    if (i === 1) journey.to(counted, { n: draws, duration: .9, onUpdate: () => { number.textContent = grouped(counted.n); } }, '<-.55');
    journey.to({}, { duration: i === tells.length - 1 ? .15 : .7 });
  }
  // Whoever comes back further down is there at once.
  journey.scrollTrigger.refresh();
  journey.scrollTrigger.getTween()?.progress(1);
  ahead.addEventListener('click', () => scrollTo({ top: scrollY + root.getBoundingClientRect().bottom - innerHeight, behavior: 'smooth' }), { signal });

  // ---- flying into a world
  let since = 0;
  function enter(g) {
    const c = centres[g], card = arrivals[g];
    state.chosen = uniforms.chosen.value = g;
    since = scrollY;
    gsap.killTweensOf([view, uniforms.zoom, ...arrivals]);
    gsap.to(uniforms.zoom, { value: 1, duration: .9 });
    gsap.to(view, { x: wide ? c.x + uniforms.radius.value * .85 : c.x, y: wide ? c.y : c.y - uniforms.radius.value, z: Math.max(2, uniforms.radius.value * (wide ? 3.9 : 8)), duration: 1.6, ease: 'power3.inOut' });
    gsap.to(tells.at(-1), { autoAlpha: 0, duration: .3 });
    gsap.fromTo(card, { autoAlpha: 0, x: wide ? 60 : 0, y: wide ? 0 : 60 }, { autoAlpha: 1, x: 0, y: 0, duration: .7, delay: .8, ease: 'power3.out', onStart: () => { card.style.visibility = 'inherit'; card.querySelector('h2').focus({ preventScroll: true }); } });
  }
  function leave(back) {
    const g = state.chosen;
    state.chosen = -1;
    gsap.killTweensOf([view, uniforms.zoom, ...arrivals]);
    gsap.to(arrivals, { autoAlpha: 0, duration: .25 });
    gsap.to(view, { x: 0, y: 0, z: FAR, duration: 1.2, ease: 'power3.inOut' });
    gsap.to(uniforms.zoom, { value: 0, duration: .8, delay: .3, onComplete: () => { uniforms.chosen.value = -1; } });
    gsap.to(tells.at(-1), { autoAlpha: 1, delay: .5, duration: .4, onStart: () => { if (back) worlds[g].focus({ preventScroll: true }); } });
  }
  worlds.forEach((a, g) => a.addEventListener('click', e => {
    if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    enter(g);
  }, { signal }));
  for (const b of $$('.arrival button')) b.addEventListener('click', () => leave(true), { signal });
  addEventListener('keydown', e => { if (e.key === 'Escape' && state.chosen >= 0) leave(true); }, { signal });
  addEventListener('scroll', () => { if (state.chosen >= 0 && Math.abs(scrollY - since) > 80) leave(false); }, { signal, passive: true });

  // ---- every picture
  const spin = new Euler(.35, 0, -.25), turned = new Matrix4(), pointer = uniforms.pointer.value;
  addEventListener('pointermove', e => {
    if (e.pointerType !== 'mouse') return;
    pointer.x = (e.clientX / width * 2 - 1) * half;
    pointer.y = (1 - e.clientY / height * 2) * REACH;
    gsap.to(tilt, { x: e.clientX / width - .5, y: e.clientY / height - .5, duration: 1, overwrite: true });
  }, { signal, passive: true });
  let near = true, times = [];
  function draw(_, delta) {
    if (!near) return;
    const dt = Math.min(delta, 50) / 1000, { at } = state;
    if (times) pace(delta);
    uniforms.time.value += dt;
    spin.y += dt * .32;
    uniforms.at.value = at;
    uniforms.turn.value.setFromMatrix4(turned.makeRotationFromEuler(spin));
    pointer.z = uniforms.ball.value.w;
    // The camera follows the pointer a little, but not while labels stand under the points.
    const free = clamp(1 - at) + clamp(at - 2);
    camera.position.set(view.x + tilt.x * .5 * free, view.y - tilt.y * .35 * free, view.z);
    camera.lookAt(view.x, view.y, 0);
    if (at > .4 && !launched) { launched = true; launch(); }
    orbit(clamp((at - 2.45) / .55));
    for (const l of lists) {
      const shown = clamp(1 - (Math.abs(at - l.stop) - .06) * 5) * (l.stop === 3 ? (1 - uniforms.zoom.value) ** 3 : 1);
      if (shown === l.last) continue;
      l.last = shown;
      l.el.style.opacity = shown;
      l.el.style.visibility = shown > .01 ? 'visible' : 'hidden';
    }
    ahead.classList.toggle('done', at > 2.5);
    gl.render(scene, camera);
  }
  /** Half the points for a device that is clearly too slow. */
  function pace(delta) {
    times.push(delta);
    if (times.length < 70) return;
    const middle = times.slice(20).sort((a, b) => a - b)[25];
    times = null;
    if (middle > 26 && count === MANY) { count = FEW; size(); }
  }

  const resized = new ResizeObserver(() => { if (stage.clientWidth !== width || stage.clientHeight !== height) { size(); ScrollTrigger.refresh(); } });
  const watched = new IntersectionObserver(([e]) => { near = e.isIntersecting; });
  let over = false;
  function stop() {
    if (over) return;
    over = true;
    leaving.abort();
    resized.disconnect();
    watched.disconnect();
    gsap.ticker.remove(draw);
    gsap.killTweensOf([state, view, tilt, uniforms.zoom, uniforms.arrived, ...tells, ...arrivals]);
    journey.scrollTrigger?.kill();
    journey.kill();
    gsap.set([...tells, ...arrivals, ...lists.map(l => l.el), ...champions, ...worlds.map(a => a.parentElement)], { clearProps: 'all' });
    number.textContent = grouped(draws);
    for (const m of moons) { m.material.map.dispose(); m.material.dispose(); }
    moons = [];
    geometry.dispose();
    material.dispose();
    gl.dispose();
    gl.forceContextLoss();
  }
  // Without a picture the texts stand below each other, as for readers who asked for less motion.
  canvas.addEventListener('webglcontextlost', () => { if (!over) { stop(); root.dispatchEvent(new Event('still')); } }, { signal });
  size();
  resized.observe(stage);
  watched.observe(stage);
  gsap.ticker.add(draw);
  gsap.to(uniforms.arrived, { value: 1, duration: 2.4, ease: 'expo.out', delay: .1 });
  return stop;
}
