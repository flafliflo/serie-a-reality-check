//! A night-time pitch on a canvas, seen from behind the attack. The landing page and the goal replays share it.
use crate::browser::{calm, now_ms};
use crate::scene::*;
use leptos::html::Canvas;
use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d as Ctx, HtmlCanvasElement, Path2d};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending {
    Goal,
    Saved,
    Wide,
}

/// One attack: passes along the ground, then a shot.
#[derive(Clone)]
pub struct Play {
    pub route: Vec<(f64, f64)>,
    pub ending: Ending,
    /// Where the ball crosses the goal line: across and height in metres.
    pub at: (f64, f64),
    pub attack: String,
    pub keeper: String,
    /// Draw the angle to the goal before the shot.
    pub aim: bool,
}

const PASS: f64 = 520.;
const AIM: f64 = 900.;
const AFTER: f64 = 1500.;

impl Play {
    fn shot_from(&self) -> P3 {
        let (x, y) = *self.route.last().expect("a shot needs a place");
        [x, y, 0.11]
    }
    fn aim_ms(&self) -> f64 {
        if self.aim { AIM } else { 160. }
    }
    fn fly_ms(&self) -> f64 {
        let from = self.shot_from();
        380. + goal_distance(from[0], from[1]) * 14.
    }
    /// When the ball reaches the goal.
    pub fn arrival(&self) -> f64 {
        PASS * (self.route.len() - 1) as f64 + self.aim_ms() + self.fly_ms()
    }
    pub fn length(&self) -> f64 {
        self.arrival() + AFTER
    }
    fn target(&self) -> P3 {
        match self.ending {
            Ending::Saved => [LENGTH - 0.6, self.at.0, self.at.1],
            _ => [LENGTH, self.at.0, self.at.1],
        }
    }
}

struct Show {
    play: Play,
    start: f64,
    told: bool,
}

/// Commands from the page to the running canvas.
#[derive(Clone)]
pub struct Stage {
    inner: Rc<RefCell<Inner>>,
}

struct Inner {
    canvas: Option<HtmlCanvasElement>,
    show: Option<Show>,
    /// Where the ball waits before the first shot.
    mark: Option<(f64, f64)>,
    camera: Option<Camera>,
    size: (f64, f64),
    /// Set while a frame is planned.
    awake: bool,
    done: Option<Box<dyn Fn()>>,
}

impl Stage {
    pub fn new() -> Stage {
        Stage { inner: Rc::new(RefCell::new(Inner { canvas: None, show: None, mark: None, camera: None, size: (0., 0.), awake: false, done: None })) }
    }

    /// Puts the ball down and shows the angle, until someone shoots.
    pub fn aim(&self, at: (f64, f64)) {
        self.inner.borrow_mut().mark = Some(at);
    }

    /// Called every time a ball reaches the goal.
    pub fn on_arrival(&self, f: impl Fn() + 'static) {
        self.inner.borrow_mut().done = Some(Box::new(f));
    }

    pub fn play(&self, play: Play) {
        let start = if calm() { now_ms() - play.arrival() - 200. } else { now_ms() };
        self.inner.borrow_mut().show = Some(Show { play, start, told: false });
        self.wake();
    }

    /// The spot on the pitch under a point of the canvas, if it is in the attacking third.
    pub fn spot(&self, px: f64, py: f64) -> Option<(f64, f64)> {
        let inner = self.inner.borrow();
        let c = inner.camera.as_ref()?;
        // Rays are cheap to invert by search: the picture is monotone in both directions.
        let (mut lo, mut hi) = (LENGTH - 40., LENGTH - 0.6);
        for _ in 0..30 {
            let x = (lo + hi) / 2.;
            if c.at([x, WIDTH / 2., 0.]).1 > py { lo = x } else { hi = x }
        }
        let x = (lo + hi) / 2.;
        let (mid, _, scale) = c.at([x, WIDTH / 2., 0.]);
        let y = WIDTH / 2. - (px - mid) / scale;
        Some((x.clamp(LENGTH - 36., LENGTH - 1.), y.clamp(4., WIDTH - 4.)))
    }

    fn wake(&self) {
        if std::mem::replace(&mut self.inner.borrow_mut().awake, true) {
            return;
        }
        let me = self.clone();
        request_animation_frame(move || me.frame());
    }

