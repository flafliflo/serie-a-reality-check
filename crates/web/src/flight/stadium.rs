//! The ground itself: surveyed footprint, and by hand what makes each one recognisable.
use super::{
    math::*,
    mesh::{UV, quad, vertex},
};
use std::f64::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, PartialEq)]
enum Roof {
    /// Over every stand.
    All,
    /// Over the main stand only.
    Main,
    /// Over both long stands.
    Long,
}
struct Style {
    height: f64,
    tiers: usize,
    roof: Roof,
    white: bool,
}
fn style(id: &str) -> Style {
    let (height, tiers, roof, white) = match id {
        "MIL" => (45., 3, Roof::All, false),
        "ROM" => (28., 1, Roof::All, true),
        "NAP" => (30., 2, Roof::All, false),
        "JUV" => (27., 2, Roof::All, true),
        "TOR" => (21., 2, Roof::All, true),
        "ATA" => (17., 2, Roof::All, false),
        "GEN" => (25., 2, Roof::All, false),
        "UDI" => (20., 1, Roof::All, false),
        "SAS" => (16., 1, Roof::Long, false),
        "MON" => (14., 1, Roof::Long, false),
        "BOL" => (19., 1, Roof::Main, false),
        "FIO" => (19., 1, Roof::Main, true),
        "LEC" => (21., 1, Roof::Main, false),
        "FRO" => (13., 1, Roof::Main, false),
        "CAG" => (13., 1, Roof::Main, false),
        "PAR" => (13., 1, Roof::Main, false),
        "COM" => (11., 1, Roof::Main, false),
        _ => (9., 1, Roof::Main, false),
    };
    Style { height, tiers, roof, white }
}

/// One direction from midfield: where the stand starts and ends, and what covers it.
#[derive(Clone, Copy)]
struct Slice {
    a: f64,
    inner: f64,
    outer: f64,
    height: f64,
    roof: bool,
    /// Metres along the stand, for seats of equal size.
    along: f64,
    end: bool,
}
impl Slice {
    fn at(&self, f: &Field, t: f64, z: f64) -> Point {
        let r = self.inner + (self.outer - self.inner) * t;
        f.point(r * self.a.cos(), r * self.a.sin(), z)
    }
    fn eaves(&self) -> f64 {
        self.height + 4.
    }
}

/// Outline of the seating from front to back as (share of depth, height), one pair per tier.
fn tiers(count: usize, height: f64) -> Vec<[[f64; 2]; 2]> {
    match count {
        3 => vec![[[0., 1.6], [0.36, 10.5]], [[0.27, 14.], [0.66, 27.]], [[0.58, 31.], [1., height]]],
        2 => vec![[[0., 1.5], [0.50, height * 0.37]], [[0.43, height * 0.37 + 3.2], [1., height]]],
        _ => vec![[[0., 1.5], [1., height]]],
    }
}

