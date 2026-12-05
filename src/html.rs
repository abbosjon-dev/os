//! Kiçik HTML tahlilçisi — noldan. Hujjatni bloklar (sarlavha, xatboşi, ro'yxat,
//! kod, iqtibos, chiziq) va ularning ichidagi matn bölaklariga (havola, qalin,
//! kod) aylantiradi. <script>/<style> taşlanadi, belgilar (&amp; &#NN; …) yeçiladi.

use alloc::string::String;
use alloc::vec::Vec;
use alloc::collections::BTreeMap;

use crate::css::{self, ElRef, Rule, Sty};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    H(u8),
    P,
    Li(u8, u16), // çuqurlik, tartib raqami (0 — nuqta)
    Pre,
    Quote,
    Hr,
    Img,
    Indent(u8), // dd va h.k. — belgisiz çekiniş
}

#[derive(Clone)]
pub struct Span {
    pub text: String,
    pub link: Option<String>,
    pub bold: bool,
    pub code: bool,
    pub br: bool, // qator uziliş
    pub color: Option<u32>,
    pub size: f32, // CSS piksel
    pub el: u16,   // eng yaqin ro'yxatdagi element (id / onclick) — JS uçun
    pub button: bool,
    pub underline: bool,
    pub input: u16, // forma maydoni (Doc::inputs indeksi) yoki NO_EL
    pub fx: u16,    // effektlar: FX_* bitlari
    pub ls: f32,    // letter-spacing (CSS px)
    pub tsh: Option<(f32, f32, u32)>, // text-shadow: (dx, dy, rang) CSS px
    pub deco: u32,  // text-decoration rangi / uslubi / overline (css::Sty::tdeco)
    pub fams: [u64; 3], // font-family oilalari xeşlari (@font-face shriftini topiş uçun)
}

pub const FX_ITALIC: u16 = 1;
pub const FX_STRIKE: u16 = 2;
pub const FX_UNDER: u16 = 4;
pub const FX_SUP: u16 = 8;
pub const FX_SUB: u16 = 16;
pub const FX_KBD: u16 = 32;
pub const FX_MARK: u16 = 64;
pub const FX_DOTTED: u16 = 128;
/// visibility: hidden — joy egallaydi, lekin çizilmaydi (va bosilmaydi).
pub const FX_INVIS: u16 = 256;
/// pointer-events: none — bosiş / hover dan ötkaziladi.
pub const FX_NOPTR: u16 = 512;

#[derive(Clone)]
pub struct Block {
    pub kind: Kind,
    pub spans: Vec<Span>,
    pub bg: Option<u32>,
    pub align: u8, // yakuniy: 0 — çap, 1 — markaz, 2 — öng, 3 — justify
    pub rtl: bool, // dir="rtl" / direction: rtl
    pub size: f32,
    pub color: Option<u32>,
    pub el: u16,
    pub src: String, // rasm manzili (Img)
    pub hidden: bool,
    pub bgk: u32,    // fonni bergan element (qöşni bloklar bitta fon bilan birlaşadi)
    // Quti modeli: konteynerdan (pad, çegara, radius, kenglik) va blokning özidan (chekinişlar)
    pub pad: f32,
    pub bw: f32,
    pub bc: Option<u32>,
    pub radius: [f32; 4], // TL, TR, BR, BL (manfiy — foiz)
    pub grad: Option<css::Grad>,     // konteyner foni: linear-gradient
    pub shadow: Option<css::Shadow>, // konteyner soyasi: box-shadow
    pub maxw: Option<(f32, bool)>,
    pub wpx: f32, // calc(): foizli maxw ga qöşiladigan px bölagi
    pub center: bool,
    pub mt: f32,
    pub mb: f32,
    pub bmt: f32, // konteynerning öz chekinişlari
    pub bmb: f32,
    // Flex / grid / jadval: konteyner va ustun (bevosita bola) raqamlari
    pub flex: u32,
    pub fcol: u32,
    pub fmode: u8, // 1 — qator (flex/jadval), 3 — grid
    pub fgap: f32,
    pub gcols: u8,
    pub fjust: u8,
    pub fw: Option<(f32, bool)>, // ustun kengligi (bolaning width)
    pub fwpx: f32,               // ... calc() px bölagi
    pub fgrow: f32,
    pub mark: String,   // ro'yxat belgisi ("a.", "iv.", "3.")
    pub det: u16,       // <details> raqami (NO_EL — yöq)
    pub summary: bool,  // <summary> qatori
    pub iw: u16,        // rasm: width/height atributlari (0 — yöq)
    pub ih: u16,
    pub rspan: u8,      // jadval katagi: rowspan (1 — oddiy)
    // display: inline-block: guruh (ota element seriyasi; 0 — yöq), quti (inline-block elementning seriyasi),
    // uning kengligi (width), calc() px bölagi, vertical-align (0 — baseline, 1 — middle, 2 — top, 3 — bottom)
    // va ota text-align (0 — çap, 1 — markaz, 3 — öng)
    pub ibg: u32,
    pub ibc: u32,
    pub ibw: Option<(f32, bool)>,
    pub ibwpx: f32,
    pub iva: u8,
    pub ijust: u8,
    // position / float: oqimdan taşqari element (eng yaqin absolute/fixed/float ajdod)
    pub oser: u32,               // uning raqami (0 — yöq)
    pub okind: u8,               // 1 — float çap, 2 — float öng, 3 — absolute, 4 — fixed
    pub ow: Option<(f32, bool)>, // uning kengligi
    pub owpx: f32,               // ... calc() px bölagi
    pub oins: [Option<f32>; 4],  // top, right, bottom, left
    pub pk: u32,                 // absolute uçun konteyner (eng yaqin joylaşgan ajdod; 0 — sahifa)
    pub aser: u32,               // eng yaqin joylaşgan (static emas) ajdod — langar sifatida
    pub rdx: f32,                // position: relative siljişlari yig'indisi (matn)
    pub rdy: f32,
    pub bdx: f32,                // ... va quti foni uçun
    pub bdy: f32,
    pub clear: u8,
    // Balandlik: eng yaqin height / min-height li blok elementi (seriya; 0 — yöq),
    // uning eng kiçik balandligi (CSS px) va height qat'iymi (kontent taşib çiqadi, keyingi blok çegaradan)
    pub hser: u32,
    pub hmin: f32,
    pub hfix: bool,
    pub lh: f32, // line-height kö'paytuvçisi (0 — normal)
    // white-space (0 — normal, 1 — nowrap, 2 — pre, 3 — pre-wrap, 4 — pre-line)
    pub ws: u8,
    // overflow: hidden/auto — eng yaqin qirquvçi blok ajdod (seriya; 0 — yöq) va text-overflow: ellipsis
    pub clip: u32,
    pub ellip: bool,
    // opacity (0..=255): blok matni uçun (barça ajdodlar kö'paytmasi) va konteyner (quti) foni uçun
    pub op: u8,
    pub bop: u8,
    // Ichma-ich konteynerlar: eng yaqin qutidan (bgk) taşqaridagi quti ajdodlar — taşqaridan içkariga
    pub outer: Vec<Cbox>,
    pub z: i16,                  // z-index qatlami (eng yaqin joylaşgan ajdodniki; 0 — oddiy oqim)
    pub fopt: u8,                // flex konteyner: bit0 — flex-wrap, bit1..2 — align-items (1 — center, 2 — end)
    pub fit: u8,                 // rasm: object-fit (css::Sty::ofit)
    pub bside: u8,               // quti çegarasi tomonlari (css::Sty::bside)
    pub tind: f32,               // text-indent (CSS px)
    pub ford: i16,               // flex bolasi: order
    pub fself: u8,               // flex bolasi: align-self
    pub fgmin: f32,              // grid: auto-fill ustun eng kiçik eni (CSS px)
    pub ifilt: Option<css::Filt>, // rasm: öz filter i
    pub bx: css::BoxX,           // quti: vertikal padding, margin-left/right, fon rasmi, çegara uslubi
    pub fspan: u8,               // grid bolasi: grid-column span (255 — butun qator)
    pub mcol: Option<u32>,       // ::marker rangi
    pub hmax: f32,               // max-height (hser elementi uçun; 0 — yöq)
    pub cser: u32,               // column-count konteyneri (seriya; 0 — yöq)
    pub ccols: u8,               // ... ustunlar soni
    pub cgap: f32,               // ... ustunlar orasi (CSS px)
    pub wb: bool,                // word-break: break-all — uzun söz qator çetida bölinadi
    pub tgrad: Option<css::Grad>, // background-clip: text — blok matni gradient bilan böyaladi
    pub fline: Option<(Option<u32>, bool, u32)>, // ::first-line: (rang, qalin, text-decoration) — birinçi qatorga
    pub fchain: Vec<Cbox>,       // flex / grid bolasi: konteynerning özi va uni öragan qutilar (taşqaridan)
}

/// Konteyner (quti) xossalari: fon, çegara, padding, kenglik, chekinişlar, soya, alfa, relative siljiş.
#[derive(Clone, Copy, PartialEq)]
pub struct Cbox {
    pub ser: u32,
    pub bg: Option<u32>,
    pub pad: f32,
    pub bw: f32,
    pub bc: Option<u32>,
    pub radius: [f32; 4], // TL, TR, BR, BL (manfiy — foiz)
    pub grad: Option<css::Grad>,
    pub shadow: Option<css::Shadow>,
    pub maxw: Option<(f32, bool)>,
    pub wpx: f32,
    pub center: bool,
    pub mt: f32,
    pub mb: f32,
    pub op: u8,
    pub dx: f32,
    pub dy: f32,
    pub bside: u8,
    pub bx: css::BoxX,
}

impl Block {
    /// Konteynerlar zanjiri (taşqaridan içkariga): ajdod qutilar + eng yaqin quti (bgk).
    pub fn chain(&self) -> Vec<Cbox> {
        let mut v = self.outer.clone();
        if self.bgk != 0 {
            v.push(Cbox { ser: self.bgk, bg: self.bg, pad: self.pad, bw: self.bw, bc: self.bc, radius: self.radius, grad: self.grad, shadow: self.shadow, maxw: self.maxw, wpx: self.wpx, center: self.center, mt: self.bmt, mb: self.bmb, op: self.bop, dx: self.bdx, dy: self.bdy, bside: self.bside, bx: self.bx });
        }
        v
    }
    /// innerHTML: yangi bloklar eski blokning position/float kontekstini oladi.
    fn copy_pos(&mut self, t: &Block) {
        if self.oser == 0 {
            (self.oser, self.okind, self.ow, self.owpx, self.oins, self.pk) = (t.oser, t.okind, t.ow, t.owpx, t.oins, t.pk);
        }
        if self.aser == 0 {
            self.aser = t.aser;
        }
        (self.rdx, self.rdy, self.bdx, self.bdy) = (self.rdx + t.rdx, self.rdy + t.rdy, self.bdx + t.bdx, self.bdy + t.bdy);
    }
}

/// Forma maydoni.
#[derive(Clone)]
pub struct Input {
    pub kind: u8, // 0 — matn, 1 — yuboriş tugmasi, 2 — belgilaş (checkbox), 3 — parol, 4 — yaşirin, 5 — <button>
    pub name: String,
    pub value: String,
    pub placeholder: String,
    pub form: u16,
    pub el: u16,
    pub size: u16,
    pub checked: bool,
    pub options: Vec<(String, String)>, // <select>: (qiymat, yozuv)
    pub radio: bool,  // radio — bir guruhda (name) faqat bittasi
    pub min: f32,     // range / progress / meter
    pub max: f32,
    pub bg: Option<u32>, // CSS: fon, ramka va matn rangi (input[type=password] { … })
    pub bc: Option<u32>,
    pub fg: Option<u32>,
    pub phc: Option<u32>, // ::placeholder rangi
}

#[derive(Clone)]
pub struct Form {
    pub action: String,
    pub method: String,
    pub el: u16, // JS (onsubmit / addEventListener('submit')) uçun
}

/// JS körinadigan element (id yoki onclick bölganlar).
#[derive(Clone)]
pub struct ElInfo {
    pub id: String,
    pub tag: String,
    pub onclick: Option<String>,
    pub classes: Vec<String>,
    pub parent: u16,
    pub label_for: String, // <label for="…">
    pub style: String,     // inline style="…" (qayta uslublaşda saqlanadi)
    pub attrs: Vec<(String, String)>, // [atribut] tanlagiçlari uçun (faqat ular bölsa to'ldiriladi)
    pub nth: u32,          // aka-ukalar orasidagi tartib raqami (1 dan; 0 — nomaʼlum)
    pub after: u32,        // keyingi aka-ukalar soni
    pub ser: u32,          // element seriyasi (quti fonlari uçun; 0 — nomaʼlum)
    pub after_t: u32,      // keyingi şu turdagi aka-ukalar soni (:last-of-type)
    pub empty: bool,       // :empty
}

#[derive(Clone)]
pub enum Script {
    Inline(String),
    Src(String),
    /// <script type="module"> — ichki matn
    ModInline(String),
    /// <script type="module" src=…>
    ModSrc(String),
}

pub struct Doc {
    pub title: String,
    pub blocks: Vec<Block>,
    pub elems: Vec<ElInfo>,
    pub scripts: Vec<Script>,
    pub bg: Option<u32>,
    pub color: Option<u32>,
    pub inputs: Vec<Input>,
    pub forms: Vec<Form>,
    pub rules: Vec<Rule>, // classList özgarişida qayta uslublaş uçun
    pub need: (bool, bool, bool), // css::needs(rules): atributlar, oldingi aka-ukalar, keyingilar soni
    pub svgs: Vec<String>,         // ichki <svg> belgilaşlari (src = "svg:N")
    pub details: Vec<bool>,        // <details> oçiqmi
    pub base: Option<String>,      // <base href>
    pub refresh: Option<(u32, String)>, // <meta http-equiv=refresh>
    pub hovered: Vec<u16>,         // siçqonça ostidagi element va uning ajdodlari (:hover)
    pub media_on: Vec<bool>,       // @media qoidalarining tahlil paytidagi holati
    pub src: String,               // @media bölsa: qayta tahlil uçun HTML manba
    pub extra_css: String,         // … va tashqi CSS
    pub canvases: Vec<crate::canvas::Canvas>, // <canvas> buferlari (src = "canvas:N")
    pub fx: Vec<ElFx>,  // transform / transition / animation / sticky li elementlar
    pub kf: Vec<Kf>,    // @keyframes
    pub bgurls: Vec<String>, // CSS background-image manzillari (yuklanadi)
    pub focused: u16,   // :focus — fokusdagi element (NO_EL — yöq)
    /// Hujjatdan uzilgan elementlar (removeChild / remove): (element, bloklari, satr içidami)
    pub stash: Vec<(u16, Vec<Block>, bool)>,
    /// <template> elementlari tarkibi (element, HTML)
    pub tmpl: Vec<(u16, String)>,
    /// <video> elementlari (canvas orqali çiziladi; GUI dekodlaydi, JS boşqaradi)
    pub videos: Vec<VideoEl>,
}

/// Uzilgan elementning otasi (hujjatda emas, lekin qayta qöşiliş mumkin).
pub const DETACHED: u16 = u16::MAX - 1;

/// `a` element `e` içidami — elementlar ro'yxati böyiça (Doc ni qarzga olmasdan).
fn wi(elems: &[ElInfo], a: u16, e: u16) -> bool {
    let mut cur = a;
    let mut n = 0;
    while cur != NO_EL && cur != DETACHED && n < 512 {
        if cur == e {
            return true;
        }
        cur = elems.get(cur as usize).map(|x| x.parent).unwrap_or(NO_EL);
        n += 1;
    }
    false
}


/// <video> holati: HTML atributlari + ijro holati (GUI va JS birgalikda özgartiradi).
#[derive(Clone, Debug, Default)]
pub struct VideoEl {
    pub el: u16,
    pub canvas: usize,
    pub src: String,
    pub poster: String,
    pub controls: bool,
    pub autoplay: bool,
    pub looping: bool,
    pub muted: bool,
    pub playing: bool,
    pub ended: bool,
    /// Joriy vaqt va davomiylik (ms); 0 — nomaʼlum
    pub cur_ms: u64,
    pub dur_ms: u64,
    /// JS currentTime = … sörovi
    pub seek: Option<u64>,
    /// 0 — yuklanmoqda, 1 — tayyor, 2 — xato / qöllanmaydigan format
    pub state: u8,
    pub vw: u16,
    pub vh: u16,
    pub volume: f32,
    /// JS dan kelgan buyruqlar (play/pause) — GUI hodisalarni yuboradi
    pub dirty: bool,
}

pub fn is_void(tag: &str) -> bool {
    VOID.contains(&tag)
}

pub fn esc_text(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
pub fn esc_attr(t: &str) -> String {
    t.replace('&', "&amp;").replace('"', "&quot;")
}

/// Effekt holati: transform, şaffoflik, rang, fon.
#[derive(Clone, Copy, PartialEq)]
pub struct FxV {
    pub tf: css::Tf,
    pub op: f32,
    pub color: Option<u32>,
    pub bg: Option<u32>,
}

/// Effektli element: transition (from → to, t0 dan boşlab), animation, position: sticky (top, CSS px).
#[derive(Clone, Copy)]
pub struct ElFx {
    pub el: u16,
    pub ser: u32,
    pub ser_end: u32, // avlodlar seriyalari: ser..=ser_end (0 — hali yopilmagan)
    pub el_end: u16,  // avlod elementlar: el..=el_end
    pub filt: Option<css::Filt>,
    pub tr: Option<css::Trans>,
    pub an: Option<css::Anim>,
    pub sticky: Option<f32>,
    pub from: FxV,
    pub to: FxV,
    pub t0: u64,
}

/// @keyframes kadri: joy (0..1) va qiymatlar (berilganlari).
#[derive(Clone, Copy)]
pub struct KfFrame {
    pub at: f32,
    pub tf: Option<css::Tf>,
    pub op: Option<f32>,
    pub color: Option<u32>,
    pub bg: Option<u32>,
    pub ease: Option<css::Ease>,
}

pub struct Kf {
    pub name: u64,
    pub frames: Vec<KfFrame>,
}

/// counter() joy belgilarini hisoblagiç qiymatlari bilan almaştiradi.
fn fill_counters(t: &str, m: &BTreeMap<u64, i32>) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(i) = rest.find('\u{E000}') {
        out.push_str(&rest[..i]);
        let after = &rest[i + '\u{E000}'.len_utf8()..];
        let Some(e) = after.find('\u{E001}') else { break };
        let body = &after[..e];
        let (h, st) = body.split_once(':').unwrap_or((body, "1"));
        let n = u64::from_str_radix(h, 16).ok().and_then(|h| m.get(&h).copied()).unwrap_or(0);
        match st.chars().next().unwrap_or('1') {
            '-' => {}
            '1' => out.push_str(&alloc::format!("{}", n)),
            c => out.push_str(list_marker(n, c).trim_end_matches('.')),
        }
        rest = &after[e + '\u{E001}'.len_utf8()..];
    }
    out.push_str(rest);
    out
}

/// Animatsiya / transition boşlanişidan beri vaqt uçun soat (ms).
pub fn now_ms() -> u64 {
    crate::timer::uptime_ms()
}

impl FxV {
    fn of(st: &Sty) -> FxV {
        FxV { tf: st.tf.unwrap_or(css::Tf::ID), op: st.opacity, color: st.color, bg: st.bg }
    }
    /// Ikki holat orasidagi qiymat (t = 0..1); ranglar faqat ikkalasi bölsa aralaşadi.
    pub fn lerp(a: &FxV, b: &FxV, t: f32) -> FxV {
        let col = |x: Option<u32>, y: Option<u32>| match (x, y) {
            (Some(x), Some(y)) => Some(mix_rgb(x, y, t)),
            _ => if t < 0.5 { x } else { y },
        };
        FxV { tf: css::Tf::lerp(&a.tf, &b.tf, t), op: a.op + (b.op - a.op) * t, color: col(a.color, b.color), bg: col(a.bg, b.bg) }
    }
}

/// RGB aralaşma: t = 0 — a, 1 — b.
pub fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |sh: u32| {
        let (x, y) = ((a >> sh & 255) as f32, (b >> sh & 255) as f32);
        ((x + (y - x) * t + 0.5) as u32).min(255) << sh
    };
    ch(16) | ch(8) | ch(0)
}

/// Qoidalardagi @keyframes larni yig'adi (kadrlar joy böyiça tartiblanadi).
pub fn collect_keyframes(rules: &[Rule]) -> Vec<Kf> {
    let mut out: Vec<Kf> = Vec::new();
    for r in rules.iter().filter(|r| r.sel.is_empty() && r.decls.len() >= 2 && r.decls[0].0 == "@kf") {
        let name = css::name_hash(&r.decls[0].1);
        let mut st = Sty::root();
        st.opacity = f32::NAN;
        let (mut tf, mut op, mut color, mut bg, mut ease) = (None, None, None, None, None);
        for (k, v) in &r.decls[2..] {
            match k.as_str() {
                "transform" | "translate" | "scale" | "rotate" => {
                    css::apply(&mut st, k, v, 16.0);
                    tf = Some(st.tf.unwrap_or(css::Tf::ID));
                }
                "opacity" => {
                    css::apply(&mut st, k, v, 16.0);
                    op = Some(st.opacity).filter(|o| !o.is_nan());
                }
                "color" => color = css::parse_color(v),
                "background" | "background-color" => {
                    css::apply(&mut st, "background-color", v, 16.0);
                    bg = st.bg;
                }
                "animation-timing-function" => ease = css::parse_ease(&v.to_ascii_lowercase()),
                _ => {}
            }
        }
        // Bir xil nomli @keyframes — oxirgisi ustun (yangi nom kelganda eskisi almaşadi)
        let idx = match out.iter().position(|k| k.name == name) {
            Some(i) => i,
            None => {
                out.push(Kf { name, frames: Vec::new() });
                out.len() - 1
            }
        };
        for at in r.decls[1].1.split(',').filter_map(|x| x.trim().parse::<f32>().ok()) {
            out[idx].frames.push(KfFrame { at, tf, op, color, bg, ease });
        }
    }
    for k in out.iter_mut() {
        k.frames.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(core::cmp::Ordering::Equal));
    }
    out
}

pub const NO_EL: u16 = u16::MAX;

impl Doc {
    pub fn empty() -> Doc {
        Doc { title: String::new(), blocks: Vec::new(), elems: Vec::new(), scripts: Vec::new(), bg: None, color: None, inputs: Vec::new(), forms: Vec::new(), rules: Vec::new(), svgs: Vec::new(), details: Vec::new(), base: None, refresh: None, hovered: Vec::new(), media_on: Vec::new(), src: String::new(), extra_css: String::new(), canvases: Vec::new(), need: (false, false, false), fx: Vec::new(), kf: Vec::new(), bgurls: Vec::new(), focused: NO_EL, stash: Vec::new(), tmpl: Vec::new(), videos: Vec::new() }
    }
    /// <details> ni oçadi / yopadi.
    pub fn toggle_details(&mut self, d: u16) {
        let Some(open) = self.details.get_mut(d as usize) else { return };
        *open = !*open;
        let o = *open;
        for b in self.blocks.iter_mut().filter(|b| b.det == d && !b.summary) {
            b.hidden = !o;
        }
    }
    /// Elementga tegişli forma maydoni (input / textarea).
    pub fn input_of(&self, el: usize) -> Option<usize> {
        self.inputs.iter().position(|i| i.el as usize == el)
    }
    pub fn find_id(&self, id: &str) -> Option<usize> {
        self.elems.iter().position(|e| e.id == id)
    }
    /// `a` element `e` içidami (yoki özimi)?
    pub fn within(&self, a: u16, e: u16) -> bool {
        let mut cur = a;
        let mut n = 0;
        while cur != NO_EL && n < 512 {
            if cur == e {
                return true;
            }
            cur = self.elems.get(cur as usize).map(|x| x.parent).unwrap_or(NO_EL);
            n += 1;
        }
        false
    }
    // ---------------- DOM daraxti (JS uçun) ----------------

