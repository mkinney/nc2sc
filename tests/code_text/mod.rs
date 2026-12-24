//! Reads the string literals of this repository's Rust code, for tests/catalog.rs (#33).
//! Provenance: our own code, after the idea of CamCraftLabs `crates/plugin-panel/tests/code_text`.

use std::path::{Path, PathBuf};

/// A string literal: its line, where it starts and ends in the source, and what is between the
/// quotes, as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Literal<'a> {
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub said: &'a str,
}

/// The code of the five crates, without tests and without the catalogs: name and source.
pub fn sources(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut dirs: Vec<PathBuf> = ["src", "convert/src", "plugin/src", "sheet/src", "web/src"]
        .map(|d| root.join(d))
        .into();
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().to_str().unwrap();
            let name = name.replace('\\', "/");
            if path.is_dir() {
                if name != "src/catalog/en" {
                    dirs.push(path);
                }
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
                let source = std::fs::read_to_string(&path).unwrap();
                let code = source.split("#[cfg(test)]\nmod tests {").next();
                out.push((name, code.unwrap().to_string()));
            }
        }
    }
    out.sort();
    out
}

/// The string literals of `source` outside comments.
pub fn literals(source: &str) -> Vec<Literal<'_>> {
    let b = source.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    let word = |i: usize| b[i].is_ascii_alphanumeric() || b[i] == b'_';
    while i < b.len() {
        let rest = &source.as_bytes()[i..];
        if rest.starts_with(b"//") {
            i += rest.iter().position(|c| *c == b'\n').unwrap_or(rest.len());
        } else if rest.starts_with(b"/*") {
            let end = source[i..].find("*/").expect("the comment ends");
            i += end + 2;
        } else if b[i] == b'\'' {
            // A character, or a lifetime.
            i += match rest {
                [_, b'\\', _, more @ ..] => {
                    3 + more.iter().position(|c| *c == b'\'').expect("a char ends") + 1
                }
                _ => {
                    let c = source[i + 1..].chars().next().map_or(1, char::len_utf8);
                    if rest.get(1 + c) == Some(&b'\'') {
                        c + 2
                    } else {
                        1
                    }
                }
            };
        } else if b[i] == b'r' && (i == 0 || !word(i - 1)) && raw_hashes(rest).is_some() {
            let hashes = raw_hashes(rest).unwrap_or(0);
            let from = i + hashes + 2;
            let close = format!("\"{}", "#".repeat(hashes));
            let to = from + source[from..].find(&close).expect("the raw string ends");
            out.push(literal(source, i, to + close.len(), from, to));
            i = to + close.len();
        } else if b[i] == b'"' {
            let mut to = i + 1;
            while b[to] != b'"' {
                to += if b[to] == b'\\' { 2 } else { 1 };
            }
            out.push(literal(source, i, to + 1, i + 1, to));
            i = to + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// The number of `#` of a raw string that starts here.
fn raw_hashes(rest: &[u8]) -> Option<usize> {
    let n = rest[1..].iter().take_while(|c| **c == b'#').count();
    (rest.get(1 + n) == Some(&b'"')).then_some(n)
}

fn literal(source: &str, start: usize, end: usize, from: usize, to: usize) -> Literal<'_> {
    Literal {
        line: source[..start].matches('\n').count() + 1,
        start,
        end,
        said: &source[from..to],
    }
}

/// Whether a literal holds words for a reader: two or more letters together and a space, or a
/// capital and a small letter at its start. What is between `{` and `}` does not count.
pub fn reads_as_text(said: &str) -> bool {
    let (mut bare, mut depth) = (String::new(), 0);
    let mut chars = said.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if depth == 0 && chars.peek() == Some(&'{') => drop(chars.next()),
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 => bare.push(c),
            _ => {}
        }
    }
    let c: Vec<char> = bare.chars().collect();
    let word = c.windows(2).any(|w| w.iter().all(|c| c.is_alphabetic()));
    let title = c.len() > 1 && c[0].is_uppercase() && c[1].is_lowercase();
    title || (word && bare.contains(' '))
}

/// The names of the arguments that follow in a macro call, from just after the literal at its
/// start: `tr!("id", a = 1, b = f(x, y))` gives `a` and `b`.
pub fn named_arguments(rest: &str) -> Vec<String> {
    let inside = literals(rest);
    let (mut depth, mut fields, mut i) = (0, vec![String::new()], 0);
    while i < rest.len() {
        if let Some(l) = inside.iter().find(|l| l.start == i) {
            i = l.end;
            continue;
        }
        let c = rest[i..].chars().next().unwrap();
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => fields.push(String::new()),
            _ if depth == 0 => fields.last_mut().unwrap().push(c),
            _ => {}
        }
        i += c.len_utf8();
    }
    let names = fields.iter().filter_map(|f| f.split_once('='));
    names.map(|(name, _)| name.trim().to_string()).collect()
}
