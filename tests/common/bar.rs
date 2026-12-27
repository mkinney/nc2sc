//! Helpers for the tests of a bar in a rotary axis (#13): the bar, its run, and the STEP model of a
//! part that has one section along X.

use gcode_sim::grid::Grid;
use gcode_sim::model::Model;
use gcode_sim::rotary::{Bar, Indexed, Round, Setup, Side, run_indexed};
use gcode_sim::tools;

/// T1 6 mm flat and T2 6 mm flat with little flute, both held; T3 2 mm ball; T4 6 mm flat, not held.
pub const TOOLS: &str = "units mm
1 flat 6 flute=30 stickout=40 holder=30x40
2 flat 6 flute=8 stickout=40 holder=30x40
3 ball 2 flute=6 shank=6 stickout=40 holder=30x40
4 flat 6
";

/// What each program starts with: the tool is up, the units and the modes are set.
pub const START: &str = "G21 G90 G17 G54\nT1 M6\nS5000 M3\nG0 Z30.\nG0 A0.\n";

pub fn round(diameter_mm: f64, face_x_mm: f64) -> Option<Round> {
    Some(Round {
        diameter_mm,
        face_x_mm,
    })
}

/// A bar from X-50 to X0 in a chuck of 60 mm, which comes on top at A90 with its front.
pub fn setup(bar: Bar) -> Setup {
    Setup {
        chuck: round(60.0, -50.0),
        a90_top: Some(Side::Front),
        nose: Some(50.0),
        ..Setup::new(bar, [-50.0, 0.0])
    }
}

pub fn go(control: &str, program: &str, setup: &Setup, model: Option<&Model>) -> Indexed {
    let mut cfg = super::config(control);
    cfg.tools = tools::parse_table(TOOLS).unwrap();
    run_indexed(program, "bar.nc", model, &cfg, &[], setup).unwrap()
}

/// The errors and warnings, by rule and line.
pub fn found(o: &Indexed) -> Vec<(&'static str, usize)> {
    use gcode_sim::issue::Severity;
    let all = o.report.issues.iter();
    let all = all.filter(|i| i.severity != Severity::Note);
    all.map(|i| (i.rule, i.line)).collect()
}

/// The text of the finding `rule`.
pub fn text<'a>(o: &'a Indexed, rule: &str) -> &'a str {
    let one = o.report.issues.iter().find(|i| i.rule == rule);
    &one.unwrap_or_else(|| panic!("no {rule}: {:?}", o.report.issues))
        .text
}

/// The part as a model.
pub fn part(o: &Indexed) -> Model {
    let mesh = o.part();
    let corner = |i: u32| mesh.v[i as usize];
    Model::new(mesh.t.iter().map(|t| t.map(corner)).collect()).unwrap()
}

/// The part has metal at each of the places, or at none of them.
pub fn metal(part: &Model, places: &[[f64; 3]]) -> Vec<bool> {
    let grid = Grid::new(part, 0.5).unwrap();
    let at = |[x, y, z]: &[f64; 3]| {
        let over = grid.crossings(*x, *y).into_iter().filter(|c| c > z);
        over.count() % 2 == 1
    };
    places.iter().map(at).collect()
}

