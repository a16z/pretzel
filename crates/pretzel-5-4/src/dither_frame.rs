//! Bounded public dither framing for key generation, signing and verification.
//! Core parsing validates canonical coefficients separately; dither is deterministic from core pk.

pub const CORE_PUBLIC_KEY_BYTES: usize = crate::params::CORE_PK_BYTES;
pub const AUGMENTED_PUBLIC_KEY_BYTES: usize = CORE_PUBLIC_KEY_BYTES;
pub const PROFILE: &[u8; 14] = crate::direct_ntt_profile::PROFILE;
#[cfg(test)]
pub const DOMAIN: &[u8] = b"LILT-DITH-KEY-v1";
pub const EXPANSION_CANDIDATES: usize = 1536;
pub const DITHER_COEFFICIENTS: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    KeyLength,
    DitherExhausted,
}

/// Public setup/preparation only. Fixed prefix exhaustion rejects the key.
/// Each candidate uses low 13 bits of an independent little-endian u16.
#[cfg(test)]
pub fn expand(core: &[u8]) -> Result<[i32; DITHER_COEFFICIENTS], FrameError> {
    if core.len() != CORE_PUBLIC_KEY_BYTES {
        return Err(FrameError::KeyLength);
    }
    expand_bounded(PROFILE.as_slice(), core)
}

#[cfg(test)]
fn expansion_bytes(profile: &[u8], core: &[u8]) -> [u8; 2 * EXPANSION_CANDIDATES] {
    if profile == PROFILE.as_slice() {
        use sha3::{
            digest::{ExtendableOutput, Update, XofReader},
            Shake256,
        };
        let mut h = Shake256::default();
        for part in [profile, core] {
            h.update(&(part.len() as u64).to_le_bytes());
            h.update(part);
        }
        h.update(DOMAIN);
        let mut out = [0; 2 * EXPANSION_CANDIDATES];
        h.finalize_xof().read(&mut out);
        return out;
    }
    let mut sponge = crate::shake2::FastSponge::new();
    sponge.absorb(DOMAIN);
    sponge.part(profile);
    sponge.part(core);
    sponge.hash::<{ 2 * EXPANSION_CANDIDATES }>(&[])
}

#[cfg(test)]
fn decode_prefix(
    bytes: &[u8; 2 * EXPANSION_CANDIDATES],
) -> Result<[i32; DITHER_COEFFICIENTS], FrameError> {
    let mut out = [0i32; DITHER_COEFFICIENTS];
    let mut used = 0usize;
    for pair in bytes.chunks_exact(2) {
        let value = u16::from_le_bytes([pair[0], pair[1]]) & 8191;
        if value < 7681 && used < out.len() {
            out[used] = i32::from(value);
            used += 1;
        }
    }
    if used == out.len() {
        Ok(out)
    } else {
        Err(FrameError::DitherExhausted)
    }
}

#[cfg(test)]
fn decode_bounded(mut next: impl FnMut() -> u16) -> Result<[i32; DITHER_COEFFICIENTS], FrameError> {
    let mut out = [0i32; DITHER_COEFFICIENTS];
    let mut used = 0;
    for _ in 0..EXPANSION_CANDIDATES {
        let value = next() & 8191;
        if value < 7681 {
            out[used] = i32::from(value);
            used += 1;
            if used == out.len() {
                return Ok(out);
            }
        }
    }
    Err(FrameError::DitherExhausted)
}

#[cfg(test)]
fn decode_rate_buffered(
    mut fill: impl FnMut(&mut [u8]),
) -> Result<[i32; DITHER_COEFFICIENTS], FrameError> {
    let mut block = zeroize::Zeroizing::new([0u8; 136]);
    let mut pos = 0;
    let mut end = 0;
    let mut fetched = 0;
    decode_bounded(|| {
        if pos == end {
            end = (2 * EXPANSION_CANDIDATES - fetched).min(block.len());
            assert!(end >= 2);
            fill(&mut block[..end]);
            fetched += end;
            pos = 0;
        }
        let word = u16::from_le_bytes([block[pos], block[pos + 1]]);
        pos += 2;
        word
    })
}

#[cfg(test)]
fn expand_bounded(profile: &[u8], core: &[u8]) -> Result<[i32; DITHER_COEFFICIENTS], FrameError> {
    if profile == PROFILE.as_slice() {
        let mut out = [0; DITHER_COEFFICIENTS];
        crate::shake2::common_prefix::dither(core, &mut out)?;
        return Ok(out);
    }
    let mut sponge = crate::shake2::FastSponge::new();
    sponge.absorb(DOMAIN);
    sponge.part(profile);
    sponge.part(core);
    let mut reader = sponge.into_public_reader();
    decode_rate_buffered(|block| reader.fill_public(block))
}