    /// Element hujjatga ulanganmi (ajdodlari orasida uzilgan yöq).
    pub fn connected(&self, el: usize) -> bool {
        let mut cur = el as u16;
        let mut n = 0;
        while n < 512 {
            match cur {
                NO_EL => return true,
                DETACHED => return false,
                c => cur = self.elems.get(c as usize).map(|x| x.parent).unwrap_or(DETACHED),
            }
            n += 1;
        }
        false
    }
    /// Uzilgan element ildizining stash indeksi.
    fn stash_of(&self, el: usize) -> Option<usize> {
        let mut cur = el as u16;
        for _ in 0..512 {
            let p = self.elems.get(cur as usize)?.parent;
            if p == DETACHED {
                return self.stash.iter().rposition(|x| x.0 == cur);
            }
            if p == NO_EL {
                return None;
            }
            cur = p;
        }
        None
    }
    /// Bloklar ro'yxati: hujjatniki yoki uzilgan element zaxirasi.
    fn blocks_for(&self, el: usize) -> &Vec<Block> {
        match self.stash_of(el) {
            Some(i) => &self.stash[i].1,
            None => &self.blocks,
        }
    }
    /// Element tegişli birinçi blok (yoki uning span lari bor blok).
    fn first_block_in(&self, list: &[Block], el: usize) -> Option<usize> {
        let e = el as u16;
        list.iter().position(|b| wi(&self.elems, b.el, e) || b.spans.iter().any(|s| wi(&self.elems, s.el, e)))
    }
    fn last_block_in(&self, list: &[Block], el: usize) -> Option<usize> {
        let e = el as u16;
        list.iter().rposition(|b| wi(&self.elems, b.el, e) || b.spans.iter().any(|s| wi(&self.elems, s.el, e)))
    }
    /// Hujjat tartibidagi örni (aka-ukalarni saralaş uçun).
    fn order_key(&self, el: usize) -> usize {
        match self.first_block_in(self.blocks_for(el), el) {
            Some(k) => k * 4096 + (el & 4095),
            None => usize::MAX / 2 + el,
        }
    }
    /// Bevosita bola elementlar (hujjat tartibida).
    pub fn kids(&self, el: usize) -> Vec<usize> {
        let e = el as u16;
        let mut v: Vec<usize> = (0..self.elems.len()).filter(|&k| self.elems[k].parent == e && !matches!(self.elems[k].tag.as_str(), "#frame")).collect();
        if v.len() > 1 {
            let mut keyed: Vec<(usize, usize)> = v.iter().map(|&k| (self.order_key(k), k)).collect();
            keyed.sort();
            v = keyed.into_iter().map(|x| x.1).collect();
        }
        v
    }
    /// Element atributi (id / class / style ham).
    pub fn get_attr(&self, el: usize, name: &str) -> Option<String> {
        let e = self.elems.get(el)?;
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "id" if !e.id.is_empty() => return Some(e.id.clone()),
            "class" if !e.classes.is_empty() => return Some(e.classes.join(" ")),
            "style" if !e.style.is_empty() => return Some(e.style.clone()),
            "id" | "class" | "style" => {}
            _ => {}
        }
        if name == "value" {
            if let Some(k) = self.input_of(el) {
                return Some(self.inputs[k].value.clone());
            }
        }
        e.attrs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone())
    }
    /// Atributlar ro'yxati (tartib saqlanadi).
    pub fn attr_list(&self, el: usize) -> Vec<(String, String)> {
        let Some(e) = self.elems.get(el) else { return Vec::new() };
        let mut v: Vec<(String, String)> = Vec::new();
        if !e.id.is_empty() {
            v.push((String::from("id"), e.id.clone()));
        }
        if !e.classes.is_empty() {
            v.push((String::from("class"), e.classes.join(" ")));
        }
        if !e.style.is_empty() {
            v.push((String::from("style"), e.style.clone()));
        }
        for (k, val) in &e.attrs {
            if !matches!(k.as_str(), "id" | "class" | "style") {
                v.push((k.clone(), val.clone()));
            }
        }
        v
    }
    /// Atributni özgartiriş (id / class / style alohida maydonlarga).
    pub fn set_attr(&mut self, el: usize, name: &str, val: Option<&str>) {
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "id" => {
                if let Some(e) = self.elems.get_mut(el) {
                    e.id = String::from(val.unwrap_or(""));
                }
            }
            "class" => {
                if let Some(e) = self.elems.get_mut(el) {
                    e.classes = val.unwrap_or("").split_whitespace().map(String::from).collect();
                }
                self.restyle(el);
            }
            "style" => {
                if let Some(e) = self.elems.get_mut(el) {
                    e.style = String::from(val.unwrap_or(""));
                }
                for (k, v) in crate::css::parse_decls(val.unwrap_or("")) {
                    self.set_style(el, &k, &v);
                }
            }
            "hidden" => self.set_style(el, "display", if val.is_some() { "none" } else { "block" }),
            "src" if val.is_some() => {
                let v = String::from(val.unwrap_or(""));
                for b in self.blocks.iter_mut().filter(|b| b.el as usize == el && b.kind == Kind::Img) {
                    b.src = v.clone();
                }
            }
            "href" => {
                let l = val.map(String::from);
                let e = el as u16;
                for b in self.blocks.iter_mut() {
                    for sp in b.spans.iter_mut().filter(|sp| sp.el == e && sp.link.is_some()) {
                        sp.link = l.clone();
                    }
                }
            }
            "value" => {
                if let Some(k) = self.input_of(el) {
                    self.inputs[k].value = String::from(val.unwrap_or(""));
                }
            }
            _ => {}
        }
        if let Some(e) = self.elems.get_mut(el) {
            e.attrs.retain(|(k, _)| *k != name);
            if let Some(v) = val {
                e.attrs.push((name.clone(), String::from(v)));
            }
        }
        if self.need.0 && !matches!(name.as_str(), "class" | "style") {
            self.restyle(el);
        }
    }
    /// Tanlagiç elementga mosmi (to'liq CSS tanlagiçlari: avlod, bola, atribut, psevdo-klasslar).
    pub fn el_matches(&self, el: usize, sel: &[Vec<crate::css::Compound>]) -> bool {
        if el >= self.elems.len() {
            return false;
        }
        let ch = self.chain(el);
        let refs: Vec<ElRef> = ch
            .iter()
            .map(|&k| {
                let i = &self.elems[k];
                ElRef { tag: &i.tag, id: &i.id, classes: &i.classes, attrs: &i.attrs, nth: i.nth, after: i.after, after_t: i.after_t, empty: i.empty, hover: self.hovered.contains(&(k as u16)), focus: if self.focused as usize == k { 3 } else { 0 }, ..ElRef::default() }
            })
            .collect();
        let Some((me, anc)) = refs.split_last() else { return false };
        sel.iter().any(|c| crate::css::matches(c, me, anc))
    }
    /// Elementni hujjatdan uzish (bloklari zaxiraga — keyin qayta qöşiliş mumkin).
    pub fn detach(&mut self, el: usize) {
        if el >= self.elems.len() || self.elems[el].parent == DETACHED {
            return;
        }
        let e = el as u16;
        let si = self.stash_of(el);
        let list = match si {
            Some(i) => core::mem::take(&mut self.stash[i].1),
            None => core::mem::take(&mut self.blocks),
        };
        let mut keep = Vec::with_capacity(list.len());
        let mut taken = Vec::new();
        let mut inline = false;
        for mut b in list {
            if wi(&self.elems, b.el, e) {
                taken.push(b);
            } else if b.spans.iter().any(|s| wi(&self.elems, s.el, e)) {
                let mut t = b.clone();
                t.spans.retain(|s| wi(&self.elems, s.el, e));
                b.spans.retain(|s| !wi(&self.elems, s.el, e));
                taken.push(t);
                inline = true;
                if !b.spans.is_empty() || b.kind == Kind::Img {
                    keep.push(b);
                }
            } else {
                keep.push(b);
            }
        }
        match si {
            Some(i) => self.stash[i].1 = keep,
            None => self.blocks = keep,
        }
        self.stash.push((e, taken, inline));
        self.elems[el].parent = DETACHED;
        if self.focused != NO_EL && wi(&self.elems, self.focused, e) {
            self.focused = NO_EL;
        }
    }
    /// Qöşiş örni: `before` bolasi oldidan yoki `parent` oxiriga. (ro'yxat, indeks, satr içi bloki)
    fn insert_pos(&self, list: &[Block], parent: usize, before: Option<usize>, inline: bool) -> (usize, Option<(usize, usize)>) {
        if let Some(b) = before {
            if let Some(k) = self.first_block_in(list, b) {
                let whole = wi(&self.elems, list[k].el, b as u16);
                if !whole {
                    let sp = list[k].spans.iter().position(|s| wi(&self.elems, s.el, b as u16)).unwrap_or(0);
                    return (k, Some((k, sp)));
                }
                return (k, None);
            }
        }
        match self.last_block_in(list, parent) {
            Some(k) => {
                // ota satr içi element bölsa (span) — uning bloki oxiriga
                if !wi(&self.elems, list[k].el, parent as u16) {
                    let sp = list[k].spans.iter().rposition(|s| wi(&self.elems, s.el, parent as u16)).map(|x| x + 1).unwrap_or(list[k].spans.len());
                    return (k + 1, Some((k, sp)));
                }
                // satr içi bölak blok otaning öz satri oxiriga (p.append('matn'))
                if inline && list[k].el as usize == parent && list[k].kind != Kind::Img && list[k].kind != Kind::Hr {
                    return (k + 1, Some((k, list[k].spans.len())));
                }
                (k + 1, None)
            }
            None => {
                let e = parent as u16;
                let at = (0..list.len()).find(|&k| list[k].el != NO_EL && list[k].el > e && !wi(&self.elems, list[k].el, e)).unwrap_or(list.len());
                (at, None)
            }
        }
    }
    /// Bloklarni joylaş (hujjatga yoki uzilgan ota zaxirasiga).
    fn place(&mut self, parent: usize, before: Option<usize>, mut blocks: Vec<Block>, inline: bool) {
        let si = self.stash_of(parent).or_else(|| if self.elems.get(parent).is_some_and(|x| x.parent == DETACHED) { self.stash.iter().rposition(|x| x.0 as usize == parent) } else { None });
        let mut list = match si {
            Some(i) => core::mem::take(&mut self.stash[i].1),
            None => core::mem::take(&mut self.blocks),
        };
        let (at, span_at) = self.insert_pos(&list, parent, before, inline);
        match (inline, span_at) {
            (true, Some((k, sp))) => {
                let spans: Vec<Span> = blocks.into_iter().flat_map(|b| b.spans).collect();
                let sp = sp.min(list[k].spans.len());
                list[k].spans.splice(sp..sp, spans);
            }
            _ => {
                // satr içi bölakni ota satri içiga qöşa olmasak — alohida blok (ota uslubi bilan)
                if let Some(t) = at.checked_sub(1).and_then(|k| list.get(k)).or(list.get(at)) {
                    for b in blocks.iter_mut().filter(|b| b.bg.is_none()) {
                        b.bg = t.bg;
                        b.bgk = t.bgk;
                    }
                }
                let at = at.min(list.len());
                list.splice(at..at, blocks);
            }
        }
        match si {
            Some(i) => self.stash[i].1 = list,
            None => self.blocks = list,
        }
    }
    /// Mavjud elementni `parent` ga (before oldidan) köçiriş. false — mumkin emas (aylanma).
    pub fn attach(&mut self, el: usize, parent: usize, before: Option<usize>) -> bool {
        if el >= self.elems.len() || parent >= self.elems.len() || el == parent || wi(&self.elems, parent as u16, el as u16) {
            return false;
        }
        if before == Some(el) {
            return true;
        }
        self.detach(el);
        let Some(si) = self.stash.iter().rposition(|x| x.0 as usize == el) else { return false };
        let (_, blocks, inline) = self.stash.remove(si);
        self.elems[el].parent = parent as u16;
        self.place(parent, before, blocks, inline);
        true
    }
    /// HTML bölagini `parent` ga (before oldidan) qöşiş; qaytaradi — yangi elementlar oralig'i.
    pub fn insert_html(&mut self, parent: usize, before: Option<usize>, src: &str) -> core::ops::Range<usize> {
        let e = parent as u16;
        let mut d = parse_frag(src, &self.rules);
        let off = self.elems.len() as u16;
        for x in d.elems.iter_mut() {
            x.parent = if x.parent == NO_EL { e } else { x.parent + off };
        }
        let list = self.blocks_for(parent);
        let tmpl = self.last_block_in(list, parent).map(|k| list[k].clone());
        let sbase = self.blocks.iter().map(|b| b.flex.max(b.fcol)).max().unwrap_or(0) + 1;
        // fragment quti seriyalari hujjatdagilar bilan to'qnaşmasin
        let qser = self.blocks.iter().flat_map(|b| b.outer.iter().map(|c| c.ser).chain(core::iter::once(b.bgk))).max().unwrap_or(0) + 1;
        let only_inline = d.blocks.len() == 1 && d.blocks[0].kind == Kind::P && d.blocks[0].el == NO_EL;
        for b in d.blocks.iter_mut() {
            // anonim blok (bölakning ota elementga tegişli satr içi matni) ota qutisini meros oladi;
            // yangi elementning öz bloki esa öz chegarasi/padding/radiusini saqlaydi
            let anon = b.el == NO_EL;
            let own = !anon && b.bgk != 0;
            b.el = if b.el == NO_EL { e } else { b.el + off };
            for sp in b.spans.iter_mut() {
                sp.el = if sp.el == NO_EL { e } else { sp.el + off };
            }
            if b.flex != 0 && tmpl.as_ref().is_none_or(|t| t.flex != b.flex) {
                b.flex += sbase;
            }
            if b.fcol != 0 {
                b.fcol += sbase;
            }
            if let Some(t) = &tmpl {
                if b.bg.is_none() && !own {
                    b.bg = t.bg;
                    b.bgk = t.bgk;
                    b.grad = t.grad;
                }
                if b.color.is_none() {
                    b.color = t.color;
                }
                if b.flex == 0 && b.fcol == 0 && own {
                    // öz qutisi (fon/chegara) bor yangi element: ota zanjiri taşqi qutilarga, öz qutisi saqlanadi
                    let soff = qser;
                    let mut ch = t.chain();
                    for c in b.outer.iter_mut() {
                        c.ser += soff;
                    }
                    ch.append(&mut b.outer);
                    b.outer = ch;
                    b.bgk += soff;
                    b.copy_pos(t);
                } else if b.flex == 0 && b.fcol == 0 {
                    b.shadow = t.shadow;
                    b.outer = t.outer.clone();
                    b.pad = t.pad;
                    b.bw = t.bw;
                    b.bc = t.bc;
                    b.radius = t.radius;
                    b.maxw = t.maxw;
                    b.wpx = t.wpx;
                    b.center = t.center;
                    b.flex = t.flex;
                    b.fcol = t.fcol;
                    b.fmode = t.fmode;
                    b.fgap = t.fgap;
                    b.gcols = t.gcols;
                    b.fw = t.fw;
                    b.fwpx = t.fwpx;
                    b.copy_pos(t);
                }
            }
        }
        self.adopt_canvases(&mut d);
        let n = d.elems.len();
        // böş elementlar (bloksiz): körinmas belgi-blok — tartibi va keyingi tarkib örni saqlansin
        if d.blocks.is_empty() {
            if let Some(t) = tmpl.clone().or_else(|| self.blocks.first().cloned()) {
                for (k, x) in d.elems.iter().enumerate() {
                    if x.parent == e {
                        d.blocks.push(Block { kind: Kind::P, spans: Vec::new(), hidden: true, el: off + k as u16, src: String::new(), ..t.clone() });
                    }
                }
            }
        }
        self.elems.extend(d.elems);
        self.place(parent, before, d.blocks, only_inline);
        off as usize..off as usize + n
    }
    /// Elementning HTML ko'rinişi (outer — teg bilan, aks holda — faqat içi).
    pub fn html_of(&self, el: usize, outer: bool) -> String {
        let e = el as u16;
        let Some(info) = self.elems.get(el) else { return String::new() };
        let mut out = String::new();
        let open_tag = |k: usize, out: &mut String| {
            let i = &self.elems[k];
            out.push('<');
            out.push_str(&i.tag);
            for (n, v) in self.attr_list(k) {
                out.push(' ');
                out.push_str(&n);
                out.push_str("=\"");
                out.push_str(&esc_attr(&v));
                out.push('"');
            }
            out.push('>');
        };
        let mut stack: Vec<usize> = Vec::new();
        if outer {
            open_tag(el, &mut out);
        }
        // ajdodlar yöli: e dan (qöşilmagan) x gaça
        let path = |x: u16| -> Vec<usize> {
            let mut p = Vec::new();
            let mut c = x;
            let mut n = 0;
            while c != e && c != NO_EL && c != DETACHED && n < 256 {
                p.push(c as usize);
                c = self.elems.get(c as usize).map(|i| i.parent).unwrap_or(NO_EL);
                n += 1;
            }
            p.reverse();
            p
        };
        let go = |x: u16, out: &mut String, stack: &mut Vec<usize>| {
            let p = path(x);
            let common = stack.iter().zip(p.iter()).take_while(|(a, b)| a == b).count();
            while stack.len() > common {
                let k = stack.pop().unwrap_or(0);
                out.push_str("</");
                out.push_str(&self.elems[k].tag);
                out.push('>');
            }
            for &k in &p[common..] {
                open_tag(k, out);
                if !VOID.contains(&self.elems[k].tag.as_str()) {
                    stack.push(k);
                }
            }
        };
        let list = self.blocks_for(el);
        let tag_void = VOID.contains(&info.tag.as_str());
        let mut prev_block: Option<u16> = None;
        for b in list.iter() {
            let whole = wi(&self.elems, b.el, e);
            if !whole && !b.spans.iter().any(|s| wi(&self.elems, s.el, e)) {
                continue;
            }
            if whole {
                if prev_block.is_some_and(|pb| pb == b.el) && stack.last().is_some_and(|&t| t == b.el as usize) {
                    // bir elementning bir necha bloki (masalan, <br> bilan ajratilgan)
                } else {
                    go(b.el, &mut out, &mut stack);
                }
                prev_block = Some(b.el);
                if b.kind == Kind::Img {
                    if b.el != e && !self.elems.get(b.el as usize).is_some_and(|i| i.tag == "img") {
                        out.push_str(&alloc::format!("<img src=\"{}\">", esc_attr(&b.src)));
                    }
                    continue;
                }
                if b.kind == Kind::Hr {
                    if !self.elems.get(b.el as usize).is_some_and(|i| i.tag == "hr") || b.el == e {
                        out.push_str("<hr>");
                    }
                    continue;
                }
            }
            for sp in &b.spans {
                if !wi(&self.elems, sp.el, e) {
                    continue;
                }
                go(sp.el, &mut out, &mut stack);
                if sp.br {
                    out.push_str("<br>");
                } else {
                    out.push_str(&esc_text(&sp.text));
                }
            }
        }
        while let Some(k) = stack.pop() {
            out.push_str("</");
            out.push_str(&self.elems[k].tag);
            out.push('>');
        }
        if outer && !tag_void {
            out.push_str("</");
            out.push_str(&info.tag);
            out.push('>');
        }
        out
    }

    /// Elementning matni (barça avlodlari bilan).
    pub fn text_of(&self, el: usize) -> String {
        let e = el as u16;
        let mut out = String::new();
        for b in self.blocks_for(el) {
            for s in b.spans.iter().filter(|s| self.within(s.el, e)) {
                out.push_str(&s.text);
            }
        }
        out
    }
    /// Element tarkibini almaştiradi: matn (textContent) yoki HTML (innerHTML).
    pub fn set_content(&mut self, el: usize, text: &str, html: bool) {
        let e = el as u16;
        // 0) Jadval qismlari (table/thead/tbody/tfoot/tr): fragment jadval konteksida tahlil qilinadi
        //    (<tr>/<td> teglari jadvaldan tashqarida tushib qolmasin); element böş bölsa ham ishlaydi.
        let tag = self.elems.get(el).map(|x| x.tag.clone()).unwrap_or_default();
        if html && matches!(tag.as_str(), "table" | "thead" | "tbody" | "tfoot" | "tr") {
            let wrapped = if tag == "tr" { alloc::format!("<table><tr>{}</tr></table>", text) } else { alloc::format!("<table>{}</table>", text) };
            let mut d = parse_frag(&wrapped, &self.rules);
            let off = self.elems.len() as u16;
            for x in d.elems.iter_mut() {
                x.parent = if x.parent == NO_EL { e } else { x.parent + off };
            }
            let remap = |v: u16| if v == NO_EL { e } else { v + off };
            // flex/joylaşuv seriyalari fragmentda 1 dan boşlanadi — hujjatdagilar bilan to'qnaşmasin
            let sbase = self.blocks.iter().map(|b| b.flex.max(b.fcol)).max().unwrap_or(0) + 1;
            for b in d.blocks.iter_mut() {
                b.el = remap(b.el);
                if b.flex != 0 {
                    b.flex += sbase;
                }
                if b.fcol != 0 {
                    b.fcol += sbase;
                }
                for sp in b.spans.iter_mut() {
                    sp.el = remap(sp.el);
                }
            }
            self.adopt_canvases(&mut d);
            self.elems.extend(d.elems);
            let range: Vec<usize> = (0..self.blocks.len()).filter(|&k| self.within(self.blocks[k].el, e)).collect();
            let at = match range.first() {
                Some(&f) => f,
                // böş element: hujjat tartibida undan keyingi birinçi blok oldiga
                None => (0..self.blocks.len()).find(|&k| self.blocks[k].el != NO_EL && self.blocks[k].el > e && !self.within(self.blocks[k].el, e)).unwrap_or(self.blocks.len()),
            };
            for k in range.iter().rev() {
                self.blocks.remove(*k);
            }
            let at = at.min(self.blocks.len());
            self.blocks.splice(at..at, d.blocks);
            return;
        }
        // 1) Blok darajasidagi element: içidagi barça bloklar → yangisi
        let range: Vec<usize> = (0..self.blocks.len()).filter(|&k| self.within(self.blocks[k].el, e)).collect();
        if let (Some(&first), Some(&last)) = (range.first(), range.last()) {
            let is_block = self.blocks[first].el == e || range.len() > 1 || self.blocks[first].spans.iter().all(|s| self.within(s.el, e));
            if is_block {
                let tmpl = self.blocks[first].clone();
                let base_el = tmpl.el;
                let mut new_blocks: Vec<Block> = if html {
                    let mut d = parse_frag(text, &self.rules);
                    let off = self.elems.len() as u16;
                    for x in d.elems.iter_mut() {
                        x.parent = if x.parent == NO_EL { e } else { x.parent + off };
                    }
                    let remap = |v: u16| if v == NO_EL { e } else { v + off };
                    let qser = self.blocks.iter().flat_map(|b| b.outer.iter().map(|c| c.ser).chain(core::iter::once(b.bgk))).max().unwrap_or(0) + 1;
                    for b in d.blocks.iter_mut() {
                        let own = b.el != NO_EL && b.bgk != 0 && b.flex == 0 && b.fcol == 0;
                        b.el = remap(b.el);
                        for sp in b.spans.iter_mut() {
                            sp.el = remap(sp.el);
                        }
                        if own {
                            // yangi elementning öz qutisi (fon, chegara, radius) saqlanadi; ota zanjiri — taşqi
                            let mut ch = tmpl.chain();
                            for c in b.outer.iter_mut() {
                                c.ser += qser;
                            }
                            ch.append(&mut b.outer);
                            b.outer = ch;
                            b.bgk += qser;
                            b.flex = tmpl.flex;
                            b.fcol = tmpl.fcol;
                            b.fmode = tmpl.fmode;
                            b.fgap = tmpl.fgap;
                            b.gcols = tmpl.gcols;
                            b.fw = tmpl.fw;
                            b.fwpx = tmpl.fwpx;
                            b.copy_pos(&tmpl);
                            if b.color.is_none() {
                                b.color = tmpl.color;
                            }
                            continue;
                        }
                        if b.bg.is_none() {
                            b.bg = tmpl.bg;
                            b.bgk = tmpl.bgk;
                            b.grad = tmpl.grad;
                        }
                        b.shadow = tmpl.shadow;
                        b.flex = tmpl.flex;
                        b.fcol = tmpl.fcol;
                        b.fmode = tmpl.fmode;
                        b.fgap = tmpl.fgap;
                        b.gcols = tmpl.gcols;
                        b.fw = tmpl.fw;
                        b.fwpx = tmpl.fwpx;
                        b.copy_pos(&tmpl);
                        b.outer = tmpl.outer.clone();
                        b.pad = tmpl.pad;
                        b.bw = tmpl.bw;
                        b.bc = tmpl.bc;
                        b.radius = tmpl.radius;
                        b.maxw = tmpl.maxw;
                        b.wpx = tmpl.wpx;
                        b.center = tmpl.center;
                        if b.color.is_none() {
                            b.color = tmpl.color;
                        }
                    }
                    self.adopt_canvases(&mut d);
                    self.elems.extend(d.elems);
                    d.blocks
                } else {
                    Vec::new()
                };
                if new_blocks.is_empty() {
                    let mut b = tmpl.clone();
                    let sp = tmpl.spans.iter().find(|s| !s.br && s.input == NO_EL).cloned().unwrap_or(Span {
                        text: String::new(), link: None, bold: false, code: false, br: false, color: None, size: tmpl.size, el: base_el, button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
                    let lines: Vec<&str> = text.split('\n').collect();
                    b.spans.clear();
                    for (k, l) in lines.iter().enumerate() {
                        if k > 0 {
                            b.spans.push(Span { text: String::new(), br: true, ..sp.clone() });
                        }
                        b.spans.push(Span { text: String::from(*l), br: false, el: base_el, input: NO_EL, ..sp.clone() });
                    }
                    new_blocks.push(b);
                }
                // Faqat ketma-ket oraliqni almaştiramiz
                let last = if range.windows(2).all(|w| w[1] == w[0] + 1) { last } else { first };
                self.blocks.splice(first..=last, new_blocks);
                return;
            }
        }
        // 2) Qator içidagi element (span, b, a…)
        let plain = if html { strip_tags(text) } else { String::from(text) };
        for bi in 0..self.blocks.len() {
            let pos: Vec<usize> = (0..self.blocks[bi].spans.len()).filter(|&k| self.within(self.blocks[bi].spans[k].el, e)).collect();
            if let Some(&first) = pos.first() {
                let b = &mut self.blocks[bi];
                b.spans[first].text = plain.clone();
                b.spans[first].el = e;
                let mut k = 0;
                b.spans.retain(|_| {
                    let keep = !pos.contains(&k) || k == first;
                    k += 1;
                    keep
                });
                return;
            }
        }
        // 3) Bloksiz böş element (masalan, tahlilda böş qolgan <x-y></x-y>): tarkib yangi qöşiladi
        if !text.is_empty() && self.elems.get(el).is_some_and(|x| x.parent != DETACHED) && self.stash_of(el).is_none() {
            let src = if html { String::from(text) } else { esc_text(text) };
            let par = self.elems[el].parent;
            // keyingi aka-uka element (yöq bölsa — ota elementning keyingisi va h.k.): uning birinçi
            // bölagi oldiga joylaymiz
            let present = |me: &Self, x: u16| me.blocks.iter().any(|b| me.within(b.el, x) || b.spans.iter().any(|sp| me.within(sp.el, x)));
            let mut cur = e;
            let mut anchor: Option<u16> = None;
            for _ in 0..64 {
                let Some(p) = self.elems.get(cur as usize).map(|x| x.parent) else { break };
                if p == NO_EL || p == DETACHED {
                    break;
                }
                let nx = (cur as usize + 1..self.elems.len()).filter(|&k| self.elems[k].parent == p).find(|&k| present(self, k as u16));
                if let Some(k) = nx {
                    anchor = Some(k as u16);
                    break;
                }
                cur = p;
            }
            let mut at: Option<(usize, usize)> = None;
            if let Some(x) = anchor {
                'f: for (bi, b) in self.blocks.iter().enumerate() {
                    if self.within(b.el, x) {
                        at = Some((bi, 0));
                        break;
                    }
                    for (k, sp) in b.spans.iter().enumerate() {
                        if self.within(sp.el, x) {
                            at = Some((bi, k));
                            break 'f;
                        }
                    }
                }
            }
            let mut d = parse_frag(&src, &self.rules);
            let off = self.elems.len() as u16;
            for x in d.elems.iter_mut() {
                x.parent = if x.parent == NO_EL { e } else { x.parent + off };
            }
            let remap = |v: u16| if v == NO_EL { e } else { v + off };
            for b in d.blocks.iter_mut() {
                b.el = remap(b.el);
                for sp in b.spans.iter_mut() {
                    sp.el = remap(sp.el);
                }
            }
            let inline_only = d.blocks.len() == 1 && d.blocks[0].kind == Kind::P && d.blocks[0].el == e;
            self.adopt_canvases(&mut d);
            self.elems.extend(d.elems);
            let (bi, k) = at.unwrap_or((self.blocks.len(), 0));
            // ota blokining davomi (satr içida): oldingi blok ota elementniki bölsa — uning oxiriga
            let prev_is_parent = k == 0 && bi > 0 && self.blocks[bi - 1].el == par;
            if inline_only && k > 0 {
                let spans = core::mem::take(&mut d.blocks[0].spans);
                self.blocks[bi].spans.splice(k..k, spans);
            } else if inline_only && prev_is_parent {
                let spans = core::mem::take(&mut d.blocks[0].spans);
                self.blocks[bi - 1].spans.extend(spans);
            } else {
                if let Some(t) = bi.checked_sub(1).and_then(|k| self.blocks.get(k)).cloned() {
                    for b in d.blocks.iter_mut() {
                        if b.color.is_none() {
                            b.color = t.color;
                        }
                        b.copy_pos(&t);
                        b.flex = t.flex;
                        b.fcol = t.fcol;
                        b.fmode = t.fmode;
                        b.fgap = t.fgap;
                        b.fw = t.fw;
                        b.fwpx = t.fwpx;
                    }
                }
                let bi = bi.min(self.blocks.len());
                self.blocks.splice(bi..bi, d.blocks);
            }
        }
    }
    /// JS: element.style.X = v — elementning blok/bölaklariga qöllanadi.
    pub fn set_style(&mut self, el: usize, prop: &str, val: &str) {
        let e = el as u16;
        let prop = css::kebab(prop);
        let low = val.to_ascii_lowercase();
        for bi in 0..self.blocks.len() {
            let whole = self.within(self.blocks[bi].el, e);
            let owner = self.blocks[bi].el == e;
            let inside: Vec<bool> = self.blocks[bi].spans.iter().map(|sp| self.within(sp.el, e)).collect();
            let b = &mut self.blocks[bi];
            if whole {
                match prop.as_str() {
                    "display" => b.hidden = low == "none",
                    "background" | "background-color" | "background-image" if owner => {
                        if low.contains("gradient(") {
                            if let Some(g) = css::parse_gradient(&low) {
                                (b.grad, b.bg) = (Some(g), Some(g.stops[0].0));
                            }
                        } else if prop != "background-image" {
                            (b.grad, b.bg) = (None, css::parse_color(val));
                        } else if low.trim() == "none" {
                            b.grad = None;
                        }
                    }
                    "box-shadow" if owner => b.shadow = css::parse_shadow(&low),
                    "text-align" if owner => {
                        let mut st = Sty::root();
                        st.rtl = b.rtl;
                        css::apply(&mut st, "text-align", val, b.size);
                        b.align = css::resolve_align(st.align, b.rtl);
                    }
                    "direction" if owner => b.rtl = low == "rtl",
                    "color" => b.color = css::parse_color(val),
                    "font-size" => {
                        let mut st = Sty::root();
                        css::apply(&mut st, "font-size", val, b.size);
                        b.size = st.size;
                    }
                    _ => {}
                }
            }
            for (k, sp) in b.spans.iter_mut().enumerate() {
                if !(whole || inside[k]) {
                    continue;
                }
                match prop.as_str() {
                    "color" => sp.color = css::parse_color(val),
                    "font-weight" => sp.bold = low == "bold" || low.parse::<u32>().is_ok_and(|n| n >= 600),
                    "font-size" => {
                        let mut st = Sty::root();
                        css::apply(&mut st, "font-size", val, sp.size);
                        sp.size = st.size;
                    }
                    _ => {}
                }
            }
        }
    }
    /// Fragment (innerHTML / append) dagi <canvas> buferlarini asosiy hujjatga
    /// köçiradi va bloklardagi "canvas:N" raqamlarini yangilaydi.
    fn adopt_canvases(&mut self, d: &mut Doc) {
        for b in d.blocks.iter_mut() {
            let Some(n) = b.src.strip_prefix("canvas:").and_then(|n| n.parse::<usize>().ok()) else { continue };
            match d.canvases.get_mut(n) {
                Some(cv) if self.canvases.len() < 16 => {
                    let mut c = core::mem::replace(cv, crate::canvas::Canvas::new(NO_EL, 1, 1));
                    c.el = b.el;
                    b.src = alloc::format!("canvas:{}", self.canvases.len());
                    self.canvases.push(c);
                }
                _ => b.src.clear(),
            }
        }
    }
    /// JS: appendChild / insertAdjacentHTML — HTML ni element oxiriga qöşadi.
    pub fn append_into(&mut self, el: usize, src: &str) {
        let e = el as u16;
        let last = (0..self.blocks.len()).rev().find(|&k| self.within(self.blocks[k].el, e));
        let mut d = parse_frag(src, &self.rules);
        let off = self.elems.len() as u16;
        for x in d.elems.iter_mut() {
            x.parent = if x.parent == NO_EL { e } else { x.parent + off };
        }
        let tmpl = last.map(|k| self.blocks[k].clone());
        for b in d.blocks.iter_mut() {
            b.el = if b.el == NO_EL { e } else { b.el + off };
            for sp in b.spans.iter_mut() {
                sp.el = if sp.el == NO_EL { e } else { sp.el + off };
            }
            if let Some(t) = &tmpl {
                if b.bg.is_none() {
                    b.bg = t.bg;
                    b.bgk = t.bgk;
                    b.grad = t.grad;
                }
                b.shadow = t.shadow;
                b.outer = t.outer.clone();
                b.pad = t.pad;
                b.bw = t.bw;
                b.bc = t.bc;
                b.radius = t.radius;
                b.maxw = t.maxw;
                b.wpx = t.wpx;
                b.center = t.center;
                b.flex = t.flex;
                b.fcol = t.fcol;
                b.fmode = t.fmode;
                b.fgap = t.fgap;
                b.gcols = t.gcols;
                b.fw = t.fw;
                b.fwpx = t.fwpx;
                b.copy_pos(t);
            }
        }
        self.adopt_canvases(&mut d);
        self.elems.extend(d.elems);
        let at = last.map(|k| k + 1).unwrap_or(self.blocks.len());
        self.blocks.splice(at..at, d.blocks);
    }
    /// Element zanjiri: ildizdan elementning özigaça (elems indekslari).
    fn chain(&self, el: usize) -> Vec<usize> {
        let mut ch = Vec::new();
        let mut k = el;
        while k < self.elems.len() && ch.len() < 512 {
            ch.push(k);
            let p = self.elems[k].parent as usize;
            if p == NO_EL as usize || p >= k {
                break;
            }
            k = p;
        }
        ch.reverse();
        ch
    }
    /// Elementning hisoblangan uslubi: ajdodlar zanjiri böyiça (meros, avlod tanlagiçlari, :hover bilan).
    fn style_of(&self, el: usize) -> Sty {
        let ch = self.chain(el);
        let mut parent = Sty::root();
        let mut pvars = css::no_vars();
        let mut anc: Vec<ElRef> = Vec::new();
        // oldingi aka-ukalar (faqat +, ~, :nth-of-type bölsa): bir xil otali, oldinroq ro'yxatga olinganlar
        let prevs: Vec<Vec<ElRef>> = ch
            .iter()
            .map(|&k| {
                if !self.need.1 {
                    return Vec::new();
                }
                let par = self.elems[k].parent;
                let mut v: Vec<ElRef> = self.elems[..k]
                    .iter()
                    .rev()
                    .filter(|e| e.parent == par)
                    .take(512)
                    .map(|e| ElRef { tag: &e.tag, id: &e.id, classes: &e.classes, attrs: &e.attrs, ..ElRef::default() })
                    .collect();
                v.reverse();
                v
            })
            .collect();
        // :has() — zanjirdagi har element uçun avlodlar (faqat qoidalarda :has bölsa)
        let want_desc = css::has_has(&self.rules);
        let descs: Vec<Vec<(ElRef, bool)>> = ch
            .iter()
            .map(|&k| {
                if !want_desc {
                    return Vec::new();
                }
                let mut v = Vec::new();
                let mut j = k + 1;
                while j < self.elems.len() && v.len() < 800 && self.within(j as u16, k as u16) {
                    let e = &self.elems[j];
                    v.push((ElRef { tag: &e.tag, id: &e.id, classes: &e.classes, attrs: &e.attrs, ..ElRef::default() }, e.parent as usize == k));
                    j += 1;
                }
                v
            })
            .collect();
        let foc = self.focused;
        for (ci, &k) in ch.iter().enumerate() {
            let info = &self.elems[k];
            let focus = if foc == NO_EL { 0 } else if foc as usize == k { 3 } else if self.within(foc, k as u16) { 2 } else { 0 };
            let me = ElRef { tag: &info.tag, id: &info.id, classes: &info.classes, hover: self.hovered.contains(&(k as u16)), attrs: &info.attrs, nth: info.nth, after: info.after, prev: &prevs[ci], focus, desc: &descs[ci], after_t: info.after_t, empty: info.empty };
            let inline = if info.style.is_empty() { None } else { Some(info.style.as_str()) };
            let (st, v) = css::compute_v(&parent, &pvars, &self.rules, &me, &anc, inline);
            if k == el {
                return st;
            }
            parent = st;
            pvars = v;
            anc.push(me);
        }
        parent
    }
    /// Siçqonça `el` ustida (NO_EL — hech narsa): :hover qoidalari tegişli elementlarga qayta qöllanadi.
    /// Qaytaradi: nimadir özgardimi.
    /// :has() — tahlildan keyin (avlodlar ma'lum): tegişli elementlar qayta uslublanadi.
    pub fn apply_has(&mut self) {
        if !css::has_has(&self.rules) {
            return;
        }
        let n = self.elems.len().min(6000);
        let mut todo: Vec<usize> = Vec::new();
        for k in 0..n {
            let e = &self.elems[k];
            let (own, kids) = css::has_target(&self.rules, &e.tag, &e.id, &e.classes);
            if own && !todo.contains(&k) {
                todo.push(k);
            }
            if kids {
                let mut j = k + 1;
                while j < n && self.within(j as u16, k as u16) {
                    if !todo.contains(&j) {
                        todo.push(j);
                    }
                    j += 1;
                }
            }
        }
        for k in todo.into_iter().take(3000) {
            self.restyle(k);
        }
    }
    /// :active (siçqonça bosildi / qöyib yuborildi) — hover ostidagi elementlar qayta uslublanadi.
    pub fn refresh_active(&mut self) -> bool {
        if self.hovered.is_empty() || !css::has_pseudo_kind(&self.rules, 0) {
            return false;
        }
        for k in self.hovered.clone() {
            self.restyle(k as usize);
        }
        true
    }
    /// :target — URL #fragment dagi element (va uning avlodlari) qayta uslublanadi.
    pub fn set_target(&mut self, id: &str) {
        css::set_target(id);
        if !css::has_pseudo_kind(&self.rules, 1) {
            return;
        }
        let ids: Vec<usize> = (0..self.elems.len()).filter(|&k| !id.is_empty() && self.elems[k].id == id).take(4).collect();
        for k in ids {
            let n = self.elems.len();
            self.restyle(k);
            let mut j = k + 1;
            while j < n && self.within(j as u16, k as u16) {
                self.restyle(j);
                j += 1;
            }
        }
    }
    /// Fokus (forma maydoni) özgardi: :focus / :focus-within qoidalari qayta qöllanadi.
    pub fn set_focus(&mut self, el: u16) -> bool {
        if el == self.focused {
            return false;
        }
        let old = self.focused;
        self.focused = el;
        if !css::has_focus(&self.rules) {
            return false;
        }
        let mut todo: Vec<usize> = Vec::new();
        for e in [old, el] {
            if e != NO_EL && (e as usize) < self.elems.len() {
                for k in self.chain(e as usize) {
                    if !todo.contains(&k) {
                        todo.push(k);
                    }
                }
            }
        }
        for k in todo {
            self.restyle(k);
        }
        true
    }
    pub fn set_hover(&mut self, el: u16) -> bool {
        let new: Vec<u16> = if el == NO_EL { Vec::new() } else { self.chain(el as usize).into_iter().map(|k| k as u16).collect() };
        if new == self.hovered {
            return false;
        }
        let (mut last, mut inner) = (false, false);
        for r in &self.rules {
            let (l, i) = css::hover_kind(r);
            last |= l;
            inner |= i;
        }
        let diff: Vec<u16> = self.hovered.iter().filter(|k| !new.contains(k)).chain(new.iter().filter(|k| !self.hovered.contains(k))).copied().collect();
        self.hovered = new;
        if !last && !inner {
            return false;
        }
        let mut todo: Vec<usize> = Vec::new();
        if last {
            todo.extend(diff.iter().map(|&k| k as usize));
        }
        if inner {
            // ".karta:hover p" — özgargan elementlarning avlodlari ham
            for k in 0..self.elems.len().min(20_000) {
                if diff.iter().any(|&d| d as usize != k && self.within(k as u16, d)) && !todo.contains(&k) {
                    todo.push(k);
                }
            }
        }
        let mut any = false;
        for k in todo {
            let hit = self.elems.get(k).is_some_and(|e| css::hover_hits(&self.rules, &e.tag, &e.id, &e.classes));
            if hit {
                self.restyle(k);
                any = true;
            }
        }
        any
    }
    /// classList / :hover özgardi: elementning qoidalari (rang, fon, ko'rinişi) qayta qöllanadi.
    pub fn restyle(&mut self, el: usize) {
        if el >= self.elems.len() {
            return;
        }
        let st = self.style_of(el);
        let e = el as u16;
        let base = Sty::root();
        // transition / animation: yangi maqsad holat; transition bölsa — joriy holatdan silliq ötiş
        if let Some(f) = self.fx.iter_mut().find(|f| f.el == e) {
            let now = now_ms();
            let to = FxV::of(&st);
            if to != f.to {
                f.from = match f.tr {
                    Some(tr) => {
                        let t = (now.saturating_sub(f.t0 + tr.delay as u64)) as f32 / tr.dur.max(1) as f32;
                        if t >= 1.0 { f.to } else { FxV::lerp(&f.from, &f.to, css::ease_at(&tr.ease, t)) }
                    }
                    None => to,
                };
                f.to = to;
                f.t0 = now;
            }
            f.tr = st.tr;
            if st.an.map(|a| a.name) != f.an.map(|a| a.name) {
                f.an = st.an;
                // yangi animatsiya — boşidan
                if st.an.is_some() {
                    f.t0 = now;
                }
            } else if let (Some(a), Some(n)) = (f.an.as_mut(), st.an) {
                a.paused = n.paused;
            }
        }
        for bi in 0..self.blocks.len() {
            let whole = self.blocks[bi].el == e;
            if whole {
                self.blocks[bi].hidden = st.hidden;
                if st.bg.is_some() || self.blocks[bi].bgk == 0 {
                    self.blocks[bi].bg = st.bg;
                }
            }
            for k in 0..self.blocks[bi].spans.len() {
                if whole || self.blocks[bi].spans[k].el == e {
                    let sp = &mut self.blocks[bi].spans[k];
                    sp.color = st.color;
                    sp.bold = st.bold;
                    if let Some(u) = st.underline {
                        sp.underline = u;
                    }
                    if st.size != base.size {
                        sp.size = st.size;
                    }
                    if st.invis {
                        sp.fx |= FX_INVIS;
                    } else {
                        sp.fx &= !FX_INVIS;
                    }
                }
            }
        }
        // Element qutisi (fon, çegara rangi): uning içidagi bloklarda (:focus-within, :has …)
        let ser = self.elems[el].ser;
        if ser != 0 {
            for b in self.blocks.iter_mut() {
                if b.bgk == ser {
                    b.bg = st.bg;
                    if st.bc.is_some() {
                        b.bc = st.bc;
                    }
                }
                for c in b.outer.iter_mut().filter(|c| c.ser == ser) {
                    c.bg = st.bg;
                    if st.bc.is_some() {
                        c.bc = st.bc;
                    }
                }
            }
        }
        // Forma maydoni ranglari (:focus, input:hover …)
        if let Some(inp) = self.inputs.iter_mut().find(|i| i.el == e && matches!(i.kind, 0 | 3)) {
            inp.bg = st.bg;
            inp.bc = st.bc.filter(|_| st.bw > 0.0);
            if st.color.is_some() {
                inp.fg = st.color;
            }
        }
        // Yaşiriş butun avlod bloklariga
        for bi in 0..self.blocks.len() {
            if self.blocks[bi].el != e && self.within(self.blocks[bi].el, e) {
                self.blocks[bi].hidden = st.hidden;
            }
        }
    }
    /// Oddiy tanlagiç böyiça elementlar: "#id", ".klass", "teg", "teg.klass".
    pub fn query_all(&self, sel: &str) -> Vec<usize> {
        let sel = sel.trim();
        // murakkab tanlagiçlar (kombinatorlar, atributlar, psevdo-klasslar, vergul) — to'liq moslaş
        if sel.contains(['[', ':', '>', '+', '~', ',']) || sel.split_whitespace().count() > 1 {
            let list = crate::css::parse_selector_list(sel);
            return (0..self.elems.len()).filter(|&k| self.connected(k) && self.el_matches(k, &list)).collect();
        }
        let last = sel.split_whitespace().last().unwrap_or(sel);
        let (tag, rest) = match last.find(['.', '#']) {
            Some(0) => ("", last),
            Some(i) => (&last[..i], &last[i..]),
            None => (last, ""),
        };
        let mut id = String::new();
        let mut classes: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut kind = ' ';
        for c in rest.chars().chain(core::iter::once('.')) {
            if c == '.' || c == '#' {
                if !cur.is_empty() {
                    if kind == '#' {
                        id = core::mem::take(&mut cur);
                    } else {
                        classes.push(core::mem::take(&mut cur));
                    }
                }
                cur.clear();
                kind = c;
            } else {
                cur.push(c);
            }
        }
        (0..self.elems.len())
            .filter(|&k| {
                let e = &self.elems[k];
                e.parent != DETACHED
                    && (tag.is_empty() || tag == "*" || e.tag == tag.to_ascii_lowercase())
                    && (id.is_empty() || e.id == id)
                    && classes.iter().all(|c| e.classes.iter().any(|x| x == c))
            })
            .collect()
    }
    /// JS: document.write — HTML bölagini oxiriga qöşadi.
    pub fn append_html(&mut self, src: &str) {
        let d = parse(src);
        self.blocks.extend(d.blocks);
    }
}

