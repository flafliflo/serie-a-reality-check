// One particle cloud moves from the opening worlds to the two season scenes.
import {
  BufferAttribute, BufferGeometry, CanvasTexture, Color, DoubleSide, Euler, Matrix4, Matrix3, Mesh, SphereGeometry, Texture, RepeatWrapping, PerspectiveCamera, Points, Scene,
  ShaderMaterial, Sprite, SpriteMaterial, SRGBColorSpace, Vector3, Vector4, WebGLRenderer, gsap,
} from './libraries.js';

const MANY = 10000, FEW = 5000;
// How long one league's simulated seasons stay, in seconds.
const STAY = 5;
const WORLDS = ['#2997ff', '#b45cff', '#ff4b3e', '#ff8a26', '#4a7dff'];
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

const LIGHT = `
vec3 illuminate(vec3 paint, vec3 n, vec3 eye, vec3 accent) {
  vec3 sun = normalize(vec3(-.48, .6, .63));
  float diffuse = smoothstep(-.55, .92, dot(n, sun));
  float shine = pow(max(0., dot(n, normalize(sun + eye))), 32.);
  float rim = pow(1. - clamp(dot(n, eye), 0., 1.), 4.);
  return paint * (.25 + .74 * diffuse) + vec3(.09 * shine) + .18 * rim * accent;
}`;
const SURFACE_VERTEX = `
varying vec2 atlas;
varying vec3 surfaceNormal, eye;
void main() {
  vec4 p = modelMatrix * vec4(position, 1.);
  atlas = vec2(uv.x + .25, uv.y);
  surfaceNormal = mat3(modelMatrix) * normal;
  eye = cameraPosition - p.xyz;
  gl_Position = projectionMatrix * viewMatrix * p;
}`;
const SURFACE_FRAGMENT = `
uniform sampler2D printMap;
uniform vec3 accent;
uniform float opacity;
varying vec2 atlas;
varying vec3 surfaceNormal, eye;
${LIGHT}
void main() {
  vec3 n = normalize(surfaceNormal), e = normalize(eye);
  float facing = dot(n, e);
  float coverage = smoothstep(0., max(fwidth(facing), .015), facing);
  gl_FragColor = vec4(illuminate(texture2D(printMap, atlas).rgb, n, e, accent), opacity * coverage);
  #include <colorspace_fragment>
}`;

// Glass stores associated sRGB, so filtering and blending use the same colours.
const GLASS_FRAGMENT = `
uniform sampler2D printMap;
uniform float opacity;
varying vec2 atlas;
void main() {
  vec4 glass = texture2D(printMap, atlas);
  #ifdef FLIP_SIDED
    glass.rgb *= .5;
  #endif
  gl_FragColor = glass * opacity;
}`;

