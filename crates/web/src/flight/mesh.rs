use super::math::*;

// Interleaved position, two material coordinates and a material number.
pub fn vertex(v: &mut Vec<f32>, p: Point, uv: [f64; 2], kind: f64) {
    v.extend([p[0], p[1], p[2], uv[0], uv[1], kind].map(|n| n as f32));
}
pub fn quad(v: &mut Vec<f32>, p: [Point; 4], uv: [[f64; 2]; 4], kind: f64) {
    for i in [0, 1, 2, 0, 2, 3] {
        vertex(v, p[i], uv[i], kind)
    }
}
pub const UV: [[f64; 2]; 4] = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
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
            quad(&mut v, [[x + dx, y + dy, 0.2], [b + dx, c + dy, 0.2], [b - dx, c - dy, 0.2], [x - dx, y - dy, 0.2]], [[0., 0.], [len, 0.], [len, 1.], [0., 1.]], 5.);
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