/// Nomli HTML belgilari (alifbo tartibida — ikkilik qidiruv).
static ENTITIES: &[(&str, &str)] = &[
    ("AElig", "Æ"),
    ("Aacute", "Á"),
    ("Acirc", "Â"),
    ("Agrave", "À"),
    ("Alpha", "Α"),
    ("Aring", "Å"),
    ("Atilde", "Ã"),
    ("Auml", "Ä"),
    ("Beta", "Β"),
    ("Ccedil", "Ç"),
    ("Chi", "Χ"),
    ("Dagger", "‡"),
    ("Delta", "Δ"),
    ("ETH", "Ð"),
    ("Eacute", "É"),
    ("Ecirc", "Ê"),
    ("Egrave", "È"),
    ("Epsilon", "Ε"),
    ("Eta", "Η"),
    ("Euml", "Ë"),
    ("Gamma", "Γ"),
    ("Iacute", "Í"),
    ("Icirc", "Î"),
    ("Igrave", "Ì"),
    ("Iota", "Ι"),
    ("Iuml", "Ï"),
    ("Kappa", "Κ"),
    ("Lambda", "Λ"),
    ("Mu", "Μ"),
    ("Ntilde", "Ñ"),
    ("Nu", "Ν"),
    ("OElig", "Œ"),
    ("Oacute", "Ó"),
    ("Ocirc", "Ô"),
    ("Ograve", "Ò"),
    ("Omega", "Ω"),
    ("Omicron", "Ο"),
    ("Oslash", "Ø"),
    ("Otilde", "Õ"),
    ("Ouml", "Ö"),
    ("Phi", "Φ"),
    ("Pi", "Π"),
    ("Prime", "″"),
    ("Psi", "Ψ"),
    ("Rho", "Ρ"),
    ("Scaron", "Š"),
    ("Sigma", "Σ"),
    ("THORN", "Þ"),
    ("Tau", "Τ"),
    ("Theta", "Θ"),
    ("Uacute", "Ú"),
    ("Ucirc", "Û"),
    ("Ugrave", "Ù"),
    ("Upsilon", "Υ"),
    ("Uuml", "Ü"),
    ("Xi", "Ξ"),
    ("Yacute", "Ý"),
    ("Yuml", "Ÿ"),
    ("Zeta", "Ζ"),
    ("aacute", "á"),
    ("acirc", "â"),
    ("acute", "´"),
    ("aelig", "æ"),
    ("agrave", "à"),
    ("alpha", "α"),
    ("amp", "&"),
    ("and", "∧"),
    ("ang", "∠"),
    ("apos", "'"),
    ("aring", "å"),
    ("asymp", "≈"),
    ("atilde", "ã"),
    ("auml", "ä"),
    ("bdquo", "„"),
    ("beta", "β"),
    ("brvbar", "¦"),
    ("bull", "•"),
    ("cap", "∩"),
    ("ccedil", "ç"),
    ("cedil", "¸"),
    ("cent", "¢"),
    ("check", "✓"),
    ("chi", "χ"),
    ("circ", "ˆ"),
    ("clubs", "♣"),
    ("cong", "≅"),
    ("copy", "©"),
    ("crarr", "↵"),
    ("cross", "✗"),
    ("cup", "∪"),
    ("curren", "¤"),
    ("dArr", "⇓"),
    ("dagger", "†"),
    ("darr", "↓"),
    ("deg", "°"),
    ("delta", "δ"),
    ("diams", "♦"),
    ("divide", "÷"),
    ("eacute", "é"),
    ("ecirc", "ê"),
    ("egrave", "è"),
    ("empty", "∅"),
    ("emsp", " "),
    ("ensp", " "),
    ("epsilon", "ε"),
    ("equiv", "≡"),
    ("eta", "η"),
    ("eth", "ð"),
    ("euml", "ë"),
    ("euro", "€"),
    ("exist", "∃"),
    ("fnof", "ƒ"),
    ("forall", "∀"),
    ("frac12", "½"),
    ("frac14", "¼"),
    ("frac34", "¾"),
    ("frasl", "⁄"),
    ("gamma", "γ"),
    ("ge", "≥"),
    ("gt", ">"),
    ("hArr", "⇔"),
    ("harr", "↔"),
    ("hearts", "♥"),
    ("hellip", "…"),
    ("iacute", "í"),
    ("icirc", "î"),
    ("iexcl", "¡"),
    ("igrave", "ì"),
    ("infin", "∞"),
    ("int", "∫"),
    ("iota", "ι"),
    ("iquest", "¿"),
    ("isin", "∈"),
    ("iuml", "ï"),
    ("kappa", "κ"),
    ("lArr", "⇐"),
    ("lambda", "λ"),
    ("laquo", "«"),
    ("larr", "←"),
    ("ldquo", "“"),
    ("le", "≤"),
    ("lowast", "∗"),
    ("loz", "◊"),
    ("lrm", "\u{200b}"),
    ("lsaquo", "‹"),
    ("lsquo", "‘"),
    ("lt", "<"),
    ("macr", "¯"),
    ("mdash", "—"),
    ("micro", "µ"),
    ("middot", "·"),
    ("minus", "−"),
    ("mu", "μ"),
    ("nabla", "∇"),
    ("nbsp", " "),
    ("ndash", "–"),
    ("ne", "≠"),
    ("ni", "∋"),
    ("not", "¬"),
    ("notin", "∉"),
    ("ntilde", "ñ"),
    ("nu", "ν"),
    ("oacute", "ó"),
    ("ocirc", "ô"),
    ("oelig", "œ"),
    ("ograve", "ò"),
    ("oline", "‾"),
    ("omega", "ω"),
    ("omicron", "ο"),
    ("oplus", "⊕"),
    ("or", "∨"),
    ("ordf", "ª"),
    ("ordm", "º"),
    ("oslash", "ø"),
    ("otilde", "õ"),
    ("otimes", "⊗"),
    ("ouml", "ö"),
    ("para", "¶"),
    ("part", "∂"),
    ("permil", "‰"),
    ("perp", "⊥"),
    ("phi", "φ"),
    ("pi", "π"),
    ("plusmn", "±"),
    ("pound", "£"),
    ("prime", "′"),
    ("prod", "∏"),
    ("prop", "∝"),
    ("psi", "ψ"),
    ("quot", "\""),
    ("rArr", "⇒"),
    ("radic", "√"),
    ("raquo", "»"),
    ("rarr", "→"),
    ("rdquo", "”"),
    ("reg", "®"),
    ("rho", "ρ"),
    ("rlm", "\u{200b}"),
    ("rsaquo", "›"),
    ("rsquo", "’"),
    ("sbquo", "‚"),
    ("scaron", "š"),
    ("sdot", "⋅"),
    ("sect", "§"),
    ("shy", "\u{200b}"),
    ("sigma", "σ"),
    ("sigmaf", "ς"),
    ("sim", "∼"),
    ("spades", "♠"),
    ("star", "☆"),
    ("starf", "★"),
    ("sub", "⊂"),
    ("sube", "⊆"),
    ("sum", "∑"),
    ("sup", "⊃"),
    ("sup1", "¹"),
    ("sup2", "²"),
    ("sup3", "³"),
    ("supe", "⊇"),
    ("szlig", "ß"),
    ("tau", "τ"),
    ("there4", "∴"),
    ("theta", "θ"),
    ("thinsp", " "),
    ("thorn", "þ"),
    ("tilde", "˜"),
    ("times", "×"),
    ("trade", "™"),
    ("uArr", "⇑"),
    ("uacute", "ú"),
    ("uarr", "↑"),
    ("ucirc", "û"),
    ("ugrave", "ù"),
    ("uml", "¨"),
    ("upsilon", "υ"),
    ("uuml", "ü"),
    ("xi", "ξ"),
    ("yacute", "ý"),
    ("yen", "¥"),
    ("yuml", "ÿ"),
    ("zeta", "ζ"),
    ("zwj", "\u{200b}"),
    ("zwnj", "\u{200b}"),
];

fn entity(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let v = if let Some(h) = n.strip_prefix('x').or_else(|| n.strip_prefix('X')) {
            u32::from_str_radix(h, 16).ok()?
        } else {
            n.parse().ok()?
        };
        return char::from_u32(v);
    }
    ENTITIES.binary_search_by(|(n, _)| (*n).cmp(name)).ok().and_then(|k| ENTITIES[k].1.chars().next()).or(match name {
        "zwnj" | "zwj" | "shy" | "lrm" | "rlm" => Some('\u{200b}'),
        _ => None,
    })
}

