//! Pretzel-(5,4) public preparation. Never an exposed sponge-state oracle.
#[path = "../../pretzel-4-3/core/src/public_dither_destination.rs"]
pub(crate) mod dither_destination;
use super::FastSponge;
// These imports are used only by the reference paths.
#[allow(unused_imports)]
use crate::direct_ntt_profile::matrix13::Cursor;
use crate::{
    compact_ring::CompactPoly,
    dither_frame::{FrameError, DITHER_COEFFICIENTS, EXPANSION_CANDIDATES},
    params::{ELL, M, N, Q},
};
use zeroize::{Zeroize, Zeroizing};
const RATE: usize = 136;
const _: () = assert!(
    M == 4
        && ELL == 5
        && N == 256
        && Q == 7681
        && crate::params::CORE_PK_BYTES == 1696
        && crate::params::PK_BYTES == 1696
);
type Rows = [[CompactPoly; ELL + 1]; M];
const DD: &[u8] = b"LILT-DITH-KEY-v1";
const DM: &[u8] = b"LILT-AC-3:msg";
const DC: &[u8] = b"LILT-AC-3:chal";
const _: () = assert!(DD.len() == 16 && DM.len() == 13 && DC.len() == 14);
#[derive(Clone)]
struct PublicState {
    words: Zeroizing<[u64; 25]>,
    pos: usize,
}
impl PublicState {
    fn new() -> Self {
        Self {
            words: Zeroizing::new([0; 25]),
            pos: 0,
        }
    }
    // Keep the integer predicate and its signedness explicit.
    #[allow(clippy::manual_is_multiple_of)]
    fn absorb(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let n = bytes.len().min(RATE - self.pos);
            let mut i = 0;
            while i < n && (self.pos + i) % 8 != 0 {
                let p = self.pos + i;
                self.words[p / 8] ^= (bytes[i] as u64) << (8 * (p % 8));
                i += 1;
            }
            while i + 8 <= n {
                self.words[(self.pos + i) / 8] ^=
                    u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
                i += 8;
            }
            while i < n {
                let p = self.pos + i;
                self.words[p / 8] ^= (bytes[i] as u64) << (8 * (p % 8));
                i += 1;
            }
            self.pos += n;
            bytes = &bytes[n..];
            if self.pos == RATE {
                super::sponge_permute(&mut self.words);
                self.pos = 0;
            }
        }
    }
    fn part(&mut self, bytes: &[u8]) {
        self.absorb(&(bytes.len() as u64).to_le_bytes());
        self.absorb(bytes);
    }
    fn common(core: &[u8]) -> Self {
        assert_eq!(core.len(), 1696);
        let mut s = Self::new();
        s.part(crate::direct_ntt_profile::PROFILE);
        s.part(core);
        // 8 + 14 + 8 + 1696 = 1726 = 12 * 136 + 94
        assert_eq!(s.pos, 94);
        s
    }
    fn branch(mut self, domain: &[u8]) -> Self {
        assert!([DD, DM, DC].contains(&domain));
        self.absorb(domain);
        self
    }
    fn owner(&self) -> FastSponge {
        FastSponge::from_common_public_state(&self.words, self.pos)
    }
    fn pad(&mut self) {
        self.words[self.pos / 8] ^= 0x1fu64 << (8 * (self.pos % 8));
        self.words[16] ^= 0x80u64 << 56;
    }
}
impl Drop for PublicState {
    fn drop(&mut self) {
        self.words.zeroize();
        self.pos.zeroize();
        #[cfg(test)]
        ERASE_EVENTS.with(|n| {
            assert!(self.words.iter().all(|&w| w == 0) && self.pos == 0);
            n.set(n.get() + 1);
        });
    }
}
#[cfg(test)]
std::thread_local! {static ERASE_EVENTS:core::cell::Cell<usize>=const{core::cell::Cell::new(0)};}
fn check_body(body: &[u8]) -> &[u8] {
    assert_eq!(body.len(), 1696);
    body
}
pub(crate) fn prefix(domain: &[u8], body: &[u8]) -> FastSponge {
    let core = check_body(body);
    PublicState::common(core).branch(domain).owner()
}
#[allow(dead_code)]
pub(crate) fn prefixes(body: &[u8]) -> [FastSponge; 2] {
    let core = check_body(body);
    let c = PublicState::common(core);
    [c.clone().branch(DM).owner(), c.branch(DC).owner()]
}
pub(crate) fn hash<const L: usize>(domain: &[u8], body: &[u8], parts: &[&[u8]]) -> [u8; L] {
    prefix(domain, body).hash(parts)
}
fn rate(words: &[u64; 25], out: &mut [u8]) {
    assert!(out.len() <= RATE);
    for (chunk, word) in out.chunks_mut(8).zip(words.iter()) {
        let bytes = word.to_le_bytes();
        chunk.copy_from_slice(&bytes[..chunk.len()]);
    }
}

