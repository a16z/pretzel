# Paper

[pretzel.pdf](pretzel.pdf) is the paper that specifies the scheme implemented in
this repository:

**Pretzel: Compact Lattice Signatures from Module-LWE and Module-SIS**,
by Alberto Centelles Hidalgo, Justin Thaler and Markos Georghiades (73 pages).

The paper is licensed under the
[Creative Commons Attribution 4.0 International License](https://creativecommons.org/licenses/by/4.0/);
its text is in [LICENSE-CC-BY-4.0](LICENSE-CC-BY-4.0). The PDF itself carries
no licence statement; this file and the repository README are where the
licence is stated.
The code in this repository is licensed separately; see the
[repository README](../README.md#license).

SHA-256 of the file:
`4836da78f6b9be18f7fefd49c9115f3c0c419aa2f693c75b8219c341e28a294a`.

## How the code refers to it

- Section 4, "Pretzel Construction", defines key generation, signing,
  verification and the canonical signature encoding (Section 4.3).
- Appendix D, "Exact Constants, Local-Label Recovery, and Public-Matrix Spread",
  records the exact dyadic target bases, bounded dither expansion, local-label
  recovery certificate, and spread bounds; `crates/pretzel-4-3/kat/pretzel-kat.txt`
  is the known-answer file for Pretzel-(4,3).
- Appendix G gives four-model (classical and quantum) lattice security estimates
  for all three parameter sets, Appendix H gives the parameters, encodings, and
  timings of Pretzel-(3,3) and Pretzel-(5,4), and Appendix I records the
  benchmark harness and cleanup parity details.

The signature and public-key sizes in the paper's tables (1135 and 1280 bytes
for Pretzel-(3,3), 1287 and 1280 for Pretzel-(4,3), 1804 and 1696 for
Pretzel-(5,4)) are the constants `SIGNATURE_BYTES` and `PUBLIC_KEY_BYTES` of
the three crates.

The timing figures are in Section 7 and in Appendices H.3 and I.
[bench/mldsa-comparison](../bench/mldsa-comparison) measures the same
operation rows against ML-DSA, on a hosted runner when its workflow is
started by hand.