const LEGACY_ENT: [(&str, char); 7] = [("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("nbsp", ' '), ("copy", '©'), ("reg", '®')];

pub fn decode_entities(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        match tail.find(';').filter(|&j| j <= 10).and_then(|j| entity(&tail[..j]).map(|c| (c, j))) {
            Some((c, j)) => {
                out.push(c);
                rest = &tail[j + 1..];
            }
            // nuqta-vergulsiz eskirgan nomlar: &amp &lt &gt &quot &nbsp &copy &reg
            None if LEGACY_ENT.iter().any(|(n, _)| tail.starts_with(n)) => {
                let (n, c) = LEGACY_ENT.iter().find(|(n, _)| tail.starts_with(n)).unwrap();
                out.push(*c);
                rest = &tail[n.len()..];
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(p) = low[from..].find(name) {
        let i = from + p;
        let before_ok = i == 0 || low.as_bytes()[i - 1].is_ascii_whitespace();
        let after = low[i + name.len()..].trim_start();
        if before_ok && after.starts_with('=') {
            let off = tag.len() - after.len() + 1;
            let v = tag[off..].trim_start();
            let val = if let Some(r) = v.strip_prefix('"') {
                r.split('"').next().unwrap_or("")
            } else if let Some(r) = v.strip_prefix('\'') {
                r.split('\'').next().unwrap_or("")
            } else {
                v.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or("")
            };
            return Some(decode_entities(val));
        }
        from = i + name.len();
    }
    None
}

/// Brauzerning öz uslublari (UA stylesheet).
const UA_CSS: &str = "h1{font-size:2em;font-weight:bold}h2{font-size:1.5em;font-weight:bold}h3{font-size:1.17em;font-weight:bold}\
h4,h5,h6{font-weight:bold}b,strong,th{font-weight:bold}small{font-size:.83em}big{font-size:1.2em}center{text-align:center}\
a{text-decoration:underline}pre,code,kbd,samp,tt{font-size:.9em}button{font-weight:bold}\
tr{display:flex}td,th{padding:3px}th{font-weight:bold}\
h4{font-size:1em}h5{font-size:.83em}h6{font-size:.67em}dt{font-weight:bold}caption{text-align:center;font-weight:bold}\
figcaption{font-size:.85em;text-align:center}fieldset{border:1px solid #808080;padding:8px;border-radius:6px;margin:8px 0}\
legend{font-weight:bold}address{font-style:italic}summary{font-weight:bold}sub,sup{font-size:.75em}kbd{font-size:.9em}\
marquee{overflow:hidden;white-space:nowrap;animation:zamin-marquee 9s linear infinite}marquee[direction=right]{animation-direction:reverse}marquee[behavior=alternate]{animation-direction:alternate}marquee[direction=up],marquee[direction=down]{animation-name:zamin-marquee-v}marquee[direction=down]{animation-direction:reverse}@keyframes zamin-marquee{from{transform:translateX(100%)}to{transform:translateX(-100%)}}@keyframes zamin-marquee-v{from{transform:translateY(100%)}to{transform:translateY(-100%)}}slot{display:contents}template{display:none}figure{margin:8px 0}marquee,hgroup,search,dialog,frameset,listing,xmp,plaintext{display:block}nobr{white-space:nowrap}\
dialog{border:2px solid #555555;padding:12px;margin:8px 0;border-radius:6px}rt{font-size:.75em}strike,s{text-decoration:line-through}\
acronym{text-decoration:underline dotted}tt{font-size:.9em}dir{display:block}";

const VOID: [&str; 18] = ["br", "hr", "img", "meta", "link", "input", "area", "base", "col", "embed", "source", "wbr", "track", "param", "frame", "keygen", "basefont", "isindex"];

struct Open {
    tag: String,
    id: String,
    classes: Vec<String>,
    sty: Sty,
    el: u16,
    link: Option<String>,
    serial: u32,
    input: u16,
    rspan: u8,
    nb: usize, // ochilganda doc.blocks soni (böş height li element uçun)
    vars: css::Vars, // maxsus xossalar (--nom), bolalarga meros
    attrs: Vec<(String, String)>,
    nth: u32,       // ota içidagi tartib raqami (1 dan)
    after: u32,     // keyingi aka-ukalar soni (oldindan körib hisoblangan; u32::MAX — nomaʼlum)
    after_t: u32,   // ... şu turdagilari
    empty: bool,    // :empty
    kids: Vec<Sib>, // hozirgaça oçilgan bolalar (+, ~, :nth-of-type uçun)
}

/// Oçilgan bola element (tanlagiçlarda oldingi qöşni sifatida).
struct Sib {
    tag: String,
    id: String,
    classes: Vec<String>,
    attrs: Vec<(String, String)>,
}

/// Blok darajasidagi element (height / min-height faqat şularga qöllanadi).
fn blockish(o: &Open) -> bool {
    o.sty.block == Some(true)
        || (o.sty.block.is_none()
            && matches!(o.tag.as_str(), "p" | "div" | "section" | "article" | "header" | "footer" | "nav" | "main" | "aside" | "figure" | "center" | "blockquote" | "pre" | "ul" | "ol" | "li" | "dl" | "dd" | "dt" | "form" | "fieldset" | "address" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "td" | "th" | "details"))
}

/// line-height → blok shrift ölçamiga nisbatan kö'paytuvçi (0 — normal).
fn line_factor(st: &Sty) -> f32 {
    if st.lh > 0.0 {
        st.lh
    } else if st.lh < 0.0 {
        (-st.lh / st.size.max(1.0)).clamp(0.3, 10.0)
    } else {
        0.0
    }
}

/// text-transform: katta / kiçik harf (Unicode: ö/Ö, ğ/Ğ, ş/Ş, ç/Ç, kirill), capitalize — söz boşi.
/// `prev` — oldingi belgi (bölaklar çegarasidagi söz davomi uçun).
pub fn text_transform(s: &str, tt: u8, prev: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev = prev;
    for c in s.chars() {
        match tt {
            1 => out.extend(c.to_uppercase()),
            2 => out.extend(c.to_lowercase()),
            3 => {
                // söz içidagi tutuq / apostrof (oʻ, gʻ, ʼ, ') yangi söz boşlamaydi
                let in_word = prev.is_alphanumeric() || matches!(prev, '\u{2bc}' | '\u{2bb}' | '\'' | '\u{2019}' | '`');
                if in_word {
                    out.push(c);
                } else {
                    out.extend(c.to_uppercase());
                }
            }
            _ => out.push(c),
        }
        prev = c;
    }
    out
}

/// rowspan bilan pastki qatorlarga çozilgan katak.
struct Pend {
    start: usize,
    n: usize,
    left: u8,
    row: u32,
    fw: Option<(f32, bool)>,
    grow: f32,
}

/// Bitta <table> ning qator holati.
#[derive(Default)]
struct TGrid {
    row: u32,
    col: usize,
    in_row: bool,
    pend: Vec<Pend>,
}

struct P {
    counters: BTreeMap<u64, i32>, // CSS hisoblagiçlari (counter-reset / counter-increment)
    dynb: bool,                   // :hover / :focus qoidalari fon/çegara beradi
    pe_more: u8,                  // bit0 ::first-letter, bit1 ::marker, bit2 ::placeholder, bit3 ::first-line
    fl_pend: Option<(usize, Sty)>, // ::first-letter kutilmoqda: (element stek çuqurligi, uslub)
    fline_pend: Option<(usize, (Option<u32>, bool, u32))>, // ::first-line: (çuqurlik, uslub)
    next_marker: Option<(Sty, Option<String>)>, // ::marker (oçilgan li uçun)
    doc: Doc,
    rules: Vec<Rule>,
    stack: Vec<Open>,
    cur: Option<Block>,
    pre: u32,
    lists: Vec<(bool, i32, char, bool)>, // (tartiblimi, hisob, turi: 1 a A i I, teskari)
    in_title: bool,
    serial: u32,
    form: u16,
    dets: Vec<(u16, bool)>,          // oçiq <details> steki
    tborder: Vec<bool>,              // <table border> steki
    bdo_rtl: Vec<usize>,             // oçiq <bdo dir=rtl> lar (stek çuqurligi) — matn teskari
    tgrid: Vec<TGrid>,               // jadval qatorlari: rowspan egallagan ustunlar
    rs_new: bool,                    // oxirgi katak rowspan qöşdi (kengligini yozib qöyiş uçun)
    media: Option<(String, String, String, u16, u16)>, // <video>/<audio>: (turi, manba, poster, width, height)
    media_tag: String, // <video> ochiluvçi tegi (controls, autoplay, loop, muted)
    media_el: u16,
    pic_src: String,                 // <picture><source srcset>
    depth: u8,                       // iframe ichma-ichligi
    need: (bool, bool, bool),        // css::needs: atributlar, oldingi qöşnilar, keyingilar soni
    root_kids: Vec<Sib>,             // ildiz darajasidagi elementlar
    pse: bool,                       // uslublarda ::before / ::after bor
    next_after: u32,                 // oçilayotgan elementdan keyingi aka-ukalar soni (oldindan körilgan)
    next_after_t: u32,               // ... şu turdagilari
    next_empty: bool,                // oçilayotgan element böş (:empty)
}

impl P {
    /// `lv` darajadagi (0 — ildiz, k — stack[k-1] ning) bolalar ro'yxati.
    fn kids_of(&self, lv: usize) -> &Vec<Sib> {
        if lv == 0 { &self.root_kids } else { &self.stack[lv - 1].kids }
    }
    fn kids_mut(&mut self) -> &mut Vec<Sib> {
        match self.stack.last_mut() {
            Some(o) => &mut o.kids,
            None => &mut self.root_kids,
        }
    }
    /// Böş / maxsus element (img, input, script…) ham aka-uka sifatida hisoblanadi.
    fn note_child(&mut self, name: &str, tag: &str) {
        let s = if self.need.1 {
            let id = attr(tag, "id").unwrap_or_default();
            let classes: Vec<String> = attr(tag, "class").map(|c| c.split_whitespace().map(String::from).collect()).unwrap_or_default();
            Sib { tag: String::from(name), id, classes, attrs: if self.need.0 { all_attrs(tag) } else { Vec::new() } }
        } else {
            Sib { tag: String::from(name), id: String::new(), classes: Vec::new(), attrs: Vec::new() }
        };
        self.kids_mut().push(s);
    }
    /// Steqdagi ajdodlar, ularning va elementning oldingi aka-ukalari bilan uslub hisoblaş.
    #[allow(clippy::too_many_arguments)]
    fn style_for(&self, parent: &Sty, vars: &css::Vars, name: &str, id: &str, classes: &[String], attrs: &[(String, String)], style: Option<&str>) -> (Sty, css::Vars) {
        self.style_for_pe(parent, vars, name, id, classes, attrs, style, 0).0
    }
    /// `pe` — 0: elementning özi; aks holda psevdo-element (`parent` — elementning öz uslubi).
    #[allow(clippy::too_many_arguments)]
    fn style_for_pe(&self, parent: &Sty, vars: &css::Vars, name: &str, id: &str, classes: &[String], attrs: &[(String, String)], style: Option<&str>, pe: u8) -> ((Sty, css::Vars), Option<(Sty, Option<String>)>) {
        let n = self.stack.len();
        let prevs: Vec<Vec<ElRef>> = (0..=n)
            .map(|lv| {
                if !self.need.1 {
                    return Vec::new();
                }
                let kids = self.kids_of(lv);
                let upto = if lv < n { (self.stack[lv].nth as usize).saturating_sub(1).min(kids.len()) } else { kids.len() };
                kids[upto.saturating_sub(512)..upto].iter().map(|s| ElRef { tag: &s.tag, id: &s.id, classes: &s.classes, attrs: &s.attrs, ..ElRef::default() }).collect()
            })
            .collect();
        let anc: Vec<ElRef> = self
            .stack
            .iter()
            .enumerate()
            .map(|(k, o)| ElRef { tag: &o.tag, id: &o.id, classes: &o.classes, hover: false, attrs: &o.attrs, nth: o.nth, after: o.after, prev: &prevs[k], focus: 0, desc: &[], after_t: o.after_t, empty: o.empty })
            .collect();
        let after = if self.need.2 { self.next_after } else { u32::MAX };
        let after_t = if self.need.2 { self.next_after_t } else { u32::MAX };
        let me = ElRef { tag: name, id, classes, hover: false, attrs, nth: self.kids_of(n).len() as u32 + 1, after, prev: &prevs[n], focus: 0, desc: &[], after_t, empty: self.need.2 && self.next_empty };
        if pe != 0 {
            return ((*parent, vars.clone()), css::compute_pe(parent, vars, &self.rules, &me, &anc, pe));
        }
        (css::compute_v(parent, vars, &self.rules, &me, &anc, style), None)
    }
    fn top_vars(&self) -> css::Vars {
        self.stack.last().map(|o| o.vars.clone()).unwrap_or_else(css::no_vars)
    }
    fn top(&self) -> Sty {
        self.stack.last().map(|o| o.sty).unwrap_or(Sty::root())
    }
    fn el(&self) -> u16 {
        self.stack.last().map(|o| o.el).unwrap_or(NO_EL)
    }
    fn hidden(&self) -> bool {
        self.top().hidden
    }
    fn flush(&mut self) {
        if let Some(b) = self.cur.take() {
            let has = b.spans.iter().any(|s| !s.text.trim().is_empty() || s.input != NO_EL);
            let target = b.el != NO_EL && self.doc.elems.get(b.el as usize).is_some_and(|e| !e.id.is_empty());
            if has || target || b.kind == Kind::Hr || b.kind == Kind::Img {
                self.doc.blocks.push(b);
            }
        }
    }
    fn new_block(&self, k: Kind) -> Block {
        let mut st = self.top();
        // <details>: yopiq bölsa — summary dan taşqari hammasi yaşirin
        let (det, summary) = match self.dets.last() {
            Some(&(d, open)) => {
                let sm = self.stack.iter().any(|o| o.tag == "summary");
                if !open && !sm {
                    st.hidden = true;
                }
                (d, sm)
            }
            None => (NO_EL, false),
        };
        // Fon: eng yaqin fonli ajdod (body/html dan taşqari) — butun konteyner bölib bo'yaladi
        // Eng yaqin flex/grid konteyner va uning bevosita bolasi (ustun)
        let fl = match self.stack.iter().rposition(|o| o.sty.flex == 1 || o.sty.flex == 3) {
            Some(k) => {
                let c = &self.stack[k];
                let (col, fw, grow, rs, fwpx) = match self.stack.get(k + 1) {
                    Some(ch) => (ch.serial, ch.sty.maxw, ch.sty.grow, ch.rspan, ch.sty.wpx),
                    None => (c.serial, None, 0.0, 1, 0.0),
                };
                (c.serial, col, c.sty.flex, c.sty.gap, c.sty.gcols, c.sty.justify, fw, grow, rs, fwpx)
            }
            None => (0, 0, 0, 0.0, 0, 0, None, 0.0, 1, 0.0),
        };
        let fopt = self.stack.iter().rfind(|o| o.sty.flex == 1 || o.sty.flex == 3).map(|c| c.sty.fwrap as u8 | (c.sty.aitems.min(3) << 1)).unwrap_or(0);
        // flex bolasi: order, align-self; grid konteyner: auto-fill eng kiçik eni
        let fchild = match self.stack.iter().rposition(|o| o.sty.flex == 1 || o.sty.flex == 3) {
            Some(k) => {
                let (o, a, sp) = self.stack.get(k + 1).map(|ch| (ch.sty.ord, ch.sty.aself, ch.sty.gspan)).unwrap_or((0, 0, 0));
                (o, a, self.stack[k].sty.gmin, sp)
            }
            None => (0, 0, 0.0, 0),
        };
        // Quti: flex konteynerdan içkaridagisi (aks holda butun qator bitta qutiga tuşib qoladi)
        let fk = self.stack.iter().rposition(|o| o.sty.flex == 1 || o.sty.flex == 3).map(|k| k + 1).unwrap_or(0);
        // display: inline-block — eng yaqin flex konteyner içidagi eng taşqi inline-block ajdod
        // (flex bolasining özi — flex elementi, inline-block emas; ichma-ich inline-block — oddiy mazmun)
        let ib = match self.stack.iter().enumerate().skip(if fk > 0 { fk + 1 } else { 1 }).find(|(_, o)| o.sty.ib) {
            Some((k, o)) => {
                let par = &self.stack[k - 1];
                let just = match css::resolve_align(par.sty.align, par.sty.rtl) {
                    1 => 1,
                    2 => 3,
                    _ => 0,
                };
                (par.serial, o.serial, o.sty.maxw, o.sty.wpx, o.sty.valign, just)
            }
            None => (0, 0, None, 0.0, 0, 0),
        };
        let cont = self.stack[fk.min(self.stack.len())..].iter().rev().take_while(|o| o.tag != "body" && o.tag != "html").find(|o| o.sty.is_box());
        let (bg, bgk, mut cs) = match cont {
            Some(o) => (o.sty.bg, o.serial, o.sty),
            None => (None, 0, Sty::root()),
        };
        // visibility: hidden quti — joyi (padding + çegara) qoladi, fon / çegara / soya çizilmaydi
        let bg = if cs.invis { None } else { bg };
        if cs.invis {
            cs.bx.bgimg = None;
            cs.bx.padv = cs.bx.padv.map(|v| v + cs.bw);
            (cs.pad, cs.bw, cs.grad, cs.shadow) = (cs.pad + cs.bw, 0.0, None, None);
        }
        // taşqi quti ajdodlar (eng yaqin qutidan taşqarida, şu flex ustuni içida)
        let outer_open: Vec<&Open> = self.stack[fk.min(self.stack.len())..].iter().rev().take_while(|o| o.tag != "body" && o.tag != "html").filter(|o| o.sty.is_box() && o.serial < bgk).collect();
        // position / float
        let oi = self.stack.iter().rposition(|o| o.sty.float != 0 || o.sty.pos >= 2);
        let (oser, okind, ow, oins, pk, owpx) = match oi {
            Some(i) => {
                let o = &self.stack[i];
                let kind = match o.sty.pos {
                    2 => 3,
                    3 => 4,
                    _ => o.sty.float,
                };
                let pk = self.stack[..i].iter().rev().find(|a| a.sty.pos != 0).map(|a| a.serial).unwrap_or(0);
                (o.serial, kind, o.sty.maxw, o.sty.ins, pk, o.sty.wpx)
            }
            None => (0, 0, None, [None; 4], 0, 0.0),
        };
        let aser = self.stack.iter().rev().find(|a| a.sty.pos != 0).map(|a| a.serial).unwrap_or(0);
        let off = |o: &Open| -> (f32, f32) {
            if o.sty.pos != 1 {
                return (0.0, 0.0);
            }
            let i = o.sty.ins;
            (i[3].unwrap_or(-i[1].unwrap_or(0.0)), i[0].unwrap_or(-i[2].unwrap_or(0.0)))
        };
        let (mut rdx, mut rdy, mut bdx, mut bdy) = (0.0, 0.0, 0.0, 0.0);
        for o in &self.stack {
            let (dx, dy) = off(o);
            rdx += dx;
            rdy += dy;
            if o.serial <= bgk {
                bdx += dx;
                bdy += dy;
            }
        }
        // height / min-height: eng yaqin blok darajasidagi ajdod (qator elementlari uçun e'tiborsiz)
        // (oqimdan taşqari — absolute/fixed/float — element çegarasidan taşqaridagi ajdod balandligi unga tegişli emas)
        let in_flow = self.stack.iter().rposition(|o| o.sty.pos >= 2 || o.sty.float != 0).unwrap_or(0);
        let (hser, hmin, hfix, hmax) = match self.stack[in_flow..].iter().rev().take_while(|o| o.tag != "body" && o.tag != "html").find(|o| (o.sty.h.is_some() || o.sty.minh.is_some() || o.sty.bx.maxh.is_some() || (o.sty.ar > 0.0 && o.sty.maxw.is_some())) && blockish(o)) {
            Some(o) => {
                let res = |v: Option<(f32, bool)>| v.map(|(x, pc)| if pc { css::viewport().1 * x / 100.0 } else { x }).unwrap_or(0.0);
                // aspect-ratio: balandlik = kenglik / nisbat (height berilmagan bölsa)
                let arh = match (o.sty.ar > 0.0 && o.sty.h.is_none(), o.sty.maxw) {
                    (true, Some((w, false))) => w / o.sty.ar,
                    (true, Some((w, true))) => (if o.sty.cw > 0.0 { o.sty.cw } else { css::viewport().0 }) * w / 100.0 / o.sty.ar,
                    _ => 0.0,
                };
                (o.serial, res(o.sty.h).max(res(o.sty.minh)).max(arh), o.sty.h.is_some(), o.sty.bx.maxh.unwrap_or(0.0))
            }
            None => (0, 0.0, false, 0.0),
        };
        // column-count: eng yaqin ko'p ustunli ajdod
        let (cser, ccols, cgap) = self.stack.iter().rev().find(|o| o.sty.bx.ccount > 1).map(|o| (o.serial, o.sty.bx.ccount, if o.sty.gap > 0.0 { o.sty.gap } else { 16.0 })).unwrap_or((0, 0, 0.0));
        // overflow: hidden — eng yaqin blok darajasidagi ajdod; text-overflow — uning yoki blokning özi
        let (clip, ellip) = match self.stack.iter().rev().take_while(|o| o.tag != "body" && o.tag != "html").find(|o| o.sty.ovf != 0 && blockish(o)) {
            Some(o) => (o.serial, o.sty.ellip || st.ellip),
            None => (0, false),
        };
        // z-index: eng yaqin joylaşgan (position != static) va z-index li ajdod — qatlam
        let z = self.stack.iter().rev().find(|o| o.sty.pos != 0 && o.sty.z.is_some()).and_then(|o| o.sty.z).unwrap_or(0);
        let opq = |f: f32| (f.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let op = opq(self.stack.iter().map(|o| o.sty.opacity).product());
        let bop = opq(self.stack.iter().filter(|o| o.serial <= bgk).map(|o| o.sty.opacity).product());
        let mk = |c: &Open| -> Cbox {
                let (mut dx, mut dy) = (0.0, 0.0);
                for o in self.stack.iter().filter(|o| o.serial <= c.serial) {
                    let (a, b) = off(o);
                    dx += a;
                    dy += b;
                }
                let op = opq(self.stack.iter().filter(|o| o.serial <= c.serial).map(|o| o.sty.opacity).product());
                let mut t = c.sty;
                if t.invis {
                    (t.bg, t.pad, t.bw, t.grad, t.shadow) = (None, t.pad + t.bw, 0.0, None, None);
                    t.bx.bgimg = None;
                    t.bx.padv = t.bx.padv.map(|v| v + c.sty.bw);
                }
                Cbox { ser: c.serial, bg: t.bg, pad: t.pad, bw: t.bw, bc: t.bc, radius: t.radius, grad: t.grad, shadow: t.shadow, maxw: t.maxw, wpx: t.wpx, center: t.center, mt: t.mt, mb: t.mb, op, dx, dy, bside: t.bside, bx: t.bx }
        };
        let outer: Vec<Cbox> = outer_open.iter().rev().map(|c| mk(c)).collect();
        // flex / grid konteynerning özi va uni öragan qutilar (oldingi flex çegarasidan) — guruh atrofida çiziladi
        let fchain: Vec<Cbox> = if fk > 0 {
            let pk = self.stack[..fk - 1].iter().rposition(|o| o.sty.flex == 1 || o.sty.flex == 3).map(|k| k + 1).unwrap_or(0);
            self.stack[pk..fk].iter().filter(|o| o.tag != "body" && o.tag != "html" && o.sty.is_box()).map(mk).collect()
        } else {
            Vec::new()
        };
        Block {
            kind: k, spans: Vec::new(), bg, align: css::resolve_align(st.align, st.rtl), rtl: st.rtl, size: st.size, color: st.color, el: self.el(), src: String::new(), hidden: st.hidden, bgk,
            pad: cs.pad, bw: cs.bw, bc: cs.bc, radius: cs.radius, grad: cs.grad, shadow: cs.shadow, maxw: cs.maxw, wpx: cs.wpx, center: cs.center, mt: st.mt, mb: st.mb,
            bmt: cs.mt, bmb: cs.mb,
            flex: fl.0, fcol: fl.1, fmode: fl.2, fgap: fl.3, gcols: fl.4, fjust: fl.5, fw: fl.6, fwpx: fl.9, fgrow: fl.7,
            mark: String::new(), det, summary, iw: 0, ih: 0, rspan: fl.8,
            ibg: ib.0, ibc: ib.1, ibw: ib.2, ibwpx: ib.3, iva: ib.4, ijust: ib.5,
            oser, okind, ow, owpx, oins, pk, aser, rdx, rdy, bdx, bdy, clear: st.clear,
            hser, hmin, hfix, lh: line_factor(&st),
            ws: st.ws, clip, ellip, op, bop, outer, z, fopt, fit: 0,
            bside: cs.bside, tind: st.tind, ford: fchild.0, fself: fchild.1, fgmin: fchild.2, ifilt: None,
            bx: cs.bx, fspan: fchild.3, mcol: None, hmax, cser, ccols, cgap, wb: st.wb, tgrad: st.tgrad, fline: None, fchain,
        }
    }
    /// Böş (void) element (img) uçun float / position: uslubi hisoblanib, blok oqimdan çiqariladi.
    fn void_pos(&mut self, blk: &mut Block, name: &str, tag: &str) {
        let id = attr(tag, "id").unwrap_or_default();
        let classes: Vec<String> = attr(tag, "class").map(|c| c.split_whitespace().map(String::from).collect()).unwrap_or_default();
        let attrs = if self.need.0 { all_attrs(tag) } else { Vec::new() };
        let st = self.style_for(&self.top(), &self.top_vars(), name, &id, &classes, &attrs, attr(tag, "style").as_deref()).0;
        let kind = match st.pos {
            2 => 3,
            3 => 4,
            _ => st.float,
        };
        if kind != 0 {
            self.serial += 1;
            blk.oser = self.serial;
            blk.okind = kind;
            blk.ow = st.maxw;
            blk.owpx = st.wpx;
            blk.oins = st.ins;
            blk.pk = blk.aser;
        } else if st.pos == 1 {
            blk.rdx += st.ins[3].unwrap_or(-st.ins[1].unwrap_or(0.0));
            blk.rdy += st.ins[0].unwrap_or(-st.ins[2].unwrap_or(0.0));
        }
        blk.clear = st.clear;
        // flex / grid konteynerning bevosita bolasi bölgan rasm — öz ustuni (yonma-yon turadi)
        if blk.flex != 0 && blk.fcol == blk.flex && blk.okind == 0 {
            self.serial += 1;
            blk.fcol = self.serial;
            (blk.fw, blk.fwpx, blk.fgrow) = (st.maxw, st.wpx, st.grow);
        }
        if name == "img" {
            // CSS width / height (px) — atributlardan ustun; aspect-ratio — yetişmaganini töldiradi
            if let Some((w, false)) = st.maxw {
                blk.iw = w.clamp(1.0, 8000.0) as u16;
            }
            if let Some((h, false)) = st.h {
                blk.ih = h.clamp(1.0, 8000.0) as u16;
            }
            if st.ar > 0.0 {
                if blk.iw > 0 && blk.ih == 0 {
                    blk.ih = (blk.iw as f32 / st.ar).clamp(1.0, 8000.0) as u16;
                } else if blk.ih > 0 && blk.iw == 0 {
                    blk.iw = (blk.ih as f32 * st.ar).clamp(1.0, 8000.0) as u16;
                }
            }
            blk.fit = st.ofit;
            blk.ifilt = st.filt;
        }
    }
    /// `<iframe srcdoc>` (yoki yuklangan bir xil manbali `src`): ichki hujjat alohida — öz CSS i
    /// bilan — tahlil qilinadi va ramka-quti içida ota hujjat bloklari orasiga joylanadi.
    /// Ichki elementlar ota JS dan ajratilgan (id/klass/onclick yöq), ichki skriptlar bajarilmaydi.
    fn embed_frame(&mut self, html: &str, tag: &str, fel: u16) {
        self.flush();
        if self.depth >= 3 {
            return;
        }
        let inner = parse_doc(html, "", self.depth + 1);
        let tmpl = self.new_block(Kind::P);
        let parse_w = |w: &str| -> Option<(f32, bool)> {
            let w = w.trim();
            match w.strip_suffix('%') {
                Some(p) => p.trim().parse::<f32>().ok().map(|v| (v.clamp(1.0, 100.0), true)),
                None => w.trim_end_matches("px").trim().parse::<f32>().ok().filter(|&v| v > 0.0).map(|v| (v, false)),
            }
        };
        let own = self.stack.last().filter(|o| o.tag == "iframe").map(|o| o.sty);
        let width = attr(tag, "width").and_then(|w| parse_w(&w)).or(own.and_then(|s| s.maxw)).or(Some((100.0, true)));
        let border = if attr(tag, "frameborder").is_some_and(|v| v.trim() == "0") { 0.0 } else { own.map(|s| s.bw).filter(|&v| v > 0.0).unwrap_or(2.0) };
        let bc = own.and_then(|s| s.bc).unwrap_or(0x8a94a6);
        let fbg = inner.bg.unwrap_or(0xffffff);
        let fcol = inner.color.unwrap_or(if ((fbg >> 16 & 255) * 3 + (fbg >> 8 & 255) * 6 + (fbg & 255)) / 10 > 128 { 0x1d1d1f } else { 0xe8ecf2 });
        // Raqamlar (element, maydon, svg, canvas, details, konteyner seriyalari) — siljitiladi
        let eoff = self.doc.elems.len();
        let keep = eoff + inner.elems.len() < 60_000;
        let remap = |v: u16| if v == NO_EL || !keep { fel } else { v + eoff as u16 };
        for e in &inner.elems {
            const KEEP: [&str; 5] = ["input", "textarea", "select", "button", "label"];
            let tag = if KEEP.contains(&e.tag.as_str()) { e.tag.clone() } else { String::from("#frame") };
            if keep {
                self.doc.elems.push(ElInfo { id: String::new(), tag, onclick: None, classes: Vec::new(), parent: remap(e.parent), label_for: String::new(), style: String::new(), attrs: Vec::new(), nth: 0, after: u32::MAX, ser: 0, after_t: u32::MAX, empty: false });
            }
        }
        let ioff = self.doc.inputs.len() as u16;
        for mut inp in inner.inputs {
            inp.form = NO_EL;
            inp.el = remap(inp.el);
            self.doc.inputs.push(inp);
        }
        let soff = self.doc.svgs.len();
        self.doc.svgs.extend(inner.svgs);
        let coff = self.doc.canvases.len();
        for mut c in inner.canvases {
            c.el = remap(c.el);
            self.doc.canvases.push(c);
        }
        for mut v in inner.videos {
            v.el = remap(v.el);
            v.canvas += coff;
            self.doc.videos.push(v);
        }
        let doff = self.doc.details.len() as u16;
        self.doc.details.extend(inner.details);
        let base = self.serial;
        let mut top = 0u32;
        let sh = |v: u32| if v == 0 { 0 } else { v + base };
        let mut blocks = inner.blocks;
        if blocks.is_empty() {
            blocks.push(Block { kind: Kind::P, spans: Vec::new(), ..tmpl.clone() });
        }
        for b in blocks.iter_mut() {
            top = top.max(b.flex).max(b.fcol).max(b.oser).max(b.pk).max(b.aser).max(b.bgk).max(b.clip).max(b.ibg).max(b.ibc);
            b.clip = if b.clip == 0 { tmpl.clip } else { sh(b.clip) };
            b.el = remap(b.el);
            for sp in b.spans.iter_mut() {
                sp.el = remap(sp.el);
                if sp.input != NO_EL {
                    sp.input += ioff;
                }
            }
            if let Some(n) = b.src.strip_prefix("svg:").and_then(|n| n.parse::<usize>().ok()) {
                b.src = alloc::format!("svg:{}", n + soff);
            } else if let Some(n) = b.src.strip_prefix("canvas:").and_then(|n| n.parse::<usize>().ok()) {
                b.src = alloc::format!("canvas:{}", n + coff);
            }
            b.det = if b.det == NO_EL { tmpl.det } else { b.det + doff };
            b.hidden |= tmpl.hidden;
            if tmpl.flex != 0 {
                // iframe ning özi flex/grid ustunida — ichki flex tekislanadi
                (b.flex, b.fcol, b.fmode, b.fgap, b.gcols, b.fjust, b.fw, b.fgrow, b.rspan, b.fopt, b.ford, b.fself, b.fgmin) = (tmpl.flex, tmpl.fcol, tmpl.fmode, tmpl.fgap, tmpl.gcols, tmpl.fjust, tmpl.fw, tmpl.fgrow, tmpl.rspan, tmpl.fopt, tmpl.ford, tmpl.fself, tmpl.fgmin);
                b.fchain = tmpl.fchain.clone();
            } else {
                (b.flex, b.fcol) = (sh(b.flex), sh(b.fcol));
            }
            (b.oser, b.pk, b.aser) = (sh(b.oser), sh(b.pk), sh(b.aser));
            if tmpl.ibg != 0 {
                // iframe ning özi inline-block içida — ichki inline-block lar oddiy mazmun
                (b.ibg, b.ibc, b.ibw, b.ibwpx, b.iva, b.ijust) = (tmpl.ibg, tmpl.ibc, tmpl.ibw, tmpl.ibwpx, tmpl.iva, tmpl.ijust);
            } else {
                (b.ibg, b.ibc) = (sh(b.ibg), sh(b.ibc));
            }
            b.copy_pos(&tmpl);
            if b.color.is_none() {
                b.color = Some(fcol);
            }
        }
        self.serial = base + top + 1;
        let key = self.serial;
        for b in blocks.iter_mut() {
            // Bitta ramka-quti: ichki hujjat foni, çegara, iframe kengligi
            (b.bg, b.bgk, b.pad, b.bw, b.bc, b.radius, b.maxw, b.wpx, b.center, b.bmt, b.bmb) = (Some(fbg), key, 8.0, border, Some(bc), [2.0; 4], width, 0.0, false, 6.0, 6.0);
            (b.grad, b.shadow) = (None, None);
            b.outer = Vec::new();
        }
        self.doc.blocks.extend(blocks);
    }
    fn start(&mut self, k: Kind) {
        self.flush();
        // display:none bölsa ham blok yaratiladi (hidden) — JS keyin körsatişi mumkin
        self.cur = Some(self.new_block(k));
    }
    fn text(&mut self, t: &str) {
        if self.in_title {
            self.doc.title.push_str(&decode_entities(t));
            return;
        }
        // Körinadigan blok içidagi yaşirin qator elementi — taşlanadi
        if self.hidden() && self.cur.as_ref().is_some_and(|b| !b.hidden) {
            return;
        }
        let mut s = decode_entities(t);
        let depth = self.stack.len();
        self.bdo_rtl.retain(|&d| d <= depth);
        if !self.bdo_rtl.is_empty() {
            s = s.chars().rev().collect();
        }
        // white-space: pre / pre-wrap — bo'şliqlar va \n saqlanadi; pre-line — faqat \n
        let ws = self.top().ws;
        let keep = self.pre > 0 || ws == 2 || ws == 3;
        if self.pre == 0 && keep {
            s = s.replace("\r\n", "\n").replace('\t', "    ");
            // bloklar orasidagi böş (faqat bo'şliq) matn — yangi qator yaratmaydi
            if s.trim().is_empty() && self.cur.as_ref().is_none_or(|b| b.spans.is_empty()) {
                return;
            }
        }
        if !keep {
            let mut c = String::new();
            let mut sp = false;
            for ch in s.chars() {
                if ch == '\n' && ws == 4 {
                    while c.ends_with(' ') {
                        c.pop();
                    }
                    c.push('\n');
                    sp = true;
                } else if ch.is_whitespace() {
                    if !sp {
                        c.push(' ');
                    }
                    sp = true;
                } else {
                    c.push(ch);
                    sp = false;
                }
            }
            s = c;
            if s.trim().is_empty() && self.cur.as_ref().is_none_or(|b| b.spans.is_empty()) {
                return;
            }
        }
        if self.cur.is_none() {
            let k = if self.pre > 0 { Kind::Pre } else { Kind::P };
            self.cur = Some(self.new_block(k));
        }
        let st = self.top();
        let link = self.stack.iter().rev().find_map(|o| o.link.clone());
        let code = self.pre > 0 || self.stack.iter().any(|o| matches!(o.tag.as_str(), "code" | "kbd" | "samp" | "tt"));
        let button = self.stack.iter().any(|o| o.tag == "button");
        let input = self.stack.iter().rev().find(|o| o.input != NO_EL).map(|o| o.input).unwrap_or(NO_EL);
        let mut fx = 0u16;
        for o in &self.stack {
            fx |= match o.tag.as_str() {
                "i" | "em" | "cite" | "var" | "dfn" | "address" => FX_ITALIC,
                "u" | "ins" => FX_UNDER,
                "s" | "strike" | "del" => FX_STRIKE,
                "sup" => FX_SUP,
                "sub" => FX_SUB,
                "kbd" => FX_KBD,
                "mark" => FX_MARK,
                "abbr" | "acronym" => FX_DOTTED,
                _ => 0,
            };
        }
        if st.italic {
            fx |= FX_ITALIC;
        }
        if st.strike {
            fx |= FX_STRIKE;
        }
        if st.underline == Some(true) {
            fx |= FX_UNDER;
        }
        if st.invis {
            fx |= FX_INVIS;
        }
        if st.nptr {
            fx |= FX_NOPTR;
        }
        let el = self.el();
        let fl = match self.fl_pend {
            Some((d, _)) if self.stack.len() < d => {
                self.fl_pend = None;
                None
            }
            Some((_, f)) if !s.trim().is_empty() => {
                self.fl_pend = None;
                Some(f)
            }
            _ => None,
        };
        let fline = match self.fline_pend {
            Some((d, _)) if self.stack.len() < d => {
                self.fline_pend = None;
                None
            }
            Some((_, f)) => Some(f),
            None => None,
        };
        let b = self.cur.as_mut().unwrap();
        if st.tgrad.is_some() {
            b.tgrad = st.tgrad;
        }
        if fline.is_some() && b.fline.is_none() {
            b.fline = fline;
        }
        if b.spans.is_empty() && !keep {
            s = String::from(s.trim_start());
        }
        if st.tt != 0 {
            let prev = b.spans.last().and_then(|sp| sp.text.chars().last()).unwrap_or(' ');
            s = text_transform(&s, st.tt, prev);
        }
        let underline = st.underline.unwrap_or(false) && link.is_some();
        // ::first-letter: boşidagi tinish belgilari + birinçi harf alohida uslubda
        if let Some(f) = fl {
            let lead = s.len() - s.trim_start().len();
            let mut end = lead;
            for (i, ch) in s[lead..].char_indices() {
                end = lead + i + ch.len_utf8();
                if ch.is_alphanumeric() {
                    break;
                }
            }
            let first: String = s[..end].into();
            s = s[end..].into();
            b.spans.push(Span { text: first, link: link.clone(), bold: f.bold, code: code || f.mono, br: false, color: f.color, size: f.size, el, button, underline, input, fx: if f.italic { fx | FX_ITALIC } else { fx }, ls: f.ls, tsh: f.tsh, deco: f.tdeco, fams: f.fams });
            if s.is_empty() {
                return;
            }
        }
        b.spans.push(Span { text: s, link, bold: st.bold, code: code || st.mono, br: false, color: st.color, size: st.size, el, button, underline, input, fx, ls: st.ls, tsh: st.tsh, deco: st.tdeco, fams: st.fams });
    }
    /// Forma maydonini ro'yxatga oladi. `el` — tayyor element (yöq bölsa id/onclick dan yaratiladi).
    fn add_input(&mut self, kind: u8, tag: &str, value: String, el: Option<u16>) -> u16 {
        let el = el.unwrap_or_else(|| {
            let id = attr(tag, "id").unwrap_or_default();
            let onclick = attr(tag, "onclick");
            let classes: Vec<String> = attr(tag, "class").map(|c| c.split_whitespace().map(String::from).collect()).unwrap_or_default();
            let parent = self.el();
            let attrs = if self.need.0 { all_attrs(tag) } else { Vec::new() };
            self.doc.elems.push(ElInfo { id, tag: String::from("input"), onclick, classes, parent, label_for: String::new(), style: attr(tag, "style").unwrap_or_default(), attrs, nth: 0, after: u32::MAX, ser: 0, after_t: u32::MAX, empty: false });
            (self.doc.elems.len() - 1) as u16
        });
        let size = attr(tag, "size").and_then(|v| v.parse().ok()).unwrap_or(if kind == 0 || kind == 3 { 20 } else { 0 });
        // CSS dan maydon ranglari (input[type=password], .forma input …)
        let (mut bg, mut bc, mut fg, mut phc) = (None, None, None, None);
        if matches!(kind, 0 | 3) {
            let tname = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("input").to_ascii_lowercase();
            let id = attr(tag, "id").unwrap_or_default();
            let classes: Vec<String> = attr(tag, "class").map(|c| c.split_whitespace().map(String::from).collect()).unwrap_or_default();
            let attrs = if self.need.0 { all_attrs(tag) } else { Vec::new() };
            let parent = self.top();
            let st = self.style_for(&parent, &self.top_vars(), &tname, &id, &classes, &attrs, attr(tag, "style").as_deref()).0;
            bg = st.bg;
            bc = st.bc.filter(|_| st.bw > 0.0);
            fg = st.color.filter(|c| Some(*c) != parent.color);
            if self.pe_more & 4 != 0 {
                phc = self.style_for_pe(&st, &self.top_vars(), &tname, &id, &classes, &attrs, None, css::PE_PLACEHOLDER).1.and_then(|(x, _)| x.color);
            }
        }
        self.doc.inputs.push(Input {
            kind,
            name: attr(tag, "name").unwrap_or_default(),
            value,
            placeholder: attr(tag, "placeholder").unwrap_or_default(),
            form: self.form,
            el,
            size,
            checked: attr(tag, "checked").is_some() || tag.split_whitespace().any(|w| w.eq_ignore_ascii_case("checked")),
            options: Vec::new(),
            radio: false,
            min: attr(tag, "min").and_then(|v| v.trim().parse().ok()).unwrap_or(0.0),
            max: attr(tag, "max").and_then(|v| v.trim().parse().ok()).unwrap_or(if kind == 9 { 1.0 } else { 100.0 }),
            bg,
            bc,
            fg,
            phc,
        });
        (self.doc.inputs.len() - 1) as u16
    }
    /// Maydonni joriy blokka qöyadi.
    fn input_span(&mut self, idx: u16) {
        if self.doc.inputs[idx as usize].kind == 4 || (self.hidden() && self.cur.as_ref().is_some_and(|b| !b.hidden)) {
            return;
        }
        if self.cur.is_none() {
            self.cur = Some(self.new_block(Kind::P));
        }
        let st = self.top();
        let el = self.doc.inputs[idx as usize].el;
        let b = self.cur.as_mut().unwrap();
        b.spans.push(Span { text: String::from("\u{2007}"), link: None, bold: false, code: false, br: false, color: st.color, size: st.size, el, button: false, underline: false, input: idx, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
    }
    /// Havola matni (media / iframe kartoçkalari uçun).
    /// <audio>/<video> kartoçkasi: video — poster rasmi (bölsa), audio — ijro tugmasi
    /// (`zamin-play:` havolasi; GUI WAV ni virtio-sound orqali çaladi) va yuklab oliş havolasi.
    fn media_card(&mut self, kind: &str, msrc: String, poster: String, mw: u16, mh: u16) {
        self.flush();
        let fname = String::from(msrc.rsplit('/').next().unwrap_or("").split('?').next().unwrap_or(""));
        let fname = if fname.is_empty() || msrc.starts_with("data:") { String::from("media") } else { fname };
        let link = if msrc.is_empty() { None } else { Some(msrc.clone()) };
        if kind == "video" {
            if !poster.is_empty() {
                let mut blk = self.new_block(Kind::Img);
                blk.src = poster;
                blk.iw = mw;
                blk.ih = mh;
                blk.spans.push(Span { text: alloc::format!("▶ {}", fname), link: link.clone(), bold: false, code: false, br: false, color: None, size: 14.0, el: self.el(), button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
                self.doc.blocks.push(blk);
            }
            self.start(Kind::P);
            self.link_text(&alloc::format!("▶ Video {}: (bosing — yuklab oçiş)", fname), link);
        } else {
            self.start(Kind::P);
            let play = if msrc.is_empty() { None } else { Some(alloc::format!("zamin-play:{}", msrc)) };
            self.link_text(&alloc::format!("▶ Ijro / ■ töxtatiş — ♪ {}", fname), play);
            self.text("  ");
            self.link_text("↓ yuklab oliş", link);
        }
        self.flush();
    }
    /// <video>: canvas bloki (kadrlar GUI tomonidan çiziladi) + boşqaruv paneli.
    fn video_block(&mut self, msrc: String, poster: String, mw: u16, mh: u16) {
        self.flush();
        let t = core::mem::take(&mut self.media_tag);
        let el = self.media_el;
        let mut blk = self.new_block(Kind::Img);
        let (w, h) = match (mw, mh) {
            (0, 0) => (320, 180),
            (w, 0) => (w, w * 9 / 16),
            (0, h) => (h * 16 / 9, h),
            (w, h) => (w, h),
        };
        blk.iw = w;
        blk.ih = h;
        blk.el = el;
        blk.spans.push(Span { text: String::from("video"), link: None, bold: false, code: false, br: false, color: None, size: 14.0, el, button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
        let ci = self.doc.canvases.len();
        blk.src = alloc::format!("canvas:{}", ci);
        let mut cv = crate::canvas::Canvas::new(el, w as usize, h as usize);
        for p in cv.px.iter_mut() {
            *p = 0xff000000;
        }
        self.doc.canvases.push(cv);
        self.doc.blocks.push(blk);
        let flag = |k: &str| attr(&t, k).is_some() || t.split(|c: char| c.is_whitespace() || c == '/' || c == '>').any(|w| w.eq_ignore_ascii_case(k));
        self.doc.videos.push(VideoEl {
            el,
            canvas: ci,
            src: msrc,
            poster,
            controls: flag("controls"),
            autoplay: flag("autoplay"),
            looping: flag("loop"),
            muted: flag("muted"),
            volume: 1.0,
            ..Default::default()
        });
    }
    fn link_text(&mut self, text: &str, link: Option<String>) {
        if self.cur.is_none() {
            self.cur = Some(self.new_block(Kind::P));
        }
        let st = self.top();
        let el = self.el();
        if let Some(b) = self.cur.as_mut() {
            b.spans.push(Span { text: String::from(text), link, bold: true, code: false, br: false, color: st.color, size: st.size, el, button: false, underline: true, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
        }
    }
    fn br(&mut self) {
        if let Some(b) = self.cur.as_mut() {
            let size = b.size;
            b.spans.push(Span { text: String::new(), link: None, bold: false, code: false, br: true, color: None, size, el: NO_EL, button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
        }
    }
    /// Bo'ş (void) element (hr, br, img) ni röyxatga oladi — stekka qöşilmaydi.
    fn void_el(&mut self, name: &str, tag: &str) -> u16 {
        if self.doc.elems.len() >= 60_000 {
            return self.el();
        }
        let classes: Vec<String> = attr(tag, "class").unwrap_or_default().split_whitespace().map(String::from).collect();
        let parent = self.el();
        let id = attr(tag, "id").unwrap_or_default();
        self.doc.elems.push(ElInfo { id, tag: String::from(name), onclick: attr(tag, "onclick"), classes, parent, label_for: String::new(), style: attr(tag, "style").unwrap_or_default(), attrs: all_attrs(tag), nth: 0, after: u32::MAX, ser: 0, after_t: u32::MAX, empty: true });
        (self.doc.elems.len() - 1) as u16
    }
    fn open(&mut self, name: &str, tag: &str) {
        let mut id = attr(tag, "id").unwrap_or_default();
        if id.is_empty() && name == "a" {
            id = attr(tag, "name").unwrap_or_default(); // <a name="…"> — yakor
        }
        let classes: Vec<String> = attr(tag, "class").map(|c| c.split_whitespace().map(String::from).collect()).unwrap_or_default();
        let mut parent = self.top();
        // dir="rtl" / dir="ltr" — CSS `direction` dan oldin (CSS ustun turadi)
        //   Qator içidagi elementlar (span, bdo…) blok yönalişini özgartirmaydi;
        //   <bdo dir=rtl> — belgilar tartibi teskari çiziladi (bidi override).
        let inline_dir = matches!(name, "bdo" | "bdi" | "span" | "a" | "b" | "i" | "em" | "strong" | "q" | "cite" | "output" | "small" | "mark");
        match attr(tag, "dir").map(|d| d.to_ascii_lowercase()).as_deref() {
            Some("rtl") if name == "bdo" => self.bdo_rtl.push(self.stack.len() + 1),
            Some("rtl") if !inline_dir => parent.rtl = true,
            Some("ltr") if !inline_dir => parent.rtl = false,
            _ => {}
        }
        // Haqiqiy <html>/<body> tegi yaşirin elementning örnini egallaydi
        if (name == "html" || name == "body") && self.kids_of(self.stack.len()).last().is_some_and(|k| k.tag == name) {
            self.kids_mut().pop();
        }
        let attrs = if self.need.0 { all_attrs(tag) } else { Vec::new() };
        let (mut st, vars) = {
            let style = attr(tag, "style");
            self.style_for(&parent, &self.top_vars(), name, &id, &classes, &attrs, style.as_deref())
        };
        // ::first-letter / ::marker — elementning öz uslubidan
        if self.pe_more & 1 != 0 {
            if let Some((fs, _)) = self.style_for_pe(&st, &vars, name, &id, &classes, &attrs, None, css::PE_FIRST_LETTER).1 {
                self.fl_pend = Some((self.stack.len() + 1, fs));
            }
        }
        if self.pe_more & 8 != 0 {
            if let Some((fs, _)) = self.style_for_pe(&st, &vars, name, &id, &classes, &attrs, None, css::PE_FIRST_LINE).1 {
                self.fline_pend = Some((self.stack.len() + 1, (fs.color, fs.bold, fs.tdeco)));
            }
        }
        if self.pe_more & 2 != 0 {
            self.next_marker = self.style_for_pe(&st, &vars, name, &id, &classes, &attrs, None, css::PE_MARKER).1;
        }
        // Eski HTML atributlari
        if let Some(c) = attr(tag, "bgcolor").and_then(|c| css::parse_color(&c)) {
            st.bg = Some(c);
        }
        if name == "font" {
            if let Some(c) = attr(tag, "color").and_then(|c| css::parse_color(&c)) {
                st.color = Some(c);
            }
            if let Some(sz) = attr(tag, "size") {
                const SIZES: [f32; 7] = [10.0, 13.0, 16.0, 18.0, 24.0, 32.0, 48.0];
                let t = sz.trim();
                let n: i32 = if let Some(r) = t.strip_prefix('+') { 3 + r.parse::<i32>().unwrap_or(0) } else if let Some(r) = t.strip_prefix('-') { 3 - r.parse::<i32>().unwrap_or(0) } else { t.parse().unwrap_or(3) };
                st.size = SIZES[(n.clamp(1, 7) - 1) as usize];
            }
        }
        // Jadval qatori: border-collapse / border-spacing → kataklar orasi (-1 — nol)
        if name == "tr" && st.gap == 0.0 && st.tsp >= 0.0 {
            st.gap = if st.tsp > 0.0 { st.tsp } else { -1.0 };
        }
        // Jadval kataklari: border / cellpadding atributlari, colspan
        if name == "td" || name == "th" {
            if self.tborder.last().copied().unwrap_or(false) {
                st.bw = st.bw.max(1.0);
                st.bc = st.bc.or(Some(0x808080));
                st.pad = st.pad.max(4.0);
            }
            if let Some(c) = attr(tag, "colspan").and_then(|v| v.trim().parse::<f32>().ok()) {
                st.grow = c.clamp(1.0, 12.0);
            }
            if let Some(w) = attr(tag, "width") {
                if let Some(p) = w.strip_suffix('%') {
                    if let Ok(v) = p.trim().parse::<f32>() {
                        st.maxw = Some((v, true));
                        st.wpx = 0.0;
                    }
                } else if let Ok(v) = w.trim().parse::<f32>() {
                    st.maxw = Some((v, false));
                    st.wpx = 0.0;
                }
            }
        }
        if name == "table" || name == "img" {
            if let Some(w) = attr(tag, "width").filter(|w| w.ends_with('%')) {
                if let Ok(v) = w.trim_end_matches('%').trim().parse::<f32>() {
                    st.maxw = Some((v, true));
                }
            }
        }
        if let Some(a) = attr(tag, "align") {
            st.align = match a.to_ascii_lowercase().as_str() {
                "center" => 1,
                "right" => 2,
                "left" => 3,
                "justify" => 5,
                _ => st.align,
            };
        }
        if attr(tag, "hidden").is_some() || tag.split_whitespace().any(|w| w.eq_ignore_ascii_case("hidden")) {
            st.hidden = true;
        }
        // <dialog> faqat `open` atributi bilan körinadi
        if name == "dialog" && attr(tag, "open").is_none() && !tag.split_whitespace().any(|w| w.eq_ignore_ascii_case("open")) {
            st.hidden = true;
        }
        let onclick = attr(tag, "onclick");
        // Har bir element ro'yxatga olinadi (JS: querySelectorAll, classList, hodisalar qalqişi)
        let el = if self.doc.elems.len() < 60_000 {
            let label_for = if name == "label" { attr(tag, "for").unwrap_or_default() } else { String::new() };
            let all = if attrs.is_empty() { all_attrs(tag) } else { attrs.clone() };
            self.doc.elems.push(ElInfo { id: id.clone(), tag: String::from(name), onclick, classes: classes.clone(), parent: self.el(), label_for, style: attr(tag, "style").unwrap_or_default(), attrs: all, nth: 0, after: u32::MAX, ser: self.serial + 1, after_t: u32::MAX, empty: self.next_empty });
            (self.doc.elems.len() - 1) as u16
        } else {
            self.el()
        };
        // :hover / :focus da fon oladigan blok element — quti oldindan (fonsiz) oçiladi
        if self.dynb && !st.is_box() && !st.ib && (st.block == Some(true) || st.block.is_none() && matches!(name, "div" | "section" | "article" | "form" | "fieldset" | "aside" | "nav" | "header" | "footer" | "main" | "label")) && css::dyn_box(&self.rules, name, &id, &classes) {
            st.bx.hot = true;
        }
        // CSS hisoblagiçlari
        self.bump_counters(&st);
        // background-image: url(...) — manzil qoidalardan topilib, yuklaş ro'yxatiga
        if let Some(bi) = st.bx.bgimg {
            self.note_bg_url(bi.url, attr(tag, "style").as_deref());
        }
        // Effektli element: transform / transition / animation / sticky
        if (st.tf.is_some() || st.tr.is_some() || st.an.is_some() || st.sticky || st.filt.is_some()) && self.doc.fx.len() < 4000 && name != "html" && name != "body" {
            let v = FxV::of(&st);
            let sticky = if st.sticky { st.ins[0].or(Some(0.0)) } else { None };
            self.doc.fx.push(ElFx { el, ser: self.serial + 1, ser_end: 0, el_end: el, filt: st.filt, tr: st.tr, an: st.an, sticky, from: v, to: v, t0: now_ms() });
            // şaffoflik effektda qöllanadi (animatsiya 0 dan boşlasa ham matn ranglari buzilmaydi)
            st.opacity = 1.0;
        }
        if name == "body" || name == "html" {
            if st.bg.is_some() {
                self.doc.bg = st.bg;
            }
            if st.color.is_some() {
                self.doc.color = st.color;
            }
        }
        let link = if name == "a" { attr(tag, "href") } else { None };
        self.serial += 1;
        let serial = self.serial;
        let rspan = if name == "td" || name == "th" { attr(tag, "rowspan").and_then(|v| v.trim().parse::<u8>().ok()).unwrap_or(1).clamp(1, 64) } else { st.bx.rspan.max(1) };
        let nb = self.doc.blocks.len();
        let nth = self.kids_of(self.stack.len()).len() as u32 + 1;
        let after = if self.need.2 { self.next_after } else { u32::MAX };
        if self.need.1 {
            self.kids_mut().push(Sib { tag: String::from(name), id: id.clone(), classes: classes.clone(), attrs: attrs.clone() });
        } else {
            self.kids_mut().push(Sib { tag: String::from(name), id: String::new(), classes: Vec::new(), attrs: Vec::new() });
        }
        self.stack.push(Open { tag: String::from(name), id, classes, sty: st, el, link, serial, input: NO_EL, rspan, nb, vars, attrs, nth, after, after_t: if self.need.2 { self.next_after_t } else { u32::MAX }, empty: self.need.2 && self.next_empty, kids: Vec::new() });
    }
    /// `::before` / `::after` (`which`): joriy (steq tepasidagi) element uçun uslub va `content`
    /// hisoblanadi; bor bölsa — sintetik qator içi (yoki display: block / inline-block bölsa — blok)
    /// tugun: elementning birinçi / oxirgi bolasi. DOM ro'yxatiga (JS) qöşilmaydi.
    fn pseudo(&mut self, which: u8) {
        let Some(n) = self.stack.len().checked_sub(1) else { return };
        if self.stack[n].sty.hidden {
            return;
        }
        let got = {
            let prevs: Vec<Vec<ElRef>> = (0..=n)
                .map(|lv| {
                    if !self.need.1 {
                        return Vec::new();
                    }
                    let kids = self.kids_of(lv);
                    let upto = (self.stack[lv].nth as usize).saturating_sub(1).min(kids.len());
                    kids[upto.saturating_sub(512)..upto].iter().map(|s| ElRef { tag: &s.tag, id: &s.id, classes: &s.classes, attrs: &s.attrs, ..ElRef::default() }).collect()
                })
                .collect();
            let refs: Vec<ElRef> = self
                .stack
                .iter()
                .enumerate()
                .map(|(k, o)| ElRef { tag: &o.tag, id: &o.id, classes: &o.classes, hover: false, attrs: &o.attrs, nth: o.nth, after: o.after, prev: &prevs[k], focus: 0, desc: &[], after_t: o.after_t, empty: o.empty })
                .collect();
            let o = &self.stack[n];
            css::compute_pseudo(&o.sty, &o.vars, &self.rules, &refs[n], &refs[..n], which)
        };
        let Some((st, text)) = got else { return };
        if st.hidden {
            return;
        }
        let tag = String::from(if which == css::PE_BEFORE { "::before" } else { "::after" });
        let blk = st.block == Some(true) || st.ib;
        if blk {
            self.flush();
        }
        self.serial += 1;
        let (el, vars, nb) = (self.el(), self.top_vars(), self.doc.blocks.len());
        self.stack.push(Open { tag: tag.clone(), id: String::new(), classes: Vec::new(), sty: st, el, link: None, serial: self.serial, input: NO_EL, rspan: 1, nb, vars, attrs: Vec::new(), nth: 0, after: u32::MAX, after_t: u32::MAX, empty: false, kids: Vec::new() });
        self.bump_counters(&st);
        let text = if text.contains('\u{E000}') { fill_counters(&text, &self.counters) } else { text };
        if !text.is_empty() {
            // CSS matni — HTML belgilar sifatida emas (& aynan qoladi)
            self.text(&text.replace('&', "&amp;"));
        }
        if blk {
            self.flush();
        }
        self.close(&tag);
        if blk {
            self.flush();
        }
    }
    /// rowspan: joriy qatorda yuqoridan çozilgan kataklar uçun bo'ş joy egallovçi kataklar.
    /// `all` — qator oxiri (qolgan hamma ustunlar), aks holda faqat joriy ustundagilar.
    fn rs_fill(&mut self, all: bool) {
        let Some(tr) = self.stack.iter().rposition(|o| o.tag == "tr") else { return };
        let Some(g) = self.tgrid.last_mut() else { return };
        if !g.in_row {
            return;
        }
        let mut out: Vec<(Option<(f32, bool)>, f32)> = Vec::new();
        loop {
            let (row, col) = (g.row, g.col);
            let hit = g.pend.iter_mut().filter(|p| p.left > 0 && p.row != row && (p.start == col || (all && p.start >= col))).min_by_key(|p| p.start);
            match hit {
                Some(p) => {
                    p.left -= 1;
                    p.row = row;
                    g.col = p.start + p.n;
                    out.push((p.fw, p.grow));
                }
                None => break,
            }
        }
        g.pend.retain(|p| p.left > 0);
        if out.is_empty() {
            return;
        }
        self.flush();
        let (tser, tsty) = (self.stack[tr].serial, self.stack[tr].sty);
        for (fw, grow) in out {
            self.serial += 1;
            let mut b = self.new_block(Kind::P);
            b.flex = tser;
            b.fcol = self.serial;
            b.fmode = tsty.flex;
            b.fgap = tsty.gap;
            b.fjust = tsty.justify;
            b.fw = fw;
            b.fwpx = 0.0;
            b.fgrow = grow;
            b.rspan = 0; // joy egallovçi
            (b.bg, b.bgk, b.pad, b.bw, b.bc, b.radius, b.maxw, b.wpx, b.center) = (None, 0, 0.0, 0.0, None, [0.0; 4], None, 0.0, false);
            (b.grad, b.shadow) = (None, None);
            b.outer = Vec::new();
            b.spans.push(Span { text: String::from("\u{2007}"), link: None, bold: false, code: false, br: false, color: None, size: b.size, el: NO_EL, button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
            self.doc.blocks.push(b);
        }
    }
    /// Yangi katak: avval egallangan ustunlarni töldiradi, keyin rowspan ni yozib qöyadi.
    fn rs_cell(&mut self, tag: &str) {
        self.rs_fill(false);
        let Some(g) = self.tgrid.last_mut() else { return };
        if !g.in_row {
            return;
        }
        let n = attr(tag, "colspan").and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, 12);
        let r = attr(tag, "rowspan").and_then(|v| v.trim().parse::<u8>().ok()).unwrap_or(1).clamp(1, 64);
        if r > 1 {
            g.pend.push(Pend { start: g.col, n, left: r - 1, row: g.row, fw: None, grow: n as f32 });
        }
        g.col += n;
        if r > 1 {
            self.rs_new = true;
        }
    }
    fn close(&mut self, name: &str) {
        // Böş, lekin height / min-height li blok: joy egallovçi blok (keyingi blok pastga suriladi)
        if let Some(o) = self.stack.iter().rev().find(|o| o.tag == name) {
            if (o.sty.h.is_some() || o.sty.minh.is_some() || (o.sty.ar > 0.0 && o.sty.maxw.is_some())) && blockish(o) && o.tag != "body" && o.tag != "html" {
                let (nb, el) = (o.nb, o.el);
                self.flush();
                let empty = !self.doc.blocks[nb.min(self.doc.blocks.len())..].iter().any(|b| b.el == el || self.doc.within(b.el, el));
                if empty {
                    let mut b = self.new_block(Kind::P);
                    b.spans.push(Span { text: String::from("\u{2007}"), link: None, bold: false, code: false, br: false, color: None, size: b.size, el, button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
                    self.doc.blocks.push(b);
                }
            }
        }
        if let Some(k) = self.stack.iter().rposition(|o| o.tag == name) {
            self.end_fx(k);
            self.stack.truncate(k);
        }
    }
    fn bump_counters(&mut self, st: &Sty) {
        if let Some((n, v)) = st.creset {
            self.counters.insert(n, v);
        }
        if let Some((n, v)) = st.cinc {
            *self.counters.entry(n).or_insert(0) += v;
        }
    }
    /// background-image url xeşi → haqiqiy manzil (qoidalar yoki inline style dan) — doc.bgurls ga.
    fn note_bg_url(&mut self, h: u64, inline: Option<&str>) {
        if self.doc.bgurls.len() >= 32 || self.doc.bgurls.iter().any(|u| css::name_hash(u) == h) {
            return;
        }
        let found = inline
            .and_then(|st| css::extract_url(st).filter(|u| css::name_hash(u) == h))
            .or_else(|| self.rules.iter().flat_map(|r| r.decls.iter()).filter(|(k, _)| k.starts_with("background")).find_map(|(_, v)| css::extract_url(v).filter(|u| css::name_hash(u) == h)));
        if let Some(u) = found {
            self.doc.bgurls.push(u);
        }
    }
    /// Steqdan `k` dan yuqoridagilar yopilmoqda: effektli elementlarning avlodlar oralig'i yoziladi.
    fn end_fx(&mut self, k: usize) {
        if self.doc.fx.is_empty() {
            return;
        }
        let (ser, el) = (self.serial, (self.doc.elems.len().max(1) - 1) as u16);
        for o in &self.stack[k.min(self.stack.len())..] {
            if let Some(f) = self.doc.fx.iter_mut().rev().find(|f| f.ser == o.serial && f.ser_end == 0) {
                f.ser_end = ser;
                f.el_end = el;
            }
        }
    }
}

/// Belgisiz ro'yxat elementi (`list-style-type: none`) — `Block::mark` dagi maxsus qiymat.
pub const MARK_NONE: &str = "\u{0}";

/// list-style-type (css::LS_*) böyiça belgi; LS_DEFAULT — None (teg böyiça: ul — •, ol — type).
fn list_style_mark(lst: u8, n: i32) -> Option<String> {
    let num = |ty: char| alloc::format!("{}.", list_marker(n, ty));
    Some(match lst {
        css::LS_DISC => String::from("•"),
        css::LS_CIRCLE => String::from("◦"),
        css::LS_SQUARE => String::from("▪"),
        css::LS_DECIMAL => num('1'),
        css::LS_LOWER_ALPHA => num('a'),
        css::LS_UPPER_ALPHA => num('A'),
        css::LS_LOWER_ROMAN => num('i'),
        css::LS_UPPER_ROMAN => num('I'),
        css::LS_NONE => String::from(MARK_NONE),
        l if l >= css::LS_CUSTOM => return css::counter_style_text(l, n),
        _ => return None,
    })
}

/// Ro'yxat belgisi: 1, a, A, i, I turlari.
fn list_marker(n: i32, ty: char) -> String {
    let n = n.max(0);
    match ty {
        'a' | 'A' => {
            let mut v = n.max(1) as u32;
            let mut s = Vec::new();
            while v > 0 {
                v -= 1;
                s.push((b'a' + (v % 26) as u8) as char);
                v /= 26;
            }
            let r: String = s.into_iter().rev().collect();
            if ty == 'A' { r.to_uppercase() } else { r }
        }
        'i' | 'I' => {
            const R: [(i32, &str); 13] = [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
            let mut v = n.clamp(1, 3999);
            let mut s = String::new();
            for (k, r) in R {
                while v >= k {
                    s.push_str(r);
                    v -= k;
                }
            }
            if ty == 'I' { s.to_uppercase() } else { s }
        }
        _ => alloc::format!("{}", n),
    }
}

/// srcset dagi birinçi manzil ("a.png 1x, b.png 2x" → "a.png").
fn first_srcset(v: &str) -> String {
    String::from(v.split(',').next().unwrap_or("").split_whitespace().next().unwrap_or(""))
}

/// Baytlarni matnga: UTF-8, windows-1251, latin-1 / windows-1252 (Content-Type yoki <meta charset>).
pub fn decode_bytes(b: &[u8], ctype: &str) -> String {
    let probe = String::from_utf8_lossy(&b[..b.len().min(2048)]).to_ascii_lowercase();
    let cs = ctype
        .to_ascii_lowercase()
        .split("charset=")
        .nth(1)
        .map(|c| String::from(c.trim_matches(|ch: char| ch == '"' || ch == '\'' || ch.is_whitespace())))
        .or_else(|| probe.split("charset=").nth(1).map(|c| c.trim_start_matches(['"', '\'']).chars().take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_').collect()))
        .unwrap_or_default();
    match cs.as_str() {
        "windows-1251" | "cp1251" | "win-1251" => b.iter().map(|&c| cp1251(c)).collect(),
        "iso-8859-1" | "latin1" | "windows-1252" | "cp1252" | "us-ascii" | "ascii" => b
            .iter()
            .map(|&c| {
                const W: [u16; 32] = [
                    0x20ac, 0x81, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160, 0x2039, 0x152, 0x8d, 0x17d, 0x8f, 0x90, 0x2018,
                    0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0x9d, 0x17e, 0x178,
                ];
                if (0x80..0xa0).contains(&c) { char::from_u32(W[(c - 0x80) as usize] as u32).unwrap_or('?') } else { c as char }
            })
            .collect(),
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}

fn cp1251(c: u8) -> char {
    match c {
        0x00..=0x7f => c as char,
        0xc0..=0xff => char::from_u32(0x410 + (c - 0xc0) as u32).unwrap_or('?'),
        0xa8 => 'Ё',
        0xb8 => 'ё',
        0xa1 => 'Ў',
        0xa2 => 'ў',
        0xaa => 'Є',
        0xba => 'є',
        0xaf => 'Ї',
        0xbf => 'ї',
        0xb2 => 'І',
        0xb3 => 'і',
        0xa5 => 'Ґ',
        0xb4 => 'ґ',
        0x96 => '–',
        0x97 => '—',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x85 => '…',
        0xab => '«',
        0xbb => '»',
        0xb9 => '№',
        0xa0 => '\u{a0}',
        0x88 => '€',
        _ => '?',
    }
}

/// <link rel=stylesheet href=...> manzillari.
pub fn stylesheet_links(src: &str) -> Vec<String> {
    let low = src.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = low[from..].find("<link") {
        let st = from + i;
        let Some(e) = low[st..].find('>') else { break };
        let tag = &src[st + 1..st + e];
        if attr(tag, "rel").is_some_and(|r| r.to_ascii_lowercase().contains("stylesheet")) {
            if let Some(h) = attr(tag, "href") {
                out.push(h);
            }
        }
        from = st + e;
    }
    out
}

/// Hujjatdagi <style> mazmunlari.
/// Teg oxiri ('>' indeksi) — tirnoq içidagi '>' hisobga olinmaydi (`i` — '<' ning öçni).
fn tag_end_quoted(src: &str, i: usize) -> Option<usize> {
    let b = src.as_bytes();
    let mut q: Option<u8> = None;
    let mut prev = 0u8; // oxirgi böşliq bölmagan bayt
    for (k, &c) in b.iter().enumerate().skip(i + 1) {
        match q {
            Some(qc) if c == qc => q = None,
            Some(_) => {}
            None if (c == b'"' || c == b'\'') && prev == b'=' => q = Some(c),
            None if c == b'>' => return Some(k),
            None => {}
        }
        if !c.is_ascii_whitespace() {
            prev = c;
        }
    }
    None
}

/// `<iframe` teg boşimi (bayt indeksi `i` dagi '<')?
fn is_iframe_at(b: &[u8], i: usize) -> bool {
    b.get(i + 1..i + 7).is_some_and(|s| s.eq_ignore_ascii_case(b"iframe")) && b.get(i + 7).is_none_or(|c| !c.is_ascii_alphanumeric())
}

/// Teg matnidan `srcdoc="…"` atributini ajratadi: (qolgan teg, yeçilgan qiymat).
/// Qiymat içidagi `src=`, `style=` kabilar iframe ning özi atributlari deb öqilmasligi uçun.
pub fn split_srcdoc(tag: &str) -> (String, Option<String>) {
    let low = tag.to_ascii_lowercase();
    let lb = low.as_bytes();
    let mut from = 0;
    while let Some(p) = low[from..].find("srcdoc") {
        let i = from + p;
        let before_ok = i > 0 && lb[i - 1].is_ascii_whitespace();
        let mut k = i + 6;
        while k < lb.len() && lb[k].is_ascii_whitespace() {
            k += 1;
        }
        if before_ok && lb.get(k) == Some(&b'=') {
            k += 1;
            while k < lb.len() && lb[k].is_ascii_whitespace() {
                k += 1;
            }
            let (vs, ve, end) = match lb.get(k) {
                Some(&q) if q == b'"' || q == b'\'' => {
                    let e = low[k + 1..].find(q as char).map(|j| k + 1 + j).unwrap_or(lb.len());
                    (k + 1, e, (e + 1).min(lb.len()))
                }
                _ => {
                    let e = low[k..].find(|c: char| c.is_whitespace()).map(|j| k + j).unwrap_or(lb.len());
                    (k, e, e)
                }
            };
            let mut rest = String::from(&tag[..i]);
            rest.push(' ');
            rest.push_str(&tag[end..]);
            return (rest, Some(decode_entities(&tag[vs..ve])));
        }
        from = i + 6;
    }
    (String::from(tag), None)
}

/// HTML matnini `srcdoc` atributi qiymati sifatida xavfsiz yozadi.
pub fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Bir xil manbali `<iframe src>` lar: `fetch(src)` HTML qaytarsa, u `srcdoc` sifatida tegga
/// qöşiladi (keyin tahlilçi uni ichki hujjat sifatida chizadi; @media qayta tahlilida ham saqlanadi).
pub fn inline_iframes(src: &str, max: usize, mut fetch: impl FnMut(&str) -> Option<String>) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let (mut last, mut i, mut n) = (0, 0, 0);
    while let Some(p) = src[i..].find('<') {
        let st = i + p;
        if src[st..].starts_with("<!--") {
            i = src[st..].find("-->").map(|j| st + j + 3).unwrap_or(b.len());
            continue;
        }
        if !is_iframe_at(b, st) {
            i = st + 1;
            continue;
        }
        let Some(end) = tag_end_quoted(src, st) else { break };
        let tag = &src[st + 1..end];
        let (_, sd) = split_srcdoc(tag);
        if sd.is_none() && n < max {
            if let Some(u) = attr(tag, "src").filter(|u| !u.trim().is_empty()) {
                n += 1;
                if let Some(html) = fetch(u.trim()) {
                    out.push_str(&src[last..end]);
                    out.push_str(" srcdoc=\"");
                    out.push_str(&escape_attr(&html));
                    out.push('"');
                    last = end;
                }
            }
        }
        i = end + 1;
    }
    out.push_str(&src[last..]);
    out
}

fn inline_css(src: &str) -> String {
    let low = src.to_ascii_lowercase();
    let mut out = String::new();
    let mut from = 0;
    while let Some(i) = low[from..].find("<style") {
        let st = from + i;
        // iframe srcdoc içidagi <style> — ota hujjatga tegişli emas
        if let Some(f) = low[from..st].rfind("<iframe").map(|j| from + j) {
            if let Some(e) = tag_end_quoted(src, f).filter(|&e| e > st) {
                from = e + 1;
                continue;
            }
        }
        let Some(gt) = low[st..].find('>') else { break };
        let body = st + gt + 1;
        let end = low[body..].find("</style").map(|j| body + j).unwrap_or(low.len());
        out.push_str(&src[body..end]);
        out.push('\n');
        from = end;
    }
    out
}

pub fn parse(src: &str) -> Doc {
    parse_with(src, "")
}

/// HTML + tashqi CSS (<link> orqali yuklangan) → hujjat.
pub fn parse_with(src: &str, extra_css: &str) -> Doc {
    parse_doc(src, extra_css, 0)
}

fn parse_doc(src: &str, extra_css: &str, depth: u8) -> Doc {
    let mut sheet = String::from(extra_css);
    sheet.push_str(&inline_css(src));
    let mut rules = css::parse_sheet(UA_CSS);
    for r in &mut rules {
        r.ua = true;
    }
    rules.extend(css::parse_sheet(&sheet));
    let mut d = parse_inner(src, &rules, true, depth);
    d.media_on = css::media_state(&rules);
    if !d.media_on.is_empty() {
        d.src = String::from(src);
        d.extra_css = String::from(extra_css);
    }
    d.kf = collect_keyframes(&rules);
    d.rules = rules;
    d.apply_has();
    d
}

fn parse_inner(src: &str, rules: &[Rule], implicit_body: bool, depth: u8) -> Doc {
    let src = src.trim_start_matches('\u{feff}'); // UTF-8 BOM
    let rules: Vec<Rule> = rules.to_vec();
    let dynb = rules.iter().any(|r| r.sel.iter().any(|ch| ch.last().is_some_and(|c| c.hover || c.focus != 0))) || css::has_pseudo_kind(&rules, 1);
    let pe_more = (css::has_pe(&rules, css::PE_FIRST_LETTER) as u8) | ((css::has_pe(&rules, css::PE_MARKER) as u8) << 1) | ((css::has_pe(&rules, css::PE_PLACEHOLDER) as u8) << 2) | ((css::has_pe(&rules, css::PE_FIRST_LINE) as u8) << 3);
    let mut p = P { counters: BTreeMap::new(), dynb, pe_more, fl_pend: None, fline_pend: None, next_marker: None, doc: Doc::empty(), rules, stack: Vec::new(), cur: None, pre: 0, lists: Vec::new(), in_title: false, serial: 0, form: NO_EL, dets: Vec::new(), tborder: Vec::new(), bdo_rtl: Vec::new(), tgrid: Vec::new(), rs_new: false, media: None, media_tag: String::new(), media_el: NO_EL, pic_src: String::new(), depth, need: (false, false, false), root_kids: Vec::new(), next_after: u32::MAX, next_after_t: u32::MAX, next_empty: false, pse: false };
    p.need = css::needs(&p.rules);
    p.pse = css::has_pseudo(&p.rules);
    // content: attr(…) — element atributlari saqlanişi kerak
    p.need.0 |= p.pse && p.rules.iter().any(|r| r.decls.iter().any(|(k, v)| k == "content" && v.to_ascii_lowercase().contains("attr(")));
    p.doc.need = p.need;
    // Yaşirin <html> va <body> (teglar bölmasa ham uslublari qöllanadi)
    if implicit_body {
        p.open("html", "html");
        p.open("body", "body");
    }
    let mut i = 0;
    let b = src.as_bytes();
    while i < b.len() {
        // '<' dan keyin harf, '/', '!' yoki '?' kelmasa — bu teg emas, oddiy matn ("a < b")
        if b[i] == b'<' && b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?')) {
            if src[i..].starts_with("<!--") {
                i = src[i..].find("-->").map(|j| i + j + 3).unwrap_or(b.len());
                continue;
            }
            // atribut qiymatidagi '>' teg oxiri emas: title="a>b"
            let qend = tag_end_quoted(src, i);
            let Some(end) = qend.or_else(|| src[i..].find('>').map(|j| i + j)) else { break };
            let tag = &src[i + 1..end];
            i = end + 1;
            let closing = tag.starts_with('/');
            let t = tag.trim_start_matches('/');
            // nom: harf-raqam, maxsus elementlar uçun '-' va ':' (my-widget, x:y)
            let mut name: String = t.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ':').collect::<String>().to_ascii_lowercase();
            if name.is_empty() || !name.as_bytes()[0].is_ascii_alphabetic() {
                continue;
            }
            if name == "image" {
                name = String::from("img"); // eskirgan sinonim
            }
            if closing && name == "br" {
                p.br(); // </br> — <br> kabi
                continue;
            }
            // xmp / listing / plaintext: içidagi hammasi aynan matn (teglar tahlil qilinmaydi)
            if !closing && matches!(name.as_str(), "xmp" | "listing" | "plaintext") {
                let low = src[i..].to_ascii_lowercase();
                let e = if name == "plaintext" { b.len() } else { low.find(&alloc::format!("</{}", name)).map(|j| i + j).unwrap_or(b.len()) };
                p.open("pre", "pre");
                p.start(Kind::Pre);
                p.pre += 1;
                p.text(&src[i..e].trim_start_matches('\n').replace('&', "&amp;"));
                p.pre -= 1;
                p.flush();
                p.close("pre");
                i = e;
                continue;
            }
            if p.need.2 && !closing {
                let void = VOID.contains(&name.as_str()) || t.ends_with('/');
                (p.next_after, p.next_after_t) = count_after(src, i, &name, void);
                p.next_empty = !void && src[i..].strip_prefix("</").is_some_and(|r| r.len() >= name.len() && r.as_bytes()[..name.len()].eq_ignore_ascii_case(name.as_bytes()));
            }
            // <iframe srcdoc="…">: qiymat ajratiladi, qolgan atributlar odatdagiday öqiladi
            let (t_own, srcdoc) = if !closing && name == "iframe" { split_srcdoc(t) } else { (String::new(), None) };
            let t: &str = if srcdoc.is_some() { &t_own } else { t };
            if !closing && name == "svg" {
                // Ichki SVG — butunligiça olinadi, keyin SVG dekoderimiz bilan rasmga aylanadi
                let low = src[i..].to_ascii_lowercase();
                let e = low.find("</svg").map(|j| i + j).unwrap_or(b.len());
                let close_end = src[e..].find('>').map(|j| e + j + 1).unwrap_or(b.len());
                let mut markup = alloc::format!("<{}>", tag);
                markup.push_str(&src[i..e]);
                markup.push_str("</svg>");
                if !p.hidden() {
                    p.flush();
                    let n = p.doc.svgs.len();
                    p.doc.svgs.push(markup);
                    let mut blk = p.new_block(Kind::Img);
                    blk.src = alloc::format!("svg:{}", n);
                    blk.iw = attr(t, "width").and_then(|v| v.trim_end_matches("px").trim().parse().ok()).unwrap_or(0);
                    blk.ih = attr(t, "height").and_then(|v| v.trim_end_matches("px").trim().parse().ok()).unwrap_or(0);
                    let link = p.stack.iter().rev().find_map(|o| o.link.clone());
                    blk.spans.push(Span { text: String::from("svg"), link, bold: false, code: false, br: false, color: None, size: 14.0, el: p.el(), button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
                    p.doc.blocks.push(blk);
                }
                p.note_child("svg", t);
                i = close_end;
                continue;
            }
            if !closing && name == "select" {
                // <option value>yozuv</option> lar; tanlangani (selected) yoki birinçisi
                let low = src[i..].to_ascii_lowercase();
                let e = low.find("</select").map(|j| i + j).unwrap_or(b.len());
                let inner = &src[i..e];
                let mut opts: Vec<(String, String)> = Vec::new();
                let mut sel = 0;
                let mut from = 0;
                let il = inner.to_ascii_lowercase();
                while let Some(k) = il[from..].find("<option") {
                    let st = from + k;
                    let Some(gt) = inner[st..].find('>').map(|g| st + g) else { break };
                    let otag = &inner[st + 1..gt];
                    let end = il[gt..].find("</option").map(|x| gt + x).or_else(|| il[gt + 1..].find("<option").map(|x| gt + 1 + x)).unwrap_or(inner.len());
                    let label = decode_entities(strip_tags(&inner[gt + 1..end]).trim());
                    let value = attr(otag, "value").unwrap_or_else(|| label.clone());
                    if otag.to_ascii_lowercase().contains("selected") {
                        sel = opts.len();
                    }
                    opts.push((value, label));
                    from = end;
                }
                let v = opts.get(sel).map(|o| o.0.clone()).unwrap_or_default();
                let k = p.add_input(6, t, v, None);
                let w = opts.iter().map(|o| o.1.chars().count()).max().unwrap_or(4) as u16 + 6;
                p.doc.inputs[k as usize].size = w.clamp(6, 40);
                p.doc.inputs[k as usize].options = opts;
                p.input_span(k);
                p.note_child("select", t);
                i = e;
                continue;
            }
            if !closing && name == "textarea" {
                let low = src[i..].to_ascii_lowercase();
                let e = low.find("</textarea").map(|j| i + j).unwrap_or(b.len());
                let v = decode_entities(&src[i..e]);
                let k = p.add_input(0, t, v, None);
                p.doc.inputs[k as usize].size = attr(t, "cols").and_then(|v| v.parse().ok()).unwrap_or(40);
                p.input_span(k);
                p.note_child("textarea", t);
                i = e;
                continue;
            }
            // Deklarativ shadow DOM: <template shadowrootmode> — tarkibi xost içida çiziladi
            if !closing && name == "template" && (attr(t, "shadowrootmode").is_some() || attr(t, "shadowroot").is_some()) {
                continue;
            }
            if !closing && matches!(name.as_str(), "script" | "style" | "noscript" | "template" | "noframes" | "noembed" | "datalist") {
                let close = alloc::format!("</{}", name);
                let low = src[i..].to_ascii_lowercase();
                let e = low.find(&close).map(|j| i + j).unwrap_or(b.len());
                if name == "script" {
                    let ty = attr(t, "type").map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
                    let module = ty == "module";
                    let js = module || ty.is_empty() || ty.contains("javascript") || ty.contains("ecmascript") || ty == "text/babel-disabled";
                    if js && attr(t, "nomodule").is_none() {
                        match (attr(t, "src"), module) {
                            (Some(u), false) => p.doc.scripts.push(Script::Src(u)),
                            (None, false) => p.doc.scripts.push(Script::Inline(String::from(&src[i..e]))),
                            (Some(u), true) => p.doc.scripts.push(Script::ModSrc(u)),
                            (None, true) => p.doc.scripts.push(Script::ModInline(String::from(&src[i..e]))),
                        }
                    }
                }
                if name == "template" && p.doc.elems.len() < 60_000 {
                    // <template>: element sifatida ro'yxatga olinadi, tarkibi JS uçun saqlanadi (content)
                    let id = attr(t, "id").unwrap_or_default();
                    let classes: Vec<String> = attr(t, "class").map(|c| c.split_whitespace().map(String::from).collect()).unwrap_or_default();
                    let parent = p.el();
                    p.doc.elems.push(ElInfo { id, tag: String::from("template"), onclick: None, classes, parent, label_for: String::new(), style: String::new(), attrs: all_attrs(t), nth: 0, after: u32::MAX, ser: 0, after_t: u32::MAX, empty: false });
                    let k = (p.doc.elems.len() - 1) as u16;
                    p.doc.tmpl.push((k, String::from(&src[i..e])));
                }
                p.note_child(&name, t);
                i = e;
                continue;
            }
            if closing && name == "template" {
                continue;
            }
            if closing && (name == "body" || name == "html") {
                continue; // yaşirin elementlar oxirigaça qoladi
            }
            if !closing && (name == "body" || name == "html") {
                // Haqiqiy teg: atributlari bilan uslubni qayta hisoblaymiz (joyida)
                if let Some(k) = p.stack.iter().position(|o| o.tag == name) {
                    let rest = p.stack.split_off(k);
                    p.open(&name, t);
                    p.stack.extend(rest.into_iter().skip(1));
                }
                p.flush();
                continue;
            }
            // jadvalsiz </td> va h.k. — e'tiborsiz
            if closing && matches!(name.as_str(), "td" | "th" | "tr") && !p.stack.iter().any(|o| o.tag == "table") {
                continue;
            }
            if closing {
                end_tag(&mut p, &name);
                continue;
            }
            // Jadval teglari jadvaldan taşqarida e'tiborsiz (HTML5: "in body" rejimi)
            if matches!(name.as_str(), "td" | "th" | "tr" | "tbody" | "thead" | "tfoot" | "caption" | "colgroup") && !p.stack.iter().any(|o| o.tag == "table") {
                continue;
            }
            // HTML5 nazarda tutilgan yopiliş: <td> oldingi katakni, <li> oldingi elementni, blok teg <p> ni yopadi…
            implied_ends(&mut p, &name);
            // Yopilmagan <p>/<li> — yangisi boşlanganda yopamiz
            if (name == "p" || name == "li") && p.stack.last().is_some_and(|o| o.tag == name) {
                p.end_fx(p.stack.len() - 1);
                p.stack.pop();
            }
            let void = VOID.contains(&name.as_str()) || t.ends_with('/');
            // Jadval tarmoği (rowspan): qator / katak boşlanişi
            match name.as_str() {
                "tr" => {
                    p.rs_fill(true);
                    if let Some(g) = p.tgrid.last_mut() {
                        g.row += 1;
                        g.col = 0;
                        g.in_row = true;
                    }
                }
                "td" | "th" => p.rs_cell(t),
                _ => {}
            }
            if !void {
                p.open(&name, t);
            }
            if p.rs_new {
                p.rs_new = false;
                let fw = p.top().maxw;
                if let Some(pd) = p.tgrid.last_mut().and_then(|g| g.pend.last_mut()) {
                    pd.fw = fw;
                }
            }
            let blockish = p.top().block == Some(true);
            match name.as_str() {
                "title" => p.in_title = true,
                "h1" => p.start(Kind::H(1)),
                "h2" => p.start(Kind::H(2)),
                "h3" | "h4" | "h5" | "h6" => p.start(Kind::H(3)),
                "p" | "div" | "section" | "article" | "header" | "footer" | "nav" | "main" | "tr" | "center" | "aside" | "figure" | "body" => p.flush(),
                "br" => {
                    p.void_el("br", t);
                    p.br();
                }
                "hr" => {
                    let k = p.void_el("hr", t);
                    p.start(Kind::Hr);
                    if let Some(b) = p.cur.as_mut() {
                        b.el = k;
                    }
                    p.flush();
                }
                "ul" | "menu" => {
                    p.flush();
                    let start: i32 = attr(t, "start").and_then(|v| v.trim().parse().ok()).unwrap_or(1);
                    p.lists.push((false, start - 1, '1', false));
                }
                "ol" => {
                    p.flush();
                    let ty = attr(t, "type").and_then(|v| v.chars().next()).unwrap_or('1');
                    let rev = attr(t, "reversed").is_some() || t.split_whitespace().any(|w| w.eq_ignore_ascii_case("reversed"));
                    let start: i32 = match attr(t, "start").and_then(|v| v.trim().parse().ok()) {
                        Some(v) => v,
                        None if rev => {
                            // teskari: elementlar sonidan boşlanadi
                            let low = src[i..].to_ascii_lowercase();
                            let end = low.find("</ol").unwrap_or(low.len());
                            low[..end].matches("<li").count() as i32
                        }
                        None => 1,
                    };
                    p.lists.push((true, if rev { start + 1 } else { start - 1 }, ty, rev));
                }
                "li" => {
                    let depth = p.lists.len().max(1) as u8;
                    let force = attr(t, "value").and_then(|v| v.trim().parse::<i32>().ok());
                    let lst = p.top().lst;
                    let (n, mark) = match p.lists.last_mut() {
                        Some((ordered, c, ty, rev)) => {
                            *c = match force {
                                Some(v) => v,
                                None if *rev => *c - 1,
                                None => *c + 1,
                            };
                            match (list_style_mark(lst, *c), *ordered) {
                                // list-style-type CSS da berilgan — u ustun (ol/ul farqi yöq)
                                (Some(m), _) => ((*c).max(1) as u16, m),
                                (None, true) => ((*c).max(1) as u16, alloc::format!("{}.", list_marker(*c, *ty))),
                                (None, false) => (0, String::new()),
                            }
                        }
                        _ => (0, list_style_mark(lst, 1).unwrap_or_default()),
                    };
                    p.start(Kind::Li(depth, n));
                    let mk = p.next_marker.take();
                    let lsin = p.top().lsin;
                    if let Some(b) = p.cur.as_mut() {
                        b.mark = mark;
                        // ::marker — rang va (bölsa) content matni
                        if let Some((ms, mc)) = mk {
                            b.mcol = ms.color;
                            if let Some(t) = mc {
                                b.mark = if t.is_empty() { String::from(MARK_NONE) } else { t };
                            }
                        }
                        // list-style-position: inside — belgi matn içida (birinçi span)
                        if lsin && b.mark != MARK_NONE {
                            let m = if b.mark.is_empty() { String::from(if n == 0 { "•" } else { "" }) } else { b.mark.clone() };
                            let m = if m.is_empty() { alloc::format!("{}.", n) } else { m };
                            b.spans.push(Span { text: alloc::format!("{} ", m), link: None, bold: false, code: false, br: false, color: b.mcol.or(b.color), size: b.size, el: b.el, button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
                            b.mark = String::from(MARK_NONE);
                        }
                    }
                }
                "dt" | "summary" | "caption" | "legend" | "figcaption" | "address" | "fieldset" => p.start(Kind::P),
                "dd" => p.start(Kind::Indent(1)),
                "details" => {
                    p.flush();
                    let open = attr(t, "open").is_some() || t.split_whitespace().any(|w| w.eq_ignore_ascii_case("open"));
                    p.doc.details.push(open);
                    p.dets.push(((p.doc.details.len() - 1) as u16, open));
                }
                "table" => {
                    p.flush();
                    let bd = attr(t, "border").is_some_and(|v| v.trim() != "0") || t.split_whitespace().any(|w| w.eq_ignore_ascii_case("border"));
                    p.tborder.push(bd);
                    p.tgrid.push(TGrid::default());
                }
                "q" => p.text("“"),
                "base" => {
                    if let Some(h) = attr(t, "href") {
                        p.doc.base = Some(h);
                    }
                }
                "meta" => {
                    if attr(t, "http-equiv").is_some_and(|v| v.eq_ignore_ascii_case("refresh")) {
                        if let Some(c) = attr(t, "content") {
                            let (secs, rest) = c.split_once(';').unwrap_or((&c, ""));
                            let url = rest.trim().trim_start_matches(|ch: char| ch.is_ascii_alphabetic() || ch == '=').trim_matches(|ch| ch == '\'' || ch == '"');
                            let url = rest.trim().splitn(2, '=').nth(1).map(|u| u.trim().trim_matches(|ch| ch == '\'' || ch == '"')).unwrap_or(url);
                            p.doc.refresh = Some((secs.trim().parse().unwrap_or(0), String::from(url)));
                        }
                    }
                }
                "source" => {
                    let srcv = attr(t, "srcset").map(|v| first_srcset(&v)).or_else(|| attr(t, "src"));
                    if let Some(sv) = srcv {
                        if let Some(m) = p.media.as_mut() {
                            // birinçi qöllanadigan manba (audio uçun WAV afzal)
                            let wav = m.0 == "audio" && (sv.to_ascii_lowercase().split('?').next().unwrap_or("").ends_with(".wav") || attr(t, "type").is_some_and(|v| v.contains("wav")));
                            // video: WebM / AVI (dekodlanadigan) afzal
                            let low = sv.to_ascii_lowercase();
                            let ty = attr(t, "type").unwrap_or_default().to_ascii_lowercase();
                            let good = |u: &str, ty: &str| u.split('?').next().unwrap_or("").ends_with(".webm") || u.ends_with(".avi") || ty.contains("webm") || ty.contains("avi");
                            let vid_better = m.0 == "video" && good(&low, &ty) && !good(&m.1.to_ascii_lowercase(), "");
                            if m.1.is_empty() || wav && !m.1.to_ascii_lowercase().contains(".wav") || vid_better {
                                m.1 = sv;
                            }
                        } else if p.pic_src.is_empty() && p.stack.iter().any(|o| o.tag == "picture") {
                            p.pic_src = sv;
                        }
                    }
                }
                "video" | "audio" => {
                    let num = |k: &str| attr(t, k).and_then(|v| v.trim().trim_end_matches("px").trim().parse().ok()).unwrap_or(0);
                    p.media = Some((name.clone(), attr(t, "src").unwrap_or_default(), attr(t, "poster").unwrap_or_default(), num("width"), num("height")));
                    p.media_tag = String::from(t);
                    p.media_el = p.stack.last().map(|o| o.el).unwrap_or(NO_EL);
                    if let Some(o) = p.stack.last_mut() {
                        o.sty.hidden = true; // içidagi zaxira matn körinmasin
                    }
                }
                "iframe" if srcdoc.is_some() => {
                    let fel = p.stack.last().filter(|o| o.tag == "iframe").map(|o| o.el).unwrap_or(NO_EL);
                    let hidden = p.stack.len() >= 2 && p.stack[p.stack.len() - 2].sty.hidden;
                    if !hidden {
                        p.embed_frame(srcdoc.as_deref().unwrap_or(""), t, fel);
                    }
                    if let Some(o) = p.stack.last_mut().filter(|o| o.tag == name) {
                        o.sty.hidden = true; // zaxira matn körinmasin
                    }
                }
                "iframe" | "embed" | "object" => {
                    let u = attr(t, "src").or_else(|| attr(t, "data")).unwrap_or_default();
                    if !u.is_empty() {
                        p.flush();
                        // kartoçka ota element kontekstida (iframe ning özi yaşirin bölgunça)
                        let saved = p.stack.last().map(|o| o.sty.hidden);
                        if let Some(o) = p.stack.last_mut() {
                            o.sty.hidden = false;
                        }
                        p.start(Kind::P);
                        let label = alloc::format!("▣ Ichki sahifa: {}", u);
                        p.link_text(&label, Some(u));
                        p.flush();
                        if let (Some(o), Some(h)) = (p.stack.last_mut(), saved) {
                            o.sty.hidden = h;
                        }
                    }
                    if let Some(o) = p.stack.last_mut().filter(|o| o.tag == name) {
                        o.sty.hidden = true;
                    }
                }
                "canvas" => {
                    p.flush();
                    let mut blk = p.new_block(Kind::Img);
                    blk.iw = attr(t, "width").and_then(|v| v.trim().parse().ok()).unwrap_or(300);
                    blk.ih = attr(t, "height").and_then(|v| v.trim().parse().ok()).unwrap_or(150);
                    blk.spans.push(Span { text: String::from("canvas"), link: None, bold: false, code: false, br: false, color: None, size: 14.0, el: p.el(), button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
                    if p.doc.canvases.len() < 16 {
                        blk.src = alloc::format!("canvas:{}", p.doc.canvases.len());
                        let cv = crate::canvas::Canvas::new(p.el(), blk.iw as usize, blk.ih as usize);
                        p.doc.canvases.push(cv);
                    }
                    p.doc.blocks.push(blk);
                    if let Some(o) = p.stack.last_mut() {
                        o.sty.hidden = true;
                    }
                }
                "progress" | "meter" => {
                    let v = attr(t, "value").unwrap_or_default();
                    let k = p.add_input(9, t, v, None);
                    p.doc.inputs[k as usize].form = NO_EL;
                    p.input_span(k);
                    if let Some(o) = p.stack.last_mut() {
                        o.sty.hidden = true;
                    }
                }
                "pre" => {
                    p.start(Kind::Pre);
                    p.pre += 1;
                }
                "frame" => {
                    // <frameset> ramkalari — har biri havola bloki (bosilsa oçiladi)
                    if let Some(u) = attr(t, "src") {
                        p.flush();
                        p.open("a", &alloc::format!("a href=\"{}\"", u.replace('"', "%22")));
                        p.start(Kind::P);
                        p.text(&u.replace('&', "&amp;").replace('<', "&lt;"));
                        p.flush();
                        p.close("a");
                    }
                }
                "blockquote" => p.start(Kind::Quote),
                "img" => {
                    if !p.hidden() {
                        let mut src_url = attr(t, "src").unwrap_or_default();
                        if src_url.is_empty() {
                            src_url = attr(t, "srcset").map(|v| first_srcset(&v)).unwrap_or_else(|| p.pic_src.clone());
                        }
                        // Lazy-load atributlari (data-src)
                        if src_url.is_empty() || src_url.starts_with("data:image/gif;base64,R0lGOD") {
                            if let Some(d) = attr(t, "data-src").or_else(|| attr(t, "data-original")) {
                                src_url = d;
                            }
                        }
                        p.pic_src.clear();
                        // rasm ham element (querySelector, :has(img), children)
                        let img_el = p.void_el("img", t);
                        let alt = attr(t, "alt").unwrap_or_default();
                        p.flush();
                        let mut blk = p.new_block(Kind::Img);
                        blk.src = src_url;
                        blk.iw = attr(t, "width").and_then(|v| v.trim_end_matches("px").trim().parse().ok()).unwrap_or(0);
                        blk.ih = attr(t, "height").and_then(|v| v.trim_end_matches("px").trim().parse().ok()).unwrap_or(0);
                        blk.spans.push(Span { text: alt, link: p.stack.iter().rev().find_map(|o| o.link.clone()), bold: false, code: false, br: false, color: None, size: 14.0, el: img_el, button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] });
                        blk.el = img_el;
                        p.void_pos(&mut blk, "img", t);
                        p.doc.blocks.push(blk);
                    }
                }
                "td" | "th" => p.flush(),
                "input" => {
                    let ty = attr(t, "type").unwrap_or_default().to_ascii_lowercase();
                    let kind = match ty.as_str() {
                        "submit" | "button" | "reset" | "image" | "file" => 1,
                        "checkbox" | "radio" => 2,
                        "password" => 3,
                        "hidden" => 4,
                        "color" => 7,
                        "range" => 8,
                        _ => 0, // text, email, number, search, url, tel, date, time…
                    };
                    let mut v = attr(t, "value").unwrap_or_default();
                    if kind == 1 && v.is_empty() {
                        v = String::from(match ty.as_str() {
                            "reset" => "Tozalaş",
                            "file" => "Fayl tanlaş…",
                            _ => "Yuboriş",
                        });
                    }
                    if kind == 7 && v.is_empty() {
                        v = String::from("#000000");
                    }
                    let k = p.add_input(kind, t, v, None);
                    let inp = &mut p.doc.inputs[k as usize];
                    if ty == "button" || ty == "file" {
                        inp.form = NO_EL; // oddiy tugma — formani yubormaydi
                    }
                    if ty == "radio" {
                        inp.radio = true;
                        if inp.value.is_empty() {
                            inp.value = String::from("on");
                        }
                    }
                    if kind == 8 && inp.value.is_empty() {
                        inp.value = alloc::format!("{}", (inp.min + inp.max) / 2.0);
                    }
                    if kind == 0 && inp.placeholder.is_empty() {
                        inp.placeholder = String::from(match ty.as_str() {
                            "email" => "nom@pochta.uz",
                            "date" => "kk.oo.yyyy",
                            "time" => "ss:dd",
                            "url" => "https://",
                            "tel" => "+998 …",
                            "number" => "0",
                            "search" => "Qidiriş…",
                            _ => "",
                        });
                    }
                    p.input_span(k);
                }
                "form" => {
                    p.flush();
                    let action = attr(t, "action").unwrap_or_default();
                    let method = attr(t, "method").unwrap_or_else(|| String::from("get")).to_ascii_lowercase();
                    let el = p.stack.last().filter(|o| o.tag == "form").map(|o| o.el).unwrap_or(NO_EL);
                    p.doc.forms.push(Form { action, method, el });
                    p.form = (p.doc.forms.len() - 1) as u16;
                }
                "button" => {
                    let ty = attr(t, "type").unwrap_or_default().to_ascii_lowercase();
                    if p.form != NO_EL && ty != "button" {
                        // id/onclick open() da ro'yxatga olingan — öşa elementni işlatamiz
                        let el = p.stack.last().map(|o| o.el).unwrap_or(NO_EL);
                        let k = p.add_input(5, t, attr(t, "value").unwrap_or_default(), Some(el));
                        if let Some(o) = p.stack.last_mut() {
                            o.input = k;
                        }
                    }
                }
                _ if blockish => p.flush(),
                _ => {}
            }
            // ::before — elementning birinçi bolasi sifatida (böş elementlarda yöq)
            if !void && p.pse {
                p.pseudo(css::PE_BEFORE);
            }
            if void {
                p.note_child(&name, t);
            }
            continue;
        }
        // matn keyingi '<' gaça (joriy belgi oddiy '<' bölişi mumkin — undan keyin izlaymiz)
        let step = src[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        let next = src[i + step..].find('<').map(|j| i + step + j).unwrap_or(b.len());
        let t = &src[i..next];
        p.text(t);
        i = next;
    }
    p.flush();
    p.end_fx(0);
    p.doc.title = String::from(p.doc.title.trim());
    sib_index(&mut p.doc.elems);
    p.doc
}

/// Steknining yuqorisidan `targets` dagi eng yaqin elementni yopadi (`stops` dagisiga yetguncha).
fn close_upto(p: &mut P, targets: &[&str], stops: &[&str]) {
    for _ in 0..64 {
        let pos = p.stack.iter().rposition(|o| targets.contains(&o.tag.as_str()) || stops.contains(&o.tag.as_str()));
        match pos {
            Some(k) if targets.contains(&p.stack[k].tag.as_str()) => {
                let t = p.stack[k].tag.clone();
                end_tag(p, &t);
            }
            _ => return,
        }
    }
}

/// Boşlovçi teg kelganda yopilişi nazarda tutilgan elementlar (HTML5 tree construction, soddalaştirilgan).
fn implied_ends(p: &mut P, name: &str) {
    const P_CLOSERS: [&str; 44] = [
        "address", "article", "aside", "blockquote", "center", "details", "dialog", "dir", "div", "dl", "fieldset", "figcaption", "figure", "footer", "form",
        "h1", "h2", "h3", "h4", "h5", "h6", "header", "hgroup", "hr", "main", "menu", "nav", "ol", "p", "pre", "section", "search", "summary", "table", "ul",
        "li", "dd", "dt", "xmp", "listing", "plaintext", "marquee", "frameset", "caption",
    ];
    const P_SCOPE: [&str; 9] = ["button", "td", "th", "table", "caption", "object", "marquee", "template", "html"];
    if P_CLOSERS.contains(&name) {
        close_upto(p, &["p"], &P_SCOPE);
    }
    match name {
        "td" | "th" => close_upto(p, &["td", "th"], &["tr", "table"]),
        "tr" => {
            close_upto(p, &["td", "th"], &["tr", "table"]);
            close_upto(p, &["tr"], &["table", "thead", "tbody", "tfoot"]);
        }
        "thead" | "tbody" | "tfoot" => {
            close_upto(p, &["td", "th"], &["table"]);
            close_upto(p, &["tr"], &["table"]);
            close_upto(p, &["thead", "tbody", "tfoot"], &["table"]);
        }
        "li" => close_upto(p, &["li"], &["ul", "ol", "menu", "dir", "td", "th", "table"]),
        "dt" | "dd" => close_upto(p, &["dt", "dd"], &["dl", "td", "th", "table"]),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
            if p.stack.last().is_some_and(|o| matches!(o.tag.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")) {
                let t = p.stack.last().unwrap().tag.clone();
                end_tag(p, &t);
            }
        }
        "a" => close_upto(p, &["a"], &["td", "th", "table"]),
        "button" => close_upto(p, &["button"], &["td", "th", "table"]),
        "option" => close_upto(p, &["option"], &["select", "datalist", "optgroup"]),
        "optgroup" => close_upto(p, &["option", "optgroup"], &["select"]),
        _ => {}
    }
}

/// Yopuvçi teg (</nom>) — aniq yoki nazarda tutilgan (HTML5 implied end tags).
fn end_tag(p: &mut P, name: &str) {
    // ::after — elementning oxirgi bolasi sifatida (yopilişdan oldin)
    if p.pse && p.stack.last().is_some_and(|o| o.tag == name) {
        p.pseudo(css::PE_AFTER);
    }
    match name {
        "video" | "audio" => {
            p.close(name);
            if let Some((kind, msrc, poster, mw, mh)) = p.media.take() {
                if !p.hidden() {
                    if kind == "video" && p.doc.canvases.len() < 16 {
                        p.video_block(msrc, poster, mw, mh);
                    } else {
                        p.media_card(&kind, msrc, poster, mw, mh);
                    }
                }
            }
            return;
        }
        "q" => p.text("”"),
        "details" => {
            p.flush();
            p.dets.pop();
        }
        "summary" | "caption" | "legend" | "figcaption" => p.flush(),
        "table" => {
            p.rs_fill(true);
            p.flush();
            p.tborder.pop();
            p.tgrid.pop();
        }
        "tr" => {
            p.rs_fill(true);
            p.flush();
            if let Some(g) = p.tgrid.last_mut() {
                g.in_row = false;
            }
        }
        "form" => {
            p.flush();
            p.form = NO_EL;
        }
        "title" => p.in_title = false,
        "p" | "div" | "section" | "article" | "header" | "footer" | "nav" | "main" | "td" | "th" | "center" | "aside" | "figure" | "dd" | "dt" | "dl" | "fieldset" | "address" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "blockquote" => p.flush(),
        "ul" | "ol" => {
            p.flush();
            p.lists.pop();
        }
        "pre" => {
            p.pre = p.pre.saturating_sub(1);
            p.flush();
        }
        _ => {}
    }
    // inline-block yoki display: block yopildi — keyingi mazmun yangi blokda (qöşni quti yoki ota matni)
    if p.stack.iter().rev().find(|o| o.tag == name).is_some_and(|o| o.sty.ib || o.sty.block == Some(true)) {
        p.flush();
    }
    p.close(name);
}

/// Elementlarning aka-ukalar orasidagi örni (qayta uslublaşda :nth-child, :last-child uçun).
fn sib_index(elems: &mut [ElInfo]) {
    let mut cnt: BTreeMap<u16, u32> = BTreeMap::new();
    for e in elems.iter_mut() {
        let c = cnt.entry(e.parent).or_insert(0);
        *c += 1;
        e.nth = *c;
    }
    for e in elems.iter_mut() {
        e.after = cnt.get(&e.parent).copied().unwrap_or(e.nth).saturating_sub(e.nth);
    }
    // şu turdagi keyingi aka-ukalar: oxirdan boşlab sanaymiz
    let mut tc: BTreeMap<(u16, u64), u32> = BTreeMap::new();
    for e in elems.iter_mut().rev() {
        let c = tc.entry((e.parent, css::name_hash(&e.tag))).or_insert(0);
        e.after_t = *c;
        *c += 1;
    }
}

/// Tegning barça atributlari: (nom kiçik harfda, qiymat). `tag` — "input type=text …".
fn all_attrs(tag: &str) -> Vec<(String, String)> {
    let b = tag.as_bytes();
    let mut out: Vec<(String, String)> = Vec::new();
    let mut i = b.iter().position(|c| c.is_ascii_whitespace()).unwrap_or(b.len());
    while i < b.len() && out.len() < 64 {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        let st = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'/' && b[i] != b'>' {
            i += 1;
        }
        if st == i {
            i += 1;
            continue;
        }
        let name = tag[st..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut val = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                let vs = i + 1;
                let ve = b[vs..].iter().position(|&c| c == q).map(|k| vs + k).unwrap_or(b.len());
                val = decode_entities(&tag[vs..ve]);
                i = ve + 1;
            } else {
                let vs = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                    i += 1;
                }
                val = decode_entities(&tag[vs..i]);
            }
        }
        if !out.iter().any(|(k, _)| *k == name) {
            out.push((name, val));
        }
    }
    out
}

/// Oldindan körib: `from` da boşlangan `name` elementidan keyin ota içida neçta aka-uka element bor
/// (:last-child, :nth-last-child uçun). Juda uzun / tugamagan hujjatda — u32::MAX (nomaʼlum).
fn count_after(src: &str, from: usize, name: &str, void: bool) -> (u32, u32) {
    let b = src.as_bytes();
    let low_raw = |n: &str| matches!(n, "script" | "style" | "textarea" | "select" | "svg" | "noscript" | "template" | "title");
    let implied = |n: &str| matches!(n, "li" | "p" | "option" | "dt" | "dd");
    if !void && low_raw(name) {
        // xom matnli element: yopiluvçi tegigaça ötkazib yuboramiz
        let close = alloc::format!("</{}", name);
        match find_ci(src, from, &close) {
            Some(e) => {
                return count_after(src, src[e..].find('>').map(|j| e + j + 1).unwrap_or(b.len()), name, true);
            }
            None => return (0, 0),
        }
    }
    // oçiq teglar steki: boşida elementning özi; böşalganda — ota darajasidamiz
    let mut stack: Vec<String> = if void { Vec::new() } else { alloc::vec![String::from(name)] };
    let limit = from.saturating_add(400_000).min(b.len());
    let mut i = from;
    let mut n = 0u32;
    let mut same = 0u32;
    while i < limit {
        let Some(lt) = src[i..limit].find('<').map(|j| i + j) else { i = limit; break };
        if src[lt..].starts_with("<!--") {
            i = src[lt..].find("-->").map(|j| lt + j + 3).unwrap_or(b.len());
            continue;
        }
        let Some(gt) = src[lt..].find('>').map(|j| lt + j) else { i = b.len(); break };
        let tag = &src[lt + 1..gt];
        i = gt + 1;
        let closing = tag.starts_with('/');
        let t = tag.trim_start_matches('/');
        let tn: String = t.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        if tn.is_empty() {
            continue;
        }
        if closing {
            match stack.iter().rposition(|x| *x == tn) {
                Some(k) => stack.truncate(k),
                None => return (n, same), // otaning yopiluvçisi
            }
            continue;
        }
        if implied(&tn) && stack.last().is_some_and(|x| *x == tn) {
            stack.pop(); // yopilmagan <li>/<p> — yangisi boşlandi
        }
        if stack.is_empty() {
            n += 1;
            if tn == name {
                same += 1;
            }
            if n > 100_000 {
                return (u32::MAX, u32::MAX);
            }
        }
        let v = VOID.contains(&tn.as_str()) || t.ends_with('/');
        if !v {
            if low_raw(&tn) {
                let close = alloc::format!("</{}", tn);
                match find_ci(src, i, &close) {
                    Some(e) => i = src[e..].find('>').map(|j| e + j + 1).unwrap_or(b.len()),
                    None => i = b.len(),
                }
                continue;
            }
            if stack.len() < 256 {
                stack.push(tn);
            }
        }
    }
    if i >= b.len() { (n, same) } else { (u32::MAX, u32::MAX) }
}

/// Registrsiz qidiruv (ASCII naqş).
fn find_ci(s: &str, from: usize, pat: &str) -> Option<usize> {
    let (h, p) = (s.as_bytes(), pat.as_bytes());
    if p.is_empty() || from >= h.len() {
        return None;
    }
    (from..=h.len().saturating_sub(p.len())).find(|&k| h[k..k + p.len()].eq_ignore_ascii_case(p))
}

/// Teglarsiz matn (innerHTML qator içida).
fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out)
}

/// HTML bölagi (innerHTML / appendChild) — hujjatning uslub qoidalari bilan.
fn parse_frag(src: &str, rules: &[Rule]) -> Doc {
    let mut d = parse_inner(src, rules, false, 0);
    d.title.clear();
    d
}

/// Oddiy matnni hujjatga (bitta <pre>) aylantiradi.
pub fn plain(text: &str) -> Doc {
    let mut d = Doc::empty();
    d.blocks.push(Block {
        kind: Kind::Pre,
        spans: alloc::vec![Span { text: String::from(text), link: None, bold: false, code: true, br: false, color: None, size: 14.0, el: NO_EL, button: false, underline: false, input: NO_EL, fx: 0, ls: 0.0, tsh: None, deco: 0, fams: [0; 3] }],
        bg: None,
        align: 0,
        rtl: false,
        size: 14.0,
        color: None,
        el: NO_EL,
        src: String::new(),
        hidden: false,
        bgk: 0,
        pad: 0.0, bw: 0.0, bc: None, radius: [0.0; 4], grad: None, shadow: None, maxw: None, wpx: 0.0, center: false, mt: 0.0, mb: 0.0, bmt: 0.0, bmb: 0.0,
        flex: 0, fcol: 0, fmode: 0, fgap: 0.0, gcols: 0, fjust: 0, fw: None, fwpx: 0.0, fgrow: 0.0,
        mark: String::new(), det: NO_EL, summary: false, iw: 0, ih: 0, rspan: 1,
        ibg: 0, ibc: 0, ibw: None, ibwpx: 0.0, iva: 0, ijust: 0,
        oser: 0, okind: 0, ow: None, owpx: 0.0, oins: [None; 4], pk: 0, aser: 0, rdx: 0.0, rdy: 0.0, bdx: 0.0, bdy: 0.0, clear: 0,
        hser: 0, hmin: 0.0, hfix: false, lh: 0.0,
        ws: 0, clip: 0, ellip: false, op: 255, bop: 255, outer: Vec::new(), z: 0, fopt: 0, fit: 0,
        bside: 15, tind: 0.0, ford: 0, fself: 0, fgmin: 0.0, ifilt: None, bx: css::BoxX::NONE, fspan: 0, mcol: None, hmax: 0.0, cser: 0, ccols: 0, cgap: 0.0, wb: false, tgrad: None, fline: None, fchain: Vec::new(),
    });
    d
}

/// Namunaviy mahalliy sahifa (~/Hujjatlar/zamin.html).
pub const SAMPLE: &str = r#"<!doctype html>
<html><head><title>Zamin OS — qöllanma</title></head>
<body>
<h1>Zamin OS qöllanmasi</h1>
<p>Bu sahifa <b>Zamin Brauzer</b>da öz HTML tahlilçimiz bilan körsatilmoqda.
Fayl: <code>~/Hujjatlar/zamin.html</code>.</p>
<h2>Klaviatura yorliqlari</h2>
<ul>
<li><b>Alt+Space</b> — tezkor qidiruv</li>
<li><b>Alt+Tab</b> — oynalarni almaştiriş</li>
<li><b>PrtSc</b> — ekran rasmi</li>
<li><b>AltGr</b> + s / c / o / g — ş ç ö ğ</li>
</ul>
<h2>Ilovalar</h2>
<ol>
<li>Fayllar — sudrab tashlaş, savat, nusxa olish</li>
<li>Kalkulyator va Tizim monitori</li>
<li>Chizma — rasm chiziş va PNG saqlaş</li>
</ol>
<blockquote>Hammasi Rust tilida noldan yozilgan — tayyor kutubxonalarsiz.</blockquote>
<h3>Kod namunasi</h3>
<pre>fn main() {
    println!("Salom, Zamin!");
}</pre>
<hr>
<p>Havolalar: <a href="zamin://bosh">Bosh sahifa</a> · <a href="zamin://haqida">Brauzer haqida</a></p>
</body></html>
"#;

/// Jadval rowspan tekşiruvi: çozilgan kataklar pastki qatorlarda joy egallovçi oladi.
pub fn self_test_rowspan() -> Result<usize, &'static str> {
    let d = parse("<table border=1><tr><td rowspan=2>A</td><td>B</td></tr><tr><td>C</td></tr><tr><td>D</td><td rowspan=2>E</td><td>F</td></tr><tr><td>G</td><td>H</td></tr></table>");
    let txt = |b: &Block| b.spans.iter().map(|s| s.text.as_str()).collect::<String>();
    let seq: Vec<String> = d.blocks.iter().map(|b| if b.rspan == 0 { String::from("_") } else { txt(b) }).collect();
    let got = seq.join(",");
    if got != "A,B,_,C,D,E,F,G,_,H" {
        return Err("rowspan: kataklar tartibi notöğri");
    }
    if d.blocks[0].rspan != 2 || d.blocks[5].rspan != 2 || d.blocks[2].flex != d.blocks[3].flex || d.blocks[2].fcol == d.blocks[3].fcol {
        return Err("rowspan: qator/ustun bog'lanişi notöğri");
    }
    Ok(seq.len())
}

/// CSS position / float tekşiruvi: oqimdan taşqari elementlar va relative siljişlar.
pub fn self_test_position() -> Result<usize, &'static str> {
    let d = parse("<style>.r{position:relative;top:4px;left:-2px}.a{position:absolute;right:0;top:10px;width:50%}</style>\
        <div class=r><p>R</p><div class=a><p>A</p></div></div>\
        <div style=\"float:left;width:100px\"><p>L</p></div><p style=\"clear:both\">C</p><img src=x.png style=\"float:right\">");
    let find = |t: &str| d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.trim() == t));
    let r = find("R").ok_or("position: R bloki yöq")?;
    if r.rdx != -2.0 || r.rdy != 4.0 || r.oser != 0 || r.aser == 0 {
        return Err("position: relative siljişi notöğri");
    }
    let a = find("A").ok_or("position: A bloki yöq")?;
    if a.okind != 3 || a.pk != r.aser || a.oins[1] != Some(0.0) || a.oins[0] != Some(10.0) || a.ow != Some((50.0, true)) {
        return Err("position: absolute notöğri");
    }
    let l = find("L").ok_or("float: L bloki yöq")?;
    if l.okind != 1 || l.ow != Some((100.0, false)) {
        return Err("float: left notöğri");
    }
    let c = find("C").ok_or("clear: C bloki yöq")?;
    if c.clear != 3 || c.oser != 0 {
        return Err("clear: both notöğri");
    }
    let img = d.blocks.iter().find(|b| b.kind == Kind::Img).ok_or("float: rasm yöq")?;
    if img.okind != 2 {
        return Err("float: rasm (right) notöğri");
    }
    Ok(5)
}

/// dir="rtl" / direction va text-align (start/end/left/justify) tekşiruvi.
pub fn self_test_dir() -> Result<usize, &'static str> {
    let d = parse("<style>.e{text-align:end}.j{text-align:justify}.l{direction:ltr}</style>\
        <div dir=rtl><p>A</p><p class=e>B</p><p style=\"text-align:left\">C</p><p class=l>D</p><p class=j>E</p></div>\
        <p>F</p><p class=e>G</p><p align=center>H</p><p style=\"direction:rtl;text-align:start\">I</p>\
        <div style=\"text-align:right\"><p dir=ltr>J</p></div><ul dir=rtl><li>K</li></ul>");
    let find = |t: &str| d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.trim() == t)).map(|b| (b.align, b.rtl));
    let want: [(&str, u8, bool); 11] = [
        ("A", 2, true), ("B", 0, true), ("C", 0, true), ("D", 0, false), ("E", 3, true),
        ("F", 0, false), ("G", 2, false), ("H", 1, false), ("I", 2, true), ("J", 2, false), ("K", 2, true),
    ];
    for (t, a, r) in want {
        if find(t) != Some((a, r)) {
            return Err("dir/text-align: blok tekislaşi notöğri");
        }
    }
    let mut d = d;
    let el = d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.trim() == "F")).map(|b| b.el).ok_or("dir: F yöq")?;
    d.set_style(el as usize, "textAlign", "end");
    if find_in(&d, "F") != Some(2) {
        return Err("dir: JS style.textAlign qöllanmadi");
    }
    Ok(want.len() + 1)
}

fn find_in(d: &Doc, t: &str) -> Option<u8> {
    d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.trim() == t)).map(|b| b.align)
}

/// <iframe>: srcdoc ichki hujjati alohida CSS bilan ramkada chiziladi; bir xil manbali src yuklanadi.
/// <audio>/<video>: ijro havolasi (WAV manbasi afzal), video poster rasmi, zaxira matn yaşirin.
pub fn self_test_av() -> Result<usize, &'static str> {
    let d = parse("<p>A</p><audio controls><source src=k.mp3 type=audio/mpeg><source src=\"s/n.wav\" type=audio/wav>zaxira1</audio>\
        <video src=v.avi poster=\"p.png\" width=320 height=180>zaxira2</video><video src=w.mp4></video><p id=z>Z</p>");
    let links: Vec<&str> = d.blocks.iter().flat_map(|b| b.spans.iter()).filter_map(|s| s.link.as_deref()).collect();
    if !links.contains(&"zamin-play:s/n.wav") || !links.contains(&"s/n.wav") {
        return Err("audio: WAV ijro / yuklab oliş havolasi yöq");
    }
    // video: canvas bloki + doc.videos (poster, ölçam, atributlar)
    let vb: Vec<&Block> = d.blocks.iter().filter(|b| b.kind == Kind::Img && b.src.starts_with("canvas:")).collect();
    if vb.len() != 2 || vb[0].iw != 320 || vb[0].ih != 180 || d.videos.len() != 2 {
        return Err("video: canvas bloki notöğri");
    }
    let v = &d.videos[0];
    if v.src != "v.avi" || v.poster != "p.png" || d.canvases.get(v.canvas).is_none_or(|c| c.w != 320) || d.videos[1].src != "w.mp4" {
        return Err("video: manba / poster notöğri");
    }
    let d2 = parse("<video controls autoplay loop muted width=200><source src=a.mp4 type=video/mp4><source src=b.webm type=video/webm></video>");
    let v2 = d2.videos.first().ok_or("video: source")?;
    if v2.src != "b.webm" || !(v2.controls && v2.autoplay && v2.looping && v2.muted) || d2.canvases.first().is_none_or(|c| c.h != 112) {
        return Err("video: <source> tanlaş (WebM afzal) yoki atributlar");
    }
    if d.blocks.iter().any(|b| !b.hidden && b.spans.iter().any(|s| s.text.contains("zaxira"))) {
        return Err("audio/video: zaxira matn körindi");
    }
    if d.find_id("z").is_none() {
        return Err("audio/video: keyingi element yöq");
    }
    Ok(links.len() + vb.len() + 2)
}

pub fn self_test_iframe() -> Result<usize, &'static str> {
    let blk = |d: &Doc, t: &str| d.blocks.iter().position(|b| b.spans.iter().any(|s| s.text.trim() == t));
    let src = "<p>Oldin</p><iframe width=\"300\" srcdoc=\"<style>p{color:#ff0000} body{background:#fafafa}</style><p class=x id=ich onclick='y()'>Ichki <b>matn</b></p><img src='r.png' alt=rasm>\" \
        src=\"tashqi.html\"><p>zaxira</p></iframe><p id=keyin>Keyin</p>";
    let d = parse(src);
    let i = blk(&d, "Ichki").ok_or("iframe: srcdoc matni chizilmadi")?;
    let b = &d.blocks[i];
    if b.spans.first().and_then(|s| s.color) != Some(0xff0000) && b.color != Some(0xff0000) {
        return Err("iframe: ichki <style> qöllanmadi");
    }
    if b.bgk == 0 || b.bg != Some(0xfafafa) || b.maxw != Some((300.0, false)) || b.bw <= 0.0 {
        return Err("iframe: ramka (fon / kenglik / çegara) notöğri");
    }
    let o = &d.blocks[blk(&d, "Oldin").ok_or("iframe: oldingi matn yöq")?];
    if o.color == Some(0xff0000) || o.spans.iter().any(|s| s.color == Some(0xff0000)) {
        return Err("iframe: ichki CSS ota hujjatga oqib çiqdi");
    }
    let k = &d.blocks[blk(&d, "Keyin").ok_or("iframe: keyingi matn yöq")?];
    if k.bgk == b.bgk || blk(&d, "zaxira").is_some_and(|z| !d.blocks[z].hidden) {
        return Err("iframe: ramka yopilmadi yoki zaxira matn körindi");
    }
    if d.find_id("ich").is_some() || d.find_id("keyin").is_none() || d.elems.iter().any(|e| e.onclick.as_deref() == Some("y()")) {
        return Err("iframe: ichki elementlar ota JS dan ajratilmadi");
    }
    if !d.blocks.iter().any(|x| x.kind == Kind::Img && x.src == "r.png" && x.bgk == b.bgk) {
        return Err("iframe: ichki rasm yöq");
    }
    if d.blocks.iter().flat_map(|x| x.spans.iter()).any(|s| s.text.contains("Ichki sahifa")) {
        return Err("iframe: srcdoc bilan ham havola-kartoçka chiqdi");
    }
    // Belgilar bilan kodlangan srcdoc va ichma-ich iframe (çuqurlik çegarasi)
    let d = parse("<iframe srcdoc=\"&lt;h1&gt;Sarlavha&lt;/h1&gt;&lt;iframe srcdoc='&amp;lt;p&amp;gt;Chuqur&amp;lt;/p&amp;gt;'&gt;&lt;/iframe&gt;\"></iframe>");
    let h = blk(&d, "Sarlavha").ok_or("iframe: kodlangan srcdoc yeçilmadi")?;
    if d.blocks[h].kind != Kind::H(1) || blk(&d, "Chuqur").is_none() {
        return Err("iframe: ichki sarlavha / ichma-ich iframe chizilmadi");
    }
    // Bir xil manbali src → srcdoc (yuklaş qayta çaqiruv orqali)
    let mut calls = 0;
    let t = inline_iframes("<iframe src=\"a.html\" width=50%></iframe><iframe src=\"b.html\" srcdoc=\"x\"></iframe>", 4, |u| {
        calls += 1;
        (u == "a.html").then(|| String::from("<p>\"Q\" &amp; R</p>"))
    });
    let d = parse(&t);
    let q = blk(&d, "\"Q\" & R").ok_or("iframe: yuklangan src chizilmadi")?;
    if calls != 1 || d.blocks[q].maxw != Some((50.0, true)) {
        return Err("iframe: src yuklaş / kenglik notöğri");
    }
    // Boşqa manbali — havola-kartoçka qoladi
    let d = parse("<iframe src=\"https://example.com/\"></iframe>");
    if !d.blocks.iter().flat_map(|x| x.spans.iter()).any(|s| s.text.contains("Ichki sahifa") && s.link.is_some()) {
        return Err("iframe: boşqa manbali havola-kartoçka yöqoldi");
    }
    Ok(8)
}

/// CSS @media va :hover tekşiruvi: kö'riş maydoni eniga qarab qoidalar, siçqonça ostidagi element uslubi.
pub fn self_test_media() -> Result<usize, &'static str> {
    let saved = css::viewport();
    let r = media_checks();
    css::set_viewport(saved.0, saved.1);
    r
}

fn media_checks() -> Result<usize, &'static str> {
    let src = "<style>.a{color:#000000}@media (max-width:600px){.a{color:#ff0000}}\
        @media screen and (min-width: 800px){.a{color:#00ff00}}@media print{.a{display:none}}\
        a{text-decoration:none}a:hover{color:#0000ff;text-decoration:underline}.k:hover .c{color:#123456}</style>\
        <p class=a>A</p><p><a href=x>L</a></p><div class=k><p class=c>C</p></div>";
    let col = |d: &Doc, t: &str| d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text.trim() == t).map(|s| s.color);
    css::set_viewport(500.0, 700.0);
    let d = parse(src);
    if d.media_on.len() != 3 || col(&d, "A") != Some(Some(0xff0000)) {
        return Err("@media: max-width qoidasi qöllanmadi");
    }
    css::set_viewport(1000.0, 700.0);
    if css::media_state(&d.rules) == d.media_on {
        return Err("@media: en özgarişi sezilmadi");
    }
    let mut d = parse_with(&d.src, &d.extra_css);
    if col(&d, "A") != Some(Some(0x00ff00)) || d.blocks.iter().any(|b| b.hidden) {
        return Err("@media: min-width / print notöğri");
    }
    let q = |s: &str| css::parse_media(s).iter().map(|m| (m.min_w, m.max_w, m.never, m.neg)).collect::<Vec<_>>();
    if q("(400px <= width < 700px)") != [(400.0, 699.99, false, false)] || q("not print") != [(0.0, f32::INFINITY, true, true)] || q("(min-width: 40em)")[0].0 != 640.0 {
        return Err("@media: so'rov tahlili notöğri");
    }
    // :hover
    let a = d.elems.iter().position(|e| e.tag == "a").ok_or(":hover: <a> yöq")? as u16;
    let base = col(&d, "L");
    if !d.set_hover(a) || col(&d, "L") != Some(Some(0x0000ff)) {
        return Err(":hover: havola rangi özgarmadi");
    }
    let und = d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text.trim() == "L").map(|s| s.underline);
    if und != Some(true) {
        return Err(":hover: text-decoration qöllanmadi");
    }
    d.set_hover(NO_EL);
    if col(&d, "L") != base {
        return Err(":hover: siçqonça ketganda uslub tiklanmadi");
    }
    let c = d.elems.iter().position(|e| e.classes.iter().any(|k| k == "c")).ok_or(":hover: .c yöq")? as u16;
    d.set_hover(c);
    if col(&d, "C") != Some(Some(0x123456)) {
        return Err(":hover: ajdod (.k:hover .c) qöllanmadi");
    }
    Ok(8)
}

/// CSS bezak: linear-gradient töxtaşlari / yönalişi va box-shadow parametrlari;
/// yaroqsiz qiymatlar panic qilmasdan e'tiborsiz qoldiriladi.
pub fn self_test_decor() -> Result<usize, &'static str> {
    let mut n = crate::gfx::self_test_decor()?;
    let g = |s: &str| css::parse_gradient(s);
    // yönalişlar
    for (src, ang) in [
        ("linear-gradient(red, blue)", 180u16),
        ("linear-gradient(to bottom, red, blue)", 180),
        ("linear-gradient(to right, red, blue)", 90),
        ("linear-gradient(to top, red, blue)", 0),
        ("linear-gradient(to left, red, blue)", 270),
        ("linear-gradient(to top right, red, blue)", 45),
        ("linear-gradient(0deg, red, blue)", 0),
        ("linear-gradient(90deg, red, blue)", 90),
        ("linear-gradient(270deg, red, blue)", 270),
        ("linear-gradient(-90deg, red, blue)", 270),
        ("linear-gradient(0.5turn, red, blue)", 180),
    ] {
        if g(src).map(|x| x.angle) != Some(ang) {
            return Err("linear-gradient: yönaliş notöğri");
        }
        n += 1;
    }
    // to'xtaşlar: 3 rang, joylar, rgb() içidagi vergullar
    let x = g("linear-gradient(45deg, #ff0000, rgb(0, 255, 0) 30%, #0000ff)").ok_or("linear-gradient: 3 töxtaş öqilmadi")?;
    if x.angle != 45 || x.n != 3 || x.stops[..3] != [(0xff0000, 0), (0x00ff00, 300), (0x0000ff, 1000)] {
        return Err("linear-gradient: töxtaşlar notöğri");
    }
    let x = g("linear-gradient(to right, #111 10%, #222 5%, #333)").ok_or("linear-gradient: joylar")?;
    if x.stops[..3] != [(0x111111, 100), (0x222222, 100), (0x333333, 1000)] {
        return Err("linear-gradient: kamayuvçi joy tuzatilmadi");
    }
    n += 2;
    // yaroqsizlar — None
    for bad in ["linear-gradient(", "linear-gradient(red, blue", "linear-gradient(red)", "linear-gradient(to middle, red, blue)", "linear-gradient(90deg, xyz, blue)", "linear-gradient()", "radial-gradient(red)", "linear-gradient(((,,))"] {
        if g(bad).is_some() {
            return Err("linear-gradient: yaroqsiz qiymat qabul qilindi");
        }
        n += 1;
    }
    // box-shadow
    let s = css::parse_shadow("2px 4px 8px 1px rgba(0, 0, 0, .5)").ok_or("box-shadow: öqilmadi")?;
    if (s.dx, s.dy, s.blur, s.spread, s.color) != (2.0, 4.0, 8.0, 1.0, 0) || !(126..=129).contains(&s.alpha) {
        return Err("box-shadow: parametrlar notöğri");
    }
    let s = css::parse_shadow("#1e3a8a -3px 5px").ok_or("box-shadow: rang boşda")?;
    if (s.dx, s.dy, s.blur, s.spread, s.color, s.alpha) != (-3.0, 5.0, 0.0, 0.0, 0x1e3a8a, 255) {
        return Err("box-shadow: rang boşdagi variant notöğri");
    }
    for bad in ["none", "", "5px", "1px 2px 3px 4px 5px red", "foo bar", "inset 0 0 4px red", "1px 2px transparent"] {
        if css::parse_shadow(bad).is_some() {
            return Err("box-shadow: yaroqsiz qiymat qabul qilindi");
        }
        n += 1;
    }
    // Hujjat orqali: blok (konteyner) ga ötadi; yaroqsizlari fonni buzmaydi
    let d = parse("<style>.a{background:linear-gradient(to right,#ff0000,#0000ff);box-shadow:0 2px 6px #000;border-radius:8px}\
        .b{background:#00ff00;background:linear-gradient(#ff0000;box-shadow:bad}</style>\
        <div class=a><p>A</p></div><div class=b><p>B</p></div><div style=\"background-image:linear-gradient(0deg,#000,#fff)\"><p>C</p></div>");
    let blk = |t: &str| d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.trim() == t));
    let a = blk("A").ok_or("bezak: A bloki yöq")?;
    if a.grad.map(|g| (g.angle, g.n)) != Some((90, 2)) || a.bg != Some(0xff0000) || a.shadow.map(|s| (s.dy, s.blur)) != Some((2.0, 6.0)) || a.bgk == 0 {
        return Err("bezak: .a gradient/soya blokka ötmadi");
    }
    let b = blk("B").ok_or("bezak: B bloki yöq")?;
    if b.grad.is_some() || b.shadow.is_some() || b.bg != Some(0x00ff00) {
        return Err("bezak: yaroqsiz gradient fonni buzdi");
    }
    let c = blk("C").ok_or("bezak: C bloki yöq")?;
    if c.grad.map(|g| g.angle) != Some(0) {
        return Err("bezak: inline background-image öqilmadi");
    }
    Ok(n + 3)
}

/// T14: height / min-height, line-height va text-transform (tahlil + joylaşuv).
pub fn self_test_box_height() -> Result<usize, &'static str> {
    let mut n = 0;
    // CSS tahlili
    let lhs = |decl: &str| {
        let mut st = Sty::root();
        for (k, v) in css::parse_decls(decl) {
            css::apply(&mut st, &k, &v, 16.0);
        }
        st
    };
    for (decl, f) in [("line-height:2", 2.0f32), ("line-height:24px", 1.5), ("line-height:150%", 1.5), ("line-height:1.5em", 1.5), ("line-height:normal", 0.0), ("font-size:20px;line-height:30px", 1.5)] {
        if (line_factor(&lhs(decl)) - f).abs() > 0.01 {
            return Err("line-height: qiymat notöğri öqildi");
        }
        n += 1;
    }
    if lhs("height:50px").h != Some((50.0, false)) || lhs("min-height:2em").minh != Some((32.0, false)) || lhs("height:100%").h != Some((100.0, true)) || lhs("height:auto").h.is_some() {
        return Err("height/min-height: qiymat notöğri öqildi");
    }
    if lhs("height:50px").inherit().h.is_some() || lhs("min-height:9px").inherit().minh.is_some() || lhs("line-height:2").inherit().lh != 2.0 || lhs("text-transform:uppercase").inherit().tt != 1 {
        return Err("meros: height ötmasligi, line-height/text-transform ötişi kerak");
    }
    n += 2;
    // text-transform
    for (src, tt, want) in [
        ("şahar öy", 1u8, "ŞAHAR ÖY"),
        ("ŞAHAR ÖY ĞALLA ÇOY", 2, "şahar öy ğalla çoy"),
        ("oʻzbek tili, gʻaroyib çiroq", 3, "Oʻzbek Tili, Gʻaroyib Çiroq"),
        ("maʼno va o'zbek", 3, "Maʼno Va O'zbek"),
        ("шаҳар ўзбек ғишт қўл", 1, "ШАҲАР ЎЗБЕК ҒИШТ ҚЎЛ"),
        ("ШАҲАР ЎЗБЕК", 2, "шаҳар ўзбек"),
        ("Aralaş Matn", 0, "Aralaş Matn"),
    ] {
        if text_transform(src, tt, ' ') != want {
            return Err("text-transform: harf özgarişi notöğri");
        }
        n += 1;
    }
    let d = parse("<div style=\"text-transform:uppercase;line-height:2\"><p id=t>şahar öy</p></div><p style=\"text-transform:capitalize\">bir <b>ikki</b>uç</p>");
    let t = d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.contains("ŞAHAR ÖY"))).ok_or("text-transform: uppercase bolaga ötmadi")?;
    if (t.lh - 2.0).abs() > 0.01 {
        return Err("line-height: bolaga ötmadi");
    }
    let c: String = d.blocks.iter().flat_map(|b| b.spans.iter()).map(|s| s.text.as_str()).collect::<Vec<_>>().concat();
    if !c.contains("Bir Ikkiuç") {
        return Err("text-transform: capitalize bölaklar çegarasida notöğri");
    }
    n += 2;
    // Joylaşuv: keyingi blokning y si
    let y_of = |src: &str, id: &str| -> Result<(usize, usize, f32), &'static str> {
        let d = parse(src);
        let a = d.find_id("a").ok_or("probe: a yöq")? as u16;
        let b = d.find_id(id).ok_or("probe: id yöq")? as u16;
        let (items, _, k) = crate::gui::layout_probe(d, 640);
        let ya = items.iter().filter(|i| i.0 == a).map(|i| i.1).min().ok_or("probe: a çizilmadi")?;
        let yb = items.iter().filter(|i| i.0 == b).map(|i| i.1).min().ok_or("probe: b çizilmadi")?;
        Ok((ya, yb, k))
    };
    let (a0, b0, k) = y_of("<p id=a>A</p><p id=b>B</p>", "b")?;
    let (a1, b1, _) = y_of("<p id=a>A</p><div style=\"min-height:120px\"></div><p id=b>B</p>", "b")?;
    if b1 < a1 + (120.0 * k) as usize || b1 < b0 + (100.0 * k) as usize {
        return Err("min-height: böş div keyingi blokni ≥120px pastga surmadi");
    }
    let _ = a0;
    // min-height kontentdan katta / height kontentdan kiçik (taşib çiqadi, keyingi blok çegaradan)
    let long = "<p>1</p><p>2</p><p>3</p><p>4</p><p>5</p><p>6</p>";
    let (a2, b2, _) = y_of(&alloc::format!("<p id=a>A</p><div style=\"min-height:300px;background:#eee\"><p>x</p></div><p id=b>B</p>"), "b")?;
    if b2 < a2 + (300.0 * k) as usize {
        return Err("min-height: fonli quti kiçik qoldi");
    }
    let (a3, b3, _) = y_of(&alloc::format!("<p id=a>A</p><div style=\"height:20px\">{}</div><p id=b>B</p>", long), "b")?;
    let (a4, b4, _) = y_of(&alloc::format!("<p id=a>A</p><div>{}</div><p id=b>B</p>", long), "b")?;
    if b3 - a3 >= b4 - a4 || b3 > a3 + (80.0 * k) as usize {
        return Err("height: keyingi blok belgilangan balandlikdan keyin boşlanmadi");
    }
    n += 3;
    // line-height: 2 — 1 ga nisbatan ~2 baravar
    let txt = "Zamin OS brauzeri matnni qatorlarga böladi va har bir qator balandligini line-height xossasiga qarab hisoblaydi. ";
    let body = alloc::format!("{}{}{}{}", txt, txt, txt, txt);
    let (p1, n1, _) = y_of(&alloc::format!("<p id=a style=\"line-height:1\">{}</p><p id=b>N</p>", body), "b")?;
    let (p2, n2, _) = y_of(&alloc::format!("<p id=a style=\"line-height:2\">{}</p><p id=b>N</p>", body), "b")?;
    let (h1, h2) = ((n1 - p1) as f32, (n2 - p2) as f32);
    if !(h2 > h1 * 1.7 && h2 < h1 * 2.3) {
        return Err("line-height: 2 paragraf balandligi ~2 baravar emas");
    }
    let (p3, n3, _) = y_of(&alloc::format!("<p id=a style=\"line-height:32px\">{}</p><p id=b>N</p>", body), "b")?;
    if ((n3 - p3) as f32 - h2).abs() > h2 * 0.1 {
        return Err("line-height: 32px (16px shriftda) 2 ga teng emas");
    }
    Ok(n + 3)
}