fn decode_into(
    mut fill: impl FnMut(&mut [u8]),
    out: &mut [i32; DITHER_COEFFICIENTS],
) -> Result<(), FrameError> {
    let mut block = Zeroizing::new([0u8; RATE]);
    let (mut pos, mut end, mut fetched, mut used) = (0, 0, 0, 0);
    for _ in 0..EXPANSION_CANDIDATES {
        if pos == end {
            end = (2 * EXPANSION_CANDIDATES - fetched).min(RATE);
            fill(&mut block[..end]);
            pos = 0;
            fetched += end;
        }
        let v = u16::from_le_bytes([block[pos], block[pos + 1]]) & 8191;
        pos += 2;
        if v < 7681 {
            out[used] = v as i32;
            used += 1;
            if used == out.len() {
                return Ok(());
            }
        }
    }
    Err(FrameError::DitherExhausted)
}
#[cfg(test)]
pub(crate) fn dither(core: &[u8], out: &mut [i32; DITHER_COEFFICIENTS]) -> Result<(), FrameError> {
    if core.len() != 1696 {
        return Err(FrameError::KeyLength);
    }
    let mut s = PublicState::common(core).branch(DD);
    s.pad();
    decode_into(
        |block| {
            super::sponge_permute(&mut s.words);
            rate(&s.words, block)
        },
        out,
    )
}
pub(crate) fn without_matrix(
    body: &[u8],
    out: &mut [i32; DITHER_COEFFICIENTS],
) -> Result<[FastSponge; 2], FrameError> {
    let core = check_body(body);
    let c = PublicState::common(core);
    let owners = [c.clone().branch(DM).owner(), c.clone().branch(DC).owner()];
    let mut d = c.branch(DD);
    d.pad();
    decode_into(
        |block| {
            super::sponge_permute(&mut d.words);
            rate(&d.words, block)
        },
        out,
    )?;
    Ok(owners)
}
// Separate destination decoder keeps secret preparation on without_matrix.
fn without_matrix_public(
    body: &[u8],
    out: &mut impl dither_destination::Destination,
) -> Result<[FastSponge; 2], FrameError> {
    let core = check_body(body);
    let c = PublicState::common(core);
    let owners = [c.clone().branch(DM).owner(), c.clone().branch(DC).owner()];
    let mut d = c.branch(DD);
    d.pad();
    dither_destination::decode_words::<25, 1>(
        &mut d.words,
        |words, _end| {
            super::sponge_permute(words);
        },
        out,
    )?;
    Ok(owners)
}
fn matrix_state(seed: &[u8; 32], lane: u8) -> PublicState {
    let mut s = PublicState::new();
    s.absorb(crate::direct_ntt_profile::MATRIX_DOMAIN);
    s.part(seed);
    s.part(&[lane]);
    s.pad();
    s
}
fn put(pair: &mut [u64; 50], lane: usize, s: &PublicState) {
    for i in 0..25 {
        pair[2 * i + lane] = s.words[i];
    }
}
#[cfg(test)]
fn lane_rate(pair: &[u64; 50], lane: usize, out: &mut [u8]) {
    for (i, chunk) in out.chunks_mut(8).enumerate() {
        let bytes = pair[2 * i + lane].to_le_bytes();
        chunk.copy_from_slice(&bytes[..chunk.len()]);
    }
}
// Keep the explicit lane order and index schedule of the kernel and its oracle.
#[allow(clippy::needless_range_loop)]
pub(crate) fn fill(
    body: &[u8],
    rows: &mut Rows,
    out: &mut impl dither_destination::Destination,
) -> Result<[FastSponge; 2], FrameError> {
    if super::available() {
        return scheduled(body, rows, out, super::permute);
    }
    let core = check_body(body);
    let seed: &[u8; 32] = core[..32].try_into().unwrap();
    let mut pair = Zeroizing::new([0u64; 50]);
    let mut scratch = matrix_state(seed, 0);
    put(&mut pair, 0, &scratch);
    reset_matrix(&mut scratch, seed, 1);
    put(&mut pair, 1, &scratch);
    crate::direct_ntt_profile::matrix13::fill_pair(&mut pair, super::permute_scalar, rows);
    without_matrix_public(body, out)
}