pub(crate) fn expand_with_prefixes(
    pk: &[u8],
) -> Result<([i32; DITHER_COEFFICIENTS], [crate::shake2::FastSponge; 2]), FrameError> {
    #[cfg(all(test, target_os = "macos"))]
    if crate::timing_state::test_support::reject_prepared() {
        crate::timing_state::test_support::observe("dither-exhaustion-fault");
        decode_rate_buffered(|bytes| bytes.fill(0xff))?;
        unreachable!("an all-rejected dither tape cannot produce a row");
    }
    if pk.len() != AUGMENTED_PUBLIC_KEY_BYTES {
        return Err(FrameError::KeyLength);
    }
    let mut flat = [0; DITHER_COEFFICIENTS];
    let owners = crate::shake2::common_prefix::without_matrix(pk, &mut flat)?;
    Ok((flat, owners))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha3::{
        digest::{ExtendableOutput, Update, XofReader},
        Shake256,
    };

    #[test]
    fn prefix_accept_reject_and_no_word_overlap() {
        let zeros = [0u8; 2 * EXPANSION_CANDIDATES];
        assert_eq!(decode_prefix(&zeros).unwrap(), [0; DITHER_COEFFICIENTS]);
        let mut rejected = [255u8; 2 * EXPANSION_CANDIDATES];
        assert_eq!(decode_prefix(&rejected), Err(FrameError::DitherExhausted));
        for i in 0..DITHER_COEFFICIENTS {
            rejected[2 * i..2 * i + 2].copy_from_slice(&(i as u16).to_le_bytes());
        }
        let decoded = decode_prefix(&rejected).unwrap();
        for (i, value) in decoded.iter().enumerate() {
            assert_eq!(*value, i as i32);
        }
    }

    #[test]
    fn static_prefix_matches_independent_shake() {
        for case in 0..16u8 {
            let core: Vec<u8> = (0..CORE_PUBLIC_KEY_BYTES)
                .map(|i| match case {
                    0 => 0,
                    1 => 255,
                    _ => (i as u8).wrapping_mul(37).wrapping_add(case),
                })
                .collect();
            let mut state = Shake256::default();
            for part in [PROFILE.as_slice(), core.as_slice()] {
                state.update(&(part.len() as u64).to_le_bytes());
                state.update(part);
            }
            state.update(DOMAIN);
            let mut bytes = [0u8; 2 * EXPANSION_CANDIDATES];
            state.finalize_xof().read(&mut bytes);
            assert_eq!(expand(&core), decode_prefix(&bytes), "case={case}");
            assert_eq!(expansion_bytes(PROFILE.as_slice(), &core), bytes);
        }
        for length in [0, CORE_PUBLIC_KEY_BYTES - 1, CORE_PUBLIC_KEY_BYTES + 1] {
            assert_eq!(expand(&vec![0; length]), Err(FrameError::KeyLength));
        }
    }

    #[test]
    fn bounded_cutoff_every_success_position_and_all_u16_values() {
        #[allow(clippy::manual_div_ceil)]
        fn compare(words: &[u16; EXPANSION_CANDIDATES], reads: usize) {
            let mut bytes = [0u8; 2 * EXPANSION_CANDIDATES];
            for (i, w) in words.iter().enumerate() {
                bytes[2 * i..2 * i + 2].copy_from_slice(&w.to_le_bytes());
            }
            let mut used = 0;
            let actual = decode_bounded(|| {
                let w = words[used];
                used += 1;
                w
            });
            assert_eq!(actual, decode_prefix(&bytes));
            assert_eq!(used, reads);
            let mut physical = 0;
            let mut calls = 0;
            let buffered = decode_rate_buffered(|out| {
                assert_eq!(out.len(), (bytes.len() - physical).min(136));
                out.copy_from_slice(&bytes[physical..physical + out.len()]);
                physical += out.len();
                calls += 1;
            });
            assert_eq!(buffered, actual);
            assert_eq!(calls, (2 * reads + 135) / 136);
            assert_eq!(physical, (calls * 136).min(bytes.len()));
        }
        compare(&[0; EXPANSION_CANDIDATES], DITHER_COEFFICIENTS);
        compare(&[65535; EXPANSION_CANDIDATES], EXPANSION_CANDIDATES);
        for last in (DITHER_COEFFICIENTS - 1)..EXPANSION_CANDIDATES {
            let mut words = [8191u16; EXPANSION_CANDIDATES];
            words[..(DITHER_COEFFICIENTS - 1)].fill(7680);
            compare(&words, EXPANSION_CANDIDATES);
            words[last] = 7680;
            compare(&words, last + 1);
            words[last] = 7681;
            compare(&words, EXPANSION_CANDIDATES);
        }
        for value in 0u16..=u16::MAX {
            let mut words = [0; EXPANSION_CANDIDATES];
            words[0] = value;
            compare(
                &words,
                if value & 8191 < 7681 {
                    DITHER_COEFFICIENTS
                } else {
                    DITHER_COEFFICIENTS + 1
                },
            );
        }
    }

    #[test]
    fn scheduled_dither_matches_retained_expansion_and_length_errors() {
        for case in 0..8 {
            let core: Vec<u8> = (0..CORE_PUBLIC_KEY_BYTES)
                .map(|i| (i * 73 + case * 19) as u8)
                .collect();
            let (actual, owners) = expand_with_prefixes(&core).unwrap();
            assert_eq!(Ok(actual), expand(&core));
            assert_eq!(
                Ok(actual),
                decode_prefix(&expansion_bytes(PROFILE.as_slice(), &core))
            );
            let old = crate::shake2::common_prefix::prefixes(&core);
            for lane in 0..2 {
                assert_eq!(
                    owners[lane].hash::<321>(&[b"context", b"message"]),
                    old[lane].hash::<321>(&[b"context", b"message"])
                );
            }
        }
        for len in [
            0,
            AUGMENTED_PUBLIC_KEY_BYTES - 1,
            AUGMENTED_PUBLIC_KEY_BYTES + 1,
        ] {
            assert!(matches!(
                expand_with_prefixes(&vec![0; len]),
                Err(FrameError::KeyLength)
            ));
        }
    }
}