/// T21: overflow: hidden, white-space: nowrap / pre, text-overflow: ellipsis va opacity.
pub fn self_test_overflow() -> Result<usize, &'static str> {
    let mut n = 0;
    let sty = |decl: &str| {
        let mut st = Sty::root();
        for (k, v) in css::parse_decls(decl) {
            css::apply(&mut st, &k, &v, 16.0);
        }
        st
    };
    // CSS tahlili
    if (sty("opacity:0.5").opacity - 0.5).abs() > 0.001 || (sty("opacity:.5").opacity - 0.5).abs() > 0.001 || (sty("opacity:50%").opacity - 0.5).abs() > 0.001 {
        return Err("opacity: 0.5 notöğri öqildi");
    }
    if sty("opacity:7").opacity != 1.0 || sty("opacity:-1").opacity != 0.0 || sty("opacity:abc").opacity != 1.0 || sty("opacity:0.3").inherit().opacity != 1.0 {
        return Err("opacity: çegaralar / meros notöğri");
    }
    for (decl, o) in [("overflow:hidden", 1u8), ("overflow:auto", 1), ("overflow:scroll", 1), ("overflow-x:hidden", 1), ("overflow:visible", 0), ("overflow:visible hidden", 1), ("overflow:hidden;overflow:visible", 0)] {
        if sty(decl).ovf != o {
            return Err("overflow: qiymat notöğri öqildi");
        }
        n += 1;
    }
    for (decl, w) in [("white-space:nowrap", 1u8), ("white-space:pre", 2), ("white-space:pre-wrap", 3), ("white-space:pre-line", 4), ("white-space:nowrap;white-space:normal", 0), ("text-wrap:nowrap", 1)] {
        if sty(decl).ws != w {
            return Err("white-space: qiymat notöğri öqildi");
        }
        n += 1;
    }
    if !sty("text-overflow:ellipsis").ellip || sty("text-overflow:clip").ellip || sty("overflow:hidden").inherit().ovf != 0 || sty("white-space:pre").inherit().ws != 2 {
        return Err("text-overflow / meros notöğri");
    }
    n += 3;
    // Hujjat: opacity blokka (ajdodlar kö'paytmasi), pre bo'şliqlari va \n
    let d = parse("<div style=\"opacity:.5\"><p>Y</p><p style=\"opacity:0.5\">Z</p></div><p>T</p>\
        <div style=\"white-space:pre\">a  b\nc</div><div style=\"white-space:pre-line\">d   e\n  f</div>");
    let blk = |t: &str| d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.contains(t)));
    let (y, z, t) = (blk("Y").ok_or("opacity: Y yöq")?, blk("Z").ok_or("opacity: Z yöq")?, blk("T").ok_or("opacity: T yöq")?);
    if !(126..=129).contains(&y.op) || !(62..=66).contains(&z.op) || t.op != 255 {
        return Err("opacity: blok alfasi notöğri");
    }
    let pre: String = blk("a  b").ok_or("pre: ikki bo'şliq saqlanmadi")?.spans.iter().map(|s| s.text.as_str()).collect();
    if !pre.contains("a  b\nc") {
        return Err("pre: \\n saqlanmadi");
    }
    let pl: String = blk("d e").ok_or("pre-line: bo'şliqlar yig'ilmadi")?.spans.iter().map(|s| s.text.as_str()).collect();
    if !pl.contains("d e\nf") && !pl.contains("d e\n f") {
        return Err("pre-line: \\n saqlanmadi");
    }
    n += 3;
    let (its, _) = crate::gui::layout_probe_rects(parse("<div style=\"white-space:pre\">a  b\nc</div>"), 640);
    let ya = its.iter().find(|i| i.5.starts_with('a')).map(|i| i.2).ok_or("pre: a çizilmadi")?;
    let yc = its.iter().find(|i| i.5.starts_with('c')).map(|i| i.2).ok_or("pre: c çizilmadi")?;
    if yc <= ya || !its.iter().any(|i| i.5 == " ") {
        return Err("pre: \\n yangi qator bermadi yoki bo'şliq yöqoldi");
    }
    n += 1;
    // overflow: hidden — balandligi berilgan qutidan taşqariga çiqadigan element qolmaydi
    let long = "<p>bir ikki uç</p><p>tört beş olti</p><p>yetti sakkiz</p><p>töqqiz ön</p><p>ön bir</p><p>ön ikki</p>";
    let box_of = |deco: &[(usize, usize, usize, usize, Option<u32>, u8)], c: u32| deco.iter().find(|d| d.4 == Some(c)).map(|d| (d.0, d.1, d.2, d.3));
    let (its, deco) = crate::gui::layout_probe_rects(parse(&alloc::format!("<p>A</p><div style=\"height:40px;overflow:hidden;background:#eeeeee\">{}</div><p>B</p>", long)), 640);
    let bx = box_of(&deco, 0xeeeeee).ok_or("overflow: quti çizilmadi")?;
    let inner: Vec<_> = its.iter().filter(|i| i.5.trim() != "A" && i.5.trim() != "B").collect();
    if inner.is_empty() || inner.iter().any(|i| i.1 < bx.0 || i.2 < bx.1 || i.1 + i.3 > bx.0 + bx.2 || i.2 + i.4 > bx.1 + bx.3) {
        return Err("overflow: hidden qutidan taşqarida element qoldi");
    }
    let (its2, deco2) = crate::gui::layout_probe_rects(parse(&alloc::format!("<p>A</p><div style=\"height:40px;background:#eeeeee\">{}</div><p>B</p>", long)), 640);
    let bx2 = box_of(&deco2, 0xeeeeee).ok_or("overflow: visible quti yöq")?;
    if !its2.iter().any(|i| i.2 + i.4 > bx2.1 + bx2.3) || inner.len() >= its2.len() - 2 {
        return Err("overflow: visible sinovi — kontent taşmadi (sinov ma'nosiz)");
    }
    n += 2;
    // nowrap — bitta qator; normal — bir neçta
    let txt = "Zamin OS brauzeri endi white-space xossasini tushunadi va matnni bitta qatorda saqlaydi";
    let rows = |st: &str| {
        let (its, _) = crate::gui::layout_probe_rects(parse(&alloc::format!("<div style=\"width:180px;{}\">{}</div>", st, txt)), 640);
        let mut ys: Vec<usize> = its.iter().map(|i| i.2).collect();
        ys.sort_unstable();
        ys.dedup();
        ys.len()
    };
    if rows("white-space:nowrap") != 1 || rows("") < 2 {
        return Err("nowrap: matn bitta qatorda emas");
    }
    n += 1;
    // ellipsis — qator '…' bilan tugaydi va eni konteynerdan oşmaydi
    let (its, deco) = crate::gui::layout_probe_rects(parse(&alloc::format!("<div style=\"width:180px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;background:#dddddd\">{}</div>", txt)), 640);
    let bx = box_of(&deco, 0xdddddd).ok_or("ellipsis: quti yöq")?;
    let last = its.iter().max_by_key(|i| i.1).ok_or("ellipsis: matn yöq")?;
    if !last.5.ends_with('…') || its.iter().any(|i| i.1 + i.3 > bx.0 + bx.2) || its.iter().map(|i| i.2).max() != its.iter().map(|i| i.2).min() {
        return Err("ellipsis: qator '…' bilan tugamadi yoki konteynerdan oşdi");
    }
    Ok(n + 2)
}