#[cfg(test)]
mod schedule_tests {
    use super::*;
    use sha3::{
        digest::{ExtendableOutput, Update, XofReader},
        Shake256,
    };
    fn part(s: &mut Shake256, x: &[u8]) {
        s.update(&(x.len() as u64).to_le_bytes());
        s.update(x);
    }
    #[test]
    fn prefix_matches_framed_reference() {
        for domain in [DM, DC] {
            for size in [0usize, 1, 135, 136, 137] {
                let body = [37u8; 1696];
                let input = vec![19u8; size];
                let mut h = Shake256::default();
                part(&mut h, crate::direct_ntt_profile::PROFILE);
                part(&mut h, &body);
                h.update(domain);
                part(&mut h, &input);
                let mut expected = [0u8; 64];
                h.finalize_xof().read(&mut expected);
                assert_eq!(hash::<64>(domain, &body, &[&input]), expected);
            }
        }
    }
}

// Keep the lane order and index schedule explicit.
#[allow(clippy::needless_range_loop)]
fn scheduled(
    body: &[u8],
    rows: &mut Rows,
    out: &mut impl dither_destination::Destination,
    mut permute: impl FnMut(&mut [u64; 50]),
) -> Result<[FastSponge; 2], FrameError> {
    let core = check_body(body);
    let matrix_seed: &[u8; 32] = core[..32].try_into().unwrap();
    let pl = 14u64.to_le_bytes();
    let cl = 1696u64.to_le_bytes();
    let mut common = Bytes::new([
        &pl[..],
        crate::direct_ntt_profile::PROFILE.as_slice(),
        &cl[..],
        core,
    ]);
    let mut pair = Zeroizing::new([0u64; 50]);
    let mut scratch = matrix_state(matrix_seed, 0);
    put(&mut pair, 1, &scratch);
    let mut cursors = [Cursor::new(), Cursor::new()];
    // Twelve blocks cannot complete lane zero (2560 accepted coefficients).
    for _ in 0..12 {
        common.xor(&mut pair, 0, 0, RATE);
        permute(&mut pair);
        cursors[0].feed_pair(0, 1, &pair, rows);
    }
    assert!(!cursors[0].complete(0));
    common.xor(&mut pair, 0, 0, 94);
    let matrix0 = state(&pair, 1, 0);
    // All three branches (DM, DC, DD) fit inside the pending rate block (pos 94 + <=16 = 110 < 136).
    for i in 0..25 {
        pair[2 * i + 1] = pair[2 * i];
    }
    Bytes::new([DM]).xor(&mut pair, 1, 94, DM.len());
    let message = FastSponge::from_public_pair(&pair, 1, 94 + DM.len());
    for i in 0..25 {
        pair[2 * i + 1] = pair[2 * i];
    }
    Bytes::new([DC]).xor(&mut pair, 1, 94, DC.len());
    let challenge = FastSponge::from_public_pair(&pair, 1, 94 + DC.len());
    reset_matrix(&mut scratch, matrix_seed, 1);
    put(&mut pair, 1, &scratch);
    Bytes::new([DD]).xor(&mut pair, 0, 94, DD.len());
    let dpos = 94 + DD.len();
    pair[2 * (dpos / 8)] ^= 0x1fu64 << (8 * (dpos % 8));
    pair[32] ^= 0x80u64 << 56;
    dither_destination::decode_words::<50, 2>(
        &mut pair,
        |pair, _end| {
            permute(pair);
            if !cursors[1].complete(1) {
                cursors[1].feed_pair(1, 1, pair, rows);
            }
        },
        out,
    )?;
    put(&mut pair, 0, &matrix0);
    while cursors
        .iter()
        .enumerate()
        .any(|(lane, c)| !c.complete(lane))
    {
        permute(&mut pair);
        for (lane, cursor) in cursors.iter_mut().enumerate() {
            if !cursor.complete(lane) {
                cursor.feed_pair(lane, lane, &pair, rows);
            }
        }
    }
    Ok([message, challenge])
}

