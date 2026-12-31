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

/// The first piece of Rust text: a comment, a string, a word or one other character. `None` at the end, and
/// for a comment or a string without an end.
fn piece(text: &str) -> Option<&str> {
    let to = |from: usize, end: &str| Some(&text[..from + text[from..].find(end)? + end.len()]);
    if text.starts_with("//") {
        return to(2, "\n");
    }
    if text.starts_with("/*") {
        // A comment can have others in it.
        let (mut open, mut at) = (1, 2);
        while open > 0 {
            let rest = &text[at..];
            at += match rest.get(..2) {
                Some("/*") => {
                    open += 1;
                    2
                }
                Some("*/") => {
                    open -= 1;
                    2
                }
                _ => rest.chars().next()?.len_utf8(),
            };
        }
        return Some(&text[..at]);
    }
    if let Some(raw) = text.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        if raw[hashes..].starts_with('"') {
            return to(hashes + 2, &format!("\"{}", "#".repeat(hashes)));
        }
    }
    if text.starts_with('"') {
        let mut escaped = false;
        for (i, c) in text.char_indices().skip(1) {
            if c == '"' && !escaped {
                return Some(&text[..=i]);
            }
            escaped = c == '\\' && !escaped;
        }
        return None;
    }
    let word = text.find(|c: char| !c.is_alphanumeric() && c != '_');
    let word = word.unwrap_or(text.len());
    Some(&text[..word.max(text.chars().next()?.len_utf8())])
}

/// `text` without the spaces, the line ends and the comments that it starts with.
fn skip_comments(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        match piece(text) {
            Some(p) if p.starts_with("//") || p.starts_with("/*") => text = &text[p.len()..],
            _ => return text,
        }
    }
}

/// The pieces of the attribute that `text` starts with, between its `#[` and its `]`, and the text after it.
fn attribute(text: &str) -> Option<(Vec<&str>, &str)> {
    let mut rest = text.strip_prefix("#[")?;
    let (mut pieces, mut open) = (Vec::new(), 1);
    loop {
        rest = skip_comments(rest);
        let p = piece(rest)?;
        rest = &rest[p.len()..];
        match p {
            "[" | "(" | "{" => open += 1,
            "]" | ")" | "}" => open -= 1,
            _ => {}
        }
        if open == 0 {
            return Some((pieces, rest));
        }
        pieces.push(p);
    }
}

/// The text of a string literal. Its other escapes stay as they are written.
fn literal(piece: &str) -> String {
    if let Some(raw) = piece.strip_prefix('r') {
        let raw = raw.trim_matches('#');
        return raw[1..raw.len() - 1].into();
    }
    // A `\` at the end of a line leaves out the line end and the spaces after it.
    let mut parts = piece[1..piece.len() - 1].split("\\\n");
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |all, part| all + part.trim_start())
}

/// The reason of each `ignore` in an attribute, empty for one without a reason.
fn reasons(attribute: &[&str]) -> Vec<String> {
    if !matches!(attribute.first(), Some(&"ignore" | &"cfg_attr")) {
        return Vec::new();
    }
    let ignores = (0..attribute.len()).filter(|i| attribute[*i] == "ignore");
    let reason = |i: usize| match attribute[i + 1..] {
        ["=", text, ..] if text.ends_with(['"', '#']) => literal(text),
        _ => String::new(),
    };
    ignores.map(reason).collect()
}

/// The ignored tests of one file, one for each `ignore`: the name is after the next `fn` behind the
/// attributes. Attributes are looked for at the start of a line only, or behind a comment there.
fn ignored(text: &str, package: &str, program: Option<&str>) -> Vec<Ignored> {
    let (mut found, mut text) = (Vec::new(), text);
    while !text.is_empty() {
        let mut start = text.trim_start();
        while let Some(p) = piece(start).filter(|p| p.starts_with("/*") && !p.contains('\n')) {
            start = start[p.len()..].trim_start();
        }
        let mut all = Vec::new();
        while let Some((pieces, rest)) = attribute(start) {
            all.extend(reasons(&pieces));
            start = skip_comments(rest);
            text = start;
        }
        for reason in all {
            let function = text.split_once("fn ").unwrap().1;
            found.push(Ignored {
                package: package.into(),
                program: program.map(str::to_string),
                name: function.split('(').next().unwrap().into(),
                reason,
            });
        }
        text = text.trim_start().split_once('\n').map_or("", |(_, t)| t);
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
        (
            "#[cfg_attr(\n    debug_assertions,\n    ignore\n)]\n",
            &[""],
        ),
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
