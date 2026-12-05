//! VP8 video dekoderi (RFC 6386), `<video>` (WebM) uçun.
//!
//! RFC 6386 içidagi "dixie" maʼlumotnoma dekoderidan (Copyright (c) 2010, 2011,
//! Google Inc., BSD litsenziyasi — RFC ilovasidagi LICENSE fayliga qarang) Rust tiliga
//! köçirilgan. Barça jadvallar (koeffitsiyent ehtimolliklari, yangilaş ehtimolliklari,
//! kf_b_mode_probs, MV ehtimolliklari, kontekstlar, dc/ac kvant jadvallari, filtrlar,
//! zigzag, bandlar) dixie manba fayllaridan aynan olingan.
//!
//! dixie dan farqlar (natija libvpx bilan bit-aniq bölişi uçun):
//!  * halqa filtri kadr butunlay tiklangandan keyin qöllanadi (dixie uni bir qator
//!    keçiktirib bajaradi — natija bir xil);
//!  * harakat kompensatsiyasi chegara (border) örniga koordinatalarni kadr içiga qisib
//!    öqiydi — bu cheksiz chekka davomiga teng (libvpx ham şunday işlaydi);
//!  * coeff_skip öçiq bölsa skip bayroği 0; filtr deltalari bayroq bölmasa eski
//!    qiymatini saqlaydi; segment kvanti avval 0..127 ga qisiladi (hammasi libvpx kabi).
//!
//! Faqat `core` va `alloc::vec::Vec`; `unsafe` yöq. Buzilgan maʼlumot `Err` yoki axlat
//! tasvir beradi, lekin hech qaçon panic qilmaydi.

use alloc::vec;
use alloc::vec::Vec;

// ---------------------------------------------------------------------------
// Bashorat rejimlari (dixie.h dagi enum prediction_mode)
// ---------------------------------------------------------------------------

const DC_PRED: u8 = 0;
const V_PRED: u8 = 1;
const H_PRED: u8 = 2;
const TM_PRED: u8 = 3;
const B_PRED: u8 = 4;
const NEARESTMV: u8 = 5;
const NEARMV: u8 = 6;
const ZEROMV: u8 = 7;
const NEWMV: u8 = 8;
const SPLITMV: u8 = 9;

const B_DC_PRED: u8 = 0;
const B_TM_PRED: u8 = 1;
const B_VE_PRED: u8 = 2;
const B_HE_PRED: u8 = 3;
const B_LD_PRED: u8 = 4;
const B_RD_PRED: u8 = 5;
const B_VR_PRED: u8 = 6;
const B_VL_PRED: u8 = 7;
const B_HD_PRED: u8 = 8;
const LEFT4X4: u8 = 10;
const ABOVE4X4: u8 = 11;
const ZERO4X4: u8 = 12;

// Daraxtlar (modemv_data.h): manfiy qiymat — barg (-qiymat), musbat — keyingi tugun.
const KF_Y_MODE_TREE: [i8; 8] = [-4, 2, 4, 6, -0, -1, -2, -3];
const Y_MODE_TREE: [i8; 8] = [-0, 2, 4, 6, -1, -2, -3, -4];
const UV_MODE_TREE: [i8; 6] = [-0, 2, -1, 4, -2, -3];
const B_MODE_TREE: [i8; 18] = [-0, 2, -1, 4, -2, 6, 8, 12, -3, 10, -5, -6, -4, 14, -7, 16, -8, -9];
const SMALL_MV_TREE: [i8; 14] = [2, 8, 4, 6, -0, -1, -2, -3, 10, 12, -4, -5, -6, -7];
const MV_REF_TREE: [i8; 8] = [-7, 2, -5, 4, -6, 6, -8, -9];
const SUBMV_REF_TREE: [i8; 6] = [-10, 2, -11, 4, -12, -13];
const SPLIT_MV_TREE: [i8; 6] = [-3, 2, -2, 4, -0, -1];

const KF_Y_MODE_PROBS: [u8; 4] = [145, 156, 163, 128];
const KF_UV_MODE_PROBS: [u8; 3] = [142, 114, 183];
const DEFAULT_Y_MODE_PROBS: [u8; 4] = [112, 86, 140, 37];
const DEFAULT_UV_MODE_PROBS: [u8; 3] = [162, 101, 204];
const DEFAULT_B_MODE_PROBS: [u8; 9] = [120, 90, 79, 133, 87, 85, 80, 111, 151];
const MV_COUNTS_TO_PROBS: [[u8; 4]; 6] = [
    [7, 1, 1, 143],
    [14, 18, 14, 107],
    [135, 64, 57, 68],
    [60, 56, 128, 65],
    [159, 134, 128, 34],
    [234, 188, 128, 28],
];
const SPLIT_MV_PROBS: [u8; 3] = [110, 111, 150];
const SUBMV_REF_PROBS2: [[u8; 3]; 5] = [
    [147, 136, 18],
    [106, 145, 1],
    [179, 121, 1],
    [223, 1, 34],
    [208, 1, 1],
];
const MV_PARTITIONS: [[u8; 16]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1],
    [0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1],
    [0, 0, 1, 1, 0, 0, 1, 1, 2, 2, 3, 3, 2, 2, 3, 3],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
];

// tokens.c jadvallari
const LEFT_CONTEXT_INDEX: [usize; 25] =
    [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8];
const ABOVE_CONTEXT_INDEX: [usize; 25] =
    [0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 4, 5, 4, 5, 6, 7, 6, 7, 8];
