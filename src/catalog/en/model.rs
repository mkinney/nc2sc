//! The English texts of `src/model.rs`; the rules are in catalog/en.rs. Provenance: our own wording.

use findings::catalog::Entries;

#[rustfmt::skip]
pub const ENTRIES: Entries = &[
    ("model.model_more_triangles_most", "the model has more than {max_triangles} triangles, the most that gcode-sim compares with: use a coarser mesh"),
    ("model.model_no_triangle", "the model has no triangle"),
    ("model.model_corner_not_finite", "the model has a corner that is not a finite number"),
    ("model.model", "the model"),
    ("model.not_stl_file_neither", "not an STL file (neither binary nor text)"),
    ("model.text_stl_not_utf", "text STL is not UTF-8"),
    ("model.bad_stl_vertex_line", "bad STL vertex line `{line}`"),
    ("model.build_reads_no_step", "this build reads no STEP: convert the model to STL (or build with --features step)"),
];
