//! The WebAssembly interface: plain exported functions and one shared buffer each way, so there is
//! no wasm-bindgen. It follows nc-lint web (CamCraftLabs `crates/nclint-web`, Apache-2.0).
//!
//! JavaScript calls `nc2sc_input_buffer(n)` for the address of `n` bytes (null when `n` is over the
//! limit), writes there the file name, the options (JSON) and the program, one after the other,
//! and calls `nc2sc_convert` with their lengths. That returns the length of a JSON report, read at
//! `nc2sc_output_ptr()`. After a report with `"ok": true`, `nc2sc_output(kind)` makes one of the
//! results and returns its length. `nc2sc_about()` gives the limits and the version without a program,
//! and `nc2sc_language()` takes the tag of the language of the texts from the input area. The prefix
//! keeps the names apart from those of other crates with such an interface.

use std::cell::RefCell;

use gcode_sim::catalog::{set_language, t, tr};
use gcode_sim::moves::Moves;
use nc2sc_convert::limits::{MAX_CELLS, MAX_MOVES, MAX_PROGRAM_BYTES};
use nc2sc_convert::options::{self, CONTROLS};
use nc2sc_convert::{Cut, MemoryHost, cut_with_moves};
use serde_json::{Value, json};

use crate::view;

/// The largest input: the largest program, and 64 KiB for the name and the options.
pub const MAX_INPUT_BYTES: usize = MAX_PROGRAM_BYTES + (64 << 10);

/// What `nc2sc_output` makes: the vertices of the part, those of the toolpath, the STL file and the
/// SolidCraft design file.
pub const PART: u32 = 0;
pub const PATH: u32 = 1;
pub const STL: u32 = 2;
pub const DESIGN: u32 = 3;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static CUT: RefCell<Option<Done>> = const { RefCell::new(None) };
}

/// The last conversion. The vertices of its path are made with it: a long program is read again for its
/// moves, and its text is not kept (#221).
struct Done {
    cut: Cut,
    path: Vec<u8>,
    feed_vertices: usize,
}

fn set_output(bytes: Vec<u8>) -> usize {
    let len = bytes.len();
    OUTPUT.with(|o| *o.borrow_mut() = bytes);
    len
}

fn fail(error: impl ToString) -> Value {
    json!({"ok": false, "error": error.to_string()})
}

/// Makes the input area `len` bytes long and returns its address, or null over the limit.
#[unsafe(no_mangle)]
pub extern "C" fn nc2sc_input_buffer(len: usize) -> *const u8 {
    INPUT.with(|b| {
        let mut b = b.borrow_mut();
        b.clear();
        if len > MAX_INPUT_BYTES {
            return std::ptr::null();
        }
        b.resize(len, 0);
        b.as_ptr()
    })
}

/// The address of the last output.
#[unsafe(no_mangle)]
pub extern "C" fn nc2sc_output_ptr() -> *const u8 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}

/// Takes the texts from now on in the language whose tag (`de`) is in the input area; a language with
/// no catalog is English.
#[unsafe(no_mangle)]
pub extern "C" fn nc2sc_language() {
    let tag = INPUT.with(|b| std::mem::take(&mut *b.borrow_mut()));
    set_language(&String::from_utf8_lossy(&tag));
}

/// What the converter does not do, its limits and its controls, as JSON. Returns the length.
#[unsafe(no_mangle)]
pub extern "C" fn nc2sc_about() -> usize {
    let about = json!({
        "version": nc2sc_convert::cut::VERSION,
        "commit": option_env!("NC2SC_COMMIT").unwrap_or("unknown"),
        "controls": CONTROLS,
        "limits": gcode_sim::limits_text(),
        "max_program_bytes": MAX_PROGRAM_BYTES,
        "max_moves": MAX_MOVES,
        "max_cells": MAX_CELLS,
    });
    set_output(about.to_string().into_bytes())
}

/// Converts the program in the input area: `name_len` bytes of file name, `options_len` bytes of
/// options, then `program_len` bytes of program. Returns the length of the JSON report.
#[unsafe(no_mangle)]
pub extern "C" fn nc2sc_convert(name_len: usize, options_len: usize, program_len: usize) -> usize {
    CUT.with(|c| *c.borrow_mut() = None);
    let input = INPUT.with(|b| std::mem::take(&mut *b.borrow_mut()));
    let report = match run(&input, name_len, options_len, program_len) {
        Ok(done) => {
            let report = json!({
                "ok": true,
                "report": done.cut.report,
                "feed_vertices": done.feed_vertices,
            });
            CUT.with(|c| *c.borrow_mut() = Some(done));
            report
        }
        Err(e) => fail(e),
    };
    set_output(report.to_string().into_bytes())
}

fn run(input: &[u8], name: usize, options: usize, program: usize) -> Result<Done, String> {
    let sizes = t("web.abi.input_not_size_announced");
    let (head, rest) = input.split_at_checked(name).ok_or(sizes)?;
    let (middle, rest) = rest.split_at_checked(options).ok_or(sizes)?;
    if rest.len() != program {
        return Err(sizes.into());
    }
    let name = String::from_utf8_lossy(head);
    let params: Value =
        serde_json::from_slice(middle).map_err(|e| tr!("web.abi.options_not_json", error = e))?;
    let opts = options::parse(&params).map_err(|e| e.to_string())?;
    // Old programs have comments in other encodings; only the comments can be affected.
    let text = String::from_utf8_lossy(rest);
    let made = cut_with_moves(&text, &name, &opts, &mut MemoryHost::default());
    let (cut, moves) = made.map_err(|e| e.to_string())?;
    let (path, feed_vertices) = view::path(&Moves::Again(&moves), cut.dexel.top);
    Ok(Done {
        cut,
        path,
        feed_vertices,
    })
}

/// Makes the output `kind` of the last conversion. Returns its length, 0 when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn nc2sc_output(kind: u32) -> usize {
    let bytes = CUT.with(|c| {
        let c = c.borrow();
        let done = c.as_ref()?;
        let cut = &done.cut;
        match kind {
            PART => Some(view::part(cut)),
            PATH => Some(done.path.clone()),
            STL => Some(cut.stl()),
            DESIGN => {
                let mut host = MemoryHost::default();
                cut.write_design(&mut host).ok().map(|_| host.design)
            }
            _ => None,
        }
    });
    set_output(bytes.unwrap_or_default())
}
