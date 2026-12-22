//! A small 3D camera for drawing a football pitch as SVG. Units are metres, attacking towards x = 105.
pub type P3 = [f64; 3];

pub const LENGTH: f64 = 105.;
pub const WIDTH: f64 = 68.;
pub const POST: f64 = 7.32 / 2.;
pub const BAR: f64 = 2.44;

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: P3) -> P3 {
    let n = dot(a, a).sqrt();
    a.map(|v| v / n)
}
pub fn mix(a: P3, b: P3, t: f64) -> P3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
pub fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    if t < 0.5 { 4. * t * t * t } else { 1. - (2. - 2. * t).powi(3) / 2. }
}

#[derive(Clone, Copy)]
pub struct Camera {
    eye: P3,
    axes: [P3; 3],
    focal: f64,
    centre: (f64, f64),
}

impl Camera {
    /// `fov` is the horizontal field of view in degrees, `w` and `h` the size of the picture.
    pub fn new(eye: P3, target: P3, fov: f64, w: f64, h: f64) -> Camera {
        let ahead = unit(sub(target, eye));
        let right = unit(cross(ahead, [0., 0., 1.]));
        Camera { eye, axes: [right, cross(right, ahead), ahead], focal: w / 2. / (fov.to_radians() / 2.).tan(), centre: (w / 2., h / 2.) }
    }

    fn local(&self, p: P3) -> P3 {
        let d = sub(p, self.eye);
        self.axes.map(|a| dot(a, d))
    }

    fn flat(&self, [x, y, z]: P3) -> (f64, f64) {
        (self.centre.0 + self.focal * x / z, self.centre.1 - self.focal * y / z)
    }

    /// Place on the picture, and how many units one metre measures there.
    pub fn at(&self, p: P3) -> (f64, f64, f64) {
        let mut l = self.local(p);
        l[2] = l[2].max(0.5);
        let (x, y) = self.flat(l);
        (x, y, self.focal / l[2])
    }

    /// SVG path through these points. Parts behind the camera are cut off.
    pub fn path(&self, points: &[P3], close: bool) -> String {
        use std::fmt::Write;
        const NEAR: f64 = 0.5;
        let local: Vec<P3> = points.iter().map(|p| self.local(*p)).collect();
        let mut out = String::new();
        let mut drawing = false;
        let count = local.len() - usize::from(!close);
        for i in 0..count {
            let (mut a, mut b) = (local[i], local[(i + 1) % local.len()]);
            if a[2] < NEAR && b[2] < NEAR {
                drawing = false;
                continue;
            }
            let cut = |from: P3, to: P3| mix(from, to, (NEAR - from[2]) / (to[2] - from[2]));
            if a[2] < NEAR {
                a = cut(a, b);
                drawing = false;
            }
            let leaves = b[2] < NEAR;
            if leaves {
                b = cut(b, a);
            }
            if !drawing {
                let (x, y) = self.flat(a);
                let _ = write!(out, "M{x:.1} {y:.1}");
            }
            let (x, y) = self.flat(b);
            let _ = write!(out, "L{x:.1} {y:.1}");
            drawing = !leaves;
        }
        out
    }
}

