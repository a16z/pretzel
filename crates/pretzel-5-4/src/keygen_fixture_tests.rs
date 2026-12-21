//! Deterministic key-generation reproducibility and entropy-failure contract for Pretzel-(5,4) + Tier 1.
use crate::{Ctx, EntropyError, EntropySource};

struct Tape {
    state: u64,
    calls: Vec<usize>,
}
impl EntropySource for Tape {
    fn fill(&mut self, out: &mut [u8]) -> Result<(), EntropyError> {
        self.calls.push(out.len());
        for b in out {
            self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            *b = (z ^ (z >> 31)) as u8;
        }
        Ok(())
    }
}

#[test]
fn deterministic_keygen_is_reproducible_and_valid_across_64_seeds() {
    let ctx = Ctx::new();
    for seed in 0..64u64 {
        let mut t1 = Tape {
            state: seed,
            calls: Vec::new(),
        };
        let mut t2 = Tape {
            state: seed,
            calls: Vec::new(),
        };
        let k1 = crate::keygen_with_entropy(&ctx, &mut t1).unwrap();
        let k2 = crate::keygen_with_entropy(&ctx, &mut t2).unwrap();
        assert_eq!(k1.pk.len(), crate::PUBLIC_KEY_BYTES);
        assert_eq!(k1.sk.len(), crate::SECRET_KEY_BYTES);
        assert_eq!(k1.pk, k2.pk, "public key seed {seed}");
        assert_eq!(k1.sk.as_ref(), k2.sk.as_ref(), "secret key seed {seed}");
        assert_eq!(t1.calls, t2.calls, "entropy calls seed {seed}");
        assert!(t1.calls.len() >= 3);
        assert_eq!(&t1.calls[..2], &[32, 32]);
        assert!(t1.calls[2..].iter().all(|&n| n == 64));
        let psk = crate::PreparedSk::new(&k1.sk).unwrap();
        assert_eq!(psk.public_key(), k1.pk.as_slice());
        assert!(crate::PreparedPk::new(&k1.pk).is_ok());
    }
}

/// Fails every request from the `fail_from`-th on, counting each attempt.
struct FailFrom {
    tape: Tape,
    fail_from: usize,
    sizes: Vec<usize>,
}
impl EntropySource for FailFrom {
    fn fill(&mut self, out: &mut [u8]) -> Result<(), EntropyError> {
        self.sizes.push(out.len());
        if self.sizes.len() >= self.fail_from {
            return Err(EntropyError);
        }
        self.tape.fill(out)
    }
}

#[test]
fn last_keyseed_request_failure_is_not_retried() {
    let ctx = Ctx::new();
    for seed in 0..4u64 {
        let source = |fail_from| FailFrom {
            tape: Tape {
                state: seed,
                calls: Vec::new(),
            },
            fail_from,
            sizes: Vec::new(),
        };
        let mut clean = source(usize::MAX);
        crate::keygen_with_entropy(&ctx, &mut clean).unwrap();
        let requests = clean.sizes.len();
        assert_eq!(clean.sizes[requests - 1], 64, "seed {seed}");
        let mut failing = source(requests);
        assert!(matches!(
            crate::keygen_with_entropy(&ctx, &mut failing),
            Err(crate::Error::RngFailure)
        ));
        assert_eq!(failing.sizes, clean.sizes, "seed {seed}");
        let mut guarded = source(requests + 1);
        crate::keygen_with_entropy(&ctx, &mut guarded).unwrap();
        assert_eq!(guarded.sizes, clean.sizes, "seed {seed}");
    }
}
