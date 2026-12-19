//! A small PNG writer, so that the pictures need no new dependency: one zlib block with the fixed
//! Huffman codes and a short match search. Provenance: our own code for the public formats (PNG:
//! W3C Recommendation; zlib: RFC 1950; deflate: RFC 1951).

use gcode_sim::zip::crc32;

/// Bits, lowest first, as deflate packs them.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= u64::from(v) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    /// A Huffman code goes in with its highest bit first.
    fn code(&mut self, v: u32, n: u32) {
        self.put(v.reverse_bits() >> (32 - n), n);
    }

    /// A literal or length symbol in the fixed code (RFC 1951, 3.2.6).
    fn symbol(&mut self, s: u32) {
        match s {
            0..=143 => self.code(0x30 + s, 8),
            144..=255 => self.code(0x190 + s - 144, 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(0xC0 + s - 280, 8),
        }
    }

    /// A match: its length (3 to 258) and distance (1 to 32768).
    fn copy(&mut self, len: u32, dist: u32) {
        if len == 258 {
            self.symbol(285);
        } else {
            let (group, extra) = split(len - 3, 4);
            self.symbol(257 + group);
            self.put((len - 3) & ((1 << extra) - 1), extra);
        }
        let (group, extra) = split(dist - 1, 2);
        self.code(group, 5);
        self.put((dist - 1) & ((1 << extra) - 1), extra);
    }
}

/// The code group of `v` and its number of extra bits; each power of two holds `per` groups.
fn split(v: u32, per: u32) -> (u32, u32) {
    if v < 2 * per {
        return (v, 0);
    }
    let extra = 31 - v.leading_zeros() - per.trailing_zeros();
    (extra * per + (v >> extra), extra)
}

fn deflate(data: &[u8]) -> Vec<u8> {
    const HASH: usize = 1 << 15;
    let hash = |p: usize| {
        let v = u32::from_le_bytes([data[p], data[p + 1], data[p + 2], 0]);
        (v.wrapping_mul(0x9E37_79B1) >> 17) as usize % HASH
    };
    let mut head = vec![usize::MAX; HASH];
    let mut b = Bits::default();
    b.put(1, 1); // the last block
    b.put(1, 2); // fixed codes
    let mut p = 0;
    while p < data.len() {
        let mut best = 0;
        let mut from = 0;
        if p + 3 <= data.len() {
            let h = hash(p);
            let q = std::mem::replace(&mut head[h], p);
            if q != usize::MAX && p - q <= 32_768 {
                let max = (data.len() - p).min(258);
                best = (0..max).take_while(|&k| data[q + k] == data[p + k]).count();
                from = q;
            }
        }
        if best >= 3 {
            b.copy(best as u32, (p - from) as u32);
            p += best;
        } else {
            b.symbol(u32::from(data[p]));
            p += 1;
        }
    }
    b.symbol(256);
    b.put(0, 7); // fill the last byte
    b.out
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

/// An 8-bit RGB picture, `w` pixels wide, rows from the top.
pub fn encode(w: usize, rgb: &[[u8; 3]]) -> Vec<u8> {
    let h = rgb.len() / w;
    let mut raw = Vec::with_capacity(rgb.len() * 3 + h);
    for row in rgb.chunks_exact(w) {
        raw.push(1); // each byte minus the one a pixel to the left
        let mut last = [0u8; 3];
        for px in row {
            raw.extend((0..3).map(|k| px[k].wrapping_sub(last[k])));
            last = *px;
        }
    }
    let mut z = vec![0x78, 0x01];
    z.extend(deflate(&raw));
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut head = Vec::new();
    head.extend_from_slice(&(w as u32).to_be_bytes());
    head.extend_from_slice(&(h as u32).to_be_bytes());
    head.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
