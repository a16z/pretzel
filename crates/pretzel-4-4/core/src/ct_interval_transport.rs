const _: () = {
    assert!(
        crate::params::PROPOSAL_SHELL_LO >= 160464 && crate::params::PROPOSAL_SHELL_HI <= 178891
    );
    assert!(crate::params::ENV_NUM == 65612 && crate::params::ENV_DEN == 65536);
    assert!(
        crate::params::N == 256
            && crate::params::PROPOSAL_W0 == 9216
            && crate::params::WS == 196
            && crate::params::WE == 121
    );
    let expected = [
        0xb0b228484114f15au64,
        0x6c603974f155a268,
        0x87b1a47fe2d16524,
        0xffffe627b4c0a99d,
    ];
    let mut i = 0;
    while i < 4 {
        assert!(crate::params::THETA_NUM_LIMBS[i] == expected[i]);
        i += 1;
    }
};

// Exact-target Shuttle-style interval transport.
use crate::{ct_slots::Positions, fixed::Fx};
use zeroize::Zeroize;
#[cfg(test)]
use zeroize::Zeroizing;

// SAFETY: these symbols are in `libinterval_transport.a`, which the build script compiles and
// links. `pretzel44_interval_decision` is a C function of `interval-transport.c`. The other five
// are routines of `interval-erased-wrapper.S`: each calls the function of the same name with the
// suffix `_impl`, with the argument registers unchanged (`pretzel44_interval_coarse_step` also
// copies its one stack argument), then stores zero over a fixed range of stack below its frame,
// clears caller-saved registers and the flags, and leaves the callee's result in x0 where the
// function has one. `pretzel44_interval_batch_impl` is in `transport-tables.S` and executes SDOT;
// the other `_impl` functions are C, compiled from `interval-transport.c` and the files it
// includes. They are C and assembly and do not unwind.
// `Prepared::new`, `Prepared::batch` and `Prepared::finish` state the extents their callees use.
// The pointer contract of `pretzel44_interval_prepare_slots` is not stated here: it belongs with
// its one call, in `prepare`. The two functions declared for tests:
// `pretzel44_interval_coarse_step` writes three `u64` at `out`, reads `coeff[5..12]` and six `u64`
// at `raw`, reads and rewrites six rows of eight `u64` at `queue` and the `u64` at `rank`;
// `pretzel44_interval_decision` writes three `u64` at `out` and reads 35 rows of three `u64` at
// `coeff` and six `u64` at `raw`.
extern "C" {
    fn pretzel44_interval_batch(args: *const u64) -> u64;
    #[cfg(test)]
    fn pretzel44_interval_coarse_step(
        out: *mut u64,
        coeff: *const i64,
        b: u64,
        a: i64,
        x: i64,
        raw: *const u64,
        queue: *mut u64,
        rank: *mut u64,
        active: u64,
    );
    fn pretzel44_interval_finish_deferred(
        coeff: *const u64,
        b: u64,
        queue: *const u64,
        rank: u64,
    ) -> u64;

    fn pretzel44_interval_prepare_key(out: *mut u64, coarse: *mut i64, b: u64);
    fn pretzel44_interval_prepare_slots(raw: *const u64, out: *mut i64) -> u64;
    #[cfg(test)]
    fn pretzel44_interval_decision(
        out: *mut u64,
        coeff: *const u64,
        b: u64,
        a: i64,
        x: i64,
        raw: *const u64,
    );
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DeferredChecks {
    queue: [[u64; 8]; 6],
    rank: u64,
}
impl DeferredChecks {
    pub(crate) fn new() -> Self {
        Self {
            queue: [[0; 8]; 6],
            rank: 0,
        }
    }
}
impl Drop for DeferredChecks {
    fn drop(&mut self) {
        self.queue.zeroize();
        self.rank.zeroize();
    }
}
pub(crate) struct Prepared {
    b: u64,
    coeff: [[u64; 3]; 35],
    coarse: [i64; 12],
}
impl Drop for Prepared {
    fn drop(&mut self) {
        self.b.zeroize();
        self.coeff.zeroize();
        self.coarse.zeroize();
    }
}
impl Prepared {
    pub(crate) fn new(b: u64) -> Self {
        let mut value = Self {
            b,
            coeff: [[0; 3]; 35],
            coarse: [0; 12],
        };
        // SAFETY: the wrapper in `interval-erased-wrapper.S` calls
        // `pretzel44_interval_prepare_key_impl` (`interval-transport.c`) with its arguments
        // unchanged and then clears 4096 bytes of stack below its frame. The C function writes 35
        // rows of three `u64` at its first pointer and 12 `i64` at its second, and reads neither
        // before writing: exactly `value.coeff` and `value.coarse`, two distinct fields of a local.
        // It keeps no pointer. Base AArch64 instructions and NEON only.
        unsafe {
            pretzel44_interval_prepare_key(
                value.coeff.as_mut_ptr().cast(),
                value.coarse.as_mut_ptr(),
                b,
            );
        }
        value
    }

    pub(crate) fn batch(
        &self,
        slots: &Positions<'_>,
        xs: &[i64; 128],
        lambda: &Fx,
        abort: u64,
        deferred: &mut crate::ct_deferred::Deferred,
        checks: &mut DeferredChecks,
        packed: &crate::ct_gram_registers::Packed,
    ) -> u64 {
        const _: () = assert!(core::mem::size_of::<usize>() == 8);
        debug_assert_eq!(deferred.recorded, 0);
        let mut args = [
            slots.native_records() as u64,
            xs.as_ptr() as u64,
            lambda.0.as_ptr() as u64,
            self.coarse.as_ptr() as u64,
            deferred.glo.as_ptr() as u64,
            deferred.ghi.as_ptr() as u64,
            packed.high.as_ptr() as u64,
            deferred.idx.as_mut_ptr() as u64,
            deferred.sgn8.as_mut_ptr() as u64,
            checks.queue.as_mut_ptr() as u64,
            (&mut checks.rank as *mut u64) as u64,
            self.b,
            abort,
        ];
        let owner = crate::ct_erase::StackByteGuard::new(&mut args);
        // All fixed extents and the mutually disjoint mutable owners remain borrowed
        // throughout this call. The native wrapper erases its full call depth.
        // SAFETY: `owner` views the 13 words of `args`, aligned for `u64`, which the callee
        // (`pretzel44_interval_batch_impl` in `transport-tables.S`, behind its wrapper) reads. It
        // runs 128 slots. Through the addresses in `args` it reads the 128 records of 64 bytes of
        // `slots` (`Positions` holds `SECOND_ROWS = 128`), the 128 entries of `xs`, the seven limbs
        // of `lambda`, `self.coarse[5..12]`, the 128 bytes of `glo` and of `ghi` and the 64 bytes
        // of `packed.high`; it reads and writes the 128 bytes of `idx` and of `sgn8`; it reads and
        // rewrites the six rows of `checks.queue` and `checks.rank`. All of these are borrowed by
        // this function for the whole call, and the four written ones are distinct fields behind
        // exclusive borrows. SDOT needs FEAT_DotProd: the build script calls `require_dot_product`,
        // which refuses a target that does not enable `dotprod`.
        let out = unsafe { pretzel44_interval_batch(owner.as_ptr().cast()) };
        deferred.recorded = 128;
        out
    }

    #[cfg(test)]
    pub(crate) fn decide_deferred(
        &self,
        a: i64,
        x: i64,
        u: &Fx,
        active: u64,
        checks: &mut DeferredChecks,
    ) -> (u64, u64, u64) {
        let mut out = Zeroizing::new([0u64; 3]);
        unsafe {
            pretzel44_interval_coarse_step(
                out.as_mut_ptr(),
                self.coarse.as_ptr(),
                self.b,
                a,
                x,
                u.0.as_ptr(),
                checks.queue.as_mut_ptr().cast(),
                &mut checks.rank,
                active,
            );
        }
        (out[0], out[1], out[2])
    }
    pub(crate) fn finish(&self, checks: &DeferredChecks) -> u64 {
        // SAFETY: the wrapper in `interval-erased-wrapper.S` calls
        // `pretzel44_interval_finish_deferred_impl` with its arguments unchanged and then clears
        // 256 bytes of stack below its frame. The C function reads 35 rows of three `u64` at
        // `coeff` and all six rows of eight `u64` at `queue`, whatever `rank` is, and writes
        // nothing through them: exactly `self.coeff` and `checks.queue`. It keeps no pointer.
        unsafe {
            pretzel44_interval_finish_deferred(
                self.coeff.as_ptr().cast(),
                self.b,
                checks.queue.as_ptr().cast(),
                checks.rank,
            )
        }
    }
    #[cfg(test)]
    pub(crate) fn decide(&self, a: i64, x: i64, u: &Fx) -> (u64, u64, u64) {
        let mut out = Zeroizing::new([0u64; 3]);
        unsafe {
            pretzel44_interval_decision(
                out.as_mut_ptr(),
                self.coeff.as_ptr().cast(),
                self.b,
                a,
                x,
                u.0.as_ptr(),
            );
        }
        (out[0], out[1], out[2])
    }
}
pub(crate) fn prepare(slots: &Positions<'_>, out: &mut [i64; 128]) -> u64 {
    // SAFETY: `Positions` borrows `SECOND_ROWS` = 128 records of `WORDS` = 8 `u64`, and
    // `interval_coin_ptr` is word 1 of their flattened view, a pointer derived from that whole
    // view (128 * 8 = 1024 words). The callee is the wrapper of `interval-erased-wrapper.S`
    // around `pretzel44_interval_prepare_slots_impl` (`interval-transport.c`); the wrapper
    // does not use `raw` or `out`. Through `raw` the C function only reads, and what
    // it reads is `raw[8 * k]` to `raw[8 * k + 5]` for `k < 128`: words 1 to 6 of every
    // record, the last being `raw[1021]`, word 1022 of the view. `raw` has the alignment of
    // the records. The callee writes `out[0]` to `out[127]`, all of the exclusive borrow
    // `out`, and keeps neither pointer after it returns.
    unsafe { pretzel44_interval_prepare_slots(slots.interval_coin_ptr(), out.as_mut_ptr()) }
}

#[cfg(test)]
mod prepared_contract_tests {
    use super::*;
    #[test]
    fn warm_public_interval_coefficients_match_independent_oracle() {
        let actual = Prepared::new(160464);
        let expected: [[u64; 3]; 35] = [
            [293599671268, 0, 0],
            [18446738122333804151, 18446744073709551615, 18446744073709551615],
            [18445465857308537314, 18446744073709551615, 18446744073709551615],
            [18355779307547663998, 18446744073709551615, 18446744073709551615],
            [14165684435942866306, 18446744073709551615, 18446744073709551615],
            [17363901546084377327, 18446744073709551608, 18446744073709551615],
            [14484219322220061298, 18446744073709551568, 18446744073709551615],
            [6102275465731565033, 10075, 0],
            [1889971237942720431, 763424, 0],
            [7246463634093520665, 32638537, 0],
            [15780845789439404089, 841622999, 0],
            [13153968407302147519, 3206351528, 0],
            [8965145470694285347, 18446743160554597942, 18446744073709551615],
            [17809001706088137144, 18446692482388041771, 18446744073709551615],
            [11331504195581895294, 18445193483116508310, 18446744073709551615],
            [14568255102447419116, 18426045427540043148, 18446744073709551615],
            [2234767864213149176, 494700861874680023, 0],
            [2309095345558505675, 18155222615575165986, 1],
            [16363918222129788128, 6135389806860213140, 54],
            [8801007274932474124, 13759203256938399246, 575],
            [10572068328577982216, 16363863057519048021, 18446744073709538562],
            [3901579863614420245, 15106080885512181201, 18446744073708897491],
            [630880578351051175, 1902561206109952929, 18446744073698841804],
            [17195992926361037953, 14781682628187554577, 8541205],
            [5251644670489453301, 16025508571888843161, 3557900948],
            [18014942718715661736, 9520594988839021340, 54459015751],
            [3254868872196878164, 3870095624904460847, 18446744000273896617],
            [9764570180289276897, 13980702634424317267, 18446733775839529102],
            [5670265850066876910, 16696827116425279746, 18446683669796557587],
            [3122144378774465860, 3946628209962290416, 846002291105188],
            [12970539099280110097, 1674873201279986909, 5244568468492066],
            [12619697884008297745, 4120717111480899913, 18391228529283479636],
            [5598660191186218544, 10581952745648475081, 124288640829812716],
            [12328480186265283847, 3439162847414353357, 18370665285407075797],
            [5226429001031783759, 2051519396927598043, 6081173573753664],
        ];
        for (a, e) in actual.coeff.iter().zip(expected.iter()) {
            let mut d = [0u64; 3];
            let mut borrow = 0i128;
            for j in 0..3 {
                let x = a[j] as i128 - e[j] as i128 - borrow;
                d[j] = x as u64;
                borrow = (x >> 127) & 1;
            }
            assert!(
                d == [0, 0, 0] || d == [1, 0, 0] || d == [u64::MAX; 3],
                "coefficient mismatch {:?} {:?}",
                a,
                e
            );
        }
        let actual = Prepared::new(120000);
        let expected: [[u64; 3]; 35] = [
            [
                18446743974838519814,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446739268087662513,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446637771891076697,
                18446744073709551615,
                18446744073709551615,
            ],
            [3617468040137152, 0, 0],
            [466774425192084039, 0, 0],
            [3771966872324181096, 1, 0],
            [18247902358847684430, 24, 0],
            [
                7499363236559910796,
                18446744073709550933,
                18446744073709551615,
            ],
            [
                14244402198233525535,
                18446744073709473575,
                18446744073709551615,
            ],
            [
                15127952848640610031,
                18446744073706569636,
                18446744073709551615,
            ],
            [
                15948218877324316918,
                18446744073674596000,
                18446744073709551615,
            ],
            [3839279493872822530, 2284605788, 0],
            [6507000706510074530, 139593004743, 0],
            [1511798009638884597, 3050064283679, 0],
            [
                8079284236797487234,
                18446716407488159165,
                18446744073709551615,
            ],
            [
                16508767151127540126,
                18443012640902590038,
                18446744073709551615,
            ],
            [
                18249855329378727834,
                18353620529534479896,
                18446744073709551615,
            ],
            [8144386403574056031, 162461058375918208, 0],
            [14416670674467859488, 11101522526500733025, 3],
            [3669887626030863027, 4946112219294867445, 75],
            [
                8762962823301980335,
                17495771777829145399,
                18446744073709551180,
            ],
            [
                18129198097349806555,
                6513023458906782511,
                18446744073709509638,
            ],
            [
                12837077295654416339,
                9381191451889962293,
                18446744073709155106,
            ],
            [9750307373095127320, 5658838455914370168, 10256044],
            [3127177737974581532, 17864926353630354940, 196043046],
            [
                10499394292271746187,
                14444470039785191180,
                18446744072145364211,
            ],
            [
                17345555188983555985,
                12536928652853057625,
                18446744031088073950,
            ],
            [13268911771822602991, 12693389678335573539, 295600105226],
            [16014531756046279148, 9565012640946738757, 4286025591622],
            [
                13141742789561697570,
                5517851831868368204,
                18446686345493360931,
            ],
            [4912350409591892278, 10233614301880848699, 260315171431919],
            [
                8374918721852705731,
                17303486535655141849,
                18446216133846054148,
            ],
            [2976464936389886910, 4997807869588808857, 463248932584239],
            [
                16912032260693768739,
                8956449483020461287,
                18446605643795052481,
            ],
            [5739870004666983126, 5231665396138804858, 6054543083690],
        ];
        for (a, e) in actual.coeff.iter().zip(expected.iter()) {
            let mut d = [0u64; 3];
            let mut borrow = 0i128;
            for j in 0..3 {
                let x = a[j] as i128 - e[j] as i128 - borrow;
                d[j] = x as u64;
                borrow = (x >> 127) & 1;
            }
            assert!(
                d == [0, 0, 0] || d == [1, 0, 0] || d == [u64::MAX; 3],
                "coefficient mismatch {:?} {:?}",
                a,
                e
            );
        }
        let actual = Prepared::new(160000);
        let expected: [[u64; 3]; 35] = [
            [
                18446744073671199925,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446744070863972750,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446743942136232036,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446742400662031264,
                18446744073709551615,
                18446744073709551615,
            ],
            [339667205184218, 0, 0],
            [37419151336499498, 0, 0],
            [2182782537446944302, 0, 0],
            [12911446246657025371, 3, 0],
            [
                2566805877837713465,
                18446744073709551571,
                18446744073709551615,
            ],
            [
                10916227049898405876,
                18446744073709538159,
                18446744073709551615,
            ],
            [
                1746597625659789312,
                18446744073708679868,
                18446744073709551615,
            ],
            [
                5674855280455912297,
                18446744073680324048,
                18446744073709551615,
            ],
            [
                10123295408891928292,
                18446744073656732981,
                18446744073709551615,
            ],
            [8714037231715353038, 53894660612, 0],
            [761470370181286498, 3197851172443, 0],
            [11114761911772552894, 84060589570898, 0],
            [
                11722494223562070536,
                18446219435446488995,
                18446744073709551615,
            ],
            [
                11152114464654140822,
                18311025454822582556,
                18446744073709551615,
            ],
            [
                11017342456522811267,
                13366212836549008864,
                18446744073709551615,
            ],
            [
                1993770871907636517,
                5352840459150352048,
                18446744073709551613,
            ],
            [8612810789957146953, 3754531166777998270, 165],
            [7788161773515768155, 4992509979543853660, 7244],
            [12523469460365521327, 12225019426342926987, 73906],
            [
                4133145155396118343,
                16192731661579679013,
                18446744073706774438,
            ],
            [
                12781198608839880594,
                5521253205312769112,
                18446744073619058450,
            ],
            [
                16620707433208603171,
                18314117699370267406,
                18446744073579976603,
            ],
            [3777214807410592320, 17449027327943649868, 31060907520],
            [27665748358280214, 8067150352381042162, 256375716108],
            [
                8952640724473504583,
                15694316351545044011,
                18446737843437296827,
            ],
            [
                7635968797145260426,
                7001708543166549835,
                18446704529900611319,
            ],
            [5090779180580899396, 12613660078292269577, 959173738545599],
            [
                14863553525014048625,
                15328587166919304485,
                18441951365866689267,
            ],
            [17969966660841464065, 986889190478126434, 8643165850404708],
            [
                15627444708901054014,
                10163647568308416344,
                18441866778605979394,
            ],
            [11293217925413058636, 2960176022849267989, 383065629229430],
        ];
        for (a, e) in actual.coeff.iter().zip(expected.iter()) {
            let mut d = [0u64; 3];
            let mut borrow = 0i128;
            for j in 0..3 {
                let x = a[j] as i128 - e[j] as i128 - borrow;
                d[j] = x as u64;
                borrow = (x >> 127) & 1;
            }
            assert!(
                d == [0, 0, 0] || d == [1, 0, 0] || d == [u64::MAX; 3],
                "coefficient mismatch {:?} {:?}",
                a,
                e
            );
        }
        let actual = Prepared::new(200000);
        let expected: [[u64; 3]; 35] = [
            [58137, 0, 0],
            [2281882, 0, 0],
            [
                18446744073630254487,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446744048820794654,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446741388962522545,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446555529672823051,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18438689252844570936,
                18446744073709551615,
                18446744073709551615,
            ],
            [15712529842552355, 0, 0],
            [1405193638069314462, 2, 0],
            [5089032089595534606, 209, 0],
            [558437012431015165, 12315, 0],
            [6894004955491936423, 386348, 0],
            [
                17978613672177117899,
                18446744073702532534,
                18446744073709551615,
            ],
            [
                4370562882755856860,
                18446744071946096512,
                18446744073709551615,
            ],
            [
                8338626980346938685,
                18446743955342630388,
                18446744073709551615,
            ],
            [
                7284207980213632363,
                18446739869700683414,
                18446744073709551615,
            ],
            [
                7623858183973081608,
                18446728525179757233,
                18446744073709551615,
            ],
            [5690957219871283692, 7733044769541055, 0],
            [7727637768522482085, 483604719656631483, 0],
            [5587042322840424048, 13281238074452418457, 0],
            [
                3962442047180390912,
                17671581140580332866,
                18446744073709551612,
            ],
            [
                12199163873274860249,
                1964565990315683764,
                18446744073709550557,
            ],
            [
                10547764509710688120,
                13169697324042818307,
                18446744073709513329,
            ],
            [
                6054689638437094637,
                5169594960852794521,
                18446744073709246353,
            ],
            [12364233373439853596, 18097010637471311978, 22139160],
            [16770167548892818778, 7388931149358116905, 756830602],
            [14464217418901243179, 11760596944734202158, 2664807881],
            [
                18375293240622166907,
                8862245096607012686,
                18446743772091680264,
            ],
            [
                11609630588457208386,
                17441700458336980755,
                18446740051342181680,
            ],
            [2846342006124004297, 6233389201044577908, 59499646447104],
            [7957415327636775865, 6737577688802535058, 812606133794038],
            [
                18124099017099967913,
                16865760241903298264,
                18435289835081919896,
            ],
            [4565681695238712358, 17847018360111905755, 38567563902217634],
            [
                6255410724344771960,
                1141044580601374036,
                18410462081095390188,
            ],
            [1973886398090975808, 6986588990747708473, 4497952744108248],
        ];
        for (a, e) in actual.coeff.iter().zip(expected.iter()) {
            let mut d = [0u64; 3];
            let mut borrow = 0i128;
            for j in 0..3 {
                let x = a[j] as i128 - e[j] as i128 - borrow;
                d[j] = x as u64;
                borrow = (x >> 127) & 1;
            }
            assert!(
                d == [0, 0, 0] || d == [1, 0, 0] || d == [u64::MAX; 3],
                "coefficient mismatch {:?} {:?}",
                a,
                e
            );
        }
        let actual = Prepared::new(178891);
        let expected: [[u64; 3]; 35] = [
            [18446744044079723458, 18446744073709551615, 18446744073709551615],
            [18446742527466238387, 18446744073709551615, 18446744073709551615],
            [18446690081653651949, 18446744073709551615, 18446744073709551615],
            [18446411715800987896, 18446744073709551615, 18446744073709551615],
            [125342599708774274, 0, 0],
            [11815567417265430205, 0, 0],
            [8426404169442343206, 36, 0],
            [8113303292817791484, 1417, 0],
            [9644159775522996051, 28933, 0],
            [4176180960259809890, 18446744073708784621, 18446744073709551615],
            [1724436262234281132, 18446744073600922432, 18446744073709551615],
            [5452313686411011202, 18446744067791587844, 18446744073709551615],
            [14332988034087500479, 18446743873180425065, 18446744073709551615],
            [7952336625823744544, 18446740773748572014, 18446744073709551615],
            [12727588756145233044, 83788407980586, 0],
            [18118122426592827875, 8523556389649822, 0],
            [18390919553924697472, 332262307763595627, 0],
            [16340380948786043999, 6911129747253496170, 0],
            [7528464521347280367, 17920276361445297196, 18446744073709551615],
            [8069820663149563495, 14062692895126294813, 18446744073709551314],
            [15113392282613443427, 17407332672739686315, 18446744073709540667],
            [12312256572732852668, 939535167302630435, 18446744073709377092],
            [6624545628294503136, 5439252332701317347, 734041],
            [7617480338322829006, 7205764782501943810, 100271308],
            [12111615634403466097, 11510441130716225146, 2006110597],
            [15500651590096430861, 12370702362592423482, 6070806644],
            [16851977505807850869, 4657359652404168840, 18446743627411776717],
            [9688905218987670357, 16757193661043966878, 18446737056081730596],
            [15096131123430407249, 17497479894600752272, 10694018097191],
            [10635458651523355699, 16563279461027914485, 975908113913144],
            [10600661827846390894, 11261769460281539225, 1542545222389276],
            [1066862024685221806, 10060766539683806351, 18382857336234577267],
            [15039372454121059545, 379208315470170523, 203217812824373557],
            [4756579445395952515, 2726783526900768176, 18285629304207352544],
            [2739277948294380646, 1107018517444505893, 16103446630201071],
        ];
        for (a, e) in actual.coeff.iter().zip(expected.iter()) {
            let mut d = [0u64; 3];
            let mut borrow = 0i128;
            for j in 0..3 {
                let x = a[j] as i128 - e[j] as i128 - borrow;
                d[j] = x as u64;
                borrow = (x >> 127) & 1;
            }
            assert!(
                d == [0, 0, 0] || d == [1, 0, 0] || d == [u64::MAX; 3],
                "coefficient mismatch {:?} {:?}",
                a,
                e
            );
        }
    }
}

#[cfg(test)]
#[path = "centered6_tests.rs"]
mod centered6_tests;
