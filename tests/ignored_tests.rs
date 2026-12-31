//! A test that a plain `cargo test` skips is run by a workflow, or says that it is run by hand (#240):
//! three tests for long programs were run by nobody. Only the texts of the tests and the workflows are
//! compared, so nothing slow is built for this.
//! Provenance: our own code.

use std::path::Path;

/// How the reason of a test starts that no workflow has to run.
const BY_HAND: &str = "by hand: ";

/// A test with `#[ignore]`: its package, the test program that it is in, its name and the reason.
#[derive(Debug, PartialEq)]
struct Ignored {
    package: String,
    /// `None` for a file that is in no `tests` folder.
    program: Option<String>,
    name: String,
    reason: String,
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The ignored tests of one file: the name is in the next line that has a `fn`.
fn ignored(text: &str, package: &str, program: Option<&str>) -> Vec<Ignored> {
    let mut found = Vec::new();
    let mut lines = text.lines().map(str::trim_start);
    while let Some(line) = lines.next() {
        let sometimes = line.starts_with("#[cfg_attr(") && line.contains("ignore");
        if !line.starts_with("#[ignore") && !sometimes {
            continue;
        }
        let reason = line.split('"').nth(1).unwrap_or_default();
        let function = lines.find_map(|l| l.split_once("fn ")).unwrap().1;
        found.push(Ignored {
            package: package.into(),
            program: program.map(str::to_string),
            name: function.split('(').next().unwrap().into(),
            reason: reason.into(),
        });
    }
    found
}

/// The ignored tests of the files in `dir`, which belongs to `package`. A folder with a `Cargo.toml` is
/// a package of its own.
fn look(dir: &Path, package: &str, program: Option<&str>, found: &mut Vec<Ignored>) {
    let manifest = dir.join("Cargo.toml");
    let own = manifest.exists().then(|| {
        let text = text(&manifest);
        let (_, name) = text.split_once("[package]\nname = \"").unwrap();
        name.split('"').next().unwrap().to_string()
    });
    let package = own.as_deref().unwrap_or(package);
    let in_tests = dir.file_name().is_some_and(|n| n == "tests");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        // `tests/a.rs` and the files of `tests/a/` are the test program `a`.
        let stem = name.strip_suffix(".rs").unwrap_or(&name);
        let program = program.or(in_tests.then_some(stem));
        if path.is_dir() {
            if !name.starts_with('.') && name != "target" && name != "scratch" {
                look(&path, package, program, found);
            }
        } else if name.ends_with(".rs") {
            found.extend(ignored(&text(&path), package, program));
        }
    }
}

/// Whether a command of a workflow runs the ignored test `t`. A word that is not known here counts as
/// one that leaves the test out, so that a doubt is seen.
fn runs(command: &str, t: &Ignored) -> bool {
    let Some((_, command)) = command.split_once("cargo test ") else {
        return false;
    };
    let (cargo, program) = command.split_once(" -- ").unwrap_or((command, ""));
    let (mut packages, mut programs, mut names) = (Vec::new(), Vec::new(), Vec::new());
    let mut all = false;
    let mut words = cargo.split_whitespace();
    while let Some(word) = words.next() {
        match word {
            "--locked" | "--release" | "--all-features" | "--no-fail-fast" => {}
            "--workspace" => all = true,
            "-p" => packages.extend(words.next()),
            "--test" => programs.extend(words.next()),
            _ if word.starts_with('-') => return false,
            name => names.push(name),
        }
    }
    let mut asked = false;
    for word in program.split_whitespace() {
        match word {
            "--ignored" | "--include-ignored" => asked = true,
            "--nocapture" | "--test-threads=1" => {}
            _ if word.starts_with('-') => return false,
            name => names.push(name),
        }
    }
    let package = if packages.is_empty() {
        all || t.package == "gcode-sim"
    } else {
        packages.contains(&t.package.as_str())
    };
    let program =
        programs.is_empty() || t.program.as_deref().is_some_and(|p| programs.contains(&p));
    asked && package && program && (names.is_empty() || names.iter().any(|n| t.name.contains(n)))
}

/// The `cargo test` commands of the workflows that a pull request or a push starts, without comments.
fn commands() -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root().join(".github/workflows")).unwrap() {
        let text = text(&entry.unwrap().path()).replace("\\\n", " ");
        // Some paths only, or by hand only: that is not each change.
        let (head, jobs) = text.split_once("\njobs:\n").unwrap();
        if !head.contains("\n  pull_request:\n") || head.contains("\n    paths:\n") {
            continue;
        }
        let lines = jobs.lines().map(str::trim);
        let lines = lines.filter(|l| !l.starts_with('#') && l.contains("cargo test "));
        found.extend(lines.map(str::to_string));
    }
    found
}

#[test]
fn each_ignored_test_is_run_by_a_workflow_or_by_hand() {
    let (mut all, commands) = (Vec::new(), commands());
    look(root(), "", None, &mut all);
    // The three of part 4, the three long programs and that of the plugin are found, at least.
    assert!(all.len() >= 7, "{all:?}");
    let nobody: Vec<_> = all
        .iter()
        .filter(|t| !t.reason.starts_with(BY_HAND) && !commands.iter().any(|c| runs(c, t)))
        .collect();
    assert!(
        nobody.is_empty(),
        "no workflow runs these tests. Add them to the job `long` in .github/workflows/ci.yml, or start \
         the reason with \"{BY_HAND}\" when nobody has to run them: {nobody:#?}"
    );
}