    fn frame(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.awake = false;
        let Some(canvas) = inner.canvas.clone().filter(|c| c.is_connected()) else { return };
        let ctx: Ctx = canvas.get_context("2d").ok().flatten().expect("a 2d canvas").unchecked_into();
        let ratio = window().device_pixel_ratio().min(2.);
        let (w, h) = (f64::from(canvas.client_width()), f64::from(canvas.client_height()));
        if w < 2. || h < 2. {
            return;
        }
        if (canvas.width(), canvas.height()) != ((w * ratio) as u32, (h * ratio) as u32) {
            canvas.set_width((w * ratio) as u32);
            canvas.set_height((h * ratio) as u32);
        }
        if inner.size != (w, h) {
            inner.size = (w, h);
            inner.camera = Some(camera(w, h));
        }
        let cam = inner.camera.expect("set above");
        let _ = ctx.set_transform(ratio, 0., 0., ratio, 0., 0.);
        let t = inner.show.as_ref().map(|s| now_ms() - s.start);
        draw(&ctx, &cam, w, h, inner.show.as_ref().map(|s| &s.play).zip(t), inner.mark);
        let mut arrived = false;
        let mut busy = false;
        if let (Some(s), Some(t)) = (&mut inner.show, t) {
            arrived = !s.told && t >= s.play.arrival();
            s.told |= arrived;
            busy = t < s.play.length() && !(calm() && s.told);
        }
        let done = arrived.then(|| inner.done.take()).flatten();
        drop(inner);
        if let Some(f) = done {
            f();
            self.inner.borrow_mut().done.get_or_insert(f);
        }
        if busy {
            self.wake();
        }
    }
}

fn camera(w: f64, h: f64) -> Camera {
    // Narrow screens look from further away, so the goal and the box stay in the picture.
    let aspect = w / h;
    if aspect < 1. {
        Camera::new([LENGTH - 44., WIDTH / 2., 16.], [LENGTH - 14., WIDTH / 2., 0.], 44., w, h)
    } else {
        Camera::new([LENGTH - 44., WIDTH / 2., 11.5], [LENGTH - 6., WIDTH / 2., 1.2], (30. * aspect).clamp(44., 56.), w, h)
    }
}

fn path(ctx: &Ctx, d: &str, fill: Option<&str>, stroke: Option<(&str, f64)>) {
    let Ok(p) = Path2d::new_with_path_string(d) else { return };
    if let Some(c) = fill {
        ctx.set_fill_style_str(c);
        ctx.fill_with_path_2d(&p);
    }
    if let Some((c, width)) = stroke {
        ctx.set_stroke_style_str(c);
        ctx.set_line_width(width);
        ctx.stroke_with_path(&p);
    }
}

fn disc(ctx: &Ctx, x: f64, y: f64, rx: f64, ry: f64, colour: &str) {
    ctx.begin_path();
    let _ = ctx.ellipse(x, y, rx.max(0.1), ry.max(0.1), 0., 0., std::f64::consts::TAU);
    ctx.set_fill_style_str(colour);
    ctx.fill();
}

/// Repeatable numbers from 0 to 1, for the crowd.
fn grain(i: u32) -> f64 {
    let mut h = i.wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA77);
    h ^= h >> 13;
    f64::from(h % 10_000) / 10_000.
}

fn figure(ctx: &Ctx, c: &Camera, at: P3, lean: f64, colour: &str) {
    // A plain peg: body and head. Leaning makes the goalkeeper dive.
    let (x0, y0, s) = c.at(at);
    let up = |h: f64| (x0 + s * h * lean.sin(), y0 - s * h * lean.cos());
    disc(ctx, x0, y0, s * 0.5, s * 0.14, "rgba(0,0,0,.35)");
    let ((x1, y1), (x2, y2), (hx, hy)) = (up(0.28), up(1.28), up(1.68));
    ctx.begin_path();
    ctx.move_to(x1, y1);
    ctx.line_to(x2, y2);
    ctx.set_line_cap("round");
    ctx.set_stroke_style_str(colour);
    ctx.set_line_width(s * 0.52);
    ctx.stroke();
    disc(ctx, hx, hy, s * 0.17, s * 0.17, "#f0d2bd");
}

/// The angle between the posts, seen from the ball.
fn angle(ctx: &Ctx, c: &Camera, from: P3, grow: f64, fade: f64) {
    let post = |y: f64| mix(from, [LENGTH, y, 0.02], grow);
    let (l, r) = (post(WIDTH / 2. - POST), post(WIDTH / 2. + POST));
    path(ctx, &c.path(&[from, l, r], true), Some(&format!("rgba(41,151,255,{:.2})", 0.34 * fade)), Some((&format!("rgba(120,190,255,{:.2})", 0.9 * fade), 1.5)));
}