/// T24: ichma-ich konteynerlar — ota blokning foni, çegarasi va padding'i bola bloklarni o'rab oladi.
pub fn self_test_nested() -> Result<usize, &'static str> {
    let mut n = 0;
    // Tahlil: bolaning konteynerlar zanjiri otani ham öz içiga oladi
    let d = parse("<div style=\"background:#111111;padding:16px;border:2px solid #222222\"><p>O</p><div style=\"background:#333333;padding:4px\"><p>B</p></div></div>");
    let b = d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.trim() == "B")).ok_or("nested: B bloki yöq")?;
    let o = d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.trim() == "O")).ok_or("nested: O bloki yöq")?;
    let (bc, oc) = (b.chain(), o.chain());
    if bc.len() != 2 || oc.len() != 1 || bc[0].ser != oc[0].ser || bc[0].bg != Some(0x111111) || bc[1].bg != Some(0x333333) || (bc[0].pad - 16.0).abs() > 0.01 || (bc[0].bw - 2.0).abs() > 0.01 {
        return Err("nested: konteynerlar zanjiri notöğri");
    }
    n += 1;
    // Joylaşuv: bola ota içida, x = ota x + 18 (padding + çegara)
    let k = (crate::gui::layout_probe(parse("<p>x</p>"), 640).2).max(0.01);
    let find = |deco: &[(usize, usize, usize, usize, Option<u32>, u8)], c: u32| deco.iter().find(|d| d.4 == Some(c)).map(|d| (d.0, d.1, d.2, d.3));
    let (_, deco) = crate::gui::layout_probe_rects(parse("<p>A</p><div style=\"background:#111111;padding:16px;border:2px solid #222222\"><p>Ota matni</p>\
        <div style=\"background:#333333;padding:6px\"><p>Bola 1</p></div><div style=\"background:#444444;padding:6px\"><p>Bola 2</p></div></div><p>Z</p>"), 640);
    let ota = find(&deco, 0x111111).ok_or("nested: ota çizilmadi")?;
    let b1 = find(&deco, 0x333333).ok_or("nested: bola 1 çizilmadi")?;
    let b2 = find(&deco, 0x444444).ok_or("nested: bola 2 çizilmadi")?;
    let want = 18.0 * k;
    if ((b1.0 as f32) - (ota.0 as f32) - want).abs() > 1.5 || b2.0 != b1.0 {
        return Err("nested: bola x != ota x + 18 (padding + border)");
    }
    n += 1;
    if ota.1 + ota.3 < b2.1 + b2.3 + (16.0 * k) as usize || b2.1 < b1.1 + b1.3 || b1.1 <= ota.1 {
        return Err("nested: ota balandligi bolalarni (padding bilan) qamramadi");
    }
    if b1.0 + b1.2 > ota.0 + ota.2 - (16.0 * k) as usize {
        return Err("nested: bola öng çeti ota padding'idan oşdi");
    }
    n += 1;
    // 3 daraja: har deco öz otasi içida, otaniki bolalarnikidan oldin çiziladi
    let (_, deco) = crate::gui::layout_probe_rects(parse("<div style=\"background:#a00001;padding:10px\"><p>1</p><div style=\"background:#a00002;padding:8px;border:1px solid #000000\"><p>2</p>\
        <div style=\"background:#a00003;padding:6px\"><p>3</p></div><p>2b</p></div><p>1b</p></div>"), 640);
    let pos = |c: u32| deco.iter().position(|d| d.4 == Some(c));
    let (i1, i2, i3) = (pos(0xa00001).ok_or("nested: 1-daraja yöq")?, pos(0xa00002).ok_or("nested: 2-daraja yöq")?, pos(0xa00003).ok_or("nested: 3-daraja yöq")?);
    if !(i1 < i2 && i2 < i3) {
        return Err("nested: ota deco bolalarnikidan oldin çizilmadi");
    }
    let r = |i: usize| (deco[i].0, deco[i].1, deco[i].2, deco[i].3);
    let inside = |c: (usize, usize, usize, usize), p: (usize, usize, usize, usize)| c.0 > p.0 && c.1 > p.1 && c.0 + c.2 < p.0 + p.2 && c.1 + c.3 < p.1 + p.3;
    if !inside(r(i2), r(i1)) || !inside(r(i3), r(i2)) {
        return Err("nested: 3 daraja — deco otasi içida emas");
    }
    n += 2;
    // Qöşni bloklar bitta qutiga birlaşadi (bgk), aka-uka qutilar alohida
    let (_, deco) = crate::gui::layout_probe_rects(parse("<div style=\"background:#b00001;padding:8px\"><p>a</p><p>b</p><p>c</p></div><div style=\"background:#b00001;padding:8px\"><p>d</p></div>"), 640);
    if deco.iter().filter(|d| d.4 == Some(0xb00001)).count() != 2 {
        return Err("nested: qöşni bloklar bitta qutiga birlaşmadi");
    }
    Ok(n + 1)
}