pub fn build(g: &Ground, f: &Field, id: &str) -> Vec<f32> {
    let style = style(id);
    let mut v = Vec::new();
    let (l, w) = (f.length, f.width);
    let pitch = [[-l, -w], [l, -w], [l, w], [-l, w]];
    let main = f.main_side(id == "COM");

    // Corners of pitch and ring are hit exactly, everything else in even steps.
    let corner = (w + 5.).atan2(l + 6.);
    let mut angles: Vec<f64> = (0..240).map(|i| TAU * f64::from(i) / 240.).collect();
    angles.extend([corner, TAU / 2. - corner, TAU / 2. + corner, TAU - corner]);
    angles.sort_by(f64::total_cmp);
    angles.push(TAU);
    let mut along = 0.;
    let mut last: Option<Point> = None;
    let slices: Vec<_> = angles
        .iter()
        .map(|&a| {
            let (inner, outer) = (f.inner(a), f.outer(a));
            let end = a.sin().abs() * (l + 6.) < a.cos().abs() * (w + 5.);
            let is_main = !end && a.sin().signum() == main;
            let roof = match style.roof {
                Roof::All => true,
                Roof::Long => !end,
                Roof::Main => is_main,
            };
            let height = style.height.min(1.5 + (outer - inner).max(0.) * 0.95) * if style.roof == Roof::Main && is_main { 1.25 } else { 1. };
            let r = (inner + outer) / 2.;
            let p = [r * a.cos(), r * a.sin(), 0.];
            along += last.map_or(0., |q: Point| (p[0] - q[0]).hypot(p[1] - q[1]).min(12.));
            last = Some(p);
            Slice { a, inner, outer, height, roof, along, end }
        })
        .collect();

    // Grass and track up to the first row, then the pitch on top.
    for s in slices.windows(2) {
        let edge = |s: &Slice, r: f64| f.point(r * s.a.cos(), r * s.a.sin(), 0.25);
        let near = |s: &Slice| (l / s.a.cos().abs()).min(w / s.a.sin().abs());
        let far = |s: &Slice| s.inner.max(near(s) + 6.);
        quad(&mut v, [edge(&s[0], near(&s[0])), edge(&s[1], near(&s[1])), edge(&s[1], far(&s[1])), edge(&s[0], far(&s[0]))], [[0., 0.], [1., 0.], [1., far(&s[1]) - near(&s[1])], [0., far(&s[0]) - near(&s[0])]], 20.);
    }
    quad(&mut v, pitch.map(|[x, y]| f.point(x, y, 0.3)), pitch, 8.);
    let (bx, by) = (l + 4., w + 3.6);
    for (a, b) in [([-bx, by], [bx, by]), ([-bx, -by], [bx, -by]), ([bx, -by], [bx, by]), ([-bx, -by], [-bx, by])] {
        let n = (a[0] - b[0]).hypot(a[1] - b[1]);
        quad(&mut v, [f.point(a[0], a[1], 0.3), f.point(b[0], b[1], 0.3), f.point(b[0], b[1], 1.25), f.point(a[0], a[1], 1.25)], [[0., 0.], [n, 0.], [n, 1.], [0., 1.]], 18.);
    }

    let outline = |s: &Slice| tiers(if s.outer - s.inner < 24. { 1 } else { style.tiers }, s.height);
    for s in slices.windows(2) {
        let (a, b) = (&s[0], &s[1]);
        if a.outer == 0. || b.outer == 0. {
            // An open corner: close the stand that ends here with a side wall.
            let c = if a.outer > 0. { a } else { b };
            if c.outer > 0. {
                for t in outline(c) {
                    quad(&mut v, [c.at(f, t[0][0], 0.), c.at(f, t[1][0], 0.), c.at(f, t[1][0], t[1][1]), c.at(f, t[0][0], t[0][1])], [[0., 0.], [20., 0.], [20., 9.], [0., 1.]], 16.);
                }
            }
            continue;
        }
        let u = [a.along, b.along];
        let away = !a.end && a.a > TAU * 0.86 && a.a < TAU * 0.92;
        let kind = if away { 9.6 } else if id == "UDI" { 9.8 } else if a.end { 9.3 } else { 9.0 };
        let (ta, tb) = (outline(a), outline(b));
        for (n, (p, q)) in ta.iter().zip(&tb).enumerate() {
            let depth = (a.outer - a.inner) * (p[1][0] - p[0][0]);
            let v0 = n as f64 * 60.;
            let rows = v0 + depth.hypot(p[1][1] - p[0][1]);
            // Several strips keep the seats straight where the stand widens.
            for k in 0..4 {
                let (e, g) = (f64::from(k) / 4., f64::from(k + 1) / 4.);
                let mix = |t: &[[f64; 2]; 2], e: f64| (t[0][0] + (t[1][0] - t[0][0]) * e, t[0][1] + (t[1][1] - t[0][1]) * e);
                let ((r0, z0), (r1, z1), (r2, z2), (r3, z3)) = (mix(p, e), mix(q, e), mix(q, g), mix(p, g));
                let row = |e: f64| v0 + (rows - v0) * e;
                quad(&mut v, [a.at(f, r0, z0), b.at(f, r1, z1), b.at(f, r2, z2), a.at(f, r3, z3)], [[u[0], row(e)], [u[1], row(e)], [u[1], row(g)], [u[0], row(g)]], kind);
            }
            // Front edge of the tier, and the dark concourse below it.
            let drop = if n == 0 { p[0][1] - 0.2 } else { 1.5 };
            let front = |s: &Slice, t: &[[f64; 2]; 2], d: f64| s.at(f, t[0][0], t[0][1] + 0.35 - d);
            quad(&mut v, [front(a, p, drop), front(b, q, drop), front(b, q, 0.), front(a, p, 0.)], [[u[0], 0.], [u[1], 0.], [u[1], 1.], [u[0], 1.]], if n == 0 { 16. } else { 18.5 });
            if let (Some(up), Some(uq)) = (ta.get(n + 1), tb.get(n + 1)) {
                quad(&mut v, [a.at(f, p[1][0], p[1][1]), b.at(f, q[1][0], q[1][1]), b.at(f, q[1][0], uq[0][1] + 3.), a.at(f, p[1][0], up[0][1] + 3.)], [[u[0], 0.], [u[1], 0.], [u[1], 1.], [u[0], 1.]], 17.5);
            }
        }
        // Outside wall.
        let top = |s: &Slice| if s.roof { s.eaves() } else { s.height + 1. };
        quad(&mut v, [a.at(f, 1., 0.), b.at(f, 1., 0.), b.at(f, 1., top(b)), a.at(f, 1., top(a))], [[u[0], 0.], [u[1], 0.], [u[1], top(b)], [u[0], top(a)]], if id == "MIL" { 16.5 } else if id == "GEN" { 19.2 } else if id == "UDI" || id == "JUV" { 16.8 } else { 16. });
        if a.roof && b.roof && id != "MIL" {
            let lip = if style.white { 0.12 } else { 0.2 };
            let (h, k) = (a.eaves(), b.eaves());
            let rise = if style.white { 3. } else { 1.5 };
            let skin = if style.white { 10.5 } else { 10. };
            let uv = [[u[0], 0.], [u[1], 0.], [u[1], 1.], [u[0], 1.]];
            quad(&mut v, [a.at(f, lip, h + rise), b.at(f, lip, k + rise), b.at(f, 1.05, k + 0.8), a.at(f, 1.05, h + 0.8)], uv, skin);
            quad(&mut v, [a.at(f, lip, h + rise - 1.2), b.at(f, lip, k + rise - 1.2), b.at(f, 1.05, k), a.at(f, 1.05, h)], uv, 17.);
            quad(&mut v, [a.at(f, lip, h + rise - 1.2), b.at(f, lip, k + rise - 1.2), b.at(f, lip, k + rise), a.at(f, lip, h + rise)], uv, 12.5);
            quad(&mut v, [a.at(f, 1.05, h), b.at(f, 1.05, k), b.at(f, 1.05, k + 0.8), a.at(f, 1.05, h + 0.8)], uv, skin);
        }
    }
    landmarks(&mut v, g, f, id, main);
    goals(&mut v, f);
    lights(&mut v, f, id, &style);
    v
}

