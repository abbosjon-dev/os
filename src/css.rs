//! CSS — noldan: uslublar jadvali tahlili (qoidalar, tanlagiçlar, e'lonlar),
//! ranglar, shrift ölçamlari va hisoblangan uslub (meros bilan).
//! Tanlagiçlar: teg, .klass, #id, *, :hover va avlod (bo'şliq) birikmasi;
//! @media (min/max-width, height, orientation) — kö'riş maydoniga qarab; boşqa @-qoidalar taşlanadi.

use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

/// Hisoblangan uslub (element uçun).
#[derive(Clone, Copy, PartialEq)]
pub struct Sty {
    pub color: Option<u32>,
    pub bg: Option<u32>,
    pub size: f32, // CSS piksel (16 — oddiy)
    pub bold: bool,
    pub italic: bool,
    pub align: u8, // 0 — start (yönalişga qarab), 1 — markaz, 2 — öng, 3 — çap, 4 — end, 5 — justify
    pub rtl: bool, // direction: rtl (meros bölib ötadi)
    pub hidden: bool,
    pub underline: Option<bool>,
    pub strike: bool, // text-decoration: line-through
    pub block: Option<bool>, // display: block / inline
    // Quti modeli (meros bölib ötmaydi)
    pub mt: f32,                      // margin-top (CSS px)
    pub mb: f32,                      // margin-bottom
    pub pad: f32,                     // padding (bir xil)
    pub bw: f32,                      // border kengligi
    pub bc: Option<u32>,              // border rangi
    pub radius: [f32; 4],             // border-*-radius: TL, TR, BR, BL (CSS px; manfiy — foiz, -50 = 50%)
    pub maxw: Option<(f32, bool)>,    // width / max-width: (qiymat, foizmi)
    pub center: bool,                 // margin: auto — markazlaş
    // Joylaşuv (flex / grid)
    pub flex: u8,    // 0 — yöq, 1 — flex qator, 2 — flex ustun, 3 — grid
    pub gap: f32,
    pub gcols: u8,   // grid ustunlari soni
    pub justify: u8, // 0 — boşidan, 1 — markaz, 2 — oraliq (space-between), 3 — oxiridan
    pub grow: f32,   // flex: 1 (ustun kengligi ulushi)
    // Joylaşuv: position / float (meros bölib ötmaydi)
    pub pos: u8,                 // 0 — static, 1 — relative, 2 — absolute, 3 — fixed
    pub ins: [Option<f32>; 4],   // top, right, bottom, left (CSS px)
    pub float: u8,               // 0 — yöq, 1 — çap, 2 — öng
    pub clear: u8,               // 1 — left, 2 — right, 3 — both
    // Bezak (meros bölib ötmaydi)
    pub grad: Option<Grad>,      // background(-image): linear-gradient(...)
    pub shadow: Option<Shadow>,  // box-shadow
    // Balandlik (meros bölib ötmaydi): (qiymat, foizmi) — foiz kö'riş maydoni balandligidan
    pub h: Option<(f32, bool)>,     // height
    pub minh: Option<(f32, bool)>,  // min-height
    // Matn (meros bölib ötadi)
    pub lh: f32, // line-height: 0 — normal, > 0 — kö'paytuvçi (raqam), < 0 — -px (px/em/% hisoblangan)
    pub tt: u8,  // text-transform: 0 — none, 1 — uppercase, 2 — lowercase, 3 — capitalize
    pub ws: u8,  // white-space (meros): 0 — normal, 1 — nowrap, 2 — pre, 3 — pre-wrap, 4 — pre-line
    // Taşib çiqiş va şaffoflik (meros bölib ötmaydi)
    pub ovf: u8,       // overflow: 0 — visible, 1 — hidden (auto / scroll / clip ham şunday)
    pub ellip: bool,   // text-overflow: ellipsis
    pub opacity: f32,  // opacity: 0..=1
    // calc(): aralaş kenglik — foizli `maxw` ga qöşiladigan px bölagi (calc(50% - 20px) → (50, true) + -20)
    pub wpx: f32,
    // Taxminiy konteyner kontent eni (CSS px; 0 — kö'riş maydoni) — margin/padding/width foizlari uçun (meros)
    pub cw: f32,
    // display: inline-block (meros bölib ötmaydi) va vertical-align: 0 — baseline, 1 — middle, 2 — top, 3 — bottom
    pub ib: bool,
    pub valign: u8,
    // visibility: hidden / collapse — joy saqlanadi, özi çizilmaydi (meros bölib ötadi; visible bilan qaytadi)
    pub invis: bool,
    // z-index (meros bölib ötmaydi): None — auto; faqat joylaşgan (position != static) elementlarda ta'sir qiladi
    pub z: Option<i16>,
    // box-sizing: border-box (meros bölib ötmaydi); false — content-box: width ga padding va çegara qöşiladi
    pub bbox: bool,
    // list-style-type (meros bölib ötadi): LS_* (0 — teg böyiça standart)
    pub lst: u8,
    // letter-spacing (meros bölib ötadi): harflar orasiga qöşiladigan CSS px (manfiy ham)
    pub ls: f32,
    pub tsp: f32, // jadval kataklari orasi (meros): -1 — standart, 0 — border-collapse, > 0 — border-spacing px
    // text-shadow (meros bölib ötadi): (dx, dy, rang) — CSS px
    pub tsh: Option<(f32, f32, u32)>,
    // Effektlar (meros bölib ötmaydi): transform, transition, animation, position: sticky
    pub tf: Option<Tf>,
    pub tr: Option<Trans>,
    pub an: Option<Anim>,
    pub sticky: bool,
    // flex-wrap: wrap va align-items (0 — stretch/start, 1 — center, 2 — end) — meros bölib ötmaydi
    pub fwrap: bool,
    pub aitems: u8,
    // aspect-ratio (en / bo'y; 0 — yöq) va object-fit (0 — fill, 1 — contain, 2 — cover, 3 — none, 4 — scale-down)
    pub ar: f32,
    pub ofit: u8,
    // Çegara tomonlari (bit0 — top, bit1 — right, bit2 — bottom, bit3 — left; 15 — hammasi), meros bölib ötmaydi
    pub bside: u8,
    pub mono: bool,          // font-family: monospace (meros)
    pub tind: f32,           // text-indent: birinçi qator çekinişi, CSS px (meros)
    pub filt: Option<Filt>,  // filter (meros bölib ötmaydi)
    pub ord: i16,            // order (flex bolasi)
    pub aself: u8,           // align-self: 0 — auto, 1 — center, 2 — end, 3 — start
    pub gmin: f32,           // grid: repeat(auto-fill, minmax(Npx, 1fr)) — ustun eng kiçik eni (CSS px)
    pub bx: BoxX,            // quti qöşimçalari: vertikal padding, gorizontal margin, fon rasmi, çegara uslubi
    pub creset: Option<(u64, i32)>, // counter-reset: (nom xeşi, qiymat)
    pub cinc: Option<(u64, i32)>,   // counter-increment: (nom xeşi, qadam)
    pub gspan: u8,           // grid-column: span N (0 — 1; 255 — butun qator)
    pub wb: bool,            // word-break: break-all / overflow-wrap: anywhere (meros)
    pub lsin: bool,          // list-style-position: inside (meros)
    // text-decoration bezagi (meros): bit0..23 rang, bit24 — rang bor, bit25..27 uslub
    // (0 — solid, 1 — double, 2 — dotted, 3 — dashed, 4 — wavy), bit28 — overline
    pub tdeco: u32,
    pub tgrad: Option<Grad>, // background-clip: text — matn gradient bilan böyaladi (meros)
    pub nptr: bool,          // pointer-events: none (meros)
    pub fams: [u64; 3],      // font-family: birinçi uç (umumiy bölmagan) oila nomi xeşi — @font-face uçun (meros)
}

/// "'Zamin Serif', Georgia, serif" → oila nomlari xeşlari (umumiy nomlar — serif, sans-serif … — tuşiriladi).
pub fn parse_families(v: &str) -> [u64; 3] {
    let mut out = [0u64; 3];
    let mut n = 0;
    for f in split_top(v, ',') {
        let f = f.trim().trim_matches(|c| c == '"' || c == '\'' || c == ' ').to_ascii_lowercase();
        let generic = matches!(f.as_str(), "" | "serif" | "sans-serif" | "monospace" | "cursive" | "fantasy" | "system-ui" | "math" | "emoji" | "fangsong" | "inherit" | "initial" | "unset" | "-apple-system" | "blinkmacsystemfont")
            || f.starts_with("ui-");
        if !generic && n < 3 {
            out[n] = name_hash(&f);
            n += 1;
        }
    }
    out
}

/// @font-face qoidalari: (oila nomi, manzil, qalinmi, kursivmi). Manzil — url() lardan birinçi
/// qöllanadigani (TrueType, OpenType CFF, WOFF, WOFF2; EOT va SVG — tuşiriladi).
pub fn font_faces(rules: &[Rule]) -> Vec<(String, String, bool, bool)> {
    let mut v = Vec::new();
    for r in rules.iter().filter(|r| r.sel.is_empty() && r.decls.first().is_some_and(|d| d.0 == "@ff")) {
        let get = |k: &str| r.decls.iter().rev().find(|d| d.0 == k).map(|d| d.1.as_str()).unwrap_or("");
        let fam = get("font-family").trim().trim_matches(|c| c == '"' || c == '\'').to_ascii_lowercase();
        if fam.is_empty() {
            continue;
        }
        let w = get("font-weight").trim().to_ascii_lowercase();
        let bold = w == "bold" || w == "bolder" || parse_f(w.split_whitespace().next().unwrap_or("")).is_some_and(|n| n >= 600.0);
        let italic = matches!(get("font-style").trim().to_ascii_lowercase().as_str(), "italic" | "oblique");
        let url = split_top(get("src"), ',').into_iter().find_map(|part| {
            let low = part.to_ascii_lowercase();
            if !low.contains("url(") || low.contains("embedded-opentype") || low.contains("format(\"svg") || low.contains(".eot") {
                return None;
            }
            extract_url(part)
        });
        if let Some(u) = url {
            v.push((fam, u, bold, italic));
        }
    }
    v
}

pub const TD_COL: u32 = 1 << 24;
pub const TD_OVER: u32 = 1 << 28;
/// text-decoration uslubi (0 — solid, 1 — double, 2 — dotted, 3 — dashed, 4 — wavy).
pub fn td_style(d: u32) -> u8 {
    ((d >> 25) & 7) as u8
}

/// Quti qöşimçalari (meros bölib ötmaydi).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BoxX {
    pub padv: Option<f32>, // vertikal padding (yöq — gorizontal bilan bir xil); -0.0 — aniq nol
    pub ml: f32,           // margin-left (CSS px)
    pub mr: f32,           // margin-right
    pub bgimg: Option<BgImg>,
    pub bsty: u8,          // border-style: 0 — solid, 1 — dashed, 2 — dotted
    pub hot: bool,         // :hover / :focus holatida fon yoki çegara oladi — quti oldindan oçiladi
    pub minw: f32,         // min-width (CSS px)
    pub maxh: Option<f32>, // max-height (CSS px); -webkit-line-clamp ham şu orqali
    pub lclamp: u8,        // -webkit-line-clamp: qatorlar soni
    pub ccount: u8,        // column-count (0/1 — yöq)
    pub cgap: f32,         // column-gap (CSS px, ustunlar uçun)
    pub rspan: u8,         // grid-row: span N
    pub ol: Option<(f32, u32, f32, u8)>, // outline: (eni, rang, outline-offset, uslub 0 — solid, 1 — dashed, 2 — dotted)
    pub bdf: f32,          // backdrop-filter: blur() radiusi (CSS px)
    pub blend: u8,         // mix-blend-mode: BL_*
    pub pchild: f32,       // perspective xossasi: bolalarning 3D burilişlari uçun (px)
    pub clipt: bool,       // background-clip: text
    pub bga: u8,           // fon rangi alfasi (0 — şaffof emas): rgba() / #rrggbbaa
}

/// mix-blend-mode qiymatlari.
pub const BL_MULTIPLY: u8 = 1;
pub const BL_SCREEN: u8 = 2;
pub const BL_OVERLAY: u8 = 3;
pub const BL_DARKEN: u8 = 4;
pub const BL_LIGHTEN: u8 = 5;
pub const BL_DIFFERENCE: u8 = 6;
pub const BL_EXCLUSION: u8 = 7;

impl BoxX {
    pub const NONE: BoxX = BoxX { padv: None, ml: 0.0, mr: 0.0, bgimg: None, bsty: 0, hot: false, minw: 0.0, maxh: None, lclamp: 0, ccount: 0, cgap: 0.0, rspan: 0, ol: None, bdf: 0.0, blend: 0, clipt: false, bga: 0, pchild: 0.0 };
}

/// background-image: url(...) — manzil xeşi, ölçam (0 — auto, 1 — cover, 2 — contain, 3 — eni px),
/// eni (px yoki %, `size == 3`), joyi (x + 3·y; 0 — çap/yuqori, 1 — markaz, 2 — öng/past), takrorlaş.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BgImg {
    pub url: u64,
    pub size: u8,
    pub w: f32,
    pub pos: u8,
    pub rep: bool,
}

/// "url(\"a.png\")" → "a.png".
pub fn extract_url(v: &str) -> Option<String> {
    let low = v.to_ascii_lowercase();
    let i = low.find("url(")?;
    let rest = &v[i + 4..];
    let e = rest.find(')')?;
    let u = rest[..e].trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if u.is_empty() { None } else { Some(String::from(u)) }
}

/// background-position kalit sözlari → x + 3·y.
fn bg_pos(v: &str) -> u8 {
    let (mut x, mut y) = (0u8, 0u8);
    let t: Vec<&str> = v.split_whitespace().collect();
    for (k, w) in t.iter().enumerate() {
        match *w {
            "left" => x = 0,
            "right" => x = 2,
            "top" => y = 0,
            "bottom" => y = 2,
            "center" | "50%" => {
                if t.len() == 1 {
                    (x, y) = (1, 1);
                } else if k == 0 {
                    x = 1;
                } else {
                    y = 1;
                }
            }
            "100%" => {
                if k == 0 { x = 2 } else { y = 2 }
            }
            _ => {}
        }
    }
    x + 3 * y
}

fn bg_size(v: &str, fs: f32) -> (u8, f32) {
    let t = v.split_whitespace().next().unwrap_or("auto");
    match t {
        "cover" => (1, 0.0),
        "contain" => (2, 0.0),
        "auto" => (0, 0.0),
        _ => match t.strip_suffix('%') {
            Some(p) => (4, parse_f(p).unwrap_or(100.0)),
            None => length(t, fs).map(|w| (3, w)).unwrap_or((0, 0.0)),
        },
    }
}

/// counter() ni joy belgisi bilan almaştiriş (HTML tahlilçisi hisoblagiç qiymatini qöyadi):
/// U+E000, nom xeşi (16 lik), ':', uslub belgisi ('1', 'a', 'A', 'i', 'I', '-'), U+E001.
pub fn counter_mark(name: &str, style: char) -> String {
    alloc::format!("\u{E000}{:x}:{}\u{E001}", name_hash(name), style)
}

fn counter_style(v: &str) -> char {
    match v.trim() {
        "lower-alpha" | "lower-latin" => 'a',
        "upper-alpha" | "upper-latin" => 'A',
        "lower-roman" => 'i',
        "upper-roman" => 'I',
        "none" => '-',
        _ => '1',
    }
}

/// counter-reset / counter-increment: "nom [son]" (birinçisi).
fn parse_counter(v: &str, def: i32) -> Option<(u64, i32)> {
    let mut it = v.split_whitespace();
    let n = it.next()?;
    if n == "none" {
        return None;
    }
    let val = it.next().and_then(|x| x.parse::<i32>().ok()).unwrap_or(def);
    Some((name_hash(n), val))
}

/// filter: rang özgartirişlari (CSS Filter Effects tartibida qöllanadi).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Filt {
    pub gray: f32,
    pub sepia: f32,
    pub invert: f32,
    pub bright: f32,
    pub contrast: f32,
    pub sat: f32,
    pub op: f32,
    pub hue: f32, // gradus
    pub blur: f32, // CSS px (faqat rasmlarga)
}

impl Filt {
    pub const ID: Filt = Filt { gray: 0.0, sepia: 0.0, invert: 0.0, bright: 1.0, contrast: 1.0, sat: 1.0, op: 1.0, hue: 0.0, blur: 0.0 };
    /// Bitta RGB rangga filterni qöllaydi.
    pub fn apply(&self, c: u32) -> u32 {
        let (mut r, mut g, mut b) = ((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
        // grayscale / saturate / sepia / hue-rotate — W3C matritsalari
        let mat = |m: [f32; 9], r: f32, g: f32, b: f32| (m[0] * r + m[1] * g + m[2] * b, m[3] * r + m[4] * g + m[5] * b, m[6] * r + m[7] * g + m[8] * b);
        if self.gray > 0.0 {
            let a = 1.0 - self.gray.min(1.0);
            (r, g, b) = mat([0.2126 + 0.7874 * a, 0.7152 - 0.7152 * a, 0.0722 - 0.0722 * a, 0.2126 - 0.2126 * a, 0.7152 + 0.2848 * a, 0.0722 - 0.0722 * a, 0.2126 - 0.2126 * a, 0.7152 - 0.7152 * a, 0.0722 + 0.9278 * a], r, g, b);
        }
        if self.sepia > 0.0 {
            let a = 1.0 - self.sepia.min(1.0);
            (r, g, b) = mat([0.393 + 0.607 * a, 0.769 - 0.769 * a, 0.189 - 0.189 * a, 0.349 - 0.349 * a, 0.686 + 0.314 * a, 0.168 - 0.168 * a, 0.272 - 0.272 * a, 0.534 - 0.534 * a, 0.131 + 0.869 * a], r, g, b);
        }
        if self.sat != 1.0 {
            let a = self.sat.max(0.0);
            (r, g, b) = mat([0.213 + 0.787 * a, 0.715 - 0.715 * a, 0.072 - 0.072 * a, 0.213 - 0.213 * a, 0.715 + 0.285 * a, 0.072 - 0.072 * a, 0.213 - 0.213 * a, 0.715 - 0.715 * a, 0.072 + 0.928 * a], r, g, b);
        }
        if self.hue != 0.0 {
            let a = self.hue * 0.017453292;
            let (c, s) = (crate::image::vector::cos(a), crate::image::vector::sin(a));
            (r, g, b) = mat(
                [
                    0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928,
                    0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283,
                    0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072,
                ],
                r, g, b,
            );
        }
        if self.invert > 0.0 {
            let a = self.invert.min(1.0);
            let f = |x: f32| x * (1.0 - a) + (1.0 - x) * a;
            (r, g, b) = (f(r), f(g), f(b));
        }
        if self.bright != 1.0 {
            (r, g, b) = (r * self.bright, g * self.bright, b * self.bright);
        }
        if self.contrast != 1.0 {
            let f = |x: f32| (x - 0.5) * self.contrast + 0.5;
            (r, g, b) = (f(r), f(g), f(b));
        }
        let q = |x: f32| ((x.clamp(0.0, 1.0) * 255.0 + 0.5) as u32).min(255);
        (q(r) << 16) | (q(g) << 8) | q(b)
    }
    pub fn is_color(&self) -> bool {
        Filt { op: 1.0, blur: 0.0, ..*self } != Filt::ID
    }
}

/// filter: "grayscale(1) brightness(120%) drop-shadow(…)" — rang qismi va (bölsa) drop-shadow (soya sifatida).
pub fn parse_filter(v: &str, fs: f32) -> (Option<Filt>, Option<Shadow>) {
    let low = v.trim().to_ascii_lowercase();
    if low.is_empty() || low == "none" {
        return (None, None);
    }
    let mut f = Filt::ID;
    let mut sh = None;
    let mut rest = low.as_str();
    let num = |a: &str, def: f32| -> f32 {
        let a = a.trim();
        if a.is_empty() {
            return def;
        }
        match a.strip_suffix('%') {
            Some(p) => parse_f(p).map(|x| x / 100.0).unwrap_or(def),
            None => parse_f(a).unwrap_or(def),
        }
    };
    while let Some(o) = rest.find('(') {
        let name = rest[..o].trim();
        // drop-shadow içida rgba(...) bölişi mumkin — qavslar muvozanati
        let mut depth = 0;
        let mut c = rest.len();
        for (k, ch) in rest[o..].char_indices() {
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
                if depth == 0 {
                    c = o + k;
                    break;
                }
            }
        }
        let a = &rest[o + 1..c.min(rest.len())];
        match name {
            "grayscale" => f.gray = num(a, 1.0),
            "sepia" => f.sepia = num(a, 1.0),
            "invert" => f.invert = num(a, 1.0),
            "brightness" => f.bright *= num(a, 1.0),
            "contrast" => f.contrast *= num(a, 1.0),
            "saturate" => f.sat *= num(a, 1.0),
            "opacity" => f.op *= num(a, 1.0),
            "hue-rotate" => f.hue += parse_transform(&alloc::format!("rotate({})", a.trim()), fs).map(|t| t.rot).unwrap_or(0.0),
            "drop-shadow" => sh = parse_shadow(a),
            "blur" => f.blur = length(a.trim(), fs).unwrap_or(0.0).clamp(0.0, 40.0),
            _ => {}
        }
        rest = if c < rest.len() { &rest[c + 1..] } else { "" };
    }
    (if f == Filt::ID { None } else { Some(f) }, sh)
}

/// transform: siljiş (px yoki elementning öz ölçamidan foiz), masştab va burilş (gradus).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tf {
    pub tx: f32,
    pub ty: f32,
    pub txp: bool, // tx — foiz
    pub typ: bool, // ty — foiz
    pub sx: f32,
    pub sy: f32,
    pub rot: f32,
    pub kx: f32, // skewX (gradus)
    pub ky: f32, // skewY (gradus)
    pub pd: f32, // perspective masofasi (px; 0 — yöq): rotateX/Y trapetsiya bölib çiziladi
    pub rx: f32, // rotateX (gradus) — perspektiva uçun
    pub ry: f32, // rotateY (gradus)
}

impl Tf {
    pub const ID: Tf = Tf { tx: 0.0, ty: 0.0, txp: false, typ: false, sx: 1.0, sy: 1.0, rot: 0.0, kx: 0.0, ky: 0.0, pd: 0.0, rx: 0.0, ry: 0.0 };
    /// Ikki transform orasidagi qiymat (t = 0..1).
    pub fn lerp(a: &Tf, b: &Tf, t: f32) -> Tf {
        let l = |x: f32, y: f32| x + (y - x) * t;
        Tf { tx: l(a.tx, b.tx), ty: l(a.ty, b.ty), txp: if t < 0.5 { a.txp } else { b.txp }, typ: if t < 0.5 { a.typ } else { b.typ }, sx: l(a.sx, b.sx), sy: l(a.sy, b.sy), rot: l(a.rot, b.rot), kx: l(a.kx, b.kx), ky: l(a.ky, b.ky), pd: if a.pd > 0.0 { a.pd } else { b.pd }, rx: l(a.rx, b.rx), ry: l(a.ry, b.ry) }
    }
    pub fn is_id(&self) -> bool {
        self.tx == 0.0 && self.ty == 0.0 && self.sx == 1.0 && self.sy == 1.0 && self.rot == 0.0 && self.kx == 0.0 && self.ky == 0.0
    }
}

/// Vaqt funksiyasi: cubic-bezier(x1, y1, x2, y2); steps(n) — `x1 < 0` (x1 = -n).
pub type Ease = [f32; 4];
pub const EASE: Ease = [0.25, 0.1, 0.25, 1.0];
pub const LINEAR: Ease = [0.0, 0.0, 1.0, 1.0];

/// transition: davomiylik va kutiş (ms), vaqt funksiyasi, xossalar (TP_* bitlari).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trans {
    pub dur: u32,
    pub delay: u32,
    pub ease: Ease,
    pub props: u8,
}

pub const TP_TF: u8 = 1;
pub const TP_OP: u8 = 2;
pub const TP_COLOR: u8 = 4;
pub const TP_BG: u8 = 8;
pub const TP_ALL: u8 = 15;

/// animation: @keyframes nomi (xeş), davomiylik, kutiş (ms), takrorlar (cheksiz — f32::INFINITY),
/// yönaliş (0 — normal, 1 — reverse, 2 — alternate, 3 — alternate-reverse),
/// fill-mode (bit0 — backwards, bit1 — forwards), vaqt funksiyasi, pauza.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Anim {
    pub name: u64,
    pub dur: u32,
    pub delay: i32,
    pub iter: f32,
    pub dir: u8,
    pub fill: u8,
    pub ease: Ease,
    pub paused: bool,
}

/// Nom xeşi (FNV-1a) — @keyframes nomini animation bilan solişţiriş uçun.
pub fn name_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.trim().trim_matches(|c| c == '"' || c == '\'').bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// CSS vaqt: "0.3s", "200ms" → millisekund.
pub fn parse_time(v: &str) -> Option<f32> {
    let v = v.trim();
    if let Some(n) = v.strip_suffix("ms") {
        return parse_f(n);
    }
    if let Some(n) = v.strip_suffix('s') {
        return parse_f(n).map(|f| f * 1000.0);
    }
    None
}

/// Vaqt funksiyasi nomi yoki cubic-bezier(...) / steps(...).
pub fn parse_ease(v: &str) -> Option<Ease> {
    let v = v.trim();
    Some(match v {
        "ease" => EASE,
        "linear" => LINEAR,
        "ease-in" => [0.42, 0.0, 1.0, 1.0],
        "ease-out" => [0.0, 0.0, 0.58, 1.0],
        "ease-in-out" => [0.42, 0.0, 0.58, 1.0],
        "step-start" => [-1.0, 1.0, 0.0, 0.0],
        "step-end" => [-1.0, 0.0, 0.0, 0.0],
        _ => {
            let (name, args) = v.strip_suffix(')')?.split_once('(')?;
            let a: Vec<f32> = args.split(',').filter_map(|x| parse_f(x.trim().split_whitespace().next().unwrap_or(""))).collect();
            match name.trim() {
                "cubic-bezier" if a.len() == 4 => [a[0].clamp(0.0, 1.0), a[1], a[2].clamp(0.0, 1.0), a[3]],
                "steps" if !a.is_empty() => {
                    let start = args.contains("start");
                    [-(a[0].max(1.0)), if start { 1.0 } else { 0.0 }, 0.0, 0.0]
                }
                _ => return None,
            }
        }
    })
}

/// Vaqt funksiyasini qöllaş: t (0..1) → progress.
pub fn ease_at(e: &Ease, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if e[0] < 0.0 {
        let n = -e[0];
        let k = if e[1] > 0.0 { libm_ceil(t * n) } else { libm_floor(t * n) };
        return (k / n).clamp(0.0, 1.0);
    }
    if *e == LINEAR {
        return t;
    }
    // x(u) = t ni ikkiga böliş usuli bilan yeçamiz, keyin y(u)
    let bz = |p1: f32, p2: f32, u: f32| 3.0 * (1.0 - u) * (1.0 - u) * u * p1 + 3.0 * (1.0 - u) * u * u * p2 + u * u * u;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..18 {
        let m = (lo + hi) * 0.5;
        if bz(e[0], e[2], m) < t {
            lo = m;
        } else {
            hi = m;
        }
    }
    bz(e[1], e[3], (lo + hi) * 0.5)
}

fn libm_floor(x: f32) -> f32 {
    let i = x as i64 as f32;
    if i > x { i - 1.0 } else { i }
}

fn libm_ceil(x: f32) -> f32 {
    let f = libm_floor(x);
    if f < x { f + 1.0 } else { f }
}

