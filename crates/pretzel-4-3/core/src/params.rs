// The key check, the weights and the base theta below are those of the paper, Appendix D.1.
//! Rank-four mathematical parameters and internal codec capacities.
//! `PROFILE_ID` below is the format identifier `dither_frame::PROFILE`.

/// Modulus.
pub const Q: i32 = 7681;
/// Ring degree.
pub const N: usize = 256;
/// Module shape (ell, m).
pub const ELL: usize = 4;
pub const M: usize = 3;
/// Total coordinates of a full response: leading + secret + error blocks.
pub const DIM: usize = N + ELL * N + M * N; // 2048

/// Energy weights (616/s_i)^2 for s = (4, 44, 56). These s_i were the widths under an earlier
/// base, e^{-1/(2 * 616^2)}; the theta below has -1/ln(theta) of about 649149.51, not 758912.
pub const W0: u64 = 23716;
pub const WS: u64 = 196;
pub const WE: u64 = 121;
/// Proposal metric only. W0 and SHELL_* keep the accepted key law.
pub const PROPOSAL_W0: u64 = 9216;
pub const PROPOSAL_SHELL_LO: u64 = SHELL_LO - W0 + PROPOSAL_W0;
pub const PROPOSAL_SHELL_HI: u64 = SHELL_HI - W0 + PROPOSAL_W0;
const _: () = assert!(PROPOSAL_SHELL_LO == 148009 && PROPOSAL_SHELL_HI == 164055);

/// Lower key-shell cutoff (keygen restarts below it, like the upper cap).
/// Exact binomial window for (ell=4, m=3) with eta_shell = 0.0240815.
pub const SHELL_LO: u64 = 162_509;

pub const SHELL_HI: u64 = 178_555;

/// Bound on the weighted inner products of the mask with the rotated key. Only test code
/// reads it: the test oracle of `correlation.rs` requires `P > 2 * SHELL_DOT_BOUND` and
/// asserts the bound.
/// 264 is 136, the largest leading value in the sampler's table, plus at most 128 updates
/// (tested in `ct_rarequeue.rs`). 1322 is 1194 + 128, where 1194 is the largest error value
/// in the tables under the theta below; the secret table ends at 938. Each update moves a
/// coordinate by at most 1. The product bounds the inner product for every key in the
/// shell: the leading polynomial of a key is 1, which gives the first term, and for a
/// ternary key the weighted count of nonzero coefficients above the leading weight, 196
/// for each secret one and 121 for each error one, is at most `SHELL_HI - W0`.
/// The signer holds less than the table values: it samples through alias and tree tables
/// built from the 192-bit prefixes of the table bounds, produces a value only for a draw
/// strictly inside the cell between two consecutive prefixes, and aborts the attempt on a
/// draw on a cell boundary. So it emits at most 94 (leading), 650 (secret) and 826
/// (error), and an aborted attempt holds at most 662 and 836.
pub const SHELL_DOT_BOUND: u64 = PROPOSAL_W0 * 264 + 1322 * (SHELL_HI - W0);
const _: () = assert!(SHELL_DOT_BOUND == 207130182 && SHELL_DOT_BOUND < (1 << 31));

/// Quantizer levels.
pub const LQ: i32 = 34;

/// Generic coefficient caps of the signer: the bounds of its cap test and of the score tables.
/// The paper states them and the format limits below; the two layers are kept apart.
pub const CAP_INF_HEAD: i32 = 288;
pub const CAP_INF_RES: i32 = 451;
/// Limits of the signature format: what the encoding carries and the verifier accepts (leading
/// polynomial, other head polynomials, residual). The paper states them.
pub const FORMAT_HEAD_LIMIT_LEAD: i32 = 288;
pub const FORMAT_HEAD_LIMIT: i32 = 255;
pub const FORMAT_RES_LIMIT: i32 = 450;
const _: () = assert!(FORMAT_HEAD_LIMIT_LEAD <= CAP_INF_HEAD);
const _: () = assert!(FORMAT_HEAD_LIMIT <= CAP_INF_HEAD);
const _: () = assert!(FORMAT_RES_LIMIT <= CAP_INF_RES);
/// Squared Euclidean caps (m=3 -> beta_MSIS = 2*sqrt(1420^2 + 2550^2) < 5838).
pub const CAP_EUC2_HEAD: u64 = 1420 * 1420;
pub const CAP_EUC2_RES: u64 = 2550 * 2550;
/// Base Q20 secant cap under W_HEAD/W_RES weights (12, 4); scaled by 3x this certifies
/// auxiliary MLWE (eta_r=6, eta_h=18) weights (36, 12) with log2(kappa) = 69.00.
pub const CAP_Q20: u64 = 24_117_248;
/// Hint alphabet bound.
pub const HINT_MAX: i32 = 3;