const VERTEX = `
attribute vec3 bar, barFrom, flow, flowFrom, inkBall, inkBar, inkBarFrom, inkFlow, inkFlowFrom, inkWorld; attribute vec4 world; attribute float chance;
uniform float at, time, size, radius, span, middle, arrived, swapBar, swapFlow;
uniform float growth[WORLDS], solid[WORLDS], loaded[WORLDS], hollow[WORLDS], phase;
uniform mat3 rotations[WORLDS];
uniform vec3 accents[WORLDS];
/* PRINT_SAMPLERS */
${LIGHT}
uniform vec4 ball; uniform mat3 turn; uniform vec3 centres[WORLDS];
varying vec3 ink; varying float seen;
float go(float from) { float x = clamp((at - from) * 1.7 - chance * .7, 0., 1.); return x * x * (3. - 2. * x); }
// From one league's picture to the next one's.
float change(float swap) { float x = clamp(swap * 1.7 - chance * .7, 0., 1.); return x * x * (3. - 2. * x); }
void main() {
  float one = go(0.), two = go(1.);
  // The ball gathers from all sides at the start.
  vec3 n = turn * position, a = ball.xyz + n * ball.w;
  a += n * (1. - arrived) * (2. + chance * 7.);
  // From the predicted place to the real one.
  float t = fract(flow.x + time * .035);
  float s = change(swapBar), u = change(swapFlow);
  vec2 row = mix(flowFrom.yz, flow.yz, u);
  vec3 c = vec3(middle + (t - .5) * 2. * span, mix(row.x, row.y, smoothstep(.12, .88, t)), 0.);
  int g = int(world.w + .5);
  vec3 m = rotations[g] * world.xyz, d = centres[g] + m * radius * growth[g];
  vec3 p = (phase < .5 ? mix(a, d, one) : mix(mix(barFrom, bar, s), c, two));
  float air = phase < .5 ? sin(3.14159 * one) : max(sin(3.14159 * two), .45 * sin(3.14159 * s) * (1. - two) + .25 * sin(3.14159 * u) * two);
  p += air * vec3(sin(chance * 91. + time * .6), cos(chance * 57. + time * .5), sin(chance * 33.)) * vec3(.9, .7, 1.5) * (.35 + chance);
  vec3 sun = normalize(vec3(-.48, .6, .63));
  float diffuse = max(0., dot(m, sun));
  vec3 lit = inkWorld * (.14 + 1.25 * diffuse) + vec3(.6) * pow(max(dot(m, normalize(sun + vec3(0.,0.,1.))), 0.), 26.);
  float mask = 1.;
  if (phase < .5 && loaded[g] > 0.) {
    vec2 atlas = vec2(.5 + atan(world.x, world.z) / 6.2831853, 1. - acos(clamp(world.y, -1., 1.)) / 3.14159265);
    vec4 paint = vec4(1.);
    /* PRINT_SAMPLE */
    if (hollow[g] > .5) {
      vec3 rgb = paint.rgb / max(paint.a, .001);
      vec3 linear = mix(rgb / 12.92, pow((rgb + .055) / 1.055, vec3(2.4)), step(.04045, rgb));
      lit = mix(lit, linear, loaded[g]);
      mask = mix(1., step(.1, paint.a) * paint.a, loaded[g] * one);
    } else {
      lit = mix(lit, illuminate(paint.rgb, m, normalize(cameraPosition - d), accents[g]), loaded[g]);
    }
  }
  ink = phase < .5 ? mix(inkBall * (.18 + diffuse * .15 + .9 * max(0.,dot(n,sun))),lit,one) : mix(mix(inkBarFrom,inkBar,s),mix(inkFlowFrom,inkFlow,u),two);
  float front = phase < .5 ? mix(smoothstep(-.1,.1,n.z),smoothstep(-.08,.12,dot(m, normalize(cameraPosition - d))),one) : 1.;
  float ends = phase < .5 ? 1. : mix(1.,smoothstep(0.,.05,t) * (1. - smoothstep(.95,1.,t)),two);
  seen = mask * (phase < .5 ? 1. - solid[g] : 1.) * front * ends * smoothstep(0., .5, arrived);
  vec4 view = modelViewMatrix * vec4(p, 1.);
  gl_Position = projectionMatrix * view;
  gl_PointSize = size * (phase < .5 ? 1.6 : .82) * (10. / -view.z);
}`;
const FRAGMENT = `
varying vec3 ink; varying float seen;
void main() {
  float a = (1. - smoothstep(.32, .5, length(gl_PointCoord - .5))) * seen;
  if (a < .01) discard;
  gl_FragColor = vec4(ink, a);
  #include <colorspace_fragment>
}`;

/** Brings the opening to life. Gives back a function that removes everything again. */
export function start(root, drawNext) {
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const video = root.querySelector('.stadium video');
  let visible = false, stopCloud;
  function playback() {
    if (!video || !visible || motion.matches || document.hidden) { video?.pause(); return; }
    if (!video.hasAttribute('src')) {
      video.muted = true;
      // A tall screen shows too little of the planet, there the film begins in the clouds above the town.
      if (innerHeight > innerWidth) {
        const begin = () => { video.currentTime = 5.6; };
        video.loop = false;
        video.addEventListener('loadedmetadata', begin, { once: true });
        video.addEventListener('ended', () => { begin(); playback(); });
      }
      video.src = './films/' + video.dataset.film + (matchMedia('(min-width:1000px)').matches ? '-1080.mp4' : '-720.mp4');
    }
    video.play().catch(() => {});
  }
  const observer = new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; playback(); });
  if (video) observer.observe(video);
  function configure() {
    stopCloud?.();
    stopCloud = null;
    playback();
    if (!motion.matches && root.isConnected) {
      try { root.classList.remove('static-balls'); stopCloud = animate(root, drawNext); } catch (error) { console.warn('Static opening', error); }
    }
    root.classList.toggle('static-balls', !stopCloud);
  }
  configure();
  motion.addEventListener('change', configure);
  document.addEventListener('visibilitychange', playback);
  return () => {
    motion.removeEventListener('change', configure);
    document.removeEventListener('visibilitychange', playback);
    observer.disconnect();
    video?.pause();
    stopCloud?.();
  };
}

