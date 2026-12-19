//! Draws the machined part from above and the front, without a window: gcode-sim's own mesh, a
//! depth buffer and a light. Provenance: our own code (textbook rasteriser).

use gcode_sim::dexel::Dexel;
use gcode_sim::mesh;

const W: usize = 1000;
const H: usize = 680;
/// Each pixel is the mean of SS x SS samples.
const SS: usize = 2;
/// Uncut stock, cut metal.
const STOCK: [f64; 3] = [176.0, 164.0, 142.0];
const METAL: [f64; 3] = [150.0, 178.0, 208.0];

type V = [f64; 3];

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The view: right, up and towards the eye. The eye is in front, to the left and above.
fn view() -> [V; 3] {
    let (az, el) = (-28f64.to_radians(), 48f64.to_radians());
    [
        [az.cos(), az.sin(), 0.0],
        [-az.sin() * el.sin(), az.cos() * el.sin(), el.cos()],
        [az.sin() * el.cos(), -az.cos() * el.cos(), el.sin()],
    ]
}

/// Heights averaged over a small square. Its slope gives a curved wall one smooth direction,
/// where the grid has steps.
fn blurred(d: &Dexel) -> Vec<f64> {
    const R: usize = 4;
    let line = |src: &[f64], n: usize, step: usize, at: usize, k: usize| {
        let (a, b) = (k.saturating_sub(R), (k + R).min(n - 1));
        (a..=b).map(|q| src[at + q * step]).sum::<f64>() / (b - a + 1) as f64
    };
    let cells = d.nx * d.ny;
    let rows: Vec<f64> = (0..cells)
        .map(|c| line(&d.h, d.nx, 1, c - c % d.nx, c % d.nx))
        .collect();
    (0..cells)
        .map(|c| line(&rows, d.ny, d.nx, c % d.nx, c / d.nx))
        .collect()
}

fn slope(d: &Dexel, h: &[f64], c: usize) -> [f64; 2] {
    let (i, j) = (c % d.nx, c / d.nx);
    let (il, ir) = (i.saturating_sub(1), (i + 1).min(d.nx - 1));
    let (jl, jr) = (j.saturating_sub(1), (j + 1).min(d.ny - 1));
    [
        (h[j * d.nx + ir] - h[j * d.nx + il]) / (2.0 * d.cell),
        (h[jr * d.nx + i] - h[jl * d.nx + i]) / (2.0 * d.cell),
    ]
}

/// One sample: the depth and the triangle it shows.
#[derive(Clone, Copy)]
struct Sample {
    depth: f64,
    /// 0: nothing, 1: seen from above, 2: a wall.
    face: u8,
    cell: usize,
    wall: [f64; 2],
}

