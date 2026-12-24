//! The conversion: the design it writes (a mesh body, toolpath sketches, one timeline group per
//! operation, the design properties), the same run and the same STL as the command line's, and its
//! refusals. Provenance: our own code; the program is examples/compare-with-model/first-part.nc.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gcode_sim::dexel::Stock;
use gcode_sim::limits::MAX_LINE_BYTES;
use gcode_sim::{Config, StockSpec, mesh, tools, write};
use nc2sc_convert::design::{BODY, FORMAT};
use nc2sc_convert::limits::{MAX_PROGRAM_BYTES, WRITE_BYTES};
use nc2sc_convert::{Cut, MemoryHost, Refusal, cut, options};
use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn first_part_text() -> String {
    std::fs::read_to_string(root().join("examples/compare-with-model/first-part.nc")).unwrap()
}

fn convert(text: &str, params: Value) -> Result<Cut, Refusal> {
    let opts = options::parse(&params).unwrap();
    cut(text, "first-part.nc", &opts, &mut MemoryHost::default())
}

fn first_part() -> (Cut, Value) {
    let params = json!({"tools": "T1 drill 6 angle=118", "stock": "-50,-30,0,50,30,20"});
    let done = convert(&first_part_text(), params).unwrap();
    let mut host = MemoryHost::default();
    let written = done.write_design(&mut host).unwrap();
    assert_eq!(written.bytes, host.design.len() as u64);
    assert!(host.largest_write <= WRITE_BYTES);
    (done, serde_json::from_slice(&host.design).unwrap())
}

#[test]
fn the_design_has_the_cut_result_as_one_mesh_body() {
    let (_, design) = first_part();
    assert_eq!(design["format"], FORMAT);
    let body = &design["features"][0];
    assert_eq!(body["type"], "mesh_import");
    assert_eq!(body["body_names"], json!([gcode_sim::catalog::t(BODY)]));
    assert_eq!(body["file"], "first-part.nc");
    let m = &body["meshes"][0];
    let positions = m["positions"].as_array().unwrap();
    let triangles = m["triangles"].as_array().unwrap();
    assert_eq!((positions.len() % 3, triangles.len() % 3), (0, 0));
    let corners = (positions.len() / 3) as u64;
    assert!(triangles.iter().all(|i| i.as_u64().unwrap() < corners));
    // No point is there twice as written, and every edge has two triangles, one each way: a solid
    // for SolidCraft (#50).
    let written: BTreeSet<String> = (positions.chunks(3)).map(|p| format!("{p:?}")).collect();
    assert_eq!(written.len() as u64, corners);
    let mut edges = BTreeSet::new();
    for t in triangles.chunks(3) {
        let n = [0, 1, 2, 0].map(|k| t[k].as_u64().unwrap());
        for e in n.windows(2) {
            assert!(edges.insert((e[0], e[1])), "an edge used twice one way");
        }
    }
    assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))));
    // Inside the stock, -50,-30,0 to 50,30,20.
    for p in positions.chunks(3) {
        let v: Vec<f64> = p.iter().map(|x| x.as_f64().unwrap()).collect();
        assert!(v[0].abs() <= 50.0 && v[1].abs() <= 30.0, "{v:?}");
        assert!((0.0..=20.0).contains(&v[2]), "{v:?}");
    }
}

#[test]
fn the_toolpath_is_sketch_wires_in_one_group_per_operation() {
    let (_, design) = first_part();
    let features = design["features"].as_array().unwrap();
    let sketches: Vec<&Value> = features.iter().filter(|f| f["type"] == "sketch").collect();
    assert_eq!(sketches.len() + 1, features.len());
    for s in &sketches {
        assert_eq!(s["sketch"]["view"]["three_d"], true);
        for w in s["sketch"]["wires"].as_array().unwrap() {
            assert!(w["pts"].as_array().unwrap().len() >= 2);
        }
    }
    let groups = design["timeline_groups"].as_array().unwrap();
    let names: Vec<&str> = groups.iter().map(|g| g["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "1. Face1 - FACE - G54 (T3 flat 10 mm)",
            "2. 2D Pocket1 - 2D POCKET - G54 (T2 flat 6 mm)",
            "3. Drill1 - DRILL - G54 (T1 drill 118° 6 mm)"
        ]
    );
    // The groups hold all the sketches, in order, and no id is used twice.
    let ids = |v: &Value| v.as_u64().unwrap();
    let mut used: BTreeSet<u64> = features.iter().map(|f| ids(&f["id"])).collect();
    assert_eq!(used.len(), features.len());
    let mut grouped = Vec::new();
    for g in groups {
        grouped.extend(g["features"].as_array().unwrap().iter().map(ids));
        assert!(used.insert(ids(&g["id"])), "a group id is a feature id");
    }
    let sketch_ids: Vec<u64> = sketches.iter().map(|s| ids(&s["id"])).collect();
    assert_eq!(grouped, sketch_ids);
    assert!(ids(&design["next_id"]) > *used.last().unwrap());
}

