//! Deterministic signature reproducibility and entropy history across 4 keys x 8 cases.
use super::*;
#[test]
fn fixed_signature_vectors_and_entropy_history() {
    let ctx = Ctx::new();
    let verifier = super::super::super::verifier::PreparedVerifier::new(&ctx).unwrap();
    let mut scratch = SigningScratch::new();
    for key_index in 0..4u64 {
        let key_bytes = key_index.to_le_bytes();
        let mut entropy = Tape {
            x: Xof::new(
                b"PRETZEL-54-CP1-CONFORMANCE-KEY-v1",
                &[&key_bytes, &0u64.to_le_bytes()],
            ),
            sizes: vec![],
        };
        let pair = keygen_with_entropy(&ctx, &mut entropy).unwrap();
        assert_eq!(pair.pk.len(), PUBLIC_KEY_WIRE_BYTES);
        let key = PreparedSk::new(&pair.sk).unwrap();
        for case in 0..8u64 {
            let case_bytes = case.to_le_bytes();
            let context = match case % 3 {
                0 => vec![],
                1 => b"speed-conformance".to_vec(),
                _ => vec![0, 255, key_index as u8, case as u8],
            };
            let mut message = vec![0; [0, 32, 4096][(case as usize / 3) % 3]];
            Xof::new(
                b"PRETZEL-54-CP1-CONFORMANCE-MESSAGE-v1",
                &[&key_bytes, &case_bytes],
            )
            .fill(&mut message);
            let mut tape1 = Tape {
                x: Xof::new(
                    b"PRETZEL-54-CP1-CONFORMANCE-SIGN-v1",
                    &[&key_bytes, &case_bytes],
                ),
                sizes: vec![],
            };
            let mut tape2 = Tape {
                x: Xof::new(
                    b"PRETZEL-54-CP1-CONFORMANCE-SIGN-v1",
                    &[&key_bytes, &case_bytes],
                ),
                sizes: vec![],
            };
            let r1 = sign_prepared_using(&ctx, &key, &mut scratch, &context, &message, &mut tape1)
                .unwrap();
            let r2 = sign_prepared_using(&ctx, &key, &mut scratch, &context, &message, &mut tape2)
                .unwrap();
            assert_eq!(r1, r2);
            assert_eq!(r1.0.len(), SIGNATURE_BYTES);
            assert_eq!(tape1.sizes, vec![64; r1.1 as usize]);
            assert!(scratch.is_erased());
            verifier
                .verify(&key.ppk, &context, &message, &r1.0)
                .unwrap();
            verifier
                .verify_reference(&key.ppk, &context, &message, &r1.0)
                .unwrap();
        }
    }
}