/// transform: "translate(10px, -50%) scale(1.2) rotate(45deg)" (none — None).
pub fn parse_transform(v: &str, fs: f32) -> Option<Tf> {
    let low = v.trim().to_ascii_lowercase();
    if low.is_empty() || low == "none" {
        return None;
    }
    let mut t = Tf::ID;
    let len = |x: &str| -> Option<(f32, bool)> {
        let x = x.trim();
        match x.strip_suffix('%') {
            Some(p) => parse_f(p).map(|f| (f, true)),
            None => length(x, fs).map(|f| (f, false)),
        }
    };
    let ang = |x: &str| -> Option<f32> {
        let x = x.trim();
        if let Some(n) = x.strip_suffix("deg") {
            parse_f(n)
        } else if let Some(n) = x.strip_suffix("grad") {
            parse_f(n).map(|f| f * 0.9)
        } else if let Some(n) = x.strip_suffix("rad") {
            parse_f(n).map(|f| f * 57.29578)
        } else if let Some(n) = x.strip_suffix("turn") {
            parse_f(n).map(|f| f * 360.0)
        } else if x == "0" {
            Some(0.0)
        } else {
            None
        }
    };
    let mut rest = low.as_str();
    let mut any = false;
    while let Some(o) = rest.find('(') {
        let name = rest[..o].trim();
        let Some(c) = rest[o..].find(')').map(|c| o + c) else { break };
        let args: Vec<&str> = rest[o + 1..c].split(|ch| ch == ',' || ch == ' ').filter(|x| !x.trim().is_empty()).collect();
        let a0 = args.first().copied().unwrap_or("0");
        let a1 = args.get(1).copied();
        match name {
            "translate" | "translate3d" => {
                let (x, xp) = len(a0)?;
                let (y, yp) = a1.and_then(len).unwrap_or((0.0, false));
                (t.tx, t.txp, t.ty, t.typ) = (t.tx + x, xp, t.ty + y, yp);
            }
            "translatex" => {
                let (x, xp) = len(a0)?;
                (t.tx, t.txp) = (t.tx + x, xp);
            }
            "translatey" => {
                let (y, yp) = len(a0)?;
                (t.ty, t.typ) = (t.ty + y, yp);
            }
            "translatez" | "matrix3d" => {}
            "perspective" => t.pd = len(a0).map(|l| l.0).unwrap_or(0.0).max(0.0),
            // 3D burilişlar — ekranga proyeksiya: körinadigan eni / böyi cos(burçak) ga kiçrayadi;
            // perspective bölsa — çizişda trapetsiya
            "rotatex" => {
                let a = ang(a0)?;
                t.rx += a;
                t.sy *= abs_f(deg_sin_cos(a).1).max(0.02);
            }
            "rotatey" => {
                let a = ang(a0)?;
                t.ry += a;
                t.sx *= abs_f(deg_sin_cos(a).1).max(0.02);
            }
            "rotate3d" => {
                let v: Vec<f32> = args.iter().take(3).filter_map(|x| parse_f(x)).collect();
                let a = ang(args.get(3).copied().unwrap_or("0"))?;
                if v.len() == 3 {
                    let c = abs_f(deg_sin_cos(a).1).max(0.02);
                    if abs_f(v[2]) >= abs_f(v[0]).max(abs_f(v[1])) {
                        t.rot += a;
                    } else if abs_f(v[0]) >= abs_f(v[1]) {
                        t.sy *= c;
                    } else {
                        t.sx *= c;
                    }
                }
            }
            "skew" => {
                t.kx += ang(a0)?;
                t.ky += a1.and_then(ang).unwrap_or(0.0);
            }
            "skewx" => t.kx += ang(a0)?,
            "skewy" => t.ky += ang(a0)?,
            "scale" | "scale3d" => {
                let x = parse_f(a0)?;
                let y = a1.and_then(parse_f).unwrap_or(x);
                (t.sx, t.sy) = (t.sx * x, t.sy * y);
            }
            "scalex" => t.sx *= parse_f(a0)?,
            "scaley" => t.sy *= parse_f(a0)?,
            "rotate" | "rotatez" => t.rot += ang(a0)?,
            "matrix" => {
                let m: Vec<f32> = args.iter().filter_map(|x| parse_f(x)).collect();
                if m.len() == 6 {
                    t.sx *= sqrt_f(m[0] * m[0] + m[1] * m[1]);
                    t.sy *= sqrt_f(m[2] * m[2] + m[3] * m[3]);
                    t.tx += m[4];
                    t.ty += m[5];
                }
            }
            _ => return None,
        }
        any = true;
        rest = &rest[c + 1..];
    }
    if any { Some(t) } else { None }
}

fn abs_f(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

/// skew burçagi tangensi (±80° bilan çeklangan).
pub fn tan_deg(a: f32) -> f32 {
    let (s, c) = deg_sin_cos(a.clamp(-80.0, 80.0));
    if abs_f(c) < 1e-4 { 0.0 } else { s / c }
}

fn sqrt_f(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x / 2.0 } else { 1.0 };
    for _ in 0..12 {
        g = 0.5 * (g + x / g);
    }
    g
}

/// transition xossasi nomi → TP_* bitlari.
fn trans_prop(p: &str) -> u8 {
    match p.trim() {
        "all" => TP_ALL,
        "transform" | "translate" | "scale" | "rotate" => TP_TF,
        "opacity" => TP_OP,
        "color" => TP_COLOR,
        "background" | "background-color" => TP_BG,
        _ => 0,
    }
}

/// transition: "transform .3s ease, opacity 200ms" — eng uzun davomiylik umumiy olinadi.
pub fn parse_transition(v: &str) -> Option<Trans> {
    let low = v.trim().to_ascii_lowercase();
    if low.is_empty() || low == "none" {
        return None;
    }
    let mut tr = Trans { dur: 0, delay: 0, ease: EASE, props: 0 };
    for part in split_top(&low, ',') {
        let (mut times, mut prop) = (0, TP_ALL);
        for tok in split_top(part, ' ') {
            if let Some(ms) = parse_time(tok) {
                if times == 0 {
                    tr.dur = tr.dur.max(ms.max(0.0) as u32);
                } else {
                    tr.delay = tr.delay.max(ms.max(0.0) as u32);
                }
                times += 1;
            } else if let Some(e) = parse_ease(tok) {
                tr.ease = e;
            } else {
                prop = trans_prop(tok);
            }
        }
        if times > 0 {
            tr.props |= prop;
        }
    }
    if tr.dur == 0 || tr.props == 0 { None } else { Some(tr) }
}

/// animation: "spin 2s linear infinite", "fade 1s ease-in 0.5s 2 alternate both".
pub fn parse_animation(v: &str) -> Option<Anim> {
    let low = v.trim();
    let lowl = low.to_ascii_lowercase();
    if lowl.is_empty() || lowl == "none" {
        return None;
    }
    let first = *split_top(low, ',').first()?;
    let mut a = Anim { name: 0, dur: 0, delay: 0, iter: 1.0, dir: 0, fill: 0, ease: EASE, paused: false };
    let mut times = 0;
    let mut named = false;
    for tok in split_top(first, ' ') {
        let t = tok.to_ascii_lowercase();
        if let Some(ms) = parse_time(&t) {
            if times == 0 {
                a.dur = ms.max(0.0) as u32;
            } else {
                a.delay = ms as i32;
            }
            times += 1;
        } else if let Some(e) = parse_ease(&t) {
            a.ease = e;
        } else if t == "infinite" {
            a.iter = f32::INFINITY;
        } else if let Some(n) = parse_f(&t) {
            a.iter = n.max(0.0);
        } else {
            match t.as_str() {
                "normal" => a.dir = 0,
                "reverse" => a.dir = 1,
                "alternate" => a.dir = 2,
                "alternate-reverse" => a.dir = 3,
                "forwards" => a.fill = 2,
                "backwards" => a.fill = 1,
                "both" => a.fill = 3,
                "running" => a.paused = false,
                "paused" => a.paused = true,
                "none" | "initial" => {}
                _ if !named => {
                    a.name = name_hash(tok);
                    named = true;
                }
                _ => {}
            }
        }
    }
    if named { Some(a) } else { None }
}

/// @keyframes kadri seçiş qiymatlari: "from", "to", "50%", "0%, 100%".
pub fn keyframe_stops(sel: &str) -> Vec<f32> {
    sel.split(',')
        .filter_map(|x| match x.trim().to_ascii_lowercase().as_str() {
            "from" => Some(0.0),
            "to" => Some(1.0),
            p => p.strip_suffix('%').and_then(parse_f).map(|f| (f / 100.0).clamp(0.0, 1.0)),
        })
        .collect()
}

/// list-style-type qiymatlari (`Sty::lst`).
pub const LS_DEFAULT: u8 = 0;
pub const LS_DISC: u8 = 1;
pub const LS_CIRCLE: u8 = 2;
pub const LS_SQUARE: u8 = 3;
pub const LS_DECIMAL: u8 = 4;
pub const LS_LOWER_ALPHA: u8 = 5;
pub const LS_UPPER_ALPHA: u8 = 6;
pub const LS_LOWER_ROMAN: u8 = 7;
pub const LS_UPPER_ROMAN: u8 = 8;
pub const LS_NONE: u8 = 9;

/// list-style-type / list-style kalit sözi → LS_* (nomaʼlum — None).
pub fn list_style(v: &str) -> Option<u8> {
    Some(match v {
        "disc" => LS_DISC,
        "circle" => LS_CIRCLE,
        "square" => LS_SQUARE,
        "decimal" | "decimal-leading-zero" => LS_DECIMAL,
        "lower-alpha" | "lower-latin" => LS_LOWER_ALPHA,
        "upper-alpha" | "upper-latin" => LS_UPPER_ALPHA,
        "lower-roman" => LS_LOWER_ROMAN,
        "upper-roman" => LS_UPPER_ROMAN,
        "none" => LS_NONE,
        _ => return counter_style_id(v),
    })
}

/// @counter-style: tizim (0 — cyclic, 1 — numeric, 2 — alphabetic, 3 — symbolic, 4 — fixed),
/// belgilar, prefiks va suffiks.
#[derive(Clone)]
pub struct CounterStyle {
    pub name: u64,
    pub system: u8,
    pub symbols: Vec<String>,
    pub prefix: String,
    pub suffix: String,
}

/// Maxsus ro'yxat uslublari: list-style-type qiymati LS_CUSTOM + indeks.
pub const LS_CUSTOM: u8 = 32;
static COUNTER_STYLES: crate::sync::SpinLock<Vec<CounterStyle>> = crate::sync::SpinLock::new(Vec::new());

fn counter_style_id(name: &str) -> Option<u8> {
    let h = name_hash(name.trim());
    COUNTER_STYLES.lock().iter().position(|c| c.name == h).map(|i| LS_CUSTOM + i as u8)
}

/// @counter-style nom { system; symbols; prefix; suffix } ni röyxatga oliş.
fn register_counter_style(name: &str, decls: &[(String, String)]) {
    let get = |k: &str| decls.iter().rev().find(|d| d.0 == k).map(|d| d.1.trim()).unwrap_or("");
    let unq = |t: &str| String::from(t.trim().trim_matches(|c| c == '"' || c == '\''));
    // belgilar: "a" "b" yoki a b (qöştirnoqli qismlar bo'şliq bilan ham bölinmaydi)
    let mut symbols = Vec::new();
    let sy = get("symbols");
    let mut cur = String::new();
    let mut q: Option<char> = None;
    for ch in sy.chars() {
        match q {
            Some(c) if ch == c => {
                symbols.push(core::mem::take(&mut cur));
                q = None;
            }
            Some(_) => cur.push(ch),
            None if ch == '"' || ch == '\'' => q = Some(ch),
            None if ch.is_whitespace() => {
                if !cur.is_empty() {
                    symbols.push(core::mem::take(&mut cur));
                }
            }
            None => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        symbols.push(cur);
    }
    let system = match get("system").split_whitespace().next().unwrap_or("symbolic") {
        "cyclic" => 0,
        "numeric" => 1,
        "alphabetic" => 2,
        "fixed" => 4,
        _ => 3,
    };
    if symbols.is_empty() || symbols.len() > 64 {
        return;
    }
    let st = CounterStyle { name: name_hash(name.trim()), system, symbols, prefix: unq(get("prefix")), suffix: if decls.iter().any(|d| d.0 == "suffix") { unq(get("suffix")) } else { String::from(". ") } };
    let mut v = COUNTER_STYLES.lock();
    if let Some(e) = v.iter_mut().find(|c| c.name == st.name) {
        *e = st;
    } else if v.len() < 200 {
        v.push(st);
    }
}

/// Maxsus uslub böyiça n-raqam belgisi (prefiks + belgi + suffiks).
pub fn counter_style_text(lst: u8, n: i32) -> Option<String> {
    let v = COUNTER_STYLES.lock();
    let c = v.get(lst.checked_sub(LS_CUSTOM)? as usize)?;
    let k = c.symbols.len() as i32;
    let body = match c.system {
        0 => c.symbols[((n - 1).rem_euclid(k)) as usize].clone(),
        4 => c.symbols.get((n - 1).max(0) as usize).cloned().unwrap_or_else(|| alloc::format!("{}", n)),
        1 if k >= 2 => {
            let (mut m, mut out) = (n.max(0), Vec::new());
            loop {
                out.push(c.symbols[(m % k) as usize].clone());
                m /= k;
                if m == 0 {
                    break;
                }
            }
            out.reverse();
            out.concat()
        }
        2 if k >= 2 => {
            let (mut m, mut out) = (n.max(1), Vec::new());
            while m > 0 {
                m -= 1;
                out.push(c.symbols[(m % k) as usize].clone());
                m /= k;
            }
            out.reverse();
            out.concat()
        }
        _ => {
            // symbolic: belgi har aylanişda takrorlanadi (*, **, ***)
            let s = &c.symbols[((n - 1).rem_euclid(k)) as usize];
            s.repeat(((n - 1).max(0) / k + 1) as usize)
        }
    };
    Some(alloc::format!("{}{}{}", c.prefix, body, c.suffix))
}

/// @scope içidagi qoidalar: har tanlagiç ildiz ostiga ("img" → "(.karta) img", ":scope" → ildizning özi).
fn scope_rewrite(inner: &str, root: &str) -> String {
    let mut out = String::new();
    let mut rest = inner;
    while let Some(ob) = rest.find('{') {
        let pre = &rest[..ob];
        let mut depth = 0;
        let mut end = rest.len();
        for (k, ch) in rest[ob..].char_indices() {
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    end = ob + k + 1;
                    break;
                }
            }
        }
        let sels: Vec<String> = pre
            .split(',')
            .map(|p| {
                let p = p.trim();
                if p.contains(":scope") { p.replace(":scope", root) } else { alloc::format!("{} {}", root, p) }
            })
            .collect();
        out.push_str(&sels.join(", "));
        out.push_str(&rest[ob..end]);
        rest = &rest[end..];
    }
    out
}

/// @import manzillari (uslublar jadvali boşidagi): "@import url(a.css);", "@import 'b.css' screen;".
pub fn imports(css: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut rest = css;
    while let Some(i) = rest.find("@import") {
        let tail = &rest[i + 7..];
        let end = tail.find(';').unwrap_or(tail.len());
        let t = tail[..end].trim();
        let url = if t.to_ascii_lowercase().starts_with("url(") {
            extract_url(t)
        } else {
            let q = t.chars().next().filter(|c| *c == '"' || *c == '\'');
            q.and_then(|q| t[1..].find(q).map(|j| String::from(&t[1..1 + j])))
        };
        if let Some(u) = url.filter(|u| !u.is_empty()) {
            if v.len() < 8 {
                v.push(u);
            }
        }
        rest = &tail[end.min(tail.len())..];
    }
    v
}

/// Gradient rang töxtaşlari soni çegarasi.
pub const GRAD_MAX: usize = 12;

/// linear-gradient: burçak (CSS gradus: 0 — yuqoriga, 90 — öngga, 180 — pastga) va
/// rang töxtaşlari (rang, joy 0..=1000 — promille). `n` — haqiqiy töxtaşlar soni (2..=GRAD_MAX).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grad {
    pub angle: u16,
    pub n: u8,
    pub stops: [(u32, u16); GRAD_MAX],
}

/// box-shadow: siljiş, xiralik, kengayiş (CSS px), rang va uning shaffofligi (0..255).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: u32,
    pub alpha: u8,
}

impl Sty {
    pub const fn root() -> Sty {
        Sty {
            color: None, bg: None, size: 16.0, bold: false, italic: false, align: 0, rtl: false, hidden: false, underline: None, strike: false, block: None,
            mt: 0.0, mb: 0.0, pad: 0.0, bw: 0.0, bc: None, radius: [0.0; 4], maxw: None, center: false,
            flex: 0, gap: 0.0, gcols: 0, justify: 0, grow: 0.0,
            pos: 0, ins: [None; 4], float: 0, clear: 0, grad: None, shadow: None,
            h: None, minh: None, lh: 0.0, tt: 0, ws: 0, ovf: 0, ellip: false, opacity: 1.0, wpx: 0.0, cw: 0.0, ib: false, valign: 0, invis: false,
            z: None, bbox: false, lst: LS_DEFAULT, ls: 0.0, tsp: -1.0,
            tsh: None, tf: None, tr: None, an: None, sticky: false, fwrap: false, aitems: 0, ar: 0.0, ofit: 0,
            bside: 15, mono: false, tind: 0.0, filt: None, ord: 0, aself: 0, gmin: 0.0,
            bx: BoxX::NONE, creset: None, cinc: None, gspan: 0, wb: false, lsin: false, tdeco: 0, tgrad: None, nptr: false, fams: [0; 3],
        }
    }
    /// Meros: rang, ölçam, qalinlik, tekislaş, yaşiriş — bolaga ötadi; fon — ötmaydi.
    pub fn inherit(&self) -> Sty {
        Sty {
            bg: None, block: None, mt: 0.0, mb: 0.0, pad: 0.0, bw: 0.0, bc: None, radius: [0.0; 4], maxw: None, center: false,
            flex: 0, gap: 0.0, gcols: 0, justify: 0, grow: 0.0,
            pos: 0, ins: [None; 4], float: 0, clear: 0, grad: None, shadow: None, h: None, minh: None,
            ovf: 0, ellip: false, opacity: 1.0, wpx: 0.0, ib: false, valign: 0, z: None, bbox: false,
            tf: None, tr: None, an: None, sticky: false, fwrap: false, aitems: 0, ar: 0.0, ofit: 0,
            bside: 15, filt: None, ord: 0, aself: 0, gmin: 0.0,
            bx: BoxX::NONE, creset: None, cinc: None, gspan: 0,
            ..*self
        }
    }
    /// Konteynermi (fon, çegara yoki kenglik çeklovi bor)?
    pub fn is_box(&self) -> bool {
        self.bg.is_some() || self.bw > 0.0 || self.maxw.is_some() || self.pad > 0.0 || self.grad.is_some() || self.shadow.is_some() || self.bx.bgimg.is_some() || self.bx.padv.is_some_and(|v| v > 0.0) || self.bx.ml > 0.0 || self.bx.mr > 0.0 || self.bx.hot || self.bx.ol.is_some_and(|o| o.0 > 0.0) || self.bx.bdf > 0.0 || self.bx.blend != 0 || self.bx.lclamp > 0
    }
}

#[derive(Clone, Default)]
pub struct Compound {
    pub tag: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub comb: u8,     // keyingi (öngdagi) bilan birikma: 0 — avlod (bo'şliq), 1 — ">" ota, 2 — "+" darhol oldingi qöşni, 3 — "~" oldingi qöşnilardan biri
    pub hover: bool,  // :hover — siçqonça ostidagi element (yoki uning ajdodi)
    pub root: bool,   // :root — hujjat ildizi (html yoki eng yuqori element)
    pub attrs: Vec<AttrSel>,
    pub pseudo: Vec<Pseudo>,
    pub pe: u8,       // psevdo-element: 0 — yöq, PE_BEFORE, PE_AFTER (faqat zanjirning oxirgi bölagida)
    pub focus: u8,    // 1 — :focus / :focus-visible, 2 — :focus-within
}

/// `::before` / `::after` psevdo-elementlari (`Compound::pe`).
pub const PE_BEFORE: u8 = 1;
pub const PE_AFTER: u8 = 2;
pub const PE_FIRST_LETTER: u8 = 3;
pub const PE_FIRST_LINE: u8 = 4;
pub const PE_MARKER: u8 = 5;
pub const PE_PLACEHOLDER: u8 = 6;
pub const PE_OTHER: u8 = 7; // ::selection, ::backdrop … — qabul qilinadi, maketga ta'sirsiz

/// :target — URL dagi #fragment ga mos element id si (xeş; 0 — yöq).
static TARGET: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
/// :active — siçqonça tugmasi bosilgan (hover ostidagi element faol).
static ACTIVE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
pub fn set_target(id: &str) {
    TARGET.store(if id.is_empty() { 0 } else { name_hash(id) }, Ordering::Relaxed);
}
pub fn set_active(on: bool) {
    ACTIVE.store(on, Ordering::Relaxed);
}
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// [nom], [nom=q], [nom~=q], [nom^=q], [nom$=q], [nom*=q], [nom|=q] (i — registrsiz).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct AttrSel {
    pub name: String,
    pub op: u8, // 0 — bor, b'=', b'~', b'^', b'$', b'*', b'|'
    pub val: String,
    pub ci: bool,
}

/// Tuzilma psevdo-klasslari.
#[derive(Clone)]
pub enum Pseudo {
    FirstChild,
    LastChild,
    OnlyChild,
    NthChild(i32, i32),     // an+b
    NthLastChild(i32, i32),
    NthOfType(i32, i32),    // :first-of-type = (0,1)
    Not(Vec<Compound>),
    Is(Vec<Compound>, bool), // :is() / :where() (true — specificity 0)
    Has(Vec<(Compound, bool)>), // :has(x) / :has(> x) — avlod (true — faqat bevosita bola)
    NthLastOfType(i32, i32), // :last-of-type = (0,1)
    Empty,
    Target,
    Active,
}

#[derive(Clone)]
pub struct Rule {
    pub sel: Vec<Vec<Compound>>, // vergul bilan ajratilgan tanlagiçlar; har biri — avlod zanjiri
    pub decls: Vec<(String, String)>,
    pub media: Vec<Vec<Mq>>,     // @media şartlari: tașqi Vec — VA (ichma-ich), içki — YOKI (vergul)
    pub ua: bool,                // brauzerning öz uslubi (muallif qoidalaridan oldin, specificity'dan qatʼi nazar)
    pub layer: u16,              // @layer tartib raqami (birinçi e'lon qilingan — eng kuçsiz); qatlamsiz — LAYER_NONE
}

/// Qatlamsiz qoidalar har qanday @layer qoidasidan kuçli.
pub const LAYER_NONE: u16 = u16::MAX;

/// @layer nomlari e'lon qilingan tartibda (kaskadda qatlam kuçi).
static LAYERS: crate::sync::SpinLock<Vec<String>> = crate::sync::SpinLock::new(Vec::new());

/// Qatlam nomining tartib raqami (yangi nom oxiriga qöşiladi).
fn layer_id(name: &str) -> u16 {
    let mut l = LAYERS.lock();
    if let Some(i) = l.iter().position(|n| n == name) {
        return i as u16;
    }
    if l.len() > 4000 {
        l.clear();
    }
    l.push(String::from(name));
    (l.len() - 1) as u16
}

/// Bitta media so'rovi: "screen and (max-width: 600px)".
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mq {
    pub never: bool, // print, nomaʼlum xususiyat va h.k.
    pub neg: bool,   // not …
    pub min_w: f32,
    pub max_w: f32,
    pub min_h: f32,
    pub max_h: f32,
    pub min_ar: f32, // aspect-ratio (en / böy) çegaralari
    pub max_ar: f32,
    pub cq: bool,    // @container şarti: kenglik — konteyner (ota element) eni böyiça
}

// Kö'riş maydoni (viewport) ölçami, CSS pikselda (f32 bitlari) — GUI oyna eniga qarab yangilaydi.
static VIEW_W: AtomicU32 = AtomicU32::new(0x4480_0000); // 1024.0
static VIEW_H: AtomicU32 = AtomicU32::new(0x4440_0000); // 768.0

/// Media so'rovlari baholanadigan kö'riş maydoni (CSS px).
pub fn set_viewport(w: f32, h: f32) {
    VIEW_W.store(w.max(1.0).to_bits(), Ordering::Relaxed);
    VIEW_H.store(h.max(1.0).to_bits(), Ordering::Relaxed);
}

pub fn viewport() -> (f32, f32) {
    (f32::from_bits(VIEW_W.load(Ordering::Relaxed)), f32::from_bits(VIEW_H.load(Ordering::Relaxed)))
}

/// Media uzunligi: px, em/rem (16 px).
fn mq_len(v: &str) -> Option<f32> {
    let v = v.trim();
    if let Some(n) = v.strip_suffix("rem").or_else(|| v.strip_suffix("em")) {
        return parse_f(n.trim()).map(|x| x * 16.0);
    }
    parse_f(v.trim_end_matches("px").trim())
}