/// O'z-özini tekşiruv: ::before / ::after hujjatga qöşilişi (tartib: before → bolalar → after),
/// attr(), display: block li psevdo-blok, böş content + height bezak bloki, letter-spacing spanda.
pub fn self_test_pseudo() -> Result<usize, &'static str> {
    let d = parse("<style>.t::before{content:'[';color:#aa0000}.t::after{content:']'}a.ext::after{content:' ↗'}\
        .q:before{content:open-quote}.q:after{content:close-quote}h2.b::before{content:attr(data-n) '. '}\
        .blk::after{content:'Oxirgi blok';display:block;background:#123456}\
        .bez::after{content:'';display:block;height:10px;background:#654321}.keng{letter-spacing:3px}</style>\
        <p class=t>ichida <b>qalin</b></p><p><a class=ext href=x>havola</a></p><p class=q>iqtibos</p>\
        <h2 class=b data-n=4>Sarlavha</h2><div class=blk>Asosiy</div><div class=bez>Bezak</div><p class=keng>KENG</p>");
    let all: Vec<String> = d.blocks.iter().map(|b| b.spans.iter().map(|s| s.text.as_str()).collect::<String>()).collect();
    let find = |t: &str| all.iter().find(|x| x.contains(t)).cloned().unwrap_or_default();
    if find("ichida") != "[ichida qalin]" {
        return Err("::before / ::after tartibi notöğri");
    }
    let red = d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text == "[").map(|s| s.color);
    if red != Some(Some(0xaa0000)) {
        return Err("::before uslubi (rang) qöllanmadi");
    }
    if find("havola") != "havola ↗" {
        return Err("::after havolada notöğri");
    }
    if find("iqtibos") != "“iqtibos”" {
        return Err(":before/:after quotes notöğri");
    }
    if find("Sarlavha") != "4. Sarlavha" {
        return Err("attr() notöğri");
    }
    let bi = all.iter().position(|x| x == "Asosiy").ok_or("blok elementi yöq")?;
    if all.get(bi + 1).map(|s| s.as_str()) != Some("Oxirgi blok") || d.blocks[bi + 1].bg != Some(0x123456) {
        return Err("display: block psevdo-element alohida blok emas");
    }
    let zi = all.iter().position(|x| x == "Bezak").ok_or("bezak elementi yöq")?;
    if d.blocks.get(zi + 1).map(|b| (b.bg, b.hmin > 0.0)) != Some((Some(0x654321), true)) {
        return Err("böş content + height bezak bloki yaratilmadi");
    }
    if d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text.contains("KENG")).map(|s| s.ls) != Some(3.0) {
        return Err("letter-spacing spanga ötmadi");
    }
    // ::before li qoidalarsiz sahifa — öçiq (tezlik), oddiy matn özgarmaydi
    let plain = parse("<p class=t>x</p>");
    if plain.blocks.first().map(|b| b.spans.iter().map(|s| s.text.as_str()).collect::<String>()) != Some(String::from("x")) {
        return Err("psevdo qoidasiz sahifa özgardi");
    }
    Ok(8)
}

