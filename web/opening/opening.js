// One particle cloud moves from the opening worlds to the two season scenes.
import {
  BufferAttribute, BufferGeometry, CanvasTexture, Color, DoubleSide, Euler, Matrix4, Matrix3, Mesh, SphereGeometry, Texture, RepeatWrapping, PerspectiveCamera, Points, Scene,
  ShaderMaterial, Sprite, SpriteMaterial, SRGBColorSpace, Vector3, Vector4, WebGLRenderer, gsap,
} from './libraries.js';

const MANY = 10000, FEW = 5000;
const WORLDS = ['#2997ff', '#b45cff', '#ff4b3e', '#4a7dff'];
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
attribute vec3 bar, flow, inkBall, inkBar, inkFlow, inkWorld; attribute vec4 world; attribute float chance;
uniform float at, time, size, radius, span, middle, chosen, zoom, arrived;
uniform float growth[WORLDS], solid[WORLDS], loaded[WORLDS], hollow[WORLDS], phase;
uniform mat3 rotations[WORLDS];
uniform vec3 accents[WORLDS];
/* PRINT_SAMPLERS */
${LIGHT}
uniform vec4 ball; uniform mat3 turn; uniform vec3 centres[WORLDS];
varying vec3 ink; varying float seen;
float go(float from) { float x = clamp((at - from) * 1.7 - chance * .7, 0., 1.); return x * x * (3. - 2. * x); }
void main() {
  float one = go(0.), two = go(1.);
  // The ball gathers from all sides at the start.
  vec3 n = turn * position, a = ball.xyz + n * ball.w;
  a += n * (1. - arrived) * (2. + chance * 7.);
  // From the predicted place to the real one.
  float t = fract(flow.x + time * .035);
  vec3 c = vec3(middle + (t - .5) * 2. * span, mix(flow.y, flow.z, smoothstep(.12, .88, t)), 0.);
  int g = int(world.w + .5);
  vec3 m = rotations[g] * world.xyz, d = centres[g] + m * radius * growth[g];
  vec3 p = (phase < .5 ? mix(a, d, one) : mix(bar, c, two));
  if (phase < .5 && abs(chosen - world.w) < .5) {
    p += m * zoom * zoom * (.4 + chance * 2.);
    p.z += zoom * zoom * chance * 2.5;
  }
  float air = phase < .5 ? sin(3.14159 * one) : sin(3.14159 * two);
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
  ink = phase < .5 ? mix(inkBall * (.18 + diffuse * .15 + .9 * max(0.,dot(n,sun))),lit,one) : mix(inkBar,inkFlow,two);
  float front = phase < .5 ? mix(smoothstep(-.1,.1,n.z),smoothstep(-.08,.12,dot(m, normalize(cameraPosition - d))),one) : 1.;
  float ends = phase < .5 ? 1. : mix(1.,smoothstep(0.,.05,t) * (1. - smoothstep(.95,1.,t)),two);
  float mine = chosen < -.5 || abs(world.w - chosen) < .5 ? 1. : 1. - zoom;
  seen = mask * (phase < .5 ? 1. - solid[g] : 1.) * front * ends * mine * smoothstep(0., .5, arrived);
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
export function start(root) {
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
      try { root.classList.remove('static-balls'); stopCloud = animate(root); } catch (error) { console.warn('Static opening', error); }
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

function animate(root) {
  const $ = q => root.querySelector(q), $$ = q => [...root.querySelectorAll(q)];
  const hero = $('.world-stage'), stage = $('.journey-stage'), scenes = $('.season-scenes'), canvas = $('canvas');
  const tells = $$('.journey-stage .tell'), champions = $$('.champions li'), actual = $$('.actual li'), worlds = $$('.worlds a');
  if (!worlds.length || !champions.length || actual.length < 2) return;
  const lists = [$('.champions'), $('.expected'), $('.actual')];
  const chances = champions.map(li => +li.dataset.chance), inks = champions.map(li => bright(li.dataset.colors.split(',')));
  const places = actual.map(li => [+li.dataset.then, +li.dataset.now]);
  const draws = +root.dataset.draws, comma = root.dataset.comma;
  const grouped = n => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, comma);

  const options = { alpha: true, antialias: false, powerPreference: 'high-performance' };
  const context = canvas.getContext('webgl2', options);
  if (!context) return;
  const gl = new WebGLRenderer({ canvas, context, ...options });
  gl.debug.onShaderError = () => { throw new Error('Opening shader could not be linked'); };
  const scene = new Scene(), camera = new PerspectiveCamera(ANGLE, 1, .1, 60);
  const state = { chosen: -1 }, view = { x: 0, y: 0, z: FAR };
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
  async function loadPrint(a, i) {
    const image = new Image();
    image.src = './balls/' + a.dataset.league + '.webp';
    try { await image.decode(); } catch { return; }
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
    const low = height < 500, small = height < 700, top = wide ? (low ? 1.95 : 2.35) : small ? 1.1 : 1.45, step = (wide ? (low ? 4.3 : 4.8) : small ? 3.5 : 3.85) / (places.length - 1);
    for (let i = 0; i < count; i++) {
      const [then, now] = places[i % places.length], up = then - now, thick = (r[i] + r[(i * 7 + 3) % count] - 1) * .05, v = Math.min(1, .35 + Math.abs(up) * .11);
      flow.setXYZ(i, r[(i * 13 + 5) % count], top - (then - 1) * step + thick, top - (now - 1) * step + thick);
      color.set(up > 0 ? ABOVE : up < 0 ? BELOW : LEVEL);
      inkFlow.setXYZ(i, color.r * v, color.g * v, color.b * v);
    }
    root.style.setProperty('--step', step / (2 * REACH) * height + 'px');
    put(lists[1], uniforms.middle.value - uniforms.span.value, top);
    put(lists[2], uniforms.middle.value + uniforms.span.value, top);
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
    uniforms.middle.value = half * (wide ? .30 : -.23);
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
      const { g, angle } = m.userData, a = angle + angles[g], x = Math.cos(a), z = Math.sin(a), c = centres[g];
      const mine = state.chosen < 0 || state.chosen === g ? 1 : 1 - uniforms.zoom.value;
      const behind = z < 0 && Math.abs(x) * 1.28 < .98;
      m.material.opacity = shown * mine * (behind ? 0 : z < 0 ? .45 : 1);
      m.visible = m.material.opacity > .01 && g !== state.chosen;
      m.renderOrder = z > 0 ? 2 : -2;
      m.position.set(c.x + x * r * 1.28, c.y - z * r * .4, z * r * 1.5);
      m.scale.set(k, k, 1);
    }
  }

  let intro = 0, sceneProgress = 0, inHero = true, near = true, hover = -1, timer, over = false;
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
  let handoff;
  function gather(a, g) {
    const files = a.dataset.crests.split(' ');
    const ring = document.createElement('div');
    ring.className = 'crest-ring leaving dark';
    ring.setAttribute('aria-hidden', 'true');
    ring.style.setProperty('--glow', WORLDS[g]);
    const orb = a.querySelector('.orb').getBoundingClientRect(), box = canvas.getBoundingClientRect();
    const badges = files.map((src, i) => {
      const badge = document.createElement('span');
      badge.className = 'crest';
      badge.style.setProperty('--angle', (i / files.length - .25) + 'turn');
      if (src !== '-') {
        const image = new Image();
        image.alt = '';
        image.src = src;
        badge.append(image);
      }
      ring.append(badge);
      return badge;
    });
    document.body.append(ring);
    handoff = ring;
    badges.forEach((badge, i) => {
      const moon = moons.find(m => m.userData.g === g && m.userData.slot === i);
      const end = badge.getBoundingClientRect(), p = moon?.position.clone().project(camera);
      const x = p ? box.left + (1 + p.x) * box.width / 2 : orb.left + orb.width / 2;
      const y = p ? box.top + (1 - p.y) * box.height / 2 : orb.top + orb.height / 2;
      const dx = x - end.left - end.width / 2, dy = y - end.top - end.height / 2;
      badge.animate([
        { transform: `translate(${dx}px,${dy}px) scale(${orb.width * .135 / end.width})`, opacity: moon?.material.opacity ?? 0 },
        { transform: 'none', opacity: 1 },
      ], { duration: 780, easing: 'cubic-bezier(.38,0,.18,1)', fill: 'backwards' });
    });
    return files;
  }
  function reset() {
    handoff?.remove();
    clearTimeout(timer);
    intro = 3;
    state.chosen = uniforms.chosen.value = -1;
    gsap.killTweensOf([view, uniforms.zoom]);
    Object.assign(view, { x: 0, y: 0, z: FAR });
    uniforms.zoom.value = 0;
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
      e.preventDefault();
      if (state.chosen >= 0) return;
      state.chosen = uniforms.chosen.value = g;
      intro = 3;
      const c = centres[g];
      const crests = gather(a, g);
      root.classList.add('flying');
      gsap.to(view, { x: c.x, y: c.y, z: .12, duration: .83, ease: 'power2.in' });
      gsap.to(uniforms.zoom, { value: 1, duration: .76, ease: 'power2.in' });
      timer = setTimeout(() => {
        let url = a.href;
        try {
          sessionStorage.setItem('crest-arrival', JSON.stringify({ league: a.dataset.league, time: Date.now(), crests }));
          url += '#boot';
        } catch { /* Storage may be disabled. */ }
        location.assign(url);
      }, 890);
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
        const mesh = balls[i], zoom = uniforms.zoom.value;
        if (intro > 2.36) longitude[i] += dt * (Math.PI / 10 + (growth[i] - 1) * 2);
        mesh.position.copy(centres[i]);
        mesh.lookAt(viewer);
        mesh.rotateZ(.16);
        mesh.rotateY(longitude[i] + Math.min(intro - 2.36, 0) * Math.PI / 10);
        uniforms.rotations.value[i].setFromMatrix4(turned.makeRotationFromQuaternion(mesh.quaternion));
        mesh.scale.setScalar(uniforms.radius.value * growth[i]);
        if (mesh.material.uniforms.printMap.value) uniforms.loaded.value[i] = clamp(uniforms.loaded.value[i] + dt * 5);
        const arrival = clamp((uniforms.at.value - .75) * 4);
        const solid = arrival * arrival * (3 - 2 * arrival) * uniforms.loaded.value[i];
        uniforms.solid.value[i] = solid * (state.chosen === i ? 1 - zoom : 1);
        mesh.material.uniforms.opacity.value = solid * (1 - zoom);
        mesh.visible = mesh.material.uniforms.opacity.value > .001;
        angles[i] += dt * (.2 + (growth[i] - 1) * 6);
      });
    } else {
      for (const mesh of balls) mesh.visible = false;
      uniforms.arrived.value = 1;
      uniforms.at.value = 1 + clamp((sceneProgress - .36) / .27);
      const index = Number(sceneProgress >= .5);
      if (shownScene !== index) {
        shownScene = index;
        tells.forEach((el, i) => { el.hidden = i !== index; });
        lists.forEach((el, i) => { el.hidden = Number(i > 0) !== index; });
      }
    }
    cloud.visible = !inHero || uniforms.solid.value.some(opacity => opacity < 1);
    camera.position.set(view.x, view.y, view.z);
    camera.lookAt(view.x, view.y, 0);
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
    clearTimeout(timer);
    handoff?.remove();
    leaving.abort();
    resized.disconnect();
    gsap.ticker.remove(draw);
    gsap.killTweensOf([view, uniforms.zoom]);
    root.classList.remove('playing', 'formed', 'flying');
    root.classList.add('static-balls');
    hero.prepend(canvas);
    for (const el of [...tells, ...lists, ...champions]) { el.hidden = false; el.style.removeProperty('transform'); }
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
