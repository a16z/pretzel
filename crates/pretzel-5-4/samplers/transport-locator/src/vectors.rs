use super::*;

#[test]
fn bigint_geometry_boundaries() {
    // Out-of-range below -332 is always bad.
    for raw in [[0u64; 6], [1, 0, 0, 0, 0, 0], [u64::MAX; 6]] {
        assert!(refine(&raw, -333).bad);
    }
    // Zero coin is always bad at every boundary.
    for n in [-332i64, -1, 0, 1, 1000, 223069484] {
        assert!(refine(&[0u64; 6], n).bad, "zero coin at n={n}");
    }
    // Lower boundary n = -332: M * theta^332 > 1, so max coin [u64::MAX; 6] falls on <= side (-332),
    // while small coin [1,0,0,0,0,0] falls on > side (-331).
    assert_eq!(
        refine(&[1, 0, 0, 0, 0, 0], -332),
        Result384 {
            value: -331,
            boundary: -332,
            bad: false,
        }
    );
    assert_eq!(
        refine(&[u64::MAX; 6], -332),
        Result384 {
            value: -332,
            boundary: -332,
            bad: false,
        }
    );
    // Boundary n = 0: threshold is 1/M = 65536/65562.
    assert_eq!(
        refine(&[1, 0, 0, 0, 0, 0], 0),
        Result384 {
            value: 1,
            boundary: 0,
            bad: false,
        }
    );
    assert_eq!(
        refine(&[u64::MAX; 6], 0),
        Result384 {
            value: 0,
            boundary: 0,
            bad: false,
        }
    );
    // Upper boundary n = 223069484: theta^223069484 / M ~ 1.000001 * 2^-384.
    // raw=[1,0,..] lands inside the 55-ULP guard band (bad=true); raw=[100,0,..] is cleanly above.
    assert!(refine(&[1, 0, 0, 0, 0, 0], 223069484).bad);
    assert_eq!(
        refine(&[100, 0, 0, 0, 0, 0], 223069484),
        Result384 {
            value: 223069484,
            boundary: 223069484,
            bad: false,
        }
    );
    assert_eq!(
        refine(&[u64::MAX; 6], 223069484),
        Result384 {
            value: 223069484,
            boundary: 223069484,
            bad: false,
        }
    );
    // Out-of-range above 223069484 is always bad.
    for raw in [[0u64; 6], [1, 0, 0, 0, 0, 0], [u64::MAX; 6]] {
        assert!(refine(&raw, 223069485).bad);
    }
}
