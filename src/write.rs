//! Mesh files: binary STL, binary PLY with vertex colours, and 3MF (core mesh, with the
//! materials-extension colour group for per-vertex colours). Provenance: our own code for the
//! public STL and PLY formats and the 3MF core and materials specifications (3MF Consortium).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::mesh::Mesh;

/// Binary STL (normals from the corner order).
pub fn stl(m: &Mesh) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out[..24].copy_from_slice(b"gcode-sim machined part ");
    out.extend_from_slice(&(m.t.len() as u32).to_le_bytes());
    for t in &m.t {
        let p = t.map(|i| m.v.get(i as usize).copied().unwrap_or([0.0; 3]));
        let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-30);
        for v in n.iter().map(|c| c / l).chain(p.iter().flatten().copied()) {
            out.extend_from_slice(&(v as f32).to_le_bytes());
        }
        out.extend_from_slice(&[0, 0]);
    }
    out
}

/// Binary little-endian PLY; with colours when the mesh has one for each vertex.
pub fn ply(m: &Mesh) -> Vec<u8> {
    let coloured = m.rgb.len() == m.v.len();
    let mut head = format!(
        "ply\nformat binary_little_endian 1.0\ncomment gcode-sim deviation map\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\n",
        m.v.len()
    );
    if coloured {
        head.push_str("property uchar red\nproperty uchar green\nproperty uchar blue\n");
    }
    let _ = write!(
        head,
        "element face {}\nproperty list uchar int vertex_indices\nend_header\n",
        m.t.len()
    );
    let mut out = head.into_bytes();
    for (i, p) in m.v.iter().enumerate() {
        for c in p {
            out.extend_from_slice(&(*c as f32).to_le_bytes());
        }
        if coloured && let Some(c) = m.rgb.get(i) {
            out.extend_from_slice(c);
        }
    }
    for t in &m.t {
        out.push(3);
        for i in t {
            out.extend_from_slice(&(*i as i32).to_le_bytes());
        }
    }
    out
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#;

const RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;

/// A 3MF package of one mesh, in millimetres; vertex colours as a colour group when present.
pub fn three_mf(m: &Mesh) -> Result<Vec<u8>, String> {
    let coloured = m.rgb.len() == m.v.len();
    let mut palette: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    if coloured {
        for c in &m.rgb {
            let n = palette.len();
            palette.entry(*c).or_insert(n);
        }
    }
    let mut x = String::with_capacity(m.v.len() * 60 + m.t.len() * 60);
    x.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    x.push_str("\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" xmlns:m=\"http://schemas.microsoft.com/3dmanufacturing/material/2015/02\"><resources>");
    if coloured {
        let mut order: Vec<(&[u8; 3], &usize)> = palette.iter().collect();
        order.sort_by_key(|(_, n)| **n);
        x.push_str("<m:colorgroup id=\"1\">");
        for (c, _) in order {
            let _ = write!(
                x,
                "<m:color color=\"#{:02X}{:02X}{:02X}\"/>",
                c[0], c[1], c[2]
            );
        }
        x.push_str("</m:colorgroup>");
    }
    x.push_str("<object id=\"2\" type=\"model\"><mesh><vertices>");
    for p in &m.v {
        // The numbers of the STL, each in the fewest digits that give it back: a fixed number of
        // decimals can put two points of a very fine grid in one place. Adding 0 makes -0 a 0.
        let [px, py, pz] = p.map(|c| c as f32 + 0.0);
        let _ = write!(x, "<vertex x=\"{px}\" y=\"{py}\" z=\"{pz}\"/>");
    }
    x.push_str("</vertices><triangles>");
    for t in &m.t {
        let _ = write!(
            x,
            "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"",
            t[0], t[1], t[2]
        );
        if coloured {
            let idx = |i: u32| {
                m.rgb
                    .get(i as usize)
                    .and_then(|c| palette.get(c))
                    .copied()
                    .unwrap_or(0)
            };
            let _ = write!(
                x,
                " pid=\"1\" p1=\"{}\" p2=\"{}\" p3=\"{}\"",
                idx(t[0]),
                idx(t[1]),
                idx(t[2])
            );
        }
        x.push_str("/>");
    }
    x.push_str(
        "</triangles></mesh></object></resources><build><item objectid=\"2\"/></build></model>\n",
    );
    crate::zip::write(&[
        (
            "[Content_Types].xml".to_string(),
            CONTENT_TYPES.as_bytes().to_vec(),
        ),
        ("_rels/.rels".to_string(), RELS.as_bytes().to_vec()),
        ("3D/3dmodel.model".to_string(), x.into_bytes()),
    ])
}
