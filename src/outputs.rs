//! The output files of one program. Those of an earlier run are removed before the program is read,
//! and the new ones get their names only when all of them are written, the report last: a run that
//! fails leaves no file that speaks for another program. A file is written under a new name and
//! then moved, so a link in the folder is replaced and its target stays as it is. An input file is
//! never the target (#175).
//! Provenance: our own code.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::catalog::tr;

/// The names that are tried for a temporary file before the folder counts as not usable.
const TRIES: u32 = 1000;

/// The files of one program in one folder.
#[derive(Debug)]
pub struct Outputs {
    dir: PathBuf,
    stem: OsString,
    /// Written and not yet under their own name.
    waiting: Vec<(PathBuf, PathBuf)>,
}

fn at(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// Both paths are one file, or would be: the names in one folder, or the file behind a link.
fn same(target: &Path, input: &Path) -> bool {
    let place = |p: &Path| {
        let dir = p.parent().filter(|d| !d.as_os_str().is_empty());
        let dir = fs::canonicalize(dir.unwrap_or(Path::new("."))).ok()?;
        Some(dir.join(p.file_name()?))
    };
    let real = |p: &Path| fs::canonicalize(p).ok();
    (place(input).is_some() && place(input) == place(target))
        || (real(input).is_some() && real(input) == real(target))
}

impl Outputs {
    /// Makes the folder `dir` ready for the outputs of the program `stem`: each file `stem` + one of
    /// `suffixes` of an earlier run is removed. An error, with nothing removed, when one of them is
    /// one of the `inputs`.
    pub fn begin(
        dir: &Path,
        stem: &OsStr,
        suffixes: &[&str],
        inputs: &[&Path],
    ) -> Result<Outputs, String> {
        fs::create_dir_all(dir).map_err(|e| at(dir, e))?;
        let out = Outputs {
            dir: dir.into(),
            stem: stem.into(),
            waiting: Vec::new(),
        };
        let targets: Vec<PathBuf> = suffixes.iter().map(|s| out.target(s)).collect();
        for target in &targets {
            if let Some(input) = inputs.iter().find(|i| same(target, i)) {
                return Err(tr!("outputs.is_input", path = input.display()));
            }
        }
        for target in &targets {
            match fs::remove_file(target) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(at(target, e)),
                _ => {}
            }
        }
        Ok(out)
    }

    fn target(&self, suffix: &str) -> PathBuf {
        let mut name = self.stem.clone();
        name.push(suffix);
        self.dir.join(name)
    }

    /// A new file, never one that is there or a link.
    fn temporary(&self) -> Result<(PathBuf, File), String> {
        let mut n = 0;
        loop {
            let name = format!(".nc2sc-{}-{n}.tmp", std::process::id());
            let path = self.dir.join(name);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((path, file)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists && n < TRIES => n += 1,
                Err(e) => return Err(at(&path, e)),
            }
        }
    }

    /// Writes one file; it gets its name in [`Outputs::finish`].
    pub fn add(&mut self, suffix: &str, bytes: &[u8]) -> Result<(), String> {
        let target = self.target(suffix);
        let (path, mut file) = self.temporary()?;
        self.waiting.push((path, target.clone()));
        file.write_all(bytes).map_err(|e| at(&target, e))
    }

    /// Gives the files their names, in the order in which they were added: the report comes last.
    pub fn finish(mut self) -> Result<(), String> {
        while !self.waiting.is_empty() {
            let (path, target) = &self.waiting[0];
            fs::rename(path, target).map_err(|e| at(target, e))?;
            self.waiting.remove(0);
        }
        Ok(())
    }
}

/// What did not get its name goes: the run failed.
impl Drop for Outputs {
    fn drop(&mut self) {
        for (path, _) in &self.waiting {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nc2sc-outputs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let all = fs::read_dir(dir).unwrap();
        let mut all: Vec<_> = all
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }

    #[test]
    fn the_files_of_the_last_run_go_first_and_new_ones_come_together() {
        let dir = folder("order");
        for old in ["p.a", "p.b", "p.other", "q.a"] {
            fs::write(dir.join(old), "old").unwrap();
        }
        let begin = || Outputs::begin(&dir, OsStr::new("p"), &[".a", ".b"], &[]).unwrap();
        let mut out = begin();
        assert_eq!(names(&dir), ["p.other", "q.a"]);
        out.add(".a", b"new").unwrap();
        assert!(!dir.join("p.a").exists());
        // The run ends before its last file: nothing is left of it.
        drop(out);
        assert_eq!(names(&dir), ["p.other", "q.a"]);
        let mut out = begin();
        out.add(".a", b"new").unwrap();
        out.add(".b", b"new").unwrap();
        out.finish().unwrap();
        assert_eq!(names(&dir), ["p.a", "p.b", "p.other", "q.a"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_input_is_never_the_target() {
        let dir = folder("input");
        let input = dir.join("p.a");
        fs::write(&input, "input").unwrap();
        fs::write(dir.join("p.b"), "old").unwrap();
        // The same folder, said in another way.
        let again = dir.join(".").join("p.a");
        let e = Outputs::begin(&dir, OsStr::new("p"), &[".b", ".a"], &[&again]).unwrap_err();
        assert!(e.contains("p.a"), "{e}");
        assert_eq!(names(&dir), ["p.a", "p.b"]);
        assert_eq!(fs::read_to_string(&input).unwrap(), "input");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_replaced_and_its_target_stays() {
        let dir = folder("link");
        let kept = dir.join("kept.txt");
        fs::write(&kept, "kept").unwrap();
        let mut out = Outputs::begin(&dir, OsStr::new("p"), &[".a"], &[]).unwrap();
        // Also a link that comes while the program runs.
        std::os::unix::fs::symlink(&kept, dir.join("p.a")).unwrap();
        out.add(".a", b"new").unwrap();
        out.finish().unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), "kept");
        assert_eq!(fs::read_to_string(dir.join("p.a")).unwrap(), "new");
        assert!(fs::symlink_metadata(dir.join("p.a")).unwrap().is_file());
        fs::remove_dir_all(&dir).unwrap();
    }
}