/// A straight-sided solid over a polygon in pitch coordinates.
fn prism(v: &mut Vec<f32>, f: &Field, ring: &[[f64; 2]], z: [f64; 2], wall: f64, top: f64) {
    let mut run = 0.;
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let n = (a[0] - b[0]).hypot(a[1] - b[1]);
        quad(v, [f.point(a[0], a[1], z[0]), f.point(b[0], b[1], z[0]), f.point(b[0], b[1], z[1]), f.point(a[0], a[1], z[1])], [[run, 0.], [run + n, 0.], [run + n, z[1] - z[0]], [run, z[1] - z[0]]], wall);
        run += n;
    }
    for i in triangles(&[ring.iter().flatten().copied().collect()]) {
        vertex(v, f.point(ring[i][0], ring[i][1], z[1]), ring[i], top);
    }
}
fn circle(x: f64, y: f64, r: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n).map(|i| TAU * i as f64 / n as f64).map(|a| [x + r * a.cos(), y + r * a.sin()]).collect()
}
/// A bar between two points, square in section.
fn bar(v: &mut Vec<f32>, f: &Field, a: Point, b: Point, w: f64, kind: f64) {
    let n = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
    let uv = [[0., 0.], [n, 0.], [n, 2. * w], [0., 2. * w]];
    for d in [[0., 0., w], [w, 0., 0.], [0., w, 0.]] {
        let p = |q: Point, s: f64| f.point(q[0] + s * d[0], q[1] + s * d[1], q[2] + s * d[2]);
        quad(v, [p(a, -1.), p(b, -1.), p(b, 1.), p(a, 1.)], uv, kind);
    }
}

