//! East, north, up in metres, with the pitch kept close to floating-point zero.
use serde::Deserialize;
use std::f64::consts::PI;

pub const EARTH: f64 = 6_371_000.;
const MERC: f64 = 6_378_137.;
pub type Point = [f64; 3];

#[derive(Deserialize)]
pub struct Ground {
    pub lat: f64,
    pub lon: f64,
    pub pitch: [f64; 8],
    pub stands: Vec<Body>,
    pub buildings: Vec<Body>,
    pub roads: Vec<Vec<f64>>,
}

pub struct Body {
    pub height: f64,
    pub loops: Vec<Vec<f64>>,
}
impl<'de> Deserialize<'de> for Body {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Part {
            Height(f64),
            Loop(Vec<f64>),
        }
        let mut parts = Vec::<Part>::deserialize(d)?.into_iter();
        let Some(Part::Height(h)) = parts.next() else { return Err(serde::de::Error::custom("missing height")) };
        let loops = parts
            .map(|p| match p {
                Part::Loop(v) if v.len() >= 6 && v.len() % 2 == 0 => Ok(v),
                _ => Err(serde::de::Error::custom("invalid footprint")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { height: h / 10., loops })
    }
}

pub fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
pub fn enu(g: &Ground, lat: f64, lon: f64) -> Point {
    let (s, c) = lat.to_radians().sin_cos();
    let (s0, c0) = g.lat.to_radians().sin_cos();
    let (sd, cd) = (lon - g.lon).to_radians().sin_cos();
    [EARTH * c * sd, EARTH * (c0 * s - s0 * c * cd), EARTH * ((s * s0 + c * c0 * cd) - 1.)]
}
fn merc(lat: f64) -> f64 {
    lat.to_radians().tan().asinh()
}
pub fn surface(g: &Ground, layer: usize, u: f64, v: f64) -> Point {
    let (lat, lon) = match layer {
        0 => (90. - 180. * v, 360. * u - 180.),
        1 => (((1. - v) * merc(54.) + v * merc(33.)).sinh().atan().to_degrees(), -8. + 38. * u),
        _ => {
            let half = [45_000., 11_000., 2_600.][layer - 2] / (MERC * g.lat.to_radians().cos());
            ((merc(g.lat) + (1. - 2. * v) * half).sinh().atan().to_degrees(), g.lon + ((2. * u - 1.) * half).to_degrees())
        }
    };
    enu(g, lat, lon)
}

/// Directions in which the stands are measured.
const RAYS: usize = 240;
pub struct Field {
    pub center: [f64; 2],
    pub axis: [f64; 2],
    pub length: f64,
    pub width: f64,
    /// Highest point the camera has to clear.
    pub top: f64,
    /// Where the stand begins and ends in each direction. No stand: end is zero.
    rays: Vec<[f64; 2]>,
    /// San Siro is a box around the pitch.
    boxed: bool,
}
impl Field {
    pub fn new(g: &Ground, id: &str) -> Self {
        let p = &g.pitch;
        let edge = |i: usize| [(p[i] - p[0]) / 10., (p[i + 1] - p[1]) / 10.];
        let (a, b) = (edge(2), edge(6));
        let (la, lb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
        let (a, l, w) = if la > lb { (a, la, lb) } else { (b, lb, la) };
        let mut field = Self {
            center: [(p[0] + p[4]) / 20., (p[1] + p[5]) / 20.],
            axis: [a[0] / l, a[1] / l],
            length: l / 2.,
            width: w / 2.,
            top: match id {
                "MIL" => 69.,
                "NAP" | "ROM" | "JUV" => 39.,
                _ => 32.,
            },
            rays: Vec::new(),
            boxed: id == "MIL",
        };
        let stands: Vec<Vec<Vec<[f64; 2]>>> =
            g.stands.iter().map(|b| b.loops.iter().map(|r| r.chunks_exact(2).map(|p| field.local([p[0] / 10., p[1] / 10.])).collect()).collect()).collect();
        let solid = |x: f64, y: f64| {
            stands.iter().any(|loops| {
                loops.iter().flat_map(|r| r.iter().zip(r.iter().cycle().skip(1))).filter(|(a, b)| (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]).count() % 2 == 1
            })
        };
        let raw: Vec<_> = (0..RAYS)
            .map(|i| {
                let a = 2. * PI * i as f64 / RAYS as f64;
                let rim = field.rim(a);
                let Some(start) = (0..45).map(|k| rim + f64::from(k)).find(|r| solid(r * a.cos(), r * a.sin())) else { return [rim, 0.] };
                let (mut end, mut r) = (start, start);
                while r < end + 5. && r < start + 62. {
                    r += 1.;
                    if solid(r * a.cos(), r * a.sin()) {
                        end = r;
                    }
                }
                if end - start < 5. { [rim, 0.] } else { [start, end] }
            })
            .collect();
        // Stairs and players' tunnels leave notches in the survey. The middle of seven neighbours has none.
        field.rays = (0..RAYS)
            .map(|i| {
                let near: Vec<_> = (0..7).map(|k| raw[(i + RAYS + k - 3) % RAYS]).collect();
                let open = near.iter().filter(|r| r[1] == 0.).count();
                if open > 3 {
                    return [field.rim(2. * PI * i as f64 / RAYS as f64), 0.];
                }
                let middle = |k: usize| {
                    let mut all: Vec<f64> = near.iter().filter(|r| r[1] > 0.).map(|r| r[k]).collect();
                    all.sort_by(f64::total_cmp);
                    all[all.len() / 2]
                };
                [middle(0).max(field.rim(2. * PI * i as f64 / RAYS as f64)), middle(1)]
            })
            .collect();
        field
    }
    pub fn point(&self, x: f64, y: f64, z: f64) -> Point {
        [self.center[0] + self.axis[0] * x - self.axis[1] * y, self.center[1] + self.axis[1] * x + self.axis[0] * y, z]
    }
    /// The way back: metres along and across the pitch.
    pub fn local(&self, p: [f64; 2]) -> [f64; 2] {
        let (x, y) = (p[0] - self.center[0], p[1] - self.center[1]);
        [x * self.axis[0] + y * self.axis[1], y * self.axis[0] - x * self.axis[1]]
    }
    /// The long side of the main stand: in Italy it has the evening sun behind it, except in Como.
    pub fn main_side(&self, south: bool) -> f64 {
        if south { -self.axis[0].signum() } else { self.axis[1].signum() }
    }
    /// Maps list the ground itself among the houses. Drop whatever stands inside the one we build.
    pub fn clear(&self, g: &mut Ground) {
        let mut houses = std::mem::take(&mut g.buildings);
        houses.retain(|b| {
            let p = &b.loops[0];
            let n = (p.len() / 2) as f64;
            let middle = [p.iter().step_by(2).sum::<f64>() / n, p.iter().skip(1).step_by(2).sum::<f64>() / n];
            !p.chunks_exact(2).chain([&middle[..]]).any(|q| {
                let [x, y] = self.local([q[0] / 10., q[1] / 10.]);
                if self.boxed { x.abs() < 134. && y.abs() < 116. } else { x.hypot(y) < self.edge(y.atan2(x)) * 0.98 }
            })
        });
        g.buildings = houses;
    }
    /// The rectangle just outside the pitch, where the first row can be at the earliest.
    fn rim(&self, a: f64) -> f64 {
        ((self.length + 6.) / a.cos().abs()).min((self.width + 5.) / a.sin().abs())
    }
    fn ray(&self, a: f64, k: usize) -> f64 {
        let x = a.rem_euclid(2. * PI) / (2. * PI) * RAYS as f64;
        let i = x as usize % RAYS;
        let (p, q) = (self.rays[i], self.rays[(i + 1) % RAYS]);
        let t = x.fract();
        if t > 1e-6 && (p[1] == 0.) != (q[1] == 0.) {
            return if k == 1 { 0. } else { self.rim(a) };
        }
        p[k] + (q[k] - p[k]) * t
    }
    pub fn inner(&self, a: f64) -> f64 {
        if self.boxed { self.rim(a) } else { self.ray(a, 0).max(self.rim(a)) }
    }
    pub fn outer(&self, a: f64) -> f64 {
        if self.boxed { (104.5 / a.cos().abs()).min(82. / a.sin().abs()) } else { self.ray(a, 1) }
    }
    /// The outside of the ground, also where a corner is open.
    pub fn edge(&self, a: f64) -> f64 {
        self.outer(a).max(self.rim(a) + 10.)
    }
}

pub struct Camera {
    pub eye: Point,
    pub forward: Point,
    pub right: Point,
    pub up: Point,
}
/// Smooth curve through the given points that never overshoots them.
fn curve(xs: &[f64], ys: &[f64], x: f64) -> f64 {
    let n = xs.len();
    let slope = |i: usize| (ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]);
    let tangent = |i: usize| {
        if i == 0 || i == n - 1 {
            return 0.;
        }
        let (a, b) = (slope(i - 1), slope(i));
        if a * b <= 0. { 0. } else { 2. * a * b / (a + b) }
    };
    let i = (0..n - 2).find(|&i| x < xs[i + 1]).unwrap_or(n - 2);
    let h = xs[i + 1] - xs[i];
    let t = ((x - xs[i]) / h).clamp(0., 1.);
    let (t2, t3) = (t * t, t * t * t);
    ys[i] * (2. * t3 - 3. * t2 + 1.) + h * tangent(i) * (t3 - 2. * t2 + t) + ys[i + 1] * (3. * t2 - 2. * t3) + h * tangent(i + 1) * (t3 - t2)
}
/// Falls from space onto the town, circles the ground once in full view, then dives over the roof to the touchline.
pub fn camera(f: &Field, t: f64) -> Camera {
    let t = t.clamp(0., 1.);
    let south = (-f.axis[0]).atan2(-f.axis[1]);
    // Land on the touchline that is further round, so that the flight always turns.
    let mut end = -PI / 2.;
    let mut turn = (end - south + PI).rem_euclid(2. * PI) - PI;
    if turn.abs() < PI / 2. {
        end = PI / 2.;
        turn = (end - south + PI).rem_euclid(2. * PI) - PI;
    }
    let (inner, outer) = (f.inner(end), f.edge(end));
    let times = [0., 0.30, 0.44, 0.56, 0.74, 0.84, 0.905, 1.];
    let height = [1.5e7, 60_000., 1500., f.top + 130., f.top + 58., f.top + 20., f.top + 7., 13.];
    let away = [900_000., 15_000., 1150., 400., outer + 105., outer + 12., inner + (outer - inner) * 0.12, f.width + 1.5];
    let round = [0., 0.02, 0.2, 0.45, 0.86, 0.97, 1., 1.];
    let across = [0., 0., 0., 0., 0.05, 0.15, 0.3, 0.75];
    let z = curve(&times, &height.map(f64::ln), t).exp();
    let r = curve(&times, &away.map(f64::ln), t).exp();
    let a = south + turn * curve(&times, &round, t);
    let eye = f.point(r * a.cos(), r * a.sin(), z);
    let side = -end.sin() * f.width * curve(&times, &across, t);
    let aim = f.point(0., side, f.top * 0.3 * smooth((t - 0.4) / 0.2) * (1. - smooth((t - 0.76) / 0.24)) + 3. * smooth((t - 0.8) / 0.2));
    let d = [aim[0] - eye[0], aim[1] - eye[1], aim[2] - eye[2]];
    let n = d[0].hypot(d[1]).hypot(d[2]);
    let forward = d.map(|x| x / n);
    let flat = d[0].hypot(d[1]);
    let right = [d[1] / flat, -d[0] / flat, 0.];
    let up = [right[1] * forward[2], -right[0] * forward[2], right[0] * forward[1] - right[1] * forward[0]];
    Camera { eye, forward, right, up }
}
pub fn matrix(c: &Camera, aspect: f64) -> [f32; 16] {
    let near = (c.eye[2] * 0.004).clamp(0.4, 60_000.);
    let far = (c.eye[2] * 5. + 30_000.).min(60_000_000.);
    let scale = 1. / (PI * 0.18).tan();
    let row =
        |v: Point, s: f64, offset: f64| [v[0] * s, v[1] * s, v[2] * s, offset - s * (v[0] * c.eye[0] + v[1] * c.eye[1] + v[2] * c.eye[2])];
    let rows = [
        row(c.right, scale / aspect, 0.),
        row(c.up, scale, 0.),
        row(c.forward, (far + near) / (far - near), -2. * far * near / (far - near)),
        row(c.forward, 1., 0.),
    ];
    std::array::from_fn(|i| rows[i % 4][i / 4] as f32)
}
pub fn triangles(loops: &[Vec<f64>]) -> Vec<usize> {
    let mut coords = Vec::new();
    let mut holes = Vec::new();
    for ring in loops {
        if !coords.is_empty() {
            holes.push(coords.len() / 2)
        }
        coords.extend_from_slice(ring);
    }
    earcutr::earcut(&coords, &holes, 2).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_ground() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/stadiums");
        let mut count = 0;
        for file in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
            count += 1;
            let g: Ground = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            assert!(enu(&g, g.lat, g.lon).iter().all(|v| v.abs() < 1e-7));
            let [_, y, z] = enu(&g, g.lat + (1000. / EARTH).to_degrees(), g.lon);
            assert!((y - 1000.).abs() < 0.01 && (z + 0.08).abs() < 0.005);
            assert!(surface(&g, 4, 0.5, 0.5).iter().all(|v| v.abs() < 1e-7));
            let id = file.file_stem().unwrap().to_str().unwrap();
            let f = Field::new(&g, id);
            let covered = (0..360).filter(|i| f.outer(f64::from(*i).to_radians()) > 0.).count();
            assert!(covered > 230, "{id}: only {covered} degrees of stands");
            let mut last = camera(&f, 0.);
            assert!(last.eye[2] > 1e7);
            for i in 1..=10000 {
                let t = f64::from(i) / 10000.;
                let c = camera(&f, t);
                let [x, y] = f.local([c.eye[0], c.eye[1]]);
                let (r, a) = (x.hypot(y), y.atan2(x));
                assert!(r < f.inner(a) + 0.4 * (f.edge(a) - f.inner(a)) || r > f.edge(a) + 8. || c.eye[2] > f.top + 5., "{id} touches the stand at {t}");
                assert!(c.eye[2] > 10.);
                let unit = |v: Point| (v.iter().map(|x| x * x).sum::<f64>() - 1.).abs() < 1e-9;
                assert!(unit(c.forward) && unit(c.right) && unit(c.up) && c.up[2] > 0.);
                assert!(c.forward.iter().zip(last.forward).all(|(a, b)| (a - b).abs() < 0.01), "{id} jerks at {t}");
                assert!((c.eye[2] / last.eye[2]).ln().abs() < 0.01);
                last = c;
            }
            let [x, y] = f.local([last.eye[0], last.eye[1]]);
            assert!(x.abs() < 1. && y.abs() < f.width + 3.);
        }
        assert_eq!(count, 18);
    }
    #[test]
    fn courtyard() {
        let rings = vec![vec![0., 0., 4., 0., 4., 4., 0., 4.], vec![1., 1., 1., 3., 3., 3., 3., 1.]];
        let p: Vec<_> = rings.iter().flatten().copied().collect();
        let area: f64 = triangles(&rings)
            .chunks_exact(3)
            .map(|i| {
                let (a, b, c) = (2 * i[0], 2 * i[1], 2 * i[2]);
                ((p[b] - p[a]) * (p[c + 1] - p[a + 1]) - (p[c] - p[a]) * (p[b + 1] - p[a + 1])).abs() / 2.
            })
            .sum();
        assert_eq!(area, 12.);
    }
}
