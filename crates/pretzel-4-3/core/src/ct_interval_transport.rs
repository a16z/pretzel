const _: () = {
    assert!(
        crate::params::PROPOSAL_SHELL_LO >= 148009 && crate::params::PROPOSAL_SHELL_HI <= 164055
    );
    assert!(crate::params::ENV_NUM == 65571 && crate::params::ENV_DEN == 65536);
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

// SAFETY: these symbols are in `libpretzel43_native.a`, which the build script compiles and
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
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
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
        assert!(
            (100_380..=230_053).contains(&b),
            "interval key energy out of table range"
        );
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
            [
                18446738122333804151,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18445465857308537314,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18355779307547663998,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                14165684435942866306,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                17363901546084377327,
                18446744073709551608,
                18446744073709551615,
            ],
            [
                14484219322220061298,
                18446744073709551568,
                18446744073709551615,
            ],
            [6102275465731565033, 10075, 0],
            [1889971237942720431, 763424, 0],
            [7246463634093520665, 32638537, 0],
            [15780845789439404089, 841622999, 0],
            [13153968407302147519, 3206351528, 0],
            [
                8965145470694285347,
                18446743160554597942,
                18446744073709551615,
            ],
            [
                17809001706088137144,
                18446692482388041771,
                18446744073709551615,
            ],
            [
                11331504195581895294,
                18445193483116508310,
                18446744073709551615,
            ],
            [
                14568255102447419116,
                18426045427540043148,
                18446744073709551615,
            ],
            [2234767864213149176, 494700861874680023, 0],
            [2309095345558505675, 18155222615575165986, 1],
            [16363918222129788128, 6135389806860213140, 54],
            [8801007274932474124, 13759203256938399246, 575],
            [
                10572068328577982216,
                16363863057519048021,
                18446744073709538562,
            ],
            [
                3901579863614420245,
                15106080885512181201,
                18446744073708897491,
            ],
            [
                630880578351051175,
                1902561206109952929,
                18446744073698841804,
            ],
            [17195992926361037953, 14781682628187554577, 8541205],
            [5251644670489453301, 16025508571888843161, 3557900948],
            [18014942718715661736, 9520594988839021340, 54459015751],
            [
                3254868872196878164,
                3870095624904460847,
                18446744000273896617,
            ],
            [
                9764570180289276897,
                13980702634424317267,
                18446733775839529102,
            ],
            [
                5670265850066876910,
                16696827116425279746,
                18446683669796557587,
            ],
            [3122144378774465860, 3946628209962290416, 846002291105188],
            [12970539099280110097, 1674873201279986909, 5244568468492066],
            [
                12619697884008297745,
                4120717111480899913,
                18391228529283479636,
            ],
            [
                5598660191186218544,
                10581952745648475081,
                124288640829812716,
            ],
            [
                12328480186265283847,
                3439162847414353357,
                18370665285407075797,
            ],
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
        let actual = Prepared::new(160465);
        let expected: [[u64; 3]; 35] = [
            [293468150899, 0, 0],
            [
                18446738119175551330,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18445465917619296003,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18355791478359965813,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                14166496837182990091,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                17399687964083317386,
                18446744073709551608,
                18446744073709551615,
            ],
            [
                15500684659119492893,
                18446744073709551568,
                18446744073709551615,
            ],
            [12433680037887910750, 10075, 0],
            [62272815262426012, 763356, 0],
            [5992785995445104078, 32633756, 0],
            [6396759322477073087, 841434170, 0],
            [3200400789222146077, 3201868073, 0],
            [
                11139450863296796730,
                18446743160538934665,
                18446744073709551615,
            ],
            [
                18371560158018352781,
                18446692486468173997,
                18446744073709551615,
            ],
            [
                7155848345935555410,
                18445193692912664353,
                18446744073709551615,
            ],
            [
                8110928208854821752,
                18426051139659250899,
                18446744073709551615,
            ],
            [6782104667447161357, 494769580146845341, 0],
            [10844311542605390981, 18153750478410771505, 1],
            [10844424188103082829, 6038407291169858798, 54],
            [15736369410137298786, 11411323930654936834, 575],
            [
                15226266043571063469,
                12992015550656783990,
                18446744073709538561,
            ],
            [
                9555066575715584940,
                2296839353913441653,
                18446744073708897515,
            ],
            [
                13790639708972220996,
                3481001977487809216,
                18446744073698842808,
            ],
            [7671991719739992597, 8220473794163790123, 8555166],
            [17200315497913929782, 5947729146737455039, 3557891622],
            [8272194851996077304, 9381454740420901723, 54455822877],
            [
                10200491692568110376,
                6847254909279371600,
                18446744000234543115,
            ],
            [
                18088803072245370224,
                11350433102911355998,
                18446733775881162271,
            ],
            [
                14421426844136615846,
                360663663983288060,
                18446683674222673842,
            ],
            [8790274676046334664, 18000341939313549864, 846021120137177],
            [1099981155833155023, 4415878267208689600, 5244388654376114],
            [
                728847779669980132,
                6300265137197767311,
                18391227835705586645,
            ],
            [7735246331464304364, 7278235981927121310, 124292574006636307],
            [
                5730780812852516656,
                10455685760208290351,
                18370661763122369528,
            ],
            [14112031009109560158, 670973755790822135, 6081532916213641],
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
        let actual = Prepared::new(170000);
        let expected: [[u64; 3]; 35] = [
            [
                18446743994702170425,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446737255266363763,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446351159529665262,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18430849811109474199,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18113336494023367759,
                18446744073709551615,
                18446744073709551615,
            ],
            [11407224836603450216, 0, 0],
            [18219107046608581318, 89, 0],
            [3709524302662205990, 5485, 0],
            [11004887043376572589, 218384, 0],
            [11892306135792821351, 4986364, 0],
            [
                16610394522867232702,
                18446744073665095282,
                18446744073709551615,
            ],
            [
                13533032503404850775,
                18446744063043478376,
                18446744073709551615,
            ],
            [
                554143997370403242,
                18446743503278324818,
                18446744073709551615,
            ],
            [
                1862401067259774197,
                18446726175022091378,
                18446744073709551615,
            ],
            [
                6857536916683858057,
                18446489113935797246,
                18446744073709551615,
            ],
            [10975139150595634585, 7146599787469423, 0],
            [12989679270859393936, 590145560106748703, 0],
            [5710959607262100340, 737182931725362619, 1],
            [8210090233234452085, 16486008965048274935, 15],
            [
                12854205433215570244,
                13946551937757805099,
                18446744073709551452,
            ],
            [
                4021452408298243103,
                7606472731310526697,
                18446744073709535925,
            ],
            [
                16064857683772855280,
                13337124957588808478,
                18446744073709162462,
            ],
            [
                5791538602413928040,
                10988517637943995171,
                18446744073706526543,
            ],
            [3444401453063673924, 18329849870559981268, 89831986],
            [14322687013731807649, 14027003143407207248, 2963221563],
            [1144004106714279403, 10793902877906967724, 25959198149],
            [
                1272552342475840431,
                16622061819409814979,
                18446743726190366492,
            ],
            [
                17079955448091547701,
                15934127943281425495,
                18446735002261845274,
            ],
            [
                1251795675465496180,
                14103205652281469891,
                18446723868828861735,
            ],
            [16732348599579069300, 17063681651237136471, 964550223269590],
            [10307265525099226300, 17198536466702387098, 3389508914450952],
            [
                8557760087703883460,
                17714413316093020131,
                18385758993631810538,
            ],
            [4880596709158622045, 2501006883222064111, 163774802095567879],
            [
                17627887637738065908,
                9417368266655855169,
                18331825199898392188,
            ],
            [10212989033180140597, 7543202038509316659, 10342390071652335],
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
        let actual = Prepared::new(178890);
        let expected: [[u64; 3]; 35] = [
            [
                18446744044074975373,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446742527147413258,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446690065986689659,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446411201617303343,
                18446744073709551615,
                18446744073709551615,
            ],
            [125339628944174225, 0, 0],
            [11816615273532887792, 0, 0],
            [8518657401313741758, 36, 0],
            [13005271516394020637, 1417, 0],
            [1918613862387159225, 28943, 0],
            [
                8584773192096738446,
                18446744073708784802,
                18446744073709551615,
            ],
            [
                15902527118162005650,
                18446744073600917994,
                18446744073709551615,
            ],
            [
                2390120463882256370,
                18446744067791009083,
                18446744073709551615,
            ],
            [
                2430556525486022272,
                18446743873151493710,
                18446744073709551615,
            ],
            [
                10308669597547275413,
                18446740772852516695,
                18446744073709551615,
            ],
            [13219524281998674459, 83774986333659, 0],
            [4589141309281752317, 8523865048443196, 0],
            [10095302818573956754, 332290609880695067, 0],
            [7504565826206277728, 6912118471123200975, 0],
            [
                5888502587001401529,
                17938590136180602454,
                18446744073709551615,
            ],
            [
                7624898246767844811,
                14061480990837828663,
                18446744073709551314,
            ],
            [
                12091652079816799007,
                5990301455341631907,
                18446744073709540667,
            ],
            [
                448895807196957960,
                9299328647537322492,
                18446744073709377072,
            ],
            [13061786059404421478, 7000637429552935314, 733773],
            [5448496071913716272, 2055161958017487620, 100272265],
            [13777431796469784118, 13222859455302079917, 2006219999],
            [4397632728704387672, 9062314090164419329, 6072606987],
            [
                15218990492629463136,
                3773288063232210529,
                18446743627416164419,
            ],
            [
                3963423339627377876,
                12963814819670063978,
                18446737055828778240,
            ],
            [335233288268143881, 4462888231245158287, 10691001797794],
            [3051361376949115335, 2563941239589850114, 975911447091056],
            [12670444500490292541, 7021610453629801244, 1542752645470132],
            [
                5006464003636496362,
                8769428660837883688,
                18382857540248605464,
            ],
            [
                16055613127400076575,
                12924393353944374258,
                203213286599026897,
            ],
            [
                3373004187755458093,
                17640913280814975454,
                18285635063154369644,
            ],
            [
                18234231813801332307,
                12044944777886191005,
                16102685669044505,
            ],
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
            [
                18446744044079723458,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446742527466238387,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446690081653651949,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18446411715800987896,
                18446744073709551615,
                18446744073709551615,
            ],
            [125342599708774274, 0, 0],
            [11815567417265430205, 0, 0],
            [8426404169442343206, 36, 0],
            [8113303292817791484, 1417, 0],
            [9644159775522996051, 28933, 0],
            [
                4176180960259809890,
                18446744073708784621,
                18446744073709551615,
            ],
            [
                1724436262234281132,
                18446744073600922432,
                18446744073709551615,
            ],
            [
                5452313686411011202,
                18446744067791587844,
                18446744073709551615,
            ],
            [
                14332988034087500479,
                18446743873180425065,
                18446744073709551615,
            ],
            [
                7952336625823744544,
                18446740773748572014,
                18446744073709551615,
            ],
            [12727588756145233044, 83788407980586, 0],
            [18118122426592827875, 8523556389649822, 0],
            [18390919553924697472, 332262307763595627, 0],
            [16340380948786043999, 6911129747253496170, 0],
            [
                7528464521347280367,
                17920276361445297196,
                18446744073709551615,
            ],
            [
                8069820663149563495,
                14062692895126294813,
                18446744073709551314,
            ],
            [
                15113392282613443427,
                17407332672739686315,
                18446744073709540667,
            ],
            [
                12312256572732852668,
                939535167302630435,
                18446744073709377092,
            ],
            [6624545628294503136, 5439252332701317347, 734041],
            [7617480338322829006, 7205764782501943810, 100271308],
            [12111615634403466097, 11510441130716225146, 2006110597],
            [15500651590096430861, 12370702362592423482, 6070806644],
            [
                16851977505807850869,
                4657359652404168840,
                18446743627411776717,
            ],
            [
                9688905218987670357,
                16757193661043966878,
                18446737056081730596,
            ],
            [15096131123430407249, 17497479894600752272, 10694018097191],
            [10635458651523355699, 16563279461027914485, 975908113913144],
            [10600661827846390894, 11261769460281539225, 1542545222389276],
            [
                1066862024685221806,
                10060766539683806351,
                18382857336234577267,
            ],
            [15039372454121059545, 379208315470170523, 203217812824373557],
            [
                4756579445395952515,
                2726783526900768176,
                18285629304207352544,
            ],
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
