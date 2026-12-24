const _: () = {
    assert!(
        crate::params::PROPOSAL_SHELL_LO >= 187575 && crate::params::PROPOSAL_SHELL_HI <= 205641
    );
    assert!(crate::params::ENV_NUM == 65562 && crate::params::ENV_DEN == 65536);
    assert!(
        crate::params::N == 256
            && crate::params::PROPOSAL_W0 == 9216
            && crate::params::WS == 196
            && crate::params::WE == 121
    );
    let expected = [
        0xac30602c2d39a7b3u64,
        0x5a9b4f0490d47951,
        0x238dffa843119301,
        0xffffebfb3790ef12,
    ];
    let mut i = 0;
    while i < 4 {
        assert!(crate::params::THETA_NUM_LIMBS[i] == expected[i]);
        i += 1;
    }
};

use zeroize::Zeroize;

// SAFETY: contract of the wrapper in `interval-erased-wrapper.S`, which calls
// `pretzel55_interval_prepare_key_impl` (`interval-transport.c`) with its arguments unchanged
// and then clears a fixed range of stack below its frame. The C function writes 35 rows of three
// `u64` at `out` and at most 12 `i64` at `coarse`; `b` is a value. It keeps no pointer.
extern "C" {
    fn pretzel55_interval_prepare_key(out: *mut u64, coarse: *mut i64, b: u64);
}

pub(crate) struct Prepared {
    coeff: [[u64; 3]; 35],
    coarse: [i64; 12],
}
impl Drop for Prepared {
    fn drop(&mut self) {
        self.coeff.zeroize();
        self.coarse.zeroize();
    }
}
impl Prepared {
    pub(crate) fn coarse_coefficients(&self) -> &[i64; 12] {
        &self.coarse
    }

    pub(crate) fn new(b: u64) -> Self {
        assert!(
            (187575..=205641).contains(&b),
            "Pretzel-(5,4) interval shell"
        );
        let mut value = Self {
            coeff: [[0; 3]; 35],
            coarse: [0; 12],
        };
        // SAFETY: `value.coeff` is `[[u64; 3]; 35]` and `value.coarse` is `[i64; 12]`, which cover
        // what the routine writes; they are distinct fields of a local.
        unsafe {
            pretzel55_interval_prepare_key(
                value.coeff.as_mut_ptr().cast(),
                value.coarse.as_mut_ptr(),
                b,
            );
        }
        value
    }
}

#[cfg(test)]
mod prepared_contract_tests {
    use super::*;
    #[test]
    // Keep the explicit lane order and index schedule of the kernel and its oracle.
    #[allow(clippy::needless_range_loop)]
    fn coefficients_match_recorded_fixture() {
        let data = include_bytes!("coarse-coefficient-fixtures.bin");
        let mut checked = 0usize;
        for record in data.chunks_exact(8 + 35 * 24) {
            let b = u64::from_le_bytes(record[..8].try_into().unwrap());
            if !(187575..=205641).contains(&b) {
                continue;
            }
            let actual = Prepared::new(b);
            for (i, words) in actual.coeff.iter().enumerate() {
                for j in 0..3 {
                    let offset = 8 + 24 * i + 8 * j;
                    let expected =
                        u64::from_le_bytes(record[offset..offset + 8].try_into().unwrap());
                    assert_eq!(words[j], expected, "b={b}, coefficient={i}, limb={j}");
                }
            }
            checked += 1;
        }
        assert!(checked > 0);
        // Also verify both endpoints of the (5,4) shell initialize cleanly.
        let _ = Prepared::new(187575);
        let _ = Prepared::new(205641);
    }
}

#[cfg(test)]
#[path = "centered10_tests.rs"]
mod centered10_tests;
