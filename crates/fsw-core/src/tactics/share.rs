//! Share codes: a tactic or a custom role as one line of text that can be
//! copied, pasted into a message and pasted back into another game. The
//! JSON is packed (LZW) and written in URL-safe base64 with a short
//! checksum, so a mistyped code is caught. Nothing goes online.

use serde::{de::DeserializeOwned, Serialize};

const PREFIX: &str = "FSW";
const VERSION: u8 = 1;

/// What a share code holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Tactic,
    Role,
}

impl Kind {
    fn tag(self) -> &'static str {
        match self {
            Kind::Tactic => "T",
            Kind::Role => "R",
        }
    }
    fn from_tag(t: &str) -> Option<Kind> {
        match t {
            "T" => Some(Kind::Tactic),
            "R" => Some(Kind::Role),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Tactic => "tactic",
            Kind::Role => "custom role",
        }
    }
}

/// Writes a value as a share code.
pub fn encode<T: Serialize>(kind: Kind, value: &T) -> Result<String, String> {
    let json = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    let packed = lzw_pack(&json);
    let body = b64_encode(&packed);
    Ok(format!("{PREFIX}{}{VERSION}-{body}-{}", kind.tag(), check(&body)))
}

/// What kind of thing a code holds, without reading it.
pub fn kind_of(code: &str) -> Option<Kind> {
    let code = code.trim();
    let head = code.split('-').next()?;
    let rest = head.strip_prefix(PREFIX)?;
    Kind::from_tag(&rest[..1.min(rest.len())])
}

/// Reads a share code back. Spaces and line breaks inside the code (from
/// pasting it out of a message) are ignored.
pub fn decode<T: DeserializeOwned>(code: &str, kind: Kind) -> Result<T, String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let mut parts = code.split('-');
    let (Some(head), Some(body), Some(sum), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err("That is not a share code. A code starts with FSW and has two dashes.".into());
    };
    let found = kind_of(head).ok_or("That is not a share code. A code starts with FSW and has two dashes.")?;
    if found != kind {
        return Err(format!("That code holds a {}, not a {}.", found.label(), kind.label()));
    }
    if !head.ends_with(&VERSION.to_string()) {
        return Err("That code comes from a newer version of the game.".into());
    }
    if check(body) != sum {
        return Err("The code is not complete or has a typing mistake: copy it again.".into());
    }
    let packed = b64_decode(body).ok_or("The code has characters a share code never uses.")?;
    let json = lzw_unpack(&packed).ok_or("The code could not be unpacked: copy it again.")?;
    serde_json::from_slice(&json).map_err(|e| format!("The code could not be read: {e}"))
}

fn check(body: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in body.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{:04X}", h & 0xFFFF)
}

// ------------------------------------------------------------ LZW

const MAX_CODES: u32 = 1 << 16;

fn width(k: usize) -> u32 {
    // Codes before the k-th one: 256 + k entries exist, the largest is 255 + k.
    let max = (255 + k as u32).min(MAX_CODES - 1);
    32 - max.leading_zeros()
}

struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, v: u32, w: u32) {
        self.acc |= u64::from(v) << self.n;
        self.n += w;
        while self.n >= 8 {
            self.out.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    fn done(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.acc & 0xFF) as u8);
        }
        self.out
    }
}

fn lzw_pack(data: &[u8]) -> Vec<u8> {
    use std::collections::HashMap;
    let mut dict: HashMap<(u32, u8), u32> = HashMap::new();
    let mut next = 256u32;
    let mut bits = Bits { out: Vec::new(), acc: 0, n: 0 };
    // The length first, so trailing padding bits are never read as a code.
    bits.put(data.len() as u32 & 0xFFFF, 16);
    bits.put((data.len() as u32) >> 16, 16);
    let mut k = 0usize;
    let mut it = data.iter();
    let Some(&first) = it.next() else { return bits.done() };
    let mut w = u32::from(first);
    for &c in it {
        if let Some(&code) = dict.get(&(w, c)) {
            w = code;
        } else {
            bits.put(w, width(k));
            k += 1;
            if next < MAX_CODES {
                dict.insert((w, c), next);
                next += 1;
            }
            w = u32::from(c);
        }
    }
    bits.put(w, width(k));
    bits.done()
}