fn arc(cx: f64, cy: f64, r: f64, from: f64, to: f64) -> Vec<P3> {
    (0..=40).map(|i| { let a = from + (to - from) * f64::from(i) / 40.; [cx + r * a.cos(), cy + r * a.sin(), 0.] }).collect()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P3> {
    // Several points per side, so that long lines are cut cleanly near the camera.
    let corners = [[x0, y0, 0.], [x1, y0, 0.], [x1, y1, 0.], [x0, y1, 0.]];
    (0..4).flat_map(|i| (0..8).map(move |k| mix(corners[i], corners[(i + 1) % 4], f64::from(k) / 8.))).collect()
}

/// All pitch markings as one path.
pub fn markings(c: &Camera) -> String {
    let mid = WIDTH / 2.;
    let half_angle = (5.5f64 / 9.15).acos();
    let mut d = c.path(&rect(0., 0., LENGTH, WIDTH), true);
    d += &c.path(&(0..=8).map(|i| [LENGTH / 2., WIDTH * f64::from(i) / 8., 0.]).collect::<Vec<_>>(), false);
    d += &c.path(&arc(LENGTH / 2., mid, 9.15, 0., std::f64::consts::TAU), false);
    for end in [0., LENGTH] {
        let s = if end == 0. { 1. } else { -1. };
        for (depth, half) in [(16.5, 20.16), (5.5, 9.16)] {
            d += &c.path(&rect(end, mid - half, end + s * depth, mid + half), true);
        }
        let turn = if s > 0. { 0. } else { std::f64::consts::PI };
        d += &c.path(&arc(end + s * 11., mid, 9.15, turn - half_angle, turn + half_angle), false);
    }
    d
}

/// Goal frame at x = 0 or x = 105, and its net.
pub fn goal(c: &Camera, x: f64) -> (String, String) {
    let mid = WIDTH / 2.;
    let back = if x > 0. { x + 1.9 } else { x - 1.9 };
    let (l, r) = (mid - POST, mid + POST);
    let frame = c.path(&[[x, l, 0.], [x, l, BAR], [x, r, BAR], [x, r, 0.]], false);
    let mut net = String::new();
    for i in 0..=12 {
        let y = l + (r - l) * f64::from(i) / 12.;
        net += &c.path(&[[x, y, BAR], [back, y, BAR * 0.8], [back, y, 0.]], false);
    }
    for i in 0..=4 {
        let z = BAR * 0.8 * f64::from(i) / 4.;
        net += &c.path(&[[x, l, z * 1.25], [back, l, z], [back, r, z], [x, r, z * 1.25]], false);
    }
    (frame, net)
}

/// A ball on its way: straight along the ground, rising to `lift` metres halfway.
pub fn flight(a: P3, b: P3, lift: f64, t: f64) -> P3 {
    let mut p = mix(a, b, t);
    p[2] += 4. * lift * t * (1. - t);
    p
}

/// Angle in radians between the two posts, seen from a spot on the ground.
pub fn goal_angle(x: f64, y: f64) -> f64 {
    let d = (LENGTH - x).max(0.01);
    let (a, b) = (WIDTH / 2. - POST - y, WIDTH / 2. + POST - y);
    (b.atan2(d) - a.atan2(d)).abs()
}
pub fn goal_distance(x: f64, y: f64) -> f64 {
    ((LENGTH - x).powi(2) + (WIDTH / 2. - y).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_keeps_left_and_right_and_perspective() {
        let c = Camera::new([52.5, -40., 30.], [52.5, 34., 0.], 50., 1000., 600.);
        let (cx, cy, near) = c.at([52.5, 34., 0.]);
        assert!((cx - 500.).abs() < 1e-6 && (cy - 300.).abs() < 1e-6);
        assert!(c.at([80., 34., 0.]).0 > 500. && c.at([52.5, 60., 0.]).1 < 300.);
        assert!(c.at([52.5, 60., 0.]).2 < near);
    }

    #[test]
    fn lines_behind_the_camera_are_dropped() {
        let c = Camera::new([50., 34., 2.], [105., 34., 1.], 60., 1000., 600.);
        assert_eq!(c.path(&[[0., 0., 0.], [0., 68., 0.]], false), "");
        assert!(c.path(&[[0., 34., 0.], [100., 34., 0.]], false).starts_with('M'));
        assert!(!markings(&c).contains("NaN"));
    }

    #[test]
    fn angle_and_distance_from_the_penalty_spot() {
        assert!((goal_distance(94., 34.) - 11.).abs() < 1e-9);
        assert!((goal_angle(94., 34.).to_degrees() - 36.8).abs() < 0.1);
        assert!(goal_angle(94., 34.) > goal_angle(94., 50.));
    }
}