fn landmarks(v: &mut Vec<f32>, g: &Ground, f: &Field, id: &str, main: f64) {
    let (l, w) = (f.length, f.width);
    match id {
        "MIL" => {
            // Eleven round towers with their ramps, as surveyed. The four on the corners carry the roof.
            for (x, y) in [(2., -101.), (-53., -100.), (57., -101.), (-117., 29.), (-118., -29.), (120., 29.), (120., -30.)] {
                prism(v, f, &circle(x, y, 10.3, 28), [0., 47.], 13., 10.2);
            }
            for (x, y) in [(-103., -74.), (-102., 77.), (104., -74.), (105., 76.)] {
                prism(v, f, &circle(x, y, 10.3, 28), [0., 68.], 13., 10.2);
            }
            for body in g.stands.iter().filter(|b| b.height > 50.) {
                let beam = body.height > 60.;
                let (low, high, wall, top) = if beam { (56.5, 65., 14., 14.5) } else { (52., 54.5, 10.2, 10.) };
                let mut points = Vec::new();
                for ring in &body.loops {
                    let line: Vec<_> = ring.chunks_exact(2).map(|p| [p[0] / 10., p[1] / 10.]).collect();
                    for (a, b) in line.iter().zip(line.iter().cycle().skip(1)) {
                        let n = (a[0] - b[0]).hypot(a[1] - b[1]);
                        quad(v, [[a[0], a[1], low], [b[0], b[1], low], [b[0], b[1], high], [a[0], a[1], high]], [[0., 0.], [n, 0.], [n, high - low], [0., high - low]], wall);
                    }
                    points.extend(line);
                }
                for i in triangles(&body.loops) {
                    let p = points[i];
                    let q = f.local(p);
                    vertex(v, [p[0], p[1], high], q, top);
                }
                for i in triangles(&body.loops) {
                    let p = points[i];
                    vertex(v, [p[0], p[1], low], f.local(p), if beam { 14.5 } else { 17.2 });
                }
            }
        }
        "GEN" => {
            // The four rust-red corner towers.
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let (x, y) = (x * (l + 16.), y * (w + 16.));
                    prism(v, f, &[[x - 8., y - 8.], [x + 8., y - 8.], [x + 8., y + 8.], [x - 8., y + 8.]], [0., 39.], 19.2, 10.);
                }
            }
        }
        "JUV" => {
            // Two leaning frames whose cables hold the roof.
            for x in [-1., 1.] {
                let top = [x * (f.outer(if x > 0. { 0. } else { TAU / 2. }) + 26.), 0., 76.];
                for y in [-1., 1.] {
                    bar(v, f, [x * f.outer(if x > 0. { 0. } else { TAU / 2. }), y * 26., 0.], top, 1.1, 12.);
                    for k in [0.25, 0.6, 1.] {
                        bar(v, f, top, [x * (l + 14.), y * w * k, 33.], 0.16, 12.);
                    }
                }
            }
        }
        "UDI" => {
            // The arch above the main stand.
            let y = main * (f.outer(FRAC_PI_2 * main) - 14.);
            let arc = |i: usize| {
                let t = i as f64 / 28. * 2. - 1.;
                [t * (l + 40.), y, 40. * (1. - t * t)]
            };
            for i in 0..28 {
                bar(v, f, arc(i), arc(i + 1), 1.3, 12.);
                if i % 2 == 0 && (5..24).contains(&i) {
                    let p = arc(i);
                    bar(v, f, p, [p[0], p[1], 25.], 0.18, 12.);
                }
            }
        }
        "BOL" | "FIO" => {
            // The Torre di Maratona, opposite the main stand.
            let y = -main * (f.outer(-FRAC_PI_2 * main) + if id == "BOL" { -2. } else { 3. });
            let (r, h) = if id == "BOL" { (6., 42.) } else { (2.6, 70.) };
            prism(v, f, &[[-r, y - r], [r, y - r], [r, y + r], [-r, y + r]], [0., h], if id == "BOL" { 19.5 } else { 16.8 }, 10.);
        }
        _ => {}
    }
}

fn goals(v: &mut Vec<f32>, f: &Field) {
    for x in [-f.length, f.length] {
        let back = x + x.signum() * 2.;
        quad(v, [f.point(back, -3.66, 0.3), f.point(back, 3.66, 0.3), f.point(back, 3.66, 2.64), f.point(back, -3.66, 2.64)], UV, 15.);
        for y in [-3.66, 3.66] {
            bar(v, f, [x, y, 0.3], [x, y, 2.8], 0.07, 12.);
        }
        bar(v, f, [x, -3.7, 2.78], [x, 3.7, 2.78], 0.07, 12.);
    }
}

/// Lamps come last: they shine through whatever is drawn before them.
fn lights(v: &mut Vec<f32>, f: &Field, id: &str, style: &Style) {
    let mut lamps = Vec::new();
    if style.roof == Roof::All {
        for i in 0..24 {
            let a = TAU * (f64::from(i) + 0.5) / 24.;
            let (inner, outer) = (f.inner(a), f.outer(a));
            if outer > 0. {
                let r = if id == "MIL" { inner + 4. } else { inner + (outer - inner) * 0.16 };
                lamps.push([r * a.cos(), r * a.sin(), if id == "MIL" { 53. } else { style.height + 5.5 }]);
            }
        }
    } else {
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let (x, y) = (x * (f.length + 14.), y * (f.width + 20.));
                let z = style.height + 24.;
                bar(v, f, [x, y, 0.], [x, y, z], 0.45, 10.2);
                lamps.push([x, y, z]);
            }
        }
    }
    for p in lamps {
        let p = f.point(p[0], p[1], p[2]);
        quad(v, [p; 4], UV, 11.);
    }
}
