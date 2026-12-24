//! Every text that a user reads is in the catalogs, not in the code (#33): the code of all four
//! crates (gcode-sim, convert, sheet, web) is read for literals with words. The texts of the web
//! page's own scripts are tested in web/tests/text.mjs.
//! Provenance: our own tests, after CamCraftLabs `crates/mold/tests/catalog.rs`.

mod code_text;

use std::collections::BTreeSet;
use std::path::Path;

use code_text::{literals, named_arguments, reads_as_text, sources};
use findings::catalog::placeholders;
use gcode_sim::catalog::CATALOGS;

/// Files that only write a file format (3MF, SVG): their words are of that format.
const FORMATS: [&str; 2] = ["src/write.rs", "sheet/src/svg.rs"];

/// Literals with words that are no texts, by their start. Each is the same in every language.
const NOT_TEXT: &[&str] = &[
    // What the program's own comments and codes look like.
    "DRILL D",
    "TAP D",
    "- KERF ",
    "o{} sub",
    // The name of the program before an error that has its own text.
    "gcode-sim: {}",
    "sheet-sim: {}",
    "stdout: {e}",
    // A name in the SolidCraft script that its commands use, and JSON of a design.
    "Part",
    ",\\\"suppressed\\\":false",
    // A value of the JSON report; its word is in catalog/names.rs.
    "spot drill",
    // The names of the controls.
    "linuxcnc, tormach, ",
    "tormach-plasma, ",
    // The titles of the manuals that a finding names as its source.
    "LinuxCNC Documentation",
    "KB 1100MX p.",
    "Tormach ",
    "Centroid CNC12 ",
    "Haas Mill ",
    "FANUC ",
    "Grbl v1.1 wiki",
    "grblHAL documentation",
    "Using Mach3Mill",
    "Mach4 CNC Controller",
    "Mazak ",
    "Okuma OSP-",
    "SINUMERIK 828D NC programming",
    "ROMI Programming",
    "Sodick Wire EDM ",
    // The machine that a fact of the Sodick data file names.
    "Mark25",
    "NIST RS274NGC v3",
];

/// The literals of `source` that read as text and are in no list above.
fn texts(name: &str, source: &str) -> Vec<String> {
    if FORMATS.contains(&name) {
        return Vec::new();
    }
    let listed = |said: &str| NOT_TEXT.iter().any(|n| said.starts_with(n));
    let path = |said: &str| said.contains("::") && !said.contains(' ');
    literals(source)
        .iter()
        .filter(|l| reads_as_text(l.said) && !listed(l.said) && !path(l.said))
        .map(|l| format!("{name}:{}: {}", l.line, l.said))
        .collect()
}

fn code() -> Vec<(String, String)> {
    let all = sources(Path::new(env!("CARGO_MANIFEST_DIR")));
    for part in [
        "src/",
        "convert/src/",
        "plugin/src/",
        "sheet/src/",
        "web/src/",
    ] {
        assert!(all.iter().any(|(n, _)| n.starts_with(part)), "{part}");
    }
    all
}

#[test]
fn no_text_is_in_the_code() {
    let found: Vec<String> = code().iter().flat_map(|(n, s)| texts(n, s)).collect();
    assert!(
        found.is_empty(),
        "move these texts to src/catalog/en/ (how: the top of src/catalog.rs), or, when it is no \
         text, name it in NOT_TEXT:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_check_sees_a_text_in_the_code() {
    let source = r##"
        // "a comment is not a text"
        self.issue(b.line, Severity::Error, "not-simulated", format!("G{g} is not simulated"));
        let c = ['"', '\'', '\u{b0}'];
        let raw = r#"a "raw" text"#;
        let json = json!({"ok": true, "feed_vertices": 1});
        let title = "Stock";
        t("calls.no_such")
    "##;
    let said = [
        "a.rs:3: G{g} is not simulated",
        "a.rs:5: a \"raw\" text",
        "a.rs:7: Stock",
    ];
    assert_eq!(texts("a.rs", source), said);
}

fn english(id: &str) -> Option<&'static str> {
    let mut all = CATALOGS.english.iter();
    all.find(|(have, _)| *have == id).map(|(_, text)| *text)
}

