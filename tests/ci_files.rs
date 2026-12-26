//! The files that build and publish (#177): each cargo command keeps to `Cargo.lock`, the page is
//! deployed in the order of `main`, and `release/pack.sh` packs no program that it could not check.
//! Provenance: our own code.

use std::path::{Path, PathBuf};

/// The cargo commands that read `Cargo.lock` (`cargo fmt` does not).
const COMMANDS: &[&str] = &[
    "build", "check", "clippy", "metadata", "run", "test", "tree",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The workflows and the shell scripts of the repository.
fn scripts(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        // Build output, and folders that git does not have; `.github` is one of ours.
        let ours = !name.starts_with('.') || name == ".github";
        if path.is_dir() {
            if ours && name != "target" && name != "scratch" {
                scripts(&path, found);
            }
        } else if name.ends_with(".yml") || name.ends_with(".sh") {
            found.push(path);
        }
    }
}

/// The cargo commands of a script, each on one line, without comments.
fn cargo_commands(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.replace("\\\n", " ").lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        for command in line.split(['&', '|', ';']) {
            let words: Vec<_> = command.split_whitespace().collect();
            let runs = |w: &[&str]| w[0].ends_with("cargo") && COMMANDS.contains(&w[1]);
            if words.windows(2).any(runs) {
                found.push(words.join(" "));
            }
        }
    }
    found
}

#[test]
fn each_cargo_command_keeps_to_the_lock_file() {
    let mut paths = Vec::new();
    scripts(root(), &mut paths);
    let mut count = 0;
    for path in &paths {
        for command in cargo_commands(&std::fs::read_to_string(path).unwrap()) {
            // Before a `--`: what is after it goes to the program that cargo starts.
            let own = command.split(" -- ").next().unwrap();
            let locked = own.split(' ').any(|w| w == "--locked");
            assert!(locked, "{}: {command}", path.display());
            count += 1;
        }
    }
    assert!(count >= 14, "only {count} commands found");
}

#[test]
fn a_cargo_command_is_found_in_each_form() {
    let text = "# cargo test\n- run: cargo test\nx=1 cargo build \\\n  --locked && cargo fmt\n";
    assert_eq!(
        cargo_commands(text),
        ["- run: cargo test", "x=1 cargo build --locked"]
    );
}

/// The rule itself is GitHub's; this keeps the lines that ask for it.
#[test]
fn pushes_to_main_build_and_deploy_the_page_one_after_the_other() {
    let pages = std::fs::read_to_string(root().join(".github/workflows/pages.yml")).unwrap();
    let group = "\nconcurrency:\n  group: pages-${{ github.event_name == 'push' && github.ref || \
                 github.run_id }}\n  cancel-in-progress: false\n";
    let (head, jobs) = pages.split_once("\njobs:\n").unwrap();
    assert!(format!("{head}\n").contains(group), "{head}");
    // A group of its own on `deploy` would order the deploys a second time. Another job may have one
    // (`publish`, #198), under a name that is not the page's.
    let deploy = job(jobs, "deploy").unwrap();
    assert!(!deploy.contains("concurrency:"), "a second group: {deploy}");
    assert!(!jobs.contains("group: pages"), "the page's group on a job");
}

/// The lines of one job, up to the next line that is indented as little as its name.
fn job(jobs: &str, name: &str) -> Option<String> {
    let mut lines = jobs.lines().skip_while(|l| *l != format!("  {name}:"));
    let first = lines.next()?;
    let own = lines.take_while(|l| l.is_empty() || l.starts_with("   "));
    Some(
        std::iter::once(first)
            .chain(own)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

#[test]
fn a_job_ends_where_the_next_one_starts() {
    let jobs = "  a:\n    x: 1\n\n    y: 2\n  # of b\n  b:\n    z: 3\n";
    assert_eq!(job(jobs, "a").unwrap(), "  a:\n    x: 1\n\n    y: 2");
    assert_eq!(job(jobs, "b").unwrap(), "  b:\n    z: 3");
    assert_eq!(job(jobs, "c"), None);
}

/// `release/pack.sh` in a small copy of the repository, with a cargo that writes a stand-in for the
/// program and a readelf of the test. Returns whether it passed, and whether there is an archive.
#[cfg(unix)]
fn pack(name: &str, readelf: &str) -> (bool, bool) {
    use std::os::unix::fs::PermissionsExt;

    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pack-{name}"));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let script = std::fs::read_to_string(root().join("release/pack.sh")).unwrap();
    write("repo/release/pack.sh", &script);
    for file in [
        "LICENSE",
        "CHANGELOG.md",
        "data/ncfacts/a.jsonl",
        "examples/caught-it/after.nc",
        "examples/caught-it/tools.txt",
        "examples/planted-mistakes/planted.nc",
        "examples/planted-mistakes/tools.txt",
    ] {
        write(&format!("repo/{file}"), "a file\n");
    }
    for (file, text) in [
        ("version", "1.2.3\n"),
        ("licences.txt", "a\n"),
        ("download.md", "a\n"),
    ] {
        write(&format!("texts/{file}"), text);
    }
    let target = "x86_64-unknown-linux-musl";
    write(
        "bin/cargo",
        &format!(
            "#!/bin/sh\nmkdir -p repo/target/{target}/release\n\
             echo program > repo/target/{target}/release/gcode-sim\n"
        ),
    );
    write("bin/readelf", &format!("#!/bin/sh\n{readelf}\n"));
    let path = format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let run = std::process::Command::new("sh")
        .args(["repo/release/pack.sh", "linux-x64", target, "texts", "dist"])
        .current_dir(&dir)
        .env("PATH", path)
        .output()
        .unwrap();
    let archive = dir.join("dist/gcode-sim-1.2.3-linux-x64.tar.gz");
    (run.status.success(), archive.exists())
}

#[cfg(unix)]
#[test]
fn a_program_with_no_dynamic_libraries_is_packed() {
    let tag = "echo ' 0x000000006ffffffb (FLAGS_1) Flags: NOW PIE'";
    assert_eq!(pack("static-pie", tag), (true, true));
    let none = "echo 'There is no dynamic section in this file.'";
    assert_eq!(pack("static", none), (true, true));
}

#[cfg(unix)]
#[test]
fn a_program_with_a_dynamic_library_is_not_packed() {
    let needed = "echo ' 0x0000000000000001 (NEEDED) Shared library: [libc.so.6]'";
    assert_eq!(pack("needed", needed), (false, false));
}

/// Before #177 the check saw no text and passed. 127 is what the shell gives for a missing command.
#[cfg(unix)]
#[test]
fn a_program_that_readelf_cannot_read_is_not_packed() {
    assert_eq!(
        pack("fails", "echo 'not an ELF file' >&2; exit 1"),
        (false, false)
    );
    assert_eq!(pack("missing", "exit 127"), (false, false));
}