pub const ENV_NUM: u64 = 65_571;

pub const ENV_DEN: u64 = 65_536;

/// theta numerator, little-endian u64 limbs of the specified dyadic constant
/// 0xffffe627b4c0a99d87b1a47fe2d165246c603974f155a268b0b228484114f15a
/// (paper, Appendix D.1).
pub const THETA_NUM_LIMBS: [u64; 4] = [
    0xb0b228484114f15a,
    0x6c603974f155a268,
    0x87b1a47fe2d16524,
    0xffffe627b4c0a99d,
];

/// Wire sizes.
pub const SALT_BYTES: usize = 32;

pub const RESP_FIELD_BYTES: usize = 1174;

pub const HINT_FIELD_BYTES: usize = 113;

pub const SIG_BYTES: usize = SALT_BYTES + RESP_FIELD_BYTES + HINT_FIELD_BYTES; // internal codec: 1319

pub const PK_B_BYTES: usize = M * N * 13 / 8; // 1248; no padding bits
pub const CORE_PK_BYTES: usize = 32 + PK_B_BYTES; // 1280

pub const PK_BYTES: usize = CORE_PK_BYTES; // deterministic dither (no stored dither seed)
pub const TRIT_COUNT: usize = (ELL + M) * N; // 1792
pub const TRIT_BYTES: usize = TRIT_COUNT / 4; // 448
pub const CORE_SK_BYTES: usize = 32 + TRIT_BYTES + 32 + 32; // seed_A + trits + prf + pk hash

pub const SK_BYTES: usize = CORE_SK_BYTES; // 544 (deterministic dither)

/// Signing gives up after this many attempts (paper, Section 4.4).
pub const MAX_ATTEMPTS: u32 = 512;

pub const PROFILE_ID: &[u8] = crate::dither_frame::PROFILE;

/// Domain separators. `hashes::Xof::new` length-prefixes every part after the domain with a
/// u64; the message and challenge hashes of `public_common_prefix.rs` absorb their domain
/// and seed without a length. These strings are bound into keys and signatures and cannot
/// change; the names inside them are historical.
pub const DOM_MATRIX: &[u8] = b"LILT-AC-3:matrix";
pub const DOM_KEY: &[u8] = b"LILT-AC-3:key";
pub const DOM_MSG: &[u8] = b"LILT-AC-3:msg";
pub const DOM_DITH: &[u8] = b"LILT-DITH-v2";
pub const DOM_CHAL: &[u8] = b"LILT-AC-3:chal";
pub const DOM_SALT: &[u8] = b"LILT-AC-3:salt";
pub const DOM_ATTEMPT: &[u8] = b"LILT-AC-3:attempt";

pub const DOM_MASK_LEAD: &[u8] = b"LILT-RQ40-LM-1:mask-lead";

pub const DOM_MASK_SEC: &[u8] = b"LILT-RQ40-LM-1:mask-secret";

pub const DOM_MASK_ERR: &[u8] = b"LILT-RQ40-LM-1:mask-error";
pub const DOM_TRANSPORT: &[u8] = b"LILT-AC-3:transport";
pub const DOM_DUMMY: &[u8] = b"LILT-AC-3:dummy";

/// Exported key wire sizes (externalized parameter-set ID, deterministic dither).
pub const PUBLIC_KEY_WIRE_BYTES: usize = PK_BYTES;

pub const SECRET_KEY_WIRE_BYTES: usize = SK_BYTES;
