//! Odin's export string: base64 of gzipped JSON. Written out here because a
//! crate would make the launcher ask before compiling the mod.

/// No waypoint pack is anywhere near this big.
const LIMIT: usize = 8 << 20;

pub fn unpack(text: &str) -> Option<String> {
    let data = base64(text)?;
    if data.len() < 18 || data[..3] != [0x1f, 0x8b, 8] {
        return None;
    }
    // Optional header fields: extra data, file name, comment, checksum.
    let flags = data[3];
    let mut at = 10;
    if flags & 4 != 0 {
        at += 2 + usize::from(u16::from_le_bytes([data[10], data[11]]));
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            at += data.get(at..)?.iter().position(|&b| b == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    let out = inflate(Bits { data: data.get(at..)?, at: 0 })?;
    // The file ends with the unpacked length, which catches a cut off paste.
    let size = u32::from_le_bytes(data[data.len() - 4..].try_into().ok()?);
    (size as usize == out.len()).then(|| String::from_utf8(out).ok())?
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let (mut out, mut held, mut bits) = (Vec::new(), 0u32, 0);
    for c in text.trim_end_matches(|c: char| c == '=' || c.is_whitespace()).bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ if c.is_ascii_whitespace() => continue,
            _ => return None,
        };
        held = (held << 6 | u32::from(value)) & 0xFFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Some(out)
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: u32) -> Option<u32> {
        let mut value = 0;
        for i in 0..count {
            value |= u32::from(self.data.get(self.at / 8)? >> (self.at % 8) & 1) << i;
            self.at += 1;
        }
        Some(value)
    }
}

/// A Huffman code: how many codes of each length, and their symbols in order.
struct Code {
    count: [i32; 16],
    symbols: Vec<u16>,
}

impl Code {
    fn new(lengths: &[u8]) -> Self {
        let mut count = [0; 16];
        let mut symbols = Vec::new();
        for length in 1..16 {
            for (symbol, _) in lengths.iter().enumerate().filter(|l| *l.1 == length) {
                count[usize::from(length)] += 1;
                symbols.push(symbol as u16);
            }
        }
        Self { count, symbols }
    }

    fn read(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for &count in &self.count[1..] {
            code |= bits.take(1)? as i32;
            if code - first < count {
                return self.symbols.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

/// Deflate, as in RFC 1951.
fn inflate(mut bits: Bits) -> Option<Vec<u8>> {
    const LENGTH: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const DISTANCE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let mut out = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        let kind = bits.take(2)?;
        if kind == 0 {
            // Stored bytes, starting on a whole byte.
            bits.at = bits.at.next_multiple_of(8);
            let length = bits.take(16)? as usize;
            bits.take(16)?;
            let start = bits.at / 8;
            out.extend_from_slice(bits.data.get(start..start + length)?);
            bits.at += length * 8;
        } else {
            let (literals, distances) = match kind {
                1 => {
                    let lengths: Vec<u8> = (0..288).map(|i| match i {
                        144..256 => 9,
                        256..280 => 7,
                        _ => 8,
                    }).collect();
                    (Code::new(&lengths), Code::new(&[5; 30]))
                }
                2 => {
                    let literals = bits.take(5)? as usize + 257;
                    let total = literals + bits.take(5)? as usize + 1;
                    let mut small = [0; 19];
                    for &i in ORDER.iter().take(bits.take(4)? as usize + 4) {
                        small[i] = bits.take(3)? as u8;
                    }
                    let small = Code::new(&small);
                    let mut lengths = Vec::new();
                    while lengths.len() < total {
                        let (length, times) = match small.read(&mut bits)? {
                            16 => (*lengths.last()?, 3 + bits.take(2)?),
                            17 => (0, 3 + bits.take(3)?),
                            18 => (0, 11 + bits.take(7)?),
                            length => (length as u8, 1),
                        };
                        lengths.extend(std::iter::repeat_n(length, times as usize));
                    }
                    (Code::new(lengths.get(..literals)?), Code::new(lengths.get(literals..total)?))
                }
                _ => return None,
            };
            loop {
                let symbol = usize::from(literals.read(&mut bits)?);
                if symbol == 256 {
                    break;
                }
                if symbol < 256 {
                    out.push(symbol as u8);
                } else {
                    let i = symbol - 257;
                    let extra = if i < 8 || i == 28 { 0 } else { i as u32 / 4 - 1 };
                    let length = usize::from(*LENGTH.get(i)?) + bits.take(extra)? as usize;
                    let d = usize::from(distances.read(&mut bits)?);
                    let extra = if d < 4 { 0 } else { d as u32 / 2 - 1 };
                    let back = usize::from(*DISTANCE.get(d)?) + bits.take(extra)? as usize;
                    let start = out.len().checked_sub(back)?;
                    for j in start..start + length {
                        out.push(out[j]);
                    }
                }
                if out.len() > LIMIT {
                    return None;
                }
            }
        }
        if out.len() > LIMIT {
            return None;
        }
        if last {
            return Some(out);
        }
    }
}