/// A STEP file (AP214) of a solid with the section `yz` (anticlockwise, seen from X+) from `x[0]` to
/// `x[1]`: planes and straight edges only.
pub fn prism_step(yz: &[[f64; 2]], x: [f64; 2]) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut add = |s: String| {
        lines.push(s);
        lines.len()
    };
    let n = yz.len();
    let point = |p: [f64; 3]| format!("CARTESIAN_POINT('',({:?},{:?},{:?}))", p[0], p[1], p[2]);
    let direction = |p: [f64; 3]| format!("DIRECTION('',({:?},{:?},{:?}))", p[0], p[1], p[2]);
    // The corners of the end at X-, then those of the end at X+.
    let at = |k: usize| [x[k / n], yz[k % n][0], yz[k % n][1]];
    let points: Vec<usize> = (0..2 * n).map(|k| add(point(at(k)))).collect();
    let corners: Vec<usize> = (points.iter())
        .map(|p| add(format!("VERTEX_POINT('',#{p})")))
        .collect();
    let mut edge = |a: usize, b: usize| {
        let (p, q) = (at(a), at(b));
        let way = [0, 1, 2].map(|k| q[k] - p[k]);
        let long = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        let d = add(direction(way.map(|v| v / long)));
        let v = add(format!("VECTOR('',#{d},1.0)"));
        let l = add(format!("LINE('',#{},#{v})", points[a]));
        let (a, b) = (corners[a], corners[b]);
        add(format!("EDGE_CURVE('',#{a},#{b},#{l},.T.)"))
    };
    let low: Vec<usize> = (0..n).map(|k| edge(k, (k + 1) % n)).collect();
    let high: Vec<usize> = (0..n).map(|k| edge(n + k, n + (k + 1) % n)).collect();
    let along: Vec<usize> = (0..n).map(|k| edge(k, n + k)).collect();
    let mut face = |around: Vec<(usize, bool)>, p: usize, normal: [f64; 3], other: [f64; 3]| {
        let turned = |(e, same): (usize, bool)| {
            let same = if same { 'T' } else { 'F' };
            format!("#{}", add(format!("ORIENTED_EDGE('',*,*,#{e},.{same}.)")))
        };
        let around: Vec<String> = around.into_iter().map(turned).collect();
        let l = add(format!("EDGE_LOOP('',({}))", around.join(",")));
        let b = add(format!("FACE_OUTER_BOUND('',#{l},.T.)"));
        let (u, w) = (add(direction(normal)), add(direction(other)));
        let place = format!("AXIS2_PLACEMENT_3D('',#{},#{u},#{w})", points[p]);
        let place = add(place);
        let plane = add(format!("PLANE('',#{place})"));
        add(format!("ADVANCED_FACE('',(#{b}),#{plane},.T.)"))
    };
    let y = [0.0, 1.0, 0.0];
    let mut faces = vec![
        face(
            low.iter().rev().map(|e| (*e, false)).collect(),
            0,
            [-1.0, 0.0, 0.0],
            y,
        ),
        face(
            high.iter().map(|e| (*e, true)).collect(),
            n,
            [1.0, 0.0, 0.0],
            y,
        ),
    ];
    for k in 0..n {
        let next = (k + 1) % n;
        let (dy, dz) = (yz[next][0] - yz[k][0], yz[next][1] - yz[k][1]);
        let long = dy.hypot(dz);
        let around = vec![
            (low[k], true),
            (along[next], true),
            (high[k], false),
            (along[k], false),
        ];
        let normal = [0.0, dz / long, -dy / long];
        faces.push(face(around, k, normal, [1.0, 0.0, 0.0]));
    }
    let faces: Vec<String> = faces.iter().map(|f| format!("#{f}")).collect();
    let shell = add(format!("CLOSED_SHELL('',({}))", faces.join(",")));
    let solid = add(format!("MANIFOLD_SOLID_BREP('',#{shell})"));
    let mm = add("( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) )".into());
    let rad = add("( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) )".into());
    let sr = add("( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() )".into());
    let units = format!("GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr}))");
    let context = add(format!(
        "( GEOMETRIC_REPRESENTATION_CONTEXT(3) {units} REPRESENTATION_CONTEXT('a','b') )"
    ));
    add(format!(
        "ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{solid}),#{context})"
    ));
    let body: Vec<String> = (lines.iter().enumerate())
        .map(|(k, l)| format!("#{} = {l};\n", k + 1))
        .collect();
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('bar','2026-01-01T00:00:00',(''),(''),'','','');\n\
         FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
        body.concat()
    )
}
