//! The verdict that the web page and the SolidCraft plugin show for the programs of #166 to #173
//! and #204: each passed there before its fix. The rules are tested in tests/false_passes.rs,
//! tests/silent_blocks.rs and tests/second_block.rs. Provenance: our own programs.

use nc2sc_convert::{MemoryHost, cut, options};
use serde_json::{Value, json};

/// The stock is 100 x 60 mm, Z0 to Z20; the tool stands at Z18 in it after line 9.
const HEAD: &str = "%\nO1\nG21 G90 G17 G94 G40 G49 G80\nG54\nT1 M6\nS5000 M3\nG0 G43 H1 Z45.\n\
                    G0 X0. Y0.\nG1 Z18. F300.\n";
const END: &str = "G0 Z45.\nM5\nM30\n%\n";

/// The report that the page and the plugin show.
fn report(control: &str, program: &str) -> Value {
    let params = json!({"control": control, "stock": "-50,-30,0,50,30,20",
        "tools": "T1 flat 6; T2 flat 10"});
    let opts = options::parse(&params).unwrap();
    let done = cut(program, "a.nc", &opts, &mut MemoryHost::default()).unwrap();
    done.report
}

fn items(report: &Value, code: &str) -> usize {
    let items = report["items"].as_array().unwrap();
    items.iter().filter(|i| i["code"] == code).count()
}

#[test]
fn the_page_and_the_plugin_show_the_errors() {
    for (issue, control, lines, code) in [
        (
            166,
            "fanuc",
            "G99 G81 X30. Y0. Z10. R25. F100.\nG80",
            "rapid-into-stock",
        ),
        (
            167,
            "fanuc",
            "G91 G53 G0 Z0.\nG90 G0 X40. Y0.",
            "machine-move",
        ),
        (
            169,
            "mach3",
            "T2 M6\nS1000 M3\nG1 X40.\nG1 Y20.",
            "unknown-z",
        ),
        (170, "haas", "M96 P10 Q5\nG1 X10.", "code-not-interpreted"),
        (172, "haas", "G2 X20. Y0. I3. J0.", "arc-radius"),
        (173, "linuxcnc", "G1 X1E1", "word-not-read"),
        (173, "linuxcnc", "(a G1 X20. Y0.", "comment-open"),
        (204, "fanuc", "(a G1 X20. Y0.", "comment-open"),
        (204, "fanuc", "G1 X10. ; G1 X20.", "second-block"),
        (204, "haas", "G1 X10. ; GOTO 10", "second-block"),
    ] {
        let r = report(control, &format!("{HEAD}{lines}\n{END}"));
        assert!(
            r["details"]["errors"].as_u64().unwrap() > 0,
            "#{issue}: {r}"
        );
        assert_eq!(items(&r, code), 1, "#{issue}: {}", r["items"]);
    }
}

/// #168 on the page, which has no fixtures: a slot in two legs, and a rapid back beside it.
#[test]
fn a_bent_rapid_through_the_stock_is_an_error_on_haas_only() {
    let lines =
        "G1 X40. Y20.\nG0 X0. Y0.\nG0 Z45.\nG0 X-40. Y-20.\nG1 Z18.\nX0. Y0.\nG0 X-40. Y-20.";
    let program = format!("{HEAD}{lines}\n{END}");
    let haas = report("haas", &program);
    assert_eq!(items(&haas, "rapid-dogleg"), 2, "{}", haas["items"]);
    let linuxcnc = report("linuxcnc", &program);
    assert_eq!(linuxcnc["details"]["errors"], 0, "{}", linuxcnc["items"]);
}

#[test]
fn the_page_and_the_plugin_show_the_warnings() {
    let modes = "%\nO1\nG21\nT1 M6\nS5000 M3\nG0 Z45.\nG0 X0. Y0.\nG1 Z18. F300.\nG1 X10.\n";
    let r = report("fanuc", &format!("{modes}{END}"));
    assert_eq!(items(&r, "distance-unset"), 1, "#171: {}", r["items"]);
    let r = report("fanuc", &format!("{HEAD}G0 Z45.\nM5\n"));
    assert_eq!(items(&r, "no-program-end"), 1, "#173: {}", r["items"]);
    let r = report("fanuc", &format!("{HEAD}\u{1a}\n{END}"));
    assert_eq!(items(&r, "end-of-file-mark"), 1, "#173: {}", r["items"]);
    let r = report("mach4", &format!("{HEAD}G1 X10. ; G1 X20.\n{END}"));
    assert_eq!(items(&r, "second-block"), 1, "#204: {}", r["items"]);
    // A good program has none of them.
    let r = report("fanuc", &format!("{HEAD}G1 X10.\n{END}"));
    assert_eq!(r["details"]["errors"], 0);
    let found: Vec<&Value> = (r["items"].as_array().unwrap().iter())
        .filter(|i| i["severity"] != "info" && i["code"] != "feed-plunge")
        .collect();
    assert!(found.is_empty(), "{found:?}");
}