fn draw(ctx: &Ctx, c: &Camera, w: f64, h: f64, show: Option<(&Play, f64)>, mark: Option<(f64, f64)>) {
    ctx.set_fill_style_str("#000");
    ctx.fill_rect(0., 0., w, h);
    let goal_time = show.filter(|(p, t)| p.ending == Ending::Goal && *t > p.arrival()).map(|(p, t)| t - p.arrival());
    let cheer = goal_time.map_or(0., |t| (1. - t / AFTER).max(0.));

    // Crowd behind the goal: faint lights that jump and flash after a goal.
    for i in 0..620u32 {
        let (a, b, k) = (grain(i * 3 + 1), grain(i * 3 + 2), grain(i * 3 + 3));
        let hop = if cheer > 0. { cheer * 0.9 * (goal_time.unwrap_or(0.) / 90. + k * 6.).sin().abs() } else { 0. };
        let (x, y, s) = c.at([LENGTH + 9. + b * 22., -26. + a * 120., 1.5 + b * 13. + hop]);
        let light = 0.10 + 0.22 * k * (1. - b * 0.5) + cheer * 0.5 * k;
        ctx.set_fill_style_str(&if k > 0.86 { format!("rgba(120,170,255,{light:.2})") } else { format!("rgba(255,255,255,{light:.2})") });
        let r = s * 0.13;
        ctx.fill_rect(x - r, y - r, 2. * r, 2. * r);
    }

    // Grass in mown bands, fading out towards the visitor.
    let band = |x0: f64, x1: f64| c.path(&[[x0, -14., 0.], [x1, -14., 0.], [x1, WIDTH + 14., 0.], [x0, WIDTH + 14., 0.]], true);
    path(ctx, &band(LENGTH - 60., LENGTH + 7.), Some("#0d3b22"), None);
    for i in 0..6 {
        let x = LENGTH - 5.5 * (2. * f64::from(i) + 1.);
        path(ctx, &band(x - 5.5, x), Some("#104528"), None);
    }
    let (_, line_y, scale) = c.at([LENGTH, WIDTH / 2., 0.]);
    if let Ok(g) = ctx.create_radial_gradient(w / 2., line_y + 60., 10., w / 2., line_y + 60., w.max(h) * 0.62) {
        let _ = g.add_color_stop(0., &format!("rgba(210,255,225,{:.2})", 0.16 + cheer * 0.14));
        let _ = g.add_color_stop(0.5, "rgba(0,0,0,.05)");
        let _ = g.add_color_stop(1., "rgba(0,0,0,.72)");
        ctx.set_fill_style_canvas_gradient(&g);
        ctx.fill_rect(0., line_y - scale * 1.2, w, h);
    }
    ctx.set_line_join("round");
    path(ctx, &markings(c), None, Some(("rgba(255,255,255,.55)", 1.5)));
    let (frame, net) = goal(c, LENGTH);
    path(ctx, &net, None, Some((if cheer > 0. { "rgba(255,255,255,.45)" } else { "rgba(255,255,255,.22)" }, 0.8)));

    let mid = WIDTH / 2.;
    let Some((play, t)) = show else {
        if let Some((x, y)) = mark {
            angle(ctx, c, [x, y, 0.11], 1., 1.);
            let (bx, by, bs) = c.at([x, y, 0.11]);
            disc(ctx, bx, by, (bs * 0.17).max(4.), (bs * 0.17).max(4.), "#fff");
        }
        figure(ctx, c, [LENGTH - 0.5, mid, 0.], 0., "#c8c8cc");
        path(ctx, &frame, None, Some(("#fff", (scale * 0.13).max(2.))));
        return;
    };
    let from = play.shot_from();
    let passes = PASS * (play.route.len() - 1) as f64;
    let shot = passes + play.aim_ms();
    let fly = ((t - shot) / play.fly_ms()).clamp(0., 1.);

    if play.aim {
        angle(ctx, c, from, ease((t - passes) / (AIM * 0.7)), 1. - ((t - play.arrival()) / 900.).clamp(0., 1.) * 0.75);
    }
    // Attackers wait where they pass or shoot.
    for (i, (x, y)) in play.route.iter().enumerate() {
        if t > PASS * i as f64 - 500. {
            figure(ctx, c, [x - 0.7, y + 0.35, 0.], 0., &play.attack);
        }
    }
    // The goalkeeper guards the middle of the angle, then dives.
    let stand = (mid + (from[1] - mid) * 0.12).clamp(mid - 2.6, mid + 2.6);
    let reach = match play.ending {
        Ending::Saved => 1.,
        Ending::Goal => 0.45,
        Ending::Wide => 0.35,
    };
    let dive = ease((fly - 0.25) / 0.75);
    let keeper_y = stand + (play.at.0 - stand) * reach * dive * 0.75;
    let lean = -(play.at.0 - stand).signum() * dive * reach * (play.at.0 - stand).abs().min(2.) * 0.62;
    let keeper = |ctx: &Ctx| figure(ctx, c, [LENGTH - 0.5, keeper_y, 0.1 * dive], lean, &play.keeper);

    // Ball position now, and the trail behind it.
    let target = play.target();
    let lift = if play.at.1 > 1. { 0.5 } else { 0.25 };
    let place = |t: f64| -> P3 {
        if t < passes {
            let i = (t.max(0.) / PASS) as usize;
            let ((x0, y0), (x1, y1)) = (play.route[i], play.route[i + 1]);
            mix([x0, y0, 0.11], [x1, y1, 0.11], ease((t.max(0.) / PASS).fract()))
        } else if t < shot {
            from
        } else {
            flight(from, target, lift, ((t - shot) / play.fly_ms()).clamp(0., 1.))
        }
    };
    let mut ball = place(t);
    let late = t - play.arrival();
    if late > 0. {
        let k = (late / 420.).min(1.);
        match play.ending {
            Ending::Goal => ball = [LENGTH + 1.7 * ease(k), target[1], (target[2] * (1. - k * k)).max(0.11)],
            Ending::Saved => ball = [LENGTH - 0.6 - 3. * ease(k), target[1] + (target[1] - mid).signum() * 2.4 * ease(k), (target[2] * (1. - k * k)).max(0.11)],
            Ending::Wide => ball = mix(target, [LENGTH + 8., target[1] + (target[1] - mid) * 0.25, target[2] + 0.4], k),
        }
    }
    let in_front = ball[0] < LENGTH - 0.5;
    if in_front {
        keeper(ctx);
        path(ctx, &frame, None, Some(("#fff", (scale * 0.13).max(2.))));
    }
    let tail = if t > shot { shot } else { passes.min((t - 260.).max(0.)) };
    let end = t.min(play.arrival());
    let fade = (1. - late.max(0.) / 1100.).max(0.);
    ctx.set_line_cap("round");
    for i in 0..24 {
        let at = |k: i32| place(tail + (end - tail) * f64::from(k) / 24.);
        let (a, b) = (c.at(at(i)), c.at(at(i + 1)));
        ctx.begin_path();
        ctx.move_to(a.0, a.1);
        ctx.line_to(b.0, b.1);
        ctx.set_stroke_style_str(&format!("rgba(255,255,255,{:.3})", f64::from(i) / 24. * 0.8 * fade));
        ctx.set_line_width((b.2 * 0.16).max(1.5));
        ctx.stroke();
    }
    let (sx, sy, ss) = c.at([ball[0], ball[1], 0.]);
    disc(ctx, sx, sy, ss * 0.2, ss * 0.07, "rgba(0,0,0,.45)");
    let (bx, by, bs) = c.at(ball);
    let r = (bs * 0.17).max(3.);
    disc(ctx, bx, by, r, r, "#fff");
    if !in_front {
        path(ctx, &frame, None, Some(("#fff", (scale * 0.13).max(2.))));
        keeper(ctx);
    }
}

