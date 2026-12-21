//! Bounded public setup: verify deterministic dither expansion from the public core.
use crate::{dither_frame as frame, scheme::Error};

/// Validate the public core, then verify its bounded dither expansion succeeds.
#[allow(dead_code)]
pub(crate) fn prepare(core: &[u8]) -> Result<[u8; frame::AUGMENTED_PUBLIC_KEY_BYTES], Error> {
    if core.len() != frame::CORE_PUBLIC_KEY_BYTES {
        return Err(Error::KeyFormat);
    }
    crate::encode::decode_b_into(&core[32..], |_, _| {}).ok_or(Error::KeyFormat)?;
    let checker = crate::shake2::common_prefix::DitherCheck::new(core)
        .map_err(|_| Error::DitherSetupFailed)?;
    checker.check().map_err(|_| Error::DitherSetupFailed)?;
    let mut out = [0u8; frame::AUGMENTED_PUBLIC_KEY_BYTES];
    out.copy_from_slice(core);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_core_validation_without_matrix_expansion() {
        for length in [
            0,
            31,
            frame::CORE_PUBLIC_KEY_BYTES - 1,
            frame::CORE_PUBLIC_KEY_BYTES + 1,
        ] {
            assert!(matches!(prepare(&vec![0; length]), Err(Error::KeyFormat)));
        }
        let mut invalid = [255; frame::CORE_PUBLIC_KEY_BYTES];
        invalid[..32].fill(0);
        assert!(matches!(prepare(&invalid), Err(Error::KeyFormat)));
        crate::direct_ntt_profile::without_expansion(|| {
            assert!(prepare(&[0; frame::CORE_PUBLIC_KEY_BYTES]).is_ok());
        });
    }
}