fn lzw_unpack(data: &[u8]) -> Option<Vec<u8>> {
    let mut pos = 0usize;
    let mut acc: u64 = 0;
    let mut n = 0u32;
    let mut take = |w: u32| -> Option<u32> {
        while n < w {
            let b = *data.get(pos)?;
            pos += 1;
            acc |= u64::from(b) << n;
            n += 8;
        }
        let v = (acc & ((1u64 << w) - 1)) as u32;
        acc >>= w;
        n -= w;
        Some(v)
    };
    let len = (take(16)? | (take(16)? << 16)) as usize;
    let mut out: Vec<u8> = Vec::with_capacity(len);
    if len == 0 {
        return Some(out);
    }
    let mut dict: Vec<Vec<u8>> = (0..256u32).map(|b| vec![b as u8]).collect();
    let mut k = 0usize;
    let first = take(width(k))?;
    k += 1;
    let mut prev = dict.get(first as usize)?.clone();
    out.extend_from_slice(&prev);
    while out.len() < len {
        let code = take(width(k))? as usize;
        k += 1;
        let entry = if code < dict.len() {
            dict[code].clone()
        } else if code == dict.len() {
            let mut e = prev.clone();
            e.push(prev[0]);
            e
        } else {
            return None;
        };
        out.extend_from_slice(&entry);
        if (dict.len() as u32) < MAX_CODES {
            let mut e = prev;
            e.push(entry[0]);
            dict.push(e);
        }
        prev = entry;
    }
    out.truncate(len);
    Some(out)
}

// ------------------------------------------------------------ base64 (URL-safe)

const ALPHA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let v = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let n = chunk.len() + 1;
        for i in 0..n {
            out.push(ALPHA[((v >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let idx = |c: u8| ALPHA.iter().position(|&a| a == c).map(|p| p as u32);
    for chunk in s.as_bytes().chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let mut v = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            v |= idx(c)? << (18 - 6 * i);
        }
        out.push((v >> 16) as u8);
        if chunk.len() > 2 {
            out.push((v >> 8 & 0xFF) as u8);
        }
        if chunk.len() > 3 {
            out.push((v & 0xFF) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tactics::{styles, Tactic};

    #[test]
    fn codes_round_trip_and_catch_mistakes() {
        for s in styles::styles() {
            let t = s.tactic.clone();
            let code = encode(Kind::Tactic, &t).unwrap();
            assert!(code.starts_with("FSWT1-"));
            let back: Tactic = decode(&code, Kind::Tactic).unwrap();
            assert_eq!(back, t);
            // Packed well below the raw JSON.
            assert!(code.len() < serde_json::to_string(&t).unwrap().len(), "{}", s.name);
            // A line break from a chat window is fine; a typo is caught.
            let broken = format!("{}\n{}", &code[..20], &code[20..]);
            assert_eq!(decode::<Tactic>(&broken, Kind::Tactic).unwrap(), t);
            let mut typo = code.clone().into_bytes();
            let i = typo.len() / 2;
            typo[i] = if typo[i] == b'A' { b'B' } else { b'A' };
            assert!(decode::<Tactic>(&String::from_utf8(typo).unwrap(), Kind::Tactic).is_err());
            assert!(decode::<Tactic>(&code, Kind::Role).is_err());
        }
        for text in ["", "a", "abababababababab", "the quick brown fox jumps over the lazy dog"] {
            assert_eq!(lzw_unpack(&lzw_pack(text.as_bytes())).unwrap(), text.as_bytes());
        }
        let big: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        assert_eq!(lzw_unpack(&lzw_pack(&big)).unwrap(), big);
        assert_eq!(kind_of("FSWR1-abc-0000"), Some(Kind::Role));
    }
}
