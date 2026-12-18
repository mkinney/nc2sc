//! Deviation against a model: a faced plate within tolerance, a deliberate gouge that must be
//! caught with its line, material left by a short pass, and the mesh files.

mod common;

use common::{block, facing, run};

fn model() -> gcode_sim::model::Model {
    // The stock is 40 x 40 x 10 with its top at Z0; the part is the same block 1 mm lower.
    block([-20.0, -20.0, -10.0], [20.0, 20.0, -1.0])
}

#[test]
fn facing_to_the_model_passes() {
    let o = run("linuxcnc", &facing(-1.0), Some(&model()));
    let d = o.deviation.as_ref().unwrap();
    assert!(d.pass, "{:?}", o.report.issues);
    assert!(d.max_overcut.amount_mm < 1e-6);
    assert!(d.max_undercut.amount_mm < 1e-6);
    assert!(o.report.pass, "{:?}", o.report.issues);
}

#[test]
fn a_deliberate_gouge_is_caught_with_its_line() {
    let mut p = facing(-1.0);
    let gouge_line = p.lines().count() + 3;
    p.push_str("G0 X0 Y0\nG1 Z-1 F200\nG1 Z-1.5\nG1 Z-1\nG0 Z5\n");
    let o = run("linuxcnc", &p, Some(&model()));
    let d = o.deviation.as_ref().unwrap();
    assert!(!d.pass);
    assert!(!o.report.pass);
    assert!(
        (d.max_overcut.amount_mm - 0.5).abs() < 1e-6,
        "{}",
        d.max_overcut.amount_mm
    );
    assert_eq!(d.max_overcut.line as usize, gouge_line);
    assert!(d.overcut_columns > 2000, "{}", d.overcut_columns); // a 10 mm circle
    assert_eq!(d.overcut_by_line.len(), 1);
    assert_eq!(d.overcut_by_line[0].line as usize, gouge_line);
}

#[test]
fn a_pass_left_high_is_material_left() {
    let o = run("linuxcnc", &facing(-0.9), Some(&model()));
    let d = o.deviation.as_ref().unwrap();
    assert!(!d.pass);
    assert!((d.max_undercut.amount_mm - 0.1).abs() < 1e-6);
    assert_eq!(d.max_overcut.amount_mm, 0.0);
}

#[test]
fn a_wall_off_by_a_quarter_mm_is_measured() {
    // A 10 mm flat cuts a step down to Z-1 for X < 0; the model's step wall is at X-0.25, so
    // the program over-cuts the wall by 0.25 mm (to within half a 0.1 mm cell).
    // Two blocks side by side; the face they share is vertical, so no vertical ray crosses it.
    let mut tris = block([-20.0, -20.0, -10.0], [-0.25, 20.0, -1.0]).tris;
    tris.extend(block([-0.25, -20.0, -10.0], [20.0, 20.0, 0.0]).tris);
    let model = gcode_sim::model::Model::new(tris).unwrap();
    let p = "G21 G90 G17\nT5 M6\nM3\nG0 X-26 Y-26 Z5\nG1 Z-1 F300\nG1 Y26\nG1 X-18\nG1 Y-26\nG1 X-10\nG1 Y26\nG1 X-5\nG1 Y-26\nG0 Z5\n";
    let o = run("fanuc", p, Some(&model));
    let d = o.deviation.as_ref().unwrap();
    assert!(
        (d.max_overcut.amount_mm - 0.25).abs() <= 0.05 + 1e-9,
        "{}",
        d.max_overcut.amount_mm
    );
}

#[test]
fn meshes_are_written() {
    use gcode_sim::{mesh, write};
    let o = run("linuxcnc", &facing(-1.0), Some(&model()));
    let part = mesh::part(&o.dexel, 0.001);
    let stl = write::stl(&part);
    assert_eq!(stl.len(), 84 + 50 * part.t.len());
    // One flat top, one bottom and four sides: 12 triangles.
    assert_eq!(part.t.len(), 12);
    let back = gcode_sim::model::read_stl(&stl).unwrap();
    assert!((back.max[2] + 1.0).abs() < 1e-6);
    let d = o.deviation.as_ref().unwrap();
    let cmap = mesh::colour_map(&o.dexel, &d.field, d.tolerance_mm, 4);
    assert_eq!(cmap.rgb.len(), cmap.v.len());
    let ply = write::ply(&cmap);
    assert!(ply.starts_with(b"ply\nformat binary_little_endian"));
    let tmf = write::three_mf(&cmap).unwrap();
    assert_eq!(&tmf[..4], b"PK\x03\x04");
}
