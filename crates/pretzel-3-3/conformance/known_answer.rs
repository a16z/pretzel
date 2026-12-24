//! Prints the rank-three known-answer replay on public test seeds
//! (`write_known_answer_replay` in `known_answer_replay.rs`). The expected output is
//! `known-answer.txt`: 165525 bytes with SHA-256
//! 795a56eab3f9fcb49046c29aee092b87fdcbda85d774b3c5e7c0bf76ec099d38,
//! compared byte for byte by `scripts/run_native_checks.py golden`.
use std::io::Write;
fn main() {
    let mut out = std::io::stdout().lock();
    pretzel_3_3::scheme::prepared_signer::write_known_answer_replay(&mut out);
    out.flush().expect("stdout");
}
