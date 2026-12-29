//! AV1 through the same Media Foundation path. Hardware encoding only, and
//! only for viewers that proved they can decode it.
use super::*;
use std::sync::OnceLock;

const SEQUENCE: u8 = 1;
const FRAME_HEADER: u8 = 3;
const FRAME: u8 = 6;

/// Iterates (type, whole unit, payload). Stops at the first malformed unit.
fn units(data: &[u8]) -> impl Iterator<Item = (u8, &[u8], &[u8])> {
    let mut rest = data;
    std::iter::from_fn(move || {
        let head = *rest.first()?;
        let mut at = 1 + usize::from(head & 4 != 0);
        let size = if head & 2 != 0 {
            let mut size = 0usize;
            for i in 0..5 {
                let byte = *rest.get(at)?;
                at += 1;
                size |= usize::from(byte & 127) << (7 * i);
                if byte & 128 == 0 {
                    break;
                }
            }
            size
        } else {
            rest.len().checked_sub(at)?
        };
        let end = at.checked_add(size)?;
        let (unit, payload) = (rest.get(..end)?, rest.get(at..end)?);
        rest = &rest[end..];
        Some((head >> 3 & 15, unit, payload))
    })
}

pub(super) fn is_key(data: &[u8]) -> bool {
    units(data)
        .find(|(kind, ..)| matches!(*kind, FRAME_HEADER | FRAME))
        // show_existing_frame = 0, frame_type = KEY_FRAME
        .is_some_and(|(_, _, p)| p.first().is_some_and(|b| b >> 5 == 0))
}

/// Constant-rate drivers fill short frames with padding units (type 15).
pub(super) fn without_padding(data: &[u8]) -> Vec<u8> {
    let mut used = 0;
    let mut out = Vec::with_capacity(data.len());
    for (kind, unit, _) in units(data) {
        used += unit.len();
        if kind != 15 {
            out.extend_from_slice(unit);
        }
    }
    // Leave anything unexpected exactly as encoded.
    if used == data.len() {
        out
    } else {
        data.to_vec()
    }
}

/// New viewers start at a keyframe and need the sequence header with it.
pub(super) fn prepare_key(data: &mut Vec<u8>, header: &mut Vec<u8>) -> bool {
    if let Some((_, unit, _)) = units(data).find(|u| u.0 == SEQUENCE) {
        *header = unit.to_vec();
        return true;
    }
    if header.is_empty() {
        return false;
    }
    // Keep a leading temporal delimiter (type 2) as the first unit.
    let at = units(data)
        .next()
        .filter(|u| u.0 == 2)
        .map_or(0, |u| u.1.len());
    data.splice(at..at, header.iter().copied());
    true
}

/// The Windows decoder is an optional Store component. Ask once per process.
pub(crate) fn can_decode() -> bool {
    static ANSWER: OnceLock<bool> = OnceLock::new();
    *ANSWER.get_or_init(|| {
        // Its own thread, so COM is balanced whatever the caller uses.
        std::thread::spawn(|| {
            let format = Format {
                w: 1280,
                h: 720,
                fps: 30,
                mbps: 4,
            };
            Media::start().is_ok_and(|_media| Codec::decoder_of(format, Kind::Av1).is_ok())
        })
        .join()
        .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframes_are_found_and_carry_their_header() {
        let delimiter = [0x12, 0];
        let sequence = [0x0a, 2, 7, 7];
        let key = [0x32, 2, 0x10, 1];
        let inter = [0x32, 2, 0x30, 1];
        let mut first = [&delimiter[..], &sequence, &key].concat();
        let mut header = Vec::new();
        assert!(is_key(&first) && prepare_key(&mut first, &mut header));
        let mut later = [&delimiter[..], &key].concat();
        assert!(prepare_key(&mut later, &mut header));
        assert_eq!(later, first);
        assert!(!is_key(&[&delimiter[..], &inter].concat()));
        let padded = [&later[..], &[0x7a, 3, 0, 0, 0]].concat();
        assert_eq!(without_padding(&padded), later);
        for broken in [&[][..], &[0x32], &[0x32, 200], &[0x32, 0xff, 0xff]] {
            assert!(!is_key(broken));
        }
    }
}