/// The canvas itself. It redraws only while something moves or its size changes.
#[component]
pub fn StageView(stage: LocalStorageStage, #[prop(into)] label: Signal<String>, #[prop(optional, into)] on_spot: Option<Callback<(f64, f64)>>) -> impl IntoView {
    let node = NodeRef::<Canvas>::new();
    Effect::new(move |_| {
        let Some(canvas) = node.get() else { return };
        stage.with_value(|s| {
            s.inner.borrow_mut().canvas = Some(canvas.clone());
            s.wake();
        });
    });
    let resize = window_event_listener_untyped("resize", move |_| {
        stage.try_with_value(Stage::wake);
    });
    on_cleanup(move || resize.remove());
    view! {
        <canvas node_ref=node role="img" aria-label=move || label.get() class:aim=on_spot.is_some() on:click=move |e: web_sys::MouseEvent| {
            let spot = stage.with_value(|s| s.spot(f64::from(e.offset_x()), f64::from(e.offset_y())));
            if let (Some(f), Some(at)) = (on_spot, spot) {
                f.run(at);
            }
        }></canvas>
    }
}

pub type LocalStorageStage = StoredValue<Stage, LocalStorage>;

/// Chance that a shot with the foot in open play goes in, from where it is taken.
/// Davis & Robberechts (2024), arXiv:2401.09940, table 2, CC BY 4.0. Fitted on StatsBomb shots.
pub fn shot_chance(x: f64, y: f64) -> f64 {
    let z = 14.3010 - 0.12903 * x + 0.00071 * y - 0.31351 * goal_distance(x, y) + 0.09096 * goal_angle(x, y);
    1. / (1. + (-z).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closer_and_more_central_shots_are_better() {
        let (near, far, side) = (shot_chance(97., 34.), shot_chance(80., 34.), shot_chance(97., 50.));
        assert!((0.2..0.6).contains(&near) && far < 0.1 && side < near, "{near} {far} {side}");
    }

    #[test]
    fn a_play_has_time_for_every_part() {
        let play = Play { route: vec![(60., 30.), (90., 34.)], ending: Ending::Goal, at: (32., 1.), attack: String::new(), keeper: String::new(), aim: true };
        assert!(play.arrival() > PASS + AIM && play.length() > play.arrival());
    }
}
