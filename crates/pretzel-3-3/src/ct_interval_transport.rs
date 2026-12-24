const _: () = {
    assert!(
        crate::params::PROPOSAL_SHELL_LO >= 121369 && crate::params::PROPOSAL_SHELL_HI <= 137327
    );
    assert!(crate::params::ENV_NUM == 65544 && crate::params::ENV_DEN == 65536);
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

// SAFETY: these symbols are in `libpretzel33_native.a`, which `build.rs` compiles and links.
// `pretzel33_interval_decision` is a C function of `interval-transport.c`. The other five are
// routines of `interval-erased-wrapper.S` (the rank-four file under this crate's symbol prefix):
// each calls the function of the same name with the suffix `_impl`, with the argument registers
// unchanged (`pretzel33_interval_coarse_step` also copies its one stack argument), then stores zero
// over a fixed range of stack below its frame, clears caller-saved registers and the flags, and
// leaves the callee's result in x0 where the function has one. `pretzel33_interval_batch_impl` is
// in `transport-tables.S` and executes SDOT; the other `_impl` functions are C, compiled from
// `interval-transport.c` and the files it includes. They are C and assembly and do not unwind.
// `Prepared::new`, `Prepared::batch` and `Prepared::finish` state the extents their callees use.
// The pointer contract of `pretzel33_interval_prepare_slots` is not stated here: it belongs with
// its one call, in `prepare`. The two functions declared for tests:
// `pretzel33_interval_coarse_step` writes three `u64` at `out`, reads `coeff[5..12]` and six `u64`
// at `raw`, reads and rewrites six rows of eight `u64` at `queue` and the `u64` at `rank`;
// `pretzel33_interval_decision` writes three `u64` at `out` and reads 35 rows of three `u64` at
// `coeff` and six `u64` at `raw`.
extern "C" {
    fn pretzel33_interval_batch(args: *const u64) -> u64;
    #[cfg(test)]
    fn pretzel33_interval_coarse_step(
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
    fn pretzel33_interval_finish_deferred(
        coeff: *const u64,
        b: u64,
        queue: *const u64,
        rank: u64,
    ) -> u64;

    fn pretzel33_interval_prepare_key(out: *mut u64, coarse: *mut i64, b: u64);
    fn pretzel33_interval_prepare_slots(raw: *const u64, out: *mut i64) -> u64;
    #[cfg(test)]
    fn pretzel33_interval_decision(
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
            (80_343..=181_545).contains(&b),
            "interval key energy out of table range"
        );
        let mut value = Self {
            b,
            coeff: [[0; 3]; 35],
            coarse: [0; 12],
        };
        // SAFETY: the wrapper in `interval-erased-wrapper.S` calls
        // `pretzel33_interval_prepare_key_impl` (`interval-transport.c`) with its arguments
        // unchanged and then clears 4096 bytes of stack below its frame. The C function writes 35
        // rows of three `u64` at its first pointer and 12 `i64` at its second, and reads neither
        // before writing: exactly `value.coeff` and `value.coarse`, two distinct fields of a local.
        // It keeps no pointer. Base AArch64 instructions and NEON only.
        unsafe {
            pretzel33_interval_prepare_key(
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
        // (`pretzel33_interval_batch_impl` in `transport-tables.S`, behind its wrapper) reads. It
        // runs 72 slots. Through the addresses in `args` it reads the first 72 of the 64-byte
        // records of `slots` (`Positions` holds `SECOND_ROWS = 128`), `xs[..72]`, the seven limbs
        // of `lambda`, `self.coarse[5..12]`, the 128 bytes of `glo` and of `ghi` and the 64 bytes
        // of `packed.high`; it reads at most the first 80 bytes of `idx` and of `sgn8` and writes
        // their first 72; it reads and rewrites the six rows of `checks.queue` and `checks.rank`.
        // All of these are borrowed by this function for the whole call, and the four written ones
        // are distinct fields behind exclusive borrows. SDOT needs FEAT_DotProd: `build.rs` calls
        // `require_dot_product`, which refuses a target that does not enable `dotprod`.
        let out = unsafe { pretzel33_interval_batch(owner.as_ptr().cast()) };
        deferred.recorded = 72;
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
            pretzel33_interval_coarse_step(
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
        // `pretzel33_interval_finish_deferred_impl` with its arguments unchanged and then clears
        // 256 bytes of stack below its frame. The C function reads 35 rows of three `u64` at
        // `coeff` and all six rows of eight `u64` at `queue`, whatever `rank` is, and writes
        // nothing through them: exactly `self.coeff` and `checks.queue`. It keeps no pointer.
        unsafe {
            pretzel33_interval_finish_deferred(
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
            pretzel33_interval_decision(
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
    // around `pretzel33_interval_prepare_slots_impl` (`interval-transport.c`); the wrapper
    // does not use `raw` or `out`. Through `raw` the C function only reads, and what
    // it reads is `raw[8 * k]` to `raw[8 * k + 5]` for `k < 80`: words 1 to 6 of each of the
    // first 80 records, the last being `raw[637]`, word 638 of the view. `raw` has the
    // alignment of the records. The callee writes `out[0]` to `out[127]`, all of the exclusive
    // borrow `out`, and keeps neither pointer after it returns.
    unsafe { pretzel33_interval_prepare_slots(slots.interval_coin_ptr(), out.as_mut_ptr()) }
}

#[cfg(test)]
mod prepared_contract_tests {
    use super::*;
    #[test]
    fn candidate_interval_coefficients_match_portable_model() {
        let actual = Prepared::new(121369);
        let expected: [[u64; 3]; 35] = [
            [
                18445459210679503428,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18361292295773099593,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                15148294936657667818,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                242446417195365407,
                18446744073709551612,
                18446744073709551615,
            ],
            [10277350282001181362, 11, 0],
            [12990517002927970762, 5581, 0],
            [10304274736124633308, 276467, 0],
            [5131652000440575999, 7661754, 0],
            [9890103289425034053, 82991346, 0],
            [
                13493082060981791490,
                18446744070243382836,
                18446744073709551615,
            ],
            [
                13289935568457796733,
                18446743853143947379,
                18446744073709551615,
            ],
            [
                5366393555441674867,
                18446737937004009429,
                18446744073709551615,
            ],
            [
                1368517632393121644,
                18446673280510194708,
                18446744073709551615,
            ],
            [6158277409288964322, 1633692826548588, 0],
            [6711838387875459427, 98899829143918975, 0],
            [2211869057240956589, 2171373695986387700, 0],
            [7146216445190929649, 12291284929897866828, 0],
            [96198512526944173, 7671827298135909379, 18446744073709551579],
            [
                4066504030382950710,
                10885927340115277507,
                18446744073709550446,
            ],
            [
                3400202397509325641,
                14420336358522679481,
                18446744073709539224,
            ],
            [16956680415023011994, 6709553049227750777, 135395],
            [13414286343332802265, 5489518293534791177, 5918053],
            [6267974954056969725, 3146718216099774978, 56624386],
            [
                13810973852301694017,
                3376138861227902207,
                18446744073179246710,
            ],
            [
                8070633012883401181,
                7563521589148177316,
                18446744057782064565,
            ],
            [
                14807536894352800816,
                18285112140814141057,
                18446744020862303400,
            ],
            [8297523583874507700, 17335608910472325821, 1667613242979],
            [11408899881599930535, 9325659701436706839, 11629052624842],
            [
                5616407619701582786,
                7587544391554916239,
                18446629925530574606,
            ],
            [
                8194899511118199230,
                16760529186510664888,
                18446139790095940860,
            ],
            [12948537897754172911, 12591054606484897255, 6819940086998835],
            [
                11920279416352166970,
                8452924043147209077,
                18427889519568178233,
            ],
            [17690336897314519976, 4270470802420144269, 19264922921650567],
            [
                11587348200151134630,
                6174128919187071891,
                18440526813030933092,
            ],
            [7876203036039048666, 5524709367135378298, 280697838694132],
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
        let actual = Prepared::new(121370);
        let expected: [[u64; 3]; 35] = [
            [
                18445459182096923913,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18361306120300162912,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                15149160598280084770,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                273849929275762022,
                18446744073709551612,
                18446744073709551615,
            ],
            [10934076062629466106, 11, 0],
            [11205482711987666260, 5581, 0],
            [18082300996582747845, 276423, 0],
            [9103828545618920517, 7659743, 0],
            [8825577182754172065, 82939568, 0],
            [
                15747360174375341367,
                18446744070242863228,
                18446744073709551615,
            ],
            [
                15932682820938364223,
                18446743853164003791,
                18446744073709551615,
            ],
            [
                13018102314516341001,
                18446737938179074828,
                18446744073709551615,
            ],
            [
                17186960159674562619,
                18446673310506581757,
                18446744073709551615,
            ],
            [14932204378217976672, 1634009072919532, 0],
            [17345841879632219247, 98893184824759783, 0],
            [11031060105192769880, 2171009352967890324, 0],
            [17165368006866667743, 12284075708619824843, 0],
            [
                14610759895457541582,
                7635264001471844581,
                18446744073709551579,
            ],
            [
                695848197050604488,
                12674150573180454316,
                18446744073709550446,
            ],
            [
                6808663855066412637,
                9614264052908641114,
                18446744073709539227,
            ],
            [2969241653441040104, 15121254973603710365, 135420],
            [12868725474344005414, 10051581520006080875, 5917811],
            [2004016980009477306, 17297619663210826021, 56615301],
            [
                13510909497286941168,
                11396881568343108302,
                18446744073179172900,
            ],
            [
                3119394193173832573,
                14844006612201078493,
                18446744057782643197,
            ],
            [
                6211609572218746400,
                5239043840957216529,
                18446744020876596548,
            ],
            [2185913697598341602, 12029169352203510022, 1667651427731],
            [13209560356973053803, 8659796684744912543, 11628107440649],
            [
                12254117801021686066,
                12103603532010871727,
                18446629920532497234,
            ],
            [
                16160795299777643547,
                12461289612517085494,
                18446139825680150758,
            ],
            [10445162228696160370, 1376294654052724230, 6820068519647912],
            [
                1257177628354748306,
                14762271773135943250,
                18427888617628326708,
            ],
            [14500766961412121005, 1963520245772185983, 19266258756624683],
            [
                5547126246800493890,
                3656092823072865909,
                18440526267061311067,
            ],
            [11241207409315677681, 14900459921704203363, 280727205251774],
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
        let actual = Prepared::new(129000);
        let expected: [[u64; 3]; 35] = [
            [
                18446335045674283578,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18435179757785901200,
                18446744073709551615,
                18446744073709551615,
            ],
            [
                18376402929085979134,
                18446744073709551615,
                18446744073709551615,
            ],
            [13952898729182269219, 0, 0],
            [16063252978898804436, 51, 0],
            [6086288028133019125, 1977, 0],
            [1050608280090665827, 42873, 0],
            [
                8682199319241755982,
                18446744073709427950,
                18446744073709551615,
            ],
            [
                9039723369644075120,
                18446744073654188509,
                18446744073709551615,
            ],
            [
                17986185118562861397,
                18446744071136722961,
                18446744073709551615,
            ],
            [
                12493297912672240254,
                18446744008815565975,
                18446744073709551615,
            ],
            [
                8051171982274563670,
                18446743560321913419,
                18446744073709551615,
            ],
            [7764025555633741569, 33026273010716, 0],
            [10583160335569971379, 1685728499702424, 0],
            [8103106940183847280, 38600816734421011, 0],
            [1109496317439849038, 243373661585108730, 0],
            [
                1582785362650313257,
                3827607098269669640,
                18446744073709551615,
            ],
            [
                2773494317342303065,
                15778110496588304467,
                18446744073709551585,
            ],
            [
                4390229084939399484,
                8950855067913834372,
                18446744073709551175,
            ],
            [6139592549892564092, 1509257288997976406, 1775],
            [4812866044961023926, 12968266893183956849, 201342],
            [798993082865997432, 9385076142390417764, 3372851],
            [2045318598451147156, 6286520527970130022, 1377431],
            [
                10620243607580907278,
                3746137361653914771,
                18446744072915955229,
            ],
            [
                10826296738773062170,
                17918257529707570385,
                18446744063675794895,
            ],
            [8748669602929298952, 14640592338335812502, 37272161623],
            [2741163385049895619, 16917832578252711786, 1691769254029],
            [10993136967595183660, 8328394276354910673, 4184592981224],
            [
                498810569601992348,
                11835476396157883940,
                18446603968023790537,
            ],
            [
                10880042995848743393,
                9829133719251319725,
                18446447064938859531,
            ],
            [12722243282907733047, 8218555756979411265, 7559198488548738],
            [
                15391748125846254014,
                18378720508237180462,
                18420591808055058599,
            ],
            [3022773747345937243, 5237513656287439543, 31397462488081138],
            [
                16001279601008264114,
                8788901703897636818,
                18435119981607088981,
            ],
            [2981086119202574978, 2650943239472697887, 594346254376793],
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
        let actual = Prepared::new(137326);
        let expected: [[u64; 3]; 35] = [
            [
                18446734928906031893,
                18446744073709551615,
                18446744073709551615,
            ],
            [1402392133105110, 0, 0],
            [117288000421579496, 0, 0],
            [5507990773942298883, 0, 0],
            [16707000756046510041, 8, 0],
            [2043577798736317532, 89, 0],
            [
                648971638580562088,
                18446744073709543767,
                18446744073709551615,
            ],
            [
                11157433496996471922,
                18446744073708971155,
                18446744073709551615,
            ],
            [
                11018930997080389280,
                18446744073687466548,
                18446744073709551615,
            ],
            [
                9523655692243492625,
                18446744073238514297,
                18446744073709551615,
            ],
            [5355621559215023864, 909599313, 0],
            [14809751624476635232, 528973940367, 0],
            [4633739800700160344, 23041516097156, 0],
            [10386101598379722871, 520827622286571, 0],
            [14316634423899008502, 2493799285603017, 0],
            [
                5695236918258370548,
                18162717326533311051,
                18446744073709551615,
            ],
            [
                1525372444713439132,
                6922230224775043346,
                18446744073709551615,
            ],
            [
                2250795276490518907,
                18061277113458653404,
                18446744073709551604,
            ],
            [580701371473834190, 12612561587552944718, 4],
            [14859617386648345140, 14321909993170877742, 5328],
            [12646096442473912523, 1668728738714746226, 128255],
            [12248873047313545967, 7291428855782028973, 850794],
            [
                18419069138834285338,
                2116923095916579700,
                18446744073685134553,
            ],
            [
                939591362081405147,
                5152643170135761214,
                18446744073070307576,
            ],
            [
                10284049024059666432,
                7056021309283110678,
                18446744070393793765,
            ],
            [14825362808977922758, 16230885749618865696, 86238276718],
            [3663929167355470696, 16429336995781324977, 1294878361012],
            [
                2726865530144978827,
                7268377515617283351,
                18446741095842413720,
            ],
            [
                16090442380166008168,
                6614452080396694461,
                18446602374519282348,
            ],
            [12605680499126955038, 11848136586559187398, 74260283293068],
            [9362945084440805856, 548519361566542108, 7756856680605941],
            [
                14327809953628635639,
                10289179609123073740,
                18412099036503941118,
            ],
            [
                11524611034026160891,
                17453499507757553700,
                49318268682298894,
            ],
            [
                10141760568321886820,
                3053240320368790253,
                18425696131159712721,
            ],
            [8606447526329370391, 8150904736982267263, 1222908565477687],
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
        let actual = Prepared::new(137327);
        let expected: [[u64; 3]; 35] = [
            [
                18446734940560927730,
                18446744073709551615,
                18446744073709551615,
            ],
            [1402490463127662, 0, 0],
            [117273791965534855, 0, 0],
            [5506874032327320781, 0, 0],
            [16657810894559681000, 8, 0],
            [670388688656309021, 89, 0],
            [
                6267203731469623437,
                18446744073709543766,
                18446744073709551615,
            ],
            [
                12883596471754162621,
                18446744073708971212,
                18446744073709551615,
            ],
            [
                12261403830306848871,
                18446744073687470471,
                18446744073709551615,
            ],
            [
                13595879320310649871,
                18446744073238652602,
                18446744073709551615,
            ],
            [6940818555417489779, 912324288, 0],
            [17448249386538182386, 528969086988, 0],
            [9128077484602302277, 23038930222129, 0],
            [4093413502134474119, 520724675519221, 0],
            [12600734007504203124, 2491681465177404, 0],
            [
                5376227476680675716,
                18162708143069034112,
                18446744073709551615,
            ],
            [
                4691867830070143127,
                6923173322035517988,
                18446744073709551615,
            ],
            [
                13711564059251152785,
                18095568124454826848,
                18446744073709551604,
            ],
            [11817573508083419629, 13151200548245824821, 4],
            [3029623381555124880, 14118870892289292553, 5328],
            [11429643118957858488, 2620326923160345488, 128244],
            [7688582017640353879, 7804117497390567149, 850565],
            [
                6340954548036712096,
                5375414337336398794,
                18446744073685133247,
            ],
            [
                5700048392652767478,
                3436679551497228801,
                18446744073070339407,
            ],
            [
                14261324327935871821,
                14697471173828387129,
                18446744070394491198,
            ],
            [2384326657859087450, 12823752648814539977, 86241251983],
            [1123855387439866246, 3991027634728541871, 1294816040088],
            [
                12499796634121422898,
                4258015695591786093,
                18446741095108517477,
            ],
            [
                4749859292501977139,
                17297765488858900101,
                18446602375799356472,
            ],
            [11942314012847526427, 8203823660241402838, 74304455005762],
            [8105316442981916346, 16243871986834147636, 7756840892386398],
            [
                8306013619385184708,
                10999594965435302025,
                18412098010667192094,
            ],
            [2106114135194855870, 14774139899832698516, 49320723242097930],
            [
                688116426741431126,
                14707761141649553232,
                18425694733489285796,
            ],
            [3641633082953052917, 7936699511362682397, 1223007982091112],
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

#[cfg(test)]
mod prefix80_tests {
    unsafe extern "C" {
        fn pretzel33_interval_prepare_slots_reference(raw: *const u64, out: *mut i64) -> u64;
        fn pretzel33_interval_prepare_slots(raw: *const u64, out: *mut i64) -> u64;
    }
    #[test]
    fn original_success_preserves_prefix() {
        let mut state = 2026092880u64;
        let mut successes = 0;
        for trial in 0..4096 {
            let mut raw = [0u64; 1024];
            for x in &mut raw {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                *x = match trial {
                    0 => 0,
                    1 => u64::MAX,
                    2 => 1,
                    3 => 1 << 63,
                    _ => state,
                };
            }
            let mut old = [0x12345678i64; 128];
            let mut new = [0x76543210i64; 128];
            let a = unsafe {
                pretzel33_interval_prepare_slots_reference(raw.as_ptr().add(1), old.as_mut_ptr())
            };
            let b =
                unsafe { pretzel33_interval_prepare_slots(raw.as_ptr().add(1), new.as_mut_ptr()) };
            if a == 0 {
                assert_eq!(b, 0);
                assert_eq!(old[..80], new[..80]);
                successes += 1;
            }
            if b != 0 {
                assert_ne!(a, 0);
            }
            assert!(new[80..].iter().all(|&x| x == 0));
        }
        assert!(successes > 4000);
        println!(
            "prefix of 80 slots: comparisons=4096 successful={}",
            successes
        );
    }
}
