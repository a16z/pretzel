// Pretzel-(5,4) public setup only. Included in public_common_prefix.
// Never instantiate a coefficient array when only checking expansion completeness.
#[allow(dead_code)]
pub(crate) struct DitherCheck {
    common: PublicState,
}
#[allow(dead_code)]
impl DitherCheck {
    pub(crate) fn new(core: &[u8]) -> Result<Self, FrameError> {
        if core.len() != crate::params::CORE_PK_BYTES {
            return Err(FrameError::KeyLength);
        }
        Ok(Self {
            common: PublicState::common(core),
        })
    }
    pub(crate) fn check(&self) -> Result<(), FrameError> {
        let mut state = self.common.clone().branch(DD);
        state.pad();
        count_dither(|block| {
            super::sponge_permute(&mut state.words);
            rate(&state.words, block);
        })
    }
}
#[allow(dead_code)]
fn count_dither(mut fill: impl FnMut(&mut [u8])) -> Result<(), FrameError> {
    let mut block = Zeroizing::new([0u8; RATE]);
    let mut used = 0usize;
    let mut remaining = EXPANSION_CANDIDATES;
    while remaining != 0 {
        let words = remaining.min(RATE / 2);
        fill(&mut block[..2 * words]);
        used += block[..2 * words]
            .chunks_exact(2)
            .map(|pair| usize::from((u16::from_le_bytes([pair[0], pair[1]]) & 8191) < Q as u16))
            .sum::<usize>();
        if used >= DITHER_COEFFICIENTS {
            return Ok(());
        }
        remaining -= words;
    }
    Err(FrameError::DitherExhausted)
}

#[cfg(test)]
mod keygen_public_dither_tests {
    use super::*;
    #[test]
    fn cached_count_matches_expansion_and_every_cutoff() {
        for case in 0..32u8 {
            let core: Vec<u8> = (0..crate::params::CORE_PK_BYTES)
                .map(|i| (i as u8).wrapping_mul(37).wrapping_add(case))
                .collect();
            let checker = DitherCheck::new(&core).unwrap();
            let mut out = [0; DITHER_COEFFICIENTS];
            assert_eq!(checker.check(), dither(&core, &mut out));
        }
        for cutoff in DITHER_COEFFICIENTS..=EXPANSION_CANDIDATES + 1 {
            let mut bytes = vec![255; 2 * (EXPANSION_CANDIDATES + 1)];
            bytes[..2 * (DITHER_COEFFICIENTS - 1)].fill(0);
            bytes[2 * (cutoff - 1)..2 * cutoff].fill(0);
            let mut pos = 0;
            let a = count_dither(|dst| {
                dst.copy_from_slice(&bytes[pos..pos + dst.len()]);
                pos += dst.len();
            });
            let mut pos = 0;
            let mut out = [0; DITHER_COEFFICIENTS];
            let b = decode_into(
                |dst| {
                    dst.copy_from_slice(&bytes[pos..pos + dst.len()]);
                    pos += dst.len();
                },
                &mut out,
            );
            assert_eq!(a, b, "cutoff={cutoff}");
        }
        for value in 0..=u16::MAX {
            let got = count_dither(|dst| {
                for p in dst.chunks_exact_mut(2) {
                    p.copy_from_slice(&value.to_le_bytes());
                }
            });
            assert_eq!(got.is_ok(), (value & 8191) < Q as u16);
        }
    }
}
