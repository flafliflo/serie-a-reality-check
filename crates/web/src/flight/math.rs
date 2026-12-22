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
    pub ring: Vec<f64>,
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

pub struct Field {
    pub center: [f64; 2],
    pub axis: [f64; 2],
    pub length: f64,
    pub width: f64,
    pub roof: f64,
    use_ring: bool,
}
impl Field {
    pub fn new(g: &Ground) -> Self {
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
            roof: g.stands.iter().map(|s| s.height).fold(18., f64::max),
            use_ring: true,
        };
        field.use_ring = (0..128).all(|i| {
            let a = i as f64 * 2. * PI / 128.;
            let radius = field.ring_radius(g, a);
            radius.is_finite() && radius > field.inner(a) + 8.
        });
        field
    }
    pub fn point(&self, x: f64, y: f64, z: f64) -> Point {
        [self.center[0] + self.axis[0] * x - self.axis[1] * y, self.center[1] + self.axis[1] * x + self.axis[0] * y, z]
    }
    /// Maps list the ground itself among the houses. Drop whatever stands inside the bowl we build.
    pub fn clear(&self, g: &mut Ground) {
        let mut houses = std::mem::take(&mut g.buildings);
        houses.retain(|b| {
            let p = &b.loops[0];
            let n = (p.len() / 2) as f64;
            let middle = [p.iter().step_by(2).sum::<f64>() / n, p.iter().skip(1).step_by(2).sum::<f64>() / n];
            !p.chunks_exact(2).chain([&middle[..]]).any(|q| {
                let (x, y) = (q[0] / 10. - self.center[0], q[1] / 10. - self.center[1]);
                let a = (y * self.axis[0] - x * self.axis[1]).atan2(x * self.axis[0] + y * self.axis[1]);
                x.hypot(y) < self.outer(g, a) * 0.97
            })
        });
        g.buildings = houses;
    }
    // Intersect a ray from midfield with each edge of the surveyed convex ring.
    fn ring_radius(&self, g: &Ground, a: f64) -> f64 {
        let p = self.point(a.cos(), a.sin(), 0.);
        let d = [p[0] - self.center[0], p[1] - self.center[1]];
        let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
        let n = g.ring.len() / 2;
        let mut radius = f64::INFINITY;
        for i in 0..n {
            let j = (i + 1) % n;
            let o = [g.ring[2 * i] / 10. - self.center[0], g.ring[2 * i + 1] / 10. - self.center[1]];
            let e = [(g.ring[2 * j] - g.ring[2 * i]) / 10., (g.ring[2 * j + 1] - g.ring[2 * i + 1]) / 10.];
            let k = cross(d, e);
            let (t, s) = (cross(o, e) / k, cross(o, d) / k);
            if t > 0. && (0.0..=1.).contains(&s) {
                radius = radius.min(t)
            }
        }
        radius
    }
    pub fn inner(&self, a: f64) -> f64 {
        ((self.length + 6.) / a.cos().abs()).min((self.width + 5.) / a.sin().abs())
    }
    pub fn outer(&self, g: &Ground, a: f64) -> f64 {
        if self.use_ring { self.ring_radius(g, a) } else { ((self.length + 45.) / a.cos().abs()).min((self.width + 45.) / a.sin().abs()) }
    }
}

pub struct Camera {
    pub eye: Point,
    pub forward: Point,
    pub right: Point,
    pub up: Point,
}
pub fn camera(f: &Field, t: f64) -> Camera {
    let t = t.clamp(0., 1.);
    // Approach the roof in logarithmic altitude, cross the rim, then descend inside it.
    let descent = smooth(t / 0.79);
    let clearance = f.roof + 22.;
    let z =
        (16_000_000f64.ln() * (1. - descent) + clearance.ln() * descent + (3f64.ln() - clearance.ln()) * smooth((t - 0.79) / 0.21)).exp();
    // North up in orbit; unwind to the actual pitch bearing on the way down.
    let north = (PI / 2. - f.axis[1].atan2(f.axis[0]) + PI).rem_euclid(2. * PI) - PI;
    let a = (north - 1.8) * smooth(1. - t / 0.5) + 1.8 * (1. - smooth((t - 0.44) / 0.44));
    let orbit = 1. - smooth((t - 0.58) / 0.21);
    let r = 0.25 * z * (1. - smooth(t / 0.45)) + orbit * (700. * (z / 2500.).tanh() + 150.) + 15.;
    let eye = f.point(-a.cos() * r, -a.sin() * r, z);
    let tilt = 0.19 * (1. - smooth(t / 0.44)) + 1.54 * smooth((t - 0.47) / 0.53);
    let (dx, dy) = (f.axis[0] * a.cos() - f.axis[1] * a.sin(), f.axis[1] * a.cos() + f.axis[0] * a.sin());
    Camera {
        eye,
        forward: [dx * tilt.sin(), dy * tilt.sin(), -tilt.cos()],
        right: [dy, -dx, 0.],
        up: [dx * tilt.cos(), dy * tilt.cos(), tilt.sin()],
    }
}
pub fn matrix(c: &Camera, aspect: f64) -> [f32; 16] {
    let near = (c.eye[2] * 0.0005).clamp(0.1, 3000.);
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
            let f = Field::new(&g);
            let mut last = camera(&f, 0.);
            assert!(last.eye[2] > 1e7);
            for i in 1..=10000 {
                let c = camera(&f, i as f64 / 10000.);
                let d = [c.eye[0] - f.center[0], c.eye[1] - f.center[1]];
                let x = d[0] * f.axis[0] + d[1] * f.axis[1];
                let y = d[1] * f.axis[0] - d[0] * f.axis[1];
                if c.eye[2] < f.roof || i == 10000 {
                    assert!(x.abs() < f.length && y.abs() < f.width, "{file:?}");
                }
                if c.eye[2] < f.roof {
                    let mut sign = 0.;
                    for j in (0..g.ring.len()).step_by(2) {
                        let k = (j + 2) % g.ring.len();
                        let cross = (g.ring[k] - g.ring[j]) * (10. * c.eye[1] - g.ring[j + 1])
                            - (g.ring[k + 1] - g.ring[j + 1]) * (10. * c.eye[0] - g.ring[j]);
                        assert!(sign * cross >= 0., "below the roof outside {file:?}");
                        if cross != 0. {
                            sign = cross.signum();
                        }
                    }
                }
                assert!(c.forward.iter().zip(last.forward).all(|(a, b)| (a - b).abs() < 0.01));
                assert!((c.eye[2] / last.eye[2]).ln().abs() < 0.01);
                assert!(c.eye.iter().zip(last.eye).all(|(a, b)| (a - b).abs() < 0.01 * last.eye[2] + 1.));
                last = c;
            }
            assert!((1.0..=6.).contains(&last.eye[2]));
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
