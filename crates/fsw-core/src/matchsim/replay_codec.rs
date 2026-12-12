//! R1 transport for JSON and saved matches. After a little-endian u32 sample
//! count, each low-first nibble is a delta from the same field one frame
//! earlier (-7..7 biased by 7). 15 escapes to the full little-endian value.
//! The predictor resets for each chunk. Older number arrays still load.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{de::Error, Deserialize, Deserializer, Serializer};

fn pack<T: Copy + Into<i32>>(values: &[T], stride: usize) -> String {
    let mut bytes = Vec::with_capacity(4 + values.len() / 2);
    bytes.extend_from_slice(&(values.len() as u32).to_le_bytes());
    let mut high = false;
    let mut emit = |v: u8| {
        if high {
            *bytes.last_mut().unwrap() |= v << 4;
        } else {
            bytes.push(v & 15);
        }
        high = !high;
    };
    for (i, &v) in values.iter().enumerate() {
        let prev = if i < stride { 0 } else { values[i - stride].into() };
        let delta = v.into() - prev;
        if (-7..=7).contains(&delta) {
            emit((delta + 7) as u8);
        } else {
            emit(15);
            for byte in v.into().to_le_bytes().iter().take(size_of::<T>()) {
                emit(*byte);
                emit(*byte >> 4);
            }
        }
    }
    let mut out = String::from("R1:");
    STANDARD.encode_string(bytes, &mut out);
    out
}

fn unpack<T: Copy + Into<i32> + TryFrom<i32>>(s: &str, stride: usize) -> Result<Vec<T>, &'static str> {
    let bytes = STANDARD.decode(s.strip_prefix("R1:").ok_or("unknown replay format")?).map_err(|_| "invalid replay base64")?;
    let n = u32::from_le_bytes(bytes.get(..4).ok_or("missing replay header")?.try_into().unwrap()) as usize;
    if n > (bytes.len() - 4) * 2 {
        return Err("invalid replay length");
    }
    let mut out: Vec<T> = Vec::with_capacity(n);
    let mut pos = 8;
    let mut read = || {
        let b = bytes.get(pos / 2).ok_or("truncated replay sample")?;
        pos += 1;
        Ok::<_, &'static str>(if pos % 2 == 1 { b & 15 } else { b >> 4 })
    };
    for i in 0..n {
        let code = read()?;
        let val = if code == 15 {
            let lo = read()? | read()? << 4;
            if size_of::<T>() == 1 {
                i32::from(lo)
            } else {
                i32::from(i16::from_le_bytes([lo, read()? | read()? << 4]))
            }
        } else {
            let prev = if i < stride { 0 } else { out[i - stride].into() };
            prev + i32::from(code) - 7
        };
        out.push(T::try_from(val).map_err(|_| "replay sample overflow")?);
    }
    if pos.div_ceil(2) != bytes.len() {
        return Err("extra replay data");
    }
    Ok(out)
}

macro_rules! stream {
    ($name:ident, $ty:ty, $width:expr) => {
        pub mod $name {
            use super::*;
            pub fn serialize<S: Serializer>(v: &[$ty], s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(&pack(v, $width))
            }
            pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<$ty>, D::Error> {
                #[derive(Deserialize)]
                #[serde(untagged)]
                enum Input {
                    Packed(String),
                    Legacy(Vec<$ty>),
                }
                match Input::deserialize(d)? {
                    Input::Packed(s) => unpack(&s, $width).map_err(D::Error::custom),
                    Input::Legacy(v) => Ok(v),
                }
            }
        }
    };
}

stream!(positions, i16, 47);
stream!(motion, u8, crate::matchsim::presentation::MOTION_STRIDE);
stream!(possession, u8, 1);
stream!(condition, u8, crate::matchsim::presentation::CONDITION_STRIDE);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matchsim::Replay;

    #[test]
    fn compact_replay_preserves_legacy_arrays_and_sentinels() {
        let raw = r#"{"fps":10,"pitch_length":105,"pitch_width":68,"frames":[-1,0,32767,-32768,42],"frame_len":47,"slot_players":[]}"#;
        let replay: Replay = serde_json::from_str(raw).unwrap();
        assert!(replay.motion.is_empty());
        // Shared fixtures in presentation.test.ts pin the cross-language format.
        assert_eq!(pack(&replay.frames, 47), "R1:BQAAAHb///cAgK8CAA==");
        let json = serde_json::to_string(&replay).unwrap();
        assert_eq!(replay, serde_json::from_str(&json).unwrap());
        let motion = [0u8, 255, 128, 127, 7, 1, 8, 255, 0];
        assert_eq!(pack(&motion, 3), "R1:CQAAAPf/D/h/f/ABj/D/Bg==");
        assert_eq!(unpack::<u8>(&pack(&motion, 3), 3).unwrap(), motion);
        assert!(unpack::<i16>("R1:AQAAAA8=", 47).is_err());
        assert!(unpack::<i16>("R1://///w==", 47).is_err());
    }
}
