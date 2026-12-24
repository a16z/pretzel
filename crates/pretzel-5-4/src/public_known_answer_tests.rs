//! Public profile, prefix, and verifier consistency checks for Pretzel-(5,4) + Tier 1.
use crate::{
    hashes::{PublicPrefixes, Xof},
    Ctx, PreparedPk,
};

#[test]
fn profile_key_and_prefix_consistency() {
    assert_eq!(crate::params::PROFILE_ID, b"PRETZEL-54-CP1");
    let ctx = Ctx::new();
    let pair = crate::keygen(&ctx).unwrap();
    assert_eq!(pair.pk.len(), crate::PUBLIC_KEY_BYTES);
    let delta = crate::dither_frame::expand(&pair.pk).unwrap();
    assert_eq!(delta.len(), crate::dither_frame::DITHER_COEFFICIENTS);
    let prefixes = PublicPrefixes::new(&pair.pk);
    let mu = prefixes.message_rep(b"", b"");
    assert_eq!(prefixes.verify_message_rep(b"", b""), mu);
    let salt = [0x42u8; 32];
    let labels = [0x11u8; crate::signature_codec::LABELS];
    assert_eq!(
        prefixes.challenge_bytes(&mu, &salt, &labels),
        prefixes.verify_challenge_bytes(&mu, &salt, &labels)
    );
    let key_seed: [u8; 64] = core::array::from_fn(|i| i as u8);
    let stream1 = Xof::new(
        crate::params::DOM_KEY,
        &[crate::params::PROFILE_ID, &key_seed],
    )
    .bytes::<64>();
    let stream2 = Xof::new(
        crate::params::DOM_KEY,
        &[crate::params::PROFILE_ID, &key_seed],
    )
    .bytes::<64>();
    assert_eq!(stream1, stream2);
    for bad_len in [pair.pk.len() - 1, pair.pk.len() + 1] {
        let mut wrong = vec![0u8; bad_len];
        let copy_len = bad_len.min(pair.pk.len());
        wrong[..copy_len].copy_from_slice(&pair.pk[..copy_len]);
        crate::direct_ntt_profile::without_expansion(|| assert!(PreparedPk::new(&wrong).is_err()));
    }
}

#[test]
fn public_release_paths_agree_on_roundtrip_and_reject_corruptions() {
    let ctx = Ctx::new();
    let pair = crate::keygen(&ctx).unwrap();
    let pk = PreparedPk::new(&pair.pk).unwrap();
    let signature = crate::sign(&ctx, &pair.sk, b"").unwrap();
    assert_eq!(signature.len(), 1804);
    let verifier = crate::scheme::verifier::PreparedVerifier::new(&ctx).unwrap();
    verifier.verify(&pk, b"", b"", &signature).unwrap();
    verifier
        .verify_reference(&pk, b"", b"", &signature)
        .unwrap();
    verifier
        .verify_serialized_complete(&pair.pk, b"", b"", &signature)
        .unwrap();
    assert!(verifier.verify(&pk, b"wrong", b"", &signature).is_err());
    assert!(verifier.verify(&pk, b"", b"wrong", &signature).is_err());
    for (position, count) in [(32 + 1472usize, 23u8), (32 + 1762, 8)] {
        let mut bad = signature.clone();
        bad[position] = count;
        assert!(verifier.verify(&pk, b"", b"", &bad).is_err());
        assert!(verifier.verify_reference(&pk, b"", b"", &bad).is_err());
    }
}