#[test]
fn an_ignored_test_is_found_with_its_name_and_reason() {
    let code = "#[test]\n#[ignore = \"slow\"]\nfn a() {}\n#[test]\nfn b() {}\n    #[ignore]\n    #[test]\n    \
                fn c() {}\n#[cfg_attr(debug_assertions, ignore)]\nfn d() {}\n// #[ignore]\nfn e() {}\n";
    let found = ignored(code, "p", Some("x"));
    let names: Vec<_> = found.iter().map(|t| (&t.name[..], &t.reason[..])).collect();
    assert_eq!(names, [("a", "slow"), ("c", ""), ("d", "")]);
}

/// Each form is that of a test `a`, with the reasons that are found for it.
#[test]
fn an_attribute_is_read_to_its_end_in_each_form() {
    let forms: [(&str, &[&str]); 17] = [
        // As rustfmt breaks it.
        (
            "#[test]\n#[cfg_attr(\n    debug_assertions,\n    ignore = \"slow (--ignored)\"\n)]\n",
            &["slow (--ignored)"],
        ),
        ("#[cfg_attr(\n    debug_assertions,\n    ignore\n)]\n", &[""]),
        ("#[ignore =\n    \"slow\"]\n", &["slow"]),
        ("#[ignore\n    = \"slow\"\n]\n", &["slow"]),
        ("#[\n    ignore = \"slow\"\n]\n", &["slow"]),
        ("#[ignore = \"by \\\n    hand: x\"]\n", &["by hand: x"]),
        // More than one attribute, also in one line and in one `cfg_attr`.
        ("#[ignore = \"slow\"]\n#[test]\n#[cfg(unix)]\n", &["slow"]),
        ("#[test] #[ignore = \"slow\"]\n", &["slow"]),
        (
            "#[cfg_attr(feature = \"step\", should_panic, ignore = \"slow\")]\n",
            &["slow"],
        ),
        // Each reason counts: one that is by hand does not hide the other one.
        (
            "#[cfg_attr(unix, ignore = \"by hand: x\")]\n#[cfg_attr(windows, ignore = \"slow\")]\n",
            &["by hand: x", "slow"],
        ),
        // Comments, between the attributes and in one.
        ("#[ignore = \"slow\"]\n// the fn b(\n#[test]\n", &["slow"]),
        ("#[test]\n/* a fn b(\n */ #[ignore = \"slow\"]\n", &["slow"]),
        ("/* why */ #[ignore = \"slow\"]\n#[test]\n", &["slow"]),
        (
            "#[cfg_attr(\n    // not \"ignore\" )]\n    unix, /* )] */\n    ignore = \"slow\"\n)]\n",
            &["slow"],
        ),
        // The end of an attribute in its reason.
        ("#[ignore = r#\"a \"b\" )] c\"#]\n", &["a \"b\" )] c"]),
        // Not ignored.
        ("#[cfg_attr(unix, doc = \"ignore\")]\n#[test]\n", &[]),
        ("#[test]\n// #[ignore]\n/* #[ignore] */\n", &[]),
    ];
    let mut wrong = Vec::new();
    for (form, reasons) in forms {
        let code = format!("{form}fn a() {{}}\n#[test]\nfn z() {{}}\n");
        let found = ignored(&code, "p", None);
        let found: Vec<_> = found.iter().map(|t| (&t.name[..], &t.reason[..])).collect();
        let right: Vec<_> = reasons.iter().map(|r| ("a", *r)).collect();
        if found != right {
            wrong.push(format!("{form}{found:?}, not {right:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn a_command_runs_what_it_names() {
    let t = Ignored {
        package: "nc2sc-convert".into(),
        program: Some("design_size".into()),
        name: "a_long_surface".into(),
        reason: String::new(),
    };
    for (command, right) in [
        (
            "cargo test --locked --release --workspace -- --ignored",
            true,
        ),
        ("cargo test -p nc2sc-convert -- --include-ignored", true),
        (
            "run: cargo test -p nc2sc-convert --test a --test design_size -- --ignored",
            true,
        ),
        (
            "cargo test -p nc2sc-convert long_surface -- --ignored",
            true,
        ),
        // Not the ignored ones, another package, program or name, and a word that is not known.
        ("cargo test --locked --workspace", false),
        ("cargo test --release -- --ignored", false),
        ("cargo test -p nc2sc-plugin -- --ignored", false),
        (
            "cargo test -p nc2sc-convert --test long_program -- --ignored",
            false,
        ),
        ("cargo test -p nc2sc-convert -- --ignored pecks", false),
        (
            "cargo test --workspace --exclude nc2sc-convert -- --ignored",
            false,
        ),
        ("cargo test --workspace -- --ignored --skip a_long", false),
    ] {
        assert_eq!(runs(command, &t), right, "{command}");
    }
}