/// Hujjat matni: körinadigan bloklar "|" bilan, bölaklar ketma-ket (sinovlar uçun).
fn dump_text(d: &Doc) -> String {
    d.blocks
        .iter()
        .filter(|b| !b.hidden)
        .map(|b| b.spans.iter().filter(|s| !s.br).map(|s| s.text.as_str()).collect::<String>().trim().replace('\u{a0}', "_"))
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("|")
}

/// O'z-özini tekşiruv: HTML5 tahlilçisining bardoşi — "iflos" yozilgan HTML (yopilmagan teglar,
/// noto'g'ri ichma-ichlik, matndagi '<', atribut içida '>', eskirgan va kamdan-kam teglar).
pub fn self_test_robust() -> Result<usize, String> {
    let cases: &[(&str, &str)] = &[
        ("a < b va c > d, 1<2", "a < b va c > d, 1<2"),
        ("<p>bir<p>ikki<div>uç</div>", "bir|ikki|uç"),
        ("<p>matn<ul><li>a<li>b</ul>", "matn|a|b"),
        ("<p>x<h1>sarlavha</h1>y", "x|sarlavha|y"),
        ("<table><tr><td>1<td>2<tr><td>3</table>", "1|2|3"),
        ("<a title=\"x>y\" href=q>havola</a>", "havola"),
        ("<b><i>x</b>y</i>z", "xyz"),
        ("&amp &lt; &#65; &#x42; &copy &nbsp;.", "& < A B © ."),
        ("<my-el>salom</my-el> <x-y:z>dunyo</x-y:z>", "salom dunyo"),
        ("<dialog>yaşirin</dialog><dialog open>oçiq</dialog>", "oçiq"),
        ("<p hidden>yöq</p>ha", "ha"),
        ("<ruby>漢<rp>(</rp><rt>kan</rt><rp>)</rp></ruby>", "漢(kan)"),
        ("<xmp><b>x</b></xmp>", "<b>x</b>"),
        ("<P CLASS=x>Katta</P><BR>", "Katta"),
        ("<dl><dt>a<dd>b<dt>c</dl>", "a|b|c"),
        ("<datalist><option>v</datalist>körinadi", "körinadi"),
        ("<bdo dir=rtl>abc</bdo>x", "cbax"),
        ("<p>a</br>b</p>", "ab"),
        ("<marquee>yuguruvçi</marquee><nobr>uzun qator</nobr>", "yuguruvçi|uzun qator"),
        ("<hgroup><h1>A</h1><p>B</p></hgroup><output>42</output>", "A|B|42"),
        ("<!DOCTYPE html><?xml version=\"1.0\"?><![CDATA[x]]>ok", "ok"),
        ("<p>matn <!-- izoh <b> --> davom", "matn  davom"),
        ("<frameset><frame src=\"a.html\"><frame src=b.html></frameset><noframes>eski</noframes>", "a.html|b.html"),
        ("<table><caption>J</caption><colgroup><col></colgroup><thead><tr><th>h</thead><tbody><tr><td>d</tbody></table>", "J|h|d"),
        ("<audio><track src=t.vtt>fallback</audio><object><param name=a value=b></object>z", "▶ Ijro / ■ töxtatiş — ♪ media ↓ yuklab oliş|z"),
        ("<ul><li>1<ul><li>1.1</ul><li>2</ul>", "1|1.1|2"),
        ("<select><optgroup label=g><option>a<option selected>b</optgroup></select>", ""),
        ("<p>a<table><tr><td>t</table>b", "a|t|b"),
        ("<span>i<div>blok</div>j</span>", "i|blok|j"),
        ("<plaintext><b>hammasi matn", "<b>hammasi matn"),
        ("<p>a<div>b</div>c</p>", "a|b|c"),
        ("<h1>a<h2>b</h2>c", "a|b|c"),
        ("<table>x<tr><td>y</table>", "x|y"),
        ("<li>yolğiz<li>ikkinçi", "yolğiz|ikkinçi"),
        ("<td>katak</td>ozod", "katakozod"),
        ("<option>tanlov</option>", "tanlov"),
        ("<a href=1>x<a href=2>y</a>", "xy"),
        ("\u{feff}<p>bom\r\nbilan</p>", "bom bilan"),
        ("a   b\n\t c", "a b c"),
        ("<pre>\n  qator\n</pre>", "qator"),
        ("<textarea><b>x</b></textarea>z", "z"),
        ("<input type=hidden value=yashirin>k", "k"),
        ("<div/>ichida", "ichida"),
        ("<p>&hellip; &mdash; &euro;5 &unknown; &#128512;</p>", "… — €5 &unknown; 😀"),
        ("<b>qalin<p>yangi</p></b>", "qalin|yangi"),
        ("<!-- yopilmagan izoh <p>x", ""),
        ("<style>p{color:red}</style><script>if (a<b) document.write('</div>')</script>matn", "matn"),
        ("<UL><LI>A</LI><LI>B</UL>", "A|B"),
        ("<span title='a\"b'>q</span>", "q"),
        ("<img alt=rasm><br/><hr/>son", "rasm|son"),
    ];
    let mut n = 0;
    let mut errs: Vec<String> = Vec::new();
    for &(src, want) in cases {
        let d = parse(src);
        let got = dump_text(&d);
        // select maydoni matn bölagi emas — faqat xato yöqligini tekşiramiz
        if !want.is_empty() && got != want {
            errs.push(alloc::format!("{:?} → {:?} (kutilgan {:?})", src, got, want));
        }
        n += 1;
    }
    // Tuzilma: nazarda tutilgan yopiliş — bola elementning otasi tögri bölişi kerak
    let parent_of = |src: &str, tag: &str| -> Vec<String> {
        let d = parse(src);
        d.elems.iter().filter(|e| e.tag == tag).map(|e| d.elems.get(e.parent as usize).map(|x| x.tag.clone()).unwrap_or_default()).collect()
    };
    let st: &[(&str, &str, &str)] = &[
        ("<table><tr><th>a<th>b<tr><td>1<td>2</table>", "td", "tr"),
        ("<table><tr><th>a<th>b<tr><td>1<td>2</table>", "th", "tr"),
        ("<table><tr><td>1<tr><td>2</table>", "tr", "table"),
        ("<ul><li>a<li>b<li>c</ul>", "li", "ul"),
        ("<dl><dt>a<dd>b<dt>c<dd>d</dl>", "dd", "dl"),
        ("<p>matn<div>blok</div>", "div", "body"),
        ("<h1>a<h2>b</h2>", "h2", "body"),
        ("<a href=1>x<a href=2>y</a>", "a", "body"),
        ("<ul><li>1<ul><li>1.1</ul><li>2</ul>", "li", "ul"),
    ];
    for &(src, tag, want) in st {
        let got = parent_of(src, tag);
        if got.is_empty() || got.iter().any(|g| g != want) {
            errs.push(alloc::format!("tuzilma {:?}: <{}> otasi {:?} (kutilgan {})", src, tag, got, want));
        }
        n += 1;
    }
    if !errs.is_empty() {
        return Err(errs.join("\n"));
    }
    Ok(n)
}
