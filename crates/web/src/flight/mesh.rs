use super::math::*;
use std::f64::consts::TAU;

// Interleaved position, two material coordinates and a material number.
fn vertex(v: &mut Vec<f32>, p: Point, uv: [f64; 2], kind: f64) {
    v.extend([p[0], p[1], p[2], uv[0], uv[1], kind].map(|n| n as f32));
}
fn quad(v: &mut Vec<f32>, p: [Point; 4], uv: [[f64; 2]; 4], kind: f64) {
    for i in [0, 1, 2, 0, 2, 3] {
        vertex(v, p[i], uv[i], kind)
    }
}
const UV: [[f64; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
pub fn patch(g: &Ground, layer: usize) -> Vec<f32> {
    let (nx, ny) = match layer {
        0 => (160, 96),
        1 => (72, 48),
        _ => (32, 32),
    };
    let grid: Vec<_> = (0..=ny)
        .flat_map(|j| {
            (0..=nx).map(move |i| {
                let uv = [i as f64 / nx as f64, j as f64 / ny as f64];
                (surface(g, layer, uv[0], uv[1]), uv)
            })
        })
        .collect();
    let mut v = Vec::with_capacity(nx * ny * 36);
    for j in 0..ny {
        for i in 0..nx {
            let k = j * (nx + 1) + i;
            for index in [k, k + 1, k + nx + 2, k, k + nx + 2, k + nx + 1] {
                let (p, uv) = grid[index];
                vertex(&mut v, p, uv, layer as f64);
            }
        }
    }
    v
}
pub fn roads(g: &Ground) -> Vec<f32> {
    let mut v = Vec::new();
    for road in &g.roads {
        for line in road.get(1..).unwrap_or_default().windows(4).step_by(2) {
            let (x, y, b, c) = (line[0] / 10., line[1] / 10., line[2] / 10., line[3] / 10.);
            let len = (b - x).hypot(c - y);
            if len < 0.1 {
                continue;
            }
            let w = road[0] * 0.5 / len;
            let (dx, dy) = ((y - c) * w, (b - x) * w);
            quad(&mut v, [[x + dx, y + dy, 0.2], [b + dx, c + dy, 0.2], [b - dx, c - dy, 0.2], [x - dx, y - dy, 0.2]], UV, 5.);
        }
    }
    v
}
pub fn buildings(bodies: &[Body], start: usize) -> Vec<f32> {
    let mut v = Vec::new();
    for (i, body) in bodies.iter().enumerate() {
        let index = start + i;
        let h = if body.height > 0. { body.height } else { 6. + (index % 7) as f64 };
        let roof = 7. + (index % 6) as f64 * 0.1;
        let mut points = Vec::new();
        for ring in &body.loops {
            let polygon: Vec<_> = ring.chunks_exact(2).map(|p| [p[0] / 10., p[1] / 10., h]).collect();
            for (&a, &b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
                let len = (a[0] - b[0]).hypot(a[1] - b[1]);
                let light = ((b[1] - a[1]) * 0.7 + (a[0] - b[0]) * 0.3) / len.max(0.1);
                quad(&mut v, [[a[0], a[1], 0.], [b[0], b[1], 0.], b, a], [[0., 0.], [len, 0.], [len, h], [0., h]], 6.4 + 0.35 * light);
            }
            points.extend(polygon);
        }
        for i in triangles(&body.loops) {
            vertex(&mut v, points[i], [0., 0.], roof)
        }
    }
    v
}
pub fn bowl(g: &Ground, f: &Field, san_siro: bool) -> Vec<f32> {
    let mut v = Vec::new();
    let pitch = [[-f.length, -f.width], [f.length, -f.width], [f.length, f.width], [-f.length, f.width]];
    quad(&mut v, pitch.map(|[x, y]| f.point(x, y, 0.4)), pitch, 8.);
    let rows = 32;
    for i in 0..128 {
        let slice = |i: usize| {
            let a = TAU * i as f64 / 128.;
            let (s, c) = a.sin_cos();
            let inner = f.inner(a);
            let outer = f.outer(g, a);
            move |t: f64, z: f64| {
                let r = inner + (outer - inner) * t;
                f.point(r * c, r * s, z)
            }
        };
        let (a, b) = (slice(i), slice(i + 1));
        let u = i as f64 / 128.;
        for j in 0..rows {
            let (t, k) = (j as f64 / rows as f64, (j + 1) as f64 / rows as f64);
            let (z, h) = (1.5 + t * (f.roof - 3.), 1.5 + k * (f.roof - 3.));
            let uv = [[u, t], [u + 1. / 128., t], [u + 1. / 128., k], [u, k]];
            quad(&mut v, [a(t, z), b(t, z), b(k, z), a(k, z)], uv, 9.);
            quad(&mut v, [a(k, z), b(k, z), b(k, h), a(k, h)], uv, 9.5);
        }
        quad(&mut v, [a(1., 0.), b(1., 0.), b(1., f.roof - 1.5), a(1., f.roof - 1.5)], UV, 6.2);
        if f.roof >= 19. {
            quad(&mut v, [a(0.77, f.roof + 1.), b(0.77, f.roof + 1.), b(1.04, f.roof), a(1.04, f.roof)], UV, 10.);
        }
    }
    // Four luminous banks high above the corners, with slim supporting masts.
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            let a = (y * (f.width + 7.)).atan2(x * (f.length + 8.));
            let r = f.outer(g, a);
            let (x, y) = (r * a.cos(), r * a.sin());
            let z = f.roof + 10.;
            let rect = |w: f64, b: f64, t: f64| [f.point(x - w, y, b), f.point(x + w, y, b), f.point(x + w, y, t), f.point(x - w, y, t)];
            quad(&mut v, rect(0.35, 0., z), UV, 10.);
            quad(&mut v, [f.point(x, y, z); 4], UV, 11.);
        }
    }
    // Goal posts and crossbar, in pitch coordinates.
    for x in [-f.length, f.length] {
        let back = x + x.signum() * 2.;
        quad(&mut v, [f.point(back,-3.66,0.4), f.point(back,3.66,0.4), f.point(back,3.66,2.64), f.point(back,-3.66,2.64)], UV, 15.);
        for y in [-3.66, 3.66] {
            quad(
                &mut v,
                [f.point(x, y - 0.08, 0.4), f.point(x, y + 0.08, 0.4), f.point(x, y + 0.08, 2.84), f.point(x, y - 0.08, 2.84)],
                UV,
                12.,
            );
        }
        quad(&mut v, [f.point(x, -3.74, 2.72), f.point(x, 3.74, 2.72), f.point(x, 3.74, 2.84), f.point(x, -3.74, 2.84)], UV, 12.);
    }
    if san_siro {
        // The corner towers carry the red girders above both long stands at the Meazza.
        let a = (f.width + 5.).atan2(f.length + 6.);
        let r = f.outer(g, a);
        let (dx,dy,h) = (r*a.cos(), r*a.sin(), f.roof + 4.);
        for y in [-dy,dy] {
            for x in [-dx,dx] {
                for i in 0..24 {
                    let p = |i: usize, z| {
                        let a = TAU * i as f64 / 24.;
                        f.point(x + 5.*a.cos(), y + 5.*a.sin(), z)
                    };
                    quad(&mut v,[p(i,0.),p(i+1,0.),p(i+1,h),p(i,h)],UV,13.);
                }
            }
            quad(&mut v,[f.point(-dx,y,h), f.point(dx,y,h), f.point(dx,y,h+2.2), f.point(-dx,y,h+2.2)],UV,14.);
            quad(&mut v,[f.point(-dx,y-1.,h+2.2),f.point(dx,y-1.,h+2.2),f.point(dx,y+1.,h+2.2),f.point(-dx,y+1.,h+2.2)],UV,14.);
        }
    }
    v
}