struct Bytes<'a, const K: usize> {
    parts: [&'a [u8]; K],
    part: usize,
    pos: usize,
}
impl<'a, const K: usize> Bytes<'a, K> {
    fn new(parts: [&'a [u8]; K]) -> Self {
        Self {
            parts,
            part: 0,
            pos: 0,
        }
    }
    fn byte(&mut self) -> u8 {
        while self.part < K && self.pos == self.parts[self.part].len() {
            self.part += 1;
            self.pos = 0;
        }
        assert!(self.part < K);
        let b = self.parts[self.part][self.pos];
        self.pos += 1;
        b
    }
    fn word(&mut self) -> u64 {
        while self.part < K && self.pos == self.parts[self.part].len() {
            self.part += 1;
            self.pos = 0;
        }
        assert!(self.part < K);
        if self.parts[self.part].len() - self.pos >= 8 {
            let p = self.pos;
            self.pos += 8;
            return u64::from_le_bytes(self.parts[self.part][p..p + 8].try_into().unwrap());
        }
        let bytes = core::array::from_fn(|_| self.byte());
        u64::from_le_bytes(bytes)
    }
    #[allow(clippy::manual_is_multiple_of)]
    fn xor(&mut self, pair: &mut [u64; 50], lane: usize, offset: usize, n: usize) {
        assert!(lane < 2 && offset + n <= RATE);
        let end = offset + n;
        let mut i = offset;
        while i < end && i % 8 != 0 {
            pair[2 * (i / 8) + lane] ^= (self.byte() as u64) << (8 * (i % 8));
            i += 1;
        }
        while i + 8 <= end {
            pair[2 * (i / 8) + lane] ^= self.word();
            i += 8;
        }
        while i < end {
            pair[2 * (i / 8) + lane] ^= (self.byte() as u64) << (8 * (i % 8));
            i += 1;
        }
    }
}
fn state(pair: &[u64; 50], lane: usize, pos: usize) -> PublicState {
    PublicState {
        words: Zeroizing::new(core::array::from_fn(|i| pair[2 * i + lane])),
        pos,
    }
}

#[cfg(test)]
#[allow(clippy::needless_range_loop)]
mod public_preparation_tests {
    use super::*;
    #[test]
    fn public_rows_dither_prefixes_match_independent_routines() {
        for seed in 0..32u8 {
            let body: Vec<u8> = (0..crate::params::PK_BYTES)
                .map(|i| (i as u8).wrapping_mul(37).wrapping_add(seed))
                .collect();
            let mut expected = [[CompactPoly::ZERO; ELL + 1]; M];
            let mut actual = expected;
            for r in 0..M {
                expected[r][0].0.fill(19);
                actual[r][0].0.fill(19);
            }
            let mut d0 = [0; DITHER_COEFFICIENTS];
            let mut d1 = d0;
            crate::direct_ntt_profile::matrix13::scalar(
                body[..32].try_into().unwrap(),
                &mut expected,
            );
            let p0 = without_matrix(&body, &mut d0).unwrap();
            let p1 = fill(&body, &mut actual, &mut d1).unwrap();
            assert_eq!(expected, actual);
            assert_eq!(d0, d1);
            for lane in 0..2 {
                assert_eq!(
                    p0[lane].hash::<64>(&[b"fixed continuation"]),
                    p1[lane].hash::<64>(&[b"fixed continuation"])
                );
            }
            let mut scheduled_rows = [[CompactPoly::ZERO; ELL + 1]; M];
            for row in &mut scheduled_rows {
                row[0].0.fill(19);
            }
            let mut scheduled_dither = [0; DITHER_COEFFICIENTS];
            let scheduled_prefixes = scheduled(
                &body,
                &mut scheduled_rows,
                &mut scheduled_dither,
                super::super::permute_scalar,
            )
            .unwrap();
            assert_eq!(expected, scheduled_rows);
            assert_eq!(d0, scheduled_dither);
            for lane in 0..2 {
                assert_eq!(
                    p0[lane].hash::<64>(&[b"fixed continuation"]),
                    scheduled_prefixes[lane].hash::<64>(&[b"fixed continuation"])
                );
            }
        }
    }
}

// Raw SHAKE256 of the reconstructed public-key body. This is a separate
// domain from common()/branch(); merging the streams would change key bytes.
pub(crate) fn public_digest(body: &[u8]) -> [u8; 32] {
    let mut s = PublicState::new();
    s.absorb(body);
    s.pad();
    super::sponge_permute(&mut s.words);
    let mut out = [0u8; 32];
    rate(&s.words, &mut out);
    out
}
#[cfg(test)]
mod keyprep_public_digest_tests {
    use super::*;
    #[test]
    fn keyprep_public_digest_matches_scalar_boundaries() {
        for len in [
            0,
            1,
            7,
            8,
            31,
            32,
            135,
            136,
            137,
            271,
            272,
            273,
            crate::params::PK_BYTES,
        ] {
            for seed in [0u8, 1, 127, 255] {
                let bytes: Vec<u8> = (0..len)
                    .map(|i| (i as u8).wrapping_mul(37).wrapping_add(seed))
                    .collect();
                assert_eq!(public_digest(&bytes), crate::hashes::shake256_32(&bytes));
            }
        }
    }
}

#[cfg(test)]
mod keyprep_public_field_tests {
    use super::*;
    use sha3::{
        digest::{ExtendableOutput, Update, XofReader},
        Shake256,
    };
    #[test]
    fn keyprep_public_state_fields_and_dither_match_scalar_main() {
        for seed in [0u8, 1, 127, 255] {
            let core: Vec<u8> = (0..crate::params::PK_BYTES)
                .map(|i| (i as u8).wrapping_mul(37).wrapping_add(seed))
                .collect();
            for domain in [DD, DM, DC] {
                let mut framed = Vec::new();
                for part in [
                    crate::direct_ntt_profile::PROFILE.as_slice(),
                    core.as_slice(),
                ] {
                    framed.extend_from_slice(&(part.len() as u64).to_le_bytes());
                    framed.extend_from_slice(part);
                }
                framed.extend_from_slice(domain);
                let mut words = [0u64; 25];
                let mut pos = 0;
                for byte in &framed {
                    words[pos / 8] ^= (*byte as u64) << (8 * (pos % 8));
                    pos += 1;
                    if pos == RATE {
                        keccak::f1600(&mut words);
                        pos = 0;
                    }
                }
                let actual = PublicState::common(&core).branch(domain);
                assert_eq!(*actual.words, words);
                assert_eq!(actual.pos, pos);
                if domain == DD {
                    let mut h = Shake256::default();
                    h.update(&framed);
                    let mut reader = h.finalize_xof();
                    let mut expected = [0i32; DITHER_COEFFICIENTS];
                    let mut used = 0;
                    for _ in 0..EXPANSION_CANDIDATES {
                        let mut pair = [0u8; 2];
                        reader.read(&mut pair);
                        let v = u16::from_le_bytes(pair) & 8191;
                        if v < 7681 {
                            expected[used] = v as i32;
                            used += 1;
                            if used == expected.len() {
                                break;
                            }
                        }
                    }
                    let mut actual = [0i32; DITHER_COEFFICIENTS];
                    let result = dither(&core, &mut actual);
                    assert_eq!(result.is_ok(), used == expected.len());
                    assert_eq!(actual, expected);
                }
            }
        }
    }
}

include!("keygen_dither_check.rs");

#[cfg(test)]
#[path = "../../pretzel-4-3/core/src/public_matrix_schedule_tests.rs"]
mod matrix_sampler_schedule_tests;

#[cfg(test)]
fn scheduled_reference(
    body: &[u8],
    rows: &mut Rows,
    out: &mut [i32; DITHER_COEFFICIENTS],
    mut permute: impl FnMut(&mut [u64; 50]),
) -> Result<[FastSponge; 2], FrameError> {
    let core = check_body(body);
    let matrix_seed: &[u8; 32] = core[..32].try_into().unwrap();
    let pl = 14u64.to_le_bytes();
    let cl = 1696u64.to_le_bytes();
    let mut common = Bytes::new([
        &pl[..],
        crate::direct_ntt_profile::PROFILE.as_slice(),
        &cl[..],
        core,
    ]);
    let mut pair = Zeroizing::new([0u64; 50]);
    put(&mut pair, 1, &matrix_state(matrix_seed, 0));
    let mut cursors = [Cursor::new(), Cursor::new()];
    for _ in 0..12 {
        common.xor(&mut pair, 0, 0, RATE);
        permute(&mut pair);
        cursors[0].feed_pair(0, 1, &pair, rows);
    }
    assert!(!cursors[0].complete(0));
    common.xor(&mut pair, 0, 0, 94);
    let c = state(&pair, 0, 94);
    let matrix0 = state(&pair, 1, 0);
    let message = c.clone().branch(DM).owner();
    let challenge = c.clone().branch(DC).owner();
    let mut dstate = c.branch(DD);
    dstate.pad();
    put(&mut pair, 0, &dstate);
    put(&mut pair, 1, &matrix_state(matrix_seed, 1));
    decode_public_reference(
        |dst| {
            permute(&mut pair);
            if !cursors[1].complete(1) {
                cursors[1].feed_pair(1, 1, &pair, rows);
            }
            lane_rate(&pair, 0, dst);
        },
        out,
    )?;
    put(&mut pair, 0, &matrix0);
    while cursors
        .iter()
        .enumerate()
        .any(|(lane, c)| !c.complete(lane))
    {
        permute(&mut pair);
        for (lane, cursor) in cursors.iter_mut().enumerate() {
            if !cursor.complete(lane) {
                cursor.feed_pair(lane, lane, &pair, rows);
            }
        }
    }
    Ok([message, challenge])
}
#[cfg(test)]
pub(crate) fn fill_reference(
    body: &[u8],
    rows: &mut Rows,
    out: &mut [i32; DITHER_COEFFICIENTS],
) -> Result<[FastSponge; 2], FrameError> {
    if super::available() {
        return scheduled_reference(body, rows, out, super::permute);
    }
    let core = check_body(body);
    let seed: &[u8; 32] = core[..32].try_into().unwrap();
    let mut pair = Zeroizing::new([0u64; 50]);
    put(&mut pair, 0, &matrix_state(seed, 0));
    put(&mut pair, 1, &matrix_state(seed, 1));
    crate::direct_ntt_profile::matrix13::fill_pair(&mut pair, super::permute_scalar, rows);
    without_matrix_public_reference(body, out)
}

fn reset_matrix(s: &mut PublicState, seed: &[u8; 32], lane: u8) {
    s.words.fill(0);
    s.pos = 0;
    s.absorb(crate::direct_ntt_profile::MATRIX_DOMAIN);
    s.part(seed);
    s.part(&[lane]);
    s.pad();
}

#[cfg(test)]
fn without_matrix_public_reference(
    body: &[u8],
    out: &mut [i32; DITHER_COEFFICIENTS],
) -> Result<[FastSponge; 2], FrameError> {
    let core = check_body(body);
    let c = PublicState::common(core);
    let owners = [c.clone().branch(DM).owner(), c.clone().branch(DC).owner()];
    let mut d = c.branch(DD);
    d.pad();
    decode_public_reference(
        |block| {
            super::sponge_permute(&mut d.words);
            rate(&d.words, block)
        },
        out,
    )?;
    Ok(owners)
}

#[cfg(test)]
fn decode_public_reference(
    mut fill: impl FnMut(&mut [u8]),
    out: &mut [i32; DITHER_COEFFICIENTS],
) -> Result<(), FrameError> {
    dither_destination::decode_into(
        |block| {
            fill(block);
        },
        out,
    )
}

#[cfg(test)]
#[path = "../../pretzel-4-3/core/src/public_preparation_reference_tests.rs"]
mod preparation_reference_tests;

/// Count accepted 13-bit values (`< Q`) across the first `n_u16` little-endian
/// `u16` lanes of a 17-word Keccak rate block (`n_u16 <= 68`).
#[inline(always)]
fn count_rate_words(words: &[u64; 17], n_u16: usize) -> usize {
    debug_assert!(n_u16 <= RATE / 2);
    #[cfg(all(target_arch = "aarch64", target_endian = "little"))]
    if n_u16 == RATE / 2 {
        use core::arch::aarch64::*;
        // SAFETY: words has 17 u64s = 68 u16s; the first 64 u16s are eight 128-bit loads.
        unsafe {
            let ptr = words.as_ptr().cast::<u16>();
            let mask = vdupq_n_u16(8191);
            let limit = vdupq_n_u16(Q as u16);
            let mut acc = vdupq_n_u16(0);
            for i in 0..8 {
                let v = vandq_u16(vld1q_u16(ptr.add(i * 8)), mask);
                acc = vsubq_u16(acc, vcltq_u16(v, limit));
            }
            let mut total = vaddvq_u16(acc) as usize;
            let last = words[16];
            for shift in [0, 16, 32, 48] {
                total += usize::from(((last >> shift) & 8191) < Q as u64);
            }
            return total;
        }
    }
    let mut total = 0usize;
    let mut rem = n_u16;
    for &w in words {
        let take = rem.min(4);
        for s in 0..take {
            total += usize::from(((w >> (16 * s)) & 8191) < Q as u64);
        }
        rem -= take;
        if rem == 0 {
            break;
        }
    }
    total
}

/// Paired 2-way deterministic dither expansion check + public-key digest for key generation.
/// Lane 0 runs the bounded dither expansion count on `core`.
/// Lane 1 runs raw `SHAKE256_32(core)` in parallel during absorb.
pub(crate) fn keygen_dither_and_pk_hash(core: &[u8]) -> Result<[u8; 32], FrameError> {
    if core.len() != crate::params::CORE_PK_BYTES {
        return Err(FrameError::KeyLength);
    }
    let pl = 14u64.to_le_bytes();
    let cl = (crate::params::CORE_PK_BYTES as u64).to_le_bytes();
    let mut dither_in = Bytes::new([
        &pl[..],
        crate::direct_ntt_profile::PROFILE.as_slice(),
        &cl[..],
        core,
        DD,
    ]);
    let mut pk_in = Bytes::new([core]);
    let pk_full = crate::params::PK_BYTES / RATE;
    let pk_rem = crate::params::PK_BYTES % RATE;
    let dither_len = 8 + 14 + 8 + crate::params::CORE_PK_BYTES + DD.len();
    let dither_rem = dither_len % RATE;
    debug_assert_eq!(dither_len / RATE, pk_full);

    let mut pair = [0u64; 50];
    for _ in 0..pk_full {
        dither_in.xor(&mut pair, 0, 0, RATE);
        pk_in.xor(&mut pair, 1, 0, RATE);
        super::permute(&mut pair);
    }
    dither_in.xor(&mut pair, 0, 0, dither_rem);
    pair[2 * (dither_rem / 8)] ^= 0x1fu64 << (8 * (dither_rem % 8));
    pair[2 * 16] ^= 0x80u64 << 56;
    pk_in.xor(&mut pair, 1, 0, pk_rem);
    pair[2 * (pk_rem / 8) + 1] ^= 0x1fu64 << (8 * (pk_rem % 8));
    pair[2 * 16 + 1] ^= 0x80u64 << 56;
    super::permute(&mut pair);

    let mut pk_hash = [0u8; 32];
    for j in 0..4 {
        pk_hash[8 * j..8 * j + 8].copy_from_slice(&pair[2 * j + 1].to_le_bytes());
    }

    let mut state: [u64; 25] = core::array::from_fn(|i| pair[2 * i]);
    let first_words = EXPANSION_CANDIDATES.min(RATE / 2);
    let rate_words: &[u64; 17] = state[..17].try_into().unwrap();
    let mut used = count_rate_words(rate_words, first_words);
    if used >= DITHER_COEFFICIENTS {
        return Ok(pk_hash);
    }
    let mut remaining = EXPANSION_CANDIDATES - first_words;
    while remaining != 0 {
        super::sponge_permute(&mut state);
        let words = remaining.min(RATE / 2);
        let rate_words: &[u64; 17] = state[..17].try_into().unwrap();
        used += count_rate_words(rate_words, words);
        if used >= DITHER_COEFFICIENTS {
            return Ok(pk_hash);
        }
        remaining -= words;
    }
    Err(FrameError::DitherExhausted)
}

#[cfg(test)]
mod keygen_paired_tests {
    use super::*;

    #[test]
    fn keygen_dither_and_pk_hash_matches_reference() {
        for case in 0..8u8 {
            let mut core = [0u8; crate::params::CORE_PK_BYTES];
            for (i, b) in core[..32].iter_mut().enumerate() {
                *b = case.wrapping_mul(29).wrapping_add(i as u8);
            }
            let digits: Vec<i32> = (0..M * N)
                .map(|i| ((case as usize * 97 + i * 31) % Q as usize) as i32)
                .collect();
            core[32..].copy_from_slice(&crate::encode::encode_b(&digits));
            let pk_hash = keygen_dither_and_pk_hash(&core).unwrap();
            let encoded = crate::dither_setup::prepare(&core).unwrap();
            assert_eq!(encoded.as_slice(), &core);
            assert_eq!(pk_hash, crate::hashes::shake256_32(&encoded));
        }
    }
}
