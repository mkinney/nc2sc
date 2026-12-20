//! The model to compare with: triangles from an STL file (binary or text) or, with the `step`
//! feature, from a STEP file; an XY bucket grid of the triangles for vertical rays (which give
//! inside/outside) and for the nearest-surface distance. Provenance: our own code for the public
//! STL format; point-triangle distance by projection onto the plane, else the nearest edge.

use crate::comments::quote;
use crate::limits::{MAX_MODEL_BYTES, check_size};

pub type V = [f64; 3];

/// A triangle mesh in work coordinates (mm).
#[derive(Debug, Clone)]
pub struct Model {
    pub tris: Vec<[V; 3]>,
    pub min: V,
    pub max: V,
}

/// Most triangles of a model, from STL or STEP: 72 bytes each, so at most about 144 MB (#37). A
/// bound of the comparison; a binary STL of this size is 100 MB.
pub const MAX_TRIANGLES: usize = 2_000_000;

/// An error when a model of `n` triangles is over [`MAX_TRIANGLES`].
pub(crate) fn check_triangles(n: usize) -> Result<(), String> {
    if n <= MAX_TRIANGLES {
        return Ok(());
    }
    Err(format!(
        "the model has more than {MAX_TRIANGLES} triangles, the most that gcode-sim compares with: use a coarser mesh"
    ))
}