function animate(root, drawNext) {
  const $ = q => root.querySelector(q), $$ = q => [...root.querySelectorAll(q)];
  const hero = $('.world-stage'), stage = $('.journey-stage'), scenes = $('.season-scenes'), canvas = $('canvas');
  const tells = $$('.journey-stage .tell'), worlds = $$('.worlds a');
  if (!worlds.length || !$('.champions li') || !$('.actual li')) return;
  const lists = [$('.title-odds'), $('.season-tables')];
  // The title chances of every league. All columns share one scale, so a point is worth the same everywhere.
  const odds = $$('.champions').map(list => {
    const items = [...list.children], raw = items.map(li => +li.dataset.chance), sum = raw.reduce((a, b) => a + b, 0);
    return { list, items, chances: raw.map(c => c / sum), inks: items.map(li => bright(li.dataset.colors.split(','))) };
  });
  const tallest = Math.max(...odds.flatMap(o => o.chances));
  // The tables, each with the predicted and the real place of its clubs.
  const expected = $$('.expected');
  const tables = $$('.actual').map((list, i) => ({ lists: [expected[i], list], places: [...list.children].map(li => [+li.dataset.then, +li.dataset.now]) }));
  const longest = Math.max(...tables.map(t => t.places.length));
  const draws = +root.dataset.draws, comma = root.dataset.comma;
  const grouped = n => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, comma);

  const options = { alpha: true, antialias: false, powerPreference: 'high-performance' };
  const context = canvas.getContext('webgl2', options);
  if (!context) return;
  const gl = new WebGLRenderer({ canvas, context, ...options });
  gl.debug.onShaderError = () => { throw new Error('Opening shader could not be linked'); };
  const scene = new Scene(), camera = new PerspectiveCamera(ANGLE, 1, .1, 60);
  const state = { chosen: -1 }, calm = { leave: 0, lift: 0, turn: 0, open: 0, sink: 0 }, flight = { ...calm };
  const leaving = new AbortController(), { signal } = leaving;
  let width = 1, height = 1, wide = true, half = 5, count = MANY;

  // ---- four arrangements of the same points
  const geometry = new BufferGeometry(), attribute = {};
  for (const [name, n] of [['position', 3], ['bar', 3], ['barFrom', 3], ['flow', 3], ['flowFrom', 3], ['world', 4], ['inkBall', 3], ['inkBar', 3], ['inkBarFrom', 3], ['inkFlow', 3], ['inkFlowFrom', 3], ['inkWorld', 3], ['chance', 1]])
    geometry.setAttribute(name, attribute[name] = new BufferAttribute(new Float32Array(MANY * n), n));
  const { chance } = attribute;
  for (let i = 0; i < MANY; i++) chance.array[i] = Math.random();
  const uniforms = Object.fromEntries(Object.entries({
    at: 0, time: 0, size: 1, radius: 1, span: 4, middle: 0, arrived: 0, swapBar: 1, swapFlow: 1,
    hollow: worlds.map(a => Number(a.hasAttribute('data-hollow'))), phase: 0, solid: worlds.map(() => 0), loaded: worlds.map(() => 0),
    rotations: worlds.map(() => new Matrix3()), accents: worlds.map((_, i) => new Color(WORLDS[i % WORLDS.length])),
    growth: worlds.map(() => 1), ball: new Vector4(), turn: new Matrix3(), centres: worlds.map(() => new Vector3()),
  }).map(([k, value]) => [k, { value }]));
  const centres = uniforms.centres.value;
  const sphere = new SphereGeometry(1, 64, 48);
  const balls = worlds.map((a, i) => {
    const glass = a.hasAttribute('data-hollow');
    const printMap = uniforms['print' + i] = { value: null };
    const surface = new ShaderMaterial({
      uniforms: { printMap, accent: { value: uniforms.accents.value[i] }, opacity: { value: 0 } },
      vertexShader: SURFACE_VERTEX, fragmentShader: glass ? GLASS_FRAGMENT : SURFACE_FRAGMENT, transparent: true, depthWrite: false,
      ...(glass && { side: DoubleSide, forceSinglePass: false, premultipliedAlpha: true }),
    });
    const mesh = new Mesh(sphere, surface);
    mesh.visible = false;
    mesh.renderOrder = -1;
    scene.add(mesh);
    return mesh;
  });
  // WebGL requires constant sampler indices, even in a vertex shader.
  const vertexShader = VERTEX
    .replace('/* PRINT_SAMPLERS */', worlds.map((_, i) => `uniform sampler2D print${i};`).join('\n'))
    .replace('/* PRINT_SAMPLE */', worlds.map((_, i) => `if (g == ${i}) paint = textureLod(print${i}, atlas, 2.);`).join(' else '));
  // While a print is missing, the ball shows its still picture instead of points.
  const orbs = worlds.map(a => a.querySelector('.orb')), hold = worlds.map(() => 0);
  async function loadPrint(a, i) {
    const file = './balls/' + a.dataset.league + (innerWidth < 834 ? '-small.webp' : '.webp');
    let image;
    // A phone loses a file now and then, so there are further attempts.
    for (const pause of [1, 3, 8, 20, 0]) {
      image = new Image();
      image.src = file;
      try { await image.decode(); break; } catch { image = null; }
      if (signal.aborted || !pause) return;
      await new Promise(done => setTimeout(done, pause * 1000));
    }
    if (signal.aborted) return;
    const texture = new Texture(image);
    if (a.hasAttribute('data-hollow')) texture.premultiplyAlpha = true;
    else texture.colorSpace = SRGBColorSpace;
    texture.wrapS = RepeatWrapping;
    texture.anisotropy = gl.capabilities.getMaxAnisotropy();
    texture.needsUpdate = true;
    uniforms['print' + i].value = texture;
  }
  const material = new ShaderMaterial({ uniforms, defines: { WORLDS: worlds.length }, vertexShader, fragmentShader: FRAGMENT, transparent: true, depthTest: false, depthWrite: false });
  const cloud = new Points(geometry, material);
  cloud.frustumCulled = false;
  scene.add(cloud);

  const put = (el, x, y) => { el.style.transform = `translate(${(1 + x / half) / 2 * width}px,${(1 - y / REACH) / 2 * height}px)`; };

  /** The simulated seasons of the league on show, stacked on the club that wins them. */
  function stack() {
    const { bar, inkBar } = attribute, r = chance.array, { items, chances, inks } = odds[titles.shown];
    const across = Math.round((wide ? 40 : 30) * Math.sqrt(count / MANY)), rows = tallest * count / across, tall = wide ? 3.9 : 2.7;
    let i = 0, share = 0;
    items.forEach((_, n) => {
      share += chances[n];
      const end = Math.round(share * count), x = column(items.length, n), ink = inks[n], thick = pitch(items.length) * .74;
      for (let j = 0; i < end; i++, j++) {
        const v = .75 + r[i] * .35;
        bar.setXYZ(i, x + ((j % across + .5) / across - .5) * thick, FLOOR + Math.floor(j / across) / rows * tall, 0);
        inkBar.setXYZ(i, ink.r * v, ink.g * v, ink.b * v);
      }
    });
    bar.needsUpdate = inkBar.needsUpdate = true;
  }
  const FLOOR = -1.75;
  const pitch = n => Math.min(1.1, half * (wide ? 1.22 : 1.86) / Math.max(5, n));
  const column = (n, i) => (wide ? half * .33 : 0) + (i - (n - 1) / 2) * pitch(n);

  /** The predicted place on the left, the real one on the right. */
  function weave() {
    const { flow, inkFlow } = attribute, r = chance.array, { places, lists: [left, right] } = tables[standings.shown];
    const low = height < 500, short = height < 600, small = height < 700;
    const top = wide ? (low ? 1.95 : 2.35) : short ? .55 : small ? .92 : 1.2;
    const step = (wide ? (low ? 4.3 : 4.8) : short ? 3.2 : small ? 3.5 : 3.8) / (longest - 1);
    for (let i = 0; i < count; i++) {
      const [then, now] = places[i % places.length], up = then - now, thick = (r[i] + r[(i * 7 + 3) % count] - 1) * .05, v = Math.min(1, .35 + Math.abs(up) * .11);
      flow.setXYZ(i, r[(i * 13 + 5) % count], top - (then - 1) * step + thick, top - (now - 1) * step + thick);
      color.set(up > 0 ? ABOVE : up < 0 ? BELOW : LEVEL);
      inkFlow.setXYZ(i, color.r * v, color.g * v, color.b * v);
    }
    flow.needsUpdate = inkFlow.needsUpdate = true;
    root.style.setProperty('--step', step / (2 * REACH) * height + 'px');
    put(left, uniforms.middle.value - uniforms.span.value, top);
    put(right, uniforms.middle.value + uniforms.span.value, top);
  }

  /** One league after the other in a scene, until the reader picks one. `now` and `from` are the points before and after. */
  function rotation(name, leagues, swap, now, from, fill) {
    const group = $(`.which[data-for=${name}]`), turn = { shown: 0, mark, step };
    let wanted = -1, waited = 0, held = false;
    /** Tells the page which league is on show. */
    function mark() {
      leagues.forEach((lists, i) => { for (const el of lists) el.hidden = i !== turn.shown; });
      root.dataset[name] = turn.shown;
      root.dispatchEvent(new Event('shown'));
    }
    function show(next) {
      now.forEach((key, i) => { attribute[from[i]].array.set(attribute[key].array); attribute[from[i]].needsUpdate = true; });
      turn.shown = next;
      waited = 0;
      swap.value = 0;
      fill();
      mark();
    }
    function step(dt, resting) {
      swap.value = clamp(swap.value + dt / 1.5);
      if (swap.value < 1) return;
      if (wanted >= 0) {
        if (wanted !== turn.shown) show(wanted);
        wanted = -1;
      } else if (!held && leagues.length > 1 && resting) {
        waited += dt;
        if (waited > STAY) show((turn.shown + 1) % leagues.length);
      }
      group.style.setProperty('--waited', held ? 1 : clamp(waited / STAY));
    }
    [...group.children].forEach((tab, i) => tab.addEventListener('click', () => { held = true; wanted = i; }, { signal }));
    return turn;
  }
  const titles = rotation('titles', odds.map(o => [o.list]), uniforms.swapBar, ['bar', 'inkBar'], ['barFrom', 'inkBarFrom'], stack);
  const standings = rotation('standings', tables.map(t => t.lists), uniforms.swapFlow, ['flow', 'inkFlow'], ['flowFrom', 'inkFlowFrom'], weave);

  function arrange() {
    const { position, world, inkBall, inkWorld } = attribute;
    for (let i = 0; i < count; i++) {
      const y = 1 - 2 * (i + .5) / count, q = Math.sqrt(1 - y * y), x = Math.cos(i * GOLDEN) * q, z = Math.sin(i * GOLDEN) * q, k = leather(x, y, z);
      position.setXYZ(i, x, y, z);
      inkBall.setXYZ(i, k, k, k * 1.02);
    }
    for (const { items } of odds) items.forEach((li, n) => put(li, column(items.length, n), FLOOR - .12));
    uniforms.swapBar.value = uniforms.swapFlow.value = 1;
    stack();
    weave();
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
    width = hero.clientWidth;
    height = hero.clientHeight;
    wide = width / height > .9;
    const dense = Math.min(devicePixelRatio, 2), n = worlds.length;
    gl.setPixelRatio(dense);
    gl.setSize(width, height, false);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    half = REACH * camera.aspect;
    uniforms.size.value = dense * height / 900 * (wide ? 4.6 : 4.2) * Math.sqrt(MANY / count);
    uniforms.span.value = half * (wide ? .27 : .40);
    uniforms.middle.value = half * (wide ? .30 : -.28);
    const box = hero.getBoundingClientRect();
    const orbs = worlds.map(a => a.querySelector('.orb').getBoundingClientRect());
    uniforms.radius.value = orbs[0].width / height * REACH;
    orbs.forEach((orb, i) => centres[i].set(((orb.left + orb.width / 2 - box.left) / width * 2 - 1) * half,
      (1 - (orb.top + orb.height / 2 - box.top) / height * 2) * REACH, 0));
    const midY = (centres[0].y + centres[n - 1].y) / 2;
    uniforms.ball.value.set(0, midY, 0, Math.min(half * .60, wide ? 1.42 : 1.12));
    arrange();
  }

  // ---- crests that circle their world, fetched when the journey has begun
  const moons = [], angles = worlds.map(() => 0);
  async function launch() {
    const sets = worlds.map(a => a.dataset.crests.split(' ').filter(Boolean).slice(0, 8));
    await Promise.all(sets.flatMap((set, g) => set.map(async (src, i) => {
      if (src === '-') return;
      const image = new Image();
      image.src = src;
      try { await image.decode(); } catch { return; }
      if (signal.aborted) return;
      const moon = new Sprite(new SpriteMaterial({ map: crest(image), transparent: true, opacity: 0, depthTest: false }));
      moon.visible = false;
      moon.userData = { g, slot: i, angle: i / set.length * Math.PI * 2 };
      scene.add(moon);
      moons.push(moon);
    })));
  }

  function orbit(shown) {
    const r = uniforms.radius.value, k = r * .27;
    for (const m of moons) {
      const { g, angle } = m.userData, a = angle + angles[g], x = Math.cos(a), z = Math.sin(a), c = balls[g].position;
      const mine = state.chosen < 0 || state.chosen === g ? 1 : 1 - flight.leave;
      const behind = z < 0 && Math.abs(x) * 1.28 < .98;
      m.material.opacity = shown * mine * (behind ? 0 : z < 0 ? .45 : 1);
      m.visible = m.material.opacity > .01 && g !== state.chosen;
      m.renderOrder = z > 0 ? 2 : -2;
      m.position.set(c.x + x * r * 1.28, c.y - z * r * .4, z * r * 1.5);
      m.scale.set(k, k, 1);
    }
  }

  let intro = 0, sceneProgress = 0, inHero = true, near = true, hover = -1, over = false;
  const back = performance.getEntriesByType('navigation')[0]?.type === 'back_forward';
  if (back) intro = 3;
  const spin = new Euler(.35, 0, -.25), turned = new Matrix4();
  const longitude = worlds.map(() => 0), viewer = new Vector3(0, 0, FAR);
  let times = [], shownScene = -1;
  function updateScroll() {
    const box = scenes.getBoundingClientRect();
    const showHero = hero.getBoundingClientRect().bottom > 0;
    if (showHero !== inHero) {
      inHero = showHero;
      (inHero ? hero : stage).prepend(canvas);
    }
    near = inHero || (box.top < innerHeight && box.bottom > 0);
    sceneProgress = clamp(-box.top / Math.max(1, box.height - height));
  }
  // ---- one shot from the ball to the row of the next page
  let next, badges = [], home, act;
  /** Draws the head of the next page over this one and notes where its crests belong. */
  function prepare(a, g) {
    next = document.createElement('div');
    next.id = 'crest-stage';
    next.className = 'dark open dim';
    next.inert = true;
    next.setAttribute('aria-hidden', 'true');
    for (const bar of document.querySelectorAll('nav.leagues,header.site')) {
      const copy = bar.cloneNode(true);
      if (copy.matches('.leagues')) copy.querySelectorAll('a')[g]?.setAttribute('aria-current', 'true');
      next.append(copy);
    }
    const main = document.createElement('div');
    next.append(main);
    document.body.append(next);
    drawNext(main, a.dataset.league);
    const tabs = next.querySelector('.leagues .wrap'), here = tabs?.querySelector('[aria-current]');
    if (here) tabs.scrollLeft = here.offsetLeft + here.offsetWidth - tabs.clientWidth;
    const box = canvas.getBoundingClientRect(), pixel = height / (2 * REACH);
    const seats = [...next.querySelectorAll(':is(.order,.podium) .crest')];
    const extras = a.hasAttribute('data-hollow') ? a.dataset.crests.split(' ').slice(seats.length).filter(src => src !== '-').map(src => {
      const el = document.createElement('span'), image = new Image();
      el.className = 'crest extra';
      image.alt = '';
      image.src = src;
      el.append(image);
      next.append(el);
      return el;
    }) : [];
    for (const image of next.querySelectorAll('img')) { image.loading = 'eager'; image.decoding = 'sync'; }
    const spots = seats.map(el => { const r = el.getBoundingClientRect(); return { el, x: r.left + r.width / 2, y: r.top + r.height / 2, w: Math.min(r.width, r.height) }; });
    // One ring for every line of the row, in the order of the row.
    const lines = [...new Set(spots.map(p => Math.round(p.y)))];
    badges = lines.flatMap((y, line) => {
      const mine = spots.filter(p => Math.round(p.y) === y), n = mine.length, away = extras.length;
      const wide = n > 1 ? (mine[n - 1].x - mine[0].x) * n / (n - 1) : 0, middle = (mine[0].x + mine[n - 1].x) / 2;
      return [...mine.map((p, i) => ({ ...p, line, lines: lines.length, wide, middle, share: (i - (n - 1) / 2) / n, part: n / (n + away) })),
        ...extras.map((el, i) => ({ el, line, lines: 1, share: n / (n + away) / 2 + (i + .5) / (n + away) }))];
    });
    const r = Math.min(width * .29, height * .235);
    home = { x: box.left + width / 2, y: box.top + height * (wide ? .47 : .46), r, pixel, box, badge: Math.max(26, r * (badges.length > 14 ? .27 : .34)) };
  }
  /** A ring around the ball that opens at the back and straightens into the row. */
  function place(ball) {
    const { open, turn, lift, sink } = flight, size = home.r * 1.42, rise = clamp(lift * 1.25);
    for (const b of badges) {
      const flat = b.wide === undefined ? 0 : open, bend = Math.max(1e-4, 1 - flat);
      const length = Math.PI * 2 * size, whole = b.wide === undefined ? length : length + (b.wide - length) * (1 - (1 - flat) ** 2.5);
      const share = b.wide === undefined ? b.share : b.share * (b.part + (1 - b.part) * flat);
      const angle = Math.PI * 2 * share * bend + turn, radius = whole / (Math.PI * 2 * bend);
      const reach = .62 + .38 * rise;
      const x = radius * Math.sin(angle) * reach, z = (radius * (Math.cos(angle) - 1) + size * bend) * reach;
      const gap = b.lines > 1 ? (b.line - .5) * home.r * .92 : 0;
      const depth = 1 + z / size * .24 * bend;
      const cx = ball.x + ((b.middle ?? ball.x) - ball.x) * flat, cy = ball.y + gap + ((b.y ?? ball.y) - ball.y - gap) * flat;
      const px = cx + x, py = cy + z * .3 * bend;
      const base = home.badge * (b.w ? 1 + (b.w / home.badge - 1) * flat : 1) * depth * (.5 + .5 * rise);
      // Behind the ball a crest is hidden, at its edge it slips away softly.
      const cover = z < 0 ? clamp((Math.hypot(px - ball.x, py - ball.y) - ball.r + 4) / 14) : 1;
      const shade = 1 - .5 * clamp(-z / size) * bend;
      const own = b.x === undefined ? { x: 22, y: 22, w: 44 } : b;
      b.el.style.transform = `translate(${px - own.x}px,${py - own.y}px) scale(${base / own.w})`;
      b.el.style.opacity = clamp(lift * 3) * (cover + (1 - cover) * clamp(sink * 1.6)) * shade * (b.wide === undefined ? 1 - clamp(sink * 1.5) : 1);
      b.el.style.zIndex = Math.round(100 + z / size * 50);
    }
  }
  function open(a, g) {
    prepare(a, g);
    const words = next.querySelectorAll('.intro .what,.order p,.order .n,.intro .go,.cup-top .lead,.cup-top .ways,.cup-top .podium strong,.cup-top .podium a>span:not(.crest)');
    const bars = next.querySelectorAll('.leagues,.site'), title = next.querySelector('h1');
    flight.turn = -Math.PI * 1.5;
    root.classList.add('flying');
    // The next page is fetched while this one still moves.
    const early = document.createElement('link');
    early.rel = 'prefetch';
    early.href = a.href;
    document.head.append(early);
    act = gsap.timeline({ onComplete: () => leave(a) })
      .to(flight, { leave: 1, duration: .5, ease: 'power2.out' }, 0)
      .to(flight, { lift: 1, duration: .85, ease: 'power3.out' }, 0)
      .to(flight, { turn: 0, duration: 1.5, ease: 'power3.out' }, 0)
      .fromTo(bars, { opacity: 0 }, { opacity: 1, duration: .4, ease: 'none' }, .1)
      .to(flight, { open: 1, duration: 1, ease: 'power3.inOut' }, .62)
      .to(flight, { sink: 1, duration: .7, ease: 'power2.inOut' }, .72)
      .fromTo(title, { opacity: 0, y: 26 }, { opacity: 1, y: 0, duration: .6, ease: 'power2.out' }, 1.12)
      .add(() => next.classList.remove('dim', 'open'), 1.44)
      .fromTo(words, { opacity: 0 }, { opacity: 1, duration: .35, ease: 'none' }, 1.42);
  }
  /** Nothing moves any more: the same picture is shown again by the next page until that page is ready. */
  function leave(a) {
    let url = a.href;
    try {
      for (const b of badges) { b.el.removeAttribute('style'); if (b.wide === undefined) b.el.remove(); }
      gsap.set(next.querySelectorAll('h1,.leagues,.site,.what,.order p,.n,.go,.lead,.ways,strong,.podium span'), { clearProps: 'opacity,transform,translate,rotate,scale' });
      sessionStorage.setItem('crest-arrival', JSON.stringify({ league: a.dataset.league, time: Date.now(), scroll: next.querySelector('.leagues .wrap')?.scrollLeft ?? 0, html: next.outerHTML }));
      url += '#boot';
    } catch { /* Storage may be disabled. */ }
    location.assign(url);
  }
  function reset() {
    act?.kill();
    next?.remove();
    intro = 3;
    state.chosen = -1;
    Object.assign(flight, calm);
    root.classList.remove('flying');
    updateScroll();
  }
  addEventListener('pageshow', e => { if (e.persisted) reset(); }, { signal });
  addEventListener('scroll', updateScroll, { signal, passive: true });
  worlds.forEach((a, g) => {
    a.addEventListener('pointerenter', () => { hover = g; }, { signal });
    a.addEventListener('pointerleave', () => { hover = -1; }, { signal });
    a.addEventListener('click', e => {
      if (e.detail === 0 || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || a.target === '_blank') return;
      // Without its print there is no ball to fly to: an ordinary link then.
      if (uniforms.loaded.value[g] < 1) return;
      e.preventDefault();
      if (state.chosen >= 0) return;
      state.chosen = g;
      intro = 3;
      open(a, g);
    }, { signal });
  });
  function draw(_, delta) {
    if (!near || document.hidden) return;
    const dt = Math.min(delta, 50) / 1000;
    if (times) pace(delta);
    uniforms.time.value += dt;
    spin.y += dt * .68;
    uniforms.turn.value.setFromMatrix4(turned.makeRotationFromEuler(spin));
    uniforms.phase.value = inHero ? 0 : 1;
    if (inHero) {
      intro += dt;
      uniforms.arrived.value = clamp(intro / .48);
      uniforms.at.value = clamp((intro - 1.48) / .88);
      root.classList.toggle('formed', intro > 1.78);
      const growth = uniforms.growth.value;
      worlds.forEach((_, i) => {
        growth[i] += ((i === hover ? 1.07 : 1) - growth[i]) * Math.min(1, dt * 8);
        const mesh = balls[i], mine = i === state.chosen;
        if (intro > 2.36) longitude[i] += dt * (Math.PI / 10 + (growth[i] - 1) * 2 + (mine ? 7 * flight.lift * (1 - flight.sink) : 0));
        mesh.position.copy(centres[i]);
        let scale = uniforms.radius.value * growth[i];
        if (mine) {
          const { lift, sink } = flight, pixel = home.pixel;
          mesh.position.x *= 1 - lift;
          mesh.position.y += ((height / 2 - (home.y - home.box.top)) / pixel - mesh.position.y) * lift;
          scale += (home.r / pixel - scale) * lift;
          scale *= 1 - .45 * sink;
        } else if (state.chosen >= 0) {
          mesh.position.x += (centres[i].x - centres[state.chosen].x) * .22 * flight.leave;
          mesh.position.y += (centres[i].y - centres[state.chosen].y) * .22 * flight.leave;
          scale *= 1 - .18 * flight.leave;
        }
        mesh.lookAt(viewer);
        mesh.rotateZ(.16);
        mesh.rotateY(longitude[i] + Math.min(intro - 2.36, 0) * Math.PI / 10);
        uniforms.rotations.value[i].setFromMatrix4(turned.makeRotationFromQuaternion(mesh.quaternion));
        mesh.scale.setScalar(scale);
        if (mesh.material.uniforms.printMap.value) uniforms.loaded.value[i] = clamp(uniforms.loaded.value[i] + dt * 5);
        const arrival = clamp((uniforms.at.value - .75) * 4);
        const solid = arrival * arrival * (3 - 2 * arrival) * uniforms.loaded.value[i];
        const loaded = uniforms.loaded.value[i], still = intro > 2.5 && loaded < 1;
        orbs[i].classList.toggle('still', still);
        hold[i] = still ? clamp(hold[i] + dt * 4) : 0;
        uniforms.solid.value[i] = state.chosen < 0 ? Math.max(solid, hold[i]) : 1;
        mesh.material.uniforms.opacity.value = solid * (mine ? 1 - flight.sink : 1 - flight.leave);
        mesh.visible = mesh.material.uniforms.opacity.value > .001;
        angles[i] += dt * (.2 + (growth[i] - 1) * 6);
      });
    } else {
      for (const mesh of balls) mesh.visible = false;
      uniforms.arrived.value = 1;
      uniforms.at.value = 1 + clamp((sceneProgress - .36) / .27);
      const box = scenes.getBoundingClientRect();
      titles.step(dt, sceneProgress < .3 && box.top < height * .3);
      standings.step(dt, sceneProgress > .66 && box.bottom > height * .7);
      const index = Number(sceneProgress >= .5);
      if (shownScene !== index) {
        shownScene = index;
        tells.forEach((el, i) => { el.hidden = i !== index; });
        lists.forEach((el, i) => { el.hidden = i !== index; });
      }
    }
    if (state.chosen >= 0) {
      const ball = balls[state.chosen], box = home.box;
      place({ x: box.left + width / 2 + ball.position.x * home.pixel, y: box.top + height / 2 - ball.position.y * home.pixel, r: ball.scale.x * home.pixel });
    }
    cloud.visible = !inHero || uniforms.solid.value.some(opacity => opacity < 1);
    camera.position.set(0, 0, FAR);
    camera.lookAt(0, 0, 0);
    orbit(inHero ? clamp((uniforms.at.value - .48) / .52) : 0);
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

  const resized = new ResizeObserver(() => { size(); updateScroll(); });
  function stop() {
    if (over) return;
    over = true;
    act?.kill();
    next?.remove();
    leaving.abort();
    resized.disconnect();
    gsap.ticker.remove(draw);
    root.classList.remove('playing', 'formed', 'flying');
    for (const orb of orbs) orb.classList.remove('still');
    root.classList.add('static-balls');
    hero.prepend(canvas);
    for (const el of [...tells, ...lists, ...odds.flatMap(o => [o.list, ...o.items]), ...tables.flatMap(t => t.lists)]) { el.hidden = false; el.style.removeProperty('transform'); }
    for (const m of moons) { m.material.map.dispose(); m.material.dispose(); }
    for (const mesh of balls) {
      mesh.material.uniforms.printMap.value?.dispose();
      mesh.material.dispose();
    }
    sphere.dispose();
    geometry.dispose();
    material.dispose();
    gl.dispose();
    gl.forceContextLoss();
    if (root.isConnected) root.dispatchEvent(new Event('still', { bubbles: true }));
  }
  canvas.addEventListener('webglcontextlost', stop, { signal });
  try {
    root.classList.add('playing');
    root.dispatchEvent(new Event('moving', { bubbles: true }));
    size();
    titles.mark();
    standings.mark();
    updateScroll();
    draw(0, 16);
    resized.observe(hero);
    resized.observe($('.worlds'));
    worlds.forEach(loadPrint);
    launch();
    gsap.ticker.add(draw);
  } catch (error) { stop(); throw error; }
  return stop;
}