/// "(max-width: 600px)", "(width >= 40em)", "(600px < width)" — bitta xususiyat.
fn mq_feature(q: &mut Mq, f: &str) {
    let f = f.trim();
    if let Some((k, v)) = f.split_once(':') {
        let k = k.trim();
        let v = v.trim();
        match k {
            "min-width" | "max-width" | "min-height" | "max-height" | "width" | "height" => {
                let Some(x) = mq_len(v) else {
                    q.never = true;
                    return;
                };
                match k {
                    "min-width" => q.min_w = q.min_w.max(x),
                    "max-width" => q.max_w = q.max_w.min(x),
                    "min-height" => q.min_h = q.min_h.max(x),
                    "max-height" => q.max_h = q.max_h.min(x),
                    "width" => {
                        q.min_w = q.min_w.max(x);
                        q.max_w = q.max_w.min(x);
                    }
                    _ => {
                        q.min_h = q.min_h.max(x);
                        q.max_h = q.max_h.min(x);
                    }
                }
            }
            "orientation" => {
                let (w, h) = viewport();
                if (v == "portrait") != (h >= w) {
                    q.never = true;
                }
            }
            "prefers-color-scheme" => q.never |= v != "light",
            "prefers-reduced-motion" => q.never |= v != "no-preference",
            "hover" | "any-hover" => q.never |= v != "hover",
            "pointer" | "any-pointer" => q.never |= v != "fine",
            "color" | "min-color" | "color-index" | "min-color-index" => {}
            "max-color" | "monochrome" | "min-monochrome" => q.never |= parse_f(v).is_some_and(|n| n > 0.0) == (k == "max-color"),
            "aspect-ratio" | "min-aspect-ratio" | "max-aspect-ratio" | "device-aspect-ratio" | "min-device-aspect-ratio" | "max-device-aspect-ratio" => {
                let r = match v.split_once('/') {
                    Some((a, b)) => parse_f(a.trim()).zip(parse_f(b.trim())).map(|(a, b)| a / b.max(0.0001)),
                    None => parse_f(v),
                };
                let Some(r) = r else {
                    q.never = true;
                    return;
                };
                if k.contains("min-") {
                    q.min_ar = q.min_ar.max(r);
                } else if k.contains("max-") {
                    q.max_ar = q.max_ar.min(r);
                } else {
                    (q.min_ar, q.max_ar) = (r - 0.01, r + 0.01);
                }
            }
            "min-device-width" | "max-device-width" | "device-width" | "min-device-height" | "max-device-height" | "device-height" | "min-inline-size" | "max-inline-size" | "inline-size" | "min-block-size" | "max-block-size" | "block-size" => {
                let k2 = k.replace("device-", "").replace("inline-size", "width").replace("block-size", "height");
                mq_feature(q, &alloc::format!("{}: {}", k2, v));
            }
            "display-mode" => q.never |= v != "browser",
            "scripting" => q.never |= v != "enabled",
            "update" => q.never |= v != "fast",
            "forced-colors" | "inverted-colors" => q.never |= v != "none",
            "prefers-contrast" | "prefers-reduced-transparency" | "prefers-reduced-data" => q.never |= v != "no-preference",
            "color-gamut" => q.never |= v != "srgb",
            "dynamic-range" | "video-dynamic-range" => q.never |= v != "standard",
            "overflow-block" | "overflow-inline" => q.never |= v != "scroll",
            "grid" => q.never |= v != "0",
            "min-resolution" | "max-resolution" | "-webkit-min-device-pixel-ratio" | "min-device-pixel-ratio" => {
                let r = v.trim_end_matches("dppx").trim_end_matches('x');
                let lim = if v.ends_with("dpi") { parse_f(v.trim_end_matches("dpi")).map(|d| d / 96.0) } else { parse_f(r) };
                match lim {
                    Some(l) if k.starts_with("max") => q.never |= l < 1.0,
                    Some(l) => q.never |= l > 1.0,
                    None => q.never = true,
                }
            }
            _ => q.never = true,
        }
        return;
    }
    // Diapazon sintaksisi: "width <= 600px", "400px < width < 800px"
    let mut toks: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in f.chars() {
        if c == '<' || c == '>' || c == '=' {
            if !cur.trim().is_empty() {
                toks.push(String::from(cur.trim()));
            }
            cur.clear();
            if let Some(l) = toks.last_mut().filter(|t| t.chars().all(|x| x == '<' || x == '>' || x == '=')) {
                l.push(c);
            } else {
                toks.push(String::from(c));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.trim().is_empty() {
        toks.push(String::from(cur.trim()));
    }
    if toks.len() < 3 || toks.len() % 2 == 0 {
        // Yalang'oç xususiyat: "(color)", "(hover)" — bor; boşqasi nomaʼlum
        q.never |= !matches!(f, "color" | "hover" | "pointer" | "any-hover" | "any-pointer" | "orientation" | "aspect-ratio" | "width" | "height" | "scripting" | "update" | "display-mode" | "prefers-color-scheme" | "prefers-reduced-motion" | "color-gamut");
        return;
    }
    let mut i = 0;
    while i + 2 < toks.len() {
        let (a, op, b) = (toks[i].as_str(), toks[i + 1].as_str(), toks[i + 2].as_str());
        // feature op value  yoki  value op feature
        let (feat, val, op) = if a == "width" || a == "height" {
            (a, b, String::from(op))
        } else {
            let flip: String = op.chars().map(|c| if c == '<' { '>' } else if c == '>' { '<' } else { c }).collect();
            (b, a, flip)
        };
        let Some(x) = mq_len(val) else {
            q.never = true;
            return;
        };
        let eps = if op.contains('=') { 0.0 } else { 0.01 };
        let (mn, mx) = if feat == "width" { (&mut q.min_w, &mut q.max_w) } else if feat == "height" { (&mut q.min_h, &mut q.max_h) } else {
            q.never = true;
            return;
        };
        match op.as_str() {
            "<" | "<=" => *mx = mx.min(x - eps),
            ">" | ">=" => *mn = mn.max(x + eps),
            "=" => {
                *mn = mn.max(x);
                *mx = mx.min(x);
            }
            _ => q.never = true,
        }
        i += 2;
    }
}

/// "screen and (max-width: 600px), print" — media so'rovlari ro'yxati (YOKI).
pub fn parse_media(s: &str) -> Vec<Mq> {
    let low = s.to_ascii_lowercase();
    let mut out = Vec::new();
    // Media Queries 4: "(a) or (b)" — vergul bilan bir xil (alternativalar)
    let low = low.replace(") or (", "), (");
    for part in low.split(',') {
        let mut q = Mq { never: false, neg: false, min_w: 0.0, max_w: f32::INFINITY, min_h: 0.0, max_h: f32::INFINITY, min_ar: 0.0, max_ar: f32::INFINITY, cq: false };
        let mut rest = part.trim();
        if rest.is_empty() {
            continue;
        }
        if let Some(r) = rest.strip_prefix("not ") {
            q.neg = true;
            rest = r.trim_start();
        } else if let Some(r) = rest.strip_prefix("only ") {
            rest = r.trim_start();
        }
        // Media turi (qavsdan oldingi söz)
        if !rest.starts_with('(') {
            let ty: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            rest = rest[ty.len()..].trim_start();
            if !matches!(ty.as_str(), "screen" | "all") {
                q.never = true;
            }
        }
        // Xususiyatlar: (…) and (…)
        while let Some(o) = rest.find('(') {
            let Some(c) = rest[o..].find(')').map(|j| o + j) else { break };
            mq_feature(&mut q, &rest[o + 1..c]);
            rest = &rest[c + 1..];
        }
        if rest.contains(" or ") {
            q.never = true; // murakkab mantiq — qöllanmaydi
        }
        out.push(q);
    }
    out
}

fn mq_ok(q: &Mq, w: f32, h: f32) -> bool {
    let ar = w / h.max(1.0);
    let hit = !q.never && w >= q.min_w && w <= q.max_w && h >= q.min_h && h <= q.max_h && ar >= q.min_ar && ar <= q.max_ar;
    hit != q.neg
}

/// Qoidaning @media şartlari joriy kö'riş maydonida bajariladimi?
pub fn media_ok(media: &[Vec<Mq>]) -> bool {
    media_ok_in(media, 0.0)
}

/// ... @container şartlari `cw` (konteyner eni, CSS px; 0 — kö'riş maydoni) böyiça.
pub fn media_ok_in(media: &[Vec<Mq>], cw: f32) -> bool {
    if media.is_empty() {
        return true;
    }
    let (w, h) = viewport();
    media.iter().all(|alt| alt.iter().any(|q| if q.cq { mq_ok(q, if cw > 0.0 { cw } else { w }, h) } else { mq_ok(q, w, h) }))
}

/// @container [nom] (min-width: 400px) — konteyner so'rovi (nom tuşiriladi).
pub fn parse_container(head: &str) -> Vec<Mq> {
    let t = head.trim();
    let t = if !t.starts_with('(') && !t.starts_with("not ") && !t.starts_with("style(") {
        t.split_once(char::is_whitespace).map(|x| x.1).unwrap_or("")
    } else {
        t
    };
    // style(--x: y) va boşqa murakkab şartlar — rost deb olinadi
    if t.trim().is_empty() || t.contains("style(") {
        return Vec::new();
    }
    let mut v = parse_media(t);
    for q in v.iter_mut() {
        q.cq = true;
    }
    v
}

/// @supports şarti: (xossa: qiymat), not / and / or, selector(...). Xossa qöllanadimi —
/// standart uslubga qöllanib, natija özgaradimi böyiça aniqlanadi.
pub fn supports(cond: &str) -> bool {
    let c = cond.trim();
    if c.is_empty() {
        return false;
    }
    // yuqori darajadagi "or" / "and" (qavslar içida emas)
    let top_split = |c: &str, op: &str| -> Option<Vec<String>> {
        let (mut depth, mut parts, mut cur) = (0i32, Vec::new(), String::new());
        let b = c.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let ch = b[i] as char;
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
            }
            if depth == 0 && c[i..].starts_with(op) {
                parts.push(core::mem::take(&mut cur));
                i += op.len();
                continue;
            }
            cur.push(ch);
            i += 1;
        }
        parts.push(cur);
        if parts.len() > 1 { Some(parts) } else { None }
    };
    if let Some(p) = top_split(c, " or ") {
        return p.iter().any(|x| supports(x));
    }
    if let Some(p) = top_split(c, " and ") {
        return p.iter().all(|x| supports(x));
    }
    if let Some(r) = c.strip_prefix("not ") {
        return !supports(r);
    }
    if let Some(r) = c.strip_prefix("selector(") {
        let inner = r.trim_end().strip_suffix(')').unwrap_or(r);
        return !parse_selectors(inner).is_empty() && !inner.contains("::-");
    }
    if c.starts_with("font-tech(") || c.starts_with("font-format(") {
        return c.starts_with("font-format(") && ["truetype", "opentype", "woff", "woff2"].iter().any(|f| c.contains(f)) || c.contains("features-opentype");
    }
    if let Some(inner) = c.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        let inner = inner.trim();
        if inner.starts_with('(') || inner.starts_with("not ") || inner.starts_with("selector(") {
            return supports(inner);
        }
        let Some((k, v)) = inner.split_once(':') else { return false };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        if k.starts_with("--") {
            return true;
        }
        let base = Sty { cw: 600.0, ..Sty::root() };
        let mut t = base;
        apply(&mut t, &k, v, 16.0);
        // qiymat standartga teng bölsa ham (display: inline …) — boşqa standartdan farq bilan tekşiramiz
        if t != base {
            return true;
        }
        let mut alt = Sty { cw: 600.0, size: 13.0, bold: true, block: Some(true), color: Some(1), ..Sty::root() };
        alt.flex = 2;
        let a0 = alt;
        apply(&mut alt, &k, v, 16.0);
        return alt != a0;
    }
    false
}

/// Har bir şartli (@media) qoidaning joriy holati — ölçam özgarganda qayta tahlil kerakligini aniqlaş uçun.
pub fn media_state(rules: &[Rule]) -> Vec<bool> {
    rules.iter().filter(|r| !r.media.is_empty()).map(|r| media_ok(&r.media)).collect()
}

/// Elementga :hover li qoida tegişli bölişi mumkinmi (oxirgi bölagi mos keladi)?
pub fn hover_hits(rules: &[Rule], tag: &str, id: &str, classes: &[String]) -> bool {
    // tuzilma / atribut şartlari bu yerda e'tiborsiz — aniq natijani qayta uslublaş beradi
    let me = ElRef { tag, id, classes, hover: true, ..ElRef::default() };
    rules.iter().any(|r| {
        r.sel.iter().any(|ch| ch.iter().any(|c| c.hover) && ch.last().is_some_and(|l| simple_match(l, &me, false)))
    })
}

/// Qoidada :hover bormi (va u oxirgi bölakdami)?
pub fn hover_kind(r: &Rule) -> (bool, bool) {
    let mut last = false;
    let mut inner = false;
    for ch in &r.sel {
        for (k, c) in ch.iter().enumerate() {
            if c.hover {
                if k + 1 == ch.len() {
                    last = true;
                } else {
                    inner = true;
                }
            }
        }
    }
    (last, inner)
}

fn strip_comments(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = match rest[i + 2..].find("*/") {
            Some(j) => &rest[i + 2 + j + 2..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// CSS nomi (identifikator) oxiri: harf, raqam, '-', '_' va ASCII bölmagan belgilar.
fn ident_end(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-' || b[i] == b'_' || b[i] >= 0x80) {
        i += 1;
    }
    i
}

/// `open` dagi '(' yoki '[' ning juftini topadi (qötirnoq içi hisobga olinmaydi).
fn sel_close(b: &[u8], open: usize) -> Option<usize> {
    let (o, c) = if b[open] == b'(' { (b'(', b')') } else { (b'[', b']') };
    let (mut depth, mut q, mut i) = (0i32, 0u8, open);
    while i < b.len() {
        let ch = b[i];
        if q != 0 {
            if ch == b'\\' {
                i += 1;
            } else if ch == q {
                q = 0;
            }
        } else if ch == b'"' || ch == b'\'' {
            q = ch;
        } else if ch == o {
            depth += 1;
        } else if ch == c {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Yuqori darajadagi `sep` böyiça bölaş (qavslar, [ ] va qötirnoqlar içida emas).
fn split_sel(s: &str, sep: u8) -> Vec<&str> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let (mut st, mut i) = (0usize, 0usize);
    while i < b.len() {
        match b[i] {
            b'(' | b'[' => {
                i = sel_close(b, i).map(|e| e + 1).unwrap_or(b.len());
                continue;
            }
            b'"' | b'\'' => {
                let q = b[i];
                i += 1;
                while i < b.len() && b[i] != q {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                continue;
            }
            c if c == sep => {
                out.push(&s[st..i]);
                st = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[st.min(s.len())..]);
    out
}

/// "ul > li + li a" → [("ul", >), ("li", +), ("li", bo'şliq), ("a", 0)]: bölak va undan keyingi birikma.
fn split_chain(s: &str) -> Option<Vec<(&str, u8)>> {
    let b = s.as_bytes();
    let mut out: Vec<(&str, u8)> = Vec::new();
    let mut pending: Option<u8> = None;
    let mut i = 0;
    while i < b.len() {
        let ch = b[i];
        if ch.is_ascii_whitespace() {
            if pending.is_none() && !out.is_empty() {
                pending = Some(0);
            }
            i += 1;
            continue;
        }
        if matches!(ch, b'>' | b'+' | b'~') {
            if out.is_empty() || matches!(pending, Some(x) if x != 0) {
                return None;
            }
            pending = Some(match ch {
                b'>' => 1,
                b'+' => 2,
                _ => 3,
            });
            i += 1;
            continue;
        }
        let st = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'>' | b'+' | b'~') {
            match b[i] {
                b'(' | b'[' => i = sel_close(b, i)? + 1,
                b'"' | b'\'' | b'\\' | b'{' | b'}' => return None,
                _ => i += 1,
            }
        }
        if let Some(last) = out.last_mut() {
            last.1 = pending.take().unwrap_or(0);
        }
        out.push((&s[st..i], 0));
    }
    if matches!(pending, Some(x) if x != 0) || out.is_empty() {
        return None;
    }
    Some(out)
}

/// "[type=text i]" içi → atribut şarti.
fn parse_attr(s: &str) -> Option<AttrSel> {
    let s = s.trim();
    let e = ident_end(s.as_bytes(), 0);
    if e == 0 {
        return None;
    }
    let name = s[..e].to_ascii_lowercase();
    let rest = s[e..].trim_start();
    if rest.is_empty() {
        return Some(AttrSel { name, ..AttrSel::default() });
    }
    let rb = rest.as_bytes();
    let (op, skip) = match rb[0] {
        b'=' => (b'=', 1),
        c @ (b'~' | b'^' | b'$' | b'*' | b'|') if rb.get(1) == Some(&b'=') => (c, 2),
        _ => return None,
    };
    let v = rest[skip..].trim_start();
    let (val, tail) = match v.as_bytes().first() {
        Some(&q) if q == b'"' || q == b'\'' => {
            let body = &v[1..];
            let end = body.find(q as char)?;
            (String::from(&body[..end]), body[end + 1..].trim())
        }
        _ => {
            let e = ident_end(v.as_bytes(), 0);
            if e == 0 {
                return None;
            }
            (String::from(&v[..e]), v[e..].trim())
        }
    };
    let ci = match tail {
        "" | "s" | "S" => false,
        "i" | "I" => true,
        _ => return None,
    };
    Some(AttrSel { name, op, val: if ci { val.to_lowercase() } else { val }, ci })
}

/// an+b: "odd", "even", "2n+1", "-n + 3", "n", "4".
fn parse_nth(s: &str) -> Option<(i32, i32)> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    match t.as_str() {
        "odd" => return Some((2, 1)),
        "even" => return Some((2, 0)),
        _ => {}
    }
    let num = |x: &str| -> Option<i32> {
        if x.is_empty() || x.len() > 6 || !x.bytes().all(|c| c.is_ascii_digit()) {
            None
        } else {
            x.parse().ok()
        }
    };
    let signed = |x: &str| -> Option<i32> {
        match x.strip_prefix('-') {
            Some(d) => num(d).map(|v| -v),
            None => num(x.strip_prefix('+').unwrap_or(x)),
        }
    };
    match t.find('n') {
        Some(np) => {
            let a = match &t[..np] {
                "" | "+" => 1,
                "-" => -1,
                x => signed(x)?,
            };
            let r = &t[np + 1..];
            let b = if r.is_empty() {
                0
            } else if r.starts_with('+') || r.starts_with('-') {
                signed(r)?
            } else {
                return None;
            };
            Some((a, b))
        }
        None => Some((0, signed(&t)?)),
    }
}

/// `idx` (1 dan) an+b ko'rinişida (n ≥ 0) ifodalanadimi?
fn nth_ok(a: i32, b: i32, idx: i32) -> bool {
    if a == 0 {
        idx == b
    } else {
        let d = idx - b;
        d % a == 0 && d / a >= 0
    }
}

fn parse_compound(s: &str, depth: u8) -> Option<Compound> {
    if depth > 4 || s.is_empty() {
        return None;
    }
    let mut c = Compound::default();
    let b = s.as_bytes();
    let mut i = 0;
    let ident = |i: &mut usize| -> Option<String> {
        let e = ident_end(b, *i);
        if e == *i {
            return None;
        }
        let r = String::from(&s[*i..e]);
        *i = e;
        Some(r)
    };
    while i < b.len() {
        match b[i] {
            b'.' => {
                i += 1;
                c.classes.push(ident(&mut i)?);
            }
            b'#' => {
                i += 1;
                c.id = Some(ident(&mut i)?);
            }
            b'*' => i += 1,
            b'[' => {
                let e = sel_close(b, i)?;
                c.attrs.push(parse_attr(&s[i + 1..e])?);
                i = e + 1;
            }
            b':' => {
                // Holatga bogʻliq / nomaʼlum psevdo-klass (:focus, ::placeholder …) — faqat şu tanlagiç taşlanadi
                i += 1;
                let double = b.get(i) == Some(&b':');
                if double {
                    i += 1;
                }
                let name = ident(&mut i)?.to_ascii_lowercase();
                // ::before / ::after (eski yozuv :before / :after ham) — psevdo-elementdan keyin
                // faqat holat psevdo-klasslari (:hover) kelişi mumkin
                if c.pe != 0 && !(name == "hover" && !double) {
                    return None;
                }
                if matches!(name.as_str(), "before" | "after") && b.get(i) != Some(&b'(') {
                    c.pe = if name == "before" { PE_BEFORE } else { PE_AFTER };
                    continue;
                }
                let pe = match name.as_str() {
                    "first-letter" => PE_FIRST_LETTER,
                    "first-line" => PE_FIRST_LINE,
                    "marker" if double => PE_MARKER,
                    "placeholder" | "-webkit-input-placeholder" | "-moz-placeholder" | "-ms-input-placeholder" if double => PE_PLACEHOLDER,
                    "selection" | "-moz-selection" | "backdrop" | "file-selector-button" | "-webkit-file-upload-button" | "cue" | "-webkit-scrollbar" | "-webkit-scrollbar-thumb" | "-webkit-scrollbar-track" if double => PE_OTHER,
                    _ => 0,
                };
                if pe != 0 && b.get(i) != Some(&b'(') {
                    c.pe = pe;
                    continue;
                }
                if double {
                    return None; // nomaʼlum psevdo-element
                }
                let arg = if b.get(i) == Some(&b'(') {
                    let e = sel_close(b, i)?;
                    let a = &s[i + 1..e];
                    i = e + 1;
                    Some(a)
                } else {
                    None
                };
                match (name.as_str(), arg) {
                    ("root", None) => c.root = true,
                    ("hover", None) => c.hover = true,
                    ("link" | "visited" | "any-link", None) => {}
                    // Forma holatlari — atributlar orqali (statik holat)
                    ("checked" | "disabled" | "required" | "selected" | "open", None) => c.attrs.push(AttrSel { name: name.clone(), op: 0, val: String::new(), ci: false }),
                    ("enabled" | "optional" | "read-write", None) => {
                        let an = String::from(match name.as_str() {
                            "enabled" => "disabled",
                            "optional" => "required",
                            _ => "readonly",
                        });
                        let mut inner = Compound::default();
                        inner.attrs.push(AttrSel { name: an, op: 0, val: String::new(), ci: false });
                        c.pseudo.push(Pseudo::Not(alloc::vec![inner]));
                    }
                    ("read-only", None) => c.attrs.push(AttrSel { name: String::from("readonly"), op: 0, val: String::new(), ci: false }),
                    ("focus" | "focus-visible", None) => c.focus |= 1,
                    ("focus-within", None) => c.focus |= 2,
                    ("active", None) => {
                        c.hover = true;
                        c.pseudo.push(Pseudo::Active);
                    }
                    ("target", None) => c.pseudo.push(Pseudo::Target),
                    ("empty", None) => c.pseudo.push(Pseudo::Empty),
                    ("lang" | "dir", Some(_)) | ("defined" | "scope" | "valid" | "in-range" | "autofill" | "default" | "indeterminate" | "-webkit-autofill", None) => {}
                    ("invalid" | "out-of-range" | "user-invalid" | "fullscreen" | "modal" | "picture-in-picture" | "playing" | "paused", None) => {
                        // hech qaçon mos kelmaydi: imkonsiz atribut
                        c.attrs.push(AttrSel { name: String::from("\u{1}"), op: 0, val: String::new(), ci: false });
                    }
                    ("placeholder-shown", None) => {
                        c.attrs.push(AttrSel { name: String::from("placeholder"), op: 0, val: String::new(), ci: false });
                        let mut inner = Compound::default();
                        inner.attrs.push(AttrSel { name: String::from("value"), op: 0, val: String::new(), ci: false });
                        c.pseudo.push(Pseudo::Not(alloc::vec![inner]));
                    }
                    ("last-of-type", None) => c.pseudo.push(Pseudo::NthLastOfType(0, 1)),
                    ("only-of-type", None) => {
                        c.pseudo.push(Pseudo::NthOfType(0, 1));
                        c.pseudo.push(Pseudo::NthLastOfType(0, 1));
                    }
                    ("nth-last-of-type", Some(a)) => {
                        let (x, y) = parse_nth(a)?;
                        c.pseudo.push(Pseudo::NthLastOfType(x, y));
                    }
                    ("has", Some(a)) => {
                        let mut inner = Vec::new();
                        for part in split_sel(a, b',') {
                            let p = part.trim();
                            let (child, p) = match p.strip_prefix('>') {
                                Some(r) => (true, r.trim()),
                                None => (false, p),
                            };
                            let Some(toks) = split_chain(p) else { continue };
                            if toks.len() == 1 {
                                if let Some(x) = parse_compound(toks[0].0, depth + 1) {
                                    inner.push((x, child));
                                }
                            }
                        }
                        if inner.is_empty() {
                            return None;
                        }
                        c.pseudo.push(Pseudo::Has(inner));
                    }
                    ("is" | "where" | "matches" | "any" | "-webkit-any", Some(a)) => {
                        let mut inner = Vec::new();
                        for part in split_sel(a, b',') {
                            let Some(toks) = split_chain(part.trim()) else { continue };
                            if toks.len() == 1 {
                                if let Some(x) = parse_compound(toks[0].0, depth + 1) {
                                    inner.push(x);
                                }
                            }
                        }
                        if inner.is_empty() {
                            return None;
                        }
                        c.pseudo.push(Pseudo::Is(inner, name == "where"));
                    }
                    ("first-child", None) => c.pseudo.push(Pseudo::FirstChild),
                    ("last-child", None) => c.pseudo.push(Pseudo::LastChild),
                    ("only-child", None) => c.pseudo.push(Pseudo::OnlyChild),
                    ("first-of-type", None) => c.pseudo.push(Pseudo::NthOfType(0, 1)),
                    ("nth-child", Some(a)) => {
                        let (x, y) = parse_nth(a)?;
                        c.pseudo.push(Pseudo::NthChild(x, y));
                    }
                    ("nth-last-child", Some(a)) => {
                        let (x, y) = parse_nth(a)?;
                        c.pseudo.push(Pseudo::NthLastChild(x, y));
                    }
                    ("nth-of-type", Some(a)) => {
                        let (x, y) = parse_nth(a)?;
                        c.pseudo.push(Pseudo::NthOfType(x, y));
                    }
                    ("not", Some(a)) => {
                        let mut inner = Vec::new();
                        for part in split_sel(a, b',') {
                            let toks = split_chain(part.trim())?;
                            if toks.len() != 1 {
                                return None; // :not() içida birikmalar qöllanmaydi
                            }
                            inner.push(parse_compound(toks[0].0, depth + 1)?);
                        }
                        c.pseudo.push(Pseudo::Not(inner));
                    }
                    _ => return None,
                }
            }
            _ => {
                let t = ident(&mut i)?;
                c.tag = Some(t.to_ascii_lowercase());
            }
        }
    }
    Some(c)
}

/// "a, b c, ul > li + li" — tanlagiçlar ro'yxati. Noto'g'ri tanlagiç faqat özi taşlanadi.
/// JS uçun: querySelector / matches / closest tanlagiçlari.
pub fn parse_selector_list(s: &str) -> Vec<Vec<Compound>> {
    parse_selectors(s)
}

fn parse_selectors(s: &str) -> Vec<Vec<Compound>> {
    let mut out = Vec::new();
    for part in split_sel(s, b',') {
        let Some(toks) = split_chain(part.trim()) else { continue };
        if toks.len() > 32 {
            continue;
        }
        let mut ch = Vec::new();
        for (t, comb) in toks {
            match parse_compound(t, 0) {
                Some(mut c) => {
                    c.comb = comb;
                    ch.push(c);
                }
                None => {
                    ch.clear();
                    break;
                }
            }
        }
        // psevdo-element faqat oxirgi bölakda bölişi mumkin
        if !ch.is_empty() && ch[..ch.len() - 1].iter().all(|c| c.pe == 0) {
            out.push(ch);
        }
    }
    out
}

/// "color: red; font-size: 12px" — e'lonlar.
pub fn parse_decls(s: &str) -> Vec<(String, String)> {
    // ';' — faqat qavs va qöştirnoqdan taşqarida (url("data:image/svg+xml;base64,…"))
    let mut parts: Vec<&str> = Vec::new();
    let (mut depth, mut q, mut st) = (0i32, 0u8, 0usize);
    for (i, b) in s.bytes().enumerate() {
        match b {
            b'"' | b'\'' if q == 0 => q = b,
            c if q != 0 && c == q => q = 0,
            b'(' if q == 0 => depth += 1,
            b')' if q == 0 => depth = (depth - 1).max(0),
            b';' if q == 0 && depth == 0 => {
                parts.push(&s[st..i]);
                st = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[st..]);
    parts
        .into_iter()
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| (String::from(k.trim()).to_ascii_lowercase(), String::from(v.trim().trim_end_matches("!important").trim())))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// Uslublar jadvali. @media bloklari ichidagi qoidalar şart bilan saqlanadi
/// (kö'riş maydoni eniga qarab `compute` da baholanadi); boşqa @-qoidalar taşlanadi.
pub fn parse_sheet(src: &str) -> Vec<Rule> {
    let src = strip_comments(src);
    let mut rules = Vec::new();
    parse_block(&src, &mut rules, 0);
    rules
}

fn parse_block(src: &str, rules: &mut Vec<Rule>, depth: u8) {
    let mut rest = src;
    loop {
        let rest_t = rest.trim_start();
        if rest_t.is_empty() {
            break;
        }
        if rest_t.starts_with('}') {
            rest = &rest_t[1..];
            continue;
        }
        if rest_t.starts_with('@') {
            // @import ...; yoki @media {...} (ichma-ich qavslar bilan)
            let semi = rest_t.find(';');
            let brace = rest_t.find('{');
            match (semi, brace) {
                (Some(s), Some(b)) if s < b => {
                    // @layer a, b; — qatlamlar tartibini e'lon qiladi
                    if let Some(names) = rest_t[..s].strip_prefix("@layer") {
                        for n in names.split(',') {
                            let n = n.trim();
                            if !n.is_empty() {
                                layer_id(n);
                            }
                        }
                    }
                    rest = &rest_t[s + 1..];
                    continue;
                }
                (Some(s), None) => {
                    if let Some(names) = rest_t[..s].strip_prefix("@layer") {
                        for n in names.split(',') {
                            let n = n.trim();
                            if !n.is_empty() {
                                layer_id(n);
                            }
                        }
                    }
                    rest = &rest_t[s + 1..];
                    continue;
                }
                (_, Some(b)) => {
                    let mut depth_b = 0;
                    let mut end = rest_t.len();
                    for (k, ch) in rest_t[b..].char_indices() {
                        if ch == '{' {
                            depth_b += 1;
                        } else if ch == '}' {
                            depth_b -= 1;
                            if depth_b == 0 {
                                end = b + k + 1;
                                break;
                            }
                        }
                    }
                    let head = &rest_t[1..b];
                    let name: String = head.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>().to_ascii_lowercase();
                    let inner_end = if end > b + 1 && rest_t.as_bytes()[end - 1] == b'}' { end - 1 } else { end };
                    if name == "supports" && depth < 4 {
                        // @supports: şart haqiqatan tekşiriladi (not / and / or, selector())
                        if supports(&head[name.len()..]) {
                            parse_block(&rest_t[b + 1..inner_end], rules, depth + 1);
                        }
                    } else if name == "layer" && depth < 4 {
                        // @layer nom { … } — içki qoidalar shu qatlamga tegişli; nomsiz qatlam ham alohida
                        let lname = head[name.len()..].trim();
                        let id = if lname.is_empty() { layer_id(&alloc::format!("\u{1}anon{}", rules.len())) } else { layer_id(lname) };
                        let first = rules.len();
                        parse_block(&rest_t[b + 1..inner_end], rules, depth + 1);
                        for r in &mut rules[first..] {
                            if r.layer == LAYER_NONE {
                                r.layer = id;
                            }
                        }
                    } else if (name == "document" || name == "starting-style") && depth < 4 {
                        parse_block(&rest_t[b + 1..inner_end], rules, depth + 1);
                    } else if name == "container" && depth < 4 {
                        // @container: kenglik şarti konteyner (ota element) eni böyiça
                        let cond = parse_container(&head[name.len()..]);
                        let first = rules.len();
                        parse_block(&rest_t[b + 1..inner_end], rules, depth + 1);
                        if !cond.is_empty() {
                            for r in &mut rules[first..] {
                                r.media.insert(0, cond.clone());
                            }
                        }
                    } else if name == "scope" && depth < 4 {
                        // @scope (.karta) [to (...)] { img {...} } — içki tanlagiçlar ildiz ostida
                        let h = head[name.len()..].trim();
                        let root = h.strip_prefix('(').and_then(|x| x.split_once(')')).map(|x| x.0.trim()).unwrap_or("");
                        let inner = &rest_t[b + 1..inner_end];
                        let body = if root.is_empty() { String::from(inner) } else { scope_rewrite(inner, root) };
                        parse_block(&body, rules, depth + 1);
                    } else if name == "property" {
                        // @property --x { initial-value: … } — boşlang'iç qiymat :root da (eng past ustunlik)
                        let pname = head[name.len()..].trim();
                        let decls = parse_decls(&rest_t[b + 1..inner_end]);
                        if let Some(iv) = decls.iter().find(|d| d.0 == "initial-value").filter(|_| pname.starts_with("--")) {
                            rules.push(Rule { sel: parse_selectors(":root"), decls: alloc::vec![(String::from(pname), iv.1.clone())], media: Vec::new(), ua: true, layer: LAYER_NONE });
                        }
                    } else if name == "counter-style" {
                        register_counter_style(&head[name.len()..].trim().to_ascii_lowercase(), &parse_decls(&rest_t[b + 1..inner_end]));
                    } else if name.ends_with("keyframes") {
                        // @keyframes nom { from {…} 50% {…} to {…} } — tanlagiçsiz qoidalar:
                        // decls[0] = ("@kf", nom), decls[1] = ("@at", "0,0.5"), keyin xossalar
                        let kname = head[name.len()..].trim();
                        let mut body = &rest_t[b + 1..inner_end];
                        let mut n = 0;
                        while let Some(ob) = body.find('{') {
                            let Some(cb) = body[ob..].find('}').map(|j| ob + j) else { break };
                            let at = keyframe_stops(&body[..ob]);
                            let mut decls = alloc::vec![(String::from("@kf"), String::from(kname)), (String::from("@at"), at.iter().map(|f| alloc::format!("{}", f)).collect::<Vec<_>>().join(","))];
                            decls.extend(parse_decls(&body[ob + 1..cb]));
                            if !at.is_empty() && n < 64 {
                                rules.push(Rule { sel: Vec::new(), decls, media: Vec::new(), ua: false, layer: LAYER_NONE });
                                n += 1;
                            }
                            body = &body[cb + 1..];
                        }
                    } else if name == "font-face" {
                        // @font-face { font-family; src; font-weight; font-style } — tanlagiçsiz qoida
                        let mut decls = alloc::vec![(String::from("@ff"), String::new())];
                        decls.extend(parse_decls(&rest_t[b + 1..inner_end]));
                        rules.push(Rule { sel: Vec::new(), decls, media: Vec::new(), ua: false, layer: LAYER_NONE });
                    } else if name == "media" && depth < 4 {
                        let cond = parse_media(&head[name.len()..]);
                        let first = rules.len();
                        parse_block(&rest_t[b + 1..inner_end], rules, depth + 1);
                        for r in &mut rules[first..] {
                            r.media.insert(0, cond.clone());
                        }
                    }
                    rest = &rest_t[end..];
                    continue;
                }
                _ => break,
            }
        }
        let Some(ob) = rest_t.find('{') else { break };
        let Some(cb) = rest_t[ob..].find('}').map(|j| ob + j) else { break };
        let sel = parse_selectors(&rest_t[..ob]);
        let decls = parse_decls(&rest_t[ob + 1..cb]);
        if !sel.is_empty() && !decls.is_empty() {
            rules.push(Rule { sel, decls, media: Vec::new(), ua: false, layer: LAYER_NONE });
        }
        rest = &rest_t[cb + 1..];
    }
}

/// Element: (teg, id, klasslar, atributlar, aka-ukalar orasidagi örni) — tanlagiçga moslaş uçun.
#[derive(Clone, Copy)]
pub struct ElRef<'a> {
    pub tag: &'a str,
    pub id: &'a str,
    pub classes: &'a [String],
    pub hover: bool, // siçqonça şu element (yoki uning avlodi) ustidami
    pub attrs: &'a [(String, String)], // atributlar (nomi kiçik harfda); class / id bölmasa ham ular hisobga olinadi
    pub nth: u32,   // aka-ukalar (element) orasidagi tartib raqami, 1 dan; 0 — nomaʼlum
    pub after: u32, // keyingi aka-ukalar soni; u32::MAX — nomaʼlum
    pub prev: &'a [ElRef<'a>], // oldingi aka-ukalar (eng yaqini — oxirida); to'liq bölmasligi mumkin
    pub focus: u8,  // 1 — element fokusda, 2 — fokus uning içida (yoki özida)
    pub desc: &'a [(ElRef<'a>, bool)], // :has() uçun avlodlar (true — bevosita bola); böş — nomaʼlum
    pub after_t: u32, // keyingi şu turdagi aka-ukalar soni; u32::MAX — nomaʼlum
    pub empty: bool,  // :empty — bolasi va matni yöq
}

impl Default for ElRef<'_> {
    fn default() -> Self {
        ElRef { tag: "", id: "", classes: &[], hover: false, attrs: &[], nth: 0, after: u32::MAX, prev: &[], focus: 0, desc: &[], after_t: u32::MAX, empty: false }
    }
}

/// Teg / id / klass / :hover / :root — tuzilma va atributlarsiz.
fn simple_match(c: &Compound, e: &ElRef, top: bool) -> bool {
    (!c.hover || e.hover)
        && (c.focus == 0 || e.focus & c.focus != 0)
        && (!c.root || top || e.tag == "html")
        && c.tag.as_ref().is_none_or(|t| t == e.tag)
        && c.id.as_ref().is_none_or(|i| i == e.id)
        && c.classes.iter().all(|k| e.classes.iter().any(|x| x == k))
}

fn attr_ok(a: &AttrSel, e: &ElRef) -> bool {
    let joined;
    let v: &str = match e.attrs.iter().find(|(k, _)| *k == a.name) {
        Some((_, v)) => v,
        None if a.name == "id" && !e.id.is_empty() => e.id,
        None if a.name == "class" && !e.classes.is_empty() => {
            joined = e.classes.join(" ");
            &joined
        }
        None => return false,
    };
    let low;
    let v = if a.ci {
        low = v.to_lowercase();
        low.as_str()
    } else {
        v
    };
    let q = a.val.as_str();
    match a.op {
        0 => true,
        b'=' => v == q,
        b'~' => !q.is_empty() && v.split_whitespace().any(|w| w == q),
        b'^' => !q.is_empty() && v.starts_with(q),
        b'$' => !q.is_empty() && v.ends_with(q),
        b'*' => !q.is_empty() && v.contains(q),
        b'|' => v == q || v.strip_prefix(q).is_some_and(|r| r.starts_with('-')),
        _ => false,
    }
}

fn pseudo_ok(p: &Pseudo, e: &ElRef, top: bool) -> bool {
    let last = e.after != u32::MAX && e.after == 0;
    match p {
        Pseudo::FirstChild => e.nth == 1,
        Pseudo::LastChild => last,
        Pseudo::OnlyChild => e.nth == 1 && last,
        Pseudo::NthChild(a, b) => e.nth > 0 && nth_ok(*a, *b, e.nth as i32),
        Pseudo::NthLastChild(a, b) => e.after != u32::MAX && nth_ok(*a, *b, e.after as i32 + 1),
        Pseudo::NthOfType(a, b) => {
            // oldingi aka-ukalar ro'yxati to'liq bölsagina
            e.nth > 0 && e.prev.len() + 1 == e.nth as usize && nth_ok(*a, *b, 1 + e.prev.iter().filter(|s| s.tag == e.tag).count() as i32)
        }
        Pseudo::Not(list) => !list.iter().any(|x| compound_match(x, e, top)),
        Pseudo::Is(list, _) => list.iter().any(|x| compound_match(x, e, top)),
        Pseudo::Has(list) => list.iter().any(|(x, child)| e.desc.iter().any(|(d, dc)| (!child || *dc) && compound_match(x, d, false))),
        Pseudo::NthLastOfType(a, b) => e.after_t != u32::MAX && nth_ok(*a, *b, e.after_t as i32 + 1),
        Pseudo::Empty => e.empty,
        Pseudo::Target => !e.id.is_empty() && TARGET.load(Ordering::Relaxed) == name_hash(e.id),
        Pseudo::Active => e.hover && active(),
    }
}

fn compound_match(c: &Compound, e: &ElRef, top: bool) -> bool {
    simple_match(c, e, top) && c.attrs.iter().all(|a| attr_ok(a, e)) && c.pseudo.iter().all(|p| pseudo_ok(p, e, top))
}

/// `e.prev[j]` — örni (nth, after) va öz oldingi aka-ukalari bilan.
fn sib<'a>(e: &ElRef<'a>, j: usize) -> ElRef<'a> {
    let mut s = e.prev[j];
    let back = (e.prev.len() - j) as u32;
    s.nth = if e.nth > back { e.nth - back } else { 0 };
    s.after = if e.after == u32::MAX { u32::MAX } else { e.after + back };
    s.prev = &e.prev[..j];
    s
}