/// The command line's library call, with the facts read from data/ncfacts, gives the same run and
/// the same part as the conversion, with the facts compiled in.
#[test]
fn it_cuts_as_the_command_line_does() {
    let (done, _) = first_part();
    let cfg = Config {
        control: "fanuc".into(),
        stock: StockSpec::Box(Stock {
            min: [-50.0, -30.0, 0.0],
            max: [50.0, 30.0, 20.0],
        }),
        resolution: 0.1,
        tools: tools::parse_table("T1 drill 6 angle=118").unwrap(),
        units: None,
        facts_dir: Some(root().join("data/ncfacts")),
        tolerance: 0.05,
        chord: 0.002,
        other_setup: Vec::new(),
        travel: None,
        assumed: Default::default(),
    };
    let cli = gcode_sim::run(&first_part_text(), "first-part.nc", None, &cfg).unwrap();
    let details = &done.report["details"];
    assert_eq!(
        details["run"],
        serde_json::to_value(&cli.report.run).unwrap()
    );
    assert_eq!(details["errors"], cli.report.errors);
    assert_eq!(details["warnings"], cli.report.warnings);
    assert!(done.stl() == write::stl(&mesh::part(&cli.dexel, 0.001)));
}

#[test]
fn a_guessed_stock_and_a_coarser_grid_are_in_the_report() {
    let done = convert(
        &first_part_text(),
        json!({"tools": "T1 drill 6 angle=118", "cell_mm": 0.01}),
    )
    .unwrap();
    let items = done.report["items"].as_array().unwrap();
    let codes: BTreeSet<&str> = items.iter().map(|i| i["code"].as_str().unwrap()).collect();
    assert!(
        codes.contains("stock-guessed") && codes.contains("cell-coarsened"),
        "{codes:?}"
    );
    assert_eq!(done.report["details"]["stock_guessed"], true);
    assert!(done.report["details"]["cell_mm"].as_f64().unwrap() > 0.01);
}

#[test]
fn a_program_that_cannot_be_shown_is_refused_with_the_reason() {
    let why = |text: &str| match convert(text, json!({})) {
        Err(Refusal::Unsupported(why)) => why,
        other => panic!("{:?}", other.map(|c| c.report)),
    };
    assert!(why("G21 G90\nM30\n").contains("no tool moves"));
    // T9 has no shape: nothing to guess the stock from.
    let no_shape = "G21 G90\nT9 M6\nS1000 M3\nG0 X0 Y0 Z5\nG1 Z-1. F100\nG1 X10.\nM30\n";
    assert!(why(no_shape).contains("guess the stock"));
    assert!(why(&" ".repeat(MAX_PROGRAM_BYTES + 1)).contains("larger than 16 MiB"));
    let long = format!("G21 G90\n({})\nM30\n", "x".repeat(MAX_LINE_BYTES));
    assert!(why(&long).contains("line 2 of the program is longer than 65536 bytes"));
}

/// The details list at most 100 operations and tools, and give the true counts beside the lists:
/// a page that counts a list would show 100 for 101 (#49).
#[test]
fn the_details_give_the_true_counts_when_a_list_is_cut() {
    let mut text = String::from("G21 G90\nT1 M6\nS1000 M3\n");
    for k in 0..101 {
        text.push_str(&format!("(OPERATION {k})\nG0 X0 Y0 Z5\nG1 Z-1. F100\n"));
    }
    text.push_str("M30\n");
    let tools: Vec<String> = (1..=101).map(|n| format!("T{n} flat 6")).collect();
    let params = json!({"tools": tools.join("; "), "stock": "-10,-10,-5,10,10,0"});
    let done = convert(&text, params).unwrap();
    let details = &done.report["details"];
    assert_eq!(details["operations"].as_array().unwrap().len(), 100);
    assert_eq!(details["operations_count"], 101);
    assert_eq!(details["tools"].as_array().unwrap().len(), 100);
    assert_eq!(details["tools_count"], 101);
}