const BANDS: [usize; 16] = [0, 1, 2, 3, 6, 4, 5, 6, 6, 6, 6, 6, 6, 6, 6, 7];
const ZIGZAG: [usize; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];
/// DCT_VAL_CATEGORY1..6: (min_val, qöşimça bitlar soni, ehtimolliklar[bit]).
const EXTRABITS: [(i32, usize, [u8; 11]); 6] = [
    (5, 1, [159, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    (7, 2, [145, 165, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    (11, 3, [140, 148, 173, 0, 0, 0, 0, 0, 0, 0, 0]),
    (19, 4, [135, 140, 155, 176, 0, 0, 0, 0, 0, 0, 0]),
    (35, 5, [130, 134, 141, 157, 180, 0, 0, 0, 0, 0, 0]),
    (67, 11, [129, 130, 133, 140, 153, 177, 196, 230, 243, 254, 254]),
];

// predict.c filtrlari
const SIXTAP_FILTERS: [[i32; 6]; 8] = [
    [0, 0, 128, 0, 0, 0],
    [0, -6, 123, 12, -1, 0],
    [2, -11, 108, 36, -8, 1],
    [0, -9, 93, 50, -6, 0],
    [3, -16, 77, 77, -16, 3],
    [0, -6, 50, 93, -9, 0],
    [1, -8, 36, 108, -11, 2],
    [0, -1, 12, 123, -6, 0],
];
const BILINEAR_FILTERS: [[i32; 6]; 8] = [
    [0, 0, 128, 0, 0, 0],
    [0, 0, 112, 16, 0, 0],
    [0, 0, 96, 32, 0, 0],
    [0, 0, 80, 48, 0, 0],
    [0, 0, 64, 64, 0, 0],
    [0, 0, 48, 80, 0, 0],
    [0, 0, 32, 96, 0, 0],
    [0, 0, 16, 112, 0, 0],
];

/// Tasvir hajmi chegarasi (buzilgan sarlavha ulkan xotira söramasligi uçun).
const MAX_PIXELS: usize = 4096 * 4096;

// ---------------------------------------------------------------------------
// Mantiqiy (bool) arifmetik dekoder — bool_decoder.h
// ---------------------------------------------------------------------------

struct BoolDecoder<'a> {
    buf: &'a [u8],
    pos: usize,
    range: u32,
    value: u32,
    bit_count: u32,
}

impl<'a> BoolDecoder<'a> {
    fn new(buf: &'a [u8]) -> Self {
        if buf.len() >= 2 {
            let value = (buf[0] as u32) << 8 | buf[1] as u32;
            BoolDecoder { buf, pos: 2, range: 255, value, bit_count: 0 }
        } else {
            BoolDecoder { buf: &[], pos: 0, range: 255, value: 0, bit_count: 0 }
        }
    }

    #[inline]
    fn get(&mut self, prob: u8) -> bool {
        let split = 1 + (((self.range - 1) * prob as u32) >> 8);
        let big_split = split << 8;
        let bit = if self.value >= big_split {
            self.range -= split;
            self.value -= big_split;
            true
        } else {
            self.range = split;
            false
        };
        // Bitlarni birdaniga surish: dixie dagi bitma-bit tsikl bilan bir xil natija.
        if self.range < 128 {
            let shift = self.range.leading_zeros() - 24;
            self.value <<= shift;
            self.range <<= shift;
            self.bit_count += shift;
            if self.bit_count >= 8 {
                self.bit_count -= 8;
                if self.pos < self.buf.len() {
                    self.value |= (self.buf[self.pos] as u32) << self.bit_count;
                    self.pos += 1;
                }
            }
        }
        bit
    }

    fn bit(&mut self) -> bool {
        self.get(128)
    }

    fn literal(&mut self, bits: u32) -> i32 {
        let mut z = 0;
        for _ in 0..bits {
            z = (z << 1) | self.bit() as i32;
        }
        z
    }

    /// bool_maybe_get_int: bayroq, qiymat, işora.
    fn maybe_int(&mut self, bits: u32) -> i32 {
        if !self.bit() {
            return 0;
        }
        let z = self.literal(bits);
        if self.bit() { -z } else { z }
    }

    fn tree(&mut self, tree: &[i8], probs: &[u8]) -> u8 {
        let mut i = 0usize;
        loop {
            let next = tree[i + self.get(probs[i >> 1]) as usize];
            if next <= 0 {
                return (-next) as u8;
            }
            i = next as usize;
        }
    }
}

// ---------------------------------------------------------------------------
// Ma'lumot tuzilmalari
// ---------------------------------------------------------------------------

/// Harakat vektori (çorak piksel *2, yaʼni 1/8 birlikda).
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Mv {
    x: i16,
    y: i16,
}

impl Mv {
    fn is_zero(self) -> bool {
        self.x == 0 && self.y == 0
    }
}

/// Makroblok maʼlumoti (struct mb_info).
#[derive(Clone, Copy, Default)]
struct MbInfo {
    y_mode: u8,
    uv_mode: u8,
    segment: u8,
    ref_frame: u8,
    skip: bool,
    /// Biror nolga teng bölmagan koeffitsiyent bormi (dixie eob_mask != 0).
    has_coeffs: bool,
    mv: Mv,
    modes: [u8; 16],
    mvs: [Mv; 16],
}

/// Kadr: Y, U, V tekisliklari, makroblokka tekislangan ölçamda, chegarasiz.
#[derive(Clone, Default)]
struct Frame {
    y: Vec<u8>,
    u: Vec<u8>,
    v: Vec<u8>,
}

/// Saqlanadigan entropiya holati (refresh_entropy_probs=0 bölsa tiklanadi).
#[derive(Clone, Copy)]
struct Entropy {
    coeff: [[[[u8; 11]; 3]; 8]; 4],
    mv: [[u8; 19]; 2],
    y_mode: [u8; 4],
    uv_mode: [u8; 3],
}

impl Entropy {
    fn default_probs() -> Self {
        Entropy {
            coeff: DEFAULT_COEFF_PROBS,
            mv: DEFAULT_MV_PROBS,
            y_mode: DEFAULT_Y_MODE_PROBS,
            uv_mode: DEFAULT_UV_MODE_PROBS,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct SegmentHdr {
    enabled: bool,
    update_map: bool,
    abs: bool,
    tree_probs: [u8; 3],
    quant: [i32; 4],
    lf_level: [i32; 4],
}

#[derive(Clone, Copy, Default)]
struct LoopFilterHdr {
    simple: bool,
    level: i32,
    sharpness: i32,
    delta_enabled: bool,
    ref_delta: [i32; 4],
    mode_delta: [i32; 4],
}

/// Faqat şu kadrga tegişli sarlavha qiymatlari.
struct FrameHdr {
    key: bool,
    skip_enabled: bool,
    skip_prob: u8,
    prob_inter: u8,
    prob_last: u8,
    prob_gf: u8,
    sign_bias: [bool; 4],
    /// [segment][Y1, UV, Y2][DC, AC]
    dq: [[[i32; 2]; 3]; 4],
    filters: &'static [[i32; 6]; 8],
    full_pixel: bool,
}

/// VP8 dekoder holati.
pub struct Vp8 {
    width: usize,
    height: usize,
    mb_cols: usize,
    mb_rows: usize,
    has_key: bool,
    /// Kadrlar havzasi; `refs` — CURRENT, LAST, GOLDEN, ALTREF indekslari.
    frames: [Frame; 4],
    refs: [usize; 4],
    seg: SegmentHdr,
    lf: LoopFilterHdr,
    ent: Entropy,
    /// (mb_rows+1) x (mb_cols+1): yuqori qator va çap ustun — nol chegara.
    mbs: Vec<MbInfo>,
    above_ctx: Vec<[u8; 9]>,
    coeffs: [i16; 400],
}

impl Default for Vp8 {
    fn default() -> Self {
        Self::new()
    }
}

impl Vp8 {
    pub fn new() -> Vp8 {
        Vp8 {
            width: 0,
            height: 0,
            mb_cols: 0,
            mb_rows: 0,
            has_key: false,
            frames: Default::default(),
            refs: [0, 1, 2, 3],
            seg: SegmentHdr::default(),
            lf: LoopFilterHdr::default(),
            ent: Entropy::default_probs(),
            mbs: Vec::new(),
            above_ctx: Vec::new(),
            coeffs: [0; 400],
        }
    }

    /// Kadr kengligi (körsatiladigan, kesilgan).
    pub fn width(&self) -> usize {
        self.width
    }

    /// Kadr balandligi (körsatiladigan, kesilgan).
    pub fn height(&self) -> usize {
        self.height
    }

    fn alloc(&mut self, w: usize, h: usize) {
        self.width = w;
        self.height = h;
        self.mb_cols = (w + 15) / 16;
        self.mb_rows = (h + 15) / 16;
        let ys = self.mb_cols * 16 * self.mb_rows * 16;
        for f in self.frames.iter_mut() {
            f.y = vec![0; ys];
            f.u = vec![0; ys / 4];
            f.v = vec![0; ys / 4];
        }
        self.refs = [0, 1, 2, 3];
        self.mbs = vec![MbInfo::default(); (self.mb_cols + 1) * (self.mb_rows + 1)];
        self.above_ctx = vec![[0; 9]; self.mb_cols];
    }

    /// Bitta siqilgan VP8 kadrini dekodlaydi. Ok(true) — kadr körsatiladi,
    /// Ok(false) — yaşirin kadr (masalan altref).
    pub fn decode(&mut self, data: &[u8]) -> Result<bool, &'static str> {
        // vp8_parse_frame_header
        if data.len() < 10 {
            return Err("VP8: kadr juda qisqa");
        }
        let raw = data[0] as u32 | (data[1] as u32) << 8 | (data[2] as u32) << 16;
        let key = raw & 1 == 0;
        let version = (raw >> 1) & 3;
        let experimental = (raw >> 3) & 1 != 0;
        let shown = (raw >> 4) & 1 != 0;
        let part0 = (raw >> 5) as usize;
        if data.len() <= part0 + if key { 10 } else { 3 } {
            return Err("VP8: buzilgan kadr sarlavhasi");
        }
        if experimental {
            return Err("VP8: eksperimental bitoqim qöllanmaydi");
        }
        let mut pos = 3;
        if key {
            if data[3..6] != [0x9d, 0x01, 0x2a] {
                return Err("VP8: sinxronizatsiya kodi xato");
            }
            let w = (data[6] as usize | (data[7] as usize) << 8) & 0x3fff;
            let h = (data[8] as usize | (data[9] as usize) << 8) & 0x3fff;
            if w == 0 || h == 0 || w * h > MAX_PIXELS {
                return Err("VP8: kadr ölçami yaroqsiz");
            }
            if w != self.width || h != self.height || self.mbs.is_empty() {
                self.alloc(w, h);
            }
            pos = 10;
        } else if !self.has_key {
            return Err("VP8: kalit kadrdan oldin oraliq kadr");
        }

        let mut bd = BoolDecoder::new(&data[pos..pos + part0]);
        let rest = &data[pos + part0..];
        if key {
            bd.literal(2); // rang fazosi va qisiş turi — e'tiborsiz
        }

        // Segmentatsiya sarlavhasi
        if key {
            self.seg = SegmentHdr::default();
        }
        self.seg.enabled = bd.bit();
        if self.seg.enabled {
            self.seg.update_map = bd.bit();
            let update_data = bd.bit();
            if update_data {
                self.seg.abs = bd.bit();
                for i in 0..4 {
                    self.seg.quant[i] = bd.maybe_int(7);
                }
                for i in 0..4 {
                    self.seg.lf_level[i] = bd.maybe_int(6);
                }
            }
            if self.seg.update_map {
                for i in 0..3 {
                    self.seg.tree_probs[i] = if bd.bit() { bd.literal(8) as u8 } else { 255 };
                }
            }
        } else {
            self.seg.update_map = false;
        }

        // Halqa filtri sarlavhasi
        if key {
            self.lf = LoopFilterHdr::default();
        }
        self.lf.simple = bd.bit();
        self.lf.level = bd.literal(6);
        self.lf.sharpness = bd.literal(3);
        self.lf.delta_enabled = bd.bit();
        if self.lf.delta_enabled && bd.bit() {
            for i in 0..8 {
                if bd.bit() {
                    let m = bd.literal(6);
                    let d = if bd.bit() { -m } else { m };
                    if i < 4 { self.lf.ref_delta[i] = d } else { self.lf.mode_delta[i - 4] = d }
                }
            }
        }

        // Token qismlari (partitions)
        let num_parts = 1usize << bd.literal(2);
        let mut parts: [BoolDecoder; 8] = core::array::from_fn(|_| BoolDecoder::new(&[]));
        {
            let sizes_len = 3 * (num_parts - 1);
            if rest.len() < sizes_len {
                return Err("VP8: qism uzunliklari kesilgan");
            }
            let mut left = rest.len() - sizes_len;
            let mut off = sizes_len;
            for (i, p) in parts.iter_mut().enumerate().take(num_parts) {
                let sz = if i < num_parts - 1 {
                    let s = &rest[3 * i..3 * i + 3];
                    s[0] as usize | (s[1] as usize) << 8 | (s[2] as usize) << 16
                } else {
                    left
                };
                if left < sz {
                    return Err("VP8: qism kesilgan");
                }
                *p = BoolDecoder::new(&rest[off..off + sz]);
                off += sz;
                left -= sz;
            }
        }

        // Kvantlaş sarlavhasi
        let q_index = bd.literal(7);
        let y1_dc = bd.maybe_int(4);
        let y2_dc = bd.maybe_int(4);
        let y2_ac = bd.maybe_int(4);
        let uv_dc = bd.maybe_int(4);
        let uv_ac = bd.maybe_int(4);

        // Tayanç kadrlar sarlavhasi
        let (mut refresh_gf, mut refresh_arf, mut copy_gf, mut copy_arf) = (true, true, 0, 0);
        let mut sign_bias = [false; 4];
        if !key {
            refresh_gf = bd.bit();
            refresh_arf = bd.bit();
            copy_gf = if !refresh_gf { bd.literal(2) } else { 0 };
            copy_arf = if !refresh_arf { bd.literal(2) } else { 0 };
            sign_bias[2] = bd.bit();
            sign_bias[3] = bd.bit();
        }
        let refresh_entropy = bd.bit();
        let refresh_last = if key { true } else { bd.bit() };

        // Entropiya sarlavhasi
        if key {
            self.ent = Entropy::default_probs();
        }
        let saved = self.ent;
        for i in 0..4 {
            for j in 0..8 {
                for k in 0..3 {
                    for l in 0..11 {
                        if bd.get(COEFF_UPDATE_PROBS[i][j][k][l]) {
                            self.ent.coeff[i][j][k][l] = bd.literal(8) as u8;
                        }
                    }
                }
            }
        }
        let skip_enabled = bd.bit();
        let skip_prob = if skip_enabled { bd.literal(8) as u8 } else { 0 };
        let (mut prob_inter, mut prob_last, mut prob_gf) = (0, 0, 0);
        if !key {
            prob_inter = bd.literal(8) as u8;
            prob_last = bd.literal(8) as u8;
            prob_gf = bd.literal(8) as u8;
            if bd.bit() {
                for i in 0..4 {
                    self.ent.y_mode[i] = bd.literal(8) as u8;
                }
            }
            if bd.bit() {
                for i in 0..3 {
                    self.ent.uv_mode[i] = bd.literal(8) as u8;
                }
            }
            for i in 0..2 {
                for j in 0..19 {
                    if bd.get(MV_UPDATE_PROBS[i][j]) {
                        let x = bd.literal(7) as u8;
                        self.ent.mv[i][j] = if x != 0 { x << 1 } else { 1 };
                    }
                }
            }
        }

        // Dekvantlaş koeffitsiyentlari (dequant_init; libvpx kabi segment q avval qisiladi)
        let mut dq = [[[0i32; 2]; 3]; 4];
        for (s, f) in dq.iter_mut().enumerate() {
            let mut q = q_index;
            if self.seg.enabled {
                q = if self.seg.abs { self.seg.quant[s] } else { q + self.seg.quant[s] };
            }
            let q = q.clamp(0, 127);
            let dc = |d: i32| DC_Q[(q + d).clamp(0, 127) as usize];
            let ac = |d: i32| AC_Q[(q + d).clamp(0, 127) as usize];
            *f = [
                [dc(y1_dc), ac(0)],
                [dc(uv_dc).min(132), ac(uv_ac)],
                [dc(y2_dc) * 2, (ac(y2_ac) * 155 / 100).max(8)],
            ];
        }

        self.has_key = true;
        let hdr = FrameHdr {
            key,
            skip_enabled,
            skip_prob,
            prob_inter,
            prob_last,
            prob_gf,
            sign_bias,
            dq,
            filters: if version == 0 { &SIXTAP_FILTERS } else { &BILINEAR_FILTERS },
            full_pixel: version == 3,
        };

        // Joriy kadr uçun böş buferni tanlaş
        let cur = (0..4).find(|i| !self.refs[1..].contains(i)).unwrap_or(0);
        self.refs[0] = cur;
        let mut frame = core::mem::take(&mut self.frames[cur]);
        self.decode_macroblocks(&hdr, &mut bd, &mut parts[..num_parts], &mut frame);
        if self.lf.level != 0 {
            self.loop_filter(&hdr, &mut frame);
        }
        self.frames[cur] = frame;

        if !refresh_entropy {
            self.ent = saved;
        }

        // Tayanç kadrlarni yangilaş (dixie/libvpx tartibida)
        match copy_arf {
            1 => self.refs[3] = self.refs[1],
            2 => self.refs[3] = self.refs[2],
            _ => {}
        }
        match copy_gf {
            1 => self.refs[2] = self.refs[1],
            2 => self.refs[2] = self.refs[3],
            _ => {}
        }
        if refresh_gf {
            self.refs[2] = cur;
        }
        if refresh_arf {
            self.refs[3] = cur;
        }
        if refresh_last {
            self.refs[1] = cur;
        }
        Ok(shown)
    }

    // -----------------------------------------------------------------------
    // Makrobloklar: rejimlar, tokenlar, bashorat
    // -----------------------------------------------------------------------

    fn decode_macroblocks(
        &mut self,
        hdr: &FrameHdr,
        bd: &mut BoolDecoder,
        parts: &mut [BoolDecoder],
        frame: &mut Frame,
    ) {
        let cols = self.mb_cols;
        let stride = cols + 1;
        for c in self.above_ctx.iter_mut() {
            *c = [0; 9];
        }
        for row in 0..self.mb_rows {
            let part = &mut parts[row % parts.len()];
            let mut left_ctx = [0u8; 9];
            for col in 0..cols {
                let idx = (row + 1) * stride + col + 1;
                self.decode_modes(hdr, bd, row, col, idx);
                let mb = self.mbs[idx];

                // Tokenlar
                self.coeffs = [0; 400];
                let has_y2 = mb.y_mode != B_PRED && mb.y_mode != SPLITMV;
                let above = &mut self.above_ctx[col];
                let has_coeffs = if mb.skip {
                    for i in 0..8 {
                        left_ctx[i] = 0;
                        above[i] = 0;
                    }
                    if has_y2 {
                        left_ctx[8] = 0;
                        above[8] = 0;
                    }
                    false
                } else {
                    let seg = if self.seg.enabled { mb.segment as usize & 3 } else { 0 };
                    decode_mb_tokens(
                        part,
                        &mut left_ctx,
                        above,
                        &mut self.coeffs,
                        has_y2,
                        &self.ent.coeff,
                        &hdr.dq[seg],
                    )
                };
                self.mbs[idx].has_coeffs = has_coeffs;

                // Bashorat va qayta tiklaş
                if has_y2 {
                    walsh_fixup(&mut self.coeffs);
                }
                if mb.y_mode <= B_PRED {
                    self.predict_intra(frame, &mb, row, col);
                } else {
                    self.predict_inter(hdr, frame, &mb, row, col);
                }
            }
        }
    }

    /// vp8_dixie_modemv_process_row ning bitta makrobloki.
    fn decode_modes(&mut self, hdr: &FrameHdr, bd: &mut BoolDecoder, row: usize, col: usize, idx: usize) {
        let stride = self.mb_cols + 1;
        let mut this = self.mbs[idx];
        let left = self.mbs[idx - 1];
        let above = self.mbs[idx - stride];

        if self.seg.update_map {
            let p = self.seg.tree_probs;
            this.segment = if bd.get(p[0]) { 2 + bd.get(p[2]) as u8 } else { bd.get(p[1]) as u8 };
        }
        this.skip = if hdr.skip_enabled { bd.get(hdr.skip_prob) } else { false };

        if hdr.key {
            if !self.seg.update_map {
                this.segment = 0;
            }
            this.y_mode = bd.tree(&KF_Y_MODE_TREE, &KF_Y_MODE_PROBS);
            if this.y_mode == B_PRED {
                for b in 0..16 {
                    let a = if b < 4 { sub_mode(&above, b + 12) } else { this.modes[b - 4] };
                    let l = if b & 3 == 0 { sub_mode(&left, b + 3) } else { this.modes[b - 1] };
                    this.modes[b] = bd.tree(&B_MODE_TREE, &KF_B_MODE_PROBS[a as usize][l as usize]);
                }
            }
            this.uv_mode = bd.tree(&UV_MODE_TREE, &KF_UV_MODE_PROBS);
            this.mv = Mv::default();
            this.ref_frame = 0;
        } else if bd.get(hdr.prob_inter) {
            self.decode_mvs(hdr, bd, &mut this, &left, &above, idx, row, col);
        } else {
            this.y_mode = bd.tree(&Y_MODE_TREE, &self.ent.y_mode);
            if this.y_mode == B_PRED {
                for b in 0..16 {
                    this.modes[b] = bd.tree(&B_MODE_TREE, &DEFAULT_B_MODE_PROBS);
                }
            }
            this.uv_mode = bd.tree(&UV_MODE_TREE, &self.ent.uv_mode);
            this.mv = Mv::default();
            this.ref_frame = 0;
        }
        self.mbs[idx] = this;
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_mvs(
        &self,
        hdr: &FrameHdr,
        bd: &mut BoolDecoder,
        this: &mut MbInfo,
        left: &MbInfo,
        above: &MbInfo,
        idx: usize,
        row: usize,
        col: usize,
    ) {
        let stride = self.mb_cols + 1;
        let above_left = &self.mbs[idx - stride - 1];
        this.ref_frame = if bd.get(hdr.prob_last) { 2 + bd.get(hdr.prob_gf) as u8 } else { 1 };

        // find_near_mvs
        let bias = |mb: &MbInfo| -> Mv {
            let mut mv = mb.mv;
            if hdr.sign_bias[mb.ref_frame as usize] != hdr.sign_bias[this.ref_frame as usize] {
                mv.x = mv.x.wrapping_neg();
                mv.y = mv.y.wrapping_neg();
            }
            mv
        };
        let mut near = [Mv::default(); 4];
        let mut cnt = [0usize; 4];
        let mut n = 0usize; // dixie dagi mv/cntx körsatkiçi
        if above.ref_frame != 0 {
            if !above.mv.is_zero() {
                n += 1;
                near[n] = bias(above);
            }
            cnt[n] += 2;
        }
        for (mb, weight) in [(left, 2), (above_left, 1)] {
            if mb.ref_frame != 0 {
                if !mb.mv.is_zero() {
                    let this_mv = bias(mb);
                    if this_mv != near[n] {
                        n += 1;
                        near[n] = this_mv;
                    }
                    cnt[n] += weight;
                } else {
                    cnt[0] += weight;
                }
            }
        }
        if cnt[3] != 0 && near[n] == near[1] {
            cnt[1] += 1;
        }
        cnt[3] = (above.y_mode == SPLITMV) as usize * 2
            + (left.y_mode == SPLITMV) as usize * 2
            + (above_left.y_mode == SPLITMV) as usize;
        if cnt[2] > cnt[1] {
            cnt.swap(1, 2);
            near.swap(1, 2);
        }
        if cnt[1] >= cnt[0] {
            near[0] = near[1];
        }
        let probs: [u8; 4] = core::array::from_fn(|i| MV_COUNTS_TO_PROBS[cnt[i].min(5)][i]);

        this.y_mode = bd.tree(&MV_REF_TREE, &probs);
        this.uv_mode = this.y_mode;

        // 1 MB chegara bilan 1/8 pikseldagi MV chegaralari
        let (row, col) = (row as i32, col as i32);
        let bounds = [
            -((col + 1) << 7),
            (self.mb_cols as i32 - col) << 7,
            -((row + 1) << 7),
            (self.mb_rows as i32 - row) << 7,
        ];
        let clamp = |mv: Mv| -> Mv {
            let (x, y) = (mv.x as i32, mv.y as i32);
            let nx = if x < bounds[0] { bounds[0] } else if x > bounds[1] { bounds[1] } else { x };
            let ny = if y < bounds[2] { bounds[2] } else if y > bounds[3] { bounds[3] } else { y };
            Mv { x: nx as i16, y: ny as i16 }
        };

        match this.y_mode {
            NEARESTMV => this.mv = clamp(near[1]),
            NEARMV => this.mv = clamp(near[2]),
            ZEROMV => this.mv = Mv::default(),
            NEWMV => {
                let best = clamp(near[0]);
                let d = read_mv(bd, &self.ent.mv);
                this.mv = Mv { x: d.x.wrapping_add(best.x), y: d.y.wrapping_add(best.y) };
            }
            _ => {
                // SPLITMV
                let best = clamp(near[0]);
                let partition = &MV_PARTITIONS[bd.tree(&SPLIT_MV_TREE, &SPLIT_MV_PROBS) as usize];
                let mut mask = 0u32;
                let mut j = 0u8;
                while mask < 0xffff {
                    let Some(k) = partition.iter().position(|&p| p == j) else { break };
                    let left_mv = if k & 3 == 0 {
                        if left.y_mode == SPLITMV { left.mvs[k + 3] } else { left.mv }
                    } else {
                        this.mvs[k - 1]
                    };
                    let above_mv = if k < 4 {
                        if above.y_mode == SPLITMV { above.mvs[k + 12] } else { above.mv }
                    } else {
                        this.mvs[k - 4]
                    };
                    let (lez, aez, lea) = (left_mv.is_zero(), above_mv.is_zero(), left_mv == above_mv);
                    let ctx = if lea && lez {
                        4
                    } else if lea {
                        3
                    } else if aez {
                        2
                    } else if lez {
                        1
                    } else {
                        0
                    };
                    let mv = match bd.tree(&SUBMV_REF_TREE, &SUBMV_REF_PROBS2[ctx]) {
                        LEFT4X4 => left_mv,
                        ABOVE4X4 => above_mv,
                        ZERO4X4 => Mv::default(),
                        _ => {
                            let d = read_mv(bd, &self.ent.mv);
                            Mv { x: d.x.wrapping_add(best.x), y: d.y.wrapping_add(best.y) }
                        }
                    };
                    for kk in k..16 {
                        if partition[kk] == j {
                            this.mvs[kk] = mv;
                            mask |= 1 << kk;
                        }
                    }
                    j += 1;
                }
                this.mv = this.mvs[15];
            }
        }
    }

    // -----------------------------------------------------------------------
    // Ichki (intra) bashorat — predict.c
    // -----------------------------------------------------------------------

    fn predict_intra(&self, f: &mut Frame, mb: &MbInfo, row: usize, col: usize) {
        let ys = self.mb_cols * 16;
        let (x, y) = (col * 16, row * 16);
        let coeffs = &self.coeffs;
        if mb.y_mode == B_PRED {
            let last_col = col + 1 == self.mb_cols;
            for b in 0..16 {
                let (bx, by) = (x + (b & 3) * 4, y + (b >> 2) * 4);
                let p = &f.y;
                let px = |xx: usize, yy: usize| p[yy * ys + xx];
                let mut top = [127u8; 9]; // [0] — burç, [1..5] — yuqori, [5..9] — yuqori-öng
                let mut left = [129u8; 4];
                if by > 0 {
                    top[0] = if bx > 0 { px(bx - 1, by - 1) } else { 129 };
                    for i in 0..4 {
                        top[1 + i] = px(bx + i, by - 1);
                    }
                }
                if b & 3 == 3 {
                    // Öng ustun: MB ning yuqori-öng qatori (dixie copy_down)
                    if y > 0 {
                        for i in 0..4 {
                            top[5 + i] = if last_col { px(x + 15, y - 1) } else { px(x + 16 + i, y - 1) };
                        }
                    }
                } else if by > 0 {
                    for i in 0..4 {
                        top[5 + i] = px(bx + 4 + i, by - 1);
                    }
                }
                if bx > 0 {
                    for i in 0..4 {
                        left[i] = px(bx - 1, by + i);
                    }
                }
                let mut pred = [0u8; 16];
                predict_4x4(mb.modes[b], &top, &left, &mut pred);
                idct_add(&mut f.y, by * ys + bx, ys, &pred, 4, &coeffs[b * 16..b * 16 + 16]);
            }
        } else {
            let mut pred = [0u8; 256];
            predict_nxn(&f.y, ys, x, y, 16, mb.y_mode, &mut pred);
            for b in 0..16 {
                let (bx, by) = ((b & 3) * 4, (b >> 2) * 4);
                idct_add(&mut f.y, (y + by) * ys + x + bx, ys, &pred[by * 16 + bx..], 16, &coeffs[b * 16..b * 16 + 16]);
            }
        }
        let cs = ys / 2;
        let (cx, cy) = (col * 8, row * 8);
        for (plane, base) in [(&mut f.u, 16), (&mut f.v, 20)] {
            let mut pred = [0u8; 64];
            predict_nxn(plane, cs, cx, cy, 8, mb.uv_mode, &mut pred);
            for b in 0..4 {
                let (bx, by) = ((b & 1) * 4, (b >> 1) * 4);
                let c = (base + b) * 16;
                idct_add(plane, (cy + by) * cs + cx + bx, cs, &pred[by * 8 + bx..], 8, &coeffs[c..c + 16]);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Oraliq (inter) bashorat — harakat kompensatsiyasi
    // -----------------------------------------------------------------------

    fn predict_inter(&self, hdr: &FrameHdr, f: &mut Frame, mb: &MbInfo, row: usize, col: usize) {
        let r = &self.frames[self.refs[mb.ref_frame as usize & 3]];
        let (yw, yh) = (self.mb_cols * 16, self.mb_rows * 16);
        let (x, y) = (col * 16, row * 16);
        let coeffs = &self.coeffs;
        let filt = hdr.filters;

        let mut pred = [0u8; 256];
        if mb.y_mode != SPLITMV {
            mc(&r.y, yw, yh, x as i32, y as i32, mb.mv, 16, 16, filt, &mut pred, 16);
        } else {
            for b in 0..16 {
                let (bx, by) = ((b & 3) * 4, (b >> 2) * 4);
                mc(&r.y, yw, yh, (x + bx) as i32, (y + by) as i32, mb.mvs[b], 4, 4, filt, &mut pred[by * 16 + bx..], 16);
            }
        }
        for b in 0..16 {
            let (bx, by) = ((b & 3) * 4, (b >> 2) * 4);
            idct_add(&mut f.y, (y + by) * yw + x + bx, yw, &pred[by * 16 + bx..], 16, &coeffs[b * 16..b * 16 + 16]);
        }

        // Xroma MV lari
        let mut cmv = [Mv::default(); 4];
        if mb.y_mode != SPLITMV {
            let half = |v: i16| -> i16 {
                let v = v as i32;
                ((v + 1 + (v >> 31) * 2) / 2) as i16
            };
            cmv = [Mv { x: half(mb.mv.x), y: half(mb.mv.y) }; 4];
        } else {
            for (i, b) in [0usize, 2, 8, 10].into_iter().enumerate() {
                let avg = |g: fn(&Mv) -> i16| -> i16 {
                    let m = &mb.mvs;
                    let t = g(&m[b]) as i32 + g(&m[b + 1]) as i32 + g(&m[b + 4]) as i32 + g(&m[b + 5]) as i32;
                    ((if t < 0 { t - 4 } else { t + 4 }) / 8) as i16
                };
                cmv[i] = Mv { x: avg(|m| m.x), y: avg(|m| m.y) };
            }
        }
        if hdr.full_pixel {
            for m in cmv.iter_mut() {
                m.x &= !7;
                m.y &= !7;
            }
        }
        let (cw, ch) = (yw / 2, yh / 2);
        let (cx, cy) = (col * 8, row * 8);
        for (dst, src, base) in [(&mut f.u, &r.u, 16), (&mut f.v, &r.v, 20)] {
            let mut pred = [0u8; 64];
            if mb.y_mode != SPLITMV {
                mc(src, cw, ch, cx as i32, cy as i32, cmv[0], 8, 8, filt, &mut pred, 8);
            } else {
                for b in 0..4 {
                    let (bx, by) = ((b & 1) * 4, (b >> 1) * 4);
                    mc(src, cw, ch, (cx + bx) as i32, (cy + by) as i32, cmv[b], 4, 4, filt, &mut pred[by * 8 + bx..], 8);
                }
            }
            for b in 0..4 {
                let (bx, by) = ((b & 1) * 4, (b >> 1) * 4);
                let c = (base + b) * 16;
                idct_add(dst, (cy + by) * cw + cx + bx, cw, &pred[by * 8 + bx..], 8, &coeffs[c..c + 16]);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Halqa filtri — dixie_loopfilter.c
    // -----------------------------------------------------------------------

    fn loop_filter(&self, hdr: &FrameHdr, f: &mut Frame) {
        let ys = self.mb_cols * 16;
        let cs = ys / 2;
        let lf = &self.lf;
        for row in 0..self.mb_rows {
            for col in 0..self.mb_cols {
                let mb = &self.mbs[(row + 1) * (self.mb_cols + 1) + col + 1];

                // calculate_filter_parameters
                let mut level = lf.level;
                if self.seg.enabled {
                    let s = self.seg.lf_level[mb.segment as usize & 3];
                    level = if self.seg.abs { s } else { level + s };
                    level = level.clamp(0, 63);
                }
                if lf.delta_enabled {
                    level += lf.ref_delta[mb.ref_frame as usize & 3];
                    if mb.ref_frame == 0 {
                        if mb.y_mode == B_PRED {
                            level += lf.mode_delta[0];
                        }
                    } else if mb.y_mode == ZEROMV {
                        level += lf.mode_delta[1];
                    } else if mb.y_mode == SPLITMV {
                        level += lf.mode_delta[3];
                    } else {
                        level += lf.mode_delta[2];
                    }
                    level = level.clamp(0, 63);
                }
                if level == 0 {
                    continue;
                }
                let mut interior = level;
                if lf.sharpness != 0 {
                    interior >>= if lf.sharpness > 4 { 2 } else { 1 };
                    interior = interior.min(9 - lf.sharpness);
                }
                let interior = interior.max(1);
                let mut hev = (level >= 15) as i32;
                if level >= 40 {
                    hev += 1;
                }
                if level >= 20 && !hdr.key {
                    hev += 1;
                }
                let inner = mb.has_coeffs || mb.y_mode == SPLITMV || mb.y_mode == B_PRED;
                let yo = row * 16 * ys + col * 16;
                let co = row * 8 * cs + col * 8;

                if lf.simple {
                    let mb_lim = (level + 2) * 2 + interior;
                    let b_lim = level * 2 + interior;
                    if col > 0 {
                        edge_simple(&mut f.y, yo, 1, ys, mb_lim);
                    }
                    if inner {
                        for i in [4, 8, 12] {
                            edge_simple(&mut f.y, yo + i, 1, ys, b_lim);
                        }
                    }
                    if row > 0 {
                        edge_simple(&mut f.y, yo, ys, 1, mb_lim);
                    }
                    if inner {
                        for i in [4, 8, 12] {
                            edge_simple(&mut f.y, yo + i * ys, ys, 1, b_lim);
                        }
                    }
                } else {
                    let (e, i, h) = (level, interior, hev);
                    if col > 0 {
                        edge_normal(&mut f.y, yo, 1, ys, 16, e + 2, i, h, true);
                        edge_normal(&mut f.u, co, 1, cs, 8, e + 2, i, h, true);
                        edge_normal(&mut f.v, co, 1, cs, 8, e + 2, i, h, true);
                    }
                    if inner {
                        for k in [4, 8, 12] {
                            edge_normal(&mut f.y, yo + k, 1, ys, 16, e, i, h, false);
                        }
                        edge_normal(&mut f.u, co + 4, 1, cs, 8, e, i, h, false);
                        edge_normal(&mut f.v, co + 4, 1, cs, 8, e, i, h, false);
                    }
                    if row > 0 {
                        edge_normal(&mut f.y, yo, ys, 1, 16, e + 2, i, h, true);
                        edge_normal(&mut f.u, co, cs, 1, 8, e + 2, i, h, true);
                        edge_normal(&mut f.v, co, cs, 1, 8, e + 2, i, h, true);
                    }
                    if inner {
                        for k in [4, 8, 12] {
                            edge_normal(&mut f.y, yo + k * ys, ys, 1, 16, e, i, h, false);
                        }
                        edge_normal(&mut f.u, co + 4 * cs, cs, 1, 8, e, i, h, false);
                        edge_normal(&mut f.v, co + 4 * cs, cs, 1, 8, e, i, h, false);
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Çiqiş
    // -----------------------------------------------------------------------

    fn output(&self) -> Option<&Frame> {
        let f = &self.frames[self.refs[0]];
        if !self.has_key || f.y.is_empty() { None } else { Some(f) }
    }

    /// Oxirgi dekodlangan kadr, kesilgan, planar yuv420p: Y (w*h), keyin U, keyin V
    /// ((w+1)/2 x (h+1)/2).
    pub fn yuv420(&self) -> Vec<u8> {
        let Some(f) = self.output() else { return Vec::new() };
        let (w, h) = (self.width, self.height);
        let (cw, ch) = ((w + 1) / 2, (h + 1) / 2);
        let (ys, cs) = (self.mb_cols * 16, self.mb_cols * 8);
        let mut out = Vec::with_capacity(w * h + 2 * cw * ch);
        for r in 0..h {
            out.extend_from_slice(&f.y[r * ys..r * ys + w]);
        }
        for plane in [&f.u, &f.v] {
            for r in 0..ch {
                out.extend_from_slice(&plane[r * cs..r * cs + cw]);
            }
        }
        out
    }

    /// Oxirgi dekodlangan kadr RGB da: piksel başiga bitta u32 (0x00RRGGBB), w*h,
    /// BT.601 cheklangan diapazon, butun sonli arifmetika.
    pub fn rgb(&self) -> Vec<u32> {
        let Some(f) = self.output() else { return Vec::new() };
        let (w, h) = (self.width, self.height);
        let (ys, cs) = (self.mb_cols * 16, self.mb_cols * 8);
        let mut out = Vec::with_capacity(w * h);
        for r in 0..h {
            for c in 0..w {
                let yv = 298 * (f.y[r * ys + c] as i32 - 16) + 128;
                let ci = (r / 2) * cs + c / 2;
                let (u, v) = (f.u[ci] as i32 - 128, f.v[ci] as i32 - 128);
                let red = ((yv + 409 * v) >> 8).clamp(0, 255) as u32;
                let green = ((yv - 100 * u - 208 * v) >> 8).clamp(0, 255) as u32;
                let blue = ((yv + 516 * u) >> 8).clamp(0, 255) as u32;
                out.push(red << 16 | green << 8 | blue);
            }
        }
        out
    }
}

/// Qöşni MB dan 4x4 kontekst rejimi (above_block_mode / left_block_mode).
fn sub_mode(mb: &MbInfo, b: usize) -> u8 {
    match mb.y_mode {
        V_PRED => B_VE_PRED,
        H_PRED => B_HE_PRED,
        TM_PRED => B_TM_PRED,
        B_PRED => mb.modes[b],
        _ => B_DC_PRED,
    }
}

/// read_mv_component: natija 1/8 birlikda (<< 1).
fn read_mv_component(bd: &mut BoolDecoder, p: &[u8; 19]) -> i16 {
    const IS_SHORT: usize = 0;
    const SIGN: usize = 1;
    const SHORT: usize = 2;
    const BITS: usize = 9;
    let mut x: i32 = 0;
    if bd.get(p[IS_SHORT]) {
        for i in 0..3 {
            x += (bd.get(p[BITS + i]) as i32) << i;
        }
        // 3-bit ba'zan yaşirin, uni oxirida öqiymiz
        for i in (4..10).rev() {
            x += (bd.get(p[BITS + i]) as i32) << i;
        }
        if x & 0xfff0 == 0 || bd.get(p[BITS + 3]) {
            x += 8;
        }
    } else {
        x = bd.tree(&SMALL_MV_TREE, &p[SHORT..SHORT + 7]) as i32;
    }
    if x != 0 && bd.get(p[SIGN]) {
        x = -x;
    }
    (x << 1) as i16
}

fn read_mv(bd: &mut BoolDecoder, probs: &[[u8; 19]; 2]) -> Mv {
    let y = read_mv_component(bd, &probs[0]);
    let x = read_mv_component(bd, &probs[1]);
    Mv { x, y }
}

// ---------------------------------------------------------------------------
// Tokenlar — tokens.c (goto lar tsikllarga aylantirilgan)
// ---------------------------------------------------------------------------

/// Bitta makroblok koeffitsiyentlarini öqiydi va dekvantlaydi. Natija: biror nolmas
/// maʼlumot bormi (dixie eob_mask & (1 << 31)).
fn decode_mb_tokens(
    bd: &mut BoolDecoder,
    left: &mut [u8; 9],
    above: &mut [u8; 9],
    coeffs: &mut [i16; 400],
    has_y2: bool,
    probs: &[[[[u8; 11]; 3]; 8]; 4],
    dq: &[[i32; 2]; 3],
) -> bool {
    let mut nonzero = false;
    let mut block = |i: usize, typ: usize, dqf: &[i32; 2], bd: &mut BoolDecoder| {
        let first = (typ == 0) as usize;
        let ctx = (left[LEFT_CONTEXT_INDEX[i]] + above[ABOVE_CONTEXT_INDEX[i]]) as usize;
        let out = &mut coeffs[i * 16..i * 16 + 16];
        let c = decode_block(bd, &probs[typ], ctx, first, dqf, out);
        let t = (c != first) as u8;
        nonzero |= t != 0;
        left[LEFT_CONTEXT_INDEX[i]] = t;
        above[ABOVE_CONTEXT_INDEX[i]] = t;
    };
    let y_type = if has_y2 {
        block(24, 1, &dq[2], bd);
        0
    } else {
        3
    };
    for i in 0..16 {
        block(i, y_type, &dq[0], bd);
    }
    for i in 16..24 {
        block(i, 2, &dq[1], bd);
    }
    nonzero
}

/// Bitta 4x4 blok tokenlari. Qaytaradi: dixie dagi tugaş paytidagi `c`.
fn decode_block(
    bd: &mut BoolDecoder,
    probs: &[[[u8; 11]; 3]; 8],
    ctx: usize,
    first: usize,
    dqf: &[i32; 2],
    out: &mut [i16],
) -> usize {
    let mut c = first;
    let mut p = &probs[BANDS[c]][ctx.min(2)];
    loop {
        if !bd.get(p[0]) {
            return c; // EOB
        }
        // Nol tokenlar ketma-ketligi (keyin EOB tekşirilmaydi)
        while !bd.get(p[1]) {
            if c >= 15 {
                return c; // buzilgan maʼlumot uçun
            }
            c += 1;
            p = &probs[BANDS[c]][0];
        }
        let v: i32 = if !bd.get(p[2]) {
            1
        } else if !bd.get(p[3]) {
            if !bd.get(p[4]) {
                2
            } else if !bd.get(p[5]) {
                3
            } else {
                4
            }
        } else {
            let cat = if !bd.get(p[6]) {
                if !bd.get(p[7]) { 0 } else { 1 }
            } else if !bd.get(p[8]) {
                if !bd.get(p[9]) { 2 } else { 3 }
            } else if !bd.get(p[10]) {
                4
            } else {
                5
            };
            let (min, len, ep) = &EXTRABITS[cat];
            let mut val = *min;
            for b in (0..*len).rev() {
                val += (bd.get(ep[b]) as i32) << b;
            }
            val
        };
        let sv = if bd.bit() { -v } else { v };
        out[ZIGZAG[c]] = (sv * dqf[(c > 0) as usize]) as i16;
        if c == 15 {
            return 15;
        }
        c += 1;
        p = &probs[BANDS[c]][if v == 1 { 1 } else { 2 }];
    }
}

// ---------------------------------------------------------------------------
// Teskari transformatsiyalar — idct_add.c
// ---------------------------------------------------------------------------

/// Ikkinçi tartibli (Y2) Uolş-Adamar teskari transformatsiyasi; natija Y bloklarining
/// DC koeffitsiyentlariga yoziladi (fixup_dc_coeffs).
fn walsh_fixup(coeffs: &mut [i16; 400]) {
    let ip = &coeffs[384..400];
    let mut tmp = [0i16; 16];
    for i in 0..4 {
        let a1 = ip[i] as i32 + ip[12 + i] as i32;
        let b1 = ip[4 + i] as i32 + ip[8 + i] as i32;
        let c1 = ip[4 + i] as i32 - ip[8 + i] as i32;
        let d1 = ip[i] as i32 - ip[12 + i] as i32;
        tmp[i] = (a1 + b1) as i16;
        tmp[4 + i] = (c1 + d1) as i16;
        tmp[8 + i] = (a1 - b1) as i16;
        tmp[12 + i] = (d1 - c1) as i16;
    }
    for i in 0..4 {
        let r = &tmp[i * 4..i * 4 + 4];
        let a1 = r[0] as i32 + r[3] as i32;
        let b1 = r[1] as i32 + r[2] as i32;
        let c1 = r[1] as i32 - r[2] as i32;
        let d1 = r[0] as i32 - r[3] as i32;
        let out = [a1 + b1, c1 + d1, a1 - b1, d1 - c1];
        for j in 0..4 {
            coeffs[(i * 4 + j) * 16] = ((out[j] + 3) >> 3) as i16;
        }
    }
}

const COSPI8SQRT2MINUS1: i32 = 20091;
const SINPI8SQRT2: i32 = 35468;

/// Teskari DCT va qoldiqni bashoratga qöşiş: dst[doff..] = clamp(pred + idct(coeffs)).
fn idct_add(dst: &mut [u8], doff: usize, dstride: usize, pred: &[u8], pstride: usize, coeffs: &[i16]) {
    if coeffs.iter().all(|&c| c == 0) {
        for r in 0..4 {
            dst[doff + r * dstride..doff + r * dstride + 4].copy_from_slice(&pred[r * pstride..r * pstride + 4]);
        }
        return;
    }
    let mut tmp = [0i16; 16];
    for i in 0..4 {
        let ip = |k: usize| coeffs[i + 4 * k] as i32;
        let a1 = ip(0) + ip(2);
        let b1 = ip(0) - ip(2);
        let c1 = ((ip(1) * SINPI8SQRT2) >> 16) - (ip(3) + ((ip(3) * COSPI8SQRT2MINUS1) >> 16));
        let d1 = (ip(1) + ((ip(1) * COSPI8SQRT2MINUS1) >> 16)) + ((ip(3) * SINPI8SQRT2) >> 16);
        tmp[i] = (a1 + d1) as i16;
        tmp[12 + i] = (a1 - d1) as i16;
        tmp[4 + i] = (b1 + c1) as i16;
        tmp[8 + i] = (b1 - c1) as i16;
    }
    for i in 0..4 {
        let t = |k: usize| tmp[i * 4 + k] as i32;
        let a1 = t(0) + t(2);
        let b1 = t(0) - t(2);
        let c1 = ((t(1) * SINPI8SQRT2) >> 16) - (t(3) + ((t(3) * COSPI8SQRT2MINUS1) >> 16));
        let d1 = (t(1) + ((t(1) * COSPI8SQRT2MINUS1) >> 16)) + ((t(3) * SINPI8SQRT2) >> 16);
        let res = [(a1 + d1 + 4) >> 3, (b1 + c1 + 4) >> 3, (b1 - c1 + 4) >> 3, (a1 - d1 + 4) >> 3];
        for j in 0..4 {
            let v = pred[i * pstride + j] as i32 + res[j];
            dst[doff + i * dstride + j] = v.clamp(0, 255) as u8;
        }
    }
}

// ---------------------------------------------------------------------------
// Intra bashorat yordamçilari
// ---------------------------------------------------------------------------

/// 16x16 yoki 8x8 intra bashorat (DC/V/H/TM). Kadr taşqarisi: yuqorisi 127,
/// çapi 129 (dixie fixup_left/fixup_above).
fn predict_nxn(p: &[u8], stride: usize, x: usize, y: usize, n: usize, mode: u8, out: &mut [u8]) {
    let mut above = [127u8; 16];
    let mut left = [129u8; 16];
    let corner = if y == 0 { 127 } else if x == 0 { 129 } else { p[(y - 1) * stride + x - 1] };
    if y > 0 {
        above[..n].copy_from_slice(&p[(y - 1) * stride + x..(y - 1) * stride + x + n]);
    }
    if x > 0 {
        for i in 0..n {
            left[i] = p[(y + i) * stride + x - 1];
        }
    }
    let shift = if n == 16 { 3 } else { 2 };
    for r in 0..n {
        for c in 0..n {
            out[r * n + c] = match mode {
                V_PRED => above[c],
                H_PRED => left[r],
                TM_PRED => (left[r] as i32 + above[c] as i32 - corner as i32).clamp(0, 255) as u8,
                _ => 0,
            };
        }
    }
    if mode == DC_PRED {
        let sa: u32 = above[..n].iter().map(|&v| v as u32).sum();
        let sl: u32 = left[..n].iter().map(|&v| v as u32).sum();
        let dc = match (x > 0, y > 0) {
            (true, true) => (sa + sl + n as u32) >> (shift + 2),
            (false, true) => (sa + (n as u32 >> 1)) >> (shift + 1),
            (true, false) => (sl + (n as u32 >> 1)) >> (shift + 1),
            (false, false) => 128,
        };
        out[..n * n].fill(dc as u8);
    }
}

/// 4x4 intra bashorat. top[0] — burç (P), top[1..9] — A[0..8], left — L[0..4].
fn predict_4x4(mode: u8, top: &[u8; 9], left: &[u8; 4], out: &mut [u8; 16]) {
    let a = |i: usize| top[1 + i] as u32;
    let l = |i: usize| left[i] as u32;
    let pc = top[0] as u32;
    let avg2 = |x: u32, y: u32| ((x + y + 1) >> 1) as u8;
    let avg3 = |x: u32, y: u32, z: u32| ((x + 2 * y + z + 2) >> 2) as u8;
    let mut set = |r: usize, row: [u8; 4]| out[r * 4..r * 4 + 4].copy_from_slice(&row);
    match mode {
        B_DC_PRED => {
            let dc = ((0..4).map(|i| a(i) + l(i)).sum::<u32>() + 4) >> 3;
            for r in 0..4 {
                set(r, [dc as u8; 4]);
            }
        }
        B_TM_PRED => {
            for r in 0..4 {
                let v = |c: usize| (l(r) as i32 + a(c) as i32 - pc as i32).clamp(0, 255) as u8;
                set(r, [v(0), v(1), v(2), v(3)]);
            }
        }
        B_VE_PRED => {
            let row = [avg3(pc, a(0), a(1)), avg3(a(0), a(1), a(2)), avg3(a(1), a(2), a(3)), avg3(a(2), a(3), a(4))];
            for r in 0..4 {
                set(r, row);
            }
        }
        B_HE_PRED => {
            set(0, [avg3(pc, l(0), l(1)); 4]);
            set(1, [avg3(l(0), l(1), l(2)); 4]);
            set(2, [avg3(l(1), l(2), l(3)); 4]);
            set(3, [avg3(l(2), l(3), l(3)); 4]);
        }
        B_LD_PRED => {
            let d = |i: usize| if i < 6 { avg3(a(i), a(i + 1), a(i + 2)) } else { avg3(a(6), a(7), a(7)) };
            for r in 0..4 {
                set(r, [d(r), d(r + 1), d(r + 2), d(r + 3)]);
            }
        }
        B_RD_PRED => {
            let e = [l(3), l(2), l(1), l(0), pc, a(0), a(1), a(2), a(3)];
            for r in 0..4 {
                let v = |c: usize| avg3(e[3 - r + c], e[4 - r + c], e[5 - r + c]);
                set(r, [v(0), v(1), v(2), v(3)]);
            }
        }
        B_VR_PRED => {
            let r0 = [avg2(pc, a(0)), avg2(a(0), a(1)), avg2(a(1), a(2)), avg2(a(2), a(3))];
            let r1 = [avg3(l(0), pc, a(0)), avg3(pc, a(0), a(1)), avg3(a(0), a(1), a(2)), avg3(a(1), a(2), a(3))];
            set(0, r0);
            set(1, r1);
            set(2, [avg3(l(1), l(0), pc), r0[0], r0[1], r0[2]]);
            set(3, [avg3(l(2), l(1), l(0)), r1[0], r1[1], r1[2]]);
        }
        B_VL_PRED => {
            let r0 = [avg2(a(0), a(1)), avg2(a(1), a(2)), avg2(a(2), a(3)), avg2(a(3), a(4))];
            let r1 = [avg3(a(0), a(1), a(2)), avg3(a(1), a(2), a(3)), avg3(a(2), a(3), a(4)), avg3(a(3), a(4), a(5))];
            set(0, r0);
            set(1, r1);
            set(2, [r0[1], r0[2], r0[3], avg3(a(4), a(5), a(6))]);
            set(3, [r1[1], r1[2], r1[3], avg3(a(5), a(6), a(7))]);
        }
        B_HD_PRED => {
            let p0 = avg2(l(0), pc);
            let p1 = avg3(l(0), pc, a(0));
            let p4 = avg2(l(1), l(0));
            let p5 = avg3(l(1), l(0), pc);
            let p6 = avg2(l(2), l(1));
            let p7 = avg3(l(2), l(1), l(0));
            set(0, [p0, p1, avg3(pc, a(0), a(1)), avg3(a(0), a(1), a(2))]);
            set(1, [p4, p5, p0, p1]);
            set(2, [p6, p7, p4, p5]);
            set(3, [avg2(l(3), l(2)), avg3(l(3), l(2), l(1)), p6, p7]);
        }
        _ => {
            // B_HU_PRED
            let p2 = avg2(l(1), l(2));
            let p3 = avg3(l(1), l(2), l(3));
            let p4 = avg2(l(2), l(3));
            let p5 = avg3(l(2), l(3), l(3));
            let p6 = left[3];
            set(0, [avg2(l(0), l(1)), avg3(l(0), l(1), l(2)), p2, p3]);
            set(1, [p2, p3, p4, p5]);
            set(2, [p4, p5, p6, p6]);
            set(3, [p6; 4]);
        }
    }
}

// ---------------------------------------------------------------------------
// Harakat kompensatsiyasi — sixtap_2d / filter_block
// ---------------------------------------------------------------------------

/// bw x bh blokni tayanç tekislikdan (pw x ph) MV bilan bashorat qiladi. Kadr
/// taşqarisidagi piksellar eng yaqin chekka pikseldan olinadi (build_mc_border).
#[allow(clippy::too_many_arguments)]
fn mc(
    refp: &[u8],
    pw: usize,
    ph: usize,
    x: i32,
    y: i32,
    mv: Mv,
    bw: usize,
    bh: usize,
    filters: &[[i32; 6]; 8],
    out: &mut [u8],
    ostride: usize,
) {
    const WS: usize = 21; // oyna kengligi: 16 + 5
    let (mx, my) = ((mv.x & 7) as usize, (mv.y & 7) as usize);
    let x0 = x + (mv.x as i32 >> 3) - 2;
    let y0 = y + (mv.y as i32 >> 3) - 2;
    let (ww, wh) = (bw + 5, bh + 5);

    // (bw+5) x (bh+5) oynani yig'ish
    let mut win = [0u8; WS * WS];
    if x0 >= 0 && y0 >= 0 && x0 as usize + ww <= pw && y0 as usize + wh <= ph {
        let (x0, y0) = (x0 as usize, y0 as usize);
        for r in 0..wh {
            let s = (y0 + r) * pw + x0;
            win[r * WS..r * WS + ww].copy_from_slice(&refp[s..s + ww]);
        }
    } else {
        let (pwi, phi) = (pw as i32, ph as i32);
        for r in 0..wh {
            let yy = (y0 + r as i32).clamp(0, phi - 1) as usize;
            for c in 0..ww {
                let xx = (x0 + c as i32).clamp(0, pwi - 1) as usize;
                win[r * WS + c] = refp[yy * pw + xx];
            }
        }
    }

    if mx == 0 && my == 0 {
        for r in 0..bh {
            out[r * ostride..r * ostride + bw].copy_from_slice(&win[(r + 2) * WS + 2..(r + 2) * WS + 2 + bw]);
        }
        return;
    }
    let tap = |s: &[u8], i: usize, step: usize, f: &[i32; 6]| -> u8 {
        let mut t = 64;
        for k in 0..6 {
            t += s[i + k * step] as i32 * f[k];
        }
        (t >> 7).clamp(0, 255) as u8
    };
    // Gorizontal ötiş (bh+5 qator), keyin vertikal — har doim ikkala ötiş (dixie kabi;
    // nol filtr aynan nusxa beradi)
    let mut tmp = [0u8; WS * 16];
    let fx = &filters[mx];
    for r in 0..wh {
        for c in 0..bw {
            tmp[r * 16 + c] = tap(&win, r * WS + c, 1, fx);
        }
    }
    let fy = &filters[my];
    for r in 0..bh {
        for c in 0..bw {
            out[r * ostride + c] = tap(&tmp, r * 16 + c, 16, fy);
        }
    }
}

// ---------------------------------------------------------------------------
// Halqa filtri yordamçilari
// ---------------------------------------------------------------------------

#[inline]
fn s8(x: i32) -> i32 {
    x.clamp(-128, 127)
}

#[inline]
fn u8c(x: i32) -> u8 {
    x.clamp(0, 255) as u8
}

/// filter_common: use_outer_taps bölsa p1-q1 ham hisobga olinadi, aks holda p1/q1 ham
/// özgaradi (subblock filtri).
#[inline]
fn filter_common(b: &mut [u8], pos: usize, step: usize, outer: bool) {
    let (p1, p0, q0, q1) = (
        b[pos - 2 * step] as i32,
        b[pos - step] as i32,
        b[pos] as i32,
        b[pos + step] as i32,
    );
    let mut a = 3 * (q0 - p0);
    if outer {
        a += s8(p1 - q1);
    }
    let a = s8(a);
    let f1 = (a + 4).min(127) >> 3;
    let f2 = (a + 3).min(127) >> 3;
    b[pos - step] = u8c(p0 + f2);
    b[pos] = u8c(q0 - f1);
    if !outer {
        let a = (f1 + 1) >> 1;
        b[pos - 2 * step] = u8c(p1 + a);
        b[pos + step] = u8c(q1 - a);
    }
}

/// Oddiy filtr: bitta 16 pikselli chekka. `step` — chekkaga tik, `along` — chekka böylab.
fn edge_simple(b: &mut [u8], mut pos: usize, step: usize, along: usize, limit: i32) {
    for _ in 0..16 {
        let (p1, p0, q0, q1) = (
            b[pos - 2 * step] as i32,
            b[pos - step] as i32,
            b[pos] as i32,
            b[pos + step] as i32,
        );
        if (p0 - q0).abs() * 2 + ((p1 - q1).abs() >> 1) <= limit {
            filter_common(b, pos, step, true);
        }
        pos += along;
    }
}

/// Normal filtr: MB chekkasi (`mb_edge`) yoki ichki subblok chekkasi.
#[allow(clippy::too_many_arguments)]
fn edge_normal(b: &mut [u8], mut pos: usize, step: usize, along: usize, n: usize, e: i32, i: i32, hev_t: i32, mb_edge: bool) {
    for _ in 0..n {
        let px = |k: isize| b[(pos as isize + k * step as isize) as usize] as i32;
        let (p3, p2, p1, p0, q0, q1, q2, q3) = (px(-4), px(-3), px(-2), px(-1), px(0), px(1), px(2), px(3));
        if (p0 - q0).abs() * 2 + ((p1 - q1).abs() >> 1) <= 2 * e + i
            && (p3 - p2).abs() <= i
            && (p2 - p1).abs() <= i
            && (p1 - p0).abs() <= i
            && (q3 - q2).abs() <= i
            && (q2 - q1).abs() <= i
            && (q1 - q0).abs() <= i
        {
            let hev = (p1 - p0).abs() > hev_t || (q1 - q0).abs() > hev_t;
            if !mb_edge {
                filter_common(b, pos, step, hev);
            } else if hev {
                filter_common(b, pos, step, true);
            } else {
                // filter_mb_edge
                let w = s8(s8(p1 - q1) + 3 * (q0 - p0));
                let a = (27 * w + 63) >> 7;
                b[pos - step] = u8c(p0 + a);
                b[pos] = u8c(q0 - a);
                let a = (18 * w + 63) >> 7;
                b[pos - 2 * step] = u8c(p1 + a);
                b[pos + step] = u8c(q1 - a);
                let a = (9 * w + 63) >> 7;
                b[pos - 3 * step] = u8c(p2 + a);
                b[pos + 2 * step] = u8c(q2 - a);
            }
        }
        pos += along;
    }
}

// ---------------------------------------------------------------------------
// Jadvallar (vp8_prob_data.h, modemv_data.h, dequant_data.h dan aynan)
// ---------------------------------------------------------------------------

const COEFF_UPDATE_PROBS: [[[[u8; 11]; 3]; 8]; 4] = [
    [
        [
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [176, 246, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [223, 241, 252, 255, 255, 255, 255, 255, 255, 255, 255],
            [249, 253, 253, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 244, 252, 255, 255, 255, 255, 255, 255, 255, 255],
            [234, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [253, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 246, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [239, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [254, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 248, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [251, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [251, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [254, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 254, 253, 255, 254, 255, 255, 255, 255, 255, 255],
            [250, 255, 254, 255, 254, 255, 255, 255, 255, 255, 255],
            [254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
    ],
    [
        [
            [217, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [225, 252, 241, 253, 255, 255, 254, 255, 255, 255, 255],
            [234, 250, 241, 250, 253, 255, 253, 254, 255, 255, 255],
        ],
        [
            [255, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [223, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [238, 253, 254, 254, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 248, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [249, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 253, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [247, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [252, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [253, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 254, 253, 255, 255, 255, 255, 255, 255, 255, 255],
            [250, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
    ],
    [
        [
            [186, 251, 250, 255, 255, 255, 255, 255, 255, 255, 255],
            [234, 251, 244, 254, 255, 255, 255, 255, 255, 255, 255],
            [251, 251, 243, 253, 254, 255, 254, 255, 255, 255, 255],
        ],
        [
            [255, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [236, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [251, 253, 253, 254, 254, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [254, 254, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [254, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
    ],
    [
        [
            [248, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [250, 254, 252, 254, 255, 255, 255, 255, 255, 255, 255],
            [248, 254, 249, 253, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 253, 253, 255, 255, 255, 255, 255, 255, 255, 255],
            [246, 253, 253, 255, 255, 255, 255, 255, 255, 255, 255],
            [252, 254, 251, 254, 254, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 254, 252, 255, 255, 255, 255, 255, 255, 255, 255],
            [248, 254, 253, 255, 255, 255, 255, 255, 255, 255, 255],
            [253, 255, 254, 254, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 251, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [245, 251, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [253, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 251, 253, 255, 255, 255, 255, 255, 255, 255, 255],
            [252, 253, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 252, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [249, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 254, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 255, 253, 255, 255, 255, 255, 255, 255, 255, 255],
            [250, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
        [
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            [255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
        ],
    ],
];

const DEFAULT_COEFF_PROBS: [[[[u8; 11]; 3]; 8]; 4] = [
    [
        [
            [128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128],
            [128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128],
            [128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128],
        ],
        [
            [253, 136, 254, 255, 228, 219, 128, 128, 128, 128, 128],
            [189, 129, 242, 255, 227, 213, 255, 219, 128, 128, 128],
            [106, 126, 227, 252, 214, 209, 255, 255, 128, 128, 128],
        ],
        [
            [  1,  98, 248, 255, 236, 226, 255, 255, 128, 128, 128],
            [181, 133, 238, 254, 221, 234, 255, 154, 128, 128, 128],
            [ 78, 134, 202, 247, 198, 180, 255, 219, 128, 128, 128],
        ],
        [
            [  1, 185, 249, 255, 243, 255, 128, 128, 128, 128, 128],
            [184, 150, 247, 255, 236, 224, 128, 128, 128, 128, 128],
            [ 77, 110, 216, 255, 236, 230, 128, 128, 128, 128, 128],
        ],
        [
            [  1, 101, 251, 255, 241, 255, 128, 128, 128, 128, 128],
            [170, 139, 241, 252, 236, 209, 255, 255, 128, 128, 128],
            [ 37, 116, 196, 243, 228, 255, 255, 255, 128, 128, 128],
        ],
        [
            [  1, 204, 254, 255, 245, 255, 128, 128, 128, 128, 128],
            [207, 160, 250, 255, 238, 128, 128, 128, 128, 128, 128],
            [102, 103, 231, 255, 211, 171, 128, 128, 128, 128, 128],
        ],
        [
            [  1, 152, 252, 255, 240, 255, 128, 128, 128, 128, 128],
            [177, 135, 243, 255, 234, 225, 128, 128, 128, 128, 128],
            [ 80, 129, 211, 255, 194, 224, 128, 128, 128, 128, 128],
        ],
        [
            [  1,   1, 255, 128, 128, 128, 128, 128, 128, 128, 128],
            [246,   1, 255, 128, 128, 128, 128, 128, 128, 128, 128],
            [255, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128],
        ],
    ],
    [
        [
            [198,  35, 237, 223, 193, 187, 162, 160, 145, 155,  62],
            [131,  45, 198, 221, 172, 176, 220, 157, 252, 221,   1],
            [ 68,  47, 146, 208, 149, 167, 221, 162, 255, 223, 128],
        ],
        [
            [  1, 149, 241, 255, 221, 224, 255, 255, 128, 128, 128],
            [184, 141, 234, 253, 222, 220, 255, 199, 128, 128, 128],
            [ 81,  99, 181, 242, 176, 190, 249, 202, 255, 255, 128],
        ],
        [
            [  1, 129, 232, 253, 214, 197, 242, 196, 255, 255, 128],
            [ 99, 121, 210, 250, 201, 198, 255, 202, 128, 128, 128],
            [ 23,  91, 163, 242, 170, 187, 247, 210, 255, 255, 128],
        ],
        [
            [  1, 200, 246, 255, 234, 255, 128, 128, 128, 128, 128],
            [109, 178, 241, 255, 231, 245, 255, 255, 128, 128, 128],
            [ 44, 130, 201, 253, 205, 192, 255, 255, 128, 128, 128],
        ],
        [
            [  1, 132, 239, 251, 219, 209, 255, 165, 128, 128, 128],
            [ 94, 136, 225, 251, 218, 190, 255, 255, 128, 128, 128],
            [ 22, 100, 174, 245, 186, 161, 255, 199, 128, 128, 128],
        ],
        [
            [  1, 182, 249, 255, 232, 235, 128, 128, 128, 128, 128],
            [124, 143, 241, 255, 227, 234, 128, 128, 128, 128, 128],
            [ 35,  77, 181, 251, 193, 211, 255, 205, 128, 128, 128],
        ],
        [
            [  1, 157, 247, 255, 236, 231, 255, 255, 128, 128, 128],
            [121, 141, 235, 255, 225, 227, 255, 255, 128, 128, 128],
            [ 45,  99, 188, 251, 195, 217, 255, 224, 128, 128, 128],
        ],
        [
            [  1,   1, 251, 255, 213, 255, 128, 128, 128, 128, 128],
            [203,   1, 248, 255, 255, 128, 128, 128, 128, 128, 128],
            [137,   1, 177, 255, 224, 255, 128, 128, 128, 128, 128],
        ],
    ],
    [
        [
            [253,   9, 248, 251, 207, 208, 255, 192, 128, 128, 128],
            [175,  13, 224, 243, 193, 185, 249, 198, 255, 255, 128],
            [ 73,  17, 171, 221, 161, 179, 236, 167, 255, 234, 128],
        ],
        [
            [  1,  95, 247, 253, 212, 183, 255, 255, 128, 128, 128],
            [239,  90, 244, 250, 211, 209, 255, 255, 128, 128, 128],
            [155,  77, 195, 248, 188, 195, 255, 255, 128, 128, 128],
        ],
        [
            [  1,  24, 239, 251, 218, 219, 255, 205, 128, 128, 128],
            [201,  51, 219, 255, 196, 186, 128, 128, 128, 128, 128],
            [ 69,  46, 190, 239, 201, 218, 255, 228, 128, 128, 128],
        ],
        [
            [  1, 191, 251, 255, 255, 128, 128, 128, 128, 128, 128],
            [223, 165, 249, 255, 213, 255, 128, 128, 128, 128, 128],
            [141, 124, 248, 255, 255, 128, 128, 128, 128, 128, 128],
        ],
        [
            [  1,  16, 248, 255, 255, 128, 128, 128, 128, 128, 128],
            [190,  36, 230, 255, 236, 255, 128, 128, 128, 128, 128],
            [149,   1, 255, 128, 128, 128, 128, 128, 128, 128, 128],
        ],
        [
            [  1, 226, 255, 128, 128, 128, 128, 128, 128, 128, 128],
            [247, 192, 255, 128, 128, 128, 128, 128, 128, 128, 128],
            [240, 128, 255, 128, 128, 128, 128, 128, 128, 128, 128],
        ],
        [
            [  1, 134, 252, 255, 255, 128, 128, 128, 128, 128, 128],
            [213,  62, 250, 255, 255, 128, 128, 128, 128, 128, 128],
            [ 55,  93, 255, 128, 128, 128, 128, 128, 128, 128, 128],
        ],
        [
            [128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128],
            [128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128],
            [128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128],
        ],
    ],
    [
        [
            [202,  24, 213, 235, 186, 191, 220, 160, 240, 175, 255],
            [126,  38, 182, 232, 169, 184, 228, 174, 255, 187, 128],
            [ 61,  46, 138, 219, 151, 178, 240, 170, 255, 216, 128],
        ],
        [
            [  1, 112, 230, 250, 199, 191, 247, 159, 255, 255, 128],
            [166, 109, 228, 252, 211, 215, 255, 174, 128, 128, 128],
            [ 39,  77, 162, 232, 172, 180, 245, 178, 255, 255, 128],
        ],
        [
            [  1,  52, 220, 246, 198, 199, 249, 220, 255, 255, 128],
            [124,  74, 191, 243, 183, 193, 250, 221, 255, 255, 128],
            [ 24,  71, 130, 219, 154, 170, 243, 182, 255, 255, 128],
        ],
        [
            [  1, 182, 225, 249, 219, 240, 255, 224, 128, 128, 128],
            [149, 150, 226, 252, 216, 205, 255, 171, 128, 128, 128],
            [ 28, 108, 170, 242, 183, 194, 254, 223, 255, 255, 128],
        ],
        [
            [  1,  81, 230, 252, 204, 203, 255, 192, 128, 128, 128],
            [123, 102, 209, 247, 188, 196, 255, 233, 128, 128, 128],
            [ 20,  95, 153, 243, 164, 173, 255, 203, 128, 128, 128],
        ],
        [
            [  1, 222, 248, 255, 216, 213, 128, 128, 128, 128, 128],
            [168, 175, 246, 252, 235, 205, 255, 255, 128, 128, 128],
            [ 47, 116, 215, 255, 211, 212, 255, 255, 128, 128, 128],
        ],
        [
            [  1, 121, 236, 253, 212, 214, 255, 255, 128, 128, 128],
            [141,  84, 213, 252, 201, 202, 255, 219, 128, 128, 128],
            [ 42,  80, 160, 240, 162, 185, 255, 205, 128, 128, 128],
        ],
        [
            [  1,   1, 255, 128, 128, 128, 128, 128, 128, 128, 128],
            [244,   1, 255, 128, 128, 128, 128, 128, 128, 128, 128],
            [238,   1, 255, 128, 128, 128, 128, 128, 128, 128, 128],
        ],
    ],
];

const MV_UPDATE_PROBS: [[u8; 19]; 2] = [
    [237, 246, 253, 253, 254, 254, 254, 254, 254, 254, 254, 254, 254, 254, 250, 250, 252, 254, 254],
    [231, 243, 245, 253, 254, 254, 254, 254, 254, 254, 254, 254, 254, 254, 251, 251, 254, 254, 254],
];

const DEFAULT_MV_PROBS: [[u8; 19]; 2] = [
    [162, 128, 225, 146, 172, 147, 214,  39, 156, 128, 129, 132,  75, 145, 178, 206, 239, 254, 254],
    [164, 128, 204, 170, 119, 235, 140, 230, 228, 128, 130, 130,  74, 148, 180, 203, 236, 254, 254],
];

const KF_B_MODE_PROBS: [[[u8; 9]; 10]; 10] = [
    [
        [231, 120,  48,  89, 115, 113, 120, 152, 112],
        [152, 179,  64, 126, 170, 118,  46,  70,  95],
        [175,  69, 143,  80,  85,  82,  72, 155, 103],
        [ 56,  58,  10, 171, 218, 189,  17,  13, 152],
        [144,  71,  10,  38, 171, 213, 144,  34,  26],
        [114,  26,  17, 163,  44, 195,  21,  10, 173],
        [121,  24,  80, 195,  26,  62,  44,  64,  85],
        [170,  46,  55,  19, 136, 160,  33, 206,  71],
        [ 63,  20,   8, 114, 114, 208,  12,   9, 226],
        [ 81,  40,  11,  96, 182,  84,  29,  16,  36],
    ],
    [
        [134, 183,  89, 137,  98, 101, 106, 165, 148],
        [ 72, 187, 100, 130, 157, 111,  32,  75,  80],
        [ 66, 102, 167,  99,  74,  62,  40, 234, 128],
        [ 41,  53,   9, 178, 241, 141,  26,   8, 107],
        [104,  79,  12,  27, 217, 255,  87,  17,   7],
        [ 74,  43,  26, 146,  73, 166,  49,  23, 157],
        [ 65,  38, 105, 160,  51,  52,  31, 115, 128],
        [ 87,  68,  71,  44, 114,  51,  15, 186,  23],
        [ 47,  41,  14, 110, 182, 183,  21,  17, 194],
        [ 66,  45,  25, 102, 197, 189,  23,  18,  22],
    ],
    [
        [ 88,  88, 147, 150,  42,  46,  45, 196, 205],
        [ 43,  97, 183, 117,  85,  38,  35, 179,  61],
        [ 39,  53, 200,  87,  26,  21,  43, 232, 171],
        [ 56,  34,  51, 104, 114, 102,  29,  93,  77],
        [107,  54,  32,  26,  51,   1,  81,  43,  31],
        [ 39,  28,  85, 171,  58, 165,  90,  98,  64],
        [ 34,  22, 116, 206,  23,  34,  43, 166,  73],
        [ 68,  25, 106,  22,  64, 171,  36, 225, 114],
        [ 34,  19,  21, 102, 132, 188,  16,  76, 124],
        [ 62,  18,  78,  95,  85,  57,  50,  48,  51],
    ],
    [
        [193, 101,  35, 159, 215, 111,  89,  46, 111],
        [ 60, 148,  31, 172, 219, 228,  21,  18, 111],
        [112, 113,  77,  85, 179, 255,  38, 120, 114],
        [ 40,  42,   1, 196, 245, 209,  10,  25, 109],
        [100,  80,   8,  43, 154,   1,  51,  26,  71],
        [ 88,  43,  29, 140, 166, 213,  37,  43, 154],
        [ 61,  63,  30, 155,  67,  45,  68,   1, 209],
        [142,  78,  78,  16, 255, 128,  34, 197, 171],
        [ 41,  40,   5, 102, 211, 183,   4,   1, 221],
        [ 51,  50,  17, 168, 209, 192,  23,  25,  82],
    ],
    [
        [125,  98,  42,  88, 104,  85, 117, 175,  82],
        [ 95,  84,  53,  89, 128, 100, 113, 101,  45],
        [ 75,  79, 123,  47,  51, 128,  81, 171,   1],
        [ 57,  17,   5,  71, 102,  57,  53,  41,  49],
        [115,  21,   2,  10, 102, 255, 166,  23,   6],
        [ 38,  33,  13, 121,  57,  73,  26,   1,  85],
        [ 41,  10,  67, 138,  77, 110,  90,  47, 114],
        [101,  29,  16,  10,  85, 128, 101, 196,  26],
        [ 57,  18,  10, 102, 102, 213,  34,  20,  43],
        [117,  20,  15,  36, 163, 128,  68,   1,  26],
    ],
    [
        [138,  31,  36, 171,  27, 166,  38,  44, 229],
        [ 67,  87,  58, 169,  82, 115,  26,  59, 179],
        [ 63,  59,  90, 180,  59, 166,  93,  73, 154],
        [ 40,  40,  21, 116, 143, 209,  34,  39, 175],
        [ 57,  46,  22,  24, 128,   1,  54,  17,  37],
        [ 47,  15,  16, 183,  34, 223,  49,  45, 183],
        [ 46,  17,  33, 183,   6,  98,  15,  32, 183],
        [ 65,  32,  73, 115,  28, 128,  23, 128, 205],
        [ 40,   3,   9, 115,  51, 192,  18,   6, 223],
        [ 87,  37,   9, 115,  59,  77,  64,  21,  47],
    ],
    [
        [104,  55,  44, 218,   9,  54,  53, 130, 226],
        [ 64,  90,  70, 205,  40,  41,  23,  26,  57],
        [ 54,  57, 112, 184,   5,  41,  38, 166, 213],
        [ 30,  34,  26, 133, 152, 116,  10,  32, 134],
        [ 75,  32,  12,  51, 192, 255, 160,  43,  51],
        [ 39,  19,  53, 221,  26, 114,  32,  73, 255],
        [ 31,   9,  65, 234,   2,  15,   1, 118,  73],
        [ 88,  31,  35,  67, 102,  85,  55, 186,  85],
        [ 56,  21,  23, 111,  59, 205,  45,  37, 192],
        [ 55,  38,  70, 124,  73, 102,   1,  34,  98],
    ],
    [
        [102,  61,  71,  37,  34,  53,  31, 243, 192],
        [ 69,  60,  71,  38,  73, 119,  28, 222,  37],
        [ 68,  45, 128,  34,   1,  47,  11, 245, 171],
        [ 62,  17,  19,  70, 146,  85,  55,  62,  70],
        [ 75,  15,   9,   9,  64, 255, 184, 119,  16],
        [ 37,  43,  37, 154, 100, 163,  85, 160,   1],
        [ 63,   9,  92, 136,  28,  64,  32, 201,  85],
        [ 86,   6,  28,   5,  64, 255,  25, 248,   1],
        [ 56,   8,  17, 132, 137, 255,  55, 116, 128],
        [ 58,  15,  20,  82, 135,  57,  26, 121,  40],
    ],
    [
        [164,  50,  31, 137, 154, 133,  25,  35, 218],
        [ 51, 103,  44, 131, 131, 123,  31,   6, 158],
        [ 86,  40,  64, 135, 148, 224,  45, 183, 128],
        [ 22,  26,  17, 131, 240, 154,  14,   1, 209],
        [ 83,  12,  13,  54, 192, 255,  68,  47,  28],
        [ 45,  16,  21,  91,  64, 222,   7,   1, 197],
        [ 56,  21,  39, 155,  60, 138,  23, 102, 213],
        [ 85,  26,  85,  85, 128, 128,  32, 146, 171],
        [ 18,  11,   7,  63, 144, 171,   4,   4, 246],
        [ 35,  27,  10, 146, 174, 171,  12,  26, 128],
    ],
    [
        [190,  80,  35,  99, 180,  80, 126,  54,  45],
        [ 85, 126,  47,  87, 176,  51,  41,  20,  32],
        [101,  75, 128, 139, 118, 146, 116, 128,  85],
        [ 56,  41,  15, 176, 236,  85,  37,   9,  62],
        [146,  36,  19,  30, 171, 255,  97,  27,  20],
        [ 71,  30,  17, 119, 118, 255,  17,  18, 138],
        [101,  38,  60, 138,  55,  70,  43,  26, 142],
        [138,  45,  61,  62, 219,   1,  81, 188,  64],
        [ 32,  41,  20, 117, 151, 142,  20,  21, 163],
        [112,  19,  12,  61, 195, 128,  48,   4,  24],
    ],
];

const DC_Q: [i32; 128] = [
      4,   5,   6,   7,   8,   9,  10,  10,  11,  12,  13,  14,  15,  16,  17,  17,
     18,  19,  20,  20,  21,  21,  22,  22,  23,  23,  24,  25,  25,  26,  27,  28,
     29,  30,  31,  32,  33,  34,  35,  36,  37,  37,  38,  39,  40,  41,  42,  43,
     44,  45,  46,  46,  47,  48,  49,  50,  51,  52,  53,  54,  55,  56,  57,  58,
     59,  60,  61,  62,  63,  64,  65,  66,  67,  68,  69,  70,  71,  72,  73,  74,
     75,  76,  76,  77,  78,  79,  80,  81,  82,  83,  84,  85,  86,  87,  88,  89,
     91,  93,  95,  96,  98, 100, 101, 102, 104, 106, 108, 110, 112, 114, 116, 118,
    122, 124, 126, 128, 130, 132, 134, 136, 138, 140, 143, 145, 148, 151, 154, 157,
];

const AC_Q: [i32; 128] = [
      4,   5,   6,   7,   8,   9,  10,  11,  12,  13,  14,  15,  16,  17,  18,  19,
     20,  21,  22,  23,  24,  25,  26,  27,  28,  29,  30,  31,  32,  33,  34,  35,
     36,  37,  38,  39,  40,  41,  42,  43,  44,  45,  46,  47,  48,  49,  50,  51,
     52,  53,  54,  55,  56,  57,  58,  60,  62,  64,  66,  68,  70,  72,  74,  76,
     78,  80,  82,  84,  86,  88,  90,  92,  94,  96,  98, 100, 102, 104, 106, 108,
    110, 112, 114, 116, 119, 122, 125, 128, 131, 134, 137, 140, 143, 146, 149, 152,
    155, 158, 161, 164, 167, 170, 173, 177, 181, 185, 189, 193, 197, 201, 205, 209,
    213, 217, 221, 225, 229, 234, 239, 245, 249, 254, 259, 264, 269, 274, 279, 284,
];

