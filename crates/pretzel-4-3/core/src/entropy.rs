//! Entropy sources for stateless randomized key generation and signing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntropyError;

impl core::fmt::Display for EntropyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("cryptographic entropy source failed")
    }
}
impl std::error::Error for EntropyError {}

/// Fill every requested byte from a cryptographic entropy source or return Err.
/// Custom implementations are for audited integrations and fault-injection tests.
pub trait EntropySource {
    fn fill(&mut self, out: &mut [u8]) -> Result<(), EntropyError>;
}

#[derive(Debug, Default)]
pub struct OsEntropy;
impl EntropySource for OsEntropy {
    fn fill(&mut self, out: &mut [u8]) -> Result<(), EntropyError> {
        #[cfg(all(
            any(target_os = "linux", target_os = "macos"),
            target_arch = "aarch64",
            test
        ))]
        if crate::timing_state::test_support::entropy_fault() {
            return Err(EntropyError);
        }
        getrandom::getrandom(out).map_err(|_| EntropyError)
    }
}