/// What is wrong with the ids of one file; the ids that it names go to `used`.
fn wrong_ids(name: &str, source: &str, used: &mut BTreeSet<String>) -> Vec<String> {
    let mut wrong = Vec::new();
    for l in literals(source) {
        let before = source[..l.start].trim_end();
        let call = before.ends_with("tr!(");
        let plain = before.ends_with("t(") && !before.ends_with("format(");
        let at = format!("{name}:{}: {}", l.line, l.said);
        let Some(text) = english(l.said) else {
            if call || (plain && is_id(l.said)) {
                wrong.push(format!("{at}: no such text"));
            }
            continue;
        };
        used.insert(l.said.to_string());
        let given: BTreeSet<String> = match call {
            true => named_arguments(&source[l.end..]).into_iter().collect(),
            false => BTreeSet::new(),
        };
        let wanted: BTreeSet<String> = placeholders(text).iter().map(|p| p.to_string()).collect();
        if given != wanted {
            wrong.push(format!("{at}: gives {given:?}, the text has {wanted:?}"));
        }
    }
    wrong
}

/// `file.some_words`.
fn is_id(said: &str) -> bool {
    let part = |p: &str| {
        let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        !p.is_empty() && p.chars().all(ok)
    };
    said.contains('.') && said.split('.').all(part)
}

#[test]
fn each_id_has_its_text_and_its_values_and_each_text_is_used() {
    let mut used = BTreeSet::new();
    let mut wrong = Vec::new();
    for (name, source) in code() {
        wrong.extend(wrong_ids(&name, &source, &mut used));
    }
    let unused = CATALOGS
        .english
        .iter()
        .filter(|(id, _)| !used.contains(*id));
    wrong.extend(unused.map(|(id, _)| format!("{id}: no code uses this text")));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_check_sees_a_wrong_id_and_a_wrong_value() {
    let source = r#"
        t("calls.no_such_text");
        tr!("calls.no_such_text", a = 1);
        tr!("tools.table_line", lin = f(i, "x, y = z"));
        tr!("tools.table_line", line = i);
        t("tools.table_line");
    "#;
    let wrong = wrong_ids("a.rs", source, &mut BTreeSet::new());
    let lines: Vec<&str> = wrong.iter().map(|w| &w[..6]).collect();
    assert_eq!(lines, ["a.rs:2", "a.rs:3", "a.rs:4", "a.rs:6"], "{wrong:?}");
}

#[test]
fn every_catalog_is_in_order_and_has_every_text() {
    assert_eq!(CATALOGS.problems(), Vec::<String>::new());
    for (id, _) in CATALOGS.english {
        assert!(is_id(id), "{id}");
    }
    for (tag, own) in CATALOGS.others {
        let has = |id: &str| {
            own.iter()
                .any(|(have, text)| *have == id && !text.is_empty())
        };
        let missing = CATALOGS.english.iter().filter(|(id, _)| !has(id));
        assert_eq!(missing.count(), 0, "{tag}");
        // The page has the languages of the converter behind it.
        let page = format!("web/page/{tag}.js");
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(&page);
        assert!(file.exists(), "{page}");
    }
}

/// The exit status, stdout and stderr of the command line, in a locale.
fn gcode_sim(locale: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_gcode-sim"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .env("LC_ALL", locale)
        .output()
        .unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (run.status.code(), text(run.stdout), text(run.stderr))
}

#[test]
fn a_language_with_no_catalog_is_english_and_changes_no_result() {
    let out = std::env::temp_dir().join(format!("nc2sc-lang-{}", std::process::id()));
    let out = out.to_str().unwrap();
    let program = "examples/two-controls/arc.nc";
    let args = [
        program,
        "--control",
        "fanuc",
        "--stock",
        "60,40,10",
        "--res",
        "0.5",
    ];
    let args = [&args[..], &["--out", out]].concat();
    let english = gcode_sim("C", &args);
    assert!(english.1.contains("\"issues\""), "{english:?}");
    assert_eq!(gcode_sim("xx_XX.UTF-8", &args), english);
    let asked = [&args[..], &["--lang", "xx"]].concat();
    assert_eq!(gcode_sim("C", &asked), english);
    std::fs::remove_dir_all(out).unwrap();
    let (code, _, said) = gcode_sim("C", &["--lang"]);
    assert_eq!(code, Some(2));
    assert!(said.contains("--lang needs a value"), "{said}");
}