/// 101 drills named without an angle: each is in the one finding, and all are in
/// `details.run.assumed_angles`, which is never cut (the review of dbba8eb, finding 5).
#[test]
fn every_assumed_angle_is_in_the_report_when_its_lists_are_cut() {
    let mut text: String = (1..=101)
        .map(|n| format!("(T{n} drill - DRILL D1)\n"))
        .collect();
    text.push_str("G21 G90 G17\n");
    for n in 1..=101 {
        let (x, y) = (-18.0 + (n % 11) as f64 * 3.5, -18.0 + (n / 11) as f64 * 3.5);
        text.push_str(&format!(
            "T{n} M6\nS2000 M3\nG0 X{x} Y{y} Z5\nG81 X{x} Y{y} Z-2 R1 F100\nG80\n"
        ));
    }
    text.push_str("M30\n");
    let params = json!({"control": "linuxcnc", "stock": "-20,-20,-10,20,20,0",
        "drill_angle": 118, "spot_angle": 90});
    let done = convert(&text, params).unwrap();
    let details = &done.report["details"];
    assert_eq!(details["errors"], 0, "{}", done.report["items"]);
    assert_eq!(details["tools"].as_array().unwrap().len(), 100);
    let all = details["run"]["assumed_angles"].as_array().unwrap();
    assert_eq!(all.len(), 101);
    let last = json!({"tool": 101, "kind": "drill", "angle_deg": 118.0});
    assert_eq!(all[100], last);
    let items = done.report["items"].as_array().unwrap();
    let found: Vec<&Value> = (items.iter())
        .filter(|i| i["code"] == "assumed-angle")
        .collect();
    assert_eq!(found.len(), 1);
    let message = found[0]["message"].as_str().unwrap();
    assert!(message.ends_with("T99, T100, T101."), "{message}");
}

/// A caller that fills the options itself gets the engine's refusal of an angle out of range.
#[test]
fn an_assumed_angle_out_of_range_is_refused_without_the_options_parser() {
    let each = [
        (Some(180.0), None, "drill_angle"),
        (None, Some(0.0), "spot_angle"),
    ];
    for (drill, spot, field) in each {
        let mut opts = options::parse(&json!({})).unwrap();
        opts.assumed.drill = drill;
        opts.assumed.spot = spot;
        let mut host = MemoryHost::default();
        match cut(&first_part_text(), "first-part.nc", &opts, &mut host) {
            Err(Refusal::Invalid { field: f, .. }) => assert_eq!(f, field),
            other => panic!("{:?}", other.map(|c| c.report)),
        }
    }
}

#[test]
fn every_tool_whose_comments_disagree_is_in_the_report() {
    // The review of 3c30801 (#62): 30 such tools, and the line that names the last of them was cut.
    let mut program = String::from("G21 G90 G17\nS500 M3\n");
    for n in 1..=30 {
        program += &format!("(T{n} drill - DRILL D6)\n(T{n} M6 tap)\nT{n} M6\nG0 X0 Y0 Z25\n");
    }
    program += "M30\n";
    let params = json!({"tools": "T99 flat 6", "stock": "-50,-30,0,50,30,20"});
    let done = convert(&program, params).unwrap();
    let report = serde_json::to_string(&done.report).unwrap();
    for n in 1..=30 {
        let named = [" ", ":", ",", "."]
            .iter()
            .any(|end| report.contains(&format!("T{n}{end}")));
        assert!(named, "T{n}: {report}");
    }
}

/// #21: the report has the cycle time, with the machine times of the options.
#[test]
fn the_details_have_the_cycle_time() {
    let text = "G21 G90 G94\nT1 M6\nS1000 M3\nG0 X-30. Y0. Z5.\nG1 Z-1. F600.\nX30.\nM30\n";
    let base = json!({"control": "haas", "tools": "1 flat 6", "stock": "40,40,10"});
    let time = |more: Value| {
        let mut params = base.clone();
        for (k, v) in more.as_object().unwrap() {
            params[k] = v.clone();
        }
        convert(text, params).unwrap().report["details"]["time"].clone()
    };
    let t = time(json!({"rapid": "9000", "tool_change_s": 4}));
    assert_eq!(t["total"]["cutting_s"].as_f64().unwrap().round(), 6.0);
    assert_eq!(t["total"]["tool_change_s"], 4.0);
    assert_eq!(
        t["machine"]["rapid_mm_min"],
        json!([9000.0, 9000.0, 9000.0])
    );
    assert_eq!(t["machine"]["rapid_assumed"], false);
    assert_eq!(t["by_operation"][0]["name"], "T1");
    assert_eq!(t["longest"][0]["what"], "cutting");
    assert_eq!(t["longest"][0]["first_line"], 6);
    let t = time(json!({"rapid": " ", "tool_change_s": null}));
    assert_eq!(t["machine"]["rapid_assumed"], true);
    assert_eq!(t["machine"]["tool_change_assumed"], true);
}

/// #21: the time table lists 100 tools, and the details say how many there are.
#[test]
fn the_details_count_the_tools_of_the_time_table() {
    let mut text = String::from("G21 G90 G94\nS1000 M3\nT1 M6\nG0 X0. Y0. Z5.\nG1 Z-1. F600.\n");
    for t in 2..=103 {
        text.push_str(&format!("T{t} M6\nG0 X0. Y0. Z5.\nG1 X9. F600.\n"));
    }
    text.push_str("M30\n");
    let params = json!({"control": "linuxcnc", "tools": "1 flat 6", "stock": "40,40,10"});
    let details = convert(&text, params).unwrap().report["details"].clone();
    assert_eq!(details["time"]["by_tool"].as_array().unwrap().len(), 100);
    assert_eq!(details["time_tools_count"], 103);
}
