//! What job-card writes for one program and for a list. Provenance: our own programs.

use std::ffi::OsString;
use std::path::PathBuf;

use super::go;

const GOOD: &str =
    "G21 G90 G17 G94\nT1 M6\nS5000 M3\nG0 X-40. Y0. Z5.\nG1 Z-1. F100.\nG1 X40.\nG0 Z5.\nM30\n";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("job-card-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["a", "b"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        let f = Folder(dir);
        f.put("tools.txt", "1 flat 6\n");
        f
    }

    fn put(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join("out").join(name)).unwrap()
    }

    /// Runs with the paths of `args` that start with `@` in this folder.
    fn go(&self, args: &str) -> Result<(), String> {
        let own = |w: &str| match w.strip_prefix('@') {
            Some(p) => self.0.join(p).into(),
            None => OsString::from(w),
        };
        let mut args: Vec<OsString> = args.split(' ').map(own).collect();
        args.extend(["--out".into(), self.0.join("out").into()]);
        go(&args)
    }

    fn pages(&self) -> Vec<String> {
        let all = std::fs::read_dir(self.0.join("out")).unwrap();
        let all = all.map(|e| e.unwrap().file_name().into_string().unwrap());
        let mut all: Vec<String> = all.filter(|n| n.ends_with(".md")).collect();
        all.sort();
        all
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const JOB: &str = "--control fanuc --tools tools.txt --stock 50,50,10 --res 0.5";

#[test]
fn two_programs_need_a_list() {
    let f = Folder::new("two");
    f.put("a.nc", GOOD);
    f.put("jobs.txt", "a.nc --control fanuc\n");
    let e = f.go("@a.nc @b.nc --control fanuc").unwrap_err();
    assert!(e.starts_with("one program at a time"), "{e}");
    let e = f.go("@a.nc --jobs @jobs.txt").unwrap_err();
    assert_eq!(e, "give a program or --jobs, not both");
    assert_eq!(f.go("--control fanuc").unwrap_err(), "no program given");
    let e = f.go("@a.nc --control fanuc --res nan").unwrap_err();
    assert_eq!(e, "bad number `nan`");
}

#[test]
fn programs_of_one_name_get_pages_of_their_own() {
    let f = Folder::new("equal");
    f.put("a/part.nc", GOOD);
    f.put("b/part.nc", &GOOD.replace("Z-1.", "Z-2."));
    f.put("jobs.txt", &format!("a/part.nc {JOB}\nb/part.nc {JOB}\n"));
    f.go("--jobs @jobs.txt").unwrap();
    assert_eq!(f.pages(), ["index.md", "part-2.md", "part.md"]);
    let index = f.read("index.md");
    assert!(
        index.contains("(part.md)") && index.contains("(part-2.md)"),
        "{index}"
    );
    assert!(
        f.read("part.md").contains("| 1.00 mm |"),
        "{}",
        f.read("part.md")
    );
    assert!(
        f.read("part-2.md").contains("| 2.00 mm |"),
        "{}",
        f.read("part-2.md")
    );

    // The first job fails: the page of the second is not the one of the last run.
    f.put("a/part.nc", &GOOD.replace("G1 X", "G1\rX"));
    f.go("--jobs @jobs.txt").unwrap_err();
    assert_eq!(f.pages(), Vec::<String>::new());
}

#[test]
fn a_page_is_not_written_over_the_list() {
    let f = Folder::new("list");
    std::fs::create_dir_all(f.0.join("out")).unwrap();
    f.put("out/part.nc", GOOD);
    let list = "part.nc --control fanuc --tools ../tools.txt --stock 50,50,10 --res 0.5\n";
    f.put("out/index.md", list);
    let e = f.go("--jobs @out/index.md").unwrap_err();
    assert!(e.contains("is an input"), "{e}");
    assert_eq!(f.read("index.md"), list);
}

#[test]
fn a_text_of_the_program_is_no_markup_in_the_page() {
    let f = Folder::new("text");
    let line = "#1=` ![x][y] <b> \\| www.a.example `y";
    f.put("p.nc", &GOOD.replace("M30", &format!("{line}\nM30")));
    f.go(&format!("@p.nc {}", JOB.replace("tools.txt", "@tools.txt")))
        .unwrap();
    let page = f.read("p.md");
    let row = page.lines().find(|l| l.contains("a.example")).unwrap();
    assert!(!row.contains("![") && !row.contains("<b>"), "{row}");
    // The table row has its three cells.
    assert_eq!(row.matches('|').count(), 4, "{row}");
}

#[test]
fn a_tool_length_question_names_its_line_with_other_line_ends() {
    // LF CR is one line end, not two (#140).
    let text = GOOD.replace("G0 X-40. Y0. Z5.", "G43 H2 G0 X-40. Y0. Z5.");
    let job = JOB.replace("tools.txt", "@tools.txt");
    for end in ["\n", "\r\n", "\n\r", "\n\r\r"] {
        let f = Folder::new("ends");
        f.put("p.nc", &text.replace('\n', end));
        f.go(&format!("@p.nc {job}")).unwrap();
        let page = f.read("p.md");
        let row = page.lines().find(|l| l.contains("tool H2")).unwrap();
        assert!(row.contains("| 4 |"), "{end:?}: {row}");
    }
}