/// `chain[ci]` `e` ga mos keldi (`anc` — uning ajdodlari, ota oxirida); chapdagi bölaklar orqaga qaytiş bilan tekşiriladi.
fn match_left(chain: &[Compound], ci: usize, e: ElRef, anc: &[ElRef], budget: &mut u32) -> bool {
    if ci == 0 {
        return true;
    }
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    let c = &chain[ci - 1];
    match c.comb {
        1 => {
            let Some((p, up)) = anc.split_last() else { return false };
            compound_match(c, p, up.is_empty()) && match_left(chain, ci - 1, *p, up, budget)
        }
        2 | 3 => {
            for j in (0..e.prev.len()).rev() {
                let s = sib(&e, j);
                if compound_match(c, &s, false) && match_left(chain, ci - 1, s, anc, budget) {
                    return true;
                }
                if c.comb == 2 {
                    break;
                }
            }
            false
        }
        _ => {
            for k in (0..anc.len()).rev() {
                if compound_match(c, &anc[k], k == 0) && match_left(chain, ci - 1, anc[k], &anc[..k], budget) {
                    return true;
                }
            }
            false
        }
    }
}

/// Tanlagiç zanjiri: oxirgisi — elementning özi; oldingilari birikma turiga qarab
/// ajdodlarda (bo'şliq, >) yoki oldingi aka-ukalarda (+, ~). Moslaş öngdan çapga.
pub fn matches(chain: &[Compound], el: &ElRef, ancestors: &[ElRef]) -> bool {
    let Some(last) = chain.last() else { return false };
    if !compound_match(last, el, ancestors.is_empty()) {
        return false;
    }
    let mut budget = 4096;
    match_left(chain, chain.len() - 1, *el, ancestors, &mut budget)
}

fn spec_c(c: &Compound) -> u32 {
    let ids = c.id.is_some() as u32;
    let cls = (c.classes.len() + c.attrs.len()) as u32 + c.hover as u32 + c.root as u32 + c.focus.count_ones();
    let mut s = (ids << 20) + (cls << 10) + c.tag.is_some() as u32 + (c.pe != 0) as u32;
    for p in &c.pseudo {
        s += match p {
            Pseudo::Not(l) | Pseudo::Is(l, false) => l.iter().map(spec_c).max().unwrap_or(0),
            Pseudo::Is(_, true) => 0,
            Pseudo::Has(l) => l.iter().map(|x| spec_c(&x.0)).max().unwrap_or(0),
            _ => 1 << 10,
        };
    }
    s
}

/// Specificity (a, b, c) bir sonda: a·2²⁰ + b·2¹⁰ + c. :not(X) — X ning specificity'si.
pub fn specificity(chain: &[Compound]) -> u32 {
    chain.iter().map(spec_c).sum()
}

/// Qoidalar qanday kontekst talab qiladi: (atributlar, oldingi aka-ukalar ro'yxati, keyingi aka-ukalar soni).
pub fn needs(rules: &[Rule]) -> (bool, bool, bool) {
    fn walk(c: &Compound, n: &mut (bool, bool, bool)) {
        n.0 |= !c.attrs.is_empty();
        n.1 |= c.comb == 2 || c.comb == 3;
        for p in &c.pseudo {
            match p {
                Pseudo::NthOfType(..) => n.1 = true,
                Pseudo::LastChild | Pseudo::OnlyChild | Pseudo::NthLastChild(..) | Pseudo::NthLastOfType(..) | Pseudo::Empty => n.2 = true,
                Pseudo::Not(l) | Pseudo::Is(l, _) => l.iter().for_each(|x| walk(x, n)),
                Pseudo::Has(l) => l.iter().for_each(|x| walk(&x.0, n)),
                _ => {}
            }
        }
    }
    let mut n = (false, false, false);
    for r in rules {
        for ch in &r.sel {
            ch.iter().for_each(|c| walk(c, &mut n));
        }
    }
    n
}

const NAMED: [(&str, u32); 30] = [
    ("black", 0x000000), ("white", 0xffffff), ("red", 0xff0000), ("green", 0x008000), ("blue", 0x0000ff),
    ("yellow", 0xffff00), ("orange", 0xffa500), ("purple", 0x800080), ("gray", 0x808080), ("grey", 0x808080),
    ("silver", 0xc0c0c0), ("maroon", 0x800000), ("navy", 0x000080), ("teal", 0x008080), ("lime", 0x00ff00),
    ("aqua", 0x00ffff), ("cyan", 0x00ffff), ("fuchsia", 0xff00ff), ("magenta", 0xff00ff), ("olive", 0x808000),
    ("pink", 0xffc0cb), ("brown", 0xa52a2a), ("gold", 0xffd700), ("crimson", 0xdc143c), ("tomato", 0xff6347),
    ("coral", 0xff7f50), ("indigo", 0x4b0082), ("violet", 0xee82ee), ("darkgray", 0xa9a9a9), ("lightgray", 0xd3d3d3),
];