/// The picture, `width()` pixels wide. `paint` gives the colour of a column; `None` takes metal
/// where the program cut and stock where it did not.
pub fn draw(d: &Dexel, paint: Option<&dyn Fn(usize) -> [u8; 3]>) -> Vec<[u8; 3]> {
    let [right, up, eye] = view();
    let (w, h) = (W * SS, H * SS);
    let corner = |k: usize| -> V {
        [
            d.x0 + if k & 1 == 0 {
                0.0
            } else {
                d.nx as f64 * d.cell
            },
            d.y0 + if k & 2 == 0 {
                0.0
            } else {
                d.ny as f64 * d.cell
            },
            if k & 4 == 0 { d.bottom } else { d.top },
        ]
    };
    let range = |axis: V| {
        (0..8)
            .map(|k| dot(corner(k), axis))
            .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)))
    };
    let ((u0, u1), (v0, v1)) = (range(right), range(up));
    let scale = (w as f64 * 0.92 / (u1 - u0)).min(h as f64 * 0.92 / (v1 - v0));
    let px = |p: V| {
        [
            w as f64 / 2.0 + (dot(p, right) - (u0 + u1) / 2.0) * scale,
            h as f64 / 2.0 - (dot(p, up) - (v0 + v1) / 2.0) * scale,
            dot(p, eye),
        ]
    };
    let none = Sample {
        depth: f64::MIN,
        face: 0,
        cell: 0,
        wall: [0.0; 2],
    };
    let mut buf = vec![none; w * h];
    let m = mesh::part(d, 0.001);
    for t in &m.t {
        let p = t.map(|i| m.v[i as usize]);
        let n = normal(p);
        if dot(n, eye) <= 0.0 {
            continue;
        }
        let q = p.map(px);
        let area =
            (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
        if area.abs() < 1e-12 {
            continue;
        }
        let lim = |k: usize, n: usize| {
            let lo = q.iter().map(|v| v[k]).fold(f64::MAX, f64::min);
            let hi = q.iter().map(|v| v[k]).fold(f64::MIN, f64::max);
            (
                lo.floor().max(0.0) as usize,
                (hi.ceil() as usize).min(n - 1),
            )
        };
        let ((xa, xb), (ya, yb)) = (lim(0, w), lim(1, h));
        for y in ya..=yb {
            for x in xa..=xb {
                let (sx, sy) = (x as f64 + 0.5, y as f64 + 0.5);
                let e =
                    |a: V, b: V| ((b[0] - a[0]) * (sy - a[1]) - (sx - a[0]) * (b[1] - a[1])) / area;
                let (b0, b1, b2) = (e(q[1], q[2]), e(q[2], q[0]), e(q[0], q[1]));
                if b0 < -1e-9 || b1 < -1e-9 || b2 < -1e-9 {
                    continue;
                }
                let depth = b0 * q[0][2] + b1 * q[1][2] + b2 * q[2][2];
                let s = &mut buf[y * w + x];
                if depth <= s.depth {
                    continue;
                }
                let at = [0, 1].map(|k| b0 * p[0][k] + b1 * p[1][k] + b2 * p[2][k]);
                // A wall belongs to the column behind it.
                let back = |k: usize| at[k] - n[k] * d.cell * 0.5;
                let i = ((back(0) - d.x0) / d.cell).clamp(0.0, d.nx as f64 - 1.0) as usize;
                let j = ((back(1) - d.y0) / d.cell).clamp(0.0, d.ny as f64 - 1.0) as usize;
                *s = Sample {
                    depth,
                    face: if n[2] > 0.5 { 1 } else { 2 },
                    cell: j * d.nx + i,
                    wall: [n[0], n[1]],
                };
            }
        }
    }
    let soft = blurred(d);
    let mut big = vec![[255.0; 3]; w * h];
    for (k, s) in buf.iter().enumerate().filter(|(_, s)| s.face != 0) {
        let base = match paint {
            Some(f) => f(s.cell).map(f64::from),
            None if s.face == 1 && d.line[s.cell] == 0 => STOCK,
            None => METAL,
        };
        let light = shade(d, &soft, s)
            * if edge(&buf, w, h, k, d.cell) {
                0.5
            } else {
                1.0
            };
        big[k] = base.map(|c| (c * light).min(255.0));
    }
    shrink(&big, w)
}

pub fn width() -> usize {
    W
}

fn normal(p: [V; 3]) -> V {
    let a = [0, 1, 2].map(|k| p[1][k] - p[0][k]);
    let b = [0, 1, 2].map(|k| p[2][k] - p[0][k]);
    let n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let l = dot(n, n).sqrt().max(1e-30);
    n.map(|v| v / l)
}

fn shade(d: &Dexel, soft: &[f64], s: &Sample) -> f64 {
    const LIGHT: V = [-0.45, -0.35, 0.82];
    let n = if s.face == 1 {
        let g = slope(d, &d.h, s.cell);
        // Steeper than this is the edge of a wall, not a slope of the surface.
        if g[0].hypot(g[1]) > 3.0 {
            [0.0, 0.0, 1.0]
        } else {
            unit([-g[0], -g[1], 1.0])
        }
    } else {
        let g = slope(d, soft, s.cell);
        if g[0].hypot(g[1]) < 1e-6 {
            [s.wall[0], s.wall[1], 0.0]
        } else {
            unit([-g[0], -g[1], 0.0])
        }
    };
    0.55 + 0.55 * dot(n, unit(LIGHT)).max(0.0)
}

fn unit(v: V) -> V {
    let l = dot(v, v).sqrt().max(1e-30);
    v.map(|c| c / l)
}

/// The sample is next to the background, to a wall's end, or in front of something.
fn edge(buf: &[Sample], w: usize, h: usize, k: usize, cell: f64) -> bool {
    let (x, y) = (k % w, k / w);
    let s = buf[k];
    let near = [
        (x > 0).then(|| k - 1),
        (x + 1 < w).then(|| k + 1),
        (y > 0).then(|| k - w),
        (y + 1 < h).then(|| k + w),
    ];
    near.into_iter().flatten().any(|q| {
        let o = buf[q];
        o.face == 0 || s.depth - o.depth > 6.0 * cell.max(0.1)
    })
}

fn shrink(big: &[[f64; 3]], w: usize) -> Vec<[u8; 3]> {
    let n = (SS * SS) as f64;
    (0..W * H)
        .map(|k| {
            let (x, y) = (k % W * SS, k / W * SS);
            let mut sum = [0.0; 3];
            for b in 0..SS {
                for a in 0..SS {
                    let p = big[(y + b) * w + x + a];
                    sum = [0, 1, 2].map(|c| sum[c] + p[c]);
                }
            }
            sum.map(|v| (v / n).round() as u8)
        })
        .collect()
}
