# Paper

[pretzel.pdf](pretzel.pdf) is the paper that specifies the scheme implemented in
this repository:

**Pretzel: Compact Lattice Signatures from Module-LWE and Module-SIS**,
by Alberto Centelles Hidalgo, Justin Thaler and Markos Georghiades (65 pages).

The paper is licensed under the
[Creative Commons Attribution 4.0 International License](https://creativecommons.org/licenses/by/4.0/);
its text is in [LICENSE-CC-BY-4.0](LICENSE-CC-BY-4.0). The PDF itself carries
no licence statement; this file and the repository README are where the
licence is stated.
The code in this repository is licensed separately; see the
[repository README](../README.md#license).

SHA-256 of the file:
`ae486427e1cedf6aac697509c41a04b31cba0837e81d4cde27df67e37b608d3d`.

## How the code refers to it

- Section 4, "Pretzel Construction", defines key generation, signing,
  verification and the canonical signature encoding (Section 4.4).
- Appendix D, "Exact Constants, Local-Label Recovery, and Public-Matrix Spread",
  records the exact dyadic target bases, bounded dither expansion, local-label
  recovery certificate, and spread bounds; `crates/pretzel-4-4/kat/pretzel-kat.txt`
  is the known-answer file for Pretzel-(4,4).
- Appendix H gives the parameters and timings of Pretzel-(3,3), and Appendix I
  those of Pretzel-(5,5).

The signature and public-key sizes in the paper's tables (1135 and 1326 bytes
for Pretzel-(3,3), 1326 and 1742 for Pretzel-(4,4), 1870 and 2158 for
Pretzel-(5,5)) are the constants `SIGNATURE_BYTES` and `PUBLIC_KEY_BYTES` of
the three crates.

The timing figures are in Section 7 and in Appendices H.2 and I.4.
[bench/mldsa-comparison](../bench/mldsa-comparison) measures the same
operation rows against ML-DSA, on a hosted runner when its workflow is
started by hand.
