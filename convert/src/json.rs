//! A JSON writer that hands its text to the host as it goes, in pieces of at most 1 MiB, so that
//! a large design is never held whole (#19). Provenance: our own code; JSON text (RFC 8259).

use std::fmt::Write as _;

use gcode_sim::catalog::tr;
use serde_json::Value;

use crate::limits::{FLUSH_BYTES, MAX_DESIGN_BYTES, WRITE_BYTES};
use crate::{Host, Refusal};

pub struct Writer<'h> {
    buf: String,
    host: &'h mut dyn Host,
    written: u64,
}

impl<'h> Writer<'h> {
    pub fn new(host: &'h mut dyn Host) -> Writer<'h> {
        Writer {
            buf: String::with_capacity(FLUSH_BYTES + 4096),
            host,
            written: 0,
        }
    }

    /// Text as it is (punctuation, keys).
    pub fn raw(&mut self, s: &str) -> Result<(), Refusal> {
        self.buf.push_str(s);
        self.maybe_flush()
    }

    /// A string, quoted and escaped.
    pub fn string(&mut self, s: &str) -> Result<(), Refusal> {
        let quoted = serde_json::to_string(s).map_err(|e| Refusal::Host(e.to_string()))?;
        self.raw(&quoted)
    }

    /// A JSON value (small ones: names, metadata).
    pub fn value(&mut self, v: &Value) -> Result<(), Refusal> {
        let text = serde_json::to_string(v).map_err(|e| Refusal::Host(e.to_string()))?;
        self.raw(&text)
    }

    /// A whole number.
    pub fn int(&mut self, v: u64) -> Result<(), Refusal> {
        let _ = write!(self.buf, "{v}");
        self.maybe_flush()
    }

    /// A length in mm to 0.0001 mm, without trailing zeros; a value that is not finite is 0.
    pub fn num(&mut self, v: f64) -> Result<(), Refusal> {
        push_num(&mut self.buf, v);
        self.maybe_flush()
    }

    /// The bytes handed over so far.
    pub fn written(&self) -> u64 {
        self.written + self.buf.len() as u64
    }

    pub fn progress(&mut self, fraction: f32, message: &str) {
        self.host.progress(fraction, message);
    }

    pub fn cancelled(&mut self) -> bool {
        self.host.cancelled()
    }

    fn maybe_flush(&mut self) -> Result<(), Refusal> {
        if self.buf.len() >= FLUSH_BYTES {
            self.flush()?;
        }
        Ok(())
    }

    /// Hands the text over, at most [`WRITE_BYTES`] a call.
    pub fn flush(&mut self) -> Result<(), Refusal> {
        if self.buf.is_empty() {
            return Ok(());
        }
        self.written += self.buf.len() as u64;
        if self.written > MAX_DESIGN_BYTES {
            return Err(Refusal::Unsupported(tr!(
                "convert.json.design_would_larger_solidcraft",
                max_design_bytes = MAX_DESIGN_BYTES >> 20
            )));
        }
        for piece in self.buf.as_bytes().chunks(WRITE_BYTES) {
            self.host.write(piece)?;
        }
        self.buf.clear();
        Ok(())
    }

    /// Hands over the rest; returns the design's size in bytes.
    pub fn finish(mut self) -> Result<u64, Refusal> {
        self.flush()?;
        Ok(self.written)
    }
}

/// Appends `v` to `out` with at most four decimals, trailing zeros removed (`-0` is `0`).
pub fn push_num(out: &mut String, v: f64) {
    if !v.is_finite() {
        out.push('0');
        return;
    }
    let start = out.len();
    let _ = write!(out, "{v:.4}");
    if out[start..].contains('.') {
        while out.ends_with('0') {
            out.pop();
        }
        if out.ends_with('.') {
            out.pop();
        }
    }
    if &out[start..] == "-0" {
        out.truncate(start);
        out.push('0');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(v: f64) -> String {
        let mut s = String::new();
        push_num(&mut s, v);
        s
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(-12.5), "-12.5");
        assert_eq!(num(0.00001), "0");
        assert_eq!(num(-0.00001), "0");
        assert_eq!(num(2.34567), "2.3457");
        assert_eq!(num(f64::NAN), "0");
        assert_eq!(num(100.0), "100");
    }

    #[test]
    fn writes_go_in_pieces_of_at_most_one_mib() {
        let mut host = crate::MemoryHost::default();
        let mut w = Writer::new(&mut host);
        let big = "x".repeat(3 * WRITE_BYTES + 5);
        w.raw(&big).unwrap();
        let n = w.finish().unwrap();
        assert_eq!(n, big.len() as u64);
        assert_eq!(host.design.len(), big.len());
        assert!(host.largest_write <= WRITE_BYTES);
    }
}