/// Rang: #rgb, #rrggbb, rgb(r,g,b), rgba(...), nom bilan.
/// Qavslarni hisobga olib, yuqori darajadagi `sep` belgisi böyiça bölaydi.
fn split_top(s: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if depth == 0 && (c == sep || sep == ' ' && c.is_whitespace()) => {
                out.push(&s[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out.into_iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect()
}

/// Rang + shaffoflik (rgba/hsla 4-qiymat, #rrggbbaa, #rgba, transparent).
pub fn parse_color_a(v: &str) -> Option<(u32, u8)> {
    let v = v.trim();
    let low = v.to_ascii_lowercase();
    if low == "transparent" {
        return Some((0, 0));
    }
    let c = parse_color(v)?;
    let mut a = 255u8;
    if let Some(h) = low.strip_prefix('#') {
        let h: String = h.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        if h.len() == 8 {
            a = u8::from_str_radix(&h[6..8], 16).unwrap_or(255);
        } else if h.len() == 4 {
            a = (h[3..4].chars().next().and_then(|c| c.to_digit(16)).unwrap_or(15) * 17) as u8;
        }
    } else if !low.starts_with("rgb") && low.contains('(') {
        a = color_fn(&low).map(|x| x.1).unwrap_or(255);
    } else if let Some(r) = low.strip_prefix("rgba(").or_else(|| low.strip_prefix("rgb(")) {
        let parts: Vec<&str> = r.trim_end_matches(')').split([',', ' ', '/']).filter(|x| !x.is_empty()).collect();
        if let Some(x) = parts.get(3) {
            let f = if let Some(p) = x.strip_suffix('%') { parse_f(p).map(|f| f / 100.0) } else { parse_f(x) };
            a = (f.unwrap_or(1.0).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    Some((c, a))
}

/// Gradient bayroqlari (`Grad::angle` yuqori bitlarida): turi, px birliklari, takrorlaş.
pub const G_RADIAL: u16 = 0x1000;
pub const G_CONIC: u16 = 0x2000;
pub const G_PX: u16 = 0x4000;
pub const G_REP: u16 = 0x8000;
pub const G_CIRCLE: u16 = 0x0800;

/// `linear-gradient(to bottom|to right|<N>deg|<N>turn, rang [joy%], ...)`, `radial-gradient([circle|ellipse]
/// [at joy], ...)`, `conic-gradient([from Ndeg] [at joy], ...)` va ularning `repeating-` turlari.
/// Yaroqsiz (yopilmagan qavs, rang yöq, nomaʼlum yönaliş) — None (panic qilmaydi).
/// `angle`: çiziqli — 0..359; radial — G_RADIAL | G_CIRCLE? | joy (x + 3y); konik — G_CONIC | boşlanğiç burçak.
pub fn parse_gradient(v: &str) -> Option<Grad> {
    let low = v.trim().to_ascii_lowercase();
    let (i, name) = ["repeating-linear-gradient(", "repeating-radial-gradient(", "repeating-conic-gradient(", "linear-gradient(", "radial-gradient(", "conic-gradient("]
        .iter()
        .filter_map(|n| low.find(n).map(|i| (i, *n)))
        .min_by_key(|x| x.0)?;
    let rep = name.starts_with("repeating-");
    let kind = if name.contains("radial") { 1 } else if name.contains("conic") { 2 } else { 0 };
    let body = &low[i + name.len()..];
    // mos yopuvçi qavs
    let mut depth = 1i32;
    let mut end = None;
    for (k, c) in body.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(k);
                    break;
                }
            }
            _ => {}
        }
    }
    let body = &body[..end?];
    let mut args = split_top(body, ',');
    if args.is_empty() {
        return None;
    }
    let mut angle = 180u16;
    let first = args[0];
    let is_color = |t: &str| parse_color_a(split_top(t, ' ').first().copied().unwrap_or("")).is_some();
    if kind == 1 {
        angle = G_RADIAL | 4;
        if !is_color(first) {
            if first.contains("circle") {
                angle |= G_CIRCLE;
            }
            if let Some((_, at)) = first.split_once("at ") {
                angle = (angle & !0xf) | bg_pos(at) as u16;
            }
            args.remove(0);
        }
    } else if kind == 2 {
        angle = G_CONIC;
        if !is_color(first) {
            if let Some(f) = first.strip_prefix("from ") {
                let a = f.split_whitespace().next().unwrap_or("0");
                let n = parse_f(a).unwrap_or(0.0);
                let deg = if a.ends_with("turn") { n * 360.0 } else if a.ends_with("rad") { n * 57.29578 } else { n };
                angle |= ((deg % 360.0 + 360.0) % 360.0) as u16;
            }
            args.remove(0);
        }
    } else if let Some(dir) = first.strip_prefix("to ") {
        let (mut x, mut y) = (0i32, 0i32);
        for w in dir.split_whitespace() {
            match w {
                "top" => y = -1,
                "bottom" => y = 1,
                "left" => x = -1,
                "right" => x = 1,
                _ => return None,
            }
        }
        angle = match (x, y) {
            (0, -1) => 0,
            (1, -1) => 45,
            (1, 0) => 90,
            (1, 1) => 135,
            (0, 1) => 180,
            (-1, 1) => 225,
            (-1, 0) => 270,
            (-1, -1) => 315,
            _ => return None,
        };
        args.remove(0);
    } else if first.ends_with("deg") || first.ends_with("turn") || first.ends_with("rad") || first.ends_with("grad") {
        let n = parse_f(first)?;
        let deg = if first.ends_with("turn") { n * 360.0 } else if first.ends_with("grad") { n * 0.9 } else if first.ends_with("rad") { n * 57.29578 } else { n };
        let d = deg % 360.0;
        angle = (if d < 0.0 { d + 360.0 } else { d } + 0.5) as u16 % 360;
        args.remove(0);
    }
    if args.len() < 2 && !(args.len() == 1 && split_top(args[0], ' ').len() >= 3) {
        return None;
    }
    // joylar: % (×10), deg (konik, 1/360 ×1000) yoki px (×10, G_PX)
    let px = args.iter().any(|a| split_top(a, ' ').iter().skip(1).any(|t| t.ends_with("px") || t.ends_with("em")));
    if px {
        angle |= G_PX;
    }
    let pos_of = |t: &str| -> Option<u16> {
        if let Some(p) = t.strip_suffix('%') {
            parse_f(p).map(|f| (f.clamp(0.0, 100.0) * 10.0) as u16)
        } else if let Some(d) = t.strip_suffix("deg") {
            parse_f(d).map(|f| (f.clamp(0.0, 360.0) * 1000.0 / 360.0) as u16)
        } else if let Some(d) = t.strip_suffix("turn") {
            parse_f(d).map(|f| (f.clamp(0.0, 1.0) * 1000.0) as u16)
        } else if px {
            length(t, 16.0).map(|f| (f.clamp(0.0, 6000.0) * 10.0) as u16)
        } else {
            None
        }
    };
    let mut stops: Vec<(u32, u8, Option<u16>)> = Vec::new();
    for a in args.iter() {
        let toks = split_top(a, ' ');
        let Some((c, al)) = toks.first().and_then(|t| parse_color_a(t)) else {
            continue; // rang işora nuqtasi (masalan "30%") — e'tiborsiz
        };
        stops.push((c, al, toks.get(1).and_then(|t| pos_of(t))));
        // ikki joyli to'xtaş: "red 0 50%" — keskin çiziq
        if let Some(p2) = toks.get(2).and_then(|t| pos_of(t)) {
            stops.push((c, al, Some(p2)));
        }
        if stops.len() >= GRAD_MAX {
            break;
        }
    }
    if stops.len() < 2 {
        return None;
    }
    // transparent to'xtaşlar: qöşni rang (alfa qöllanmaydi — qora emas)
    for k in 0..stops.len() {
        if stops[k].1 == 0 {
            let nb = stops.iter().skip(k + 1).find(|s| s.1 != 0).or_else(|| stops[..k].iter().rev().find(|s| s.1 != 0)).map(|s| s.0);
            if let Some(c) = nb {
                stops[k].0 = c;
            }
        }
    }
    // joyi berilmaganlar teng taqsimlanadi; kamaymaydigan qilib tuzatiladi
    let n = stops.len();
    let max = if px { 60000 } else { 1000 };
    let mut out = [(0u32, 0u16); GRAD_MAX];
    let mut prev = 0u16;
    for (k, (c, _, p)) in stops.iter().enumerate() {
        let auto = if px { prev } else { (k * max / (n - 1)) as u16 };
        let p = p.unwrap_or(if k == n - 1 && !px { 1000 } else { auto }).max(prev);
        out[k] = (*c, p);
        prev = p;
    }
    if rep {
        angle |= G_REP;
    }
    Some(Grad { angle, n: n as u8, stops: out })
}

/// `box-shadow: [inset] dx dy [blur [spread]] rang` (birinçi soya; `none` — None).
pub fn parse_shadow(v: &str) -> Option<Shadow> {
    let low = v.trim().to_ascii_lowercase();
    if low.is_empty() || low == "none" {
        return None;
    }
    let first = *split_top(&low, ',').first()?;
    let mut nums: Vec<f32> = Vec::new();
    let mut col = None;
    for t in split_top(first, ' ') {
        if t == "inset" {
            return None; // içki soya qöllab-quvvatlanmaydi
        }
        if let Some(c) = parse_color_a(t) {
            col = Some(c);
        } else if let Some(n) = length(t, 16.0) {
            nums.push(n);
        } else {
            return None;
        }
    }
    if nums.len() < 2 || nums.len() > 4 {
        return None;
    }
    let (color, alpha) = col.unwrap_or((0, 255));
    if alpha == 0 {
        return None;
    }
    Some(Shadow {
        dx: nums[0].clamp(-60.0, 60.0),
        dy: nums[1].clamp(-60.0, 60.0),
        blur: nums.get(2).copied().unwrap_or(0.0).clamp(0.0, 60.0),
        spread: nums.get(3).copied().unwrap_or(0.0).clamp(-30.0, 30.0),
        color,
        alpha,
    })
}

pub fn parse_color(v: &str) -> Option<u32> {
    let v = v.trim().to_ascii_lowercase();
    if let Some(h) = v.strip_prefix('#') {
        let h: String = h.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        return match h.len() {
            3 | 4 => {
                let d: Vec<u32> = h.chars().take(3).map(|c| c.to_digit(16).unwrap() * 17).collect();
                Some(d[0] << 16 | d[1] << 8 | d[2])
            }
            6 | 8 => u32::from_str_radix(&h[..6], 16).ok(),
            _ => None,
        };
    }
    if let Some(r) = v.strip_prefix("rgba(").or_else(|| v.strip_prefix("rgb(")) {
        let nums: Vec<u32> = r
            .trim_end_matches(')')
            .split([',', ' ', '/'])
            .filter(|x| !x.is_empty())
            .take(3)
            .filter_map(|x| {
                if let Some(p) = x.strip_suffix('%') {
                    p.parse::<f32>().ok().map(|f| (f * 2.55) as u32)
                } else {
                    x.parse::<f32>().ok().map(|f| f as u32)
                }
            })
            .collect();
        if nums.len() == 3 {
            return Some(nums[0].min(255) << 16 | nums[1].min(255) << 8 | nums[2].min(255));
        }
        return None;
    }
    if v.contains('(') {
        return color_fn(&v).map(|(c, _)| c);
    }
    // tizim ranglari (CSS Color 4)
    let sys = match v.as_str() {
        "canvas" | "field" | "buttonface" | "window" => Some(0xffffff),
        "canvastext" | "fieldtext" | "buttontext" | "windowtext" => Some(0x000000),
        "linktext" => Some(0x0000ee),
        "visitedtext" => Some(0x551a8b),
        "activetext" => Some(0xff0000),
        "highlight" | "selecteditem" => Some(0x3390ff),
        "highlighttext" | "selecteditemtext" => Some(0xffffff),
        "graytext" => Some(0x6d6d6d),
        "mark" => Some(0xffff00),
        "marktext" => Some(0x000000),
        "accentcolor" => Some(0x0a58ca),
        "accentcolortext" => Some(0xffffff),
        "buttonborder" => Some(0x767676),
        _ => None,
    };
    if sys.is_some() {
        return sys;
    }
    NAMED.iter().find(|(n, _)| *n == v).map(|(_, c)| *c)
}

// --- Kiçik matematik (no_std, f32): ln, exp, pow, kub ildiz ---
fn ln_f(x: f32) -> f32 {
    if x <= 0.0 {
        return -100.0;
    }
    let b = x.to_bits();
    let e = ((b >> 23) & 0xff) as i32 - 127;
    let m = f32::from_bits((b & 0x007f_ffff) | 0x3f80_0000); // [1, 2)
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let s = t * (2.0 + t2 * (2.0 / 3.0 + t2 * (2.0 / 5.0 + t2 * (2.0 / 7.0 + t2 * (2.0 / 9.0)))));
    s + e as f32 * core::f32::consts::LN_2
}
fn exp_f(x: f32) -> f32 {
    let x = x.clamp(-80.0, 80.0);
    let k = (x / core::f32::consts::LN_2) as i32 - if x < 0.0 { 1 } else { 0 };
    let r = x - k as f32 * core::f32::consts::LN_2;
    let mut sum = 1.0f32;
    let mut term = 1.0f32;
    for i in 1..10 {
        term *= r / i as f32;
        sum += term;
    }
    let e = (k + 127).clamp(1, 254) as u32;
    sum * f32::from_bits(e << 23)
}
pub fn pow_f(x: f32, y: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    exp_f(y * ln_f(x))
}
fn deg_sin_cos(d: f32) -> (f32, f32) {
    use crate::image::vector::{cos, sin};
    let a = d * 0.017453292;
    (sin(a), cos(a))
}
/// Çiziqli sRGB (0..1) → 8 bit gamma.
fn lin_to_8(c: f32) -> u32 {
    let c = c.clamp(0.0, 1.0);
    let g = if c <= 0.0031308 { 12.92 * c } else { 1.055 * pow_f(c, 1.0 / 2.4) - 0.055 };
    (g.clamp(0.0, 1.0) * 255.0 + 0.5) as u32
}
fn rgb8(r: f32, g: f32, b: f32) -> u32 {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    q(r) << 16 | q(g) << 8 | q(b)
}
fn hsl_rgb(h: f32, s: f32, l: f32) -> u32 {
    let h = ((h % 360.0) + 360.0) % 360.0 / 360.0;
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = if t < 0.0 { t + 1.0 } else if t > 1.0 { t - 1.0 } else { t };
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    rgb8(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}
/// OKLab → sRGB.
fn oklab_rgb(l: f32, a: f32, b: f32) -> u32 {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.2914855480 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let r = 4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3;
    let g = -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3;
    let bb = -0.0041960863 * l3 - 0.7034186147 * m3 + 1.7076147010 * s3;
    lin_to_8(r) << 16 | lin_to_8(g) << 8 | lin_to_8(bb)
}
/// CIE Lab (D50) → sRGB.
fn lab_rgb(l: f32, a: f32, b: f32) -> u32 {
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    let inv = |t: f32| if t * t * t > 0.008856 { t * t * t } else { (116.0 * t - 16.0) / 903.3 };
    let (x, y, z) = (0.96422 * inv(fx), inv(fy), 0.82521 * inv(fz));
    // D50 → çiziqli sRGB (Bradford bilan)
    let r = 3.1341359 * x - 1.6173864 * y - 0.4906619 * z;
    let g = -0.9787684 * x + 1.9161415 * y + 0.0334540 * z;
    let bb = 0.0719453 * x - 0.2289914 * y + 1.4052427 * z;
    lin_to_8(r) << 16 | lin_to_8(g) << 8 | lin_to_8(bb)
}
fn unmix(c: u32) -> (f32, f32, f32) {
    (((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32)
}

/// Rang funksiyalari: hsl(a), hwb, lab, lch, oklab, oklch, color(srgb …), color-mix(), light-dark().
/// Qaytaradi: (rang, alfa 0..255).
pub fn color_fn(v: &str) -> Option<(u32, u8)> {
    let v = v.trim();
    let open = v.find('(')?;
    let name = v[..open].trim();
    let close = v.rfind(')')?;
    let body = &v[open + 1..close];
    if name == "color-mix" {
        // color-mix(in srgb, A [p%], B [q%])
        let parts = split_top(body, ',');
        if parts.len() < 3 {
            return None;
        }
        let side = |t: &str| -> Option<(u32, u8, Option<f32>)> {
            let toks = split_top(t, ' ');
            let (c, a) = parse_color_a(toks.first()?)?;
            let p = toks.get(1).and_then(|x| x.strip_suffix('%')).and_then(parse_f).map(|f| f / 100.0);
            Some((c, a, p))
        };
        let (c1, a1, p1) = side(parts[1])?;
        let (c2, a2, p2) = side(parts[2])?;
        let w1 = match (p1, p2) {
            (Some(x), _) => x,
            (None, Some(y)) => 1.0 - y,
            _ => 0.5,
        }
        .clamp(0.0, 1.0);
        let ((r1, g1, b1), (r2, g2, b2)) = (unmix(c1), unmix(c2));
        let m = |x: f32, y: f32| ((x * w1 + y * (1.0 - w1)) + 0.5) as u32;
        let a = (a1 as f32 * w1 + a2 as f32 * (1.0 - w1) + 0.5) as u8;
        return Some((m(r1, r2).min(255) << 16 | m(g1, g2).min(255) << 8 | m(b1, b2).min(255), a));
    }
    if name == "light-dark" {
        let parts = split_top(body, ',');
        return parse_color_a(parts.first()?);
    }
    // qiymatlar: vergul / bo'şliq, "/ alfa"
    let (main, alpha) = match body.split_once('/') {
        Some((m, a)) => (m, Some(a.trim())),
        None => (body, None),
    };
    let mut toks: Vec<&str> = main.split([',', ' ']).map(|x| x.trim()).filter(|x| !x.is_empty()).collect();
    let mut alpha = alpha;
    let mut space = "";
    if name == "color" {
        space = toks.first().copied()?;
        toks.remove(0);
    }
    if alpha.is_none() && toks.len() == 4 {
        alpha = Some(toks[3]);
    }
    if toks.len() < 3 {
        return None;
    }
    let num = |t: &str, pct_scale: f32| -> f32 {
        if t == "none" {
            0.0
        } else if let Some(p) = t.strip_suffix('%') {
            parse_f(p).unwrap_or(0.0) / 100.0 * pct_scale
        } else if let Some(d) = t.strip_suffix("deg") {
            parse_f(d).unwrap_or(0.0)
        } else if let Some(d) = t.strip_suffix("turn") {
            parse_f(d).unwrap_or(0.0) * 360.0
        } else if let Some(d) = t.strip_suffix("rad") {
            parse_f(d).unwrap_or(0.0) * 57.29578
        } else {
            parse_f(t).unwrap_or(0.0)
        }
    };
    let a = alpha.map(|t| if let Some(p) = t.strip_suffix('%') { parse_f(p).unwrap_or(100.0) / 100.0 } else { parse_f(t).unwrap_or(1.0) }).unwrap_or(1.0);
    let a8 = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let c = match name {
        "hsl" | "hsla" => hsl_rgb(num(toks[0], 360.0), num(toks[1], 1.0).clamp(0.0, 1.0), num(toks[2], 1.0).clamp(0.0, 1.0)),
        "hwb" => {
            let (mut w, mut bl) = (num(toks[1], 1.0).clamp(0.0, 1.0), num(toks[2], 1.0).clamp(0.0, 1.0));
            if w + bl > 1.0 {
                let s = w + bl;
                w /= s;
                bl /= s;
            }
            let (r, g, b) = unmix(hsl_rgb(num(toks[0], 360.0), 1.0, 0.5));
            let f = |x: f32| x / 255.0 * (1.0 - w - bl) + w;
            rgb8(f(r), f(g), f(b))
        }
        "lab" => lab_rgb(num(toks[0], 100.0), num(toks[1], 125.0), num(toks[2], 125.0)),
        "lch" => {
            let (sn, cs) = deg_sin_cos(num(toks[2], 360.0));
            let c = num(toks[1], 150.0);
            lab_rgb(num(toks[0], 100.0), c * cs, c * sn)
        }
        "oklab" => oklab_rgb(num(toks[0], 1.0), num(toks[1], 0.4), num(toks[2], 0.4)),
        "oklch" => {
            let (sn, cs) = deg_sin_cos(num(toks[2], 360.0));
            let c = num(toks[1], 0.4);
            oklab_rgb(num(toks[0], 1.0), c * cs, c * sn)
        }
        "color" => {
            let (r, g, b) = (num(toks[0], 1.0), num(toks[1], 1.0), num(toks[2], 1.0));
            match space {
                "srgb-linear" => lin_to_8(r) << 16 | lin_to_8(g) << 8 | lin_to_8(b),
                _ => rgb8(r, g, b), // srgb, display-p3 (taxminan)
            }
        }
        _ => return None,
    };
    Some((c, a8))
}

fn parse_f(s: &str) -> Option<f32> {
    let s = s.trim();
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(s.len());
    let (num, _) = s.split_at(end);
    let mut v = 0f32;
    let mut neg = false;
    let mut frac = 0f32;
    let mut seen = false;
    for c in num.chars() {
        match c {
            '-' => neg = true,
            '.' => frac = 0.1,
            d => {
                let dv = d.to_digit(10)? as f32;
                seen = true;
                if frac > 0.0 {
                    v += dv * frac;
                    frac *= 0.1;
                } else {
                    v = v * 10.0 + dv;
                }
            }
        }
    }
    if !seen {
        return None;
    }
    Some(if neg { -v } else { v })
}

/// Shrift ölçami: px, pt, em, rem, %, kalit sözlar.
fn font_size(v: &str, parent: f32) -> Option<f32> {
    let v = v.trim().to_ascii_lowercase();
    Some(match v.as_str() {
        "xx-small" => 9.0,
        "x-small" => 10.0,
        "small" => 13.0,
        "medium" => 16.0,
        "large" => 18.0,
        "x-large" => 24.0,
        "xx-large" => 32.0,
        "smaller" => parent * 0.83,
        "larger" => parent * 1.2,
        _ => {
            let n = parse_f(&v)?;
            if v.ends_with("rem") {
                n * 16.0
            } else if v.ends_with("em") {
                n * parent
            } else if v.ends_with('%') {
                n * parent / 100.0
            } else if v.ends_with("pt") {
                n * 4.0 / 3.0
            } else {
                n
            }
        }
    })
}

/// Uzunlik: px, em, rem, pt (foiz — None; kenglik uçun alohida).
fn length(v: &str, fsize: f32) -> Option<f32> {
    let v = v.trim();
    if v == "0" || v == "auto" {
        return Some(0.0);
    }
    let n = parse_f(v)?;
    Some(if v.ends_with("rem") {
        n * 16.0
    } else if v.ends_with("em") {
        n * fsize
    } else if v.ends_with("pt") {
        n * 4.0 / 3.0
    } else if v.ends_with('%') || v.ends_with("vw") || v.ends_with("vh") {
        return None;
    } else {
        n
    })
}

/// Bitta burçak radiusi: uzunlik (CSS px, 0..4000) yoki foiz (manfiy son: 50% → -50.0).
fn radius_val(x: &str, fsize: f32) -> Option<f32> {
    match x.trim().strip_suffix('%') {
        Some(p) => parse_f(p).map(|f| -f.clamp(0.0, 100.0)).map(|f| if f == 0.0 { 0.0 } else { f }),
        None => length(x, fsize).map(|f| f.clamp(0.0, 4000.0)),
    }
}

/// Burçak radiuslari (TL, TR, BR, BL; musbat — piksel, manfiy — foiz) → w×h qutidagi butun
/// piksel radiuslar [gorizontal, vertikal]. Foiz CSS kabi: gorizontal — qutining enidan,
/// vertikal — böyidan (kvadratda 50% — doira, nokvadratda — ellips). Bir tomondagi ikki
/// radius yiğindisi tomondan oşsa, CSS qoidasi böyiça hamma radius bir xil
/// f = min(tomon / yiğindi) koeffitsiyentga kiçraytiriladi (gfx::fit_radii).
pub fn radius_px(r: [f32; 4], w: usize, h: usize) -> crate::gfx::Radii {
    let v = r.map(|x| if x < 0.0 { [-x * w as f32 / 100.0, -x * h as f32 / 100.0] } else { [x, x] });
    crate::gfx::fit_radii(v, w, h)
}

/// border-radius tekşiruvi: 1/2/3/4 qiymatli yozuv, alohida burçak xossalari, foiz va
/// yiğindi tomondan oşganda proporsional kiçraytiriş.
pub fn self_test_radius() -> Result<usize, &'static str> {
    let root = Sty::root();
    let st = |d: &str| compute(&root, &[], &ElRef { tag: "div", ..ElRef::default() }, &[], Some(d)).radius;
    let mut n = 0;
    for (d, want) in [
        ("border-radius: 8px", [8.0, 8.0, 8.0, 8.0]),
        ("border-radius: 10px 4px", [10.0, 4.0, 10.0, 4.0]),
        ("border-radius: 10px 4px 2px", [10.0, 4.0, 2.0, 4.0]),
        ("border-radius: 10px 0 20px 5px", [10.0, 0.0, 20.0, 5.0]),
        ("border-radius: 1em 2px 3px 4px / 9px", [16.0, 2.0, 3.0, 4.0]),
        ("border-radius: 50%", [-50.0, -50.0, -50.0, -50.0]),
        ("border-radius: 120px", [120.0, 120.0, 120.0, 120.0]),
        ("border-radius: 6px; border-top-right-radius: 0; border-bottom-left-radius: 25%", [6.0, 0.0, 6.0, -25.0]),
        ("border-top-left-radius: 12px 30px", [12.0, 0.0, 0.0, 0.0]),
    ] {
        if st(d) != want {
            return Err("border-radius: qiymatlar tahlili xato");
        }
        n += 1;
    }
    for (r, w, h, want) in [
        ([8.0, 8.0, 8.0, 8.0], 100, 50, [[8, 8]; 4]),
        ([-50.0; 4], 64, 64, [[32, 32]; 4]),         // 50% kvadratda — doira
        ([-50.0; 4], 200, 40, [[100, 20]; 4]),       // nokvadratda — ellips (CSS kabi)
        ([-10.0, 0.0, -10.0, 0.0], 200, 100, [[20, 10], [0, 0], [20, 10], [0, 0]]),
        ([200.0; 4], 100, 60, [[30, 30]; 4]),        // yiğindi oşdi: f = 60/400
        ([60.0, 20.0, 0.0, 0.0], 40, 100, [[30, 30], [10, 10], [0, 0], [0, 0]]), // yuqori: f = 40/80
        ([90.0, 0.0, 90.0, 0.0], 100, 100, [[90, 90], [0, 0], [90, 90], [0, 0]]), // qarama-qarşi kiçraymaydi
        ([999.0; 4], 300, 40, [[20, 20]; 4]),        // "tabletka": f = 40/1998
    ] {
        if radius_px(r, w, h) != want {
            return Err("border-radius: piksel / foiz / kiçraytiriş xato");
        }
        n += 1;
    }
    // aniq "padding: 0" — -0.0 (doira avatar uçun maket çekiniş qöşmaydi), boşqalari — oddiy
    let el = ElRef { tag: "div", ..ElRef::default() };
    let pd = |d: &str| compute(&root, &[], &el, &[], Some(d)).pad;
    if !pd("padding: 0").is_sign_negative() || !pd("padding: 0 0").is_sign_negative() || pd("padding: 0 4px").is_sign_negative() || pd("padding: 0 4px") != 4.0
        || !compute(&root, &[], &el, &[], Some("padding: 0 4px")).bx.padv.is_some_and(|v| v == 0.0 && v.is_sign_negative())
        || pd("padding-left: 0").is_sign_negative() || pd("").is_sign_negative() || pd("padding: 6px") != 6.0 {
        return Err("padding: 0 (aniq nol) belgisi xato");
    }
    n += 1;
    Ok(n)
}

/// Bitta e'lonni uslubga qöllaydi. `parent` — ota shrift ölçami.
pub fn apply(s: &mut Sty, prop: &str, val: &str, parent: f32) {
    let mut low = val.to_ascii_lowercase();
    // currentColor — elementning joriy rangi
    if low.contains("currentcolor") {
        let c = alloc::format!("#{:06x}", s.color.unwrap_or(0));
        low = low.replace("currentcolor", &c);
    }
    // min() / max() / clamp() — px qiymatga hisoblanadi
    if low.contains("min(") || low.contains("max(") || low.contains("clamp(") {
        let cwb = if s.cw > 0.0 { s.cw } else { viewport().0 };
        let fs = if prop == "font-size" { parent } else { s.size };
        low = eval_minmax(&low, fs, if prop == "font-size" { parent } else { cwb });
    }
    // Umumiy kalit sözlar: meros olinmaydigan xossalar uçun boşlang'iç qiymat
    if matches!(low.trim(), "inherit" | "initial" | "unset" | "revert" | "revert-layer") {
        match prop {
            "background" | "background-color" | "background-image" => {
                s.bg = None;
                s.grad = None;
                s.bx.bgimg = None;
            }
            "border" | "border-width" => s.bw = 0.0,
            "box-shadow" => s.shadow = None,
            "color" if low.trim() == "initial" => s.color = None,
            _ => {}
        }
        return;
    }
    let low = low;
    // almaştiriş bölgan bölsa — qiymat matni ham yangilanadi (ayrim xossalar `val` ni öqiydi)
    let val: &str = if low.len() != val.len() || !low.eq_ignore_ascii_case(val) { &low } else { val };
    if low.contains("calc(") {
        apply_calc(s, prop, &low, parent);
        return;
    }
    let cwb = if s.cw > 0.0 { s.cw } else { viewport().0 };
    let lenp = |x: &str, fs: f32| -> Option<f32> {
        match x.trim().strip_suffix('%') {
            Some(p) => parse_f(p).map(|f| f * cwb / 100.0),
            None => length(x, fs),
        }
    };
    match prop {
        "color" => {
            if let Some(c) = parse_color(val) {
                s.color = Some(c);
            }
        }
        "background-image" if low.contains("url(") && !low.contains("gradient(") => {
            if let Some(u) = extract_url(val) {
                s.bx.bgimg = Some(BgImg { url: name_hash(&u), size: 0, w: 0.0, pos: 0, rep: true });
            }
        }
        "background-image" => {
            if low.trim() == "none" {
                s.grad = None;
                s.bx.bgimg = None;
            } else if let Some(g) = parse_gradient(&low) {
                s.grad = Some(g);
                s.bg = Some(g.stops[0].0);
            }
        }
        "box-shadow" => s.shadow = parse_shadow(&low),
        "background-color" | "background" => {
            // background: url(a.jpg) center / cover no-repeat #fff
            if prop == "background" && low.contains("url(") {
                if let Some(u) = extract_url(val) {
                    let after = low.split(')').skip(1).collect::<Vec<_>>().join(")");
                    let (pos_part, size_part) = match after.split_once('/') {
                        Some((p, z)) => (p, z),
                        None => (after.as_str(), ""),
                    };
                    let (size, w) = if size_part.is_empty() { (0, 0.0) } else { bg_size(size_part, s.size) };
                    s.bx.bgimg = Some(BgImg { url: name_hash(&u), size, w, pos: bg_pos(pos_part), rep: !after.contains("no-repeat") });
                    if let Some(c) = after.split_whitespace().find_map(parse_color) {
                        s.bg = Some(c);
                    }
                    s.grad = None;
                }
                return;
            }
            if prop == "background" && low.contains("gradient(") {
                // yaroqsiz gradient — e'tiborsiz (fon özgarmaydi)
                if let Some(g) = parse_gradient(&low) {
                    s.grad = Some(g);
                    s.bg = Some(g.stops[0].0);
                }
            } else if low == "none" || low == "transparent" {
                s.bg = None;
                if prop == "background" {
                    s.grad = None;
                }
            } else if let Some((c, a)) = parse_color_a(val).filter(|x| x.1 > 0 && x.1 < 255) {
                // yarim şaffof fon: rang va alfa alohida (quti orqasi körinadi)
                s.bg = Some(c);
                s.bx.bga = a;
                if prop == "background" {
                    s.grad = None;
                }
            } else if let Some(c) = parse_color(val).or_else(|| val.split_whitespace().find_map(parse_color)) {
                s.bg = Some(c);
                s.bx.bga = 0;
                if prop == "background" {
                    s.grad = None;
                }
            }
        }
        "font-size" => {
            if let Some(f) = font_size(val, parent) {
                s.size = f.clamp(6.0, 96.0);
            }
        }
        "font-weight" => s.bold = low == "bold" || low == "bolder" || parse_f(&low).is_some_and(|n| n >= 600.0),
        "font-style" => s.italic = low == "italic" || low == "oblique",
        "font" => {
            s.bold |= low.contains("bold");
            // "bold 30px/1.3 Serif": ölçam (va / dan keyin qator balandligi)
            let unit = |t: &str| t.ends_with("px") || t.ends_with("em") || t.ends_with("pt") || t.ends_with('%');
            if let Some(t) = low.split_whitespace().find(|t| unit(t.split('/').next().unwrap_or(t))) {
                let (sz, lh) = t.split_once('/').unwrap_or((t, ""));
                if let Some(f) = font_size(sz, parent) {
                    s.size = f.clamp(6.0, 96.0);
                }
                if !lh.is_empty() {
                    apply(s, "line-height", lh, parent);
                }
            }
            s.italic |= low.split_whitespace().any(|t| t == "italic" || t == "oblique");
            // oila — ölçamdan keyingi qism: "bold 20px/1.4 'Zamin Serif', serif"
            let toks: Vec<&str> = low.split_whitespace().collect();
            if let Some(k) = toks.iter().position(|t| t.ends_with("px") || t.ends_with("em") || t.ends_with("pt") || t.ends_with('%') || t.contains("px/") || t.contains("em/")) {
                let fam = toks[k + 1..].join(" ");
                if !fam.is_empty() {
                    s.mono = fam.contains("monospace") || fam.contains("courier") || fam.contains("consolas") || fam.contains("menlo");
                    s.fams = parse_families(&fam);
                }
            }
        }
        "text-align" => {
            s.align = match low.as_str() {
                "center" | "-webkit-center" | "-moz-center" => 1,
                "right" | "-webkit-right" => 2,
                "left" | "-webkit-left" => 3,
                "end" => 4,
                "justify" => 5,
                "start" => 0,
                _ => s.align, // inherit / match-parent va h.k. — meros qiymati qoladi
            }
        }
        "direction" => {
            match low.as_str() {
                "rtl" => s.rtl = true,
                "ltr" => s.rtl = false,
                _ => {}
            }
        }
        "display" => {
            s.hidden = low == "none";
            s.flex = match low.as_str() {
                "flex" | "inline-flex" => 1,
                "grid" | "inline-grid" => 3,
                _ => 0,
            };
            s.block = match low.as_str() {
                "block" | "flex" | "grid" | "list-item" | "table" | "flow-root" | "-webkit-box" | "table-row" | "table-caption" | "table-row-group" | "table-header-group" | "table-footer-group" => Some(true),
                "inline-block" | "inline-table" | "inline-flow-root" | "-webkit-inline-box" => Some(true),
                "inline" | "inline-flex" => Some(false),
                _ => s.block,
            };
            s.ib = matches!(low.as_str(), "inline-block" | "inline-table" | "inline-flow-root" | "-webkit-inline-box");
        }
        "visibility" => {
            if matches!(low.as_str(), "hidden" | "collapse") {
                s.invis = true;
            } else if low == "visible" {
                s.invis = false;
            }
        }
        "vertical-align" => {
            s.valign = match low.as_str() {
                "middle" => 1,
                "top" | "text-top" => 2,
                "bottom" | "text-bottom" => 3,
                _ => 0,
            }
        }
        "flex-direction" => {
            if s.flex == 1 && low.starts_with("column") {
                s.flex = 2;
            } else if s.flex == 2 && low.starts_with("row") {
                s.flex = 1;
            }
        }
        "border-collapse" => s.tsp = if low.trim() == "collapse" { 0.0 } else { -1.0 },
        "border-spacing" => {
            if s.tsp != 0.0 {
                if let Some(v) = low.split_whitespace().next().and_then(|x| length(x, s.size)) {
                    s.tsp = v.clamp(0.0, 100.0);
                }
            }
        }
        "gap" | "column-gap" | "grid-gap" | "grid-column-gap" => {
            if let Some(v) = low.split_whitespace().last().and_then(|x| length(x, s.size)) {
                s.gap = v.clamp(0.0, 100.0);
            }
        }
        "grid-template-columns" => {
            // repeat(auto-fill|auto-fit, minmax(200px, 1fr)) — ustunlar soni eni böyiça (maketda)
            if let Some(r) = low.strip_prefix("repeat(").filter(|r| r.starts_with("auto-fill") || r.starts_with("auto-fit")) {
                let inner = r.split_once(',').map(|x| x.1).unwrap_or("");
                let first = inner.trim().trim_start_matches("minmax(").split(',').next().unwrap_or("").trim().trim_end_matches(')');
                s.gmin = length(first, s.size).unwrap_or(200.0).clamp(20.0, 2000.0);
                s.gcols = 1;
                return;
            }
            s.gmin = 0.0;
            // repeat(3, 1fr) yoki "1fr 2fr 1fr" — ustunlar soni
            let n = if let Some(r) = low.strip_prefix("repeat(") {
                r.split(',').next().and_then(|x| x.trim().parse::<u8>().ok()).unwrap_or(2)
            } else {
                low.split_whitespace().count() as u8
            };
            s.gcols = n.clamp(1, 12);
        }
        "justify-content" => {
            s.justify = match low.as_str() {
                "center" => 1,
                "space-between" => 2,
                "space-around" => 4,
                "space-evenly" => 5,
                "flex-end" | "end" | "right" => 3,
                _ => 0,
            }
        }
        "flex" if matches!(low.trim(), "none" | "auto" | "initial") => s.grow = if low.trim() == "auto" { 1.0 } else { 0.0 },
        "flex" | "flex-grow" => {
            let t: Vec<&str> = low.split_whitespace().collect();
            if let Some(f) = t.first().and_then(|x| if x.ends_with("px") || x.ends_with('%') { None } else { parse_f(x) }) {
                s.grow = f.clamp(0.0, 12.0);
            }
            // flex: 0 0 200px — o'smaydigan bola belgilangan enda
            if prop == "flex" && s.grow == 0.0 {
                if let Some(b) = t.iter().rev().find(|x| x.ends_with("px") || x.ends_with('%') || x.ends_with("em")) {
                    s.maxw = match b.strip_suffix('%') {
                        Some(p) => parse_f(p).map(|f| (f, true)),
                        None => length(b, s.size).map(|f| (f, false)),
                    };
                }
            }
        }
        "flex-basis" if low.trim() != "auto" && low.trim() != "content" => {
            if s.grow == 0.0 {
                s.maxw = match low.trim().strip_suffix('%') {
                    Some(p) => parse_f(p).map(|f| (f, true)),
                    None => length(&low, s.size).map(|f| (f, false)),
                };
            }
        }
        "min-width" | "min-inline-size" => s.bx.minw = lenp(&low, s.size).unwrap_or(0.0).clamp(0.0, 4000.0),
        "max-height" | "max-block-size" => s.bx.maxh = if low.trim() == "none" { None } else { lenp(&low, s.size).map(|v| v.clamp(0.0, 20000.0)) },
        "-webkit-line-clamp" | "line-clamp" => s.bx.lclamp = parse_f(&low).map(|v| v.clamp(0.0, 50.0) as u8).unwrap_or(0),
        "columns" | "column-count" => {
            for t in low.split_whitespace() {
                if let Some(n) = t.parse::<u8>().ok().filter(|n| *n >= 1) {
                    s.bx.ccount = n.min(8);
                } else if let Some(w) = length(t, s.size).filter(|w| *w > 0.0) {
                    let cw = if s.cw > 0.0 { s.cw } else { viewport().0 };
                    if s.bx.ccount == 0 {
                        s.bx.ccount = ((cw / w) as u8).clamp(1, 8);
                    }
                }
            }
        }
        "column-width" => {
            if let Some(w) = length(&low, s.size).filter(|w| *w > 0.0) {
                let cw = if s.cw > 0.0 { s.cw } else { viewport().0 };
                s.bx.ccount = ((cw / w) as u8).clamp(1, 8);
            }
        }
        "word-break" => s.wb = low.contains("break-all") || low.contains("break-word"),
        "overflow-wrap" | "word-wrap" => s.wb = low.contains("anywhere") || low.contains("break-word"),
        "list-style-position" => s.lsin = low.trim() == "inside",
        "grid-row" | "grid-row-end" | "grid-row-start" => {
            if let Some(n) = low.split("span").nth(1).and_then(|x| x.split_whitespace().next()).and_then(|x| x.parse::<u8>().ok()) {
                s.bx.rspan = n.min(16);
            } else if let Some((a, b)) = low.split_once('/') {
                if let (Ok(a), Ok(b)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
                    if b > a {
                        s.bx.rspan = (b - a).min(16) as u8;
                    }
                }
            }
        }
        "flex-shrink" | "row-gap" | "justify-self" | "place-self" | "justify-items" | "align-content" | "place-content" | "column-rule" | "column-fill" | "column-span" | "word-spacing" | "hyphens" | "tab-size" | "text-align-last" | "writing-mode" | "text-orientation" | "table-layout" | "caption-side" | "empty-cells" | "object-position" | "contain" | "content-visibility" | "will-change" | "isolation" | "scroll-behavior" | "scroll-snap-type" | "scroll-snap-align" | "scroll-margin" | "scroll-padding" | "overscroll-behavior" | "touch-action" | "user-select" | "-webkit-user-select" | "resize" | "appearance" | "-webkit-appearance" | "accent-color" | "caret-color" | "color-scheme" | "print-color-adjust" | "font-feature-settings" | "font-kerning" | "font-variant-numeric" | "font-optical-sizing" | "text-rendering" | "-webkit-font-smoothing" | "image-rendering" | "shape-outside" | "backface-visibility" | "perspective-origin" | "transform-style" | "transform-origin" | "-webkit-box-orient" | "-webkit-tap-highlight-color" | "speak" | "unicode-bidi" | "quotes" => {}
        "margin" => {
            let p: Vec<&str> = low.split_whitespace().collect();
            let top = p.first().and_then(|x| lenp(x, s.size)).unwrap_or(0.0);
            let bot = p.get(2).or(p.first()).and_then(|x| lenp(x, s.size)).unwrap_or(top);
            s.mt = top.clamp(0.0, 200.0);
            s.mb = bot.clamp(0.0, 200.0);
            let horiz = if p.len() >= 2 { p[1] } else { p.first().copied().unwrap_or("") };
            s.center = horiz == "auto";
            // margin: V H [B [L]] — gorizontal chekinişlar (auto — markazlaş)
            if p.len() >= 2 {
                let r = lenp(p[1], s.size).unwrap_or(0.0);
                let l = p.get(3).and_then(|x| lenp(x, s.size)).unwrap_or(r);
                s.bx.mr = r.clamp(0.0, 600.0);
                s.bx.ml = if p.get(3) == Some(&"auto") { 0.0 } else { l.clamp(0.0, 600.0) };
            }
        }
        "margin-top" => s.mt = lenp(&low, s.size).unwrap_or(0.0).clamp(0.0, 200.0),
        "margin-bottom" => s.mb = lenp(&low, s.size).unwrap_or(0.0).clamp(0.0, 200.0),
        "margin-left" | "margin-right" | "margin-inline" if low == "auto" => s.center = true,
        "padding" if low.split_whitespace().count() >= 2 && !low.contains("calc(") => {
            // padding: V H [B [L]] — vertikal va gorizontal alohida
            let v: Vec<f32> = low.split_whitespace().map(|x| lenp(x, s.size).unwrap_or(0.0).clamp(0.0, 80.0)).collect();
            let (top, right, bottom, left) = match v.len() {
                2 => (v[0], v[1], v[0], v[1]),
                3 => (v[0], v[1], v[2], v[1]),
                _ => (v[0], v[1], v[2], v[3]),
            };
            let h = right.max(left);
            let vv = top.max(bottom);
            s.pad = if h == 0.0 { -0.0 } else { h };
            s.bx.padv = Some(if vv == 0.0 { -0.0 } else { vv });
        }
        "padding-left" | "padding-right" | "padding-inline" | "padding-inline-start" | "padding-inline-end" => {
            if let Some(v) = lenp(low.split_whitespace().next().unwrap_or(""), s.size) {
                if s.bx.padv.is_none() {
                    s.bx.padv = Some(if s.pad > 0.0 { s.pad } else { -0.0 });
                }
                s.pad = s.pad.max(v.clamp(0.0, 80.0));
            }
        }
        "padding-top" | "padding-bottom" | "padding-block" => {
            if let Some(v) = lenp(low.split_whitespace().next().unwrap_or(""), s.size) {
                let cur = s.bx.padv.unwrap_or(if s.pad > 0.0 { s.pad } else { 0.0 });
                s.bx.padv = Some(cur.max(v.clamp(0.0, 80.0)));
            }
        }
        "margin-left" | "margin-right" | "margin-inline-start" | "margin-inline-end" if low != "auto" => {
            if let Some(v) = lenp(low.trim(), s.size) {
                let v = v.clamp(0.0, 600.0);
                if prop.ends_with("left") || prop.ends_with("start") {
                    s.bx.ml = v;
                } else {
                    s.bx.mr = v;
                }
            }
        }
        "background-size" => {
            if let Some(b) = s.bx.bgimg.as_mut() {
                (b.size, b.w) = bg_size(&low, s.size);
            }
        }
        "background-position" => {
            if let Some(b) = s.bx.bgimg.as_mut() {
                b.pos = bg_pos(&low);
            }
        }
        "background-repeat" => {
            if let Some(b) = s.bx.bgimg.as_mut() {
                b.rep = !low.contains("no-repeat");
            }
        }
        "border-style" | "border-left-style" | "border-top-style" | "border-right-style" | "border-bottom-style" => {
            s.bx.bsty = if low.contains("dashed") { 1 } else if low.contains("dotted") { 2 } else { 0 };
            if low.trim() == "none" || low.trim() == "hidden" {
                s.bw = 0.0;
            } else if s.bw == 0.0 && prop == "border-style" {
                s.bw = 3.0;
                s.bc = s.bc.or(Some(0x808080));
            }
        }
        "counter-reset" => s.creset = parse_counter(&low, 0),
        "counter-increment" => s.cinc = parse_counter(&low, 1),
        "grid-column" | "grid-column-end" | "grid-area" => {
            let t = low.trim();
            s.gspan = if let Some(n) = t.split("span").nth(1).and_then(|x| x.trim().split(|c: char| !c.is_ascii_digit()).next()).and_then(|x| x.parse::<u8>().ok()) {
                n.clamp(1, 12)
            } else if t.replace(' ', "").contains("1/-1") {
                255
            } else if let Some((a, b)) = t.split_once('/') {
                match (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
                    (Ok(a), Ok(b)) if b > a => (b - a).clamp(1, 12) as u8,
                    _ => 0,
                }
            } else {
                0
            };
        }
        "padding" => {
            s.bx.padv = None;
            if let Some(v) = low.split_whitespace().next().and_then(|x| lenp(x, s.size)) {
                s.pad = s.pad.max(v.clamp(0.0, 80.0));
            }
            // aniq "padding: 0" (hamma qiymat 0) — -0.0 (arifmetikada 0 ga teng): maket fonli
            // qutiga qöşadigan eng kiçik ichki çekinişni qöşmaydi (masalan, 50% doira avatar)
            if prop == "padding" && s.pad == 0.0 && low.split_whitespace().all(|x| lenp(x, s.size) == Some(0.0)) {
                s.pad = -0.0;
            }
        }
        "border-left" | "border-right" | "border-top" | "border-bottom" | "border-inline-start" | "border-inline-end" | "border-block-start" | "border-block-end" => {
            // Bitta tomon: faqat şu tomon çiziladi (oldin butun çegara bölsa — u saqlanadi)
            let bit = match prop {
                "border-top" | "border-block-start" => 1,
                "border-right" | "border-inline-end" => 2,
                "border-bottom" | "border-block-end" => 4,
                _ => 8,
            };
            let none = low == "none" || low == "0" || low.contains("hidden");
            if none {
                if s.bw > 0.0 {
                    s.bside &= !bit;
                    if s.bside == 0 {
                        s.bw = 0.0;
                        s.bside = 15;
                    }
                }
                return;
            }
            let full = s.bw > 0.0 && s.bside == 15;
            let mut w = None;
            for t in low.split_whitespace() {
                if let Some(c) = parse_color(t) {
                    s.bc = Some(c);
                } else if let Some(x) = length(t, s.size) {
                    w = Some(x.clamp(0.0, 12.0));
                }
            }
            if !full {
                s.bside = if s.bw > 0.0 { s.bside | bit } else { bit };
            }
            s.bw = w.unwrap_or(if s.bw > 0.0 { s.bw } else { 3.0 }).max(if full { s.bw } else { 0.0 });
            if s.bc.is_none() {
                s.bc = Some(0x808080);
            }
        }
        "border-left-color" | "border-right-color" | "border-top-color" | "border-bottom-color" => {
            if let Some(c) = parse_color(&low) {
                s.bc = Some(c);
            }
        }
        "outline" => {
            // outline joylaşuvga ta'sir qilmaydi — quti atrofida (outline-offset masofada) halqa
            let off = s.bx.ol.map(|o| o.2).unwrap_or(0.0);
            if low == "none" || low == "0" {
                s.bx.ol = if off != 0.0 { Some((0.0, 0x101010, off, 0)) } else { None };
                return;
            }
            let (mut w, mut c, mut st) = (3.0f32, s.color.unwrap_or(0x101010), 0u8);
            for t in low.split_whitespace() {
                if let Some(x) = parse_color(t) {
                    c = x;
                } else if let Some(x) = length(t, s.size) {
                    w = x.clamp(0.0, 12.0);
                } else {
                    match t {
                        "thin" => w = 1.0,
                        "medium" => w = 3.0,
                        "thick" => w = 5.0,
                        "dashed" => st = 1,
                        "dotted" => st = 2,
                        "none" | "hidden" => w = 0.0,
                        _ => {}
                    }
                }
            }
            s.bx.ol = Some((w, c, off, st));
        }
        "outline-width" | "outline-color" | "outline-style" | "outline-offset" => {
            let mut o = s.bx.ol.unwrap_or((0.0, s.color.unwrap_or(0x101010), 0.0, 0));
            let t = low.trim();
            match prop {
                "outline-width" => o.0 = match t { "thin" => 1.0, "medium" => 3.0, "thick" => 5.0, _ => length(t, s.size).unwrap_or(o.0).clamp(0.0, 12.0) },
                "outline-color" => o.1 = parse_color(t).unwrap_or(o.1),
                "outline-offset" => o.2 = length(t, s.size).unwrap_or(0.0).clamp(-40.0, 40.0),
                _ => match t {
                    "none" | "hidden" => o.0 = 0.0,
                    _ => {
                        o.3 = match t { "dashed" => 1, "dotted" => 2, _ => 0 };
                        if o.0 == 0.0 {
                            o.0 = 3.0;
                        }
                    }
                },
            }
            s.bx.ol = Some(o);
        }
        "backdrop-filter" | "-webkit-backdrop-filter" => {
            s.bx.bdf = low.find("blur(").and_then(|i| {
                let r = &low[i + 5..];
                length(r[..r.find(')').unwrap_or(r.len())].trim(), s.size)
            }).unwrap_or(0.0).clamp(0.0, 40.0);
        }
        "mix-blend-mode" | "background-blend-mode" => {
            s.bx.blend = match low.trim() {
                "multiply" => BL_MULTIPLY,
                "screen" => BL_SCREEN,
                "overlay" | "hard-light" | "soft-light" => BL_OVERLAY,
                "darken" | "color-burn" => BL_DARKEN,
                "lighten" | "color-dodge" | "plus-lighter" => BL_LIGHTEN,
                "difference" => BL_DIFFERENCE,
                "exclusion" => BL_EXCLUSION,
                _ => 0,
            };
        }
        "background-clip" | "-webkit-background-clip" => s.bx.clipt = low.split(',').any(|t| t.trim() == "text"),
        "-webkit-text-fill-color" => {
            if let Some(c) = parse_color(&low).filter(|_| !low.contains("transparent")) {
                s.color = Some(c);
            }
        }
        "pointer-events" => s.nptr = low.trim() == "none",
        "cursor" | "text-decoration-thickness" | "text-underline-offset" | "text-underline-position" | "text-decoration-skip-ink" | "-webkit-text-stroke" | "-webkit-text-stroke-width" | "-webkit-text-stroke-color" => {}
        "perspective" => s.bx.pchild = length(&low, s.size).unwrap_or(0.0).max(0.0),
        "filter" => {
            let (f, sh) = parse_filter(&low, s.size);
            s.filt = f;
            if let (Some(sh), None) = (sh, s.shadow) {
                s.shadow = Some(sh);
            }
        }
        "clip-path" => {
            // circle()/ellipse() — doira (radius 50%); inset(… round R) — burçak radiusi
            let t = low.trim();
            if t.starts_with("circle(") || t.starts_with("ellipse(") {
                s.radius = [-50.0; 4];
                if s.pad == 0.0 {
                    s.pad = -0.0; // fonli quti eng kiçik ichki çekinişsiz — doira tekis qoladi
                }
            } else if let Some(r) = t.strip_prefix("inset(").and_then(|x| x.split("round").nth(1)) {
                if let Some(v) = radius_val(r.trim().trim_end_matches(')').split_whitespace().next().unwrap_or(""), s.size) {
                    s.radius = [v; 4];
                }
            }
        }
        "font-family" => {
            let f = low.as_str();
            s.mono = f.contains("monospace") || f.contains("mono") || f.contains("courier") || f.contains("consolas") || f.contains("menlo") || f.contains("monaco");
            s.fams = parse_families(f);
        }
        "font-variant" | "font-variant-caps" => {
            if low.contains("small-caps") {
                s.tt = 1;
                s.size = (s.size * 0.85).max(6.0);
            }
        }
        "text-indent" => {
            if let Some(v) = lenp(low.split_whitespace().next().unwrap_or(""), s.size) {
                s.tind = v.clamp(-200.0, 400.0);
            }
        }
        "order" => {
            if let Ok(v) = low.trim().parse::<i32>() {
                s.ord = v.clamp(-999, 999) as i16;
            }
        }
        "align-self" => {
            s.aself = match low.trim() {
                "center" => 1,
                "flex-end" | "end" | "self-end" => 2,
                "flex-start" | "start" | "self-start" => 3,
                _ => 0,
            }
        }
        "border" => {
            s.bside = 15;
            s.bx.bsty = if low.contains("dashed") { 1 } else if low.contains("dotted") { 2 } else { 0 };
            if low == "none" || low == "0" {
                s.bw = 0.0;
            } else {
                for t in low.split_whitespace() {
                    if let Some(c) = parse_color(t) {
                        s.bc = Some(c);
                    } else if let Some(w) = length(t, s.size) {
                        s.bw = w.clamp(0.0, 12.0);
                    } else if t == "solid" || t == "dashed" || t == "dotted" || t == "double" {
                        if s.bw == 0.0 {
                            s.bw = 1.0;
                        }
                    }
                }
                if s.bw > 0.0 && s.bc.is_none() {
                    s.bc = Some(0x808080);
                }
            }
        }
        "border-width" => s.bw = length(&low, s.size).unwrap_or(1.0).clamp(0.0, 12.0),
        "border-color" => s.bc = parse_color(val),
        "border-radius" => {
            // 1–4 qiymat (TL TR BR BL tartibida, CSS kabi); "/" dan keyingi (elliptik
            // vertikal) qism e'tiborga olinmaydi — burçaklar doiraviy çiziladi
            let h = low.split('/').next().unwrap_or("");
            let v: Vec<f32> = h.split_whitespace().map(|x| radius_val(x, s.size).unwrap_or(0.0)).take(4).collect();
            s.radius = match v.len() {
                0 => [0.0; 4],
                1 => [v[0]; 4],
                2 => [v[0], v[1], v[0], v[1]],
                3 => [v[0], v[1], v[2], v[1]],
                _ => [v[0], v[1], v[2], v[3]],
            };
        }
        "border-top-left-radius" | "border-top-right-radius" | "border-bottom-right-radius" | "border-bottom-left-radius" => {
            let i = match prop {
                "border-top-left-radius" => 0,
                "border-top-right-radius" => 1,
                "border-bottom-right-radius" => 2,
                _ => 3,
            };
            s.radius[i] = low.split(|c: char| c.is_whitespace() || c == '/').find(|x| !x.is_empty()).and_then(|x| radius_val(x, s.size)).unwrap_or(0.0);
        }
        "width" | "max-width" => {
            if let Some(p) = low.strip_suffix('%') {
                if let Some(f) = parse_f(p) {
                    s.maxw = Some((f.clamp(1.0, 100.0), true));
                    s.wpx = 0.0;
                }
            } else if let Some(px) = length(&low, s.size).filter(|v| *v > 0.0) {
                s.maxw = Some((px, false));
                s.wpx = 0.0;
            }
        }
        "height" | "min-height" => {
            let v = if let Some(p) = low.strip_suffix('%') {
                parse_f(p).map(|f| (f.clamp(0.0, 1000.0), true))
            } else if let Some(p) = low.strip_suffix("vh") {
                parse_f(p).map(|f| (f.clamp(0.0, 1000.0), true))
            } else {
                length(&low, s.size).map(|px| (px.clamp(0.0, 20000.0), false))
            };
            // auto / none / yaroqsiz — belgilanmagan
            let v = v.filter(|x| x.0 > 0.0);
            if prop == "height" {
                s.h = v;
            } else {
                s.minh = v;
            }
        }
        "line-height" => {
            if low == "normal" || low == "initial" {
                s.lh = 0.0;
            } else if let Some(f) = Some(low.as_str()).filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).and_then(parse_f).filter(|f| *f > 0.0) {
                s.lh = f.clamp(0.3, 10.0); // raqam — bolalar ham kö'paytuvçini oladi
            } else if let Some(f) = low.strip_suffix('%').and_then(parse_f).filter(|f| *f > 0.0) {
                s.lh = -(s.size * f / 100.0).clamp(1.0, 1000.0);
            } else if let Some(px) = length(&low, s.size).filter(|v| *v > 0.0) {
                s.lh = -px.clamp(1.0, 1000.0);
            }
        }
        "text-transform" => {
            s.tt = match low.as_str() {
                "uppercase" => 1,
                "lowercase" => 2,
                "capitalize" => 3,
                "none" => 0,
                _ => s.tt,
            }
        }
        "position" => {
            s.sticky = low.trim().ends_with("sticky");
            s.pos = match low.as_str() {
                "relative" => 1,
                "absolute" => 2,
                "fixed" => 3,
                _ => 0,
            }
        }
        "top" | "right" | "bottom" | "left" | "inset" => {
            let v = if low == "auto" { None } else { low.split_whitespace().next().and_then(|x| length(x, s.size)).map(|v| v.clamp(-4000.0, 4000.0)) };
            match prop {
                "top" => s.ins[0] = v,
                "right" => s.ins[1] = v,
                "bottom" => s.ins[2] = v,
                "left" => s.ins[3] = v,
                _ => s.ins = [v; 4],
            }
        }
        "letter-spacing" => {
            if low == "normal" || low == "initial" {
                s.ls = 0.0;
            } else if let Some(v) = length(&low, s.size) {
                s.ls = v.clamp(-20.0, 50.0);
            }
        }
        "z-index" => {
            if low == "auto" {
                s.z = None;
            } else if let Ok(v) = low.parse::<i32>() {
                s.z = Some(v.clamp(-9999, 9999) as i16);
            }
        }
        "box-sizing" => match low.as_str() {
            "border-box" => s.bbox = true,
            "content-box" => s.bbox = false,
            _ => {}
        },
        "list-style-type" => {
            if let Some(t) = list_style(&low) {
                s.lst = t;
            }
        }
        "list-style" => {
            // qisqa yozuv: tur, joylaşuv, rasm — faqat turni olamiz ("none" — belgisiz)
            s.lsin = low.split_whitespace().any(|t| t == "inside");
            if let Some(t) = low.split_whitespace().find_map(list_style) {
                s.lst = t;
            }
        }
        "float" => {
            s.float = match low.as_str() {
                "left" | "inline-start" => 1,
                "right" | "inline-end" => 2,
                _ => 0,
            }
        }
        "clear" => {
            s.clear = match low.as_str() {
                "left" | "inline-start" => 1,
                "right" | "inline-end" => 2,
                "both" => 3,
                _ => 0,
            }
        }
        "overflow" | "overflow-x" | "overflow-y" => {
            // overflow: hidden auto — ikki qiymatdan birortasi visible emas bölsa qirqiladi
            s.ovf = if low.split_whitespace().any(|t| matches!(t, "hidden" | "auto" | "scroll" | "clip" | "overlay")) {
                1
            } else if low.split_whitespace().all(|t| t == "visible") && !low.is_empty() {
                0
            } else {
                s.ovf
            };
        }
        "white-space" | "white-space-collapse" | "text-wrap" | "text-wrap-mode" => {
            s.ws = match (prop, low.trim()) {
                ("text-wrap" | "text-wrap-mode", "nowrap") => 1,
                ("text-wrap" | "text-wrap-mode", "wrap") => if s.ws == 1 { 0 } else { s.ws },
                (_, "normal") => 0,
                (_, "nowrap") => 1,
                (_, "pre") => 2,
                (_, "pre-wrap" | "break-spaces" | "preserve") => 3,
                (_, "pre-line" | "preserve-breaks") => 4,
                _ => s.ws,
            }
        }
        "text-overflow" => s.ellip = low.contains("ellipsis") || low.contains('…'),
        "opacity" => {
            let v = if let Some(p) = low.trim().strip_suffix('%') { parse_f(p).map(|f| f / 100.0) } else { parse_f(low.trim()) };
            if let Some(v) = v {
                s.opacity = v.clamp(0.0, 1.0);
            }
        }
        "text-decoration" | "text-decoration-line" | "text-decoration-style" | "text-decoration-color" => {
            let mut d = s.tdeco;
            let mut line = false;
            for t in low.split_whitespace() {
                match t {
                    "solid" => d &= !(7 << 25),
                    "double" => d = (d & !(7 << 25)) | 1 << 25,
                    "dotted" => d = (d & !(7 << 25)) | 2 << 25,
                    "dashed" => d = (d & !(7 << 25)) | 3 << 25,
                    "wavy" => d = (d & !(7 << 25)) | 4 << 25,
                    "underline" | "overline" | "line-through" | "none" | "blink" => line = true,
                    _ => {
                        if let Some(c) = parse_color(t) {
                            d = (d & !0x1ff_ffff) | (c & 0xff_ffff) | TD_COL;
                        }
                    }
                }
            }
            if line || prop == "text-decoration-line" {
                s.underline = Some(low.contains("underline"));
                s.strike = low.contains("line-through");
                d = if low.contains("overline") { d | TD_OVER } else { d & !TD_OVER };
            }
            if prop == "text-decoration" && !low.split_whitespace().any(|t| parse_color(t).is_some()) {
                d &= !(0x1ff_ffff);
            }
            s.tdeco = d;
        }
        "text-shadow" => {
            s.tsh = parse_shadow(&low).map(|sh| (sh.dx, sh.dy, sh.color));
        }
        "transform" => s.tf = parse_transform(&low, s.size),
        "translate" | "scale" | "rotate" => {
            // Alohida xossalar (CSS Transforms 2): "translate: 10px 20px", "scale: 1.2", "rotate: 45deg"
            if low.trim() == "none" {
                s.tf = None;
            } else {
                let args = low.split_whitespace().collect::<Vec<_>>().join(",");
                if let Some(t) = parse_transform(&alloc::format!("{}({})", prop, args), s.size) {
                    let mut c = s.tf.unwrap_or(Tf::ID);
                    match prop {
                        "translate" => (c.tx, c.ty, c.txp, c.typ) = (t.tx, t.ty, t.txp, t.typ),
                        "scale" => (c.sx, c.sy) = (t.sx, t.sy),
                        _ => c.rot = t.rot,
                    }
                    s.tf = Some(c);
                }
            }
        }
        "transition" => s.tr = parse_transition(&low),
        "transition-duration" | "transition-delay" | "transition-timing-function" | "transition-property" => {
            let mut t = s.tr.unwrap_or(Trans { dur: 0, delay: 0, ease: EASE, props: TP_ALL });
            let first = low.split(',').next().unwrap_or("").trim();
            match prop {
                "transition-duration" => t.dur = parse_time(first).unwrap_or(0.0).max(0.0) as u32,
                "transition-delay" => t.delay = parse_time(first).unwrap_or(0.0).max(0.0) as u32,
                "transition-timing-function" => t.ease = parse_ease(first).unwrap_or(EASE),
                _ => t.props = low.split(',').map(trans_prop).fold(0, |a, b| a | b),
            }
            s.tr = Some(t);
        }
        "animation" => s.an = parse_animation(val),
        "animation-name" | "animation-duration" | "animation-delay" | "animation-iteration-count" | "animation-direction" | "animation-fill-mode" | "animation-timing-function" | "animation-play-state" => {
            let first = low.split(',').next().unwrap_or("").trim();
            if prop == "animation-name" && (first == "none" || first.is_empty()) {
                s.an = None;
                return;
            }
            let mut a = s.an.unwrap_or(Anim { name: 0, dur: 0, delay: 0, iter: 1.0, dir: 0, fill: 0, ease: EASE, paused: false });
            match prop {
                "animation-name" => a.name = name_hash(val.split(',').next().unwrap_or("")),
                "animation-duration" => a.dur = parse_time(first).unwrap_or(0.0).max(0.0) as u32,
                "animation-delay" => a.delay = parse_time(first).unwrap_or(0.0) as i32,
                "animation-iteration-count" => a.iter = if first == "infinite" { f32::INFINITY } else { parse_f(first).unwrap_or(1.0).max(0.0) },
                "animation-direction" => {
                    a.dir = match first {
                        "reverse" => 1,
                        "alternate" => 2,
                        "alternate-reverse" => 3,
                        _ => 0,
                    }
                }
                "animation-fill-mode" => {
                    a.fill = match first {
                        "forwards" => 2,
                        "backwards" => 1,
                        "both" => 3,
                        _ => 0,
                    }
                }
                "animation-play-state" => a.paused = first == "paused",
                _ => a.ease = parse_ease(first).unwrap_or(EASE),
            }
            s.an = Some(a);
        }
        "flex-wrap" => s.fwrap = low.trim().starts_with("wrap"),
        "flex-flow" => {
            for t in low.split_whitespace() {
                match t {
                    "row" | "row-reverse" if s.flex == 2 => s.flex = 1,
                    "column" | "column-reverse" if s.flex == 1 => s.flex = 2,
                    "wrap" | "wrap-reverse" => s.fwrap = true,
                    "nowrap" => s.fwrap = false,
                    _ => {}
                }
            }
        }
        "align-items" | "place-items" => {
            s.aitems = match low.split_whitespace().next().unwrap_or("") {
                "center" => 1,
                "flex-end" | "end" | "self-end" => 2,
                _ => 0,
            }
        }
        "aspect-ratio" => {
            let v = low.trim().trim_start_matches("auto").trim();
            s.ar = match v.split_once('/') {
                Some((a, b)) => match (parse_f(a.trim()), parse_f(b.trim())) {
                    (Some(a), Some(b)) if a > 0.0 && b > 0.0 => a / b,
                    _ => 0.0,
                },
                None => parse_f(v).filter(|f| *f > 0.0).unwrap_or(0.0),
            };
        }
        "object-fit" => {
            s.ofit = match low.trim() {
                "contain" => 1,
                "cover" => 2,
                "none" => 3,
                "scale-down" => 4,
                _ => 0,
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// calc() va maxsus xossalar (--nom / var())
// ---------------------------------------------------------------------------

/// calc() natijasi: `px + pct%` (foiz — konteyner eniga nisbatan) yoki toza raqam (`num`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Calc {
    pub px: f32,
    pub pct: f32,
    pub num: bool,
}

struct CalcP<'a> {
    b: &'a [u8],
    i: usize,
    fs: f32,
}

impl CalcP<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&self) -> u8 {
        self.b.get(self.i).copied().unwrap_or(0)
    }
    fn expr(&mut self, d: u8) -> Option<Calc> {
        if d > 16 {
            return None;
        }
        let mut a = self.term(d)?;
        loop {
            self.ws();
            let op = self.peek();
            if op != b'+' && op != b'-' {
                return Some(a);
            }
            self.i += 1;
            let t = self.term(d)?;
            if t.num != a.num {
                return None; // raqam va uzunlik qöşilmaydi
            }
            let k = if op == b'-' { -1.0 } else { 1.0 };
            a.px += k * t.px;
            a.pct += k * t.pct;
        }
    }
    fn term(&mut self, d: u8) -> Option<Calc> {
        let mut a = self.factor(d)?;
        loop {
            self.ws();
            match self.peek() {
                b'*' => {
                    self.i += 1;
                    let t = self.factor(d)?;
                    let (n, mut v) = if a.num { (a.px, t) } else if t.num { (t.px, a) } else { return None };
                    v.px *= n;
                    v.pct *= n;
                    a = v;
                }
                b'/' => {
                    self.i += 1;
                    let t = self.factor(d)?;
                    if !t.num || t.px == 0.0 {
                        return None; // faqat noldan farqli raqamga bölinadi
                    }
                    a.px /= t.px;
                    a.pct /= t.px;
                }
                _ => return Some(a),
            }
        }
    }
    fn factor(&mut self, d: u8) -> Option<Calc> {
        self.ws();
        let rest = &self.b[self.i..];
        if rest.first() == Some(&b'(') || rest.starts_with(b"calc(") {
            self.i += if rest[0] == b'(' { 1 } else { 5 };
            let v = self.expr(d + 1)?;
            self.ws();
            if self.peek() != b')' {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        match self.peek() {
            b'-' | b'+' => {
                let neg = self.peek() == b'-';
                self.i += 1;
                let mut v = self.factor(d + 1)?;
                if neg {
                    v.px = -v.px;
                    v.pct = -v.pct;
                }
                return Some(v);
            }
            _ => {}
        }
        // raqam
        let st = self.i;
        while self.i < self.b.len() && (self.b[self.i].is_ascii_digit() || self.b[self.i] == b'.') {
            self.i += 1;
        }
        if self.i == st {
            return None;
        }
        let n = parse_f(core::str::from_utf8(&self.b[st..self.i]).ok()?)?;
        // birlik
        let us = self.i;
        while self.i < self.b.len() && (self.b[self.i].is_ascii_alphabetic() || self.b[self.i] == b'%') {
            self.i += 1;
        }
        let (vw, vh) = viewport();
        let l = |px: f32| Some(Calc { px, pct: 0.0, num: false });
        match &self.b[us..self.i] {
            b"" => Some(Calc { px: n, pct: 0.0, num: true }),
            b"px" => l(n),
            b"em" => l(n * self.fs),
            b"rem" => l(n * 16.0),
            b"pt" => l(n * 4.0 / 3.0),
            b"vw" => l(n * vw / 100.0),
            b"vh" => l(n * vh / 100.0),
            b"%" => Some(Calc { px: 0.0, pct: n, num: false }),
            _ => None,
        }
    }
}

/// `calc(...)` ifodasini hisoblaydi (`fs` — em uçun shrift ölçami). Noto'g'ri ifoda — None.
pub fn calc(v: &str, fs: f32) -> Option<Calc> {
    let low = v.trim().to_ascii_lowercase();
    if !low.starts_with("calc(") {
        return None;
    }
    let mut p = CalcP { b: low.as_bytes(), i: 0, fs };
    let r = p.factor(0)?;
    p.ws();
    if p.i != p.b.len() || !r.px.is_finite() || !r.pct.is_finite() {
        return None;
    }
    Some(r)
}

/// Qavs mosini topadi: `s[open]` — '(' ; qaytaradi — mos ')' indeksi.
fn close_paren(s: &str, open: usize) -> Option<usize> {
    let mut d = 0i32;
    for (i, c) in s.bytes().enumerate().skip(open) {
        match c {
            b'(' => d += 1,
            b')' => {
                d -= 1;
                if d == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Qiymat içidagi har bir calc(...) ni hisoblangan sonli qiymatga almaştiradi
/// (foiz `base` ga nisbatan). Biror ifoda noto'g'ri bölsa — None.
pub fn subst_calc(v: &str, fs: f32, base: f32) -> Option<String> {
    let mut out = String::new();
    let mut rest = v;
    while let Some(k) = rest.find("calc(") {
        let e = close_paren(rest, k + 4)?;
        let c = calc(&rest[k..=e], fs)?;
        out.push_str(&rest[..k]);
        let n = c.px + c.pct * base / 100.0;
        out.push_str(&if c.num { alloc::format!("{}", n) } else { alloc::format!("{}px", n) });
        rest = &rest[e + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// calc() li e'lon: width / max-width — (foiz, px) juftligi maket bosqiçida yeçiladi;
/// font-size — ota shriftga nisbatan; qolganlari — sonli qiymatga almaştirilib qöllanadi.
fn apply_calc(s: &mut Sty, prop: &str, low: &str, parent: f32) {
    let t = low.trim();
    let whole = t.starts_with("calc(") && close_paren(t, 4) == Some(t.len() - 1);
    match prop {
        "width" | "max-width" if whole => {
            if let Some(c) = calc(t, s.size).filter(|c| !c.num) {
                if c.pct != 0.0 {
                    s.maxw = Some((c.pct.clamp(0.1, 1000.0), true));
                    s.wpx = c.px;
                } else if c.px > 0.0 {
                    s.maxw = Some((c.px, false));
                    s.wpx = 0.0;
                }
            }
        }
        "font-size" if whole => {
            if let Some(c) = calc(t, parent).filter(|c| !c.num) {
                s.size = (c.px + c.pct * parent / 100.0).clamp(6.0, 96.0);
            }
        }
        _ => {
            let base = match prop {
                "height" | "min-height" | "top" | "bottom" => viewport().1,
                "line-height" => s.size,
                _ if s.cw > 0.0 => s.cw,
                _ => viewport().0,
            };
            if let Some(v) = subst_calc(low, s.size, base) {
                apply(s, prop, &v, parent);
            }
        }
    }
}

/// Foizli kenglik (`maxw`) + calc() px bölagi → CSS px (`base` — konteyner eni).
pub fn resolve_w(w: (f32, bool), wpx: f32, base: f32) -> f32 {
    if w.1 { base * w.0 / 100.0 + wpx } else { w.0 }
}

/// Maxsus xossalar (`--nom: qiymat`) — elementda saqlanadi va bolalarga meros bo'ladi.
/// Qiymatlar içidagi var() lar e'lon qilingan elementda yeçilgan holda saqlanadi.
pub type Vars = alloc::rc::Rc<Vec<(String, String)>>;

/// Böş o'zgaruvçilar tóplami (ildiz).
pub fn no_vars() -> Vars {
    alloc::rc::Rc::new(Vec::new())
}

/// var() ichma-ichligi çegarasi (sikl — `--a: var(--b); --b: var(--a)` — şu yerda töxtaydi).
const VAR_DEPTH: u8 = 8;

/// Qiymat içidagi var(--nom[, zaxira]) larni almaştiradi. Topilmasa va zaxira yöq bölsa,
/// yoki sikl / ichma-ichlik çegarasi oşsa — None (xossa e'tiborsiz qoladi).
pub fn subst_var(v: &str, vars: &[(String, String)], depth: u8) -> Option<String> {
    if depth > VAR_DEPTH {
        return None;
    }
    let mut out = String::new();
    let mut rest = v;
    loop {
        let Some(k) = rest.find("var(").or_else(|| rest.find("VAR(")) else { break };
        let e = close_paren(rest, k + 3)?;
        let inner = &rest[k + 4..e];
        // birinçi yuqori darajadagi vergul — nom va zaxira qiymat orasida
        let mut d = 0i32;
        let comma = inner.bytes().position(|c| {
            match c {
                b'(' => d += 1,
                b')' => d -= 1,
                _ => {}
            }
            c == b',' && d == 0
        });
        let (name, fb) = match comma {
            Some(i) => (inner[..i].trim(), Some(inner[i + 1..].trim())),
            None => (inner.trim(), None),
        };
        let name = name.to_ascii_lowercase();
        if !name.starts_with("--") {
            return None;
        }
        let val = match vars.iter().rev().find(|(n, _)| *n == name) {
            Some((_, x)) => subst_var(x, vars, depth + 1)?,
            None => subst_var(fb?, vars, depth + 1)?,
        };
        out.push_str(&rest[..k]);
        out.push_str(&val);
        rest = &rest[e + 1..];
    }
    out.push_str(rest);
    Some(out)
}

/// Elementning yangi maxsus xossalari (tartib böyiça, oxirgisi ustun) → meros bölgan tóplam bilan birlaşma.
fn merge_vars(pvars: &Vars, new: Vec<(String, String)>) -> Vars {
    if new.is_empty() {
        return pvars.clone();
    }
    let mut m: Vec<(String, String)> = (**pvars).clone();
    let mut keys: Vec<String> = Vec::new();
    for (k, v) in new {
        match m.iter_mut().find(|(n, _)| *n == k) {
            Some(x) => x.1 = v,
            None => m.push((k.clone(), v)),
        }
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    // şu elementda e'lon qilinganlarni yeçamiz (bir-biriga va otadan kelganlarga tayanişi mumkin)
    let res: Vec<(String, Option<String>)> = keys
        .into_iter()
        .map(|k| {
            let raw = m.iter().find(|(n, _)| *n == k).map(|x| x.1.clone()).unwrap_or_default();
            let r = if raw.contains("var(") || raw.contains("VAR(") { subst_var(&raw, &m, 0) } else { Some(raw) };
            (k, r)
        })
        .collect();
    for (k, r) in res {
        match r {
            Some(v) => {
                if let Some(x) = m.iter_mut().find(|(n, _)| *n == k) {
                    x.1 = v;
                }
            }
            None => m.retain(|(n, _)| *n != k), // yaroqsiz (sikl) — e'lon qilinmagandek
        }
    }
    alloc::rc::Rc::new(m)
}

/// Blok uçun yakuniy tekislaş: 0 — çap, 1 — markaz, 2 — öng, 3 — justify
/// (start/end yönalişga — `direction` / `dir` ga qarab aniqlanadi).
pub fn resolve_align(align: u8, rtl: bool) -> u8 {
    match (align, rtl) {
        (1, _) => 1,
        (2, _) => 2,
        (3, _) => 0,
        (5, _) => 3,
        (4, false) | (0, true) => 2,
        _ => 0,
    }
}

/// Uslublar jadvali va inline uslubdan elementning hisoblangan uslubi.
pub fn compute(parent: &Sty, rules: &[Rule], el: &ElRef, ancestors: &[ElRef], inline: Option<&str>) -> Sty {
    compute_v(parent, &no_vars(), rules, el, ancestors, inline).0
}

/// `compute` + maxsus xossalar: ota o'zgaruvçilaridan (`pvars`) meros oladi, öz `--nom` larini
/// qöşadi va var() larni qiymat qöllanişidan oldin almaştiradi. Qaytaradi: uslub va bolalar uçun tóplam.
pub fn compute_v(parent: &Sty, pvars: &Vars, rules: &[Rule], el: &ElRef, ancestors: &[ElRef], inline: Option<&str>) -> (Sty, Vars) {
    let (s, vars, _) = cascade(parent, pvars, rules, el, ancestors, inline, 0);
    (s, vars)
}

/// `::before` / `::after` (`which` — PE_BEFORE / PE_AFTER) uslubi va `content` matni.
/// `el_sty` — elementning öz hisoblangan uslubi (psevdo-element undan meros oladi).
/// None — qoida yöq yoki `content` yöq / `none` / `normal` (psevdo-element yaratilmaydi).
pub fn compute_pseudo(el_sty: &Sty, pvars: &Vars, rules: &[Rule], el: &ElRef, ancestors: &[ElRef], which: u8) -> Option<(Sty, String)> {
    let (s, _, content) = cascade(el_sty, pvars, rules, el, ancestors, None, which);
    let text = parse_content(&content?, el.attrs)?;
    Some((s, text))
}

/// Qoidalarda `::before` / `::after` bormi (yöq bölsa psevdo-element hisoblanmaydi).
pub fn has_pseudo(rules: &[Rule]) -> bool {
    rules.iter().any(|r| r.sel.iter().any(|ch| ch.last().is_some_and(|c| c.pe != 0)))
}

/// `content` qiymati → matn: "…" / '…' (\" , \\ , \A — yangi qator, \201C — hex), attr(nom),
/// open-quote / close-quote (“ ”), counter() — böş. `none` / `normal` — None.
pub fn parse_content(v: &str, attrs: &[(String, String)]) -> Option<String> {
    let v = v.trim();
    if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("normal") || v.is_empty() {
        return None;
    }
    let mut out = String::new();
    let c: Vec<char> = v.chars().collect();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch == '"' || ch == '\'' {
            i += 1;
            while i < c.len() && c[i] != ch {
                if c[i] == '\\' && i + 1 < c.len() {
                    i += 1;
                    let mut hex = String::new();
                    while i < c.len() && hex.len() < 6 && c[i].is_ascii_hexdigit() {
                        hex.push(c[i]);
                        i += 1;
                    }
                    if hex.is_empty() {
                        out.push(c[i]);
                        i += 1;
                    } else {
                        let code = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('\u{fffd}');
                        out.push(code);
                        if i < c.len() && c[i] == ' ' {
                            i += 1; // hex escape dan keyingi bitta bo'şliq — ajratgiç
                        }
                    }
                } else {
                    out.push(c[i]);
                    i += 1;
                }
            }
            i += 1; // yopuvçi qöştirnoq
        } else {
            // funksiya yoki kalit söz
            let start = i;
            while i < c.len() && !c[i].is_whitespace() && c[i] != '(' {
                i += 1;
            }
            let name: String = c[start..i].iter().collect::<String>().to_ascii_lowercase();
            let mut arg = String::new();
            if i < c.len() && c[i] == '(' {
                i += 1;
                while i < c.len() && c[i] != ')' {
                    arg.push(c[i]);
                    i += 1;
                }
                i += 1;
            }
            match name.as_str() {
                "attr" => {
                    let a = arg.trim().to_ascii_lowercase();
                    if let Some((_, val)) = attrs.iter().find(|(k, _)| *k == a) {
                        out.push_str(val);
                    }
                }
                "open-quote" => out.push('“'),
                "close-quote" => out.push('”'),
                "none" | "normal" => return None,
                "counter" | "counters" => {
                    // counter(nom, uslub) / counters(nom, ajratgiç, uslub) — joy belgisi
                    let parts: Vec<&str> = arg.split(',').collect();
                    let st = parts.get(if name == "counters" { 2 } else { 1 }).map(|x| counter_style(x)).unwrap_or('1');
                    out.push_str(&counter_mark(parts[0].trim(), st));
                }
                _ => {} // url(), no-open-quote …
            }
        }
    }
    Some(out)
}

/// Kaskad: `pe` — 0 (elementning özi, psevdo-element qoidalari taşlanadi) yoki PE_BEFORE / PE_AFTER
/// (faqat şunday qoidalar). Qaytaradi: uslub, özgaruvçilar va oxirgi `content` qiymati.
#[allow(clippy::too_many_arguments)]
fn cascade(parent: &Sty, pvars: &Vars, rules: &[Rule], el: &ElRef, ancestors: &[ElRef], inline: Option<&str>, pe: u8) -> (Sty, Vars, Option<String>) {
    let mut s = parent.inherit();
    let inl = inline.map(parse_decls).unwrap_or_default();
    let mut decls: Vec<(&str, &str)> = Vec::new();
    // Kaskad: brauzer uslublari, keyin muallif qoidalari specificity böyiça (teng bölsa — manba tartibi)
    let mut hits: Vec<(bool, u16, u32, usize)> = Vec::new();
    for (ri, r) in rules.iter().enumerate() {
        if !media_ok_in(&r.media, parent.cw) {
            continue;
        }
        let sel = r.sel.iter().filter(|ch| ch.last().map_or(0, |c| c.pe) == pe);
        if let Some(sp) = sel.filter(|ch| matches(ch, el, ancestors)).map(|ch| specificity(ch)).max() {
            hits.push((!r.ua, r.layer, sp, ri));
        }
    }
    if pe != 0 && hits.is_empty() {
        return (s, pvars.clone(), None);
    }
    hits.sort_by_key(|h| (h.0, h.1, h.2));
    for &(_, _, _, ri) in &hits {
        decls.extend(rules[ri].decls.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    }
    decls.extend(inl.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let custom: Vec<(String, String)> = decls.iter().filter(|(k, _)| k.starts_with("--")).map(|(k, v)| (String::from(*k), String::from(*v))).collect();
    let vars = merge_vars(pvars, custom);
    let mut content: Option<String> = None;
    for (k, v) in decls {
        if k.starts_with("--") {
            continue;
        }
        if k == "content" {
            content = if v.contains("var(") { subst_var(v, &vars, 0) } else { Some(String::from(v)) };
            continue;
        }
        if v.contains("var(") || v.contains("VAR(") {
            if let Some(x) = subst_var(v, &vars, 0) {
                apply(&mut s, k, &x, parent.size);
            }
        } else {
            apply(&mut s, k, v, parent.size);
        }
    }
    // box-sizing: content-box (standart) — width kontent eni: quti eni = width + padding + çegara.
    // Maket `maxw` ni taşqi (border-box) en sifatida işlatadi.
    content_box(&mut s);
    // perspective (ota xossasi) — bolaning rotateX/Y si trapetsiya bölib proyeksiyalanadi
    if let Some(t) = s.tf.as_mut() {
        if t.pd == 0.0 && (t.rx != 0.0 || t.ry != 0.0) {
            t.pd = parent.bx.pchild;
        }
    }
    // background-clip: text — fon gradienti matn rangiga aylanadi, quti foni çizilmaydi
    if s.bx.clipt {
        if let Some(g) = s.grad.take() {
            s.tgrad = Some(g);
            s.bg = None;
        }
    }
    // -webkit-line-clamp: N qator balandligi
    if s.bx.lclamp > 0 {
        let lh = if s.lh > 0.0 { s.lh } else if s.lh < 0.0 { -s.lh / s.size.max(1.0) } else { 1.3 };
        s.bx.maxh = Some(s.bx.lclamp as f32 * s.size * lh);
        if s.ovf == 0 {
            s.ovf = 1;
        }
    }
    // bolalar uçun taxminiy konteyner eni
    let base = if parent.cw > 0.0 { parent.cw } else { viewport().0 };
    let w = match s.maxw {
        Some(m) => resolve_w(m, s.wpx, base).min(base),
        None => base,
    };
    s.cw = (w - 2.0 * (s.pad + s.bw)).max(1.0);
    // ::first-letter / ::marker / ::placeholder: qoida topildi — content bölmasa ham belgi ("\0")
    let content = if pe >= PE_FIRST_LETTER { Some(content.unwrap_or_else(|| String::from("\0"))) } else { content };
    (s, vars, content)
}

/// ::first-letter / ::first-line / ::marker / ::placeholder uslubi: (uslub, content matni). None — qoida yöq.
pub fn compute_pe(el_sty: &Sty, pvars: &Vars, rules: &[Rule], el: &ElRef, ancestors: &[ElRef], which: u8) -> Option<(Sty, Option<String>)> {
    let (s, _, content) = cascade(el_sty, pvars, rules, el, ancestors, None, which);
    let c = content?;
    Some((s, if c == "\0" { None } else { parse_content(&c, el.attrs) }))
}

/// Qoidalarda berilgan psevdo-element bormi.
pub fn has_pe(rules: &[Rule], which: u8) -> bool {
    rules.iter().any(|r| r.sel.iter().any(|ch| ch.last().is_some_and(|c| c.pe == which)))
}

/// content-box: `width` ga ikki yondagi padding va çegarani qöşadi (px — `maxw`, foiz — `wpx` px bölagi).
pub fn content_box(s: &mut Sty) {
    if s.bbox {
        return;
    }
    let extra = 2.0 * (s.pad.max(0.0) + s.bw);
    match s.maxw {
        Some((v, false)) if extra > 0.0 => s.maxw = Some((v + extra, false)),
        Some((_, true)) if extra > 0.0 => s.wpx += extra,
        _ => {}
    }
}

/// camelCase (JS: `style.backgroundColor`) → kebab-case (`background-color`).
pub fn kebab(prop: &str) -> String {
    let mut out = String::new();
    for c in prop.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// O'z-özini tekşiruv: maxsus xossalar (var(), zaxira, meros, sikl) va calc().
pub fn self_test_vars() -> Result<usize, &'static str> {
    let mut n = 0;
    let rules = parse_sheet(
        ":root { --c: #ff0000; --pad: 8px; --a: var(--b); --b: var(--a); --x: var(--c) }
         p { color: var(--c); padding: var(--pad) }
         .fb { color: var(--yoq, #00ff00) }
         .fb2 { color: var(--yoq, var(--c2, rgb(0, 0, 255))) }
         .ota { --c: #123456 }
         .cyc { color: var(--a, #00ff00); background-color: var(--b) }
         .nx { color: var(--x) }
         .calc { width: calc(50% - 20px); margin-top: calc(10px + 2em); font-size: 16px }
         .bad { width: calc(50% - ); padding: calc(10px * 2px) }",
    );
    let none: [String; 0] = [];
    let cls = |c: &'static str| alloc::vec![String::from(c)];
    fn el<'a>(tag: &'a str, classes: &'a [String]) -> ElRef<'a> {
        ElRef { tag, id: "", classes, ..ElRef::default() }
    }
    let root = Sty::root();
    let (hs, hv) = compute_v(&root, &no_vars(), &rules, &el("html", &none), &[], None);
    let html = el("html", &none);
    // 1) var(--c) rangi
    let (p, _) = compute_v(&hs, &hv, &rules, &el("p", &none), core::slice::from_ref(&html), None);
    if p.color != Some(0xff0000) || (p.pad - 8.0).abs() > 0.01 {
        return Err("var(--c) rangi / var(--pad) öqilmadi");
    }
    n += 1;
    // 2) zaxira qiymat (oddiy va ichma-ich)
    let fb = cls("fb");
    let (s, _) = compute_v(&hs, &hv, &rules, &el("div", &fb), core::slice::from_ref(&html), None);
    if s.color != Some(0x00ff00) {
        return Err("var() zaxira qiymati ishlamadi");
    }
    let fb2 = cls("fb2");
    let (s, _) = compute_v(&hs, &hv, &rules, &el("div", &fb2), core::slice::from_ref(&html), None);
    if s.color != Some(0x0000ff) {
        return Err("ichma-ich var() zaxirasi ishlamadi");
    }
    n += 2;
    // 3) meros va qayta belgilaş: .ota --c ni özgartiradi, uning bolasi p yangi qiymatni oladi
    let ota = cls("ota");
    let (os, ov) = compute_v(&hs, &hv, &rules, &el("div", &ota), core::slice::from_ref(&html), None);
    let anc = [el("html", &none), el("div", &ota)];
    let (p2, _) = compute_v(&os, &ov, &rules, &el("p", &none), &anc, None);
    if p2.color != Some(0x123456) {
        return Err("bola ota o'zgaruvçisini qayta belgilay olmadi");
    }
    // inline uslubdagi o'zgaruvçi va :root dan meros (avlodda --x hali ham :root dagi --c ga teng)
    let (p3, _) = compute_v(&hs, &hv, &rules, &el("p", &none), core::slice::from_ref(&html), Some("--c: blue; color: var(--c)"));
    let nx = cls("nx");
    let (p4, _) = compute_v(&os, &ov, &rules, &el("span", &nx), &anc, None);
    if p3.color != Some(0x0000ff) || p4.color != Some(0xff0000) {
        return Err("inline --nom yoki ildizda yeçilgan var() noto'g'ri");
    }
    n += 2;
    // 4) sikl — panic yöq, zaxira ishlaydi, zaxirasiz xossa e'tiborsiz
    let cyc = cls("cyc");
    let (s, _) = compute_v(&hs, &hv, &rules, &el("div", &cyc), core::slice::from_ref(&html), None);
    if s.color != Some(0x00ff00) || s.bg.is_some() || hv.iter().any(|(k, _)| k == "--a" || k == "--b") {
        return Err("var() sikli noto'g'ri yeçildi");
    }
    if subst_var("var(--q)", &[(String::from("--q"), String::from("var(--q)"))], 0).is_some() {
        return Err("öz-özini kö'rsatuvçi var() töxtamadi");
    }
    n += 2;
    // 5) calc()
    let c = calc("calc(10px + 2em)", 16.0).ok_or("calc(10px + 2em) tahlil qilinmadi")?;
    if (c.px - 42.0).abs() > 0.01 || c.pct != 0.0 {
        return Err("calc(10px + 2em) ≠ 42");
    }
    let c = calc("calc(50% - 20px)", 16.0).ok_or("calc(50% - 20px) tahlil qilinmadi")?;
    if (c.px + c.pct * 600.0 / 100.0 - 280.0).abs() > 0.01 {
        return Err("calc(50% - 20px) 600 da ≠ 280");
    }
    for (e, v) in [("calc((10px + 5px) * 2)", 30.0), ("calc(100px / 4 - -5px)", 30.0), ("calc(2 * (1rem + 4px))", 40.0), ("calc(calc(1em) + 1pt * 3)", 20.0)] {
        if calc(e, 16.0).is_none_or(|c| (c.px - v).abs() > 0.01) {
            return Err("calc(): qavslar / * / ichma-ich hisob xato");
        }
    }
    for e in ["calc(10px + 2)", "calc(10px * 2px)", "calc(1px / 0)", "calc(50% - )", "calc(1px", "calc(3foo)"] {
        if calc(e, 16.0).is_some() {
            return Err("noto'g'ri calc() ifodasi qabul qilindi");
        }
    }
    n += 7;
    // 6) uslub orqali: 600 enli konteynerda calc(50% - 20px) → 280; margin-top → 42
    let parent = Sty { cw: 600.0, ..Sty::root() };
    let cc = cls("calc");
    let s = compute(&parent, &rules, &el("div", &cc), &[], None);
    match s.maxw {
        Some(m) if (resolve_w(m, s.wpx, 600.0) - 280.0).abs() < 0.01 => {}
        _ => return Err("width: calc(50% - 20px) uslubda 280 bölmadi"),
    }
    if (s.mt - 42.0).abs() > 0.01 || (s.cw - 280.0).abs() > 0.01 {
        return Err("margin-top: calc(10px + 2em) ≠ 42 yoki konteyner eni xato");
    }
    // foizli padding konteyner eniga nisbatan; noto'g'ri calc — xossa e'tiborsiz
    let s = compute(&parent, &rules, &el("div", &none), &[], Some("padding: calc(5% + 2px)"));
    let bad = cls("bad");
    let b = compute(&parent, &rules, &el("div", &bad), &[], None);
    if (s.pad - 32.0).abs() > 0.01 || b.maxw.is_some() || b.pad != 0.0 {
        return Err("padding: calc(%) yoki noto'g'ri calc() xato qöllandi");
    }
    n += 3;
    Ok(n)
}

/// O'z-özini tekşiruv: birikmalar (>, +, ~), [atribut], :first/last/nth-child, :not(), specificity.
pub fn self_test_selectors() -> Result<usize, &'static str> {
    let mut n = 0;
    let none: [String; 0] = [];
    let at = |k: &str, v: &str| alloc::vec![(String::from(k), String::from(v))];
    fn e<'a>(tag: &'a str, classes: &'a [String]) -> ElRef<'a> {
        ElRef { tag, id: "", classes, ..ElRef::default() }
    }
    let sel = |s: &str| -> Vec<Compound> { parse_selectors(s).into_iter().next().unwrap_or_default() };
    let top = alloc::vec![String::from("top")];
    // 1) "ul > li": bevosita bola mos, nevara (ul > li > div > li) mos emas
    let (ul, li, div) = (e("ul", &top), e("li", &none), e("div", &none));
    let c = sel("ul > li");
    if !matches(&c, &li, &[ul]) || matches(&c, &li, &[ul, li, div]) {
        return Err("'ul > li' nevara li ga mos keldi yoki bolaga mos kelmadi");
    }
    let c2 = sel("ul.top>li");
    let inner_ul = e("ul", &none);
    if !matches(&c2, &li, &[ul]) || matches(&c2, &li, &[ul, li, inner_ul]) {
        return Err("'ul.top>li' ichma-ich ro'yxatda xato");
    }
    if !matches(&sel("ul li"), &li, &[ul, li, div]) {
        return Err("avlod tanlagiçi buzildi");
    }
    n += 3;
    // 2) "h1 + p" — faqat darhol keyingi p; "h1 ~ p" — hammasi
    let body = e("body", &none);
    let kids = [e("h1", &none), e("p", &none), e("p", &none), e("div", &none), e("p", &none)];
    let at_k = |k: usize| ElRef { nth: k as u32 + 1, after: (kids.len() - k - 1) as u32, prev: &kids[..k], ..kids[k] };
    let adj = sel("h1 + p");
    let sib_all = sel("h1 ~ p");
    let hits = |c: &[Compound]| -> Vec<usize> { (0..kids.len()).filter(|&k| matches(c, &at_k(k), core::slice::from_ref(&body))).collect() };
    if hits(&adj) != [1] || hits(&sib_all) != [1, 2, 4] || hits(&sel("h1+p+p")) != [2] || hits(&sel("body > h1 ~ div + p")) != [4] {
        return Err("'+' / '~' birikmalari notöğri");
    }
    n += 4;
    // 3) :nth-child, :first-child, :last-child, :only-child, :nth-last-child, :nth-of-type
    let row = |k: u32| ElRef { nth: k, after: 6 - k, ..e("tr", &none) };
    let nth = |s: &str| -> Vec<u32> { let c = sel(s); (1..=6).filter(|&k| matches(&c, &row(k), &[])).collect() };
    if nth("tr:nth-child(2n+1)") != [1, 3, 5] || nth("tr:nth-child(odd)") != [1, 3, 5] || nth(":nth-child(even)") != [2, 4, 6] {
        return Err(":nth-child(2n+1) / odd / even notöğri");
    }
    if nth(":nth-child(-n+3)") != [1, 2, 3] || nth(":nth-child( 3n - 1 )") != [2, 5] || nth(":nth-child(4)") != [4] || nth(":nth-child(n+5)") != [5, 6] {
        return Err(":nth-child(-n+3) / an-b notöğri");
    }
    if nth(":first-child") != [1] || nth(":last-child") != [6] || nth(":nth-last-child(2)") != [5] || !nth(":only-child").is_empty() {
        return Err(":first-child / :last-child / :nth-last-child notöğri");
    }
    if hits(&sel("p:first-of-type")) != [1] || hits(&sel("p:nth-of-type(3)")) != [4] {
        return Err(":nth-of-type notöğri");
    }
    // nomaʼlum örin (nth = 0, after = MAX) — tuzilma psevdo-klasslari mos kelmaydi
    if matches(&sel("li:first-child"), &li, &[]) || matches(&sel("li:last-child"), &li, &[]) {
        return Err("nomaʼlum örinli element :first-child ga mos keldi");
    }
    n += 5;
    // 4) atributlar
    let h1 = at("href", "https://zamin.app/docs.pdf");
    let a = ElRef { attrs: &h1, ..e("a", &none) };
    let t1 = at("type", "TEXT");
    let inp = ElRef { attrs: &t1, ..e("input", &none) };
    let ok = |s: &str, el: &ElRef| matches(&sel(s), el, &[]);
    if !ok("[href^=\"https\"]", &a) || ok("[href^='http:']", &a) || !ok("a[href$=\".pdf\"]", &a) || !ok("[href*=zamin]", &a) || !ok("[href]", &a) || ok("[title]", &a) {
        return Err("[href^=…] / $= / *= / [atr] notöğri");
    }
    if !ok("input[type=text i]", &inp) || ok("input[type=text]", &inp) || !ok("[type=\"TEXT\" s]", &inp) {
        return Err("[type=text i] registrsiz moslaş notöğri");
    }
    let l1 = at("lang", "uz-Latn");
    let cl = alloc::vec![String::from("btn"), String::from("katta")];
    let x = ElRef { attrs: &l1, ..e("p", &cl) };
    if !ok("[lang|=uz]", &x) || ok("[lang|=u]", &x) || !ok("[class~=katta]", &x) || ok("[class~=kat]", &x) {
        return Err("[lang|=…] / [class~=…] notöğri");
    }
    n += 4;
    // 5) :not() va specificity
    let fa = alloc::vec![String::from("karta"), String::from("faol")];
    let k1 = alloc::vec![String::from("karta")];
    let (cf, ck) = (e("div", &fa), e("div", &k1));
    let nt = sel(".karta:not(.faol)");
    if matches(&nt, &cf, &[]) || !matches(&nt, &ck, &[]) || !matches(&sel("div:not(.a, .b, [x])"), &ck, &[]) || matches(&sel(":not(div)"), &ck, &[]) {
        return Err(":not() notöğri");
    }
    if specificity(&sel(":not(.a)")) != specificity(&sel(".a")) || specificity(&sel("li:not(#x)")) != specificity(&sel("li#x")) {
        return Err(":not(.a) specificity'si .a nikiga teng emas");
    }
    if !(specificity(&sel("#a")) > specificity(&sel(".a.b.c")) && specificity(&sel(".a")) > specificity(&sel("ul li p")) && specificity(&sel("[x]")) == specificity(&sel(":first-child"))) {
        return Err("specificity tartibi notöğri");
    }
    n += 3;
    // 6) noto'g'ri tanlagiçlar — panic yöq, faqat öşa qoida taşlanadi
    let rules = parse_sheet(
        "p { color: #010101 } a[ { color: red } li:nth-child(2n+) { color: red } .x::before { content: 'y' }
         > p { color: red } p + { color: red } :not(p > a) { color: red } :nth-child(foo) { color: red }
         [=x] { color: red } a[href=\"x { color: red } .ok, p ~ ~ p { color: #020202 } div:hover:not(.q) { color: #030303 }",
    );
    if rules.iter().any(|r| r.decls.iter().any(|(_, v)| v == "red") || r.sel.iter().any(|c| c.is_empty())) {
        return Err("noto'g'ri tanlagiç qoidasi qabul qilindi yoki to'g'risi taşlandi");
    }
    let good = rules.iter().filter(|r| r.decls.iter().any(|(_, v)| v.starts_with("#0"))).count();
    if good != 3 || rules.iter().find(|r| r.decls[0].1 == "#020202").is_none_or(|r| r.sel.len() != 1) {
        return Err("yaroqli qoidalar (yoki vergulli ro'yxatning to'g'ri qismi) yöqoldi");
    }
    for bad in ["::", ":not(", "[a", "a > > b", ":nth-child()", "*:not(:not(:not(:not(:not(:not(a))))))", "a,,b", "[a=\"b]", "\u{ff}:\u{ff}"] {
        let _ = parse_selectors(bad);
    }
    n += 2;
    // 7) kaskad: yuqori specificity keyinroq e'lon qilingandan ustun; teng bölsa — tartib
    let rules = parse_sheet("ul li { color: #111111 } li { color: #222222 } .z { font-size: 12px } li.z { font-size: 14px } .z { font-size: 16px }");
    let z = alloc::vec![String::from("z")];
    let s = compute(&Sty::root(), &rules, &e("li", &z), &[e("ul", &none)], None);
    if s.color != Some(0x111111) {
        return Err("kaskad: 'ul li' 'li' dan ustun bölmadi");
    }
    if (s.size - 14.0).abs() > 0.01 {
        return Err("kaskad: 'li.z' '.z' dan ustun bölmadi");
    }
    n += 1;
    // 8) HTML bilan: zebra jadval, 'li + li', :last-child (oldindan körish), input[type=password]
    let d = crate::html::parse(
        "<style>tr:nth-child(odd) td{color:#aa0000} tr:nth-child(even) td{color:#00aa00} li+li{color:#0000aa}
         li:last-child{font-weight:bold} input[type=password]{background:#fff0f0} .k:not(.f){color:#123456}</style>
         <table><tr><td>R1</td></tr><tr><td>R2</td></tr><tr><td>R3</td></tr></table>
         <ul><li>L1<ul><li>N1</li><li>N2</li></ul></li><li>L2</li><li>L3</ul>
         <p class=k>K1</p><p class='k f'>K2</p><input type=text><input type=password>",
    );
    let sp = |t: &str| d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text.trim() == t).map(|s| (s.color, s.bold));
    if sp("R1").map(|s| s.0) != Some(Some(0xaa0000)) || sp("R2").map(|s| s.0) != Some(Some(0x00aa00)) || sp("R3").map(|s| s.0) != Some(Some(0xaa0000)) {
        return Err("HTML: zebra jadval (tr:nth-child) qöllanmadi");
    }
    if sp("L1").map(|s| s.0) == Some(Some(0x0000aa)) {
        return Err("HTML: 'li + li' birinçi li ga qöllandi");
    }
    if sp("L2").map(|s| s.0) != Some(Some(0x0000aa)) {
        return Err("HTML: 'li + li' ikkinçi li ga qöllanmadi");
    }
    if sp("N1").map(|s| s.0) == Some(Some(0x0000aa)) || sp("N2").map(|s| s.0) != Some(Some(0x0000aa)) {
        return Err("HTML: 'li + li' ichma-ich birinçi li ga qöllandi");
    }
    if sp("L3").map(|s| s.1) != Some(true) || sp("L1").map(|s| s.1) != Some(false) || sp("N1").map(|s| s.1) != Some(false) || sp("N2").map(|s| s.1) != Some(true) {
        return Err("HTML: li:last-child (oldindan körish) notöğri");
    }
    if sp("K1").map(|s| s.0) != Some(Some(0x123456)) || sp("K2").map(|s| s.0) == Some(Some(0x123456)) {
        return Err("HTML: .k:not(.f) notöğri");
    }
    if d.inputs.len() != 2 || d.inputs[0].bg.is_some() || d.inputs[1].bg != Some(0xfff0f0) {
        return Err("HTML: input[type=password] uslubi qöllanmadi");
    }
    n += 5;
    Ok(n)
}

/// O'z-özini tekşiruv: display: inline-block, vertical-align va visibility (joy saqlanadi, meros).
pub fn self_test_inline() -> Result<usize, &'static str> {
    let mut n = 0;
    let rules = parse_sheet(".nav a { display: inline-block; box-sizing: border-box; width: 120px; padding: 6px; vertical-align: middle } .yoq { visibility: hidden }");
    let none: [String; 0] = [];
    let nav = [String::from("nav")];
    let yoq = [String::from("yoq")];
    fn mk<'a>(tag: &'a str, c: &'a [String]) -> ElRef<'a> {
        ElRef { tag, id: "", classes: c, ..ElRef::default() }
    }
    let root = Sty::root();
    // inline-block: blok kabi quti (o'lçamlari bilan), lekin qatorda
    let a = compute(&root, &rules, &mk("a", &none), &[mk("div", &nav)], None);
    if !a.ib || a.block != Some(true) || a.maxw != Some((120.0, false)) || a.pad != 6.0 || a.valign != 1 || a.hidden {
        return Err("display: inline-block / width / padding / vertical-align xato");
    }
    n += 1;
    // keyingi display qiymati inline-block ni bekor qiladi; inline-block meros bölmaydi
    let b = compute(&root, &[], &mk("span", &none), &[], Some("display: inline-block; display: inline"));
    let kid = compute(&a, &[], &mk("b", &none), &[], None);
    if b.ib || b.block != Some(false) || kid.ib || kid.valign != 0 {
        return Err("inline-block bekor qiliş yoki meros xato");
    }
    n += 1;
    // visibility: hidden — display: none emas (joy qoladi), bolaga meros, visible bilan qaytadi
    let h = compute(&root, &rules, &mk("span", &yoq), &[], None);
    let hk = compute(&h, &[], &mk("i", &none), &[], None);
    let hv = compute(&h, &[], &mk("i", &none), &[], Some("visibility: visible"));
    let c = compute(&root, &[], &mk("span", &none), &[], Some("visibility: collapse"));
    if !h.invis || h.hidden || !hk.invis || hv.invis || !c.invis || c.hidden {
        return Err("visibility: hidden / collapse / visible xato");
    }
    n += 1;
    Ok(n)
}

/// O'z-özini tekşiruv: z-index, box-sizing va list-style-type / list-style (yaroqsiz qiymatlar ham).
pub fn self_test_layers() -> Result<usize, &'static str> {
    let mut n = 0;
    let sty = |decl: &str| {
        let mut st = Sty::root();
        for (k, v) in parse_decls(decl) {
            apply(&mut st, &k, &v, 16.0);
        }
        content_box(&mut st);
        st
    };
    // z-index
    for (decl, z) in [("z-index:2", Some(2i16)), ("z-index:-1", Some(-1)), ("z-index:auto", None), ("z-index:3;z-index:auto", None), ("z-index:99999", Some(9999)), ("z-index:1.5", None), ("z-index:abc", None), ("z-index:4;z-index:x", Some(4))] {
        if sty(decl).z != z {
            return Err("z-index: qiymat notöğri öqildi");
        }
        n += 1;
    }
    if sty("z-index:5").inherit().z.is_some() {
        return Err("z-index meros bölib ötdi");
    }
    // box-sizing: content-box (standart) — quti eni = width + 2·(padding + çegara)
    if sty("width:100px;padding:10px;border:2px solid red").maxw != Some((124.0, false)) {
        return Err("content-box: width ga padding/çegara qöşilmadi");
    }
    if sty("box-sizing:border-box;width:100px;padding:10px;border:2px solid red").maxw != Some((100.0, false)) {
        return Err("border-box: taşqi en width ga teng emas");
    }
    let pc = sty("width:50%;padding:8px");
    if pc.maxw != Some((50.0, true)) || pc.wpx != 16.0 || sty("box-sizing:border-box;width:50%;padding:8px").wpx != 0.0 {
        return Err("content-box: foizli en uçun px bölagi notöğri");
    }
    if sty("box-sizing:padding-box;width:100px;padding:5px").maxw != Some((110.0, false)) || sty("box-sizing:border-box").inherit().bbox || sty("padding:9px").maxw.is_some() {
        return Err("box-sizing: yaroqsiz qiymat / meros / width siz holat notöğri");
    }
    n += 4;
    // list-style-type / list-style
    for (decl, t) in [
        ("list-style-type:square", LS_SQUARE), ("list-style-type:upper-roman", LS_UPPER_ROMAN), ("list-style-type:lower-alpha", LS_LOWER_ALPHA),
        ("list-style:none", LS_NONE), ("list-style:circle inside", LS_CIRCLE), ("list-style:inside decimal", LS_DECIMAL),
        ("list-style-type:qiyşiq", LS_DEFAULT), ("list-style-type:disc;list-style-type:xyz", LS_DISC), ("list-style:url(a.png)", LS_DEFAULT),
    ] {
        if sty(decl).lst != t {
            return Err("list-style-type: qiymat notöğri öqildi");
        }
        n += 1;
    }
    if sty("list-style-type:upper-roman").inherit().lst != LS_UPPER_ROMAN {
        return Err("list-style-type meros bölib ötmadi");
    }
    n += 1;
    Ok(n)
}

/// O'z-özini tekşiruv: ::before / ::after (eski :before / :after), content (matn, escape, attr(),
/// none), ::before:hover, rad etiladigan psevdo-elementlar va letter-spacing.
pub fn self_test_pseudo() -> Result<usize, &'static str> {
    let mut n = 0;
    let pe_of = |sel: &str| -> Option<u8> {
        let r = parse_sheet(&alloc::format!("{} {{ color: red }}", sel));
        r.first().and_then(|r| r.sel.first()).and_then(|ch| ch.last()).map(|c| c.pe)
    };
    for (sel, want) in [
        ("p::before", Some(PE_BEFORE)), ("a.x::after", Some(PE_AFTER)), ("li:after", Some(PE_AFTER)), (".k:before", Some(PE_BEFORE)),
        ("a::before:hover", Some(PE_BEFORE)), ("::after", Some(PE_AFTER)), ("p::placeholder", Some(PE_PLACEHOLDER)), ("p::before::after", None),
        ("p::before span", None), ("p::marker", Some(PE_MARKER)), ("p::nomalum", None), ("p::BEFORE", Some(PE_BEFORE)),
    ] {
        if pe_of(sel) != want {
            return Err("psevdo-element tanlagiçi notöğri tahlil qilindi");
        }
        n += 1;
    }
    let attrs = [(String::from("title"), String::from("Zamin")), (String::from("data-n"), String::from("7"))];
    for (v, want) in [
        ("\"→ \"", Some("→ ")), ("'a' attr(title) \"!\"", Some("aZamin!")), ("\"\\201C\"", Some("“")), ("\"x\\A y\"", Some("x\ny")),
        ("\"q\\\"q\"", Some("q\"q")), ("''", Some("")), ("none", None), ("normal", None), ("attr(yoq)", Some("")),
        ("open-quote attr(data-n) close-quote", Some("“7”")), ("\"\\2014 \\00A0\"", Some("—\u{a0}")),
    ] {
        if parse_content(v, &attrs).as_deref() != want {
            return Err("content qiymati notöğri öqildi");
        }
        n += 1;
    }
    // counter(c) — hisoblagiç belgisi (hujjatda qiymat bilan almaştiriladi)
    if parse_content("counter(c) \".\"", &attrs) != Some(counter_mark("c", '1') + ".") {
        return Err("counter() belgisi notöğri");
    }
    n += 1;
    // Kaskad: psevdo qoidalar elementning özi uçun qöllanmaydi; uslub elementdan meros
    let rules = parse_sheet("p { color: #112233 } p::before { content: '» '; font-weight: bold } p:after { content: attr(title); color: #445566 } p::before:hover { content: 'H' }");
    let el = ElRef { tag: "p", attrs: &attrs, ..ElRef::default() };
    let root = Sty::root();
    let st = compute(&root, &rules, &el, &[], None);
    if st.color != Some(0x112233) || st.bold {
        return Err("psevdo-element qoidasi elementning özi uçun qöllandi");
    }
    let b = compute_pseudo(&st, &no_vars(), &rules, &el, &[], PE_BEFORE).ok_or("::before hisoblanmadi")?;
    let a = compute_pseudo(&st, &no_vars(), &rules, &el, &[], PE_AFTER).ok_or("::after hisoblanmadi")?;
    if b.1 != "» " || !b.0.bold || b.0.color != Some(0x112233) || a.1 != "Zamin" || a.0.color != Some(0x445566) {
        return Err("::before / ::after uslubi yoki content notöğri");
    }
    if compute_pseudo(&st, &no_vars(), &parse_sheet("p::before { color: red }"), &el, &[], PE_BEFORE).is_some() || !has_pseudo(&rules) || has_pseudo(&parse_sheet("p { color: red }")) {
        return Err("content siz psevdo-element / has_pseudo notöğri");
    }
    n += 4;
    // letter-spacing
    let ls = |d: &str| {
        let mut s = Sty::root();
        for (k, v) in parse_decls(d) {
            apply(&mut s, &k, &v, 16.0);
        }
        s
    };
    if ls("letter-spacing:2px").ls != 2.0 || ls("letter-spacing:0.5em").ls != 8.0 || ls("letter-spacing:-1px").ls != -1.0 || ls("letter-spacing:normal").ls != 0.0 || ls("letter-spacing:abc").ls != 0.0 || ls("letter-spacing:3px").inherit().ls != 3.0 {
        return Err("letter-spacing notöğri");
    }
    n += 6;
    Ok(n)
}

/// Qoidalarda :has() bormi (hujjat tahlilidan keyin avlodlar bilan qayta uslublanadi).
pub fn has_has(rules: &[Rule]) -> bool {
    rules.iter().any(|r| r.sel.iter().any(|ch| ch.iter().any(|c| c.pseudo.iter().any(|p| matches!(p, Pseudo::Has(_))))))
}

/// Qoidalarda :focus / :focus-within bormi.
pub fn has_focus(rules: &[Rule]) -> bool {
    rules.iter().any(|r| r.sel.iter().any(|ch| ch.iter().any(|c| c.focus != 0)))
}

/// :has() li compound elementga mos kelishi mumkinmi (teg/id/klass böyiça): (özi, avlodlari ham).
pub fn has_target(rules: &[Rule], tag: &str, id: &str, classes: &[String]) -> (bool, bool) {
    let me = ElRef { tag, id, classes, hover: true, focus: 3, ..ElRef::default() };
    let (mut own, mut kids) = (false, false);
    for r in rules {
        for ch in &r.sel {
            for (i, c) in ch.iter().enumerate() {
                if c.pseudo.iter().any(|p| matches!(p, Pseudo::Has(_))) && simple_match(c, &me, false) {
                    if i + 1 == ch.len() {
                        own = true;
                    } else {
                        kids = true;
                    }
                }
            }
        }
    }
    (own, kids)
}

/// Element :hover / :focus / :focus-within holatida fon yoki çegara oladimi (quti oldindan oçilişi uçun).
pub fn dyn_box(rules: &[Rule], tag: &str, id: &str, classes: &[String]) -> bool {
    let me = ElRef { tag, id, classes, hover: true, focus: 3, ..ElRef::default() };
    rules.iter().any(|r| {
        r.decls.iter().any(|(k, _)| k.starts_with("background") || k.starts_with("border") || k == "outline" || k == "box-shadow")
            && r.sel.iter().any(|ch| ch.last().is_some_and(|c| (c.hover || c.focus != 0 || c.pseudo.iter().any(|p| matches!(p, Pseudo::Target))) && simple_match(c, &me, false)))
    })
}

/// Qoidalarda :active / :target bormi.
pub fn has_pseudo_kind(rules: &[Rule], want: u8) -> bool {
    fn walk(c: &Compound, want: u8) -> bool {
        c.pseudo.iter().any(|p| match p {
            Pseudo::Active => want == 0,
            Pseudo::Target => want == 1,
            Pseudo::Not(l) | Pseudo::Is(l, _) => l.iter().any(|x| walk(x, want)),
            _ => false,
        })
    }
    rules.iter().any(|r| r.sel.iter().any(|ch| ch.iter().any(|c| walk(c, want))))
}

/// Uzunlik ifodasi (calc/min/max/clamp içi): sonlar birliklari bilan, + − * / → CSS px.
pub fn eval_len_expr(e: &str, fs: f32, pct: f32) -> Option<f32> {
    let e = e.trim();
    let e = e.strip_prefix("calc(").and_then(|x| x.strip_suffix(')')).unwrap_or(e);
    // + / − (bo'şliq bilan ajratilgan, qavsdan taşqarida)
    let b = e.as_bytes();
    let mut depth = 0i32;
    let mut k = b.len();
    while k > 0 {
        k -= 1;
        match b[k] {
            b')' => depth += 1,
            b'(' => depth -= 1,
            b'+' | b'-' if depth == 0 && k > 0 && b[k - 1] == b' ' && b.get(k + 1) == Some(&b' ') => {
                let l = eval_len_expr(&e[..k], fs, pct)?;
                let r = eval_len_expr(&e[k + 1..], fs, pct)?;
                return Some(if b[k] == b'+' { l + r } else { l - r });
            }
            _ => {}
        }
    }
    depth = 0;
    let mut k = b.len();
    while k > 0 {
        k -= 1;
        match b[k] {
            b')' => depth += 1,
            b'(' => depth -= 1,
            b'*' | b'/' if depth == 0 => {
                let l = eval_len_expr(&e[..k], fs, pct)?;
                let r = eval_len_expr(&e[k + 1..], fs, pct)?;
                return Some(if b[k] == b'*' { l * r } else if r != 0.0 { l / r } else { l });
            }
            _ => {}
        }
    }
    if e.starts_with("min(") || e.starts_with("max(") || e.starts_with("clamp(") {
        let r = eval_minmax(e, fs, pct);
        return parse_f(r.trim_end_matches("px"));
    }
    if let Some(inner) = e.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        return eval_len_expr(inner, fs, pct);
    }
    let n = parse_f(e)?;
    let (vw, vh) = viewport();
    Some(if e.ends_with("rem") {
        n * 16.0
    } else if e.ends_with("em") {
        n * fs
    } else if e.ends_with("ch") || e.ends_with("ex") {
        n * fs * 0.5
    } else if e.ends_with("pt") {
        n * 4.0 / 3.0
    } else if e.ends_with("vw") || e.ends_with("dvw") || e.ends_with("svw") || e.ends_with("lvw") {
        n * vw / 100.0
    } else if e.ends_with("vh") || e.ends_with("dvh") || e.ends_with("svh") || e.ends_with("lvh") {
        n * vh / 100.0
    } else if e.ends_with("vmin") {
        n * vw.min(vh) / 100.0
    } else if e.ends_with("vmax") {
        n * vw.max(vh) / 100.0
    } else if e.ends_with('%') {
        n * pct / 100.0
    } else {
        n
    })
}

/// Satrdagi min()/max()/clamp() larni "Npx" ga almaştiradi (hisoblab bölmasa — özgarişsiz).
pub fn eval_minmax(v: &str, fs: f32, pct: f32) -> String {
    let mut out = String::new();
    let mut rest = v;
    loop {
        let pos = ["clamp(", "min(", "max("].iter().filter_map(|f| rest.find(f).map(|i| (i, *f))).min_by_key(|x| x.0);
        let Some((i, f)) = pos else { break };
        // "minmax(" — grid funksiyasi, tegmaymiz
        if f != "clamp(" && i >= 3 && rest[..i].ends_with("min") {
            out.push_str(&rest[..i + f.len()]);
            rest = &rest[i + f.len()..];
            continue;
        }
        let open = i + f.len();
        let mut depth = 1i32;
        let mut end = None;
        for (k, c) in rest[open..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(open + k);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        let args: Vec<Option<f32>> = split_top(&rest[open..end], ',').iter().map(|a| eval_len_expr(a, fs, pct)).collect();
        let val = if args.iter().any(|a| a.is_none()) || args.is_empty() {
            None
        } else {
            let a: Vec<f32> = args.into_iter().flatten().collect();
            match f {
                "min(" => a.iter().copied().reduce(f32::min),
                "max(" => a.iter().copied().reduce(f32::max),
                _ if a.len() == 3 => Some(a[1].max(a[0]).min(a[2])),
                _ => None,
            }
        };
        out.push_str(&rest[..i]);
        match val {
            Some(x) => out.push_str(&alloc::format!("{}px", x)),
            None => out.push_str(&rest[i..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}
