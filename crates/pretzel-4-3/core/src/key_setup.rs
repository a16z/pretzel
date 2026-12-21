//! Verify bounded deterministic dither expansion of a canonical core public key.
use crate::{
    dither_frame as frame,
    scheme::{Error, PreparedCorePk},
};

#[allow(dead_code)]
pub(crate) fn prepare(core: &[u8]) -> Result<[u8; frame::AUGMENTED_PUBLIC_KEY_BYTES], Error> {
    let _prepared = PreparedCorePk::new(core)?;
    frame::expand(core).map_err(|_| Error::DitherSetupFailed)?;
    let mut out = [0u8; frame::AUGMENTED_PUBLIC_KEY_BYTES];
    out.copy_from_slice(core);
    Ok(out)
}