impl Model {
    /// A model of at least one and at most [`MAX_TRIANGLES`] triangles.
    pub fn new(tris: Vec<[V; 3]>) -> Result<Model, String> {
        check_triangles(tris.len())?;
        if tris.is_empty() {
            return Err("the model has no triangle".into());
        }
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        for p in tris.iter().flatten() {
            if p.iter().any(|v| !v.is_finite()) {
                return Err("the model has a corner that is not a finite number".into());
            }
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        Ok(Model { tris, min, max })
    }

    /// Scales by `s` and then moves by `offset`.
    pub fn place(&mut self, s: f64, offset: V) {
        for p in self.tris.iter_mut().flatten() {
            for k in 0..3 {
                p[k] = p[k] * s + offset[k];
            }
        }
        self.min = [0, 1, 2].map(|k| self.min[k] * s + offset[k]);
        self.max = [0, 1, 2].map(|k| self.max[k] * s + offset[k]);
    }
}

/// Reads an STL file, binary or text (units as written). A file over [`MAX_MODEL_BYTES`] is an
/// error (#39).
pub fn read_stl(bytes: &[u8]) -> Result<Model, String> {
    check_size("the model", bytes.len(), MAX_MODEL_BYTES)?;
    let text_start = bytes
        .get(..5)
        .is_some_and(|b| b.eq_ignore_ascii_case(b"solid"));
    let binary_len = bytes
        .get(80..84)
        .map(|b| 84 + 50 * u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if binary_len == Some(bytes.len()) {
        let count = (bytes.len() - 84) / 50;
        check_triangles(count)?;
        let mut tris = Vec::with_capacity(count);
        for t in 0..count {
            let base = 84 + 50 * t + 12;
            let f = |k: usize| {
                let o = base + 4 * k;
                f64::from(f32::from_le_bytes([
                    bytes[o],
                    bytes[o + 1],
                    bytes[o + 2],
                    bytes[o + 3],
                ]))
            };
            tris.push([[f(0), f(1), f(2)], [f(3), f(4), f(5)], [f(6), f(7), f(8)]]);
        }
        return Model::new(tris);
    }
    if !text_start {
        return Err("not an STL file (neither binary nor text)".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "text STL is not UTF-8".to_string())?;
    let mut tris = Vec::new();
    let mut corners: Vec<V> = Vec::new();
    for line in text.lines() {
        let mut w = line.split_whitespace();
        if w.next() != Some("vertex") {
            continue;
        }
        let mut p = [0.0; 3];
        for v in &mut p {
            *v = w
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("bad STL vertex line `{}`", quote(line)))?;
        }
        corners.push(p);
        if corners.len() == 3 {
            tris.push([corners[0], corners[1], corners[2]]);
            corners.clear();
            check_triangles(tris.len())?;
        }
    }
    Model::new(tris)
}

/// The chord error (mm) to read a STEP model with when it is compared at `tol` mm: a tenth of it,
/// so that the facets of a round wall do not read as a cut that is off, and do not hide one.
pub fn step_deflection(tol: f64) -> f64 {
    tol / 10.0
}

/// Reads a STEP file into triangles (mm) at most `deflection` mm from its curved faces, with
/// machinability-web's reader and face mesher. A file over [`MAX_MODEL_BYTES`] is an error (#39).
#[cfg(feature = "step")]
pub fn read_step(text: &str, deflection: f64) -> Result<Model, String> {
    check_size("the model", text.len(), MAX_MODEL_BYTES)?;
    let brep = machinability_web::step::read_within(text, deflection)?;
    check_triangles(brep.faces.iter().map(|f| f.triangles.len()).sum())?;
    let mut tris = Vec::new();
    for f in &brep.faces {
        for t in &f.triangles {
            let p = |i: usize| f.vertices.get(t[i]).map(|v| [v[0], v[1], v[2]]);
            if let (Some(a), Some(b), Some(c)) = (p(0), p(1), p(2)) {
                tris.push([a, b, c]);
            }
        }
    }
    Model::new(tris)
}

#[cfg(not(feature = "step"))]
pub fn read_step(_text: &str, _deflection: f64) -> Result<Model, String> {
    Err("this build reads no STEP: convert the model to STL (or build with --features step)".into())
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn seg_dist2(p: V, a: V, b: V) -> f64 {
    let ab = sub(b, a);
    let l = dot(ab, ab);
    let t = if l > 0.0 {
        (dot(sub(p, a), ab) / l).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    let d = sub(p, q);
    dot(d, d)
}

/// Squared distance from `p` to the triangle.
pub fn tri_dist2(p: V, t: &[V; 3]) -> f64 {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let nn = dot(n, n);
    if nn > 1e-24 {
        let dist = dot(sub(p, t[0]), n) / nn;
        let q = [p[0] - n[0] * dist, p[1] - n[1] * dist, p[2] - n[2] * dist];
        let inside = (0..3).all(|k| {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            dot(cross(sub(b, a), sub(q, a)), n) >= 0.0
        });
        if inside {
            return dist * dist * nn;
        }
    }
    (0..3)
        .map(|k| seg_dist2(p, t[k], t[(k + 1) % 3]))
        .fold(f64::MAX, f64::min)
}

/// The Z of the triangle above (x, y), when (x, y) is inside its XY projection.
pub fn ray_z(t: &[V; 3], x: f64, y: f64) -> Option<f64> {
    let (a, b, c) = (t[0], t[1], t[2]);
    let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if det.abs() < 1e-18 {
        return None;
    }
    let u = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / det;
    let v = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / det;
    if u < 0.0 || v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some(a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_has_at_most_max_triangles() {
        // Binary STL files of zeros: only the number of triangles decides.
        let stl = |n: usize| {
            let mut b = vec![0u8; 84 + 50 * n];
            b[80..84].copy_from_slice(&(n as u32).to_le_bytes());
            read_stl(&b)
        };
        assert_eq!(stl(MAX_TRIANGLES).unwrap().tris.len(), MAX_TRIANGLES);
        let text = format!(
            "solid a\n{}",
            "vertex 0 0 0\n".repeat(3 * (MAX_TRIANGLES + 1))
        );
        for over in [stl(MAX_TRIANGLES + 1), read_stl(text.as_bytes())] {
            let e = over.unwrap_err();
            assert!(e.contains("more than 2000000 triangles"), "{e}");
        }
    }
}
