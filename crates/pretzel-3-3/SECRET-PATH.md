# Packing of the secret polynomials in key generation, Pretzel-(3,3)

This note states what the source guarantees about the secret coefficients
between sampling and the returned secret key. It is a statement about the Rust
source. It is not a review of the emitted machine code.

## Owners

| Data | Owner and erasure |
| --- | --- |
| Raw secret XOF words | `raw: KeygenSecretWords<{(ELL + M) * 8}>` in `scheme.rs`; erased through `ct_erase::erase_struct_words` when it leaves scope, on return, error and unwinding. |
| Secret and error spectra | `s0_ntt: Zeroizing<[CompactPoly; ELL]>` and `e_ntt: Zeroizing<[CompactPoly; M]>` in `scheme.rs`; erased when they leave scope, on return, error and unwinding. |
| Public vector $b = A_0 s_0 + e$ | computed directly in the NTT domain by `neon::dot_compact_plus_e_into` into `b_hat: [[i16; N]; M]`; intermediate products remain in NEON registers and $A_0 s_0$ is never materialized in memory. |
| Packed coefficients | `packed: [u64; (ELL + M) * 8]` wrapped in `ct_erase::StackByteGuard` (384 bytes) in `scheme.rs`. `pack_cbd1_trits_from_words` writes each byte directly from `raw` and `StackByteGuard::drop` erases the backing words. |
| Serialized secret key | `sk: Zeroizing<Vec<u8>>`, allocated once with `Vec::with_capacity(14 + SK_BYTES)` including the profile tag, so appending never reallocates. |
| Returned secret key | wrapped in `GuardedDrop`, whose destructor erases the vector with the timing guard held, also on unwinding. |
| Seeds and PRF key | `Zeroizing` buffers; the matrix seed is also public-key data. |

Every fallible step of key generation (entropy requests, dither setup) happens
before packing, so no error return exists while the packed owner is live. On
an unwinding panic the owners are erased in reverse order of creation. An
abort or process termination runs no destructor.

## Fixed work

`pack_cbd1_trits_from_words` maps each raw 2-bit CBD1 lane $(a, b)$ of `raw` to
its trit encoding (`00 -> 00`, `01 -> 01`, `10 -> 10`, `11 -> 00`) using
`m = (w & (w >> 1)) & 0x5555_5555_5555_5555; w ^ m ^ (m << 1)`, and writes all
`(ELL + M) * 8` 64-bit words in fixed order with no table lookup, branch or
assertion on secret values. The shell norm `cbd1_norm2_words` similarly runs a
fixed-length SWAR reduction over the raw words.

## Limits

Scalar temporaries, registers and copies that the compiler places on the stack
have no owner of their own and are not erased by the source. This crate has no
stack scrub at its key-generation entry, with or without the Cargo feature
`stack-wipe`. The properties above are claims about
the source; the emitted instructions are not certified.
