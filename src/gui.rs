//! Oynalar menejeri: siljitiladigan oynalar, grafik terminal, vazifalar paneli.
//! Grafika (virtio-gpu) va kiriş (virtio-input) bölganda işlaydi.

use crate::drivers::virtio_input as input;
use crate::gfx::{self, Font, *};
use crate::task::{Handle, SpawnOptions};
use crate::{accounts, fs, pipe, task, time};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicUsize, Ordering};

const NONE_PIPE: usize = usize::MAX;

// --- Moslaşuvçi ölçamlar (ekran kattaligiga qarab) ---
static M_BODY: AtomicUsize = AtomicUsize::new(18);

/// Ekran ölçamidan UI ölçamlarini hisoblaydi (istalgan ölçamga moslaşadi).
fn set_metrics(sh: usize) {
    let body = (sh / 42).clamp(14, 32);
    M_BODY.store(body, Ordering::Relaxed);
}
/// Asosiy matn ölçami (piksel).
fn body() -> usize {
    M_BODY.load(Ordering::Relaxed)
}
fn small() -> usize {
    (body() * 8 / 10).max(12)
}
/// Sarlavha paneli balandligi.
fn title_h() -> usize {
    body() * 2
}
/// Dok (vazifalar paneli) balandligi.
fn dock_h() -> usize {
    body() * 7 / 2
}
/// Oyna burçak radiusi.
fn radius() -> usize {
    (body() * 5 / 7).max(8)
}
/// Yuqori menyu paneli balandligi.
fn menubar_h() -> usize {
    body() * 3 / 2
}

// Mac uslubidagi ranglar (tün mavzu)
const WIN_BODY: Color = 0x1b2130;
const WIN_TITLE: Color = 0x262d3e;
const DESK_TOP: Color = 0x16335e;
const DESK_BOT: Color = 0x0a1322;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Terminal,
    Files,
    Editor,
    Clock,
    Image,
    Audio,
    About,
    Browser,
    Code,
    Video,
    Music,
    Settings,
    Trash,
    Calc,
    Monitor,
    Info,
    Puzzle,
    Paint,
}

impl Kind {
    /// Oyna klaviaturadan matn qabul qiladimi?
    fn takes_keys(self) -> bool {
        matches!(self, Kind::Terminal | Kind::Editor)
    }
}

const NOTES_PATH: &str = "~/qaydlar.txt";

/// Fayl turi (Fayllar oynasida ikona va oçişni tanlaş uçun).
#[derive(Clone, Copy, PartialEq)]
enum FKind {
    Dir,
    Image,
    Text,
    Program,
    Audio,
    Video,
    Archive,
    Other,
}

impl FKind {
    /// Fayl nomidan (kengaytma) turini aniqlaydi.
    fn of(name: &str, is_dir: bool) -> FKind {
        if is_dir {
            return FKind::Dir;
        }
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        match ext.as_str() {
            // Rasm formatlari (koʻpi tanilади; dekodlanadiganlari image modulida)
            "jpg" | "jpeg" | "jpe" | "jfif" | "jif" | "png" | "apng" | "webp" | "gif" | "svg" | "avif" | "heif"
            | "heic" | "bmp" | "dib" | "tif" | "tiff" | "ico" | "cur" | "jxl" | "ai" | "eps" | "cdr" | "wmf" | "emf"
            | "dxf" | "cgm" | "psd" | "psb" | "xcf" | "kra" | "ora" | "afphoto" | "procreate" | "exr" | "hdr" | "tga"
            | "dng" | "cr2" | "cr3" | "nef" | "nrw" | "arw" | "srf" | "sr2" | "raf" | "orf" | "rw2" | "pef" | "crw"
            | "3fr" | "iiq" | "dds" | "ktx" | "ktx2" | "pvr" | "astc" | "basis" | "qoi" | "pcx" | "ppm" | "pgm"
            | "pbm" | "pnm" | "xbm" | "xpm" | "icns" | "jp2" | "j2k" | "jpf" | "jpx" | "jng" | "mng" | "bpg" | "flif"
            | "fits" | "fit" | "dicom" | "dcm" | "ani" => FKind::Image,
            "txt" | "md" | "rs" | "toml" | "c" | "h" | "cfg" | "conf" | "log" | "json" | "csv" | "xml" | "html" | "sh" => FKind::Text,
            "wav" | "mp3" | "ogg" | "flac" | "m4a" | "aac" => FKind::Audio,
            "mp4" | "avi" | "mkv" | "mov" | "webm" => FKind::Video,
            "zip" | "tar" | "gz" | "xz" | "zst" | "7z" => FKind::Archive,
            "" => FKind::Program, // kengaytmasiz — odatda dastur
            _ => FKind::Other,
        }
    }
    /// Ranggi (ikona uçun).
    fn color(self) -> Color {
        match self {
            FKind::Dir => 0x56a8f5,
            FKind::Image => 0xd36b9a,
            FKind::Text => 0x9fb0c3,
            FKind::Program => 0x30d158,
            FKind::Audio => 0xffd426,
            FKind::Video => 0xff7a9c,
            FKind::Archive => 0xc0924a,
            FKind::Other => 0x7a8aa0,
        }
    }
}

struct Window {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    kind: Kind,
    title: String,
    lines: Vec<String>, // tugagan çiqiş satrlari
    input: String,      // terminal kiriş qatori (hali yuborilmagan)
    path: String,       // Fayllar: joriy papka; Matn/Rasm: fayl yoʻli
    rows: Vec<(String, FKind)>, // Fayllar oynasi qatorlari (nom, tur)
    img: Option<crate::image::Image>, // Rasm oynasi: dekodlangan rasm (yoki joriy kadr)
    frames: Vec<(crate::image::Image, u32)>, // harakatli rasm kadrlari (rasm, ms)
    frame: usize,       // joriy kadr indeksi
    frame_ms: u64,      // oxirgi kadr almaşgan vaqt (ms)
    clip: Option<crate::audio::Clip>, // Audio oynasi: övoz
    env: Vec<(i16, i16)>, // toʻlqin öramasi (min,max)
    playing: bool,      // ijro ketyaptimi
    play_pos: u32,      // ijro örni (ms)
    play_t: u64,        // oxirgi yangilaş vaqti (ms)
    // Haqiqiy EL0 terminal jarayoni bilan quvur orqali bogʻ
    pid: task::Pid,     // 0 — jarayon yöq
    pin: usize,         // kiriş quvuri (GUI yozadi → bola stdin); NONE_PIPE — yöq
    pout: usize,        // çiqiş quvuri (bola stdout → GUI öqiydi); NONE_PIPE — yöq
    cur: Vec<u8>,       // hali tugamagan çiqiş qatori (bayt oqimi)
    vt: crate::termbuf::Vt, // Terminal: ESC holati (bölingan ketma-ketlik), joriy SGR atributi
    tattr: Vec<crate::termbuf::Runs>, // Terminal: `lines` qatorlarining rang atributlari
    side: Vec<String>,  // Fayllar: yon panel papkalari (uy papkasidagi)
    thumbs: Vec<Option<crate::image::Image>>, // Fayllar: rasm eskizlari (rows bilan bir xil tartibda)
    fmeta: Vec<(u64, u64)>, // Fayllar: (hajm, özgartirilgan vaqt — unix) rows bilan bir xil tartibda
    ffilter: Option<String>, // Fayllar: nom böyiça tezkor filtr (oçiq bölsa)
    fall: Vec<((String, FKind), Option<crate::image::Image>, (u64, u64))>, // Fayllar: filtrsiz töliq röyxat
    id: usize,          // yagona raqam (animatsiya uçun)
    tab: usize,         // Sozlamalar: tanlangan bölim
    hidden: bool,       // dokka yashirilgan (sariq tugma)
    saved: Option<(usize, usize, usize, usize)>, // kattalashtirişdan oldingi (x, y, w, h)
    fsel: Option<usize>, // Fayllar/Savat: tanlangan element; Monitor: tanlangan PID
    lclick: (u64, usize), // ikki marta bosiş: (vaqt, element)
    rename: Option<String>, // Fayllar: nomini özgartiriş maydoni
    video: bool,        // Rasm oynasi video ijro qilyaptimi
    crow: usize,        // Muharrir: kursor qatori
    ccol: usize,        // Muharrir: kursor ustuni (belgilarda)
    scroll: usize,      // Muharrir: birinçi körinadigan qator
    tclear: usize, // Terminal: Ctrl+L — ekran şu manba qatoridan boşlanadi (0 — yöq)
    term_scroll: usize, // Terminal: pastdan necha vizual qator yuqoriga aylantirilgan (0 — eng past)
    tsel: Option<(crate::termbuf::Pos, crate::termbuf::Pos)>, // Terminal: tanlov (langar, uç) — manba örinlarida
    dirty: bool,        // Muharrir: saqlanmagan özgarişlar
    tiles: Vec<u8>,     // Boşqotirma: 16 ta katak (0 — böş)
    web: Option<Box<Web>>, // Brauzer holati (faol tab)
    web_tabs: Vec<Box<Web>>, // Brauzer: boşqa (nofaol) tablar; faol tab örni — `tab`
    pen: Option<(usize, usize)>, // Chizma: oxirgi nuqta (tuvalda)
    hist: crate::edit::EditHistory, // Muharrir: bekor qiliş/qaytariş tarixi
    find: Option<String>, // Muharrir: qidiruv maydoni (oçiq bölsa — so'rov)
    find_at: usize,     // Muharrir: joriy moslik indeksi
    sel: Option<(usize, usize)>, // Muharrir: tanlaş langari (qator, ustun); oxiri — kursor
    udlg: Option<Box<UserDlg>>, // Sozlamalar → Foydalanuvçilar: oçiq dialog (parol / yangi hisob)
    nform: Option<Box<NetForm>>, // Sozlamalar → Tarmoq: DHCP / qölda (statik IPv4) formasi
    props: Option<Box<PropsWin>>, // Fayllar → Xususiyatlar oynasi (Kind::Info)
}

impl Window {
    fn title_bar(&self, cx: usize, cy: usize) -> bool {
        cx >= self.x && cx < self.x + self.w && cy >= self.y && cy < self.y + title_h()
    }
    /// Çap tarafdagi yopiş nuqtasi markazi va radiusi.
    fn close_dot(&self) -> (usize, usize, usize) {
        let r = (body() * 2 / 5).max(5);
        (self.x + title_h() / 2 + r, self.y + title_h() / 2, r)
    }
    /// Svetofor tugmasi: 0 — yopiş, 1 — yashiriş, 2 — kattalashtiriş.
    fn dot_at(&self, cx: usize, cy: usize) -> Option<usize> {
        let (dx, dy, r) = self.close_dot();
        let step = r * 5 / 2;
        (0..3).find(|&k| {
            let (ddx, ddy) = (cx as isize - (dx + k * step) as isize, cy as isize - dy as isize);
            ((ddx * ddx + ddy * ddy) as usize) <= (r + 3) * (r + 3)
        })
    }
    /// Siçqon svetofor tugmalari ustidami (belgilarni körsatiş uçun)?
    fn over_dots(&self, cx: usize, cy: usize) -> bool {
        let (dx, dy, r) = self.close_dot();
        let step = r * 5 / 2;
        cx + r + 4 >= dx && cx <= dx + step * 2 + r + 4 && cy + r + 4 >= dy && cy <= dy + r + 4
    }
    /// Öng-pastki burçak — ölçamni özgartiriş tutqiçi.
    fn on_grip(&self, cx: usize, cy: usize) -> bool {
        let g = body();
        cx + g >= self.x + self.w && cx < self.x + self.w + 3 && cy + g >= self.y + self.h && cy < self.y + self.h + 3
    }
    #[allow(dead_code)]
    fn close_btn(&self, cx: usize, cy: usize) -> bool {
        let (dx, dy, r) = self.close_dot();
        let r = r + 3; // bosiş uçun biroz kattaroq
        cx + r >= dx && cx <= dx + r && cy + r >= dy && cy <= dy + r
    }
    fn contains(&self, cx: usize, cy: usize) -> bool {
        cx >= self.x && cx < self.x + self.w && cy >= self.y && cy < self.y + self.h
    }
    /// Matn muharriridagi "Saqla" tugmasi (sarlavha ostidagi asboblar qatorida).
    fn save_btn(&self) -> (usize, usize, usize, usize) {
        let bw = body() * 5;
        let bh = body() * 3 / 2;
        (self.x + self.w - bw - body() / 2, self.y + title_h() + body() / 3, bw, bh)
    }
    fn in_save_btn(&self, cx: usize, cy: usize) -> bool {
        let (bx, by, bw, bh) = self.save_btn();
        cx >= bx && cx < bx + bw && cy >= by && cy < by + bh
    }
    /// Mazmun boşlanadigan y (sarlavhadan keyin).
    fn content_top(&self) -> usize {
        self.y + title_h() + body() / 3
    }
    /// Övoz oynasidagi ijro tugmasi (doira), markaz va radius.
    /// Pleer geometriyasi: (muqova ölçami, öng qism x, öng qism kengligi, mazmun boşi).
    fn audio_geo(&self) -> (usize, usize, usize, usize) {
        let u = body();
        let ct = self.y + title_h() + u;
        let a = (self.h.saturating_sub(title_h() + u * 2)).min(self.w / 3);
        let x0 = self.x + u + a + u;
        (a, x0, (self.x + self.w).saturating_sub(x0 + u), ct)
    }
    fn play_btn(&self) -> (usize, usize, usize) {
        let (a, x0, _, ct) = self.audio_geo();
        let r = body() * 6 / 5;
        (x0 + r, ct + a - r, r)
    }
    fn in_play_btn(&self, cx: usize, cy: usize) -> bool {
        let (px, py, r) = self.play_btn();
        let (dx, dy) = (cx as isize - px as isize, cy as isize - py as isize);
        (dx * dx + dy * dy) as usize <= (r + 4) * (r + 4)
    }
}

struct Launcher {
    label: &'static str,
    kind: Kind,
    color: Color,
}

const LAUNCHERS: [Launcher; 14] = [
    Launcher { label: "Zamin", kind: Kind::About, color: 0x34c759 },
    Launcher { label: "Brauzer", kind: Kind::Browser, color: 0x1e88e5 },
    Launcher { label: "Fayllar", kind: Kind::Files, color: 0x2f88ff },
    Launcher { label: "Terminal", kind: Kind::Terminal, color: 0x2b3440 },
    Launcher { label: "Kod", kind: Kind::Code, color: 0x7c5cff },
    Launcher { label: "Kalkulyator", kind: Kind::Calc, color: 0xff9f0a },
    Launcher { label: "Tizim monitori", kind: Kind::Monitor, color: 0x1f9d55 },
    Launcher { label: "Boşqotirma", kind: Kind::Puzzle, color: 0xe0457b },
    Launcher { label: "Chizma", kind: Kind::Paint, color: 0x2bb3a8 },
    Launcher { label: "Video", kind: Kind::Video, color: 0x8257ff },
    Launcher { label: "Musiqa", kind: Kind::Music, color: 0xff7a2f },
    Launcher { label: "Rasmlar", kind: Kind::Image, color: 0x3a9bff },
    Launcher { label: "Sozlamalar", kind: Kind::Settings, color: 0x8a93a6 },
    Launcher { label: "Savat", kind: Kind::Trash, color: 0xcfd7e3 },
];

/// Oyna şu dok ilovasiga tegişlimi (oçiq ilova belgisi va qayta oçiş uçun)?
fn win_of_launcher(w: &Window, lk: Kind) -> bool {
    let is_video = crate::video::is_video_ext(&w.path);
    match lk {
        Kind::Music => w.kind == Kind::Audio,
        Kind::Video => w.kind == Kind::Image && is_video,
        Kind::Image => w.kind == Kind::Image && !is_video,
        Kind::Code => w.kind == Kind::Editor,
        k => w.kind == k,
    }
}

/// Kattalashtirilgan oyna maydoni (menyu va dok orasida).
fn zoom_rect() -> (usize, usize, usize, usize) {
    let (sw, sh) = gfx::size();
    let (_, dy, _, _, _, _) = dock_geom(sw, sh);
    let m = body() / 3;
    (m, menubar_h() + m, sw - 2 * m, dy.saturating_sub(menubar_h() + 3 * m))
}

const RESIZE: usize = 1 << 40; // drag ofsetidagi belgi: ölçam özgartiriş rejimi

/// Dok (markazlashgan panel) geometriyasi: (dx, dy, dw, dh, icon, gap).
fn dock_geom(sw: usize, sh: usize) -> (usize, usize, usize, usize, usize, usize) {
    let n = LAUNCHERS.len();
    let dh = dock_h();
    let pad = dh / 6;
    let icon = dh - pad * 2;
    let gap = icon / 5;
    let dw = n * icon + (n + 1) * gap;
    let dx = sw.saturating_sub(dw) / 2;
    let dy = sh.saturating_sub(dh + pad);
    (dx, dy, dw, dh, icon, gap)
}

/// i-chi dok ikonasining töğriburçagi: (x, y, ölçam).
fn dock_icon_rect(sw: usize, sh: usize, i: usize) -> (usize, usize, usize) {
    let (dx, dy, _dw, dh, icon, gap) = dock_geom(sw, sh);
    let pad = dh / 6;
    (dx + gap + i * (icon + gap), dy + pad, icon)
}

fn base(x: usize, y: usize, w: usize, h: usize, kind: Kind, title: String, lines: Vec<String>) -> Window {
    Window {
        x, y, w, h, kind, title, lines,
        input: String::new(),
        path: String::new(),
        rows: Vec::new(),
        img: None,
        frames: Vec::new(),
        frame: 0,
        frame_ms: 0,
        clip: None,
        env: Vec::new(),
        playing: false,
        play_pos: 0,
        play_t: 0,
        pid: 0, pin: NONE_PIPE, pout: NONE_PIPE,
        cur: Vec::new(), vt: crate::termbuf::Vt::default(), tattr: Vec::new(),
        side: Vec::new(),
        thumbs: Vec::new(),
        fmeta: Vec::new(),
        ffilter: None,
        fall: Vec::new(),
        id: NEXT_WIN_ID.fetch_add(1, Ordering::Relaxed),
        tab: 0,
        hidden: false,
        saved: None,
        fsel: None,
        lclick: (0, usize::MAX),
        rename: None,
        video: false,
        crow: 0,
        ccol: 0,
        scroll: 0,
        term_scroll: 0,
        tclear: 0,
        tsel: None,
        dirty: false,
        tiles: Vec::new(),
        web: None,
        web_tabs: Vec::new(),
        pen: None,
        hist: crate::edit::EditHistory::new(),
        find: None,
        find_at: 0,
        sel: None,
        udlg: None,
        nform: None,
        props: None,
    }
}

static NEXT_WIN_ID: AtomicUsize = AtomicUsize::new(1);

fn new_window(kind: Kind, n: usize) -> Window {
    let (sw, sh) = gfx::size();
    let u = body(); // ölçam birligi
    // Oynani markazga yaqin, biroz surilgan joyga qöyamiz
    let place = |w: usize, h: usize| {
        // Kaskad: har yangi oyna biroz pastga-öngga suriladi
        let step = u * 2;
        let x = sw / 8 + (n * step) % (sw / 3);
        let y = menubar_h() + u * 2 + (n * step) % (sh / 4);
        let xmax = sw.saturating_sub(w).max(1);
        let ymax = sh.saturating_sub(dock_h() + h + u).max(menubar_h());
        (x.min(xmax), y.min(ymax))
    };
    match kind {
        Kind::Terminal => {
            let (w, h) = (u * 32, u * 21);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Zamin terminali"), Vec::new());
            spawn_terminal(&mut win);
            win
        }
        Kind::Files => {
            let (w, h) = (u * 38, u * 24);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Fayllar"), Vec::new());
            // Yon panel: uy papkasidagi papkalar
            let mut dirs: Vec<String> =
                fs::list("~").unwrap_or_default().into_iter().filter(|e| e.is_dir && !e.name.starts_with('.')).map(|e| e.name).collect();
            dirs.sort();
            win.side = dirs;
            load_dir(&mut win, "~");
            win
        }
        Kind::Editor => {
            let mut lines: Vec<String> = fs::read_all(NOTES_PATH)
                .ok()
                .map(|b| String::from_utf8_lossy(&b).lines().map(String::from).collect())
                .unwrap_or_default();
            let input = lines.pop().unwrap_or_default();
            let (w, h) = (u * 29, u * 20);
            let (x, y) = place(w, h);
            lines.push(input);
            let mut win = base(x, y, w, h, kind, String::from("Matn — qaydlar.txt"), lines);
            win.path = String::from(NOTES_PATH);
            win.crow = win.lines.len() - 1;
            win.ccol = win.lines[win.crow].chars().count();
            editor_fix(&mut win);
            win
        }
        Kind::Clock => {
            let (w, h) = (u * 24, u * 15);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Soat"), Vec::new());
            win.frame = 300; // taymer: 5 daqiqa
            win
        }
        Kind::Image => {
            let (w, h) = (u * 27, u * 20);
            let (x, y) = place(w, h);
            base(x, y, w, h, kind, String::from("Rasm — Zamin"), Vec::new())
        }
        Kind::About => {
            let (w, h) = (u * 24, u * 20);
            let (x, y) = place(w, h);
            base(x, y, w, h, kind, String::from("Zamin OS haqida"), alloc::vec![
                String::from("Zamin OS"),
                alloc::format!("Versiya {}", env!("CARGO_PKG_VERSION")),
                String::new(),
                String::from("Rust'da noldan yozilgan ARM64 OS"),
                String::from("Dasturçi: Abbosjon Dev"),
                String::from("zamin.app · info@zamin.app"),
            ])
        }
        Kind::Audio => {
            // Audio faqat fayldan oçiladi (dokdan emas)
            let (w, h) = (u * 30, u * 16);
            let (x, y) = place(w, h);
            base(x, y, w, h, kind, String::from("Övoz"), Vec::new())
        }
        Kind::Browser => {
            let (w, h) = (u * 40, u * 30);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Zamin Brauzer"), Vec::new());
            web_go(&mut win, "zamin://bosh", false);
            win
        }
        Kind::Paint => {
            let (w, h) = (u * 38, u * 29);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Chizma"), Vec::new());
            paint_new(&mut win);
            win
        }
        Kind::Settings => {
            let (w, h) = (u * 34, u * 24);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Sozlamalar"), Vec::new());
            // Fon eskizlari (bir marta yasaladi)
            let (tw, th) = (192, 108);
            let pt = PHOTO_THUMB.lock().clone();
            win.thumbs = (0..wall_count()).map(|i| build_wallpaper(i, tw, th, &pt)).collect();
            win.nform = Some(Box::new(NetForm::new()));
            win
        }
        Kind::Trash => {
            let (w, h) = (u * 30, u * 18);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Savat"), Vec::new());
            load_trash(&mut win);
            win
        }
        Kind::Calc => {
            let (w, h) = (u * 15, u * 22);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Kalkulyator"), Vec::new());
            win.input = String::from("0");
            win
        }
        Kind::Puzzle => {
            let (w, h) = (u * 20, u * 24);
            let (x, y) = place(w, h);
            let mut win = base(x, y, w, h, kind, String::from("Boşqotirma"), Vec::new());
            puzzle_new(&mut win);
            win
        }
        Kind::Monitor => {
            let (w, h) = (u * 34, u * 25);
            let (x, y) = place(w, h);
            base(x, y, w, h, kind, String::from("Tizim monitori"), Vec::new())
        }
        _ => {
            let (w, h) = (u * 25, u * 15);
            let (x, y) = place(w, h);
            base(x, y, w, h, kind, String::from("Zamin OS"), Vec::new())
        }
    }
}

/// Fayllar oynasiga papka tarkibini yuklaydi (papkalar oldin, keyin tanlangan saralaş).
fn load_dir(win: &mut Window, path: &str) {
    if win.path != path {
        win.ffilter = None; // papka almaşsa — filtr tozalanadi
    }
    win.path = String::from(path);
    win.rows.clear();
    let mut entries = fs::list(path).unwrap_or_default();
    entries.retain(|e| !e.name.starts_with('.')); // yaşirin fayllar (.Savat va h.k.)
    win.fsel = None;
    win.rename = None;
    let pr = files_prefs();
    sort_entries(&mut entries, pr.key, pr.desc);
    win.thumbs.clear();
    win.fmeta.clear();
    for e in entries {
        win.fmeta.push((e.size as u64, e.mtime));
        let kind = FKind::of(&e.name, e.is_dir);
        // Rasm bölsa — kiçik eskiz (bir marta dekodlanadi, keşlanadi)
        let thumb = if kind == FKind::Image {
            let fp = path_join(path, &e.name);
            let size = fs::read_all(&fp).map(|d| d.len()).unwrap_or(0);
            // Keşdan (yöl + ölçam mos kelsa) — qayta dekodlamaymiz
            let cached = THUMB_CACHE.lock().iter().find(|(p, s, _)| *p == fp && *s == size).map(|(_, _, i)| i.clone());
            cached.or_else(|| {
                let t = fs::read_all(&fp)
                    .ok()
                    .filter(|d| d.len() < 4 * 1024 * 1024)
                    .and_then(|d| crate::image::decode_file(&e.name, &d))
                    .map(|img| make_thumb(&img, 128));
                if let Some(t) = &t {
                    let mut c = THUMB_CACHE.lock();
                    if c.len() >= 48 {
                        c.remove(0);
                    }
                    c.push((fp.clone(), size, t.clone()));
                }
                t
            })
        } else {
            None
        };
        win.thumbs.push(thumb);
        win.rows.push((e.name.clone(), kind));
    }
    win.title = alloc::format!("Fayllar — {}", path);
    win.fall = core::mem::take(&mut win.rows)
        .into_iter()
        .zip(core::mem::take(&mut win.thumbs))
        .zip(core::mem::take(&mut win.fmeta))
        .map(|((r, t), m)| (r, t, m))
        .collect();
    files_apply_filter(win);
}

/// Töliq röyxatdan (`fall`) filtr böyiça körinadigan `rows`/`thumbs`/`fmeta` ni
/// tuzadi. Tanlov, Enter, F2, Delete şu filtrlangan röyxat bilan işlaydi.
fn files_apply_filter(win: &mut Window) {
    let q = win.ffilter.clone().unwrap_or_default();
    let idx = filter_entries(&win.fall.iter().map(|e| e.0 .0.as_str()).collect::<Vec<_>>(), &q);
    win.rows.clear();
    win.thumbs.clear();
    win.fmeta.clear();
    for i in idx {
        let (r, t, m) = &win.fall[i];
        win.rows.push(r.clone());
        win.thumbs.push(t.clone());
        win.fmeta.push(*m);
    }
}

/// Qidiruv uçun harfni kiçik shaklga keltiradi (ö/ğ/ş/ç va kirill ham);
/// bitta belgi — bitta belgi (indekslar mos qolishi uçun).
fn fold_char(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// `name` içida `query` (katta-kiçik harfga qaramay) birinçi uçragan joy:
/// (boşlanğiç belgi indeksi, uzunligi belgilarda). Böş so'rov — `Some((0, 0))`.
fn match_span(name: &str, query: &str) -> Option<(usize, usize)> {
    let n: Vec<char> = name.chars().map(fold_char).collect();
    let q: Vec<char> = query.chars().map(fold_char).collect();
    if q.is_empty() {
        return Some((0, 0));
    }
    if q.len() > n.len() {
        return None;
    }
    (0..=n.len() - q.len()).find(|&i| n[i..i + q.len()] == q[..]).map(|i| (i, q.len()))
}

/// Tezkor filtr: nomida `query` bor elementlar indekslari (tartib saqlanadi).
/// Böş so'rov — hammasi.
fn filter_entries<S: AsRef<str>>(entries: &[S], query: &str) -> Vec<usize> {
    (0..entries.len()).filter(|&i| match_span(entries[i].as_ref(), query).is_some()).collect()
}

/// Yöl bölaklari orasidagi ajratkiç.
const CRUMB_SEP: &str = " › ";

/// Yöl bölaklari (breadcrumb): (körinadigan nom, öşa papka yöli).
/// "~/Hujjatlar/a" → [("Uy","~"), ("Hujjatlar","~/Hujjatlar"), ("a","~/Hujjatlar/a")].
/// Jami kenglik (`px` şriftda) `max_w` dan oşsa, boşidagi bölaklar bitta
/// ("…", yaşirilgan oxirgi papka yöli) ga qisqaradi; oxirgi bölak doim qoladi.
fn crumbs_px(path: &str, max_w: usize, px: usize) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = Vec::new();
    let (root, rest) = if path == "~" || path.starts_with("~/") {
        all.push((String::from("Uy"), String::from("~")));
        ("~", path.get(2..).unwrap_or(""))
    } else {
        all.push((String::from("/"), String::from("/")));
        ("/", path.trim_start_matches('/'))
    };
    let mut cur = String::from(root);
    for part in rest.split('/').filter(|p| !p.is_empty()) {
        cur = path_join(&cur, part);
        all.push((String::from(part), cur.clone()));
    }
    let sep = gfx::text_width(CRUMB_SEP, px);
    let w = |c: &(String, String)| gfx::text_width(&c.0, px);
    let total: usize = all.iter().map(w).sum::<usize>() + sep * (all.len() - 1);
    if total <= max_w || all.len() == 1 {
        return all;
    }
    // oxiridan boşlab sig'ganiça olamiz ("…" bölagi uçun joy qoldirib)
    let ell = gfx::text_width("…", px) + sep;
    let mut used = w(all.last().unwrap());
    let mut first = all.len() - 1;
    while first > 1 {
        let add = w(&all[first - 1]) + sep;
        if ell + used + add > max_w {
            break;
        }
        used += add;
        first -= 1;
    }
    let mut out = alloc::vec![(String::from("…"), all[first - 1].1.clone())];
    out.extend(all.drain(first..));
    out
}

/// Yöl bölaklari asboblar qatori şriftida.
fn crumbs(path: &str, max_w: usize) -> Vec<(String, String)> {
    crumbs_px(path, max_w, small())
}

/// Yöl birlaştiradi (yoki ".." — ota papka).
fn path_join(base: &str, name: &str) -> String {
    if name == ".." {
        match base.rsplit_once('/') {
            Some((p, _)) if !p.is_empty() => String::from(p),
            _ => String::from(if base.starts_with('~') { "~" } else { "/" }),
        }
    } else if base.ends_with('/') {
        alloc::format!("{}{}", base, name)
    } else {
        alloc::format!("{}/{}", base, name)
    }
}

/// Fayllar: saralaş ustuni.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SortKey {
    Name,
    Size,
    Date,
    Type,
}

impl SortKey {
    fn from_u8(v: u8) -> SortKey {
        match v {
            1 => SortKey::Size,
            2 => SortKey::Date,
            3 => SortKey::Type,
            _ => SortKey::Name,
        }
    }
    fn as_u8(self) -> u8 {
        match self {
            SortKey::Name => 0,
            SortKey::Size => 1,
            SortKey::Date => 2,
            SortKey::Type => 3,
        }
    }
}

/// Fayllar oynasi körinişi va saralaşi (barça Fayllar oynalari uçun umumiy).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct FilesPrefs {
    list: bool, // true — röyxat, false — grid
    key: SortKey,
    desc: bool,
}

/// bit0 — röyxat, bit1..2 — ustun, bit3 — teskari; bit7 — diskdan öqilgan.
static FILES_PREFS: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
const FILES_PREFS_PATH: &str = "~/.zamin/files";

fn files_prefs() -> FilesPrefs {
    let mut v = FILES_PREFS.load(Ordering::Relaxed);
    if v & 0x80 == 0 {
        // birinçi marta — ~/.zamin/files dan
        let txt = fs::read_all(FILES_PREFS_PATH).ok().and_then(|d| String::from_utf8(d).ok()).unwrap_or_default();
        v = 0x80 | prefs_decode(&txt);
        FILES_PREFS.store(v, Ordering::Relaxed);
    }
    FilesPrefs { list: v & 1 != 0, key: SortKey::from_u8((v >> 1) & 3), desc: v & 8 != 0 }
}

/// "view=list sort=size desc=1" → bitlar (nomaʼlum qismlar e'tiborsiz).
fn prefs_decode(txt: &str) -> u8 {
    let mut v = 0u8;
    for part in txt.split_whitespace() {
        match part.split_once('=') {
            Some(("view", "list")) => v |= 1,
            Some(("sort", k)) => {
                let key = match k {
                    "size" => SortKey::Size,
                    "date" => SortKey::Date,
                    "type" => SortKey::Type,
                    _ => SortKey::Name,
                };
                v = (v & !6) | (key.as_u8() << 1);
            }
            Some(("desc", "1")) => v |= 8,
            _ => {}
        }
    }
    v
}

fn prefs_encode(p: FilesPrefs) -> String {
    let k = match p.key {
        SortKey::Name => "name",
        SortKey::Size => "size",
        SortKey::Date => "date",
        SortKey::Type => "type",
    };
    alloc::format!("view={} sort={} desc={}\n", if p.list { "list" } else { "grid" }, k, p.desc as u8)
}

/// Sozlamani xotiraga va ~/.zamin/files ga yozadi (foydalanuvçi kirgan bölsa).
fn set_files_prefs(p: FilesPrefs) {
    let v = 0x80 | p.list as u8 | (p.key.as_u8() << 1) | ((p.desc as u8) << 3);
    FILES_PREFS.store(v, Ordering::Relaxed);
    if crate::accounts::current_uid() == 0 {
        return;
    }
    use crate::abi::{OPEN_CREATE, OPEN_TRUNCATE, OPEN_WRITE};
    if fs::node_of("~/.zamin").is_err() && fs::mkdir("~/.zamin").is_err() {
        return;
    }
    if let Ok(id) = fs::open(FILES_PREFS_PATH, OPEN_CREATE | OPEN_TRUNCATE | OPEN_WRITE) {
        let _ = fs::write(id, Some(0), prefs_encode(p).as_bytes());
    }
}

/// Tur ustuni matni.
fn type_label(name: &str, kind: FKind) -> String {
    match kind {
        FKind::Dir => String::from("Papka"),
        FKind::Image => String::from("Rasm"),
        FKind::Text => String::from("Matn"),
        FKind::Program => String::from("Dastur"),
        FKind::Audio => String::from("Övoz"),
        FKind::Video => String::from("Video"),
        FKind::Archive => String::from("Arxiv"),
        FKind::Other => {
            let e = ext_label(name);
            if e.is_empty() { String::from("Fayl") } else { alloc::format!("{} fayl", e) }
        }
    }
}

/// Nomlarni katta-kiçik harfga qaramay soliştiradi (teng bölsa — aynan).
fn name_cmp(a: &str, b: &str) -> core::cmp::Ordering {
    let la = a.chars().flat_map(char::to_lowercase);
    let lb = b.chars().flat_map(char::to_lowercase);
    la.cmp(lb).then_with(|| a.cmp(b))
}

/// Papka elementlarini saralaydi: papkalar doim yuqorida, keyin `key` böyiça
/// (`desc` — teskari). Teng qiymatlar nom böyiça (ösuvçi) tartiblanadi.
fn sort_entries(entries: &mut [fs::Entry], key: SortKey, desc: bool) {
    use core::cmp::Ordering as O;
    entries.sort_by(|a, b| {
        let dirs = b.is_dir.cmp(&a.is_dir);
        if dirs != O::Equal {
            return dirs;
        }
        let o = match key {
            SortKey::Name => name_cmp(&a.name, &b.name),
            // papka hajmi körsatilmaydi ('—') — ular orasida nom böyiça
            SortKey::Size if a.is_dir => O::Equal,
            SortKey::Size => a.size.cmp(&b.size),
            SortKey::Date => a.mtime.cmp(&b.mtime),
            SortKey::Type => type_label(&a.name, FKind::of(&a.name, a.is_dir))
                .cmp(&type_label(&b.name, FKind::of(&b.name, b.is_dir))),
        };
        let o = if desc { o.reverse() } else { o };
        o.then_with(|| name_cmp(&a.name, &b.name))
    });
}

/// Odam öqiydigan hajm: "0 B", "1023 B", "1.0 KB", "5.0 MB", "1.2 GB".
fn human_size(n: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if n < 1024 {
        return alloc::format!("{} B", n);
    }
    let mut unit = 0;
    let mut div: u64 = 1024;
    while unit + 1 < UNITS.len() && n >= div * 1024 {
        div *= 1024;
        unit += 1;
    }
    // bir kasr xona, yaxlitlab (10 lik birliklarda)
    let tenths = (n as u128 * 10 + div as u128 / 2) / div as u128;
    alloc::format!("{}.{} {}", tenths / 10, tenths % 10, UNITS[unit])
}

/// Özgartirilgan sana (mahalliy vaqt, standart — Toşkent UTC+5): "2026-11-06 14:30".
fn fmt_mtime(unix: u64) -> String {
    if unix == 0 {
        return String::from("—");
    }
    let d = crate::time::local(unix);
    alloc::format!("{:04}-{:02}-{:02} {:02}:{:02}", d.year, d.month, d.day, d.hour, d.minute)
}

/// Fayllar saralaş self-testi: nom/hajm/sana teskari tartibi, papkalar birinçi,
/// human_size va sozlama kodlaşi. Qaytaradi — tekşiruvlar soni.
/// O'z-özini tekşiruv: display: inline-block maketi (qatorda yonma-yon, tor oynada öraş,
/// fon/radius qutisi) va visibility: hidden (joy saqlanadi, özi çizilmaydi).
/// Maket tekşiruvi: box-sizing (taşqi en), z-index çiziş tartibi, list-style-type belgilari.
pub fn self_test_layers() -> Result<usize, &'static str> {
    let run = |html: &str| {
        let mut w = web_new();
        w.doc = crate::html::parse(html);
        web_layout(&w, 1000)
    };
    let k = (small() * 11 / 10) as f32 / 16.0;
    // box-sizing: border-box — taşqi en = width; content-box — width + 2·padding
    let (_, deco, _) = run("<div style='box-sizing:border-box;width:200px;padding:10px;background:#123456'>A</div>\
        <div style='width:200px;padding:10px;background:#654321'>B</div>");
    let w_of = |c: u32| deco.iter().find(|d| d.fill == Some(c)).map(|d| d.w);
    if w_of(0x123456) != Some(gfx::px_round(200.0 * k)) {
        return Err("border-box: quti taşqi eni width ga teng emas");
    }
    if w_of(0x654321) != Some(gfx::px_round(220.0 * k)) {
        return Err("content-box: quti eni width + padding emas");
    }
    // z-index: hujjatda avval z=2, keyin z=1, z=-1 — çiziş: -1, 1, 2 (oddiy oqim 0 — orada)
    let (items, deco, _) = run("<div style='position:relative;height:200px'>\
        <div style='position:absolute;top:0;left:0;width:100px;z-index:2;background:#aa0000'>Q</div>\
        <div style='position:absolute;top:10px;left:10px;width:100px;z-index:1;background:#00aa00'>R</div>\
        <div style='position:absolute;top:0;left:0;width:50px;z-index:-1;background:#0000aa'>S</div></div><p>Oqim</p>");
    let mut order: Vec<u32> = Vec::new();
    for zl in z_layers(&items, &deco) {
        order.extend(deco.iter().filter(|d| d.z == zl).filter_map(|d| d.fill).filter(|c| [0xaa0000, 0x00aa00, 0x0000aa].contains(c)));
    }
    if order != [0x0000aa, 0x00aa00, 0xaa0000] {
        return Err("z-index: qutilar çiziş tartibi notöğri");
    }
    let zt = |t: &str| items.iter().find(|i| i.text.trim() == t).map(|i| i.z);
    if zt("Q") != Some(2) || zt("R") != Some(1) || zt("S") != Some(-1) || zt("Oqim") != Some(0) {
        return Err("z-index: matn qatlami notöğri");
    }
    // list-style-type: rim raqamlari, none, ol start + type=a, li dagi square
    let (items, _, _) = run("<ul style='list-style-type:upper-roman'><li>a</li><li>b</li></ul><ol style='list-style:none'><li>c</li></ol>\
        <ol start=3 type=a><li>d</li></ol><ul><li style='list-style-type:square'>e</li></ul><ul><li>f</li></ul>");
    let has = |t: &str| items.iter().any(|i| i.text == t);
    if !has("I.") || !has("II.") || !has("c.") || !has("▪") || !has("•") || has("1.") {
        return Err("list-style-type: ro'yxat belgilari notöğri");
    }
    Ok(9)
}

pub fn self_test_inline() -> Result<usize, &'static str> {
    let mut n = 0;
    let page = |hid: &str| {
        alloc::format!(
            "<style>.t{{display:inline-block;box-sizing:border-box;width:150px;padding:6px 10px;background:#2563eb;color:#fff;border-radius:8px}}.m{{vertical-align:middle;width:260px}}</style>\
             <div><a class=t>Birinçi</a> <a class=t>Ikkinçi</a> <span class='t m'>Üçinçi <span style='visibility:{}'>Yaşirin</span> oxir</span></div><p>Keyin</p>",
            hid
        )
    };
    let run = |html: &str, width: usize| {
        let mut w = web_new();
        w.doc = crate::html::parse(html);
        web_layout(&w, width)
    };
    let find = |items: &[WItem], t: &str| items.iter().find(|i| i.text.trim() == t).map(|i| (i.x, i.y, i.w));
    let k = (small() * 11 / 10) as f32 / 16.0;
    let bw = gfx::px_round(150.0 * k);
    // 1) keng oyna: 3 quti bir qatorda — bir xil y, x o'sib boradi, har biri width enli fonli quti
    let (it, deco, _) = run(&page("hidden"), 1000);
    let (Some(a), Some(b), Some(c)) = (find(&it, "Birinçi"), find(&it, "Ikkinçi"), find(&it, "Üçinçi")) else {
        return Err("inline-block matnlari topilmadi");
    };
    if a.1.abs_diff(b.1) > 1 || a.1.abs_diff(c.1) > 1 || !(a.0 < b.0 && b.0 < c.0) {
        return Err("inline-block qutilar bir qatorda yonma-yon emas");
    }
    let boxes: Vec<&Deco> = deco.iter().filter(|d| d.fill == Some(0x2563eb)).collect();
    let bw3 = gfx::px_round(260.0 * k);
    if boxes.len() != 3 || boxes.iter().zip([bw, bw, bw3]).any(|(d, w)| d.w != w || d.radius.iter().any(|&r| r == 0.0) || d.h == 0) || b.0 < boxes[0].x + bw {
        return Err("inline-block qutisi: width / fon / border-radius xato");
    }
    n += 2;
    // 2) visibility: hidden — matn çizilmaydi, lekin joyi qoladi (visible bilan bir xil x)
    let (iv, _, _) = run(&page("visible"), 1000);
    let (Some(o1), Some(o2), Some(yv)) = (find(&it, "oxir"), find(&iv, "oxir"), find(&iv, "Yaşirin")) else {
        return Err("visibility sinov matni topilmadi");
    };
    if find(&it, "Yaşirin").is_some() || o1.0 != o2.0 || o1.0 < yv.0 + yv.2 {
        return Err("visibility: hidden joyi saqlanmadi yoki element çizildi");
    }
    n += 2;
    // 3) keyingi blok qutilar ostida
    let kn = find(&it, "Keyin").ok_or("keyingi blok yöq")?;
    if kn.1 <= c.1 || kn.0 >= b.0 {
        return Err("inline-block qatoridan keyingi blok joyi xato");
    }
    n += 1;
    // 4) tor oyna (400 px): sig'maganlari keyingi qatorga — çap çetdan
    let (it4, _, _) = run(&page("hidden"), 400);
    let (Some(a4), Some(c4)) = (find(&it4, "Birinçi"), find(&it4, "Üçinçi")) else {
        return Err("tor oynada matn topilmadi");
    };
    if c4.1 <= a4.1 || c4.0 != a4.0 || it4.iter().any(|i| i.x + i.w > 400) {
        return Err("tor oynada inline-block keyingi qatorga öralmadi");
    }
    n += 1;
    Ok(n)
}

pub fn self_test_files_sort() -> Result<usize, &'static str> {
    let mk = |name: &str, is_dir: bool, size: usize, mtime: u64| fs::Entry {
        name: String::from(name),
        is_dir,
        size,
        mode: 0o644,
        owner: 1,
        mtime,
    };
    let base = || {
        alloc::vec![
            mk("b.txt", false, 300, 20),
            mk("Zeta", true, 1, 5),
            mk("a.png", false, 5000, 10),
            mk("c.mp3", false, 10, 30),
            mk("alfa", true, 0, 50),
        ]
    };
    let names = |v: &[fs::Entry]| v.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    let mut n = 0;
    let mut check = |key: SortKey, desc: bool, want: [&str; 5]| -> Result<(), &'static str> {
        let mut v = base();
        sort_entries(&mut v, key, desc);
        n += 1;
        if names(&v) != want { Err("sort_entries tartibi notöğri") } else { Ok(()) }
    };
    check(SortKey::Name, false, ["alfa", "Zeta", "a.png", "b.txt", "c.mp3"])?;
    check(SortKey::Name, true, ["Zeta", "alfa", "c.mp3", "b.txt", "a.png"])?;
    check(SortKey::Size, false, ["alfa", "Zeta", "c.mp3", "b.txt", "a.png"])?;
    check(SortKey::Size, true, ["alfa", "Zeta", "a.png", "b.txt", "c.mp3"])?;
    check(SortKey::Date, false, ["Zeta", "alfa", "a.png", "b.txt", "c.mp3"])?;
    check(SortKey::Date, true, ["alfa", "Zeta", "c.mp3", "b.txt", "a.png"])?;
    check(SortKey::Type, false, ["alfa", "Zeta", "b.txt", "a.png", "c.mp3"])?;
    // papkalar doim birinçi (har qanday ustun va yönalişda)
    for k in 0..4 {
        for desc in [false, true] {
            let mut v = base();
            sort_entries(&mut v, SortKey::from_u8(k), desc);
            n += 1;
            if !(v[0].is_dir && v[1].is_dir && v[2..].iter().all(|e| !e.is_dir)) {
                return Err("papkalar yuqorida emas");
            }
        }
    }
    for (b, want) in [(0u64, "0 B"), (1023, "1023 B"), (1024, "1.0 KB"), (5 * 1024 * 1024, "5.0 MB"), (1536, "1.5 KB")] {
        n += 1;
        if human_size(b) != want {
            return Err("human_size notöğri");
        }
    }
    let p = FilesPrefs { list: true, key: SortKey::Date, desc: true };
    let v = prefs_decode(&prefs_encode(p));
    n += 1;
    if v != (1 | (2 << 1) | 8) || prefs_decode("") != 0 {
        return Err("sozlama kodlaşi notöğri");
    }
    n += 1;
    if fmt_mtime(0) != "—" {
        return Err("fmt_mtime(0)");
    }
    Ok(n)
}

/// Fayllar tezkor filtri va yöl bölaklari self-testi. Qaytaradi — tekşiruvlar soni.
pub fn self_test_files_filter() -> Result<usize, &'static str> {
    let mut n = 0;
    let names = ["öy.txt", "Uy_öyi", "boy.md", "Şahar", "ÇAQMOQ.png", "Ğisht", "Документ.txt", "rasm.png"];
    let mut check = |q: &str, want: &[usize]| -> Result<(), &'static str> {
        n += 1;
        if filter_entries(&names, q) != want { Err("filter_entries natijasi notöğri") } else { Ok(()) }
    };
    check("ÖY", &[0, 1])?;
    check("", &[0, 1, 2, 3, 4, 5, 6, 7])?;
    check("şa", &[3])?;
    check("çaq", &[4])?;
    check("ğIS", &[5])?;
    check("докУМ", &[6])?;
    check(".PNG", &[4, 7])?;
    check("yo'q", &[])?;
    check("öyi_x", &[])?;
    n += 1;
    if match_span("Uy_öyi", "ÖY") != Some((3, 2)) || match_span("a", "") != Some((0, 0)) {
        return Err("match_span notöğri");
    }
    // yöl bölaklari
    let paths = |v: &[(String, String)]| v.iter().map(|c| (c.0.clone(), c.1.clone())).collect::<Vec<_>>();
    let s = |a: &str, b: &str| (String::from(a), String::from(b));
    n += 1;
    if paths(&crumbs("~/Hujjatlar/a/b", 100_000))
        != [s("Uy", "~"), s("Hujjatlar", "~/Hujjatlar"), s("a", "~/Hujjatlar/a"), s("b", "~/Hujjatlar/a/b")]
    {
        return Err("crumbs yöllari notöğri");
    }
    n += 1;
    if paths(&crumbs("~", 100_000)) != [s("Uy", "~")] || paths(&crumbs("/etc/x", 100_000)) != [s("/", "/"), s("etc", "/etc"), s("x", "/etc/x")] {
        return Err("crumbs (uy / ildiz) notöğri");
    }
    // tor en: boşi "…" ga qisqaradi, "…" yaşirilgan oxirgi papkaga olib boradi
    let px = 16;
    let w_b = gfx::text_width("b", px);
    let w_a = gfx::text_width("a", px);
    let narrow = gfx::text_width("…", px) + 2 * gfx::text_width(CRUMB_SEP, px) + w_a + w_b + 1;
    n += 1;
    if paths(&crumbs_px("~/Hujjatlar/a/b", narrow, px)) != [s("…", "~/Hujjatlar"), s("a", "~/Hujjatlar/a"), s("b", "~/Hujjatlar/a/b")] {
        return Err("crumbs tor enda '…' bilan qisqarmadi");
    }
    n += 1;
    if paths(&crumbs_px("~/Hujjatlar/a/b", 1, px)) != [s("…", "~/Hujjatlar/a"), s("b", "~/Hujjatlar/a/b")] {
        return Err("crumbs juda tor enda oxirgi bölakni saqlamadi");
    }
    Ok(n)
}

/// Fayllar oynasida qator bosilganda: papka — kiradi; fayl — mos ilovada oçadi.
fn files_activate(windows: &mut Vec<Window>, wi: usize, row: usize, opened: &mut usize) {
    let (path, kind) = {
        let w = &windows[wi];
        let Some((name, kind)) = w.rows.get(row) else { return };
        (path_join(&w.path, name), *kind)
    };
    if kind == FKind::Dir {
        load_dir(&mut windows[wi], &path);
        return;
    }
    open_file(windows, &path, *opened);
    *opened += 1;
}

/// Faylni öqib, turiga qarab mos oynada oçadi.
fn open_file(windows: &mut Vec<Window>, path: &str, n: usize) {
    let (sw, sh) = gfx::size();
    let u = body();
    let data = fs::read_all(path).unwrap_or_default();
    let name = path.rsplit('/').next().unwrap_or(path);
    let x = sw / 6 + (n * u * 2) % (sw / 3);
    let y = menubar_h() + u * 2 + (n * u) % (sh / 4);
    // Övozmi?
    if crate::audio::is_audio_ext(name) || crate::audio::format_name(&data).is_some() {
        let (w, h) = (u * 30, u * 16);
        let mut win = base(x.min(sw - w), y, w, h, Kind::Audio, alloc::format!("Övoz — {}", name), Vec::new());
        win.path = String::from(path);
        if let Some(clip) = crate::audio::decode(name, &data) {
            win.env = clip.envelope(u * 5);
            win.clip = Some(clip);
        } else {
            let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_uppercase()).unwrap_or_default();
            win.lines = alloc::vec![alloc::format!("{} formati hali qöllanmaydi", ext), String::from("Qöllanadi: WAV, AIFF, FLAC, MP3, OGG")];
        }
        windows.push(win);
        return;
    }
    // Videomi? (tur yoki konteyner sarlavhasidan)
    if crate::video::is_video_ext(name) || crate::video::format_name(&data).is_some() {
        let (w, h) = (u * 28, u * 22);
        let mut win = base(x.min(sw - w), y, w, h, Kind::Image, alloc::format!("Video — {}", name), Vec::new());
        win.path = String::from(path);
        if let Some(frames) = crate::video::decode_frames(&data).filter(|f| !f.is_empty()) {
            win.title = alloc::format!("Video — {} ({} kadr)", name, frames.len());
            win.frames = frames;
            win.frame_ms = crate::timer::uptime_ms();
            win.video = true;
            win.playing = true;
        } else if let Some(vi) = crate::video::info(&data) {
            // taniladi, ammo dekod qilinmaydi — metama'lumotni körsatamiz
            win.lines = alloc::vec![
                alloc::format!("{} video — {}", vi.container, vi.codec),
                alloc::format!("ölçam: {}x{}", vi.w, vi.h),
                alloc::format!("davomiylik: {}.{} s", vi.duration_ms / 1000, (vi.duration_ms % 1000) / 100),
                String::new(),
                String::from("Dekod qilinadi: MJPEG/AVI"),
                String::from("H.264/HEVC/VP9/AV1 — taniladi"),
            ];
        } else {
            win.lines = alloc::vec![String::from("Video oçib bölmadi")];
        }
        windows.push(win);
        return;
    }
    // Rasmmi? (tur yoki sarlavha baytidan)
    let is_img = FKind::of(name, false) == FKind::Image || crate::image::format_name(&data).is_some();
    if is_img {
        let (w, h) = (u * 28, u * 22);
        let mut win = base(x.min(sw - w), y, w, h, Kind::Image, String::new(), Vec::new());
        image_load(&mut win, path, &data);
        windows.push(win);
        return;
    }
    // HTML — brauzerda
    let low = name.to_ascii_lowercase();
    if low.ends_with(".html") || low.ends_with(".htm") {
        let (w, h) = (u * 40, u * 30);
        let mut win = base(x.min(sw - w), y, w, h, Kind::Browser, String::from("Zamin Brauzer"), Vec::new());
        web_go(&mut win, path, false);
        windows.push(win);
        return;
    }
    // ELF dastur?
    if data.starts_with(b"\x7fELF") {
        let (w, h) = (u * 24, u * 10);
        let mut win = base(x.min(sw - w), y, w, h, Kind::Info, alloc::format!("Dastur — {}", name), Vec::new());
        win.lines = alloc::vec![
            alloc::format!("{}", name),
            alloc::format!("ELF dasturi · {} bayt", data.len()),
            String::new(),
            String::from("Terminalda işga tuşiring: işlat " ) + name,
        ];
        windows.push(win);
        return;
    }
    // Matn sifatida oçamiz (muharrirda tahrirlanadi)
    let mut lines: Vec<String> = String::from_utf8_lossy(&data).lines().map(String::from).collect();
    let input = lines.pop().unwrap_or_default();
    let (w, h) = (u * 29, u * 20);
    lines.push(input);
    let mut win = base(x.min(sw - w), y, w, h, Kind::Editor, alloc::format!("Matn — {}", name), lines);
    win.path = String::from(path);
    editor_fix(&mut win);
    windows.push(win);
}

/// Rasm oynasiga faylni yuklaydi (oldingi/keyingi rasmga ötişda ham).
fn image_load(win: &mut Window, path: &str, data: &[u8]) {
    let name = path.rsplit('/').next().unwrap_or(path);
    win.path = String::from(path);
    win.title = alloc::format!("Rasm — {}", name);
    win.img = None;
    win.frames.clear();
    win.frame = 0;
    win.lines.clear();
    // Harakatli rasm (GIF/APNG)?
    if let Some(frames) = crate::image::decode_frames(name, data).filter(|f| f.len() > 1) {
        win.title = alloc::format!("Rasm — {} ({} kadr)", name, frames.len());
        win.frames = frames;
        win.frame_ms = crate::timer::uptime_ms();
    } else {
        win.img = crate::image::decode_file(name, data);
    }
    if win.img.is_none() && win.frames.is_empty() {
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_uppercase()).unwrap_or_default();
        win.lines = alloc::vec![
            alloc::format!("{} formati hali qöllanmaydi", ext),
            String::new(),
            String::from("Qöllanadi: PNG, APNG, JPEG, GIF, BMP, TGA,"),
            String::from("PCX, ICO, QOI, PNM, SVG, PDF, EPS, DXF, WMF"),
        ];
    }
}

/// "Rasmlar" ilovasi: ~/Rasmlar dagi birinçi rasm (yöq bölsa — namuna manzara).
fn open_pictures(windows: &mut Vec<Window>, n: usize) {
    let dir = String::from("~/Rasmlar");
    let first = image_siblings(&path_join(&dir, "_")).into_iter().next();
    match first {
        Some(p) => open_file(windows, &p, n),
        None => windows.push(new_window(Kind::Image, n)),
    }
}

/// Şu papkadagi rasmlar (video emas), alifbo tartibida.
fn image_siblings(path: &str) -> Vec<String> {
    let dir = match path.rsplit_once('/') {
        Some((d, _)) if !d.is_empty() => d,
        _ => "/",
    };
    let mut v: Vec<String> = fs::list(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !e.is_dir && !e.name.starts_with('.') && FKind::of(&e.name, false) == FKind::Image && !crate::video::is_video_ext(&e.name))
        .map(|e| path_join(dir, &e.name))
        .collect();
    v.sort();
    v
}

/// Oldingi (-1) yoki keyingi (+1) rasmga ötadi.
fn image_step(win: &mut Window, d: isize) {
    let sib = image_siblings(&win.path);
    if sib.len() < 2 {
        return;
    }
    let cur = sib.iter().position(|p| *p == win.path).unwrap_or(0) as isize;
    let n = sib.len() as isize;
    let next = &sib[((cur + d) % n + n) as usize % n as usize];
    let data = fs::read_all(next).unwrap_or_default();
    let next = next.clone();
    image_load(win, &next, &data);
}

/// Oynaga haqiqiy `/dasturlar/terminal` (EL0) jarayonini quvurlar bilan ulaydi.
/// Kiriş quvuri: GUI yozuvçi, bola öquvçi (stdin). Çiqiş quvuri: bola yozuvçi
/// (stdout/stderr), GUI öquvçi.
fn spawn_terminal(win: &mut Window) {
    let Ok(image) = fs::read_all("/dasturlar/terminal") else {
        win.lines.push(String::from("terminal dasturi topilmadi (/dasturlar/terminal)"));
        return;
    };
    let pin = pipe::create_raw();
    let pout = pipe::create_raw();
    pipe::add_ref(pin, true); // GUI — yozuvçi
    pipe::add_ref(pout, false); // GUI — öquvçi
    let opts = SpawnOptions {
        detached: true,
        parent: 0,
        stdio: [Handle::PipeRead(pin), Handle::PipeWrite(pout), Handle::PipeWrite(pout)],
        env: {
            // grafik terminal ANSI SGR ranglarini chizadi
            let mut env = task::default_env();
            env.push((String::from("TERM"), String::from("zamin-rang")));
            env
        },
        trusted: false, // grafik terminal: tizim buyruqlari (parol, tiklaş) ruxsatsiz
        cwd: task::default_cwd(),
        uid: accounts::current_uid(),
        jail: None,
        extra: None,
    };
    match task::spawn_user("terminal", &image, "", opts) {
        Ok(pid) => {
            win.pid = pid;
            win.pin = pin;
            win.pout = pout;
        }
        Err(_) => {
            pipe::release(pin, true);
            pipe::release(pout, false);
            win.lines.push(String::from("terminalni işga tuşirib bölmadi"));
        }
    }
}

/// Oyna quvurlarini va jarayonini yopadi.
fn close_terminal(win: &mut Window) {
    if win.pid != 0 {
        task::kill(win.pid);
        win.pid = 0;
    }
    if win.pin != NONE_PIPE {
        pipe::release(win.pin, true);
        win.pin = NONE_PIPE;
    }
    if win.pout != NONE_PIPE {
        pipe::release(win.pout, false);
        win.pout = NONE_PIPE;
    }
}

/// Bola jarayon çiqişini (bayt oqimi) oyna satrlariga qoşadi.
/// Terminal emulyatori (`termbuf::feed`): `\n`, `\r`, orqaga öçiriş, ANSI SGR ranglar, tozalaş.
fn feed(win: &mut Window, bytes: &[u8]) {
    if crate::termbuf::feed(&mut win.vt, &mut win.lines, &mut win.tattr, &mut win.cur, bytes) {
        win.tclear = 0;
    }
    // yangi çiqiş — pastga qaytamiz; tarix çegarasi (eskilar bitta drain bilan kesiladi)
    if !bytes.is_empty() {
        win.term_scroll = 0;
        win.tsel = None; // yangi çiqiş — tanlov tozalanadi
    }
    term_trim(win);
}

fn push_line(win: &mut Window) {
    crate::termbuf::end_line(&mut win.vt, &mut win.lines, &mut win.tattr, &mut win.cur);
}

/// Terminal joylaşuvi: (ustunlar soni, körinadigan vizual qatorlar soni).
fn term_geom(win: &Window) -> (usize, usize) {
    let px = small();
    let lh = gfx::line_height(px, Font::Mono).max(px + 3);
    let pad = body() * 3 / 4;
    let avail = win.h.saturating_sub(title_h() + pad * 2);
    let adv = gfx::mono_advance(px).max(1);
    // öng çetda aylantiriş çiziği va kursor uçun joy
    let cols = win.w.saturating_sub(pad * 2 + 6 + adv) / adv;
    (cols.max(1), (avail / lh).max(1))
}

/// Terminalning barça vizual qatorlari: tarix + joriy (tugamagan çiqiş + kiriş) qator.
fn term_text(win: &Window) -> (String, Vec<(usize, usize, usize)>) {
    let (cols, _) = term_geom(win);
    let full = alloc::format!("{}{}", String::from_utf8_lossy(&win.cur), win.input);
    let mut rows = crate::termbuf::wrap_lines(&win.lines, cols);
    let mut tmp = Vec::new();
    crate::termbuf::wrap_line(&full, cols, &mut tmp);
    let li = win.lines.len();
    rows.extend(tmp.into_iter().map(|(a, b)| (li, a, b)));
    (full, rows)
}

/// Terminalni `d` vizual qatorga aylantiradi (musbat — yuqoriga, tarixga).
fn term_scroll_by(win: &mut Window, d: isize) {
    let (_, vis) = term_geom(win);
    let rows = term_text(win).1;
    let max = term_first(win, &rows, vis).1 as isize;
    win.term_scroll = (win.term_scroll.min(max as usize) as isize + d).clamp(0, max) as usize;
}

/// Terminal matnini (tarix + joriy qator) va vizual qatorlarni `f` ga beradi.
fn term_with<R>(win: &Window, f: impl FnOnce(&[&str], &[(usize, usize, usize)]) -> R) -> R {
    let (full, rows) = term_text(win);
    let mut src: Vec<&str> = win.lines.iter().map(|l| l.as_str()).collect();
    src.push(&full);
    f(&src, &rows)
}

/// Terminal matn sohasining yuqori çetı va vizual qator balandligi.
fn term_text_top(win: &Window) -> (usize, usize) {
    let px = small();
    (win.y + title_h() + body() * 3 / 4, gfx::line_height(px, Font::Mono).max(px + 3))
}

/// Ekran nuqtasi → manba örni (matn sohasidan taşqarisi çekka qatorga keltiriladi).
fn term_pos_at(win: &Window, cx: usize, cy: usize) -> crate::termbuf::Pos {
    let (_, vis) = term_geom(win);
    let (ty0, lh) = term_text_top(win);
    let adv = gfx::mono_advance(small()).max(1);
    let tx = win.x + body() * 3 / 4;
    term_with(win, |src, rows| {
        let first = term_first(win, rows, vis).0;
        let k = if cy < ty0 { 0 } else { ((cy - ty0) / lh).min(vis.saturating_sub(1)) };
        let col = (cx.saturating_sub(tx) + adv / 2) / adv;
        crate::termbuf::vis_to_src(src, rows, first + k, col)
    })
}

/// Terminalda siçqon sudralmoqda (matn tanlaş).
static TERM_DRAG: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Terminal matn sohasini bosiş: tanlaş boşlanadi; ikki marta bosiş — sözni tanlaydi.
fn term_click(w: &mut Window, cx: usize, cy: usize) -> bool {
    let (ty0, _) = term_text_top(w);
    if cy < ty0 || cy >= w.y + w.h || cx < w.x || cx >= w.x + w.w {
        return false;
    }
    let p = term_pos_at(w, cx, cy);
    let now = crate::timer::uptime_ms();
    let key = p.0.wrapping_mul(1 << 20) ^ p.1;
    let near = w.lclick.1 == key || w.tsel.is_some_and(|(a, b)| a.0 == p.0 && a.0 == b.0 && (a.1.min(b.1)..=a.1.max(b.1)).contains(&p.1));
    if near && now.saturating_sub(w.lclick.0) < 500 {
        // ikki marta bosiş — söz
        let (x, y) = term_with(w, |src, _| crate::termbuf::word_at(src.get(p.0).copied().unwrap_or(""), p.1));
        w.tsel = (x < y).then_some(((p.0, x), (p.0, y)));
        w.lclick = (0, usize::MAX);
        TERM_DRAG.store(false, Ordering::Relaxed);
    } else {
        w.tsel = Some((p, p));
        w.lclick = (now, key);
        TERM_DRAG.store(true, Ordering::Relaxed);
    }
    true
}

/// Sudraş: uç siljiydi, langar joyida qoladi; çekkadan taşqarida — tarix aylanadi.
fn term_drag(w: &mut Window, cx: usize, cy: usize) {
    let (ty0, lh) = term_text_top(w);
    let (_, vis) = term_geom(w);
    if cy < ty0 {
        term_scroll_by(w, 1);
    } else if cy >= ty0 + vis * lh {
        term_scroll_by(w, -1);
    }
    let p = term_pos_at(w, cx, cy);
    let a = w.tsel.map_or(p, |(a, _)| a);
    w.tsel = Some((a, p));
}

/// Tanlangan matn (böş bölmasa).
fn term_sel_text(w: &Window) -> Option<String> {
    let (a, b) = w.tsel.filter(|&(a, b)| a != b)?;
    Some(term_with(w, |src, _| crate::termbuf::range_text(src, a, b)))
}

/// Tanlovni almaşuv buferiga oladi.
fn term_copy(w: &mut Window) {
    match term_sel_text(w) {
        Some(t) => {
            crate::clip::set(&t);
            notify("Nusxa olindi", &alloc::format!("{} belgi — terminaldan", t.chars().count()), 0x2f88ff);
        }
        None => notify("Terminal", "Avval matnni siçqon bilan tanlang", 0xff9f0a),
    }
}

/// Enter: terilgan qatorni bola stdin iga yuboradi; ekranda özimiz aks ettiramiz.
fn term_enter(w: &mut Window) {
    let line = core::mem::take(&mut w.input);
    crate::termbuf::push_plain(&mut w.vt, &mut w.cur, line.as_bytes());
    push_line(w);
    if w.pin != NONE_PIPE {
        let mut data = line.into_bytes();
        data.push(b'\n');
        let _ = pipe::try_write(w.pin, &data);
    }
    term_trim(w);
}

/// Joylaşda bir qatorga eng köp qabul qilinadigan bayt.
const TERM_PASTE_MAX: usize = 1024;

/// Bufer matnini xuddi terilgandek yuboradi: `\n` (va `\r\n`) → `\r`, yaʼni Enter.
fn term_paste(w: &mut Window) {
    let t = crate::clip::get();
    if t.is_empty() {
        notify("Terminal", "Almaşuv buferi böş", 0xff9f0a);
        return;
    }
    w.tsel = None;
    w.term_scroll = 0;
    for ch in t.replace("\r\n", "\n").chars().map(|c| if c == '\n' { '\r' } else { c }) {
        match ch {
            '\r' => term_enter(w),
            '\t' => w.input.push(' '),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {}
            c if w.input.len() + c.len_utf8() <= TERM_PASTE_MAX => w.input.push(c),
            _ => {}
        }
    }
}

/// Terminal oynalaridan çiqişni öqib, satrlarga qoşadi. Bola tugasa — qaytadan işga tuşiradi.
/// Biror narsa özgargan bölsa `true`.
fn pump(windows: &mut [Window]) -> bool {
    let mut changed = false;
    for win in windows.iter_mut() {
        if win.kind != Kind::Terminal || win.pout == NONE_PIPE {
            continue;
        }
        loop {
            match pipe::try_read(win.pout, 4096) {
                Some(data) if !data.is_empty() => {
                    feed(win, &data);
                    changed = true;
                }
                Some(_) => break, // hozirça maʼlumot yöq
                None => {
                    // bola tugadi (stdout yopildi) — yangi terminal oçamiz
                    close_terminal(win);
                    push_line(win);
                    win.vt = crate::termbuf::Vt::default();
                    win.cur.extend_from_slice("[terminal tugadi — qaytadan oçildi]".as_bytes());
                    push_line(win);
                    term_trim(win);
                    spawn_terminal(win);
                    changed = true;
                    break;
                }
            }
        }
    }
    changed
}

pub extern "C" fn run(_: usize) {
    let (_sw, sh) = gfx::size();
    set_metrics(sh); // ekran ölçamiga moslaşamiz
    // Birinçi sozlaş serial konsulda ketayotgan bölsa — tugaşini kutamiz. Grafik
    // klaviatura (VNC: virtio-input yoki USB HID) bosişlari seriya kirişiga uzatiladi,
    // ekranda konsolning oxirgi qatorlari körinadi — sozlaşni VNC dan ham tugatiş mumkin.
    let mut ws = WaitState { cx: _sw / 2, cy: sh / 2, shift: false, clicks: 0, log_len: usize::MAX, dirty: true };
    while accounts::all().is_empty() {
        wait_screen(&mut ws);
        task::sleep_ms(40);
    }
    // Hali kirilmagan bölsa — grafik parol ekrani
    if accounts::current().is_none() {
        login_screen(false);
    }
    desktop();
}

struct WaitState {
    cx: usize,
    cy: usize,
    shift: bool,
    clicks: usize,
    log_len: usize,
    dirty: bool,
}

/// Birinçi sozlaş kutilayotganda körinadigan ekran: konsol oynasi + kursor.
fn wait_screen(st: &mut WaitState) {
    let (w, h) = gfx::size();
    for e in input::poll() {
        match (e.typ, e.code) {
            (input::EV_ABS, input::ABS_X) => st.cx = (e.value as usize * w) / 32768,
            (input::EV_ABS, input::ABS_Y) => st.cy = (e.value as usize * h) / 32768,
            (input::EV_KEY, input::BTN_LEFT) if e.value == 1 => {
                st.clicks += 1;
                if st.clicks == 1 {
                    crate::println!("  [kiriş] siçqonça bosişi qabul qilindi ({}, {})", st.cx, st.cy);
                }
            }
            (input::EV_KEY, 42) | (input::EV_KEY, 54) => st.shift = e.value != 0,
            (input::EV_KEY, 28) | (input::EV_KEY, 96) if e.value == 1 => crate::uart::inject(b"\r"),
            (input::EV_KEY, 14) if e.value == 1 => crate::uart::inject(&[0x7f]),
            (input::EV_KEY, code) if e.value == 1 => {
                if let Some(c) = keycode_char(code, st.shift) {
                    let mut b = [0u8; 4];
                    crate::uart::inject(c.encode_utf8(&mut b).as_bytes());
                }
            }
            _ => {}
        }
        st.dirty = true;
    }
    let log = crate::klog::snapshot();
    if !st.dirty && log.len() == st.log_len {
        return;
    }
    st.dirty = false;
    st.log_len = log.len();
    let u = body();
    gradient(DESK_TOP, DESK_BOT);
    gfx::draw_text_centered(w / 2, u * 2, "Zamin OS", OQ, u * 2);
    gfx::draw_text_centered(w / 2, u * 5, "Birinçi sozlaş · Первая настройка · First-time setup", KULRANG, u);
    // Konsol oynasi: oxirgi qatorlar
    let (px, py) = (u * 3, u * 7);
    let (pw, ph) = (w.saturating_sub(u * 6), h.saturating_sub(u * 9));
    gfx::fill_rect(px, py, pw, ph, 0x0010_141c);
    let text = core::str::from_utf8(&log).unwrap_or("");
    let line_h = u * 3 / 2;
    let rows = (ph.saturating_sub(u)) / line_h.max(1);
    let lines: Vec<&str> = text.split('\n').collect();
    let start = lines.len().saturating_sub(rows);
    for (i, l) in lines[start..].iter().enumerate() {
        let l: String = l.chars().filter(|c| !c.is_control()).take(pw / (u / 2).max(1)).collect();
        gfx::draw_text(px + u, py + u / 2 + i * line_h, &l, OQ, u);
    }
    if input::present() {
        cursor(st.cx, st.cy);
    }
    gfx::flush();
}

/// Kiriş ekrani geometriyasi: karta va içki elementlar.
struct LoginGeom {
    cx: usize,
    cy: usize,
    cw: usize,
    ch: usize,
    avatar: usize, // markaz y
    rows_y: usize,
    row_h: usize,
    field_x: usize,
    field_y: usize,
    field_w: usize,
    field_h: usize,
    btn_x: usize,
    btn_y: usize,
    btn_w: usize,
    btn_h: usize,
}

fn login_geom(multi: bool) -> LoginGeom {
    let (sw, sh) = gfx::size();
    let u = body();
    let cw = (sw / 3).clamp(u * 20, u * 32);
    let ch = if multi { u * 20 } else { u * 17 };
    let cx = (sw - cw) / 2;
    let cy = (sh - ch) / 2;
    let field_w = cw - u * 5;
    let field_h = u * 2;
    let btn_w = cw * 2 / 5;
    let btn_h = u * 2;
    LoginGeom {
        cx, cy, cw, ch,
        avatar: cy + u * 4,
        rows_y: cy + u * 9,
        row_h: u * 2,
        field_x: cx + (cw - field_w) / 2,
        field_y: cy + ch - u * 6,
        field_w, field_h,
        btn_x: cx + (cw - btn_w) / 2,
        btn_y: cy + ch - u * 5 / 2,
        btn_w, btn_h,
    }
}

/// Grafik kiriş ekrani: foydalanuvçini tanlab, parol kiritadi. `lock` — ekran qulfi
/// (Zamin paneli → Qulflaş): faqat joriy foydalanuvçi, parol tekşiriladi, sessiya saqlanadi.
fn login_screen(lock: bool) {
    let (sw, sh) = gfx::size();
    let accts = match accounts::current() {
        Some(a) if lock => alloc::vec![a],
        _ => accounts::all(),
    };
    let multi = accts.len() > 1;
    let mut sel = 0usize;
    let mut pass = String::new();
    let mut err = false;
    let mut shift = false;
    let mut cx = sw / 2;
    let mut cy = sh / 2;
    // Qulf ekrani foni: ish stoli rasmi, bir marta xiralashtirilgan
    let wsel = sel_wall();
    let photo = if wsel == 0 || wsel == WALL_CUSTOM { crate::image::decode(crate::wallpaper::JPG) } else { None };
    let base_bg = build_wallpaper(wsel, sw, sh, &photo);
    let bg = base_bg.map(|mut im| {
        for p in im.px.iter_mut() {
            let (r, g, b) = ((*p >> 16) & 0xff, (*p >> 8) & 0xff, *p & 0xff);
            *p = ((r * 9 / 20) << 16) | ((g * 9 / 20) << 8) | (b * 10 / 20);
        }
        im
    });

    loop {
        let g = login_geom(multi);
        let mut submit = false;
        for e in input::poll() {
            match (e.typ, e.code) {
                (input::EV_ABS, input::ABS_X) => cx = (e.value as usize * sw) / 32768,
                (input::EV_ABS, input::ABS_Y) => cy = (e.value as usize * sh) / 32768,
                (input::EV_KEY, input::BTN_LEFT) if e.value == 1 => {
                    if cx >= g.btn_x && cx < g.btn_x + g.btn_w && cy >= g.btn_y && cy < g.btn_y + g.btn_h {
                        submit = true;
                    }
                    if multi {
                        for i in 0..accts.len() {
                            let ry = g.rows_y + i * g.row_h;
                            if cy >= ry && cy < ry + g.row_h && cx >= g.cx + body() && cx < g.cx + g.cw - body() {
                                sel = i;
                                err = false;
                            }
                        }
                    }
                }
                (input::EV_KEY, 42) | (input::EV_KEY, 54) => shift = e.value != 0,
                (input::EV_KEY, 28) if e.value == 1 => submit = true,
                (input::EV_KEY, 14) if e.value == 1 => {
                    pass.pop();
                    err = false;
                }
                (input::EV_KEY, code) if e.value == 1 => {
                    if let Some(c) = keycode_char(code, shift) {
                        if pass.len() < 64 {
                            pass.push(c);
                            err = false;
                        }
                    }
                }
                _ => {}
            }
        }

        if submit && !pass.is_empty() {
            let acct = &accts[sel];
            if lock && accounts::verify(acct, &pass) {
                accounts::forget(core::mem::take(&mut pass));
                return;
            } else if lock {
                err = true;
                accounts::forget(core::mem::take(&mut pass));
                draw_login(&accts, sel, 0, err, cx, cy, &bg);
                gfx::flush();
                task::sleep_ms(500);
            } else if let Some(key) = accounts::unlock(acct, &pass) {
                accounts::forget(core::mem::take(&mut pass));
                crate::setup::apply_login(acct, key);
                return;
            } else {
                err = true;
                accounts::forget(core::mem::take(&mut pass));
                draw_login(&accts, sel, 0, err, cx, cy, &bg);
                gfx::flush();
                task::sleep_ms(500);
            }
        }

        draw_login(&accts, sel, pass.len(), err, cx, cy, &bg);
        gfx::flush();
        task::sleep_ms(16);
    }
}

fn draw_login(
    accts: &[accounts::Account],
    sel: usize,
    dots: usize,
    err: bool,
    cx: usize,
    cy: usize,
    bg: &Option<crate::image::Image>,
) {
    let (sw, sh) = gfx::size();
    let u = body();
    let multi = accts.len() > 1;
    let g = login_geom(multi);
    if let Some(img) = bg {
        gfx::blit_scaled(0, 0, sw, sh, img.w, img.h, &img.px);
    } else {
        gradient(DESK_TOP, DESK_BOT);
    }
    // Katta soat va sana (qulf ekrani)
    let t = time::now();
    let big = (u * 4).min(g.cy / 2);
    gfx::draw_text_centered(sw / 2, g.cy.saturating_sub(big + u * 3), &alloc::format!("{:02}:{:02}", t.hour, t.minute), OQ, big);
    let full = ["Duşanba", "Seşanba", "Çorşanba", "Payşanba", "Juma", "Şanba", "Yakşanba"][weekday_index(t.year, t.month, t.day)];
    gfx::draw_text_centered(sw / 2, g.cy.saturating_sub(u * 5 / 2), &alloc::format!("{}, {}-{}", full, t.day, month_name(t.month)), 0xdbe3ee, small() * 6 / 5);

    // Karta (soya + shishasimon panel)
    gfx::shadow(g.cx, g.cy, g.cw, g.ch, radius() * 2, 12);
    fill_round_rect_a(g.cx, g.cy, g.cw, g.ch, radius() * 2, 0x0f1622, 200);
    gfx::round_outline(g.cx, g.cy, g.cw, g.ch, radius() * 2, 1, 0x3a4a66);

    // Avatar (doira + bosh harf)
    let acct = &accts[sel];
    let ar = u * 2;
    gfx::fill_circle(sw / 2, g.avatar, ar + 2, 0x58e06a);
    gfx::fill_circle(sw / 2, g.avatar, ar, 0x1f8a46);
    let initial = acct.full_name.chars().next().unwrap_or('Z').to_uppercase().collect::<String>();
    gfx::draw_text_centered(sw / 2, g.avatar - ar * 2 / 3, &initial, OQ, ar * 4 / 3);
    gfx::draw_text_centered(sw / 2, g.avatar + ar + u / 2, &acct.full_name, OQ, u);
    gfx::draw_text_centered(sw / 2, g.avatar + ar + u * 3 / 2 + u / 4, &alloc::format!("@{}", acct.username), KULRANG, small());

    if multi {
        for (i, a) in accts.iter().enumerate() {
            let ry = g.rows_y + i * g.row_h;
            let active = i == sel;
            fill_round_rect(g.cx + u, ry, g.cw - u * 2, g.row_h - u / 4, g.row_h / 4, if active { 0x1f8a46 } else { 0x263650 });
            gfx::draw_text(g.cx + u * 2, ry + (g.row_h.saturating_sub(small())) / 2, &a.username, OQ, small());
        }
    } else {
        // Parol maydoni
        let edge = if err { QIZIL } else { 0x4a5d80 };
        fill_round_rect_a(g.field_x, g.field_y, g.field_w, g.field_h, g.field_h / 2, 0x0a0f18, 210);
        gfx::round_outline(g.field_x, g.field_y, g.field_w, g.field_h, g.field_h / 2, 2, edge);
        let dotr = (u / 4).max(3);
        let step = dotr * 3;
        let maxn = (g.field_w - u) / step;
        for i in 0..dots.min(maxn) {
            gfx::fill_circle(g.field_x + u + i * step + dotr, g.field_y + g.field_h / 2, dotr, OQ);
        }
        if dots == 0 {
            gfx::draw_text(g.field_x + u, g.field_y + (g.field_h.saturating_sub(small())) / 2, "parol…", KULRANG, small());
        }
    }

    if err {
        gfx::draw_text_centered(sw / 2, g.btn_y - u * 3 / 2, "Parol xato — qayta urining", QIZIL, small());
    }

    // "Kiriş" tugmasi (yashil + chevron)
    fill_round_rect(g.btn_x, g.btn_y, g.btn_w, g.btn_h, g.btn_h / 2, 0x2fbf5f);
    let lw = gfx::text_width("Kiriş", small());
    let lx = g.btn_x + (g.btn_w.saturating_sub(lw + u)) / 2;
    gfx::draw_text(lx, g.btn_y + (g.btn_h.saturating_sub(small())) / 2, "Kiriş", 0x06230f, small());
    let (ax, ay) = ((lx + lw + u / 2) as f32, (g.btn_y + g.btn_h / 2) as f32);
    let q = u as f32 / 4.0;
    gfx::fill_poly(&[(ax, ay - q * 1.3), (ax + q * 1.3, ay), (ax, ay + q * 1.3)], 0x06230f);

    cursor(cx, cy);
}

/// Silliq siçqon kursori — mac uslubidagi koʻrsatkich (oq, qora chegara).
fn cursor(cx: usize, cy: usize) {
    let f = (body() as f32 * 1.3 / 16.0).max(1.0); // masştab (16-birlik shakl)
    // Standart ko'rsatkich köpburçagi (uç nuqtasi — (0,0))
    const ARROW: [(f32, f32); 7] = [
        (0.0, 0.0),
        (0.0, 12.8),
        (3.3, 9.8),
        (5.3, 14.6),
        (7.1, 13.8),
        (5.1, 9.2),
        (8.6, 9.2),
    ];
    let (ox, oy) = (cx as f32, cy as f32);
    let outer: Vec<(f32, f32)> = ARROW.iter().map(|&(x, y)| (ox + x * f, oy + y * f)).collect();
    // Markaz (ichki oq uçun kiçraytiramiz)
    let cxm = outer.iter().map(|p| p.0).sum::<f32>() / 7.0;
    let cym = outer.iter().map(|p| p.1).sum::<f32>() / 7.0;
    let inner: Vec<(f32, f32)> =
        outer.iter().map(|&(x, y)| (cxm + (x - cxm) * 0.78, cym + (y - cym) * 0.78)).collect();
    gfx::fill_poly(&outer, QORA); // chegara
    gfx::fill_poly(&inner, OQ); // ichi
}

fn desktop() {
    let (sw, sh) = gfx::size();
    // Ish stoli foni (JPEG, ichki dekoder bilan bir marta dekodlanadi)
    let photo = crate::image::decode(crate::wallpaper::JPG);
    *PHOTO_THUMB.lock() = photo.as_ref().map(|p| make_thumb(p, 192));
    let mut cur_wall = sel_wall();
    let mut cur_path = crate::config::UI_WALL_PATH.lock().clone();
    let mut wp = build_wallpaper(cur_wall, sw, sh, &photo);
    let mut windows: Vec<Window> = Vec::new();
    let mut cx = sw / 2;
    let mut cy = sh / 2;
    let mut hover_at = (usize::MAX, usize::MAX); // :hover oxirgi tekşirilgan kursor joyi
    let mut pressed = false;
    let mut drag: Option<(usize, usize)> = None; // (oyna indeksi, offset)
    let mut shift = false;
    let mut opened = 0;
    let mut last_sec = time::now().second;
    let mut desk = Desk {
        menu: None,
        cal_off: 0,
        clip: None,
        playing: false,
        pos: 0,
        t: 0,
        cpu: task::cpu_load(),
        icons: home_icons(),
        sel: None,
        last_click: (0, usize::MAX),
        anim: None,
        switcher: None,
        toasts: Vec::new(),
        history: Vec::new(),
        notif_open: false,
        quick: None,
        search: None,
        ctx: None,
        fclip: None,
        snap: None,
        fdrag: None,
        flash: 0,
        drag_start: (0, 0),
    };
    TRASH_N.store(usize::MAX, Ordering::Relaxed); // yangi foydalanuvçi — qayta hisoblanadi
    CPU_HIST.lock().clear();
    let mut alt = false;
    let mut ctrl = false; // Ctrl (29 — çap, 97 — öng)
    {
        let name = accounts::current().map(|a| if a.full_name.is_empty() { a.username } else { a.full_name }).unwrap_or_default();
        notify("Xuş kelibsiz!", &alloc::format!("{} · Zamin OS {}", name, env!("CARGO_PKG_VERSION")), 0x2fbf5f);
    }
    let mut last_play_draw = 0u64;

    draw(&windows, cx, cy, &wp, &desk);
    gfx::flush();

    loop {
        let mut changed = false;
        // Soat oynasi oçiq bölsa — har soniyada yangilaymiz
        let sec = time::now().second;
        if sec != last_sec {
            last_sec = sec;
            // menyu soati, CPU halqasi va soat oynasi — har soniyada
            desk.cpu = task::cpu_load();
            {
                let mut h = CPU_HIST.lock();
                h.push(desk.cpu);
                if h.len() > 60 {
                    h.remove(0);
                }
            }
            if sec % 5 == 0 {
                desk.icons = home_icons();
            }
            changed = true;
        }
        // Fon rasmi özgargan bölsa — yangisini yasaymiz
        let want = sel_wall();
        let want_path = crate::config::UI_WALL_PATH.lock().clone();
        if want != cur_wall || (want == WALL_CUSTOM && want_path != cur_path) {
            cur_wall = want;
            cur_path = want_path;
            wp = build_wallpaper(want, sw, sh, &photo);
            changed = true;
        }
        // Bildirişnomalar navbati → ekran va tarix
        {
            let mut q = NOTIFY_Q.lock();
            for (t, b, c) in q.drain(..) {
                let tm = time::now();
                desk.history.push((t.clone(), b.clone(), c, alloc::format!("{:02}:{:02}", tm.hour, tm.minute)));
                if desk.history.len() > 20 {
                    desk.history.remove(0);
                }
                desk.toasts.push(Toast { title: t, body: b, color: c, t0: crate::timer::uptime_ms() });
                if desk.toasts.len() > 3 {
                    desk.toasts.remove(0);
                }
                changed = true;
            }
        }
        if !desk.toasts.is_empty() {
            let now = crate::timer::uptime_ms();
            let before = desk.toasts.len();
            desk.toasts.retain(|t| now.saturating_sub(t.t0) < TOAST_MS);
            let sliding = desk.toasts.iter().any(|t| {
                let a = now.saturating_sub(t.t0);
                a < SLIDE_MS || a > TOAST_MS - SLIDE_MS
            });
            if sliding || before != desk.toasts.len() {
                changed = true;
            }
        }
        // Animatsiya
        if let Some(a) = desk.anim {
            if crate::timer::uptime_ms().saturating_sub(a.t0) >= a.dur {
                if let Some(w) = windows.iter_mut().find(|w| w.id == a.reveal) {
                    w.hidden = false;
                }
                desk.anim = None;
            }
            changed = true;
        }
        // Vidjet pleeri
        if desk.playing {
            let now = crate::timer::uptime_ms();
            let dt = now.wrapping_sub(desk.t) as u32;
            desk.t = now;
            desk.pos = desk.pos.saturating_add(dt);
            let dur = desk.clip.as_ref().map(|c| c.duration_ms()).unwrap_or(0);
            if desk.pos >= dur {
                desk.pos = dur;
                desk.playing = false;
                changed = true;
            }
            if now.wrapping_sub(last_play_draw) >= 200 {
                last_play_draw = now;
                changed = true;
            }
        }
        // Harakatli rasm (GIF) kadrlarini vaqtiga qarab almaştiramiz
        let now_ms = crate::timer::uptime_ms();
        for win in windows.iter_mut() {
            if win.frames.len() > 1 && (!win.video || win.playing) {
                let delay = win.frames[win.frame.min(win.frames.len() - 1)].1.max(20) as u64;
                if now_ms.wrapping_sub(win.frame_ms) >= delay {
                    win.frame = (win.frame + 1) % win.frames.len(); // video ham takrorlanadi
                    win.frame_ms = now_ms;
                    changed = true;
                }
            }
            // Övoz ijrosi bosh (playhead) vaqtga qarab oldinga suriladi
            if win.playing && !win.video {
                if let Some(dur) = win.clip.as_ref().map(|c| c.duration_ms()) {
                    let dt = now_ms.wrapping_sub(win.play_t) as u32;
                    win.play_t = now_ms;
                    win.play_pos = win.play_pos.saturating_add(dt);
                    if win.play_pos >= dur {
                        win.play_pos = dur;
                        win.playing = false;
                        audio_sync(win);
                    }
                    changed = true;
                }
            }
        }
        for e in input::poll() {
            // Zamin paneli oçiq: klaviatura unga tegişli
            if e.typ == input::EV_KEY && e.code != input::BTN_LEFT && e.code != BTN_RIGHT && desk.quick.is_some() {
                match e.code {
                    42 | 54 => shift = e.value != 0,
                    56 => alt = e.value != 0,
                    29 | 97 => ctrl = e.value != 0,
                    100 => ALTGR.store(e.value != 0, Ordering::Relaxed),
                    _ if e.value == 0 => {}
                    code => quick_key(&mut desk, &mut windows, code, shift, &mut opened),
                }
                changed = true;
                continue;
            }
            // Qidiruv oçiq: klaviatura unga tegişli
            if e.typ == input::EV_KEY && e.code != input::BTN_LEFT && desk.search.is_some() {
                match e.code {
                    42 | 54 => shift = e.value != 0,
                    56 => alt = e.value != 0,
                    29 | 97 => ctrl = e.value != 0,
                    100 => ALTGR.store(e.value != 0, Ordering::Relaxed),
                    _ if e.value == 0 => {}
                    _ if ctrl => {} // Ctrl+harf qidiruvga belgi bölib tuşmaydi
                    1 => desk.search = None,
                    57 if alt => desk.search = None,
                    103 => {
                        let s = desk.search.as_mut().unwrap();
                        s.sel = s.sel.saturating_sub(1);
                    }
                    108 => {
                        let s = desk.search.as_mut().unwrap();
                        if s.sel + 1 < s.res.len() {
                            s.sel += 1;
                        }
                    }
                    28 => {
                        let s = desk.search.take().unwrap();
                        if let Some((_, _, a)) = s.res.get(s.sel).cloned() {
                            search_exec(a, &mut windows, &mut opened);
                        }
                    }
                    14 => {
                        let s = desk.search.as_mut().unwrap();
                        s.q.pop();
                        s.res = search_results(&s.q);
                        s.sel = 0;
                    }
                    code => {
                        if let Some(c) = keycode_char(code, shift) {
                            let s = desk.search.as_mut().unwrap();
                            if s.q.len() < 40 {
                                s.q.push(c);
                                s.res = search_results(&s.q);
                                s.sel = 0;
                            }
                        }
                    }
                }
                changed = true;
                continue;
            }
            match (e.typ, e.code) {
                (input::EV_ABS, input::ABS_X) => {
                    cx = (e.value as usize * sw) / 32768;
                    changed = true;
                }
                (input::EV_ABS, input::ABS_Y) => {
                    cy = (e.value as usize * sh) / 32768;
                    changed = true;
                }
                (input::EV_KEY, input::BTN_LEFT) => {
                    if e.value == 1 {
                        pressed = true;
                        // Davom etayotgan animatsiyani yakunlaymiz (oyna yashirin qolmasin)
                        if let Some(a) = desk.anim.take() {
                            if let Some(w) = windows.iter_mut().find(|w| w.id == a.reveal) {
                                w.hidden = false;
                            }
                        }
                        if !ctx_click(&mut desk, &mut windows, cx, cy, &mut opened)
                            && !search_click(&mut desk, &mut windows, cx, cy, &mut opened)
                            && !quick_click(&mut desk, &mut windows, cx, cy, &mut opened)
                            && !notif_click(&mut desk, cx, cy)
                            && !menu_click(&mut desk, &mut windows, cx, cy, &mut opened)
                            && !handle_click(&mut windows, cx, cy, sh, &mut drag, &mut opened, &mut desk.anim)
                            && !widget_click(&mut desk, sw, cx, cy)
                        {
                            desk_icon_click(&mut desk, &mut windows, cx, cy, &mut opened);
                        }
                        desk.drag_start = (cx, cy);
                    } else {
                        pressed = false;
                        if let Some(d) = desk.fdrag.take() {
                            drop_file(&mut windows, &mut desk, d, cx, cy, shift);
                        }
                        *FDRAG_PENDING.lock() = None;
                        ED_DRAG.store(false, Ordering::Relaxed);
                        let qd = QUICK_DRAG.swap(false, Ordering::Relaxed);
                        if VOL_DRAG.swap(false, Ordering::Relaxed) | qd {
                            let _ = crate::config::save_current();
                        }
                        if qd {
                            crate::println!("  [panel] övoz balandligi: {}%", crate::audio::sound::volume());
                        }
                        TERM_DRAG.store(false, Ordering::Relaxed);
                        for w in windows.iter_mut() {
                            w.pen = None;
                        }
                        if let (Some((idx, off)), Some(r)) = (drag, desk.snap.take()) {
                            if off != RESIZE && idx < windows.len() {
                                let w = &mut windows[idx];
                                let from = (w.x, w.y, w.w, w.h);
                                if w.saved.is_none() {
                                    w.saved = Some(from);
                                }
                                (w.x, w.y, w.w, w.h) = r;
                                w.hidden = true;
                                desk.anim = Some(Anim { from, to: r, t0: crate::timer::uptime_ms(), dur: ANIM_MS, reveal: w.id });
                            }
                        }
                        desk.snap = None;
                        drag = None;
                    }
                    changed = true;
                }
                (input::EV_KEY, BTN_RIGHT) => {
                    if e.value == 1 {
                        desk.menu = None;
                        desk.notif_open = false;
                        desk.quick = None;
                        desk.ctx = build_ctx(&windows, &desk, cx, cy);
                        changed = true;
                    }
                }
                (input::EV_KEY, 42) | (input::EV_KEY, 54) => shift = e.value != 0,
                (input::EV_KEY, 29) | (input::EV_KEY, 97) => ctrl = e.value != 0,
                (input::EV_KEY, 100) => ALTGR.store(e.value != 0, Ordering::Relaxed),
                (input::EV_KEY, 56) => {
                    alt = e.value != 0;
                    if !alt {
                        // Alt qoʻyib yuborildi — tanlangan oyna faollaşadi
                        if let Some(sel) = desk.switcher.take() {
                            let list = switcher_list(&windows);
                            if let Some(&wi) = list.get(sel % list.len().max(1)) {
                                activate_window(&mut windows, wi, &mut desk.anim);
                            }
                            changed = true;
                        }
                    }
                }
                (input::EV_KEY, 57) if e.value == 1 && alt => {
                    open_search(&mut desk); // Alt+Space — tezkor qidiruv
                    changed = true;
                }
                (input::EV_KEY, 16) if e.value == 1 && alt => {
                    // Alt+Q — Zamin paneli (tezkor sozlamalar), fokus birinçi elementda
                    quick_open(&mut desk);
                    if let Some(q) = desk.quick.as_mut() {
                        q.focus = Some(0);
                    }
                    changed = true;
                }
                (input::EV_KEY, 15) if e.value == 1 && alt => {
                    let n = windows.len().min(10);
                    if n > 0 {
                        let cur = desk.switcher.unwrap_or(0);
                        desk.switcher = Some(if shift { (cur + n - 1) % n } else { (cur + 1) % n });
                        changed = true;
                    }
                }
                (input::EV_KEY, 17) | (input::EV_KEY, 50) | (input::EV_KEY, 33) if e.value == 1 && alt => {
                    // Alt+W — yopiş, Alt+M — yashiriş, Alt+F — kattalaştiriş
                    if let Some(i) = windows.iter().rposition(|w| !w.hidden) {
                        match e.code {
                            33 if windows[i].kind == Kind::Files && i + 1 == windows.len() => {
                                // Alt+F — Fayllarda tezkor filtr (oçiq bölsa — yopiladi)
                                let w = &mut windows[i];
                                w.ffilter = if w.ffilter.is_some() { None } else { Some(String::new()) };
                                files_apply_filter(w);
                                w.fsel = None;
                            }
                            17 if windows[i].kind == Kind::Browser && !windows[i].web_tabs.is_empty() => {
                                tab_close(&mut windows[i]); // Alt+W — faol tabni yopiş
                            }
                            17 => {
                                let mut w = windows.remove(i);
                                close_terminal(&mut w);
                            }
                            50 => minimize_window(&mut windows, i, &mut desk.anim),
                            _ => zoom_window(&mut windows, i, &mut desk.anim),
                        }
                        changed = true;
                    }
                }
                (input::EV_KEY, 1) if e.value == 1 && windows.last().is_some_and(|w| !w.hidden && w.kind == Kind::Editor && w.find.is_some()) => {
                    // Esc — muharrir qidiruvini yopiş
                    editor_find_toggle(windows.last_mut().unwrap());
                    changed = true;
                }
                (input::EV_KEY, 1) if e.value == 1 && windows.last().is_some_and(|w| !w.hidden && w.tab == 3 && w.nform.as_ref().is_some_and(|f| f.focus.is_some())) => {
                    windows.last_mut().unwrap().nform.as_mut().unwrap().focus = None; // Tarmoq maydonidan çiqiş
                    changed = true;
                }
                (input::EV_KEY, 1) if e.value == 1 && windows.last().is_some_and(|w| !w.hidden && w.udlg.is_some()) => {
                    windows.last_mut().unwrap().udlg = None; // Sozlamalar dialogini yopiş
                    changed = true;
                }
                (input::EV_KEY, 1) if e.value == 1 && windows.last().is_some_and(|w| w.rename.is_some()) => {
                    windows.last_mut().unwrap().rename = None; // nomini özgartirişni bekor qiliş
                    changed = true;
                }
                (input::EV_KEY, 1) if e.value == 1 && windows.last().is_some_and(|w| w.web.as_ref().is_some_and(|b| b.editing || b.focus.is_some())) => {
                    let b = windows.last_mut().unwrap().web.as_mut().unwrap();
                    b.editing = false;
                    b.focus = None;
                    changed = true;
                }
                (2, 8) => {
                    // Siçqon ğildiragi: ostidagi brauzer sahifasini aylantiradi
                    let v = e.value as i32;
                    if let Some(w) = windows.iter_mut().rev().find(|w| !w.hidden && w.contains(cx, cy)) {
                        if w.kind == Kind::Browser {
                            web_scroll(w, -(v as isize) * body() as isize * 3);
                            changed = true;
                        } else if w.kind == Kind::Terminal {
                            term_scroll_by(w, v as isize * 3);
                            changed = true;
                        }
                    }
                }
                (input::EV_KEY, 1) if e.value == 1 && desk.menu.is_none() && desk.ctx.is_none()
                    && windows.last().is_some_and(|w| !w.hidden && w.kind == Kind::Files && w.ffilter.is_some() && w.rename.is_none()) =>
                {
                    // Esc — Fayllardagi tezkor filtrni yopadi
                    let w = windows.last_mut().unwrap();
                    let sel = w.fsel.and_then(|s| w.rows.get(s)).map(|r| r.0.clone());
                    w.ffilter = None;
                    files_apply_filter(w);
                    w.fsel = sel.and_then(|n| w.rows.iter().position(|r| r.0 == n));
                    changed = true;
                }
                (input::EV_KEY, 1) if e.value == 1 => {
                    // Esc — menyu, panel va almaştirgiçni yopadi
                    desk.menu = None;
                    desk.notif_open = false;
                    desk.switcher = None;
                    desk.ctx = None;
                    changed = true;
                }
                (input::EV_KEY, 46) | (input::EV_KEY, 45) | (input::EV_KEY, 47) if e.value == 1 && alt => {
                    // Alt+C — nusxa, Alt+X — kesiş, Alt+V — joylaş: muharrirda matn (tizim
                    // almaşuv buferi), brauzer manzil qatori / <input> da joylaş, Fayllarda fayllar
                    let top = windows.last().filter(|w| !w.hidden).map(|w| w.kind);
                    if top == Some(Kind::Editor) {
                        editor_clip(windows.last_mut().unwrap(), e.code);
                        changed = true;
                    } else if top == Some(Kind::Terminal) {
                        // terminal: Alt+C — tanlovni nusxalaş, Alt+V — joylaş (Alt+X — nusxa)
                        let w = windows.last_mut().unwrap();
                        if e.code == 47 { term_paste(w) } else { term_copy(w) }
                        changed = true;
                    } else if top == Some(Kind::Browser) && e.code == 47 && web_paste(windows.last_mut().unwrap()) {
                        changed = true;
                    } else if files_clip_key(&mut windows, &mut desk, e.code) {
                        changed = true;
                    }
                }
                (input::EV_KEY, 30) if e.value == 1 && alt => {
                    // Alt+A — muharrirda hammasini tanlaş
                    if let Some(w) = windows.last_mut().filter(|w| !w.hidden && w.kind == Kind::Editor && w.find.is_none()) {
                        editor_fix(w);
                        w.sel = Some((0, 0));
                        w.crow = w.lines.len() - 1;
                        w.ccol = w.lines[w.crow].chars().count();
                        w.hist.break_group();
                        editor_fix(w);
                        changed = true;
                    }
                }
                (input::EV_KEY, 31) if e.value == 1 && alt => {
                    // Alt+S — muharrirda saqlaş
                    if let Some(w) = windows.last_mut().filter(|w| !w.hidden && w.kind == Kind::Editor) {
                        let msg = save_notes(w);
                        notify("Matn muharriri", &msg, 0x4aa3df);
                        w.cur = msg.into_bytes();
                        changed = true;
                    }
                }
                (input::EV_KEY, 99) if e.value == 1 => SHOT_REQ.store(true, Ordering::Relaxed),
                (input::EV_KEY, 23) if e.value == 1 && alt => {
                    // Alt+I — Fayllarda tanlangan element (yoki joriy papka) xususiyatlari
                    if let Some(w) = windows.last().filter(|w| !w.hidden && w.kind == Kind::Files) {
                        let p = match w.fsel.and_then(|r| w.rows.get(r)) {
                            Some(r) => path_join(&w.path, &r.0),
                            None => w.path.clone(),
                        };
                        open_props(&mut windows, &p, opened);
                        opened += 1;
                        changed = true;
                    }
                }
                (input::EV_KEY, 20) if e.value == 1 && alt => {
                    // Alt+T — brauzerda yangi tab
                    if let Some(w) = windows.last_mut().filter(|w| !w.hidden && w.kind == Kind::Browser) {
                        tab_new(w, "zamin://bosh");
                        changed = true;
                    }
                }
                (input::EV_KEY, 44) | (input::EV_KEY, 37) if e.value == 1 && alt => {
                    // Alt+Z — bekor qiliş, Alt+Shift+Z — qaytariş, Alt+K — qidiruv (muharrir)
                    if let Some(w) = windows.last_mut().filter(|w| !w.hidden && w.kind == Kind::Editor) {
                        if e.code == 37 {
                            editor_find_toggle(w);
                        } else {
                            editor_undo(w, shift);
                        }
                        changed = true;
                    }
                }
                (input::EV_KEY, _) if alt => {}
                (input::EV_KEY, code) if e.value == 1 && ctrl && keycode_char(code, false).is_some() => {
                    // Ctrl+harf: terminalda boşqaruv (C/L/U/D); boşqa oynalarda belgi kiritilmaydi
                    if windows.last().is_some_and(|w| !w.hidden && w.kind == Kind::Terminal) {
                        if term_ctrl(windows.last_mut().unwrap(), code) {
                            let mut w = windows.pop().unwrap();
                            close_terminal(&mut w);
                        }
                        changed = true;
                    }
                }
                (input::EV_KEY, code) if e.value == 1 => {
                    let top = windows.last().filter(|w| !w.hidden).map(|w| w.kind);
                    match top {
                        Some(Kind::Files) => files_key(&mut windows, &mut desk, code, shift, &mut opened),
                        Some(Kind::Calc) => calc_key(windows.last_mut().unwrap(), code, shift),
                        Some(Kind::Image) => image_key(windows.last_mut().unwrap(), code),
                        Some(Kind::Monitor) => monitor_key(windows.last_mut().unwrap(), code),
                        Some(Kind::Puzzle) => puzzle_key(windows.last_mut().unwrap(), code),
                        Some(Kind::Browser) => web_key(windows.last_mut().unwrap(), code, shift),
                        Some(Kind::Settings) => {
                            let w = windows.last_mut().unwrap();
                            if w.tab == 3 {
                                net_key(w, code, shift);
                            } else if w.tab == 6 {
                                time_key(code, shift);
                            } else {
                                udlg_key(w, code, shift);
                            }
                        }
                        Some(Kind::Trash) if code == 111 => {
                            let w = windows.last_mut().unwrap();
                            if let Some(name) = w.fsel.and_then(|s| w.rows.get(s)).map(|r| r.0.clone()) {
                                match trash_purge(&name) {
                                    Ok(()) => notify("Butunlay öçirildi", &name, 0xff453a),
                                    Err(e) => notify("Öçirib bölmadi", &e, 0xff453a),
                                }
                                w.fsel = None;
                                reload_all_files(&mut windows);
                            }
                        }
                        Some(k) if k.takes_keys() => type_key(windows.last_mut().unwrap(), code, shift),
                        _ => {}
                    }
                    changed = true;
                }
                _ => {}
            }
        }
        // Siljitiş
        if pressed {
            // Fayl sudraş: bosilgan element 8 pikseldan köp siljisa boşlanadi
            if desk.fdrag.is_none() {
                let pend = FDRAG_PENDING.lock().clone();
                if let Some((p, n, k, x0, y0)) = pend {
                    if cx.abs_diff(x0) + cy.abs_diff(y0) > 8 {
                        desk.fdrag = Some(FDrag { path: p, name: n, kind: k });
                        *FDRAG_PENDING.lock() = None;
                    }
                }
            }
            if desk.fdrag.is_some() {
                changed = true;
            }
            if let Some(w) = windows.last_mut().filter(|w| w.kind == Kind::Paint && w.pen.is_some()) {
                paint_drag(w, cx, cy);
                changed = true;
            }
            // Terminalda siçqon bilan sudrab tanlaş (tarix içida ham)
            if TERM_DRAG.load(Ordering::Relaxed) {
                if let Some(w) = windows.last_mut().filter(|w| w.kind == Kind::Terminal && !w.hidden) {
                    term_drag(w, cx, cy);
                    changed = true;
                }
            }
            // Zamin paneli övoz slayderi
            if QUICK_DRAG.load(Ordering::Relaxed) {
                if let Some(q) = &desk.quick {
                    quick_vol_from(&quick_geo(q), cx);
                    changed = true;
                }
            }
            // Övoz slayderi
            if VOL_DRAG.load(Ordering::Relaxed) {
                if let Some(w) = windows.last().filter(|w| w.kind == Kind::Settings && !w.hidden) {
                    vol_set_from(w, cx);
                    changed = true;
                }
            }
            // Muharrirda siçqon bilan sudrab tanlaş
            if ED_DRAG.load(Ordering::Relaxed) {
                if let Some(w) = windows.last_mut().filter(|w| w.kind == Kind::Editor && !w.hidden) {
                    editor_drag(w, cx, cy);
                    changed = true;
                }
            }
            // Yopiştirilgan / kattalaştirilgan oyna sudralsa — oldingi ölçamiga qaytadi
            if let Some((idx, off)) = drag {
                if off != RESIZE && idx < windows.len() && windows[idx].saved.is_some()
                    && cx.abs_diff(desk.drag_start.0) + cy.abs_diff(desk.drag_start.1) > 8
                {
                    let w = &mut windows[idx];
                    let (_, _, ow, oh) = w.saved.take().unwrap();
                    let ox = ((off & 0xffff) * ow / w.w.max(1)).min(ow.saturating_sub(1));
                    w.w = ow;
                    w.h = oh;
                    drag = Some((idx, ox | ((off >> 16) << 16)));
                }
                if off != RESIZE {
                    let z = snap_zone(cx, cy);
                    if z != desk.snap {
                        desk.snap = z;
                        changed = true;
                    }
                }
            }
            if let Some((idx, RESIZE)) = drag {
                if idx < windows.len() {
                    let u = body();
                    let w = &mut windows[idx];
                    w.w = cx.saturating_sub(w.x).clamp(u * 16, sw.saturating_sub(w.x));
                    w.h = cy.saturating_sub(w.y).clamp(u * 10, sh.saturating_sub(w.y));
                    changed = true;
                }
            } else if let Some((idx, off)) = drag {
                let nx = cx.saturating_sub(off & 0xffff);
                let ny = cy.saturating_sub(off >> 16);
                if idx < windows.len() {
                    windows[idx].x = nx.min(sw.saturating_sub(40));
                    windows[idx].y = ny.clamp(menubar_h(), sh.saturating_sub(dock_h() + 20));
                    changed = true;
                }
            }
        }
        // Terminal jarayonlari çiqişini öqiymiz
        if pump(&mut windows) {
            changed = true;
        }
        // Brauzer: fonda yuklangan sahifalar va JS taymerlari
        if web_poll(&mut windows) {
            changed = true;
        }
        // Brauzer: @media (oyna eni) va :hover (siçqonça ostidagi element)
        for w in windows.iter_mut().filter(|w| w.kind == Kind::Browser && !w.hidden) {
            if web_media(w) {
                changed = true;
            }
            // :active — tugma bosilgan payt
            if crate::css::active() != pressed {
                if let Some(web) = w.web.as_mut() {
                    crate::css::set_active(pressed);
                    if web.doc.refresh_active() {
                        changed = true;
                    }
                }
            }
            // :focus / :focus-within — fokusdagi forma maydoni elementi
            if let Some(web) = w.web.as_mut() {
                let el = web.focus.and_then(|i| web.doc.inputs.get(i)).map(|i| i.el).unwrap_or(NO_EL);
                if web.doc.set_focus(el) {
                    changed = true;
                }
            }
        }
        if (cx, cy) != hover_at {
            hover_at = (cx, cy);
            if let Some(t) = windows.iter().rposition(|w| !w.hidden).filter(|&t| windows[t].kind == Kind::Browser) {
                if web_hover(&mut windows[t], cx, cy) {
                    changed = true;
                }
            }
        }
        // Soat: sekundomer / taymer
        {
            let now = crate::timer::uptime_ms();
            let mut tick = false;
            for w in windows.iter_mut().filter(|w| w.kind == Kind::Clock) {
                if w.frame_ms != 0 && now >= w.frame_ms {
                    w.frame_ms = 0;
                    notify("Taymer tugadi", &alloc::format!("{} vaqt ötdi", fmt_ms(w.frame as u64 * 1000, false)), 0xff9f0a);
                    changed = true;
                }
                if (w.playing && w.tab == 1) || (w.frame_ms != 0 && w.tab == 2) {
                    tick = true;
                }
            }
            if tick && now.wrapping_sub(last_play_draw) >= 50 {
                last_play_draw = now;
                changed = true;
            }
        }
        if LOCK_REQ.swap(false, Ordering::Relaxed) {
            // Zamin paneli → Qulflaş: parol kiritilguncha qulf ekrani (oynalar saqlanadi)
            let _ = fs::commit();
            login_screen(true);
            pressed = false;
            shift = false;
            alt = false;
            ctrl = false;
            QUICK_DRAG.store(false, Ordering::Relaxed);
            changed = true;
        }
        if SHOT_REQ.swap(false, Ordering::Relaxed) {
            desk.menu = None;
            take_screenshot(&windows, &wp, &desk);
            desk.flash = crate::timer::uptime_ms();
            changed = true;
        }
        if crate::timer::uptime_ms().saturating_sub(desk.flash) < 400 {
            changed = true;
        }
        if changed {
            draw(&windows, cx, cy, &wp, &desk);
            gfx::flush();
        }
        task::sleep_ms(16);
    }
}

/// Grafik terminaldagi Ctrl+harf natijasi.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TermCtrl {
    /// Ctrl+C, oldingi planda dastur bor — uni töxtatiş (`^C`).
    Interrupt,
    /// Ctrl+C, dastur yöq — kiriş qatori bekor qilinadi, yangi taklif.
    CancelLine,
    /// Ctrl+L — ekranni tozalaş (tarix saqlanadi).
    Clear,
    /// Ctrl+U — kiriş qatorini öçiriş.
    KillLine,
    /// Ctrl+D böş qatorda — terminal oynasini yopiş.
    Close,
    /// Boşqa tugma / mos holat emas — heç narsa qilinmaydi.
    None,
}

/// Ctrl+tugma (evdev kodi) → terminal amali. `fg_pid` — oldingi plandagi jarayon
/// (0 — terminalning özi kiriş kutyapti), `input_empty` — kiriş qatori böşmi.
pub fn term_ctrl_action(key: u16, fg_pid: usize, input_empty: bool) -> TermCtrl {
    match key {
        46 if fg_pid != 0 => TermCtrl::Interrupt,
        46 => TermCtrl::CancelLine,
        38 => TermCtrl::Clear,
        22 => TermCtrl::KillLine,
        32 if fg_pid == 0 && input_empty => TermCtrl::Close,
        _ => TermCtrl::None,
    }
}

/// `term_ctrl_action` self-testi: 4 ta yorliq, oldingi planda dastur bor/yöq holatlari.
pub fn self_test_term_ctrl() -> Result<usize, &'static str> {
    let cases: [(u16, usize, bool, TermCtrl); 12] = [
        (46, 7, false, TermCtrl::Interrupt),
        (46, 7, true, TermCtrl::Interrupt),
        (46, 0, false, TermCtrl::CancelLine),
        (46, 0, true, TermCtrl::CancelLine),
        (38, 0, false, TermCtrl::Clear),
        (38, 7, true, TermCtrl::Clear),
        (22, 0, false, TermCtrl::KillLine),
        (22, 7, false, TermCtrl::KillLine),
        (32, 0, true, TermCtrl::Close),
        (32, 0, false, TermCtrl::None),
        (32, 7, true, TermCtrl::None),
        (30, 0, true, TermCtrl::None),
    ];
    for &(k, fg, empty, want) in &cases {
        if term_ctrl_action(k, fg, empty) != want {
            return Err("term_ctrl_action notöğri natija");
        }
    }
    Ok(cases.len())
}

/// Terminal oynasining oldingi plan dasturi (terminal jarayoni belgilagan bolasi; 0 — yöq).
fn term_fg(w: &Window) -> task::Pid {
    if w.pid == 0 { 0 } else { task::foreground_of(w.pid) }
}

/// Terminal oynasida Ctrl+tugma. `true` — oyna yopilişi kerak.
fn term_ctrl(w: &mut Window, code: u16) -> bool {
    let fg = term_fg(w);
    let act = term_ctrl_action(code, fg, w.input.is_empty());
    if act != TermCtrl::None {
        w.term_scroll = 0;
        w.tsel = None;
    }
    match act {
        TermCtrl::Interrupt | TermCtrl::CancelLine => {
            // terilgan matn + ^C — tugagan qator sifatida qoladi
            let line = core::mem::take(&mut w.input);
            crate::termbuf::push_plain(&mut w.vt, &mut w.cur, line.as_bytes());
            crate::termbuf::push_plain(&mut w.vt, &mut w.cur, b"^C");
            push_line(w);
            term_trim(w);
            if act == TermCtrl::Interrupt {
                task::kill(fg);
            } else if w.pin != NONE_PIPE {
                let _ = pipe::try_write(w.pin, b"\x03"); // terminal yangi taklif çiqaradi
            }
        }
        TermCtrl::Clear => w.tclear = w.lines.len(),
        TermCtrl::KillLine => w.input.clear(),
        TermCtrl::Close => return true,
        TermCtrl::None => {}
    }
    false
}

/// Tarix çegarasi; Ctrl+L belgisi ham kesilgan qatorlarga moslanadi.
fn term_trim(win: &mut Window) {
    let removed = crate::termbuf::trim_attrs(&mut win.lines, &mut win.tattr);
    win.tclear = win.tclear.saturating_sub(removed);
}

/// Pastki (aylantirilmagan) holatda birinçi körinadigan vizual qator — Ctrl+L dan
/// keyin ekran tozalangan qatordan boşlanadi. Qaytaradi (birinçi qator, eng katta aylantiriş).
fn term_first(win: &Window, rows: &[(usize, usize, usize)], vis: usize) -> (usize, usize) {
    let total = rows.len();
    let clear_row = if win.tclear == 0 { 0 } else { rows.iter().position(|r| r.0 >= win.tclear).unwrap_or(total) };
    let base = total.saturating_sub(vis).max(clear_row.min(total.saturating_sub(1)));
    (base - win.term_scroll.min(base), base)
}

fn type_key(w: &mut Window, code: u16, shift: bool) {
    if w.kind == Kind::Editor {
        editor_key(w, code, shift);
        return;
    }
    // Terminal: Shift+PageUp/PageDown — tarixni aylantiriş; boşqa tugma — pastga qaytiş
    if shift && (code == 104 || code == 109) {
        let step = (term_geom(w).1.saturating_sub(1)).max(1) as isize;
        term_scroll_by(w, if code == 104 { step } else { -step });
        return;
    }
    w.term_scroll = 0;
    w.tsel = None; // tugma bosildi — tanlov tozalanadi
    match code {
        // Enter: qatorni bola stdin iga yuboramiz; ekranda özimiz aks ettiramiz (bola qaytarmaydi)
        28 => term_enter(w),
        // ↑ / ↓ / Tab (va böş qatorda Backspace): terminalning özi qatorni tahrirlaydi —
        // terilgan matn + boşqaruv baytlarini quvurga yuboramiz, u \r + qator + ESC[K bilan qayta çizadi.
        // Faqat terminalning özi kiriş kutayotganda (oldingi planda dastur yöq).
        103 | 108 | 15 | 14 if w.pin != NONE_PIPE && term_fg(w) == 0 && (code != 14 || w.input.is_empty()) => {
            let mut data = core::mem::take(&mut w.input).into_bytes();
            data.extend_from_slice(match code {
                103 => b"\x1b[A",
                108 => b"\x1b[B",
                15 => b"\t",
                _ => b"\x7f",
            });
            let _ = pipe::try_write(w.pin, &data);
        }
        14 => {
            w.input.pop();
        }
        _ => {
            if let Some(ch) = keycode_char(code, shift) {
                if w.input.len() < 120 {
                    w.input.push(ch);
                }
            }
        }
    }
}

/// Matn muharriri mazmunini `~/qaydlar.txt` ga saqlaydi. Natija — xabar.
fn save_notes(w: &mut Window) -> String {
    use crate::abi::{OPEN_CREATE, OPEN_TRUNCATE, OPEN_WRITE};
    let mut text = w.lines.join("\n");
    text.push('\n');
    let path = if w.path.is_empty() { String::from(NOTES_PATH) } else { w.path.clone() };
    match fs::open(&path, OPEN_CREATE | OPEN_TRUNCATE | OPEN_WRITE) {
        Ok(id) => match fs::write(id, Some(0), text.as_bytes()) {
            Ok(n) => {
                w.dirty = false;
                let _ = fs::commit();
                alloc::format!("saqlandi: {} bayt", n)
            }
            Err(e) => alloc::format!("xato: {:?}", e),
        },
        Err(e) => alloc::format!("oçib bölmadi: {:?}", e),
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_click(
    windows: &mut Vec<Window>,
    cx: usize,
    cy: usize,
    sh: usize,
    drag: &mut Option<(usize, usize)>,
    opened: &mut usize,
    anim: &mut Option<Anim>,
) -> bool {
    let now = crate::timer::uptime_ms();
    // Dok (pastdagi markazlashgan panel)?
    let (sw, _) = gfx::size();
    let (_, dy, _, _, icon, _) = dock_geom(sw, sh);
    if cy >= dy {
        for (i, l) in LAUNCHERS.iter().enumerate() {
            let (ix, iy, isz) = dock_icon_rect(sw, sh, i);
            let _ = icon;
            if cx >= ix && cx < ix + isz && cy >= iy && cy < iy + isz {
                // Ilova oçiq bölsa (yashirilgan ham) — uni old planga qaytaramiz
                if let Some(j) = windows.iter().rposition(|w| win_of_launcher(w, l.kind)) {
                    let w = windows.remove(j);
                    if w.hidden {
                        *anim = Some(Anim { from: (ix, iy, isz, isz), to: (w.x, w.y, w.w, w.h), t0: now, dur: ANIM_MS, reveal: w.id });
                    }
                    windows.push(w);
                    return true;
                }
                match l.kind {
                    Kind::Music => open_file(windows, "~/Musiqa/kuy.mp3", *opened),
                    Kind::Video => open_file(windows, "~/Videolar/zamin.avi", *opened),
                    Kind::Image => open_pictures(windows, *opened),
                    Kind::Code => windows.push(new_window(Kind::Editor, *opened)),
                    _ => windows.push(new_window(l.kind, *opened)),
                }
                *opened += 1;
                // Yangi oyna dok ikonasidan kattalaşib çiqadi
                if let Some(w) = windows.last_mut() {
                    w.hidden = true;
                    *anim = Some(Anim { from: (ix, iy, isz, isz), to: (w.x, w.y, w.w, w.h), t0: now, dur: ANIM_MS, reveal: w.id });
                }
                return true;
            }
        }
        return true;
    }
    // Yuqoridan (oxirgi = eng tepada) oynalarni tekşiramiz
    for i in (0..windows.len()).rev() {
        if windows[i].hidden {
            continue;
        }
        match windows[i].dot_at(cx, cy) {
            Some(0) => {
                let mut w = windows.remove(i);
                close_terminal(&mut w);
                return true;
            }
            Some(1) => {
                // Yashiriş: oyna eng pastki qatlamga, dokdan qaytariladi
                minimize_window(windows, i, anim);
                return true;
            }
            Some(_) => {
                zoom_window(windows, i, anim);
                return true;
            }
            None => {}
        }
        if windows[i].kind == Kind::Settings && settings_click(&mut windows[i], cx, cy) {
            let w = windows.remove(i);
            windows.push(w);
            return true;
        }
        let hit = match windows[i].kind {
            Kind::Calc => calc_click(&mut windows[i], cx, cy),
            Kind::Monitor => monitor_click(&mut windows[i], cx, cy),
            Kind::Image => viewer_click(&mut windows[i], cx, cy),
            Kind::Puzzle => puzzle_click(&mut windows[i], cx, cy),
            Kind::Browser => web_click(&mut windows[i], cx, cy),
            Kind::Paint => paint_click(&mut windows[i], cx, cy),
            Kind::Clock => clock_click(&mut windows[i], cx, cy),
            Kind::Editor => editor_click(&mut windows[i], cx, cy),
            Kind::Terminal => term_click(&mut windows[i], cx, cy),
            Kind::Info => props_click(&mut windows[i], cx, cy),
            Kind::Trash => match trash_click(&mut windows[i], cx, cy) {
                2 => {
                    reload_all_files(windows);
                    true
                }
                1 => true,
                _ => false,
            },
            _ => false,
        };
        if hit {
            let w = windows.remove(i);
            if !(w.kind == Kind::Browser && w.web.is_none()) {
                windows.push(w); // (brauzerda oxirgi tab yopilgan bölsa — oyna yopiladi)
            }
            return true;
        }
        if windows[i].on_grip(cx, cy) {
            let w = windows.remove(i);
            windows.push(w);
            *drag = Some((windows.len() - 1, RESIZE));
            return true;
        }
        if windows[i].kind == Kind::Editor && windows[i].in_save_btn(cx, cy) {
            let msg = save_notes(&mut windows[i]);
            notify("Matn muharriri", &msg, 0x4aa3df);
            windows[i].cur = msg.into_bytes(); // holat xabari
            return true;
        }
        if windows[i].kind == Kind::Audio && windows[i].clip.is_some() && windows[i].in_play_btn(cx, cy) {
            let w = &mut windows[i];
            w.playing = !w.playing;
            w.play_t = crate::timer::uptime_ms();
            if w.play_pos >= w.clip.as_ref().map(|c| c.duration_ms()).unwrap_or(0) {
                w.play_pos = 0; // oxirida — boşidan
            }
            audio_sync(w);
            return true;
        }
        if windows[i].title_bar(cx, cy) {
            // Sarlavhani ikki marta bosiş — kattalaştiriş / qaytariş
            let id = windows[i].id;
            let dbl = {
                let mut t = TITLE_CLICK.lock();
                let d = t.1 == id && now.saturating_sub(t.0) < 450;
                *t = if d { (0, 0) } else { (now, id) };
                d
            };
            if dbl {
                zoom_window(windows, i, anim);
                return true;
            }
            let off = (cx - windows[i].x) | ((cy - windows[i].y) << 16);
            let w = windows.remove(i);
            windows.push(w); // old planga
            *drag = Some((windows.len() - 1, off));
            return true;
        }
        // Fayllar oynasida qator bosiş: papka — kiradi; fayl — oçadi
        if windows[i].kind == Kind::Files {
            let target = if files_back(&windows[i], cx, cy) {
                Some(path_join(&windows[i].path, ".."))
            } else if let Some(p) = files_crumb_at(&windows[i], cx, cy) {
                Some(p)
            } else {
                files_side_at(&windows[i], cx, cy)
            };
            if let Some(p) = target {
                let mut w = windows.remove(i);
                load_dir(&mut w, &p);
                windows.push(w);
                return true;
            }
            // Grid / Röyxat almaştirgiçi va ustun sarlavhasi (saralaş)
            let vb = files_view_btns(&windows[i]);
            let mut pr = files_prefs();
            let new_pr = if in_rect(vb[0], cx, cy) {
                Some(FilesPrefs { list: false, ..pr })
            } else if in_rect(vb[1], cx, cy) {
                Some(FilesPrefs { list: true, ..pr })
            } else if let Some(k) = list_header_at(&windows[i], cx, cy) {
                pr.desc = if pr.key == k { !pr.desc } else { false };
                pr.key = k;
                Some(pr)
            } else {
                None
            };
            if let Some(np) = new_pr {
                files_rename_commit(&mut windows[i]);
                set_files_prefs(np);
                files_resort_all(windows);
                let w = windows.remove(i);
                windows.push(w);
                return true;
            }
            if let Some(row) = file_row_at(&windows[i], cx, cy) {
                // Bir marta — tanlaş, ikki marta — oçiş
                let w = windows.remove(i);
                windows.push(w);
                let wi = windows.len() - 1;
                let w = &mut windows[wi];
                if w.rename.is_some() {
                    if w.fsel != Some(row) {
                        files_rename_commit(w);
                    }
                    return true;
                }
                let dbl = w.lclick.1 == row && now.saturating_sub(w.lclick.0) < 500;
                w.fsel = Some(row);
                w.lclick = (now, row);
                if !dbl {
                    let (name, kind) = w.rows[row].clone();
                    *FDRAG_PENDING.lock() = Some((path_join(&w.path, &name), name, kind, cx, cy));
                }
                if dbl {
                    w.lclick = (0, usize::MAX);
                    files_activate(windows, wi, row, opened);
                }
                return true;
            }
            let g = files_geo(&windows[i]);
            if cx >= g.gx && cy >= g.gy && windows[i].contains(cx, cy) {
                // böş joy — tanlov bekor, nom saqlanadi
                files_rename_commit(&mut windows[i]);
                windows[i].fsel = None;
                let w = windows.remove(i);
                windows.push(w);
                return true;
            }
        }
        if windows[i].contains(cx, cy) {
            let w = windows.remove(i);
            windows.push(w); // old planga — fokus
            return true;
        }
    }
    false
}

fn draw(windows: &[Window], cx: usize, cy: usize, wp: &Option<crate::image::Image>, desk: &Desk) {
    let (w, h) = gfx::size();
    gfx::reset_clip();
    // Fon: rasm (wallpaper) yoki gradient
    if let Some(img) = wp {
        gfx::blit_scaled(0, 0, w, h, img.w, img.h, &img.px);
    } else {
        let mid = h * 9 / 20;
        gradient_rect(0, 0, w, mid, 0x24406e, 0x172a4a);
        gradient_rect(0, mid, w, h - mid, 0x172a4a, 0x0a1320);
    }

    // Vidjetlar — ish stoli qatlamida (oynalar ularning ustida)
    draw_widgets(w, h, desk);
    draw_desk_icons(desk);

    draw_menubar(w, desk.menu);

    let top = windows.iter().rposition(|w| !w.hidden);
    for (i, win) in windows.iter().enumerate() {
        if win.hidden {
            continue;
        }
        draw_window(win, Some(i) == top, cx, cy);
    }
    gfx::reset_clip();
    if let Some(a) = &desk.anim {
        draw_anim(a);
    }
    if let Some((x, y, w2, h2)) = desk.snap {
        fill_round_rect_a(x, y, w2, h2, radius(), accent(), 45);
        gfx::round_outline(x, y, w2, h2, radius(), 2, accent());
    }

    draw_dock(w, h, cx, cy, windows);
    draw_toasts(desk);
    if desk.notif_open {
        draw_notif_panel(desk);
    }
    draw_quick(desk);
    if let Some(m) = desk.menu {
        draw_menu(m, cx, cy);
    }
    if let Some(sel) = desk.switcher {
        draw_switcher(windows, sel);
    }
    if let Some(sr) = &desk.search {
        draw_search(sr);
    }
    if let Some(c) = &desk.ctx {
        draw_ctx(c, cx, cy);
    }
    if let Some(d) = &desk.fdrag {
        draw_fdrag(windows, desk, d, cx, cy);
    }
    let fa = crate::timer::uptime_ms().saturating_sub(desk.flash);
    if desk.flash != 0 && fa < 400 {
        gfx::blend_rect(0, 0, w, h, 0xffffff, ((400 - fa) * 150 / 400) as u32);
    }
    cursor(cx, cy);
}

const MENUS: [&str; 3] = ["Ilovalar", "Joylar", "Tizim"];

/// Menyu sarlavhalarining x oraliqlari (çizilgan joy bilan bir xil).
fn menubar_titles() -> [(usize, usize); 3] {
    let mut x = body() + small() + body() / 2;
    x += gfx::text_width("Zamin OS", small()) + body() * 3 / 2;
    let mut out = [(0, 0); 3];
    for (i, m) in MENUS.iter().enumerate() {
        let w = gfx::text_width(m, small());
        out[i] = (x, x + w);
        x += w + body() * 5 / 4;
    }
    out
}

/// Menyu sarlavhasi bosildimi?
fn menubar_title_at(cx: usize, cy: usize) -> Option<usize> {
    if cy >= menubar_h() {
        return None;
    }
    let pad = body() / 2;
    menubar_titles().iter().position(|&(a, b)| cx + pad >= a && cx < b + pad)
}

/// Yuqori menyu paneli (shaffof): logo, menyular, holat belgilari, sana.
fn draw_menubar(w: usize, open: Option<usize>) {
    let mb = menubar_h();
    fill_round_rect_a(0, 0, w, mb, 0, 0x0b1424, 150);
    fill_rect(0, mb - 1, w, 1, 0x1f2c42);
    let ty = (mb.saturating_sub(small())) / 2;
    let mut x = body();
    // Logo (kiçik yashil olmos-yulduz)
    let ls = small();
    menu_logo(x, (mb.saturating_sub(ls)) / 2, ls);
    x += ls + body() / 2;
    gfx::draw_text(x, ty, "Zamin OS", 0xf2f6fc, small());
    for (i, &(a, b)) in menubar_titles().iter().enumerate() {
        if open == Some(i) {
            fill_round_rect_a(a - body() / 2, 3, b - a + body(), mb - 6, body() / 3, 0xffffff, 46);
        }
        gfx::draw_text(a, ty, MENUS[i], 0xe1e8f2, small());
    }
    // Öng tomon: holat belgilari + sana
    let t = time::now();
    let date = alloc::format!(
        "{}, {}-{} {:02}:{:02}",
        weekday_short(t.year, t.month, t.day),
        t.day,
        month_name(t.month),
        t.hour,
        t.minute
    );
    let dw = gfx::text_width(&date, small());
    let rx = w.saturating_sub(dw + body());
    gfx::draw_text(rx, ty, &date, 0xeaf0f8, small());
    // belgilar (sana uçun ajratilgan qat'iy joydan çapda — vaqt özgarsa siljimaydi)
    let cy2 = mb / 2;
    status_battery(status_x(w, 0), cy2, small());
    status_speaker(status_x(w, 1), cy2, small(), crate::audio::sound::muted() || crate::audio::sound::volume() == 0);
    status_wifi(status_x(w, 2), cy2, small());
    status_bell(status_x(w, 3), cy2, small());
    status_search(status_x(w, 4), cy2, small());
}

/// Menyu logosi — yashil olmos-yulduz.
fn menu_logo(x: usize, y: usize, s: usize) {
    gfx::fill_round_rect(x, y, s, s, s / 4, 0x1f7a3f);
    let c = x + s / 2;
    let m = y + s / 2;
    gfx::fill_poly(
        &[
            (c as f32, (y + s / 6) as f32),
            ((x + s * 5 / 6) as f32, m as f32),
            (c as f32, (y + s * 5 / 6) as f32),
            ((x + s / 6) as f32, m as f32),
        ],
        0x58e06a,
    );
}

fn month_name(m: u64) -> &'static str {
    [
        "yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr", "noyabr",
        "dekabr",
    ]
    .get((m.saturating_sub(1)) as usize)
    .copied()
    .unwrap_or("")
}

/// Hafta kuni (qisqa) — Zeller formulasi.
fn weekday_index(year: u64, month: u64, day: u64) -> usize {
    let (mut y, mut m) = (year as i64, month as i64);
    if m < 3 {
        m += 12;
        y -= 1;
    }
    let k = y % 100;
    let j = y / 100;
    let h = (day as i64 + 13 * (m + 1) / 5 + k + k / 4 + j / 4 + 5 * j) % 7;
    // h: 0=shanba,1=yakshanba,...6=juma → dushanbadan boshlab indeks
    (((h + 5) % 7) as usize) % 7 // 0=Dush
}
fn weekday_short(year: u64, month: u64, day: u64) -> &'static str {
    ["Duş", "Seş", "Çor", "Pay", "Jum", "Şan", "Yak"][weekday_index(year, month, day)]
}

// Holat belgilari (markaz cy, baland s)
fn status_search(cx: usize, cy: usize, s: usize) {
    let r = s * 3 / 10;
    let (fx, fy) = ((cx - s / 10) as f32, (cy - s / 10) as f32);
    gfx::fill_circle(fx as usize, fy as usize, r, 0xdbe4f0);
    gfx::fill_circle(fx as usize, fy as usize, r * 3 / 5, 0x0f1726);
    let q = r as f32;
    gfx::fill_poly(&[(fx + q * 0.55, fy + q * 0.8), (fx + q * 0.8, fy + q * 0.55), (fx + q * 1.7, fy + q * 1.45), (fx + q * 1.45, fy + q * 1.7)], 0xdbe4f0);
}

fn status_bell(cx: usize, cy: usize, s: usize) {
    let col = 0xdbe4f0;
    gfx::fill_round_rect(cx - s / 4, cy - s / 3, s / 2, s * 2 / 5, s / 6, col);
    gfx::fill_rect(cx - s / 3, cy + s / 10, s * 2 / 3, (s / 10).max(1), col);
    gfx::fill_circle(cx, cy + s / 4, (s / 10).max(1), col);
}
fn status_wifi(cx: usize, cy: usize, s: usize) {
    let col = 0xdbe4f0;
    for (i, rr) in [s / 2, s / 3, s / 6].iter().enumerate() {
        let _ = i;
        gfx::round_outline(cx - rr, cy - rr / 2, rr * 2, *rr, *rr, (s / 12).max(1), col);
    }
    gfx::fill_circle(cx, cy + s / 4, (s / 10).max(1), col);
}
/// Karnay belgisi; övozsiz bölsa ustidan qiya çiziq tortiladi.
fn status_speaker(cx: usize, cy: usize, s: usize, muted: bool) {
    let col = 0xdbe4f0;
    let (fx, fy, q) = (cx as f32 - s as f32 * 0.45, cy as f32, s as f32);
    gfx::fill_rect((fx) as usize, (fy - q * 0.14) as usize, (s / 6).max(2), (s * 3 / 10).max(2), col);
    gfx::fill_poly(&[(fx + q * 0.15, fy - q * 0.14), (fx + q * 0.45, fy - q * 0.38), (fx + q * 0.45, fy + q * 0.38), (fx + q * 0.15, fy + q * 0.16)], col);
    if muted {
        let (a, b) = (fx - q * 0.05, fy - q * 0.42);
        let (c, d) = (fx + q * 0.95, fy + q * 0.42);
        let t = (q * 0.07).max(1.0);
        gfx::fill_poly(&[(a, b - t), (a + t, b - t), (c, d + t), (c - t, d + t)], 0xff453a);
    } else {
        let lvl = crate::audio::sound::volume() as usize;
        let bars = if lvl > 66 { 3 } else if lvl > 33 { 2 } else { 1 };
        for i in 0..bars {
            let bh = s * (3 + i * 2) / 12;
            gfx::fill_rect(cx + s / 10 + i * (s / 6).max(2), cy - bh / 2, (s / 12).max(1), bh.max(1), col);
        }
    }
}

fn status_battery(cx: usize, cy: usize, s: usize) {
    let bw = s * 9 / 5;
    let bh = s * 4 / 5;
    let x = cx - bw / 2;
    let y = cy - bh / 2;
    gfx::round_outline(x, y, bw, bh, bh / 4, (s / 12).max(1), 0xdbe4f0);
    gfx::fill_rect(x + bw, y + bh / 3, (s / 8).max(1), bh / 3, 0xdbe4f0);
    gfx::fill_round_rect(x + s / 10, y + s / 10, bw - s / 5, bh - s / 5, bh / 6, 0x34c759);
}

/// Ish stoli holati: oçiq menyu, kalendar siljişi, vidjet pleeri, CPU.
struct Desk {
    menu: Option<usize>,
    cal_off: i32,
    clip: Option<crate::audio::Clip>,
    playing: bool,
    pos: u32,
    t: u64,
    cpu: u32,
    icons: Vec<String>,         // ish stoli ikonalari (uy papkalari)
    sel: Option<usize>,         // tanlangan ikona
    last_click: (u64, usize),   // ikki marta bosiş: (vaqt, ikona)
    anim: Option<Anim>,
    switcher: Option<usize>,    // Alt+Tab: tanlangan element (oynalar yangiligi tartibida)
    toasts: Vec<Toast>,         // ekrandagi bildirişnomalar
    history: Vec<(String, String, Color, String)>, // (sarlavha, matn, rang, vaqt)
    notif_open: bool,           // bildirişnomalar paneli oçiqmi
    quick: Option<Quick>,       // Zamin paneli (tezkor sozlamalar)
    search: Option<Search>,     // tezkor qidiruv (Alt+Space)
    ctx: Option<Ctx>,           // öng tugma menyusi
    fclip: Option<(String, bool)>, // fayl buferi: (yöl, kesilganmi)
    snap: Option<(usize, usize, usize, usize)>, // yopiştiriş körinişi (sudralayotganda)
    fdrag: Option<FDrag>,       // sudralayotgan fayl
    flash: u64,                 // ekran rasmi çaqnaşi vaqti
    drag_start: (usize, usize), // oyna sudraş boşlangan nuqta
}

// ---------------- Kontekst menyusi (öng tugma) ----------------

const BTN_RIGHT: u16 = 0x111;

#[derive(Clone)]
enum CAct {
    Open(String),            // fayl — mos ilovada, papka — Fayllarda
    Nav(String, usize),      // papkaga şu Fayllar oynasida kiriş
    SetWall(String),         // rasmni fon qilib qöyiş
    Delete(String),          // savatga tashlaş
    Rename(usize, usize),    // (oyna, element) — nomini özgartiriş
    Props(String),           // Xususiyatlar oynasi (Alt+I)
    Copy(String, bool),      // buferga: (yöl, kesiş)
    TermCopy(usize),         // terminal (oyna id): tanlovni nusxalaş
    TermPaste(usize),        // terminal (oyna id): buferni terilgandek joylaş
    Paste(String),           // buferdagini papkaga joylaş
    Restore(String),         // savatdan tiklaş
    Purge(String),           // savatdan butunlay öçiriş
    EmptyTrash,
    Focus(Kind),             // dok: ilova oynasini old planga
    CloseApp(Kind),          // dok: ilovaning barça oynalarini yopiş
    NewFolder(String, usize),
    Refresh(usize),
    App(Kind),
    WallSettings,
    Sep,
}

struct Ctx {
    x: usize,
    y: usize,
    items: Vec<(String, CAct)>,
}

/// Öng tugma bosilgan joyga qarab kontekst menyusini tuzadi.
fn build_ctx(windows: &[Window], desk: &Desk, cx: usize, cy: usize) -> Option<Ctx> {
    let (sw, sh) = gfx::size();
    let (_, dy, _, _, _, _) = dock_geom(sw, sh);
    if cy >= dy {
        return dock_ctx(windows, cx, cy);
    }
    if cy < menubar_h() {
        return None;
    }
    let s = |t: &str| String::from(t);
    let mut items: Vec<(String, CAct)> = Vec::new();
    if let Some(i) = windows.iter().rposition(|w| !w.hidden && w.contains(cx, cy)) {
        let w = &windows[i];
        if w.kind == Kind::Trash {
            if let Some(r) = trash_row_at(w, cx, cy) {
                let n = w.rows[r].0.clone();
                items.push((s("Tiklaş"), CAct::Restore(n.clone())));
                items.push((s("Sep"), CAct::Sep));
                items.push((s("Butunlay öçiriş"), CAct::Purge(n)));
            } else if !w.rows.is_empty() {
                items.push((s("Savatni böşatiş"), CAct::EmptyTrash));
            } else {
                return None;
            }
            return Some(Ctx { x: cx, y: cy, items });
        }
        if w.kind == Kind::Terminal {
            if term_sel_text(w).is_some() {
                items.push((s("Nusxa olish"), CAct::TermCopy(w.id)));
            }
            items.push((s("Joylaş"), CAct::TermPaste(w.id)));
            return Some(Ctx { x: cx, y: cy, items });
        }
        if w.kind != Kind::Files {
            return None;
        }
        let g = files_geo(w);
        if cx < g.gx || cy < g.gy {
            return None;
        }
        if let Some(r) = file_row_at(w, cx, cy) {
            let (name, kind) = &w.rows[r];
            let p = path_join(&w.path, name);
            if *kind == FKind::Dir {
                items.push((s("Oçiş"), CAct::Nav(p.clone(), w.id)));
            } else {
                items.push((s("Oçiş"), CAct::Open(p.clone())));
                if *kind == FKind::Image && !crate::video::is_video_ext(name) {
                    items.push((s("Fon qilib qöyiş"), CAct::SetWall(p.clone())));
                }
            }
            items.push((s("Sep"), CAct::Sep));
            items.push((s("Nomini özgartiriş"), CAct::Rename(w.id, r)));
            items.push((s("Nusxa olish"), CAct::Copy(p.clone(), false)));
            items.push((s("Kesiş"), CAct::Copy(p.clone(), true)));
            items.push((s("Sep"), CAct::Sep));
            items.push((s(tr(&crate::i18n::msg::PROP_TITLE)), CAct::Props(p.clone())));
            items.push((s("Savatga tashlaş"), CAct::Delete(p)));
        } else {
            items.push((s("Yangi papka"), CAct::NewFolder(w.path.clone(), w.id)));
            items.push((s(tr(&crate::i18n::msg::PROP_TITLE)), CAct::Props(w.path.clone())));
            if desk.fclip.is_some() {
                items.push((s("Joylaş"), CAct::Paste(w.path.clone())));
            }
            items.push((s("Yangilaş"), CAct::Refresh(w.id)));
        }
    } else if let Some(k) = (0..desk.icons.len()).find(|&k| {
        let (x, y, cw, ch) = desk_icon_rect(k);
        cx >= x && cx < x + cw && cy >= y && cy < y + ch
    }) {
        let p = alloc::format!("~/{}", desk.icons[k]);
        items.push((s("Oçiş"), CAct::Open(p.clone())));
        items.push((s("Nusxa olish"), CAct::Copy(p.clone(), false)));
        items.push((s("Sep"), CAct::Sep));
        items.push((s("Savatga tashlaş"), CAct::Delete(p)));
    } else {
        items.push((s("Fon rasmini almaştiriş…"), CAct::WallSettings));
        items.push((s("Yangi papka"), CAct::NewFolder(s("~"), 0)));
        if desk.fclip.is_some() {
            items.push((s("Joylaş"), CAct::Paste(s("~"))));
        }
        items.push((s("Sep"), CAct::Sep));
        items.push((s("Terminal"), CAct::App(Kind::Terminal)));
        items.push((s("Sozlamalar"), CAct::App(Kind::Settings)));
    }
    Some(Ctx { x: cx, y: cy, items })
}

/// Kontekst menyusi joylaşuvi: (x, y, eni, [(y0, y1)]).
fn ctx_layout(c: &Ctx) -> (usize, usize, usize, Vec<(usize, usize)>) {
    let (sw, sh) = gfx::size();
    let u = body();
    let w = c.items.iter().map(|(n, _)| gfx::text_width(n, small())).max().unwrap_or(0).max(u * 6) + u * 2;
    let h: usize = c.items.iter().map(|(_, a)| if matches!(a, CAct::Sep) { u / 2 } else { u * 3 / 2 }).sum::<usize>() + u / 2;
    let x = if c.y == usize::MAX { c.x.saturating_sub(w / 2) } else { c.x }.min(sw.saturating_sub(w + 2));
    let y = if c.y == usize::MAX {
        // dok ustida
        let (_, dy, _, _, _, _) = dock_geom(sw, sh);
        dy.saturating_sub(h + u / 2)
    } else {
        c.y.min(sh.saturating_sub(h + 2))
    };
    let mut yy = y + u / 4;
    let mut rows = Vec::new();
    for (_, a) in &c.items {
        let hh = if matches!(a, CAct::Sep) { u / 2 } else { u * 3 / 2 };
        rows.push((yy, yy + hh));
        yy += hh;
    }
    (x, y, w, rows)
}

fn draw_ctx(c: &Ctx, mx: usize, my: usize) {
    let u = body();
    let (x, y, w, rows) = ctx_layout(c);
    let h = rows.last().map(|r| r.1).unwrap_or(y) + u / 4 - y;
    gfx::shadow(x, y, w, h, u / 2, 10);
    fill_round_rect_a(x, y, w, h, u / 2, 0x1a2131, 248);
    gfx::round_outline(x, y, w, h, u / 2, 1, 0x34405a);
    for ((name, act), (y0, y1)) in c.items.iter().zip(rows.iter()) {
        if matches!(act, CAct::Sep) {
            fill_rect(x + u / 2, (y0 + y1) / 2, w - u, 1, 0x34405a);
            continue;
        }
        let hover = mx >= x && mx < x + w && my >= *y0 && my < *y1;
        if hover {
            fill_round_rect_a(x + u / 4, *y0, w - u / 2, y1 - y0, u / 3, accent(), 230);
        }
        let col = if matches!(act, CAct::Delete(_) | CAct::Purge(_) | CAct::EmptyTrash) && !hover { 0xff6b61 } else if hover { OQ } else { 0xe1e8f2 };
        gfx::draw_text(x + u, y0 + (y1 - y0 - small()) / 2, name, col, small());
    }
}

/// Kontekst menyusiga bosiş: element — bajaradi; taşqarisi — yopadi.
fn ctx_click(desk: &mut Desk, windows: &mut Vec<Window>, cx: usize, cy: usize, opened: &mut usize) -> bool {
    let Some(c) = desk.ctx.take() else { return false };
    let (x, _, w, rows) = ctx_layout(&c);
    if cx >= x && cx < x + w {
        if let Some(k) = rows.iter().position(|r| cy >= r.0 && cy < r.1) {
            let act = c.items[k].1.clone();
            if matches!(act, CAct::Sep) {
                desk.ctx = Some(c);
                return true;
            }
            ctx_exec(act, desk, windows, opened);
        }
    }
    true
}

fn reload_files(windows: &mut [Window], id: usize) {
    if let Some(w) = windows.iter_mut().find(|w| w.id == id) {
        let p = w.path.clone();
        load_dir(w, &p);
    }
}

fn ctx_exec(act: CAct, desk: &mut Desk, windows: &mut Vec<Window>, opened: &mut usize) {
    match act {
        CAct::Open(p) => {
            let is_dir = fs::list(&p).is_ok();
            if is_dir {
                menu_act(MAct::Path(p), windows, opened);
            } else {
                open_file(windows, &p, *opened);
                *opened += 1;
            }
        }
        CAct::Nav(p, id) => {
            if let Some(w) = windows.iter_mut().find(|w| w.id == id) {
                load_dir(w, &p);
            }
        }
        CAct::SetWall(p) => {
            let name = String::from(p.rsplit('/').next().unwrap_or(""));
            *crate::config::UI_WALL_PATH.lock() = p;
            crate::config::UI_WALL.store(WALL_CUSTOM as u8, Ordering::Relaxed);
            let _ = crate::config::save_current();
            notify("Fon özgartirildi", &name, 0x2fbf5f);
        }
        CAct::Delete(p) => {
            match to_trash(&p) {
                Ok(n) => notify("Savatga tashlandi", &n, 0xff9f0a),
                Err(e) => notify("Savatga tashlab bölmadi", &e, 0xff453a),
            }
            reload_all_files(windows);
            desk.icons = home_icons();
        }
        CAct::Rename(id, row) => {
            if let Some(w) = windows.iter_mut().find(|w| w.id == id) {
                if let Some(r) = w.rows.get(row) {
                    w.fsel = Some(row);
                    w.rename = Some(r.0.clone());
                }
            }
        }
        CAct::Props(p) => {
            open_props(windows, &p, *opened);
            *opened += 1;
        }
        CAct::Copy(p, cut) => clip_set(desk, p, cut),
        CAct::TermCopy(id) => {
            if let Some(w) = windows.iter_mut().find(|w| w.id == id) {
                term_copy(w);
            }
        }
        CAct::TermPaste(id) => {
            if let Some(w) = windows.iter_mut().find(|w| w.id == id) {
                term_paste(w);
            }
        }
        CAct::Paste(dir) => paste_into(windows, desk, &dir),
        CAct::Restore(n) => {
            match trash_restore(&n) {
                Ok(dest) => notify("Tiklandi", &dest, 0x2fbf5f),
                Err(e) => notify("Tiklab bölmadi", &e, 0xff453a),
            }
            reload_all_files(windows);
            desk.icons = home_icons();
        }
        CAct::Purge(n) => {
            match trash_purge(&n) {
                Ok(()) => notify("Butunlay öçirildi", &n, 0xff453a),
                Err(e) => notify("Öçirib bölmadi", &e, 0xff453a),
            }
            reload_all_files(windows);
        }
        CAct::EmptyTrash => {
            let n = empty_trash();
            notify("Savat böşatildi", &alloc::format!("{} ta element butunlay öçirildi", n), 0xff453a);
            reload_all_files(windows);
        }
        CAct::NewFolder(dir, id) => {
            let mut n = 1;
            let path = loop {
                let name = if n == 1 { String::from("Yangi papka") } else { alloc::format!("Yangi papka {}", n) };
                let p = path_join(&dir, &name);
                if fs::node_of(&p).is_err() {
                    break p;
                }
                n += 1;
                if n > 99 {
                    return;
                }
            };
            match fs::mkdir(&path) {
                Ok(_) => {
                    let _ = fs::commit();
                    notify("Papka yaratildi", path.rsplit('/').next().unwrap_or(""), 0x2f88ff);
                }
                Err(e) => notify("Papka yaratib bölmadi", &alloc::format!("{:?}", e), 0xff9f0a),
            }
            reload_files(windows, id);
            desk.icons = home_icons();
        }
        CAct::Refresh(id) => reload_files(windows, id),
        CAct::Focus(k) => {
            if let Some(j) = windows.iter().rposition(|w| win_of_launcher(w, k)) {
                let mut w = windows.remove(j);
                w.hidden = false;
                windows.push(w);
            }
        }
        CAct::CloseApp(k) => {
            let mut i = 0;
            while i < windows.len() {
                if win_of_launcher(&windows[i], k) {
                    let mut w = windows.remove(i);
                    close_terminal(&mut w);
                } else {
                    i += 1;
                }
            }
        }
        CAct::App(k) => menu_act(MAct::Open(k), windows, opened),
        CAct::WallSettings => {
            let mut w = new_window(Kind::Settings, *opened);
            w.tab = 1;
            *opened += 1;
            windows.push(w);
        }
        CAct::Sep => {}
    }
}

// ---------------- Tezkor qidiruv (Alt+Space) ----------------

#[derive(Clone)]
enum SAct {
    App(Kind),
    Dir(String),
    File(String),
    Calc,
    Reboot,
    Shutdown,
}

struct Search {
    q: String,
    sel: usize,
    res: Vec<(String, String, SAct)>, // (nom, izoh, amal)
}

const SEARCH_APPS: [(&str, Kind); 15] = [
    ("Terminal", Kind::Terminal),
    ("Fayllar", Kind::Files),
    ("Matn muharriri", Kind::Editor),
    ("Soat", Kind::Clock),
    ("Musiqa", Kind::Music),
    ("Video", Kind::Video),
    ("Rasmlar", Kind::Image),
    ("Brauzer", Kind::Browser),
    ("Sozlamalar", Kind::Settings),
    ("Zamin OS haqida", Kind::About),
    ("Savat", Kind::Trash),
    ("Kalkulyator", Kind::Calc),
    ("Tizim monitori", Kind::Monitor),
    ("Boşqotirma", Kind::Puzzle),
    ("Chizma", Kind::Paint),
];

/// Uy papkasidagi fayl va papkalar (çuqurlik ≤ 3).
fn collect_files(path: &str, depth: usize, out: &mut Vec<(String, String, bool)>) {
    if depth > 3 || out.len() > 400 {
        return;
    }
    for e in fs::list(path).unwrap_or_default() {
        if e.name.starts_with('.') {
            continue;
        }
        let p = path_join(path, &e.name);
        out.push((e.name.clone(), p.clone(), e.is_dir));
        if e.is_dir {
            collect_files(&p, depth + 1, out);
        }
    }
}

/// Oddiy hisoblaş: + - * / ( ) va kasrlar. Natija yoki None.
fn calc(expr: &str) -> Option<f64> {
    let b: Vec<u8> = expr.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if b.is_empty() || !b.iter().any(|c| b"+-*/".contains(c)) || !b.iter().all(|c| b"0123456789.+-*/()".contains(c)) {
        return None;
    }
    fn num(b: &[u8], i: &mut usize) -> Option<f64> {
        if *i < b.len() && b[*i] == b'(' {
            *i += 1;
            let v = sum(b, i)?;
            if *i < b.len() && b[*i] == b')' {
                *i += 1;
                return Some(v);
            }
            return None;
        }
        if *i < b.len() && b[*i] == b'-' {
            *i += 1;
            return num(b, i).map(|v| -v);
        }
        let st = *i;
        while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == b'.') {
            *i += 1;
        }
        let txt = core::str::from_utf8(&b[st..*i]).ok()?;
        let (ip, fp) = txt.split_once('.').unwrap_or((txt, ""));
        if ip.is_empty() && fp.is_empty() {
            return None;
        }
        let mut v = 0f64;
        for c in ip.bytes() {
            v = v * 10.0 + (c - b'0') as f64;
        }
        let mut sc = 0.1f64;
        for c in fp.bytes() {
            v += (c - b'0') as f64 * sc;
            sc *= 0.1;
        }
        Some(v)
    }
    fn prod(b: &[u8], i: &mut usize) -> Option<f64> {
        let mut v = num(b, i)?;
        while *i < b.len() && (b[*i] == b'*' || b[*i] == b'/') {
            let op = b[*i];
            *i += 1;
            let r = num(b, i)?;
            v = if op == b'*' { v * r } else if r == 0.0 { return None } else { v / r };
        }
        Some(v)
    }
    fn sum(b: &[u8], i: &mut usize) -> Option<f64> {
        let mut v = prod(b, i)?;
        while *i < b.len() && (b[*i] == b'+' || b[*i] == b'-') {
            let op = b[*i];
            *i += 1;
            let r = prod(b, i)?;
            v = if op == b'+' { v + r } else { v - r };
        }
        Some(v)
    }
    let mut i = 0;
    let v = sum(&b, &mut i)?;
    if i == b.len() { Some(v) } else { None }
}

fn fmt_num(v: f64) -> String {
    if v == (v as i64) as f64 && v.abs() < 1e15 {
        alloc::format!("{}", v as i64)
    } else {
        let s = alloc::format!("{:.6}", v);
        String::from(s.trim_end_matches('0').trim_end_matches('.'))
    }
}

/// Soʻrov böyiça natijalar: hisob, ilovalar, tizim amallari, papka/fayllar.
fn search_results(q: &str) -> Vec<(String, String, SAct)> {
    let mut out = Vec::new();
    let ql = q.trim().to_lowercase();
    if ql.is_empty() {
        for (n, k) in SEARCH_APPS.iter().take(6) {
            out.push((String::from(*n), String::from("Ilova"), SAct::App(*k)));
        }
        return out;
    }
    if let Some(v) = calc(q) {
        out.push((alloc::format!("= {}", fmt_num(v)), alloc::format!("Hisob: {}", q.trim()), SAct::Calc));
    }
    let score = |name: &str| -> Option<u8> {
        let n = name.to_lowercase();
        if n.starts_with(&ql) {
            Some(0)
        } else if n.contains(&ql) {
            Some(1)
        } else {
            None
        }
    };
    let mut apps: Vec<(u8, &str, Kind)> =
        SEARCH_APPS.iter().filter_map(|(n, k)| score(n).map(|sc| (sc, *n, *k))).collect();
    apps.sort_by_key(|a| a.0);
    for (_, n, k) in apps {
        out.push((String::from(n), String::from("Ilova"), SAct::App(k)));
    }
    for (n, a) in [("Qayta yuklaş", SAct::Reboot), ("Öçiriş", SAct::Shutdown)] {
        if score(n).is_some() {
            out.push((String::from(n), String::from("Tizim"), a));
        }
    }
    let mut files = Vec::new();
    collect_files("~", 0, &mut files);
    let mut hits: Vec<(u8, String, String, bool)> =
        files.into_iter().filter_map(|(n, p, d)| score(&n).map(|sc| (sc, n, p, d))).collect();
    hits.sort_by_key(|h| h.0);
    for (_, n, p, d) in hits {
        out.push((n, p.clone(), if d { SAct::Dir(p) } else { SAct::File(p) }));
    }
    out.truncate(8);
    out
}

fn search_geo(n: usize) -> (usize, usize, usize, usize, usize) {
    let (sw, sh) = gfx::size();
    let u = body();
    let w = (u * 30).min(sw - u * 2);
    let bar = u * 5 / 2;
    let row = u * 2;
    let h = bar + if n > 0 { n * row + u / 2 } else { 0 };
    ((sw - w) / 2, sh / 5, w, h, row)
}

fn draw_search(s: &Search) {
    let u = body();
    let (x, y, w, h, row) = search_geo(s.res.len());
    gfx::shadow(x, y, w, h, u, 16);
    fill_round_rect_a(x, y, w, h, u, 0x161d2b, 248);
    gfx::round_outline(x, y, w, h, u, 1, 0x3a4660);
    let bar = u * 5 / 2;
    // lupa
    let (lx, ly) = (x + u * 3 / 2, y + bar / 2);
    let lr = u / 2;
    gfx::fill_circle(lx, ly, lr, 0x9fb0c3);
    gfx::fill_circle(lx, ly, lr * 2 / 3, 0x161d2b);
    gfx::fill_poly(
        &[
            ((lx + lr / 2) as f32, (ly + lr / 2 + 2) as f32),
            ((lx + lr / 2 + 2) as f32, (ly + lr / 2) as f32),
            ((lx + lr * 3 / 2) as f32, (ly + lr * 3 / 2 - 1) as f32),
            ((lx + lr * 3 / 2 - 1) as f32, (ly + lr * 3 / 2) as f32),
        ],
        0x9fb0c3,
    );
    let tx = x + u * 3;
    let big = small() * 6 / 5;
    let ty = y + (bar - big) / 2;
    if s.q.is_empty() {
        gfx::draw_text(tx, ty, "Ilova, fayl yoki hisob…", 0x6f7f95, big);
        fill_rect(tx, ty, 2, big + 2, 0x63a8ff);
    } else {
        let ex = gfx::draw_text(tx, ty, &s.q, OQ, big);
        fill_rect(ex + 1, ty, 2, big + 2, 0x63a8ff);
    }
    if s.res.is_empty() {
        return;
    }
    fill_rect(x + u / 2, y + bar, w - u, 1, 0x2a3346);
    for (k, (name, sub, act)) in s.res.iter().enumerate() {
        let ry = y + bar + u / 4 + k * row;
        if k == s.sel {
            fill_round_rect_a(x + u / 3, ry, w - u * 2 / 3, row, u / 2, accent(), 220);
        }
        let isz = row * 3 / 4;
        let (ix, iy) = (x + u, ry + (row - isz) / 2);
        match act {
            SAct::App(kd) => {
                let col = LAUNCHERS.iter().find(|l| l.kind == *kd).map(|l| l.color).unwrap_or(menu_kind_color(*kd));
                draw_icon(*kd, col, ix, iy, isz);
            }
            SAct::Dir(_) => big_icon(FKind::Dir, name, ix, iy, isz),
            SAct::File(_) => big_icon(FKind::of(name, false), name, ix, iy, isz),
            SAct::Calc => {
                gfx::fill_round_rect(ix, iy, isz, isz, isz / 4, 0xff9f0a);
                gfx::draw_text_centered(ix + isz / 2, iy + isz / 8, "=", OQ, isz * 3 / 4);
            }
            SAct::Reboot | SAct::Shutdown => {
                gfx::fill_circle(ix + isz / 2, iy + isz / 2, isz / 2, if matches!(act, SAct::Shutdown) { 0xff453a } else { 0xff9f0a });
            }
        }
        let nx = ix + isz + u * 2 / 3;
        let nw = w.saturating_sub(isz + u * 3);
        gfx::draw_text(nx, ry + (row - small()) / 2, &fit_text(name, nw / 2 + nw / 4, small()), OQ, small());
        let sw2 = gfx::text_width(&fit_text(sub, nw / 2, small() * 4 / 5), small() * 4 / 5);
        gfx::draw_text(
            (x + w).saturating_sub(sw2 + u),
            ry + (row - small() * 4 / 5) / 2,
            &fit_text(sub, nw / 2, small() * 4 / 5),
            if k == s.sel { 0xdbe6ff } else { 0x6f7f95 },
            small() * 4 / 5,
        );
    }
}

/// Qidiruv natijasini bajaradi.
fn search_exec(act: SAct, windows: &mut Vec<Window>, opened: &mut usize) {
    match act {
        SAct::App(k) => menu_act(MAct::Open(k), windows, opened),
        SAct::Dir(p) => menu_act(MAct::Path(p), windows, opened),
        SAct::File(p) => {
            open_file(windows, &p, *opened);
            *opened += 1;
        }
        SAct::Reboot => menu_act(MAct::Reboot, windows, opened),
        SAct::Shutdown => menu_act(MAct::Shutdown, windows, opened),
        SAct::Calc => {}
    }
}

fn open_search(desk: &mut Desk) {
    desk.menu = None;
    desk.notif_open = false;
    desk.quick = None;
    desk.search = Some(Search { q: String::new(), sel: 0, res: search_results("") });
}

// ---------------- Bildirişnomalar ----------------

struct Toast {
    title: String,
    body: String,
    color: Color,
    t0: u64,
}

const TOAST_MS: u64 = 4500;
const SLIDE_MS: u64 = 280;

static NOTIFY_Q: crate::sync::SpinLock<Vec<(String, String, Color)>> = crate::sync::SpinLock::new(Vec::new());

/// Bildirişnoma yuborish (yadroning istalgan joyidan; GUI keyingi kadrda körsatadi).
pub fn notify(title: &str, body: &str, color: Color) {
    let mut q = NOTIFY_Q.lock();
    if q.len() < 16 {
        q.push((String::from(title), String::from(body), color));
    }
}

fn toast_geo(sw: usize, k: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (tw, th) = (u * 16, u * 3);
    (sw.saturating_sub(tw + u / 2), menubar_h() + u / 2 + k * (th + u / 2), tw, th)
}

/// Ekrandagi bildirişnomalar (öngdan sirpanib kiradi va çiqadi).
fn draw_toasts(desk: &Desk) {
    let (sw, _) = gfx::size();
    let u = body();
    let now = crate::timer::uptime_ms();
    for (k, t) in desk.toasts.iter().enumerate() {
        let (x0, y, w, h) = toast_geo(sw, k);
        let age = now.saturating_sub(t.t0);
        let slide = if age < SLIDE_MS {
            1.0 - age as f32 / SLIDE_MS as f32
        } else if age > TOAST_MS - SLIDE_MS {
            (age - (TOAST_MS - SLIDE_MS)) as f32 / SLIDE_MS as f32
        } else {
            0.0
        };
        let e = slide * slide;
        let x = x0 + ((w + u) as f32 * e) as usize;
        if x >= sw {
            continue;
        }
        gfx::shadow(x, y, w, h, u / 2, 10);
        fill_round_rect_a(x, y, w, h, u / 2, 0x1c2434, 245);
        gfx::round_outline(x, y, w, h, u / 2, 1, 0x3a4660);
        let isz = u * 3 / 2;
        gfx::fill_round_rect(x + u / 2, y + (h - isz) / 2, isz, isz, isz / 4, t.color);
        zamin_logo(x + u / 2 + isz / 2, y + h / 2, isz * 3 / 5);
        let tx = x + u + isz;
        let tw = w.saturating_sub(isz + u * 3 / 2);
        gfx::draw_text(tx, y + u / 3, &fit_text(&t.title, tw, small()), OQ, small());
        gfx::draw_text(tx, y + u / 3 + small() + u / 4, &fit_text(&t.body, tw, small() * 9 / 10), 0xaebccf, small() * 9 / 10);
        gfx::draw_text(x + w - u * 2, y + u / 3, "hozir", 0x6f7f95, small() * 4 / 5);
    }
}

/// Menyu panelida sana uçun ajratilgan joyning çap çeti: eng keng sana
/// ("<hafta kuni>, 28-<oy> 00:00") kengligi — holat belgilari vaqtga qarab siljimaydi
/// (scripts/agent/zgeom.py dagi status_rx bilan bir xil).
fn status_rx(sw: usize) -> usize {
    let px = small();
    let wd = (0..7).map(|i| gfx::text_width(["Duş", "Seş", "Çor", "Pay", "Jum", "Şan", "Yak"][i], px)).max().unwrap_or(0);
    let mn = (1..=12).map(|m| gfx::text_width(month_name(m), px)).max().unwrap_or(0);
    let slot = wd + mn + gfx::text_width(", 28- 00:00", px);
    sw.saturating_sub(slot + body())
}

/// Holat belgisi markazi (x): 0 — batareya, 1 — karnay, 2 — Wi‑Fi, 3 — qoʻngʻiroq, 4 — lupa.
fn status_x(sw: usize, k: usize) -> usize {
    status_rx(sw).saturating_sub(body() + (k + 1) * (small() * 3 / 2))
}

/// Qoʻngʻiroq belgisi markazi (menyu panelida, sanadan çapda).
fn bell_pos(sw: usize) -> (usize, usize) {
    (status_x(sw, 3), menubar_h() / 2)
}

fn notif_panel_geo(sw: usize, n: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let pw = u * 17;
    let ph = u * 2 + n.max(1) * (u * 3 + u / 3) + u / 2;
    (sw.saturating_sub(pw + u / 2), menubar_h() + 3, pw, ph)
}

/// Bildirişnomalar markazi: oxirgi xabarlar (yangisi tepada).
fn draw_notif_panel(desk: &Desk) {
    let (sw, _) = gfx::size();
    let u = body();
    let n = desk.history.len().min(6);
    let (x, y, w, h) = notif_panel_geo(sw, n);
    gfx::shadow(x, y, w, h, u / 2, 12);
    fill_round_rect_a(x, y, w, h, u / 2, 0x151c2a, 248);
    gfx::round_outline(x, y, w, h, u / 2, 1, 0x34405a);
    gfx::draw_text(x + u, y + u / 2, "Bildirişnomalar", OQ, small());
    if n > 0 {
        let cw = gfx::text_width("Tozalaş", small() * 9 / 10);
        gfx::draw_text(x + w - cw - u, y + u / 2, "Tozalaş", 0x63a8ff, small() * 9 / 10);
    } else {
        gfx::draw_text_centered(x + w / 2, y + u * 2 + u, "Bildirişnomalar yöq", 0x6f7f95, small());
    }
    for (k, (t, b, c, tm)) in desk.history.iter().rev().take(6).enumerate() {
        let iy = y + u * 2 + k * (u * 3 + u / 3);
        fill_round_rect_a(x + u / 2, iy, w - u, u * 3, u / 2, 0xffffff, 14);
        let isz = u * 5 / 4;
        gfx::fill_round_rect(x + u, iy + (u * 3 - isz) / 2, isz, isz, isz / 4, *c);
        let tx = x + u * 3 / 2 + isz;
        let tw = w.saturating_sub(isz + u * 4);
        gfx::draw_text(tx, iy + u / 3, &fit_text(t, tw, small() * 9 / 10), OQ, small() * 9 / 10);
        gfx::draw_text(tx, iy + u / 3 + small(), &fit_text(b, tw, small() * 4 / 5), 0x9fb0c3, small() * 4 / 5);
        let tmw = gfx::text_width(tm, small() * 4 / 5);
        gfx::draw_text(x + w - u - tmw, iy + u / 3, tm, 0x6f7f95, small() * 4 / 5);
    }
}

/// Qidiruvga oid bosiş: natija — bajaradi, taşqarisi — yopadi, lupa — oçadi.
fn search_click(desk: &mut Desk, windows: &mut Vec<Window>, cx: usize, cy: usize, opened: &mut usize) -> bool {
    if let Some(s) = &desk.search {
        let (x, y, w, h, row) = search_geo(s.res.len());
        if cx >= x && cx < x + w && cy >= y && cy < y + h {
            let bar = body() * 5 / 2;
            if cy >= y + bar + body() / 4 {
                let k = (cy - y - bar - body() / 4) / row;
                if let Some((_, _, a)) = s.res.get(k).cloned() {
                    desk.search = None;
                    search_exec(a, windows, opened);
                }
            }
            return true;
        }
        desk.search = None;
        return true;
    }
    let (sw, _) = gfx::size();
    let (bx, _) = bell_pos(sw);
    let mx = bx.saturating_sub(small() * 3 / 2);
    if cy < menubar_h() && cx + body() * 2 / 3 >= mx && cx <= mx + body() * 2 / 3 {
        open_search(desk);
        return true;
    }
    false
}

/// Bildirişnoma qatlamiga bosiş (toast, qoʻngʻiroq, panel). Bosildi — true.
fn notif_click(desk: &mut Desk, cx: usize, cy: usize) -> bool {
    let (sw, _) = gfx::size();
    let u = body();
    if desk.notif_open {
        let n = desk.history.len().min(6);
        let (x, y, w, h) = notif_panel_geo(sw, n);
        if cx >= x && cx < x + w && cy >= y && cy < y + h {
            if n > 0 && cy < y + u * 2 && cx >= x + w - u * 5 {
                desk.history.clear(); // "Tozalaş"
            }
            return true;
        }
        desk.notif_open = false;
        return true;
    }
    let (bx, by) = bell_pos(sw);
    if cy < menubar_h() && cx + u >= bx && cx <= bx + u {
        let _ = by;
        desk.notif_open = true;
        desk.menu = None;
        desk.quick = None;
        return true;
    }
    for k in 0..desk.toasts.len() {
        let (x, y, w, h) = toast_geo(sw, k);
        if cx >= x && cx < x + w && cy >= y && cy < y + h {
            desk.toasts.remove(k); // bosilgan xabar yopiladi
            return true;
        }
    }
    false
}

// ---------------- Zamin paneli: tezkor sozlamalar (holat belgilaridan) ----------------

type T3 = crate::i18n::Text;
fn tr(t: &T3) -> &'static str {
    crate::i18n::pick(t)
}

const Q_TITLE: T3 = ["Tezkor sozlamalar", "Быстрые настройки", "Quick settings"];
const Q_SOUND: T3 = ["Övoz", "Звук", "Sound"];
const Q_MUTED: T3 = ["Övozsiz", "Без звука", "Muted"];
const Q_NET: T3 = ["Tarmoq", "Сеть", "Network"];
const Q_IP: T3 = ["IP manzil", "IP-адрес", "IP address"];
const Q_MODE: T3 = ["Rejim", "Режим", "Mode"];
const Q_STATIC: T3 = ["Statik", "Статический", "Static"];
const Q_GW: T3 = ["Şlyuz", "Шлюз", "Gateway"];
const Q_NONET: T3 = ["Ulanmagan", "Не подключено", "Not connected"];
const Q_NETSET: T3 = ["Tarmoq sozlamalari…", "Настройки сети…", "Network settings…"];
const Q_THEME: T3 = ["Mavzu rangi", "Цвет темы", "Accent color"];
const Q_LOCK: T3 = ["Qulflaş", "Блокировать", "Lock"];
const Q_REBOOT: T3 = ["Qayta yuklaş", "Перезагрузка", "Restart"];
const Q_OFF: T3 = ["Öçiriş", "Выключить", "Shut down"];
const Q_ASK_LOCK: T3 = ["Ekran qulflansinmi?", "Заблокировать экран?", "Lock the screen?"];
const Q_ASK_REBOOT: T3 = ["Kompyuter qayta yuklansinmi?", "Перезагрузить компьютер?", "Restart the computer?"];
const Q_ASK_OFF: T3 = ["Kompyuter öçirilsinmi?", "Выключить компьютер?", "Shut down the computer?"];
const Q_CANCEL: T3 = ["Bekor qiliş", "Отмена", "Cancel"];
const Q_HINT: T3 = ["Tab — keyingi · Enter — tanlaş · Esc — yopiş", "Tab — далее · Enter — выбор · Esc — закрыть", "Tab — next · Enter — select · Esc — close"];

/// Panel elementlari (klaviatura fokusi şu tartibda yuradi).
#[derive(Clone, Copy, PartialEq, Eq)]
enum QItem {
    Mute,
    Slider,
    NetLink,
    Accent(usize),
    Lock,
    Reboot,
    Off,
    Cancel,
    Confirm,
}

/// Oçiq panel holati: klaviatura fokusi (elementlar röyxatidagi indeks) va tasdiq kutilayotgan amal.
struct Quick {
    focus: Option<usize>,
    confirm: Option<QItem>,
}

/// Panel geometriyasi (scripts/agent/zgeom.py dagi quick_geo bilan bir xil).
struct QGeo {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    sound_y: usize,
    net_y: usize,
    theme_y: usize,
    power_y: usize,
    items: Vec<(QItem, (usize, usize, usize, usize))>,
}

/// Qulf ekranini oçiş söralgan (asosiy tsikl bajaradi).
static LOCK_REQ: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
/// Panel övoz slayderi sudralayotganmi.
static QUICK_DRAG: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

fn quick_geo(q: &Quick) -> QGeo {
    let (sw, _) = gfx::size();
    let u = body();
    let pw = (u * 19).min(sw.saturating_sub(u));
    let x = sw.saturating_sub(pw + u / 2);
    let y = menubar_h() + 3;
    let pad = u;
    let iw = pw - pad * 2;
    let mut items = Vec::new();
    // sarlavha
    let sound_y = y + u / 2 + small() + u * 2 / 3;
    // Övoz: [karnay tugmasi] [slayder] [foiz]
    let ry = sound_y + small() * 9 / 10 + u / 3;
    let bh = u * 3 / 2;
    items.push((QItem::Mute, (x + pad, ry, bh, bh)));
    let kr = u * 2 / 3;
    let pctw = gfx::text_width("100%", small()) + u / 2;
    let tx = x + pad + bh + u * 2 / 3 + kr;
    let tw = (x + pw - pad).saturating_sub(pctw + kr + tx);
    items.push((QItem::Slider, (tx, ry, tw, bh)));
    // Tarmoq: sarlavha + 3 qator + havola
    let net_y = ry + bh + u * 2 / 3 + u / 2;
    let row = small() * 9 / 10 + u / 3;
    let ly = net_y + small() + u / 2 + row * 3 + u / 4;
    items.push((QItem::NetLink, (x + pad, ly, iw, u * 3 / 2)));
    // Mavzu rangi: 6 ta namuna
    let theme_y = ly + u * 3 / 2 + u * 2 / 3 + u / 2;
    let sy = theme_y + small() + u / 2;
    let d = u * 5 / 4;
    let gap = iw.saturating_sub(d * ACCENTS.len()) / (ACCENTS.len() - 1);
    for i in 0..ACCENTS.len() {
        items.push((QItem::Accent(i), (x + pad + i * (d + gap), sy, d, d)));
    }
    // Quvvat: uç tugma yoki tasdiq (savol + Bekor / Ha)
    let power_y = sy + d + u * 2 / 3 + u / 2;
    let mut yy = power_y;
    if q.confirm.is_some() {
        yy += small() + u / 2;
        let bw = (iw - u / 2) / 2;
        items.push((QItem::Cancel, (x + pad, yy, bw, u * 3 / 2)));
        items.push((QItem::Confirm, (x + pad + bw + u / 2, yy, bw, u * 3 / 2)));
        yy += u * 3 / 2;
    } else {
        let g = u / 2;
        let bw = (iw - g * 2) / 3;
        for (k, it) in [QItem::Lock, QItem::Reboot, QItem::Off].iter().enumerate() {
            items.push((*it, (x + pad + k * (bw + g), yy, bw, u * 3)));
        }
        yy += u * 3;
    }
    let h = yy + u / 2 + small() * 4 / 5 + u / 2 - y;
    QGeo { x, y, w: pw, h, sound_y, net_y, theme_y, power_y, items }
}

/// Holat belgilaridan biri (batareya, karnay, Wi‑Fi) bosildimi?
fn quick_icon_at(cx: usize, cy: usize) -> bool {
    let (sw, _) = gfx::size();
    let r = small() * 2 / 3;
    cy < menubar_h() && (0..3).any(|k| {
        let ix = status_x(sw, k);
        cx + r >= ix && cx <= ix + r
    })
}

fn quick_open(desk: &mut Desk) {
    desk.quick = Some(Quick { focus: None, confirm: None });
    desk.notif_open = false;
    desk.menu = None;
    desk.search = None;
    desk.ctx = None;
}

/// Kursor x boʻyiça övoz balandligi (panel slayderi).
fn quick_vol_from(g: &QGeo, cx: usize) {
    if let Some((_, (tx, _, tw, _))) = g.items.iter().find(|it| it.0 == QItem::Slider) {
        let v = (cx.saturating_sub(*tx) * 100 + tw / 2) / (*tw).max(1);
        crate::audio::sound::set_volume(v.min(100) as u8);
    }
}

/// Panelga oid bosiş. Bosildi — true (taşqarisiga bosiş panelni yopadi).
fn quick_click(desk: &mut Desk, windows: &mut Vec<Window>, cx: usize, cy: usize, opened: &mut usize) -> bool {
    let Some(q) = &desk.quick else {
        if quick_icon_at(cx, cy) {
            quick_open(desk);
            return true;
        }
        return false;
    };
    let g = quick_geo(q);
    if cx >= g.x && cx < g.x + g.w && cy >= g.y && cy < g.y + g.h {
        let hit = g.items.iter().position(|(it, (x, y, w, h))| {
            let m = if *it == QItem::Slider { body() * 2 / 3 } else { 0 };
            cx + m >= *x && cx < x + w + m && cy >= *y && cy < y + h
        });
        if let Some(k) = hit {
            let it = g.items[k].0;
            if it == QItem::Slider {
                quick_vol_from(&g, cx);
                QUICK_DRAG.store(true, Ordering::Relaxed);
            } else {
                quick_activate(desk, windows, it, opened, false);
            }
        }
        return true;
    }
    desk.quick = None; // taşqariga (yoki belgining özini qayta) bosiş — yopiladi
    true
}

/// Element amalini bajaradi (siçqon yoki Enter/Space).
fn quick_activate(desk: &mut Desk, windows: &mut Vec<Window>, it: QItem, opened: &mut usize, kbd: bool) {
    let Some(q) = desk.quick.as_mut() else { return };
    match it {
        QItem::Mute => {
            crate::audio::sound::set_muted(!crate::audio::sound::muted());
            let _ = crate::config::save_current();
        }
        QItem::Slider => {}
        QItem::Accent(i) => {
            crate::config::UI_ACCENT.store(i as u8, Ordering::Relaxed);
            let _ = crate::config::save_current();
        }
        QItem::NetLink => {
            desk.quick = None;
            // Sozlamalar oçiq bölsa — old planga, aks holda yangi oyna; Tarmoq bölimi
            let mut w = match windows.iter().rposition(|w| w.kind == Kind::Settings) {
                Some(i) => windows.remove(i),
                None => {
                    *opened += 1;
                    new_window(Kind::Settings, *opened - 1)
                }
            };
            w.hidden = false;
            w.tab = 3;
            w.udlg = None;
            windows.push(w);
        }
        QItem::Lock | QItem::Reboot | QItem::Off => {
            q.confirm = Some(it);
            // klaviaturada fokus xavfsiz "Bekor qiliş" ga tuşadi
            q.focus = if kbd { Some(quick_geo(q).items.iter().position(|e| e.0 == QItem::Cancel).unwrap_or(0)) } else { None };
        }
        QItem::Cancel => {
            let back = q.confirm.take();
            q.focus = if kbd { back.and_then(|b| quick_geo(q).items.iter().position(|e| e.0 == b)) } else { None };
        }
        QItem::Confirm => match q.confirm.take() {
            Some(QItem::Lock) => {
                desk.quick = None;
                LOCK_REQ.store(true, Ordering::Relaxed);
            }
            Some(QItem::Reboot) => {
                desk.quick = None;
                let _ = crate::config::save_current();
                menu_act(MAct::Reboot, windows, opened);
            }
            Some(QItem::Off) => {
                desk.quick = None;
                let _ = crate::config::save_current();
                menu_act(MAct::Shutdown, windows, opened);
            }
            _ => {}
        },
    }
}

/// Panel oçiqligida klaviatura: Tab/Shift+Tab, ↑↓ — fokus, ←→ — övoz (slayderda) yoki
/// qöşni element, Enter/Space — tanlaş, Esc — tasdiqni bekor qiliş yoki panelni yopiş.
fn quick_key(desk: &mut Desk, windows: &mut Vec<Window>, code: u16, shift: bool, opened: &mut usize) {
    let Some(q) = desk.quick.as_mut() else { return };
    let n = quick_geo(q).items.len();
    let cur = q.focus;
    let item = cur.and_then(|f| quick_geo(q).items.get(f).map(|e| e.0));
    let step = |back: bool| -> Option<usize> {
        Some(match cur {
            None if back => n - 1,
            None => 0,
            Some(f) if back => (f + n - 1) % n,
            Some(f) => (f + 1) % n,
        })
    };
    match code {
        1 => {
            if q.confirm.is_some() {
                quick_activate(desk, windows, QItem::Cancel, opened, true);
            } else {
                desk.quick = None;
            }
        }
        15 => q.focus = step(shift),
        103 => q.focus = step(true),
        108 => q.focus = step(false),
        105 | 106 if item == Some(QItem::Slider) => {
            let v = crate::audio::sound::volume() as i32 + if code == 105 { -5 } else { 5 };
            crate::audio::sound::set_volume(v.clamp(0, 100) as u8);
            let _ = crate::config::save_current();
        }
        105 => q.focus = step(true),
        106 => q.focus = step(false),
        28 | 57 => {
            if let Some(it) = item {
                quick_activate(desk, windows, it, opened, true);
            }
        }
        _ => {}
    }
}

/// Quvvat tugmasi belgisi (qulf / qayta yuklaş / öçiriş), markaz (cx, cy), ölçam s.
fn quick_power_icon(it: QItem, cx: usize, cy: usize, s: usize, col: Color) {
    let t = (s / 9).max(2);
    match it {
        QItem::Lock => {
            let bw = s * 2 / 3;
            let bh = s / 2;
            gfx::round_outline(cx - bw / 3, cy - s / 2, bw * 2 / 3, s * 2 / 3, bw / 3, t, col);
            gfx::fill_round_rect(cx - bw / 2, cy - s / 10, bw, bh, s / 8, col);
        }
        QItem::Reboot => {
            let r = s * 2 / 5;
            gfx::round_outline(cx - r, cy - r, r * 2, r * 2, r, t, col);
            // yoy uçidagi strelka: çiziq ustini fon rangida ochiq qoldirib, uçburçak
            let q = s as f32;
            let (ax, ay) = (cx as f32 + q * 0.12, cy as f32 - r as f32);
            gfx::fill_poly(&[(ax - q * 0.02, ay - q * 0.2), (ax + q * 0.24, ay), (ax - q * 0.02, ay + q * 0.2)], col);
        }
        _ => {
            let r = s * 2 / 5;
            gfx::round_outline(cx - r, cy - r, r * 2, r * 2, r, t, col);
            gfx::fill_round_rect(cx - t, cy - r - t, t * 2 + t / 2, r + t, t, 0x1b2333);
            gfx::fill_round_rect(cx - t / 2, cy - r - t / 2, t, r + t / 2, t / 2, col);
        }
    }
}

/// Zamin paneli (tezkor sozlamalar) ni çizadi.
fn draw_quick(desk: &Desk) {
    let Some(q) = &desk.quick else { return };
    let g = quick_geo(q);
    let u = body();
    let (x, y, w, h) = (g.x, g.y, g.w, g.h);
    let r = u * 3 / 4;
    gfx::shadow(x, y, w, h, r, 12);
    fill_round_rect_a(x, y, w, h, r, 0x151c2a, 255);
    gfx::round_outline(x, y, w, h, r, 1, 0x34405a);
    let pad = u;
    let lpx = small() * 9 / 10;
    gfx::draw_text(x + pad, y + u / 2, tr(&Q_TITLE), OQ, small());
    let sep = |yy: usize| fill_rect(x + pad, yy, w - pad * 2, 1, 0x2a3448);
    let focus = q.focus.and_then(|f| g.items.get(f).map(|e| e.0));
    let ring_at = |it: QItem, (bx, by, bw, bh): (usize, usize, usize, usize), rr: usize| {
        if focus == Some(it) {
            gfx::round_outline(bx.saturating_sub(3), by.saturating_sub(3), bw + 6, bh + 6, rr + 3, 2, accent());
        }
    };
    let vol = crate::audio::sound::volume() as usize;
    let muted = crate::audio::sound::muted();
    // Övoz
    gfx::draw_text(x + pad, g.sound_y, tr(&Q_SOUND), 0x9fb0c3, lpx);
    for &(it, rc) in g.items.iter() {
        let (bx, by, bw, bh) = rc;
        match it {
            QItem::Mute => {
                if muted {
                    gfx::fill_round_rect(bx, by, bw, bh, bh / 2, 0xff453a);
                } else {
                    fill_round_rect_a(bx, by, bw, bh, bh / 2, 0xffffff, 30);
                }
                status_speaker(bx + bw / 2 + small() / 10, by + bh / 2, small(), muted || vol == 0);
                ring_at(it, rc, bh / 2);
            }
            QItem::Slider => {
                let th = (u / 3).max(4);
                let ty = by + (bh - th) / 2;
                gfx::fill_round_rect(bx, ty, bw, th, th / 2, 0x2a3346);
                let fw = bw * vol / 100;
                let on = if muted { 0x5a6578 } else { accent() };
                if fw > 0 {
                    gfx::fill_round_rect(bx, ty, fw.max(th), th, th / 2, on);
                }
                let kr = u * 2 / 3;
                if focus == Some(it) {
                    gfx::fill_circle(bx + fw, ty + th / 2, kr + 3, accent());
                }
                gfx::fill_circle(bx + fw, ty + th / 2, kr, OQ);
                gfx::fill_circle(bx + fw, ty + th / 2, kr / 3, on);
                let pct = alloc::format!("{}%", vol);
                gfx::draw_text(bx + bw + kr + u / 3, by + (bh - small()) / 2, &pct, if muted { 0x6f7f95 } else { OQ }, small());
                if muted {
                    let mw = gfx::text_width(tr(&Q_MUTED), small() * 4 / 5);
                    gfx::draw_text((x + w - pad).saturating_sub(mw), g.sound_y, tr(&Q_MUTED), 0xff6b60, small() * 4 / 5);
                }
            }
            QItem::NetLink => {
                if focus == Some(it) {
                    fill_round_rect_a(bx, by, bw, bh, bh / 2, accent(), 60);
                } else {
                    fill_round_rect_a(bx, by, bw, bh, bh / 2, 0xffffff, 18);
                }
                gfx::draw_text(bx + u * 2 / 3, by + (bh - lpx) / 2, tr(&Q_NETSET), 0x63a8ff, lpx);
                ring_at(it, rc, bh / 2);
            }
            QItem::Accent(i) => {
                let rr = bw / 2;
                let (ccx, ccy) = (bx + rr, by + rr);
                if accent() == ACCENTS[i] {
                    gfx::fill_circle(ccx, ccy, rr, OQ);
                    gfx::fill_circle(ccx, ccy, rr.saturating_sub(3), ACCENTS[i]);
                } else {
                    gfx::fill_circle(ccx, ccy, rr.saturating_sub(2), ACCENTS[i]);
                }
                ring_at(it, rc, rr);
            }
            QItem::Lock | QItem::Reboot | QItem::Off => {
                fill_round_rect_a(bx, by, bw, bh, u / 2, 0xffffff, if focus == Some(it) { 40 } else { 20 });
                let col = if it == QItem::Off { 0xff6b60 } else { 0xdbe4f0 };
                quick_power_icon(it, bx + bw / 2, by + bh * 2 / 5, small(), col);
                let lbl = match it {
                    QItem::Lock => tr(&Q_LOCK),
                    QItem::Reboot => tr(&Q_REBOOT),
                    _ => tr(&Q_OFF),
                };
                let fpx = small() * 4 / 5;
                let l = fit_text(lbl, bw.saturating_sub(u / 3), fpx);
                gfx::draw_text_centered(bx + bw / 2, by + bh - fpx - u / 3, &l, 0xdbe4f0, fpx);
                ring_at(it, rc, u / 2);
            }
            QItem::Cancel => {
                fill_round_rect_a(bx, by, bw, bh, bh / 2, 0xffffff, 26);
                gfx::draw_text_centered(bx + bw / 2, by + (bh - lpx) / 2, &fit_text(tr(&Q_CANCEL), bw, lpx), OQ, lpx);
                ring_at(it, rc, bh / 2);
            }
            QItem::Confirm => {
                let (lbl, col) = match q.confirm {
                    Some(QItem::Lock) => (tr(&Q_LOCK), accent()),
                    Some(QItem::Reboot) => (tr(&Q_REBOOT), 0xff9f0a),
                    _ => (tr(&Q_OFF), 0xff453a),
                };
                gfx::fill_round_rect(bx, by, bw, bh, bh / 2, col);
                gfx::draw_text_centered(bx + bw / 2, by + (bh - lpx) / 2, &fit_text(lbl, bw, lpx), OQ, lpx);
                ring_at(it, rc, bh / 2);
            }
        }
    }
    // Tarmoq holati
    sep(g.net_y - u / 2);
    let cfg = crate::net::is_configured();
    gfx::draw_text(x + pad, g.net_y, tr(&Q_NET), 0x9fb0c3, lpx);
    let (st, scol) = if !cfg {
        (tr(&Q_NONET), 0xff9f0a)
    } else if crate::net::is_static_active() {
        (tr(&Q_STATIC), 0x30d158)
    } else {
        ("DHCP", 0x30d158)
    };
    let row = lpx + u / 3;
    let ry0 = g.net_y + small() + u / 2;
    let dash = || String::from("—");
    let rows = [
        (tr(&Q_IP), if cfg { alloc::format!("{}/{}", ip_str(crate::net::our_ip()), crate::net::ipcfg::mask_prefix(crate::net::netmask()).unwrap_or(32)) } else { dash() }),
        (tr(&Q_MODE), String::from(st)),
        (tr(&Q_GW), if cfg { ip_str(crate::net::gateway()) } else { dash() }),
    ];
    for (k, (lb, val)) in rows.iter().enumerate() {
        let yy = ry0 + k * row;
        gfx::draw_text(x + pad, yy, lb, 0x8a9ab0, lpx);
        let vw = gfx::text_width(val, lpx);
        gfx::draw_text((x + w - pad).saturating_sub(vw), yy, val, if k == 1 { scol } else { 0xe1e8f2 }, lpx);
    }
    // Mavzu
    sep(g.theme_y - u / 2);
    gfx::draw_text(x + pad, g.theme_y, tr(&Q_THEME), 0x9fb0c3, lpx);
    // Quvvat / tasdiq
    sep(g.power_y - u / 2);
    if let Some(c) = q.confirm {
        let ask = match c {
            QItem::Lock => tr(&Q_ASK_LOCK),
            QItem::Reboot => tr(&Q_ASK_REBOOT),
            _ => tr(&Q_ASK_OFF),
        };
        gfx::draw_text(x + pad, g.power_y, &fit_text(ask, w - pad * 2, small()), OQ, small());
    }
    let hp = small() * 4 / 5;
    gfx::draw_text(x + pad, y + h - u / 2 - hp, &fit_text(tr(&Q_HINT), w - pad * 2, hp), 0x6f7f95, hp);
}

// ---------------- Ilova almaştirgiç (Alt+Tab) va yorliqlar ----------------

/// Oyna uçun ikona turi va rangi.
fn win_icon(w: &Window) -> (Kind, Color) {
    match w.kind {
        Kind::Audio => (Kind::Audio, 0xff7a2f),
        Kind::Image if crate::video::is_video_ext(&w.path) => (Kind::Video, 0x8257ff),
        k => (k, menu_kind_color(k)),
    }
}

/// Alt+Tab ro'yxati: oynalar yangiligi tartibida (oxirgi faol — birinçi).
fn switcher_list(windows: &[Window]) -> Vec<usize> {
    (0..windows.len()).rev().collect()
}

fn draw_switcher(windows: &[Window], sel: usize) {
    let (sw, sh) = gfx::size();
    let u = body();
    let list = switcher_list(windows);
    let n = list.len().min(10);
    if n == 0 {
        return;
    }
    let isz = u * 4;
    let gap = u;
    let pw = n * isz + (n + 1) * gap;
    let ph = isz + u * 3 + u / 2;
    let (x, y) = ((sw - pw) / 2, (sh - ph) / 2);
    gfx::shadow(x, y, pw, ph, u, 14);
    fill_round_rect_a(x, y, pw, ph, u, 0x141b28, 235);
    gfx::round_outline(x, y, pw, ph, u, 1, 0x3a4660);
    for (k, &wi) in list.iter().take(n).enumerate() {
        let ix = x + gap + k * (isz + gap);
        let iy = y + gap;
        if k == sel % n {
            fill_round_rect_a(ix - u / 3, iy - u / 3, isz + u * 2 / 3, isz + u * 2 / 3, u / 2, 0xffffff, 40);
        }
        let (kind, col) = win_icon(&windows[wi]);
        draw_icon(kind, col, ix, iy, isz);
        if windows[wi].hidden {
            gfx::fill_circle(ix + isz / 2, iy + isz + u / 3, (u / 6).max(2), 0x8a93a6);
        }
    }
    let title = &windows[list[sel % n]].title;
    gfx::draw_text_centered(sw / 2, y + gap + isz + u * 2 / 3, &fit_text(title, pw - u * 2, small()), OQ, small());
}

/// i-oynani old planga oladi (yashirilgan bölsa — dokdan çiqadi).
fn activate_window(windows: &mut Vec<Window>, i: usize, anim: &mut Option<Anim>) {
    if i >= windows.len() {
        return;
    }
    let w = windows.remove(i);
    if w.hidden {
        *anim = Some(Anim { from: dock_rect_for(&w), to: (w.x, w.y, w.w, w.h), t0: crate::timer::uptime_ms(), dur: ANIM_MS, reveal: w.id });
    }
    windows.push(w);
}

/// i-oynani dokka yashiradi (animatsiya bilan).
fn minimize_window(windows: &mut Vec<Window>, i: usize, anim: &mut Option<Anim>) {
    let mut w = windows.remove(i);
    w.hidden = true;
    *anim = Some(Anim { from: (w.x, w.y, w.w, w.h), to: dock_rect_for(&w), t0: crate::timer::uptime_ms(), dur: ANIM_MS, reveal: 0 });
    windows.insert(0, w);
}

/// i-oynani kattalaştiradi yoki oldingi ölçamga qaytaradi.
fn zoom_window(windows: &mut Vec<Window>, i: usize, anim: &mut Option<Anim>) {
    let mut w = windows.remove(i);
    let from = (w.x, w.y, w.w, w.h);
    if let Some((x, y, ww, hh)) = w.saved.take() {
        (w.x, w.y, w.w, w.h) = (x, y, ww, hh);
    } else {
        w.saved = Some((w.x, w.y, w.w, w.h));
        (w.x, w.y, w.w, w.h) = zoom_rect();
    }
    w.hidden = true;
    *anim = Some(Anim { from, to: (w.x, w.y, w.w, w.h), t0: crate::timer::uptime_ms(), dur: ANIM_MS, reveal: w.id });
    windows.push(w);
}

/// Oyna animatsiyasi: "arvoh" töğriburçak bir joydan ikkinçisiga oʻtadi.
#[derive(Clone, Copy)]
struct Anim {
    from: (usize, usize, usize, usize),
    to: (usize, usize, usize, usize),
    t0: u64,
    dur: u64,
    reveal: usize, // tugaganda körsatiladigan oyna id (0 — yöq)
}

const ANIM_MS: u64 = 230;

fn home_icons() -> Vec<String> {
    let mut v: Vec<String> =
        fs::list("~").unwrap_or_default().into_iter().filter(|e| e.is_dir && !e.name.starts_with('.')).map(|e| e.name).collect();
    v.sort();
    v
}

/// Ish stoli ikonasi joyi: (x, y, katak eni, katak boʻyi).
fn desk_icon_rect(i: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (cw, ch) = (u * 5, u * 5);
    (u / 2, menubar_h() + u / 2 + i * ch, cw, ch)
}

/// Ish stoli papka ikonalari (oq yorliq, soyali).
fn draw_desk_icons(desk: &Desk) {
    let u = body();
    let isz = u * 3;
    let px = small() * 9 / 10;
    for (i, name) in desk.icons.iter().enumerate() {
        let (x, y, cw, ch) = desk_icon_rect(i);
        let sel = desk.sel == Some(i);
        if sel {
            fill_round_rect_a(x + (cw - isz) / 2 - u / 4, y + u / 8, isz + u / 2, isz + u / 4, u / 3, 0xffffff, 50);
        }
        big_icon(FKind::Dir, name, x + (cw - isz) / 2, y + u / 4, isz);
        let lbl = fit_text(name, cw - u / 4, px);
        let ty = y + isz + u / 2;
        if sel {
            let lw = gfx::text_width(&lbl, px);
            fill_round_rect(x + cw / 2 - lw / 2 - u / 4, ty - 1, lw + u / 2, px + 4, u / 4, accent());
        } else {
            gfx::draw_text_centered(x + cw / 2 + 1, ty + 1, &lbl, 0x000000, px);
        }
        gfx::draw_text_centered(x + cw / 2, ty, &lbl, OQ, px);
        let _ = ch;
    }
}

/// Ish stoli ikonasiga bosiş: bir marta — tanlaş, ikki marta — oçiş.
fn desk_icon_click(desk: &mut Desk, windows: &mut Vec<Window>, cx: usize, cy: usize, opened: &mut usize) -> bool {
    let hit = (0..desk.icons.len()).find(|&i| {
        let (x, y, cw, ch) = desk_icon_rect(i);
        cx >= x && cx < x + cw && cy >= y && cy < y + ch
    });
    let now = crate::timer::uptime_ms();
    match hit {
        Some(i) => {
            if desk.last_click.1 == i && desk.sel == Some(i) && now.wrapping_sub(desk.last_click.0) < 500 {
                let mut w = new_window(Kind::Files, *opened);
                load_dir(&mut w, &alloc::format!("~/{}", desk.icons[i]));
                *opened += 1;
                let (x, y, cw, _) = desk_icon_rect(i);
                let u = body();
                w.hidden = true;
                desk.anim = Some(Anim {
                    from: (x + (cw - u * 3) / 2, y + u / 4, u * 3, u * 3),
                    to: (w.x, w.y, w.w, w.h),
                    t0: now,
                    dur: ANIM_MS,
                    reveal: w.id,
                });
                windows.push(w);
                desk.sel = None;
            } else {
                desk.sel = Some(i);
            }
            desk.last_click = (now, i);
            true
        }
        None => {
            let had = desk.sel.is_some();
            desk.sel = None;
            had
        }
    }
}

/// Animatsiya arvohini chizadi (easeOutCubic).
fn draw_anim(a: &Anim) {
    let now = crate::timer::uptime_ms();
    let t = (now.saturating_sub(a.t0) as f32 / a.dur as f32).min(1.0);
    let e = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
    let lerp = |p: usize, q: usize| (p as f32 + (q as f32 - p as f32) * e) as usize;
    let (x, y, w, h) = (lerp(a.from.0, a.to.0), lerp(a.from.1, a.to.1), lerp(a.from.2, a.to.2), lerp(a.from.3, a.to.3));
    if w < 4 || h < 4 {
        return;
    }
    let r = radius().min(w / 2).min(h / 2);
    let th = title_h().min(h / 3);
    fill_round_rect_a(x, y, w, h, r, WIN_BODY, 215);
    fill_round_rect_a(x, y, w, th, r, WIN_TITLE, 230);
    gfx::round_outline(x, y, w, h, r, 1, 0x4a5670);
}

/// Oyna uçun dok ikonasining töğriburçagi (yashiriş/qaytariş animatsiyasi).
fn dock_rect_for(w: &Window) -> (usize, usize, usize, usize) {
    let (sw, sh) = gfx::size();
    let i = LAUNCHERS.iter().position(|l| win_of_launcher(w, l.kind)).unwrap_or(LAUNCHERS.len() / 2);
    let (ix, iy, isz) = dock_icon_rect(sw, sh, i);
    (ix, iy, isz, isz)
}

/// Vidjetlar geometriyasi: (px, pw, [y, h] × 4: ob-havo, kalendar, pleer, tizim).
fn widget_geo(w: usize) -> (usize, usize, [(usize, usize); 4]) {
    let u = body();
    let pw = (w / 4).clamp(u * 15, u * 20);
    let px = w.saturating_sub(pw + u);
    let gap = u * 3 / 4;
    let hs = [u * 7, u * 9, u * 5, u * 6];
    let mut y = menubar_h() + u;
    let mut out = [(0, 0); 4];
    for i in 0..4 {
        out[i] = (y, hs[i]);
        y += hs[i] + gap;
    }
    (px, pw, out)
}

/// Kalendar siljişidan (yil, oy).
fn cal_month(off: i32) -> (u64, u64) {
    let t = time::now();
    let m0 = t.year as i64 * 12 + (t.month as i64 - 1) + off as i64;
    ((m0 / 12) as u64, (m0 % 12) as u64 + 1)
}

/// Pleer vidjeti tugmalari: (oldingi, ijro, keyingi) markazlari, y va radius.
fn music_buttons(px: usize, my: usize, mh: usize) -> ([usize; 3], usize, usize) {
    let u = body();
    let tx = px + u + (mh - u * 2) + u;
    let by = my + mh - u * 3 / 2;
    ([tx + u / 2, tx + u * 2, tx + u * 7 / 2], by, u * 3 / 5)
}

/// Öng tomondagi vidjetlar paneli: ob-havo, kalendar, pleer, tizim halqalari.
fn draw_widgets(w: usize, _h: usize, desk: &Desk) {
    let u = body();
    let (px, pw, g) = widget_geo(w);

    // --- Ob-havo ---
    let (py, wh) = g[0];
    widget_card(px, py, pw, wh);
    gfx::draw_text(px + u, py + u, "Toşkent", 0xeaf0f8, small());
    gfx::fill_circle(px + pw - u * 3 / 2, py + u * 5 / 4, (u / 4).max(2), 0x8ab4ff);
    gfx::fill_circle(px + u * 2, py + u * 3, u * 4 / 5, 0xffd36b);
    gfx::fill_round_rect(px + u * 3 / 2, py + u * 3, u * 2, u, u / 2, 0xe7edf6);
    gfx::draw_text(px + u * 9 / 2, py + u * 9 / 5, "16°", 0xffffff, u * 2);
    gfx::draw_text(px + u, py + u * 9 / 2, "Qisman bulutli", 0xaebccf, small());
    gfx::draw_text(px + u, py + u * 11 / 2, "H:19°   L:9°", 0x8ea0b6, small() * 9 / 10);

    // --- Kalendar (oylar almaşadi) ---
    let (py, ch) = g[1];
    widget_card(px, py, pw, ch);
    let (cy_, cm) = cal_month(desk.cal_off);
    let today = time::now();
    let title = alloc::format!("{} {}", month_name(cm), cy_);
    gfx::draw_text(px + u, py + u * 2 / 3, &title, 0xeaf0f8, small());
    // ‹ › tugmalari
    let ay = py + u;
    for (k, ax) in [px + pw - u * 3, px + pw - u * 3 / 2].iter().enumerate() {
        let d = if k == 0 { -1.0f32 } else { 1.0 };
        let (fx, fy) = (*ax as f32, ay as f32);
        let q = u as f32 / 4.0;
        gfx::fill_poly(&[(fx - d * q, fy - q * 1.4), (fx - d * q, fy + q * 1.4), (fx + d * q, fy)], 0xaebccf);
    }
    let cols = 7;
    let cellw = (pw - u) / cols;
    let hdr = ["Du", "Se", "Ço", "Pa", "Ju", "Şa", "Ya"];
    let gy0 = py + u * 2;
    for (i, d) in hdr.iter().enumerate() {
        gfx::draw_text_centered(px + u / 2 + i * cellw + cellw / 2, gy0, d, 0x7f8ea3, small() * 4 / 5);
    }
    let first = weekday_index(cy_, cm, 1);
    let dim = days_in_month(cy_, cm);
    let cellh = (ch - (gy0 - py) - u / 2) / 6;
    for d in 1..=dim {
        let idx = first + (d as usize - 1);
        let (row, col) = (idx / 7, idx % 7);
        let cxp = px + u / 2 + col * cellw + cellw / 2;
        let cyp = gy0 + small() + u / 2 + row * cellh;
        let is_today = desk.cal_off == 0 && d == today.day;
        if is_today {
            gfx::fill_circle(cxp, cyp, (cellh / 2).min(cellw / 2), 0x34c759);
        }
        let col_txt = if is_today { 0x06230f } else if col >= 5 { 0x8ea0b6 } else { 0xd3dcea };
        gfx::draw_text_centered(cxp, cyp.saturating_sub(small() / 2), &alloc::format!("{}", d), col_txt, small() * 4 / 5);
    }

    // --- Pleer ---
    let (py, mh) = g[2];
    widget_card(px, py, pw, mh);
    let asz = mh - u * 2;
    gradient_round_rect(px + u, py + u, asz, asz, u / 3, 0xff8a3d, 0x7a3cff);
    let (nc, ny) = (px + u + asz / 2, py + u + asz / 2);
    gfx::fill_circle(nc - asz / 8, ny + asz / 6, asz / 9, OQ);
    fill_rect(nc - asz / 8 + asz / 9 - 2, ny - asz / 4, (asz / 18).max(2), asz * 5 / 12, OQ);
    fill_rect(nc - asz / 8 + asz / 9 - 2, ny - asz / 4, asz / 4, (asz / 14).max(2), OQ);
    let tx = px + u + asz + u;
    gfx::draw_text(tx, py + u * 2 / 3, "Zamin kuyi", 0xffffff, small());
    gfx::draw_text(tx, py + u * 2 / 3 + small() + u / 4, "Anʼanaviy musiqa", 0xaebccf, small() * 9 / 10);
    let (bx, by, br) = music_buttons(px, py, mh);
    // oldingi / keyingi
    for (k, cxb) in [bx[0], bx[2]].iter().enumerate() {
        let d = if k == 0 { -1.0f32 } else { 1.0 };
        let (fx, fy) = (*cxb as f32, by as f32);
        let q = br as f32 * 0.55;
        gfx::fill_poly(&[(fx - d * q, fy - q), (fx - d * q, fy + q), (fx + d * q * 0.6, fy)], 0xdbe3ee);
        fill_rect((fx + d * q * 0.6 - if d > 0.0 { 0.0 } else { 2.0 }) as usize, (fy - q) as usize, 2, (q * 2.0) as usize, 0xdbe3ee);
    }
    gfx::fill_circle(bx[1], by, br, 0x34c759);
    if desk.playing {
        fill_rect(bx[1] - br / 3, by - br / 2, br / 4, br, 0x06230f);
        fill_rect(bx[1] + br / 8, by - br / 2, br / 4, br, 0x06230f);
    } else {
        let t = br * 2 / 5;
        gfx::fill_poly(
            &[((bx[1] - t / 2) as f32, (by - t) as f32), ((bx[1] + t) as f32, by as f32), ((bx[1] - t / 2) as f32, (by + t) as f32)],
            0x06230f,
        );
    }
    // progress
    let dur = desk.clip.as_ref().map(|c| c.duration_ms()).unwrap_or(0);
    let pbx = bx[2] + br + u;
    let pbw = (px + pw).saturating_sub(pbx + u);
    gfx::fill_round_rect(pbx, by - 2, pbw, 4, 2, 0x2a3346);
    if dur > 0 {
        let pw2 = (desk.pos.min(dur) as usize * pbw / dur as usize).max(4);
        gfx::fill_round_rect(pbx, by - 2, pw2, 4, 2, 0x34c759);
    }

    // --- Tizim halqalari (haqiqiy: CPU — rejalaştiruvçi namunalari, RAM — sahifalar, Disk — ZaminFS bloklari) ---
    let (py, sh2) = g[3];
    widget_card(px, py, pw, sh2);
    let (free_p, total_p) = crate::memory::frame::stats();
    let used_p = total_p.saturating_sub(free_p);
    let ram_pct = if total_p > 0 { (used_p * 100 / total_p) as u32 } else { 0 };
    let used_mb = used_p * 4 / 1024;
    let (_, _, dused, dtotal) = crate::fs::zaminfs::state();
    let (disk_pct, disk_lbl) = if dtotal > 0 {
        let mb = dused as usize * crate::fs::zaminfs::BLOCK / (1024 * 1024);
        ((dused as u64 * 100 / dtotal as u64) as u32, alloc::format!("{}MB", mb.max(1)))
    } else {
        (0, String::from("—"))
    };
    let ry = py + sh2 / 2 - u / 3;
    let rr = (pw / 8).min(sh2 / 3);
    let slot = pw / 3;
    let rings = [
        (slot / 2, desk.cpu, 0x34c759, alloc::format!("{}%", desk.cpu), "CPU"),
        (slot + slot / 2, ram_pct, 0x2f9bff, alloc::format!("{}MB", used_mb), "RAM"),
        (slot * 2 + slot / 2, disk_pct, 0xb06bff, disk_lbl, "Disk"),
    ];
    for (ox, pct, col, val, lab) in rings {
        let cxp = px + ox;
        ring(cxp, ry, rr, (rr / 4).max(3), pct, 0x2a3346, col);
        gfx::draw_text_centered(cxp, ry.saturating_sub(small() * 3 / 5), &val, 0xffffff, small() * 4 / 5);
        gfx::draw_text_centered(cxp, py + sh2 - small() - u / 3, lab, 0x9fb0c3, small() * 4 / 5);
    }
}

/// Vidjetlarga bosiş (kalendar ‹ ›, pleer tugmalari). Bosildi — true.
fn widget_click(desk: &mut Desk, sw: usize, cx: usize, cy: usize) -> bool {
    let u = body();
    let (px, pw, g) = widget_geo(sw);
    let near = |x: usize, y: usize, r: usize| {
        let (dx, dy) = (cx as isize - x as isize, cy as isize - y as isize);
        ((dx * dx + dy * dy) as usize) <= r * r
    };
    let (cyy, _) = g[1];
    if near(px + pw - u * 3, cyy + u, u * 3 / 4) {
        desk.cal_off -= 1;
        return true;
    }
    if near(px + pw - u * 3 / 2, cyy + u, u * 3 / 4) {
        desk.cal_off += 1;
        return true;
    }
    if near(px + pw / 2, cyy + u, u) && desk.cal_off != 0 {
        desk.cal_off = 0; // sarlavhani bosiş — bugungi oyga qaytiş
        return true;
    }
    let (my, mh) = g[2];
    let (bx, by, br) = music_buttons(px, my, mh);
    if near(bx[1], by, br + 4) {
        if desk.clip.is_none() {
            desk.clip = crate::audio::decode("kuy.mp3", crate::audio::SAMPLE_KUY);
        }
        if let Some(c) = &desk.clip {
            let dur = c.duration_ms();
            if desk.pos >= dur {
                desk.pos = 0;
            }
            desk.playing = !desk.playing;
            desk.t = crate::timer::uptime_ms();
            if desk.playing && !crate::audio::sound::present() {
                notify("Övoz qurilmasi topilmadi", "Ijro faqat vizual körsatiladi (virtio-sound yöq)", 0xff9f0a);
            }
            if desk.playing {
                crate::audio::sound::play(&c.samples, c.rate, c.channels, desk.pos);
            } else {
                crate::audio::sound::stop();
            }
        }
        return true;
    }
    if near(bx[0], by, br + 4) || near(bx[2], by, br + 4) {
        // boşiga (keyingi — yagona kuy bölgani uçun ham boşiga)
        desk.pos = 0;
        desk.t = crate::timer::uptime_ms();
        if let (true, Some(c)) = (desk.playing, &desk.clip) {
            crate::audio::sound::play(&c.samples, c.rate, c.channels, 0);
        }
        return true;
    }
    false
}

// ---------------- Oçiladigan menyular ----------------

#[derive(Clone)]
enum MAct {
    Shot,
    Open(Kind),
    Path(String),
    Reboot,
    Shutdown,
    Sep,
}

fn menu_items(i: usize) -> Vec<(String, MAct)> {
    let s = |t: &str| String::from(t);
    match i {
        0 => alloc::vec![
            (s("Terminal"), MAct::Open(Kind::Terminal)),
            (s("Fayllar"), MAct::Open(Kind::Files)),
            (s("Matn muharriri"), MAct::Open(Kind::Editor)),
            (s("Soat"), MAct::Open(Kind::Clock)),
            (s("Kalkulyator"), MAct::Open(Kind::Calc)),
            (s("Tizim monitori"), MAct::Open(Kind::Monitor)),
            (s("Boşqotirma"), MAct::Open(Kind::Puzzle)),
            (s("Chizma"), MAct::Open(Kind::Paint)),
            (s("Sep"), MAct::Sep),
            (s("Musiqa"), MAct::Open(Kind::Music)),
            (s("Video"), MAct::Open(Kind::Video)),
            (s("Rasmlar"), MAct::Open(Kind::Image)),
            (s("Brauzer"), MAct::Open(Kind::Browser)),
            (s("Sep"), MAct::Sep),
            (s("Sozlamalar"), MAct::Open(Kind::Settings)),
        ],
        1 => {
            let mut v = alloc::vec![(s("Uy"), MAct::Path(s("~"))), (s("Sep"), MAct::Sep)];
            let mut dirs: Vec<String> =
                fs::list("~").unwrap_or_default().into_iter().filter(|e| e.is_dir && !e.name.starts_with('.')).map(|e| e.name).collect();
            dirs.sort();
            for d in dirs {
                let p = alloc::format!("~/{}", d);
                v.push((d, MAct::Path(p)));
            }
            v.push((s("Sep"), MAct::Sep));
            v.push((s("Savat"), MAct::Open(Kind::Trash)));
            v.push((s("Kompyuter (/)"), MAct::Path(s("/"))));
            v
        }
        _ => alloc::vec![
            (s("Zamin OS haqida"), MAct::Open(Kind::About)),
            (s("Sozlamalar"), MAct::Open(Kind::Settings)),
            (s("Tizim monitori"), MAct::Open(Kind::Monitor)),
            (s("Ekran rasmi (PrtSc)"), MAct::Shot),
            (s("Sep"), MAct::Sep),
            (s("Qayta yuklaş…"), MAct::Reboot),
            (s("Öçiriş…"), MAct::Shutdown),
        ],
    }
}

/// Menyu joylaşuvi: (x, y, kenglik, [(y0, y1, nom, amal)]).
fn menu_layout(i: usize) -> (usize, usize, usize, Vec<(usize, usize, String, MAct)>) {
    let u = body();
    let items = menu_items(i);
    let w = items
        .iter()
        .filter(|(_, a)| !matches!(a, MAct::Sep))
        .map(|(n, _)| gfx::text_width(n, small()))
        .max()
        .unwrap_or(0)
        .max(u * 7)
        + u * 3;
    let x = menubar_titles()[i].0.saturating_sub(u / 2);
    let y = menubar_h() + 3;
    let mut yy = y + u / 3;
    let mut out = Vec::new();
    for (n, a) in items {
        let h = if matches!(a, MAct::Sep) { u / 2 } else { u * 3 / 2 };
        out.push((yy, yy + h, n, a));
        yy += h;
    }
    (x, y, w, out)
}

fn menu_kind_color(k: Kind) -> Color {
    match k {
        Kind::Editor => 0x4aa3df,
        Kind::Clock => 0xff9f0a,
        Kind::Terminal => 0x5b6b82,
        _ => LAUNCHERS.iter().find(|l| l.kind == k).map(|l| l.color).unwrap_or(0x8a93a6),
    }
}

/// Oçiq menyuni chizadi (siçqon ostidagi band ajratiladi).
fn draw_menu(i: usize, cx: usize, cy: usize) {
    let u = body();
    let (x, y, w, items) = menu_layout(i);
    let h = items.last().map(|it| it.1).unwrap_or(y) + u / 3 - y;
    gfx::shadow(x, y, w, h, u / 2, 10);
    fill_round_rect_a(x, y, w, h, u / 2, 0x1a2131, 245);
    gfx::round_outline(x, y, w, h, u / 2, 1, 0x34405a);
    for (y0, y1, name, act) in &items {
        if matches!(act, MAct::Sep) {
            fill_rect(x + u / 2, (y0 + y1) / 2, w - u, 1, 0x34405a);
            continue;
        }
        let hover = cx >= x && cx < x + w && cy >= *y0 && cy < *y1;
        if hover {
            fill_round_rect_a(x + u / 4, *y0, w - u / 2, y1 - y0, u / 3, accent(), 230);
        }
        let ty = y0 + (y1 - y0 - small()) / 2;
        let isz = small() * 4 / 5;
        let iy = y0 + (y1 - y0 - isz) / 2;
        let ix = x + u * 2 / 3;
        match act {
            MAct::Open(k) => gfx::fill_round_rect(ix, iy, isz, isz, isz / 4, menu_kind_color(*k)),
            MAct::Path(_) => {
                gfx::fill_round_rect(ix, iy + isz / 8, isz * 2 / 5, isz / 4, isz / 10, 0x62adff);
                gfx::fill_round_rect(ix, iy + isz / 4, isz, isz * 3 / 4, isz / 6, 0x62adff);
            }
            MAct::Reboot | MAct::Shutdown => {
                gfx::fill_circle(ix + isz / 2, iy + isz / 2, isz / 2, if matches!(act, MAct::Shutdown) { 0xff453a } else { 0xff9f0a });
            }
            MAct::Shot => {
                gfx::round_outline(ix, iy + isz / 6, isz, isz * 3 / 4, isz / 6, 1, 0x9fb0c3);
                gfx::fill_circle(ix + isz / 2, iy + isz / 2 + isz / 8, isz / 5, 0x9fb0c3);
            }
            MAct::Sep => {}
        }
        gfx::draw_text(ix + isz + u / 2, ty, name, if hover { OQ } else { 0xe1e8f2 }, small());
    }
}

/// Menyuga oid bosişni qayta işlaydi. Bosiş menyuga tegişli bölsa — true.
fn menu_click(desk: &mut Desk, windows: &mut Vec<Window>, cx: usize, cy: usize, opened: &mut usize) -> bool {
    if let Some(i) = desk.menu {
        let (x, _, w, items) = menu_layout(i);
        if cx >= x && cx < x + w {
            if let Some((_, _, _, act)) = items.iter().find(|it| cy >= it.0 && cy < it.1) {
                let act = act.clone();
                if matches!(act, MAct::Sep) {
                    return true; // ajratgiçni bosiş — menyu oçiq qoladi
                }
                desk.menu = None;
                menu_act(act, windows, opened);
                return true;
            }
        }
        desk.menu = match menubar_title_at(cx, cy) {
            Some(t) if t != i => Some(t),
            _ => None,
        };
        return true;
    }
    if let Some(t) = menubar_title_at(cx, cy) {
        desk.menu = Some(t);
        desk.notif_open = false;
        desk.quick = None;
        return true;
    }
    false
}

fn menu_act(act: MAct, windows: &mut Vec<Window>, opened: &mut usize) {
    match act {
        MAct::Open(Kind::Music) => open_file(windows, "~/Musiqa/kuy.mp3", *opened),
        MAct::Open(Kind::Video) => open_file(windows, "~/Videolar/zamin.avi", *opened),
        MAct::Open(Kind::Image) => open_pictures(windows, *opened),
        MAct::Open(k) => windows.push(new_window(k, *opened)),
        MAct::Path(p) => {
            let mut w = new_window(Kind::Files, *opened);
            load_dir(&mut w, &p);
            windows.push(w);
        }
        MAct::Reboot | MAct::Shutdown => {
            let off = matches!(act, MAct::Shutdown);
            let (w, h) = gfx::size();
            gradient_rect(0, 0, w, h, 0x101826, 0x05080d);
            zamin_logo(w / 2, h / 2 - body() * 3, body() * 4);
            let msg = if off { "Öçirilmoqda…" } else { "Qayta yuklanmoqda…" };
            gfx::draw_text_centered(w / 2, h / 2, msg, 0xdbe3ee, body());
            gfx::flush();
            let _ = fs::commit();
            crate::audio::sound::stop();
            if off {
                crate::power::shutdown();
            } else {
                crate::power::reboot();
            }
        }
        MAct::Shot => SHOT_REQ.store(true, Ordering::Relaxed),
        MAct::Sep => {}
    }
    *opened += 1;
}

/// Vidjet karti foni (shaffof, yumaloq).
fn widget_card(x: usize, y: usize, w: usize, h: usize) {
    gfx::shadow(x, y, w, h, radius(), 6);
    fill_round_rect_a(x, y, w, h, radius(), 0x121a2a, 205);
    gfx::round_outline(x, y, w, h, radius(), 1, 0x2b3650);
}

/// Progress halqasi: foizga qarab rangli yoy.
fn ring(cx: usize, cy: usize, r: usize, thick: usize, pct: u32, track: Color, col: Color) {
    use crate::image::vector::{cos, sin};
    let steps = 120usize;
    let pct = pct.min(100);
    for i in 0..steps {
        let a = -core::f32::consts::FRAC_PI_2 + (i as f32 / steps as f32) * core::f32::consts::PI * 2.0;
        let c = if (i as u32 * 100 / steps as u32) < pct { col } else { track };
        let fx = cx as f32 + cos(a) * r as f32;
        let fy = cy as f32 + sin(a) * r as f32;
        gfx::fill_circle(fx as usize, fy as usize, thick / 2, c);
    }
}

fn days_in_month(y: u64, m: u64) -> u64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Bitta oynani so'nggi mac uslubida chizadi (yumşoq soya, shaffof tana,
/// birlaşgan sarlavha, svetofor nuqtalari). Mazmun oyna içiga qirqiladi.
fn draw_window(win: &Window, active: bool, mx: usize, my: usize) {
    gfx::reset_clip();
    let r = radius();
    let th = title_h();
    // Yumşoq soya
    gfx::shadow(win.x, win.y, win.w, win.h, r, if active { 14 } else { 7 });
    // Tana (toza, shaffofmas)
    fill_round_rect(win.x, win.y, win.w, win.h, r, if active { WIN_BODY } else { 0x191e29 });
    // Birlaşgan sarlavha uçun biroz oçroq fon (yuqori burçaklar yumaloq)
    let tcol = if active { WIN_TITLE } else { 0x1d2430 };
    fill_round_rect(win.x, win.y, win.w, th, r, tcol);
    fill_rect(win.x, win.y + th - r, win.w, r, tcol);
    fill_rect(win.x, win.y + th, win.w, 1, 0x0f131c);
    // Yuqori ichki yorugʻ chiziq (shisha qirrasi)
    fill_round_rect_a(win.x + r, win.y, win.w - 2 * r, 1, 0, 0xffffff, 30);
    // Hairline chegara
    gfx::round_outline(win.x, win.y, win.w, win.h, r, 1, if active { 0x3a4458 } else { 0x2a3040 });
    // Svetofor nuqtalari (çap)
    let (dx, dy, dr) = win.close_dot();
    let step = dr * 5 / 2;
    let hover = win.over_dots(mx, my);
    let dim = |c: Color| if active || hover { c } else { 0x4a5366 };
    gfx::fill_circle(dx, dy, dr, dim(0xff5f57));
    gfx::fill_circle(dx + step, dy, dr, dim(0xfebc2e));
    gfx::fill_circle(dx + step * 2, dy, dr, dim(0x28c840));
    if hover {
        // macOS kabi belgilar: × − +
        let (fx, fy) = (dx as f32, dy as f32);
        let q = dr as f32 * 0.5;
        let t = (dr as f32 * 0.16).max(0.9);
        let bar = |x0: f32, y0: f32, x1: f32, y1: f32, c: Color| {
            let (ddx, ddy) = (x1 - x0, y1 - y0);
            let l = crate::image::vector::fsqrt(ddx * ddx + ddy * ddy).max(0.001);
            let (nx, ny) = (-ddy / l * t, ddx / l * t);
            gfx::fill_poly(&[(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)], c);
        };
        bar(fx - q, fy - q, fx + q, fy + q, 0x6e1410);
        bar(fx - q, fy + q, fx + q, fy - q, 0x6e1410);
        let mx2 = fx + step as f32;
        bar(mx2 - q * 1.2, fy, mx2 + q * 1.2, fy, 0x7a5300);
        let zx = fx + step as f32 * 2.0;
        bar(zx - q * 1.2, fy, zx + q * 1.2, fy, 0x0b5a17);
        bar(zx, fy - q * 1.2, zx, fy + q * 1.2, 0x0b5a17);
    }
    // Sarlavha matni (markazda, nuqtalardan qoçib qirqiladi)
    let tl = win.x + th * 2;
    let tw = win.w.saturating_sub(th * 3);
    gfx::set_clip(tl, win.y, tw, th);
    let ty = win.y + (th.saturating_sub(small())) / 2;
    gfx::draw_text_centered(win.x + win.w / 2, ty, &win.title, if active { 0xeef3fa } else { 0x8696ac }, small());
    gfx::reset_clip();

    // Mazmun — oyna içiga qirqiladi
    gfx::set_clip(win.x + 1, win.y + th, win.w.saturating_sub(2), win.h.saturating_sub(th + 1));
    match win.kind {
        Kind::Clock => draw_clock(win),
        Kind::Image if win.img.is_some() || !win.frames.is_empty() => draw_image(win),
        Kind::Image if win.path.is_empty() => draw_scene(win), // dok "Rasm" — namuna manzara
        Kind::Image => draw_text_window(win),                  // oçib bölmagan rasm — xabar
        Kind::Audio if win.clip.is_some() => draw_audio(win),
        Kind::Audio => draw_text_window(win),
        Kind::Editor => draw_editor(win),
        Kind::Files => draw_files(win),
        Kind::Terminal => draw_terminal(win),
        Kind::About => draw_about(win),
        Kind::Settings => draw_settings(win),
        Kind::Browser => draw_browser(win),
        Kind::Trash => draw_trash(win),
        Kind::Calc => draw_calc(win),
        Kind::Monitor => draw_monitor(win),
        Kind::Puzzle => draw_puzzle(win),
        Kind::Paint => draw_paint(win),
        Kind::Info if win.props.is_some() => draw_props(win),
        _ => draw_text_window(win),
    }
    gfx::reset_clip();
    // Ölçam tutqiçi (faol oynada, öng-pastki burçak)
    if active {
        let (ex, ey) = ((win.x + win.w) as f32 - 3.0, (win.y + win.h) as f32 - 3.0);
        for k in 1..=2 {
            let d = (body() as f32 * 0.33) * k as f32;
            gfx::fill_poly(&[(ex - d, ey), (ex, ey - d), (ex, ey - d + 1.4), (ex - d + 1.4, ey)], 0x6a7891);
        }
    }
}

/// Fayllar oynasi geometriyasi.
struct FilesGeo {
    sbw: usize,  // yon panel kengligi
    top: usize,  // mazmun boşi (sarlavha ostida)
    tx: usize,   // asboblar qatori x
    th: usize,   // asboblar qatori balandligi
    gx: usize,   // grid boşi
    gy: usize,
    gw: usize,
    gh: usize,
    cw: usize,   // katak ölçami
    ch: usize,
    cols: usize,
    item_h: usize, // yon panel qatori
    side_y: usize, // yon panel birinçi qatori
}

fn files_geo(win: &Window) -> FilesGeo {
    let u = body();
    let top = win.y + title_h();
    let sbw = u * 8;
    let tx = win.x + sbw;
    let th = u * 2;
    let gx = tx + u / 2;
    let gy = top + th + u / 2;
    let gw = (win.x + win.w).saturating_sub(gx + u / 2);
    let gh = (win.y + win.h).saturating_sub(gy + u / 2);
    let cw = u * 5;
    let ch = u * 5;
    FilesGeo {
        sbw, top, tx, th, gx, gy, gw, gh, cw, ch,
        cols: (gw / cw).max(1),
        item_h: u * 7 / 4,
        side_y: top + u * 2,
    }
}

/// Röyxat körinişi: sarlavha va qator balandligi.
fn list_row_h() -> usize {
    body() * 3 / 2
}

/// Röyxat ustunlari çegaralari (x): [nom, hajm, sana, tur, oxiri].
fn list_cols(g: &FilesGeo) -> [usize; 5] {
    let u = body();
    let end = g.gx + g.gw;
    let dw = gfx::text_width("2026-11-06 22:30", small() * 9 / 10) + u;
    let (tw, sw) = (u * 5, u * 4);
    let rest = (g.gw).saturating_sub(dw + tw + sw).max(u * 4);
    let sx = g.gx + rest;
    [g.gx, sx, sx + sw, sx + sw + dw, end.max(sx + sw + dw + 1)]
}

/// Fayllar oynasida bitta elementning çizilgan joyi (x, y, w, h).
fn file_cell_rect(win: &Window, r: usize) -> (usize, usize, usize, usize) {
    let g = files_geo(win);
    if files_prefs().list {
        let rh = list_row_h();
        (g.gx, g.gy + rh + r * rh, g.gw, rh)
    } else {
        let (row, col) = (r / g.cols, r % g.cols);
        (g.gx + col * g.cw, g.gy + row * g.ch, g.cw, g.ch)
    }
}

/// Asboblar qatoridagi "Grid / Röyxat" almaştirgiçi: ikki tugma (x, y, w, h).
fn files_view_btns(win: &Window) -> [(usize, usize, usize, usize); 2] {
    let g = files_geo(win);
    let u = body();
    let px = small() * 4 / 5;
    let bh = u * 3 / 2;
    let by = g.top + (g.th - bh) / 2;
    let w1 = gfx::text_width("Grid", px) + u;
    let w2 = gfx::text_width("Röyxat", px) + u;
    let x2 = (win.x + win.w).saturating_sub(w2 + u / 2);
    let x1 = x2.saturating_sub(w1);
    [(x1, by, w1, bh), (x2, by, w2, bh)]
}

/// Tezkor filtr maydoni (x, y, w, h) — Grid/Röyxat tugmalaridan çapda; filtr yopiq — None.
fn files_filter_rect(win: &Window) -> Option<(usize, usize, usize, usize)> {
    win.ffilter.as_ref()?;
    let g = files_geo(win);
    let u = body();
    let vb = files_view_btns(win);
    let free = vb[0].0.saturating_sub(g.tx + u * 4);
    let fw = (u * 9).min(free * 3 / 5).max(u * 4);
    let fx = vb[0].0.saturating_sub(fw + u / 2);
    Some((fx, vb[0].1, fw, vb[0].3))
}

/// Yöl bölaklari va ularning joyi: (nom, yöl, (x, y, w, h)). Kenglik ajratkiç
/// " › " gaça (ajratkiç bölak tugmasidan keyin çiziladi).
fn files_crumb_rects(win: &Window) -> Vec<(String, String, (usize, usize, usize, usize))> {
    let g = files_geo(win);
    let u = body();
    let px = small();
    let x0 = g.tx + u / 2 + u * 3 / 2 + u / 3;
    let right = match files_filter_rect(win) {
        Some((fx, ..)) => fx,
        None => {
            let cnt = alloc::format!("{} ta element", win.rows.len());
            files_view_btns(win)[0].0.saturating_sub(gfx::text_width(&cnt, small() * 4 / 5) + u / 2)
        }
    }
    .saturating_sub(u / 2);
    let pad = u / 2; // har bölak tugmasi içki çeti (ikki tomon)
    let list = crumbs(&win.path, right.saturating_sub(x0));
    // tugma çetlari ham joy oladi — kerak bölsa yana qisqartiramiz
    let sep = gfx::text_width(CRUMB_SEP, px);
    let mut list = list;
    let width = |l: &[(String, String)]| l.iter().map(|c| gfx::text_width(&c.0, px) + pad + sep).sum::<usize>();
    while list.len() > 2 && x0 + width(&list) > right {
        let budget = right.saturating_sub(x0).saturating_sub(list.len() * (pad + sep));
        let nl = crumbs(&win.path, budget);
        if nl.len() >= list.len() {
            break;
        }
        list = nl;
    }
    let by = g.top + u / 4;
    let bh = u * 3 / 2;
    let mut x = x0;
    let mut out = Vec::new();
    let n = list.len();
    for (k, (name, path)) in list.into_iter().enumerate() {
        let mut w = gfx::text_width(&name, px) + pad;
        if k + 1 == n {
            w = w.min(right.saturating_sub(x).max(u * 2));
        }
        out.push((name, path, (x, by, w, bh)));
        x += w + sep;
    }
    out
}

/// Bosilgan yöl bölagi — öşa papka yöli (oxirgi, joriy bölak — None).
fn files_crumb_at(win: &Window, cx: usize, cy: usize) -> Option<String> {
    let cr = files_crumb_rects(win);
    let n = cr.len();
    cr.into_iter()
        .enumerate()
        .find(|(k, (_, _, r))| *k + 1 < n && in_rect(*r, cx, cy))
        .map(|(_, (_, p, _))| p)
}

/// Röyxat sarlavhasida bosilgan ustun.
fn list_header_at(win: &Window, cx: usize, cy: usize) -> Option<SortKey> {
    if !files_prefs().list {
        return None;
    }
    let g = files_geo(win);
    if cy < g.gy || cy >= g.gy + list_row_h() {
        return None;
    }
    let c = list_cols(&g);
    (0..4).find(|&k| cx >= c[k] && cx < c[k + 1]).map(|k| SortKey::from_u8(k as u8))
}

/// Bosilgan nuqtadagi element (Fayllar oynasi; grid yoki röyxat).
fn file_row_at(win: &Window, cx: usize, cy: usize) -> Option<usize> {
    let g = files_geo(win);
    if files_prefs().list {
        let rh = list_row_h();
        let y0 = g.gy + rh;
        if cx < g.gx || cx >= g.gx + g.gw || cy < y0 || cy >= g.gy + g.gh {
            return None;
        }
        let i = (cy - y0) / rh;
        return if i < win.rows.len() { Some(i) } else { None };
    }
    if cx < g.gx || cy < g.gy || cx >= g.gx + g.cols * g.cw || cy >= g.gy + g.gh {
        return None;
    }
    let i = ((cy - g.gy) / g.ch) * g.cols + (cx - g.gx) / g.cw;
    if i < win.rows.len() { Some(i) } else { None }
}

/// Yon paneldagi bosilgan joy — papka yöli.
fn files_side_at(win: &Window, cx: usize, cy: usize) -> Option<String> {
    let g = files_geo(win);
    if cx < win.x || cx >= win.x + g.sbw || cy < g.side_y {
        return None;
    }
    let i = (cy - g.side_y) / g.item_h;
    if i == 0 {
        Some(String::from("~"))
    } else {
        win.side.get(i - 1).map(|n| alloc::format!("~/{}", n))
    }
}

/// "Orqaga" tugmasi bosildimi?
fn files_back(win: &Window, cx: usize, cy: usize) -> bool {
    let g = files_geo(win);
    let u = body();
    let (bx, by, bs) = (g.tx + u / 2, g.top + u / 4, u * 3 / 2);
    cx >= bx && cx < bx + bs && cy >= by && cy < by + bs
}

/// Matnni kenglikka sigʻdiradi (oşsa "…" bilan qisqartiradi).
fn fit_text(s: &str, maxw: usize, px: usize) -> String {
    if gfx::text_width(s, px) <= maxw {
        return String::from(s);
    }
    let ell = gfx::text_width("…", px);
    let mut out = String::new();
    for ch in s.chars() {
        out.push(ch);
        if gfx::text_width(&out, px) + ell > maxw {
            out.pop();
            break;
        }
    }
    out.push('…');
    out
}

const SIDE_COLORS: [Color; 6] = [0x2f88ff, 0x34c759, 0xff9f0a, 0xbf5af2, 0xff375f, 0x64d2ff];

/// Fayllar oynasi: yon panel + asboblar qatori + katta ikonali grid.
fn draw_files(win: &Window) {
    let u = body();
    let g = files_geo(win);
    let r = radius();
    let bottom = win.y + win.h;
    // --- Yon panel ---
    let sh = bottom - g.top;
    let scol = 0x151b27;
    fill_rect(win.x, g.top, g.sbw, sh.saturating_sub(r), scol);
    gfx::fill_round_rect(win.x, bottom.saturating_sub(2 * r), g.sbw, 2 * r, r, scol);
    fill_rect(win.x + r, bottom.saturating_sub(2 * r), g.sbw - r, 2 * r, scol);
    fill_rect(win.x + g.sbw, g.top, 1, sh, 0x2a3346);
    gfx::draw_text(win.x + u * 3 / 4, g.top + u / 2, "Joylar", 0x6f7f95, small() * 4 / 5);
    let n_items = 1 + win.side.len();
    for i in 0..n_items {
        let iy = g.side_y + i * g.item_h;
        if iy + g.item_h > bottom - u / 2 {
            break;
        }
        let (label, path) = if i == 0 {
            (String::from("Uy"), String::from("~"))
        } else {
            (win.side[i - 1].clone(), alloc::format!("~/{}", win.side[i - 1]))
        };
        if win.path == path {
            fill_round_rect_a(win.x + u / 3, iy, g.sbw - u * 2 / 3, g.item_h - 2, u / 3, accent(), 80);
        }
        let isz = small();
        let ix = win.x + u * 3 / 4;
        let icy = iy + (g.item_h - isz) / 2;
        if i == 0 {
            // uy belgisi
            let c = ix + isz / 2;
            gfx::fill_poly(
                &[(c as f32, icy as f32), ((ix + isz) as f32, (icy + isz / 2) as f32), (ix as f32, (icy + isz / 2) as f32)],
                0x64d2ff,
            );
            fill_rect(ix + isz / 6, icy + isz / 2, isz * 2 / 3, isz / 2, 0x64d2ff);
        } else {
            let c = SIDE_COLORS[(i - 1) % SIDE_COLORS.len()];
            gfx::fill_round_rect(ix, icy + isz / 8, isz * 2 / 5, isz / 4, isz / 10, c);
            gfx::fill_round_rect(ix, icy + isz / 4, isz, isz * 3 / 4, isz / 6, c);
        }
        let lbl = fit_text(&label, g.sbw - u * 3, small() * 9 / 10);
        gfx::draw_text(ix + isz + u / 2, iy + (g.item_h - small()) / 2, &lbl, 0xdbe3ee, small() * 9 / 10);
    }
    // --- Asboblar qatori ---
    let u2 = u * 3 / 2;
    let (bx, by) = (g.tx + u / 2, g.top + u / 4);
    fill_round_rect_a(bx, by, u2, u2, u / 3, 0xffffff, 18);
    let cy0 = by + u2 / 2;
    let cxp = bx + u2 / 2;
    gfx::fill_poly(
        &[
            ((cxp + u / 5) as f32, (cy0 - u / 3) as f32),
            ((cxp + u / 5) as f32, (cy0 + u / 3) as f32),
            ((cxp - u / 4) as f32, cy0 as f32),
        ],
        if win.path == "~" || win.path == "/" { 0x4a5568 } else { 0xdbe3ee },
    );
    // yöl bölaklari (bosiladigan breadcrumb)
    let cr = files_crumb_rects(win);
    let ty = g.top + (g.th - small()) / 2;
    let n_cr = cr.len();
    for (k, (name, _, (x, y, w, h))) in cr.iter().enumerate() {
        let last = k + 1 == n_cr;
        if last {
            fill_round_rect_a(*x, *y, *w, *h, u / 4, 0xffffff, 14);
        }
        let lbl = fit_text(name, w.saturating_sub(u / 2), small());
        gfx::draw_text(x + u / 4, ty, &lbl, if last { 0xf0f4fa } else { 0xaab6c6 }, small());
        if !last {
            gfx::draw_text(x + w, ty, CRUMB_SEP, 0x6f7f95, small());
        }
    }
    // Grid / Röyxat almaştirgiçi
    let pr = files_prefs();
    let vb = files_view_btns(win);
    let bpx = small() * 4 / 5;
    let (sx, sy) = (vb[0].0, vb[0].1);
    let sw = vb[1].0 + vb[1].2 - sx;
    fill_round_rect_a(sx, sy, sw, vb[0].3, u / 3, 0xffffff, 18);
    for (k, (x, y, w, h)) in vb.iter().copied().enumerate() {
        let on = (k == 1) == pr.list;
        if on {
            fill_round_rect_a(x + 2, y + 2, w - 4, h - 4, u / 4, accent(), 160);
        }
        let lbl = if k == 0 { "Grid" } else { "Röyxat" };
        gfx::draw_text_centered(x + w / 2, y + (h - bpx) / 2, lbl, if on { OQ } else { 0xaab6c6 }, bpx);
    }
    if let (Some(q), Some((fx, fy, fw, fh))) = (&win.ffilter, files_filter_rect(win)) {
        // tezkor filtr maydoni (o'ng yuqorida)
        let fpx = small() * 9 / 10;
        gfx::fill_round_rect(fx, fy, fw, fh, u / 3, 0x0d1220);
        gfx::round_outline(fx, fy, fw, fh, u / 3, 1, accent());
        // lupa belgisi
        let (lx, ly, lr) = (fx + u / 2, fy + fh / 2, (fh / 5).max(3));
        gfx::round_outline(lx - lr, ly - lr, lr * 2, lr * 2, lr, 1, 0x8a9bb0);
        gfx::fill_poly(&[((lx + lr) as f32, (ly + lr - 1) as f32), ((lx + lr * 2) as f32, (ly + lr * 2) as f32), ((lx + lr * 2 - 1) as f32, (ly + lr * 2 + 1) as f32), ((lx + lr - 1) as f32, (ly + lr) as f32)], 0x8a9bb0);
        let cnt = alloc::format!("{}/{}", win.rows.len(), win.fall.len());
        let cpx = small() * 4 / 5;
        let cw = gfx::text_width(&cnt, cpx);
        let tx0 = lx + lr * 2 + u / 3;
        let avail = (fx + fw).saturating_sub(tx0 + cw + u / 2 + u / 3);
        let (txt, col) = if q.is_empty() { (String::from("Filtr…"), 0x5f6f85) } else { (q.clone(), OQ) };
        // uzun so'rovning oxiri körinadi
        let v: Vec<char> = txt.chars().collect();
        let mut k = 0;
        while k < v.len() && gfx::text_width(&v[k..].iter().collect::<String>(), fpx) > avail {
            k += 1;
        }
        let vis: String = v[k..].iter().collect();
        let ex = gfx::draw_text(tx0, fy + (fh - fpx) / 2, &vis, col, fpx);
        let cur_x = if q.is_empty() { tx0 } else { ex + 1 };
        fill_rect(cur_x, fy + 4, 2, fh.saturating_sub(8), 0x63a8ff);
        let ccol = if win.rows.is_empty() && !q.is_empty() { 0xff6b6b } else { 0x8a9bb0 };
        gfx::draw_text((fx + fw).saturating_sub(cw + u / 2), fy + (fh - cpx) / 2, &cnt, ccol, cpx);
    } else {
        let cnt = alloc::format!("{} ta element", win.rows.len());
        let cw = gfx::text_width(&cnt, small() * 4 / 5);
        gfx::draw_text(sx.saturating_sub(cw + u / 2), g.top + (g.th - small()) / 2 + 2, &cnt, 0x6f7f95, small() * 4 / 5);
    }
    fill_rect(g.tx, g.top + g.th, win.w - g.sbw, 1, 0x2a3346);
    if pr.list {
        draw_files_list(win, &g, pr);
        return;
    }
    // --- Grid ---
    if win.rows.is_empty() {
        gfx::draw_text_centered(g.tx + (win.w - g.sbw) / 2, g.gy + g.gh / 3, "Papka böş", 0x6f7f95, body());
        return;
    }
    let isz = u * 3;
    let npx = small() * 9 / 10;
    for (i, (name, kind)) in win.rows.iter().enumerate() {
        let row = i / g.cols;
        let col = i % g.cols;
        let x0 = g.gx + col * g.cw;
        let y0 = g.gy + row * g.ch;
        if y0 + g.ch > g.gy + g.gh {
            break;
        }
        let (ix, iy) = (x0 + (g.cw - isz) / 2, y0 + u / 4);
        let selected = win.fsel == Some(i);
        if selected {
            fill_round_rect_a(x0 + 2, y0, g.cw - 4, g.ch - 2, u / 2, accent(), 70);
        }
        if let Some(Some(t)) = win.thumbs.get(i) {
            fill_round_rect_a(ix, iy, isz, isz, u / 3, 0xffffff, 14);
            let (tx, ty, tw, th) = gfx::blit_fit(ix + 2, iy + 2, isz - 4, isz - 4, t.w, t.h, &t.px);
            gfx::round_outline(tx.saturating_sub(1), ty.saturating_sub(1), tw + 2, th + 2, 2, 1, 0xd8dee9);
        } else {
            big_icon(*kind, name, ix, iy, isz);
        }
        if let (true, Some(r)) = (selected, &win.rename) {
            // Nomini özgartiriş maydoni (oxiri körinadi)
            draw_rename_box(r, x0 + 1, y0 + isz + u / 3, g.cw - 2, npx + u / 2, npx);
        } else {
            let lbl = fit_text(name, g.cw - u / 3, npx);
            let col = if selected { OQ } else { 0xe7edf6 };
            let lx = (x0 + g.cw / 2).saturating_sub(gfx::text_width(&lbl, npx) / 2);
            draw_match_hl(win, name, &lbl, lx, y0 + isz + u / 2, npx);
            gfx::draw_text_centered(x0 + g.cw / 2, y0 + isz + u / 2, &lbl, col, npx);
        }
    }
}

/// Filtrga mos qismni nom ostida belgilaydi (`lbl` — çizilgan, ehtimol "…" bilan
/// qisqartirilgan nom, `x` — uning boşi).
fn draw_match_hl(win: &Window, name: &str, lbl: &str, x: usize, y: usize, px: usize) {
    let Some(q) = win.ffilter.as_deref().filter(|q| !q.is_empty()) else { return };
    let Some((st, len)) = match_span(name, q) else { return };
    let lc: Vec<char> = lbl.chars().collect();
    let shown = if lbl.ends_with('…') && lbl != name { lc.len() - 1 } else { lc.len() };
    if st >= shown {
        return;
    }
    let end = (st + len).min(shown);
    let pre: String = lc[..st].iter().collect();
    let mid: String = lc[st..end].iter().collect();
    let x0 = x + gfx::text_width(&pre, px);
    let w = gfx::text_width(&mid, px).max(2);
    fill_round_rect_a(x0.saturating_sub(1), y.saturating_sub(1), w + 2, px + 3, 3, 0xffcc00, 110);
}

/// Nomni özgartiriş maydoni (oxiri körinadi).
fn draw_rename_box(r: &str, bx: usize, by: usize, bw: usize, bh: usize, npx: usize) {
    let u = body();
    gfx::fill_round_rect(bx, by, bw, bh, u / 4, 0x0d1220);
    gfx::round_outline(bx, by, bw, bh, u / 4, 1, accent());
    let v: Vec<char> = r.chars().collect();
    let mut k = v.len();
    while k > 0 {
        let t: String = v[k - 1..].iter().collect();
        if gfx::text_width(&t, npx) > bw.saturating_sub(u / 2) {
            break;
        }
        k -= 1;
    }
    let t: String = v[k..].iter().collect();
    let ex = gfx::draw_text(bx + u / 4, by + (bh - npx) / 2, &t, OQ, npx);
    fill_rect(ex + 1, by + 3, 2, bh.saturating_sub(6), 0x63a8ff);
}

/// Fayllar: röyxat körinişi — sarlavha (saralaş ▲/▼) va qatorlar
/// (kiçik ikona, nom, hajm, özgartirilgan sana, tur).
fn draw_files_list(win: &Window, g: &FilesGeo, pr: FilesPrefs) {
    let u = body();
    let rh = list_row_h();
    let c = list_cols(g);
    let hpx = small() * 4 / 5;
    let npx = small() * 9 / 10;
    // Sarlavha
    let hy = g.gy;
    fill_round_rect_a(g.gx, hy, g.gw, rh, u / 4, 0xffffff, 10);
    const HEAD: [&str; 4] = ["Nom", "Hajm", "Özgartirilgan", "Tur"];
    for k in 0..4 {
        let key = SortKey::from_u8(k as u8);
        let active = pr.key == key;
        let x = c[k] + u / 2;
        let ty = hy + (rh - hpx) / 2;
        let ex = gfx::draw_text(x, ty, HEAD[k], if active { 0xf0f4fa } else { 0x8a9bb0 }, hpx);
        if active {
            gfx::draw_text(ex + u / 3, ty, if pr.desc { "▼" } else { "▲" }, accent(), hpx);
        }
        if k > 0 {
            fill_rect(c[k], hy + rh / 4, 1, rh / 2, 0x2a3346);
        }
    }
    fill_rect(g.gx, hy + rh, g.gw, 1, 0x2a3346);
    if win.rows.is_empty() {
        gfx::draw_text_centered(g.gx + g.gw / 2, g.gy + g.gh / 3, "Papka böş", 0x6f7f95, body());
        return;
    }
    let isz = (rh * 3 / 4).max(8);
    for (i, (name, kind)) in win.rows.iter().enumerate() {
        let y0 = hy + rh + i * rh;
        if y0 + rh > g.gy + g.gh {
            break;
        }
        let selected = win.fsel == Some(i);
        if selected {
            fill_round_rect_a(g.gx, y0 + 1, g.gw, rh - 2, u / 4, accent(), 70);
        } else if i % 2 == 1 {
            fill_round_rect_a(g.gx, y0 + 1, g.gw, rh - 2, u / 4, 0xffffff, 6);
        }
        let ix = c[0] + u / 3;
        let iy = y0 + (rh - isz) / 2;
        if let Some(Some(t)) = win.thumbs.get(i) {
            gfx::blit_fit(ix, iy, isz, isz, t.w, t.h, &t.px);
        } else {
            big_icon(*kind, name, ix, iy, isz);
        }
        let tx = ix + isz + u / 3;
        let ty = y0 + (rh - npx) / 2;
        let nw = c[1].saturating_sub(tx + u / 3);
        if let (true, Some(r)) = (selected, &win.rename) {
            draw_rename_box(r, tx - u / 6, y0 + 2, nw + u / 6, rh - 4, npx);
        } else {
            let lbl = fit_text(name, nw, npx);
            draw_match_hl(win, name, &lbl, tx, ty, npx);
            gfx::draw_text(tx, ty, &lbl, if selected { OQ } else { 0xe7edf6 }, npx);
        }
        let (size, mtime) = win.fmeta.get(i).copied().unwrap_or((0, 0));
        let dim = if selected { 0xdbe3ee } else { 0x9aa8ba };
        let sz = if *kind == FKind::Dir { String::from("—") } else { human_size(size) };
        // hajm — öngga tekislangan
        let sw = gfx::text_width(&sz, npx);
        gfx::draw_text(c[2].saturating_sub(sw + u / 2), ty, &sz, dim, npx);
        gfx::draw_text(c[2] + u / 2, ty, &fmt_mtime(mtime), dim, npx);
        let tl = fit_text(&type_label(name, *kind), c[4].saturating_sub(c[3] + u), npx);
        gfx::draw_text(c[3] + u / 2, ty, &tl, dim, npx);
    }
}

/// Eskizlar keşi: (yöl, fayl ölçami, eskiz).
static THUMB_CACHE: crate::sync::SpinLock<Vec<(String, usize, crate::image::Image)>> = crate::sync::SpinLock::new(Vec::new());

/// Rasmdan kiçik eskiz (eng katta tomoni `max`, eng-yaqin namuna).
fn make_thumb(img: &crate::image::Image, max: usize) -> crate::image::Image {
    let (w, h) = (img.w.max(1), img.h.max(1));
    let (tw, th) = if w >= h { (max, (h * max / w).max(1)) } else { ((w * max / h).max(1), max) };
    let (tw, th) = if w <= max && h <= max { (w, h) } else { (tw, th) };
    let mut px = Vec::with_capacity(tw * th);
    for y in 0..th {
        let sy = y * h / th;
        for x in 0..tw {
            px.push(img.px[sy * w + x * w / tw]);
        }
    }
    crate::image::Image { w: tw, h: th, px }
}

/// Fayl kengaytmasi (katta harflarda, 4 belgigaça).
fn ext_label(name: &str) -> String {
    let e = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    e.chars().take(4).collect::<String>().to_ascii_uppercase()
}

/// Katta fayl/papka ikonasi (grid uçun).
fn big_icon(kind: FKind, name: &str, x: usize, y: usize, s: usize) {
    if kind == FKind::Dir {
        // macOS uslubidagi koʻk papka
        gfx::fill_round_rect(x + s / 12, y + s / 6, s * 2 / 5, s / 4, s / 12, 0x3f8fe8);
        gfx::fill_round_rect(x + s / 12, y + s / 4, s * 5 / 6, s * 3 / 5, s / 10, 0x3f8fe8);
        gfx::fill_round_rect(x + s / 12, y + s / 3, s * 5 / 6, s * 13 / 20, s / 10, 0x62adff);
        gfx::fill_round_rect_a(x + s / 12, y + s / 3, s * 5 / 6, s / 6, s / 10, 0xffffff, 40);
        return;
    }
    // Hujjat varaqi
    let pw = s * 3 / 5;
    let ph = s * 5 / 6;
    let px0 = x + (s - pw) / 2;
    let py0 = y + s / 12;
    gfx::fill_round_rect(px0, py0, pw, ph, s / 14, 0xeef2f7);
    let fold = pw / 4;
    gfx::fill_poly(
        &[
            ((px0 + pw - fold) as f32, py0 as f32),
            ((px0 + pw) as f32, (py0 + fold) as f32),
            ((px0 + pw - fold) as f32, (py0 + fold) as f32),
        ],
        0xc4cfdd,
    );
    let c = kind.color();
    let inner_x = px0 + pw / 6;
    let inner_w = pw * 2 / 3;
    match kind {
        FKind::Image => {
            let ih = ph * 2 / 5;
            let iy = py0 + ph / 6;
            gfx::gradient_rect(inner_x, iy, inner_w, ih, 0x8fd0ff, 0xffd59e);
            hill(inner_x, iy, inner_w, ih, inner_w / 2, ih * 3 / 5, 0x2e8b58);
        }
        FKind::Audio => {
            let cx = px0 + pw / 2;
            let cy = py0 + ph * 3 / 8;
            gfx::fill_circle(cx - s / 12, cy + s / 12, s / 14, 0xff7a2f);
            fill_rect(cx - s / 12 + s / 16, cy - s / 8, (s / 30).max(1), s / 5, 0xff7a2f);
        }
        FKind::Video => {
            let cx = px0 + pw / 2;
            let cy = py0 + ph * 3 / 8;
            let t = s / 9;
            gfx::fill_poly(
                &[((cx - t / 2) as f32, (cy - t) as f32), ((cx + t) as f32, cy as f32), ((cx - t / 2) as f32, (cy + t) as f32)],
                0x8257ff,
            );
        }
        _ => {
            for k in 0..4 {
                fill_rect(inner_x, py0 + ph / 6 + k * ph / 10, inner_w * (4 - k % 2) / 4, (s / 30).max(1), 0x9aa8bb);
            }
        }
    }
    // Rangli belgi (kengaytma)
    let ext = ext_label(name);
    if !ext.is_empty() {
        let bh = s / 5;
        let by = py0 + ph - bh - s / 14;
        gfx::fill_round_rect(px0 + pw / 10, by, pw * 4 / 5, bh, bh / 3, c);
        gfx::draw_text_centered(px0 + pw / 2, by + bh / 10, &ext, OQ, bh * 4 / 5);
    }
}


/// Rasm oynasi: dekodlangan rasmni (yoki harakatli kadrni) nisbat saqlab körsatadi.

/// Oddiy matnli oyna (xabarlar).
fn draw_text_window(win: &Window) {
    let px = small();
    let lh = gfx::line_height(px, Font::Ui).max(px + 3);
    let pad = body();
    let mut ty = win.content_top() + pad / 3;
    for line in &win.lines {
        if ty + lh > win.y + win.h - pad / 2 {
            break;
        }
        gfx::draw_text(win.x + pad, ty, line, 0xe7edf6, px);
        ty += lh;
    }
}

// ---------------- Fayllar → Xususiyatlar oynasi ----------------


/// "Xususiyatlar" oynasi holati (Kind::Info oynasida).
struct PropsWin {
    path: String,
    name: String,
    p: fs::Props,
    /// Joriy foydalanuvçi ruxsatlarni özgartira oladimi (egasi / admin)
    can: bool,
}

/// Fayl / papka xususiyatlari oynasini oçadi (kontekst menyu yoki Alt+I).
fn open_props(windows: &mut Vec<Window>, path: &str, n: usize) {
    let p = match fs::props(path) {
        Ok(p) => p,
        Err(e) => {
            notify(tr(&crate::i18n::msg::PROP_TITLE), &alloc::format!("{}: {:?}", path, e), 0xff453a);
            return;
        }
    };
    // Şu yöl uçun oyna oçiq bölsa — uni yangilab old planga çiqaramiz
    if let Some(i) = windows.iter().position(|w| w.props.as_ref().is_some_and(|q| q.path == path)) {
        let mut w = windows.remove(i);
        w.hidden = false;
        props_refresh(&mut w);
        windows.push(w);
        return;
    }
    let (sw, sh) = gfx::size();
    let u = body();
    let (w, h) = ((u * 27).min(sw), (u * 26).min(sh.saturating_sub(menubar_h())));
    let x = (sw.saturating_sub(w) / 2 + (n % 4) * u).min(sw.saturating_sub(w));
    let y = (menubar_h() + u * 2 + (n % 4) * u).min(sh.saturating_sub(h));
    let name = String::from(path.trim_end_matches('/').rsplit('/').next().unwrap_or(path));
    let mut win = base(x, y, w, h, Kind::Info, alloc::format!("{} — {}", tr(&crate::i18n::msg::PROP_TITLE), name), Vec::new());
    let can = crate::security::may_chmod(p.owner, accounts::current_uid(), p.readonly);
    win.path = String::from(path);
    win.props = Some(Box::new(PropsWin { path: String::from(path), name, p, can }));
    windows.push(win);
}

fn props_refresh(win: &mut Window) {
    if let Some(d) = win.props.as_mut() {
        if let Ok(p) = fs::props(&d.path) {
            d.can = crate::security::may_chmod(p.owner, accounts::current_uid(), p.readonly);
            d.p = p;
        }
    }
}

/// Qator balandligi va ma'lumot qatorlari soni.
fn props_lh() -> usize {
    body() * 3 / 2
}

fn props_info_rows(d: &PropsWin) -> usize {
    if d.p.is_dir { 8 } else { 7 }
}

/// Ruxsat katakçasi (kim: 0 egasi / 1 guruh / 2 boşqalar; bit: 0 r / 1 w / 2 x).
fn props_cb(win: &Window, who: usize, bit: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let Some(d) = win.props.as_ref() else { return (0, 0, 0, 0) };
    let lh = props_lh();
    let gy = win.content_top() + u / 2 + props_info_rows(d) * lh + lh * 2 + lh;
    let col = win.x + u * 9 + bit * u * 5;
    let sz = u;
    (col + (u * 4 - sz) / 2, gy + who * lh + (lh - sz) / 2, sz, sz)
}

fn draw_props(win: &Window) {
    let Some(d) = win.props.as_ref() else { return draw_text_window(win) };
    let u = body();
    let px = small();
    let lh = props_lh();
    let (lx, vx) = (win.x + u, win.x + u * 8);
    let vw = (win.x + win.w).saturating_sub(vx + u);
    let mut y = win.content_top() + u / 2;
    let tz = time::tz_name();
    let kind = if d.p.is_dir { String::from(tr(&crate::i18n::msg::PROP_FOLDER)) } else { type_label(&d.name, FKind::of(&d.name, false)) };
    let size = alloc::format!("{} ({} B)", human_size(d.p.size), d.p.size);
    let mut owner = alloc::format!("{} (uid {})", accounts::username_of(d.p.owner), d.p.owner);
    if d.p.readonly {
        owner = alloc::format!("{} · {}", owner, tr(&crate::i18n::msg::PROP_SYSTEM));
    }
    let mut rows: Vec<(&str, String)> = alloc::vec![
        (tr(&crate::i18n::msg::PROP_NAME), d.name.clone()),
        (tr(&crate::i18n::msg::PROP_PATH), d.path.clone()),
        (tr(&crate::i18n::msg::PROP_TYPE), kind),
        (tr(&crate::i18n::msg::PROP_SIZE), size),
    ];
    if d.p.is_dir {
        let mut items = String::new();
        let _ = crate::i18n::write_template(&mut items, tr(&crate::i18n::msg::PROP_ITEMS_FMT), &[&d.p.files, &d.p.dirs]);
        rows.push((tr(&crate::i18n::msg::PROP_ITEMS), items));
    }
    rows.push((tr(&crate::i18n::msg::PROP_OWNER), owner));
    rows.push((tr(&crate::i18n::msg::PROP_CREATED), alloc::format!("{} ({})", fmt_mtime(d.p.ctime), tz)));
    rows.push((tr(&crate::i18n::msg::PROP_MODIFIED), alloc::format!("{} ({})", fmt_mtime(d.p.mtime), tz)));
    for (label, value) in &rows {
        gfx::draw_text(lx, y + (lh - px) / 2, label, 0x9fb0c3, px);
        gfx::draw_text(vx, y + (lh - px) / 2, &fit_text(value, vw, px), 0xeef3fa, px);
        y += lh;
    }
    // Ajratgiç va ruxsatlar sarlavhasi: "Ruxsatlar  rw-r--r--  (644)"
    y += lh / 2;
    fill_rect(lx, y, win.w.saturating_sub(u * 2), 1, 0x3a4458);
    y += lh / 2;
    let perm = crate::security::mode_string(d.p.mode);
    gfx::draw_text(lx, y + (lh - px) / 2, tr(&crate::i18n::msg::PROP_PERMS), OQ, px);
    gfx::draw_text_mono(vx, y + (lh - px) / 2, &alloc::format!("{}  ({:03o})", perm, d.p.mode & 0o777), 0x63a8ff, px);
    y += lh;
    // Ustun sarlavhalari
    let hpx = px * 9 / 10;
    for bit in 0..3 {
        let (cx, _, cw, _) = props_cb(win, 0, bit);
        gfx::draw_text_centered(cx + cw / 2, y + (lh - hpx) / 2, tr(&crate::i18n::msg::PROP_RWX[bit]), 0x9fb0c3, hpx);
    }
    for who in 0..3 {
        let (_, ry, _, rh) = props_cb(win, who, 0);
        gfx::draw_text(lx, ry + (rh.saturating_sub(px)) / 2, tr(&crate::i18n::msg::PROP_WHO[who]), 0xd3dae5, px);
        for bit in 0..3 {
            let (bx, by, bw, bh) = props_cb(win, who, bit);
            let on = d.p.mode & props_mask(who, bit) != 0;
            let (fill, edge, alpha) = match (on, d.can) {
                (true, true) => (accent(), accent(), 255),
                (true, false) => (0x5d6b80, 0x5d6b80, 255),
                (false, true) => (0x0f141d, 0x6a7891, 255),
                (false, false) => (0x0f141d, 0x3a4458, 160),
            };
            if alpha == 255 {
                gfx::fill_round_rect(bx, by, bw, bh, u / 4, fill);
            } else {
                fill_round_rect_a(bx, by, bw, bh, u / 4, fill, alpha);
            }
            gfx::round_outline(bx, by, bw, bh, u / 4, 1, edge);
            if on {
                // belgi ✓
                let (fx, fy, s) = (bx as f32, by as f32, bw as f32);
                let t = (s / 8.0).max(1.5);
                seg(fx + s * 0.22, fy + s * 0.52, fx + s * 0.42, fy + s * 0.72, t, OQ);
                seg(fx + s * 0.42, fy + s * 0.72, fx + s * 0.78, fy + s * 0.3, t, OQ);
            }
        }
    }
    if !d.can {
        let (_, ry, _, _) = props_cb(win, 2, 0);
        let ny = ry + lh;
        let npx = px * 85 / 100;
        gfx::draw_text(lx, ny, &fit_text(tr(&crate::i18n::msg::PROP_LOCKED), win.w.saturating_sub(u * 2), npx), 0xff9f0a, npx);
    }
}

/// Ruxsat biti: kim (0 egasi, 1 guruh, 2 boşqalar) va r/w/x.
fn props_mask(who: usize, bit: usize) -> u16 {
    (4u16 >> bit) << ((2 - who) * 3)
}

/// Katakçani bosiş: ruxsat bölsa — bitni almaştiradi, bölmasa — bildiriş.
fn props_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    if win.props.is_none() {
        return false;
    }
    for who in 0..3 {
        for bit in 0..3 {
            if !in_rect(props_cb(win, who, bit), cx, cy) {
                continue;
            }
            let d = win.props.as_mut().unwrap();
            if !d.can {
                notify(tr(&crate::i18n::msg::PROP_DENIED), tr(&crate::i18n::msg::PROP_LOCKED), 0xff453a);
                return true;
            }
            let mode = d.p.mode ^ props_mask(who, bit);
            match fs::chmod_as(&d.path, mode, accounts::current_uid()) {
                Ok(()) => {
                    props_refresh(win);
                    let d = win.props.as_ref().unwrap();
                    notify(tr(&crate::i18n::msg::PROP_CHANGED), &alloc::format!("{} · {}", d.name, crate::security::mode_string(d.p.mode)), 0x2fbf5f);
                }
                Err(_) => {
                    notify(tr(&crate::i18n::msg::PROP_DENIED), tr(&crate::i18n::msg::PROP_LOCKED), 0xff453a);
                    props_refresh(win);
                }
            }
            return true;
        }
    }
    false
}

/// Xususiyatlar self-testi: papka hajmi rekursiv yiğindisi va elementlar soni, ruxsat qatori
/// formatlaşi, egasi / admin özgartiradi, begona (admin emas) foydalanuvçiga rad.
pub fn self_test_props() -> Result<usize, &'static str> {
    use crate::security::{may_chmod, mode_string};
    use crate::abi::{OPEN_CREATE, OPEN_TRUNCATE, OPEN_WRITE};
    let mut n = 0;
    let mut check = |ok: bool, e: &'static str| -> Result<(), &'static str> {
        n += 1;
        if ok { Ok(()) } else { Err(e) }
    };
    for (m, want) in [(0o644, "rw-r--r--"), (0o755, "rwxr-xr-x"), (0o700, "rwx------"), (0o000, "---------"), (0o1777, "rwxrwxrwt"), (0o1666, "rw-rw-rwT")] {
        check(mode_string(m) == want, "mode_string formati notöğri")?;
    }
    check(props_mask(0, 0) == 0o400 && props_mask(1, 1) == 0o020 && props_mask(2, 2) == 0o001, "props_mask bitlari")?;
    // Sinov papkasi: a.txt (100 B) + ich/b.txt (250 B) → 350 B, 2 fayl, 1 papka
    let root = "/tmp/.xususiyat-sinov";
    let _ = fs::remove(&alloc::format!("{}/ich/b.txt", root));
    let _ = fs::remove(&alloc::format!("{}/ich", root));
    let _ = fs::remove(&alloc::format!("{}/a.txt", root));
    let _ = fs::remove(root);
    fs::mkdir(root).map_err(|_| "sinov papkasi yaratilmadi")?;
    fs::mkdir(&alloc::format!("{}/ich", root)).map_err(|_| "ich papkasi yaratilmadi")?;
    let put = |p: &str, len: usize| -> Result<(), &'static str> {
        let id = fs::open(p, OPEN_CREATE | OPEN_TRUNCATE | OPEN_WRITE).map_err(|_| "sinov fayli oçilmadi")?;
        fs::write(id, Some(0), &alloc::vec![b'z'; len]).map_err(|_| "sinov fayli yozilmadi")?;
        Ok(())
    };
    let a = alloc::format!("{}/a.txt", root);
    put(&a, 100)?;
    put(&alloc::format!("{}/ich/b.txt", root), 250)?;
    let p = fs::props(root).map_err(|_| "papka xususiyatlari öqilmadi")?;
    check(p.is_dir && p.size == 350, "papka hajmi yiğindisi notöğri")?;
    check(p.files == 2 && p.dirs == 1, "papka elementlari soni notöğri")?;
    let f = fs::props(&a).map_err(|_| "fayl xususiyatlari öqilmadi")?;
    check(!f.is_dir && f.size == 100 && f.files == 0, "fayl hajmi notöğri")?;
    check(mode_string(f.mode) == "rw-r--r--", "yangi fayl ruxsati rw-r--r-- emas")?;
    check(f.ctime <= f.mtime, "vaqtlar tartibi")?;
    // Begona foydalanuvçi (egasi emas, admin emas) — rad, ruxsat özgarmaydi
    let stranger = (60000u32..).find(|&u| u != f.owner && !accounts::is_admin_uid(u)).unwrap_or(60000);
    check(!may_chmod(f.owner, stranger, false), "begonaga ruxsat berildi")?;
    check(matches!(fs::chmod_as(&a, 0o777, stranger), Err(fs::FsError::Denied)), "chmod_as begonani rad etmadi")?;
    check(fs::props(&a).map(|q| q.mode & 0o777) == Ok(0o644), "rad etilgan chmod ruxsatni özgartirdi")?;
    // Egasi özgartira oladi; admin (uid 0 — yadro) ham
    check(may_chmod(stranger, stranger, false), "egasiga ruxsat berilmadi")?;
    check(!may_chmod(stranger, stranger, true) && !may_chmod(0, 0, true), "tizim fayli özgartirildi")?;
    check(fs::chmod_as(&a, 0o600, 0).is_ok(), "admin chmod_as rad etildi")?;
    check(fs::props(&a).map(|q| mode_string(q.mode)) == Ok(String::from("rw-------")), "chmod_as natijasi notöğri")?;
    // Tozalaş
    let _ = fs::remove(&alloc::format!("{}/ich/b.txt", root));
    let _ = fs::remove(&alloc::format!("{}/ich", root));
    let _ = fs::remove(&a);
    check(fs::remove(root).is_ok(), "sinov papkasi öçirilmadi")?;
    Ok(n)
}

/// Terminal qatorini ranglab chizadi: user@zamin (yashil), yöl (koʻk).
fn draw_term_line(x: usize, y: usize, s: &str, px: usize) -> usize {
    let base_col = 0xd3dae5;
    if let (Some(at), Some(gt)) = (s.find("@zamin:"), s.find("> ")) {
        if at < gt {
            let colon = at + "@zamin".len();
            let mut cx = gfx::draw_text_mono(x, y, &s[..colon], 0x5be37d, px);
            cx = gfx::draw_text_mono(cx, y, ":", base_col, px);
            cx = gfx::draw_text_mono(cx, y, &s[colon + 1..gt], 0x63a8ff, px);
            cx = gfx::draw_text_mono(cx, y, "> ", base_col, px);
            return gfx::draw_text_mono(cx, y, &s[gt + 2..], 0xf2f5fa, px);
        }
    }
    gfx::draw_text_mono(x, y, s, base_col, px)
}

/// SGR atributli vizual qator `src[a..b]`: har bir run öz rangida (fon — katak ostida,
/// qalin — 1 px siljitib qayta chiziladi). Qaytaradi — oxirgi belgidan keyingi x.
#[allow(clippy::too_many_arguments)]
fn draw_term_attr(x: usize, y: usize, src: &str, a: usize, b: usize, runs: &[(usize, crate::termbuf::Attr)], px: usize, lh: usize) -> usize {
    let adv = gfx::mono_advance(px);
    let mut cx = x;
    let mut p = a;
    while p < b {
        let at = crate::termbuf::attr_at(runs, p);
        let mut q = runs.iter().map(|r| r.0).find(|&o| o > p).unwrap_or(b).min(b);
        while !src.is_char_boundary(q) {
            q += 1;
        }
        let seg = &src[p..q];
        if at.bg != 0 {
            fill_rect(cx, y.saturating_sub(1), seg.chars().count() * adv, lh, crate::termbuf::PALETTE[at.bg as usize - 1]);
        }
        let col = if at.fg == 0 { 0xd3dae5 } else { crate::termbuf::PALETTE[at.fg as usize - 1] };
        if at.bold {
            gfx::draw_text_mono(cx + 1, y, seg, col, px);
        }
        cx = gfx::draw_text_mono(cx, y, seg, col, px);
        p = q;
    }
    cx
}

/// Terminal oynasi: toʻq fon, rangli prompt, blok kursor.
fn draw_terminal(win: &Window) {
    let px = small();
    let lh = gfx::line_height(px, Font::Mono).max(px + 3);
    let pad = body() * 3 / 4;
    let top = win.y + title_h();
    let r = radius();
    let bottom = win.y + win.h;
    fill_rect(win.x + 1, top, win.w.saturating_sub(2), bottom.saturating_sub(top + r), 0x0e121a);
    gfx::fill_round_rect(win.x + 1, bottom.saturating_sub(2 * r + 1), win.w.saturating_sub(2), 2 * r, r, 0x0e121a);
    let (_, vis) = term_geom(win);
    let (full, rows) = term_text(win);
    let total = rows.len();
    // pastga yopişgan (Ctrl+L dan keyin — tozalangan qatordan); yuqoriga aylantirilgan bölişi mumkin
    let (first, max) = term_first(win, &rows, vis);
    let sc = max - first;
    let li_cur = win.lines.len();
    // joriy qator: bola çiqişi atributlari, terilayotgan kiriş — standart rangda
    let mut cur_runs = win.vt.runs.clone();
    if !cur_runs.is_empty() {
        cur_runs.retain(|r| r.0 < win.cur.len());
        cur_runs.push((win.cur.len(), crate::termbuf::Attr::default()));
    }
    let mut ty = top + pad;
    let mut ex = win.x + pad;
    let adv = gfx::mono_advance(px);
    for &(li, a, b) in &rows[first..(first + vis).min(total)] {
        let src: &str = if li == li_cur { &full } else { &win.lines[li] };
        if let Some((sa, sb)) = win.tsel.and_then(|(p, q)| crate::termbuf::row_span((li, a, b), p, q)) {
            // tanlov — matn ostida koʻk fon
            let x0 = win.x + pad + src[a..sa].chars().count() * adv;
            gfx::blend_rect(x0, ty.saturating_sub(1), src[sa..sb].chars().count() * adv, lh, 0x2f88ff, 120);
        }
        let runs: &[(usize, crate::termbuf::Attr)] = if li == li_cur { &cur_runs } else { win.tattr.get(li).map_or(&[], |r| r.as_slice()) };
        ex = if runs.is_empty() { draw_term_line(win.x + pad, ty, &src[a..b], px) } else { draw_term_attr(win.x + pad, ty, src, a, b, runs, px, lh) };
        ty += lh;
    }
    if sc == 0 {
        // kursor — oxirgi vizual qator oxirida
        gfx::blend_rect(ex, ty - lh, gfx::mono_advance(px), px + 2, 0x5be37d, 190);
    }
    // öng çetda ingiçka aylantiriş çiziği
    if total > vis && max > 0 {
        let track_y = top + pad;
        let track_h = vis * lh;
        let thumb_h = (track_h * vis / total).max(px);
        let pos = (track_h - thumb_h) * first / max;
        let bx = (win.x + win.w).saturating_sub(pad / 2 + 4);
        gfx::blend_rect(bx, track_y, 3, track_h, 0xffffff, 28);
        gfx::blend_rect(bx, track_y + pos, 3, thumb_h, 0xc8d2e0, 170);
    }
}

/// Soat oynasi: analog siferblat + raqamli vaqt va sana.
fn draw_clock(win: &Window) {
    use crate::image::vector::{cos, sin};
    let t = time::now();
    draw_clock_tabs(win);
    if win.tab != 0 {
        draw_clock_extra(win);
        return;
    }
    let top = clock_tabs(win)[0].1 + body() * 2;
    let avail = (win.y + win.h).saturating_sub(top);
    let rr = (avail * 2 / 5).min(win.w / 5);
    let cx = win.x + body() + rr + body() / 2;
    let cy = top + avail / 2;
    gfx::fill_circle(cx, cy, rr + 3, 0x3a4458);
    gfx::fill_circle(cx, cy, rr, 0xf4f6fa);
    for k in 0..12 {
        let a = k as f32 * core::f32::consts::PI / 6.0;
        let d = rr as f32 * 0.82;
        let big = k % 3 == 0;
        gfx::fill_circle(
            (cx as f32 + cos(a) * d) as usize,
            (cy as f32 + sin(a) * d) as usize,
            if big { (rr / 18).max(2) } else { (rr / 30).max(1) },
            0x2b3240,
        );
    }
    let hand = |ang: f32, len: f32, wid: f32, col: Color| {
        let a = ang - core::f32::consts::FRAC_PI_2;
        let (dx, dy) = (cos(a), sin(a));
        let (nx, ny) = (-dy * wid, dx * wid);
        let (fx, fy) = (cx as f32, cy as f32);
        gfx::fill_poly(
            &[
                (fx + nx - dx * wid * 2.0, fy + ny - dy * wid * 2.0),
                (fx + dx * len + nx * 0.4, fy + dy * len + ny * 0.4),
                (fx + dx * len - nx * 0.4, fy + dy * len - ny * 0.4),
                (fx - nx - dx * wid * 2.0, fy - ny - dy * wid * 2.0),
            ],
            col,
        );
    };
    let tau = core::f32::consts::PI * 2.0;
    let hf = (t.hour % 12) as f32 + t.minute as f32 / 60.0;
    hand(hf / 12.0 * tau, rr as f32 * 0.5, rr as f32 * 0.05, 0x1b2130);
    hand((t.minute as f32 + t.second as f32 / 60.0) / 60.0 * tau, rr as f32 * 0.72, rr as f32 * 0.035, 0x1b2130);
    hand(t.second as f32 / 60.0 * tau, rr as f32 * 0.8, rr as f32 * 0.015, 0xff453a);
    gfx::fill_circle(cx, cy, (rr / 16).max(2), 0xff453a);
    // raqamli
    let tx = cx + rr + body() * 3 / 2;
    let big = (avail / 4).clamp(24, 72);
    gfx::draw_text(tx, cy.saturating_sub(big), &alloc::format!("{:02}:{:02}", t.hour, t.minute), 0xf4f8ff, big);
    let sana = alloc::format!("{}, {}-{} {}", weekday_short(t.year, t.month, t.day), t.day, month_name(t.month), t.year);
    gfx::draw_text(tx, cy + big / 4, &sana, 0x8ab4ff, small());
}

/// Matn muharriri: asboblar qatori (fayl nomi + Saqla), qator raqamlari, kursor.

/// Zamin logosi (olmos-yulduz), markaz va ölçam böyiça.
fn zamin_logo(cx: usize, cy: usize, s: usize) {
    let h = s / 2;
    let (fx, fy) = (cx as f32, cy as f32);
    let hf = h as f32;
    // tashqi yulduz: ikki kvadrat (biri 45° burilgan)
    gfx::fill_poly(&[(fx, fy - hf), (fx + hf, fy), (fx, fy + hf), (fx - hf, fy)], 0x2fbf5f);
    let q = hf * 0.72;
    gfx::fill_poly(&[(fx - q, fy - q), (fx + q, fy - q), (fx + q, fy + q), (fx - q, fy + q)], 0x2fbf5f);
    let i = hf * 0.55;
    gfx::fill_poly(&[(fx, fy - i), (fx + i, fy), (fx, fy + i), (fx - i, fy)], 0x0f2a1a);
    // tog' çöqqisi
    let m = hf * 0.4;
    gfx::fill_poly(&[(fx - m, fy + m * 0.6), (fx - m * 0.1, fy - m * 0.5), (fx + m * 0.3, fy + m * 0.1), (fx + m * 0.6, fy - m * 0.2), (fx + m, fy + m * 0.6)], 0x58e06a);
}

/// "Zamin OS haqida" oynasi.
fn draw_about(win: &Window) {
    let u = body();
    let cx = win.x + win.w / 2;
    let top = win.y + title_h();
    let ls = u * 4;
    zamin_logo(cx, top + u + ls / 2, ls);
    let mut y = top + u * 2 + ls;
    gfx::draw_text_centered(cx, y, "Zamin OS", 0xffffff, u * 3 / 2);
    y += u * 2;
    gfx::draw_text_centered(cx, y, &alloc::format!("Versiya {}", env!("CARGO_PKG_VERSION")), 0x5be37d, small());
    y += u * 3 / 2;
    for l in ["Rust'da noldan yozilgan ARM64 OS", "Oçiq · Xavfsiz · Tez · Barqaror", "Dasturçi: Abbosjon Dev", "zamin.app · info@zamin.app"] {
        gfx::draw_text_centered(cx, y, l, 0xaebccf, small() * 9 / 10);
        y += small() + u / 3;
    }
}

// ---------------- Mavzu: asosiy rang va fon rasmlari ----------------

const ACCENTS: [Color; 6] = [0x2f88ff, 0x2fbf5f, 0xbf5af2, 0xff9f0a, 0xff375f, 0x14b8c4];
const ACCENT_NAMES: [&str; 6] = ["Kök", "Yaşil", "Binafşa", "Töq sariq", "Pushti", "Firuza"];
const WALL_NAMES: [&str; 4] = ["Zamin manzarasi", "Tun", "Aurora", "Şafaq"];

const WALL_CUSTOM: usize = 4;

/// Fonlar soni: 4 ta ichki + (tanlangan bölsa) foydalanuvçi rasmi.
fn wall_count() -> usize {
    if crate::config::UI_WALL_PATH.lock().is_empty() { 4 } else { 5 }
}
fn wall_name(i: usize) -> &'static str {
    if i == WALL_CUSTOM { "Sizning rasmingiz" } else { WALL_NAMES[i % WALL_NAMES.len()] }
}
/// Hozir tanlangan fon (yaroqsiz bölsa — 0).
fn sel_wall() -> usize {
    let v = crate::config::UI_WALL.load(Ordering::Relaxed) as usize;
    if v < wall_count() { v } else { 0 }
}

/// Rasmni maydonni toʻliq qoplaydigan qilib kesadi va masştablaydi ("cover").
fn cover(img: &crate::image::Image, w: usize, h: usize) -> crate::image::Image {
    let (iw, ih) = (img.w.max(1), img.h.max(1));
    // manbadagi kesiş töğriburçagi
    let (cw, ch) = if iw * h > ih * w { (ih * w / h, ih) } else { (iw, iw * h / w) };
    let (ox, oy) = ((iw - cw.min(iw)) / 2, (ih - ch.min(ih)) / 2);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let sy = oy + y * ch / h;
        for x in 0..w {
            px.push(img.px[sy.min(ih - 1) * iw + (ox + x * cw / w).min(iw - 1)]);
        }
    }
    crate::image::Image { w, h, px }
}

/// Fonni yasaydi: 0 — foto, 1..3 — protsedural, 4 — foydalanuvçi rasmi.
fn build_wallpaper(idx: usize, w: usize, h: usize, photo: &Option<crate::image::Image>) -> Option<crate::image::Image> {
    match idx {
        0 => photo.as_ref().map(|p| if p.w == w && p.h == h { p.clone() } else { cover(p, w, h) }),
        WALL_CUSTOM => {
            let path = crate::config::UI_WALL_PATH.lock().clone();
            let name = path.rsplit('/').next().unwrap_or("");
            let img = fs::read_all(&path).ok().and_then(|d| crate::image::decode_file(name, &d));
            match img {
                Some(im) => Some(cover(&im, w, h)),
                None => photo.as_ref().map(|p| cover(p, w, h)),
            }
        }
        i => Some(make_wallpaper(i, w, h)),
    }
}

/// Tanlangan asosiy rang (tanlov fonlari, belgilar).
fn accent() -> Color {
    ACCENTS[(crate::config::UI_ACCENT.load(Ordering::Relaxed) as usize) % ACCENTS.len()]
}

/// Foto-fon eskizi (ish stoli fonni dekodlaganda yasaladi).
static PHOTO_THUMB: crate::sync::SpinLock<Option<crate::image::Image>> = crate::sync::SpinLock::new(None);

fn mix(a: Color, b: Color, t: u32) -> Color {
    // t: 0..=256
    let ch = |sh: u32| (((a >> sh) & 0xff) * (256 - t) + ((b >> sh) & 0xff) * t) / 256;
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// Protsedural fon rasmi (1 — Tün, 2 — Aurora, 3 — Şafaq) istalgan ölçamda.
fn make_wallpaper(idx: usize, w: usize, h: usize) -> crate::image::Image {
    use crate::image::vector::sin;
    let mut px = alloc::vec![0u32; w * h];
    let hash = |x: usize, y: usize| -> u32 {
        let mut v = (x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663);
        v ^= v >> 13;
        v = v.wrapping_mul(0x5bd1e995);
        v ^ (v >> 15)
    };
    let vgrad = |stops: &[(u32, Color)], t: u32| -> Color {
        // t: 0..=1000
        for k in 1..stops.len() {
            if t <= stops[k].0 {
                let (t0, c0) = stops[k - 1];
                let (t1, c1) = stops[k];
                return mix(c0, c1, ((t - t0) * 256 / (t1 - t0).max(1)).min(256));
            }
        }
        stops[stops.len() - 1].1
    };
    match idx {
        1 => {
            // Tun: chuqur kök osmon, yulduzlar, oy
            let stops = [(0, 0x0d1b3d), (600, 0x081127), (1000, 0x03060e)];
            for y in 0..h {
                let c = vgrad(&stops, (y * 1000 / h.max(1)) as u32);
                for x in 0..w {
                    let hv = hash(x, y);
                    px[y * w + x] = if hv % 1400 == 0 { mix(c, 0xffffff, 120 + (hv >> 24) % 136) } else { c };
                }
            }
            let (mx, my, mr) = (w * 4 / 5, h / 4, (h / 14).max(3));
            for y in my.saturating_sub(mr * 3)..(my + mr * 3).min(h) {
                for x in mx.saturating_sub(mr * 3)..(mx + mr * 3).min(w) {
                    let (dx, dy) = (x as isize - mx as isize, y as isize - my as isize);
                    let d2 = (dx * dx + dy * dy) as usize;
                    let (cx2, cy2) = (dx + mr as isize / 2, dy - mr as isize / 3);
                    let cut = ((cx2 * cx2 + cy2 * cy2) as usize) < mr * mr;
                    if d2 < mr * mr && !cut {
                        px[y * w + x] = 0xf3eed2;
                    } else if d2 < mr * mr * 9 {
                        let t = (256 - (d2 * 256 / (mr * mr * 9)) as u32) / 6;
                        px[y * w + x] = mix(px[y * w + x], 0x8fa6e8, t);
                    }
                }
            }
        }
        2 => {
            // Aurora: toʻq fon va yashil-firuza yogʻdu tasmalari
            let stops = [(0, 0x061a24), (1000, 0x020608)];
            for y in 0..h {
                let c = vgrad(&stops, (y * 1000 / h.max(1)) as u32);
                for x in 0..w {
                    px[y * w + x] = c;
                }
            }
            for band in 0..3 {
                let (col, base, amp, wid) = match band {
                    0 => (0x3cf08a, 0.36, 0.08, 0.06),
                    1 => (0x18c9c4, 0.46, 0.06, 0.05),
                    _ => (0x8a5cff, 0.26, 0.05, 0.04),
                };
                for x in 0..w {
                    let fx = x as f32 / w as f32;
                    let cy = h as f32 * (base + amp * sin(fx * 7.0 + band as f32 * 1.7) + 0.02 * sin(fx * 23.0));
                    let sig = h as f32 * wid;
                    let y0 = (cy - sig * 3.0).max(0.0) as usize;
                    let y1 = ((cy + sig * 1.2) as usize).min(h);
                    for y in y0..y1 {
                        let d = (y as f32 - cy) / sig;
                        let k = if d < 0.0 { 1.0 / (1.0 + d * d * 0.35) } else { 1.0 / (1.0 + d * d * 4.0) };
                        let t = (k * 200.0) as u32;
                        px[y * w + x] = mix(px[y * w + x], col, t.min(256));
                    }
                }
            }
            for y in 0..h {
                for x in 0..w {
                    if hash(x, y) % 2500 == 0 && y < h * 2 / 3 {
                        px[y * w + x] = mix(px[y * w + x], 0xffffff, 160);
                    }
                }
            }
        }
        _ => {
            // Şafaq: quyosh botişi, quyoş va ikki qavat togʻ
            let stops = [(0, 0x241a52), (380, 0x7d3a7a), (620, 0xff7a59), (760, 0xffc46b), (1000, 0xffc46b)];
            for y in 0..h {
                let c = vgrad(&stops, (y * 1000 / h.max(1)) as u32);
                for x in 0..w {
                    px[y * w + x] = c;
                }
            }
            let (sx, sy, sr) = (w / 2, h * 66 / 100, (h / 9).max(3));
            for y in sy.saturating_sub(sr)..(sy + sr).min(h) {
                for x in sx.saturating_sub(sr)..(sx + sr).min(w) {
                    let (dx, dy) = (x as isize - sx as isize, y as isize - sy as isize);
                    if ((dx * dx + dy * dy) as usize) < sr * sr {
                        px[y * w + x] = mix(px[y * w + x], 0xfff1c9, 220);
                    }
                }
            }
            for (layer, col) in [(0, 0x5a2e6b), (1, 0x2a1838)] {
                for x in 0..w {
                    let fx = x as f32 / w as f32;
                    let top = if layer == 0 {
                        h as f32 * (0.62 + 0.07 * sin(fx * 9.0 + 1.0) + 0.03 * sin(fx * 27.0))
                    } else {
                        h as f32 * (0.74 + 0.06 * sin(fx * 6.0 + 2.5) + 0.025 * sin(fx * 31.0))
                    };
                    for y in (top.max(0.0) as usize)..h {
                        px[y * w + x] = col;
                    }
                }
            }
        }
    }
    crate::image::Image { w, h, px }
}

const SETTINGS_TABS: [(&str, Color); 7] = [
    ("Umumiy", 0x8a93a6),
    ("Ekran", 0x2f88ff),
    ("Övoz", 0xff375f),
    ("Tarmoq", 0x34c759),
    ("Foydalanuvçilar", 0xff9f0a),
    ("Xavfsizlik", 0xbf5af2),
    ("Sana va vaqt", 0x64d2ff),
];

// ---------------- Sozlamalar → Sana va vaqt (NTP, vaqt mintaqasi) ----------------

/// Vaqt mintaqalari (UTC dan farq, daqiqa) va namunaviy şahar.
const TZ_LIST: [(i32, &str); 31] = [
    (-720, ""), (-660, ""), (-600, "Gavayi"), (-540, "Alyaska"), (-480, "Los-Anjeles"), (-420, "Denver"),
    (-360, "Mexiko"), (-300, "Nyu-York"), (-240, "Karakas"), (-180, "San-Paulu"), (-120, ""), (-60, "Azor"),
    (0, "London"), (60, "Berlin"), (120, "Qohira"), (180, "Moskva"), (210, "Tehron"), (240, "Dubay"),
    (270, "Kobul"), (300, "Toşkent"), (330, "Dehli"), (345, "Katmandu"), (360, "Olmaota"), (420, "Bangkok"),
    (480, "Pekin"), (540, "Tokio"), (570, "Adelaida"), (600, "Sidney"), (720, "Oklend"), (780, "Tonga"),
    (840, "Kiritimati"),
];

struct TimeForm {
    server: String,
    focus: bool,
    msg: Option<(String, bool)>, // (matn, xatomi)
    loaded: bool,
}

static TFORM: crate::sync::SpinLock<TimeForm> =
    crate::sync::SpinLock::new(TimeForm { server: String::new(), focus: false, msg: None, loaded: false });

fn tz_label(m: i32) -> String {
    let a = m.unsigned_abs();
    let off = if a % 60 == 0 {
        alloc::format!("UTC{}{}", if m < 0 { '−' } else { '+' }, a / 60)
    } else {
        alloc::format!("UTC{}{}:{:02}", if m < 0 { '−' } else { '+' }, a / 60, a % 60)
    };
    match TZ_LIST.iter().find(|t| t.0 == m) {
        Some((_, c)) if !c.is_empty() => alloc::format!("{} ({})", off, c),
        _ => off,
    }
}

/// Geometriya: 0 — NTP almaştirgiç, 1 — server maydoni, 2 — ◀, 3 — ▶, 4 — "Hozir sinxronlaş".
fn time_rect(win: &Window, k: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (_, x, y0, _) = settings_geo(win);
    let rw = (win.x + win.w).saturating_sub(x + u);
    let lbl = small() * 4 / 5 + u / 3; // maydon ustidagi yozuv
    let h = u * 3 / 2;
    let y = y0 + u * 2;
    let y1 = y + h + u + lbl;
    let y2 = y1 + h + u + lbl;
    let y3 = y2 + h + u;
    match k {
        0 => (x, y + u / 8, u * 5 / 2, u * 5 / 4),
        1 => (x, y1, rw.min(u * 18), h),
        2 => (x, y2, h, h),
        3 => (x + h + u * 11, y2, h, h),
        _ => (x, y3, u * 9, h),
    }
}

fn draw_time(win: &Window) {
    let u = body();
    let (_, x, _, _) = settings_geo(win);
    let rw = (win.x + win.w).saturating_sub(x + u);
    let fpx = small() * 9 / 10;
    let lpx = small() * 4 / 5;
    let mut f = TFORM.lock();
    if !f.loaded {
        f.server = crate::net::sntp::server();
        f.loaded = true;
    }
    // 0) Avtomatik (NTP) almaştirgiçi
    let auto = crate::net::sntp::auto();
    let (sx, sy, sw, sh) = time_rect(win, 0);
    gfx::fill_round_rect(sx, sy, sw, sh, sh / 2, if auto { accent() } else { 0x3a4458 });
    let kr = sh / 2 - 3;
    gfx::fill_circle(if auto { sx + sw - sh / 2 } else { sx + sh / 2 }, sy + sh / 2, kr, OQ);
    gfx::draw_text(sx + sw + u * 2 / 3, sy + (sh - fpx) / 2, "Avtomatik (NTP orqali sinxronlaş)", OQ, fpx);
    // 1) NTP server maydoni
    let (fx, fy, fw, fh) = time_rect(win, 1);
    gfx::draw_text(fx, fy - lpx - u / 4, "NTP server (Enter — saqlaş)", 0x9fb0c3, lpx);
    gfx::fill_round_rect(fx, fy, fw, fh, u / 3, 0x0f141d);
    gfx::round_outline(fx, fy, fw, fh, u / 3, if f.focus { 2 } else { 1 }, if f.focus { accent() } else { 0x3a4458 });
    let t = fit_text(&f.server, fw.saturating_sub(u), fpx);
    let ty = fy + (fh - fpx) / 2;
    gfx::draw_text(fx + u / 2, ty, &t, OQ, fpx);
    if f.focus {
        let cxp = fx + u / 2 + gfx::text_width(&t, fpx) + 1;
        fill_rect(cxp.min(fx + fw - 3), ty, 2, fpx, accent());
    }
    if let Some(ip) = crate::net::sntp::dhcp_server() {
        let note = alloc::format!("DHCP server bergan: {}.{}.{}.{} (ustun)", ip[0], ip[1], ip[2], ip[3]);
        let n = fit_text(&note, (x + rw).saturating_sub(fx + fw + u * 2 / 3), lpx);
        gfx::draw_text(fx + fw + u * 2 / 3, fy + (fh - lpx) / 2, &n, 0x6f7f95, lpx);
    }
    // 2–3) Vaqt mintaqasi: ◀ [UTC+5 (Toşkent)] ▶
    let (ax, ay, aw, ah) = time_rect(win, 2);
    let (bx, _, _, _) = time_rect(win, 3);
    gfx::draw_text(ax, ay - lpx - u / 4, "Vaqt mintaqasi", 0x9fb0c3, lpx);
    for (k, arrow) in [(2usize, "‹"), (3, "›")] {
        let (px, py, pw, ph) = time_rect(win, k);
        fill_round_rect_a(px, py, pw, ph, ph / 2, 0xffffff, 26);
        gfx::draw_text_centered(px + pw / 2, py + (ph - small()) / 2, arrow, OQ, small());
    }
    fill_round_rect_a(ax + aw + u / 3, ay, bx.saturating_sub(ax + aw + u * 2 / 3), ah, u / 3, 0xffffff, 12);
    let tz = tz_label(time::tz_minutes());
    gfx::draw_text_centered((ax + aw + bx) / 2, ay + (ah - fpx) / 2, &tz, OQ, fpx);
    // 4) Hozir sinxronlaş + xabar
    let (cx, cy, cw, ch) = time_rect(win, 4);
    let on = crate::net::is_configured();
    if on {
        gfx::fill_round_rect(cx, cy, cw, ch, ch / 2, accent());
    } else {
        fill_round_rect_a(cx, cy, cw, ch, ch / 2, 0xffffff, 30);
    }
    gfx::draw_text_centered(cx + cw / 2, cy + (ch - fpx) / 2, "Hozir sinxronlaş", OQ, fpx);
    let (mtxt, mcol) = match &f.msg {
        Some((m, true)) => (m.clone(), 0xff6b60),
        Some((m, false)) => (m.clone(), 0x30d158),
        None if f.focus => (String::from("Enter — saqlaş · Esc — bekor"), 0x6f7f95),
        None => (String::new(), 0),
    };
    drop(f);
    if !mtxt.is_empty() {
        let mx0 = cx + cw + u * 2 / 3;
        let t = fit_text(&mtxt, (x + rw).saturating_sub(mx0), lpx);
        gfx::draw_text(mx0, cy + (ch - lpx) / 2, &t, mcol, lpx);
    }
    // Joriy holat
    let now = time::now();
    let src = crate::timer::source();
    let src_txt = match (src, crate::net::sntp::last_sync()) {
        (crate::timer::TimeSource::Ntp, Some((ago, st))) => alloc::format!("NTP · {} · {} s oldin, stratum {}", crate::net::sntp::server_label(), ago, st),
        (crate::timer::TimeSource::Pl031, _) => String::from("PL031 (apparat soati)"),
        (crate::timer::TimeSource::Uefi, _) => String::from("UEFI GetTime (firmware soati)"),
        (s, _) => String::from(s.name()),
    };
    let sync_txt = match crate::net::sntp::last_sync() {
        Some((ago, _)) => alloc::format!("{} s oldin", ago),
        None if !auto => String::from("öçiq"),
        None if !on => String::from("tarmoq yöq"),
        None => String::from("hali bölmadi"),
    };
    kv_table(x, cy + ch + u, rw, &[
        ("Joriy vaqt", alloc::format!("{} ({})", time::format_datetime(&now), time::tz_name())),
        ("Manba", src_txt),
        ("Oxirgi NTP sinxronlaş", sync_txt),
    ]);
}

fn time_save_msg(f: &mut TimeForm, what: &str) {
    f.msg = Some(if crate::config::save_current() {
        (alloc::format!("{} — diskka saqlandi", what), false)
    } else {
        (alloc::format!("{} — qöllandi (disk yöq, saqlanmadi)", what), false)
    });
}

fn time_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    let hit = |k: usize| {
        let (x, y, w, h) = time_rect(win, k);
        cx >= x && cx < x + w && cy >= y && cy < y + h
    };
    let mut f = TFORM.lock();
    let (sx, sy, _, sh) = time_rect(win, 0);
    if hit(0) || (cy >= sy && cy < sy + sh && cx >= sx && cx < sx + body() * 16) {
        let on = !crate::net::sntp::auto();
        crate::net::sntp::set_auto(on);
        if on {
            crate::net::sntp::request_sync();
        }
        f.focus = false;
        time_save_msg(&mut f, if on { "Avtomatik sinxronlaş yoqildi" } else { "Avtomatik sinxronlaş öçirildi" });
        return true;
    }
    if hit(1) {
        f.focus = true;
        f.msg = None;
        return true;
    }
    for (k, step) in [(2usize, -1isize), (3, 1)] {
        if hit(k) {
            let cur = time::tz_minutes();
            let i = TZ_LIST.iter().position(|t| t.0 == cur).unwrap_or(19) as isize;
            let n = (i + step).rem_euclid(TZ_LIST.len() as isize) as usize;
            time::set_tz_minutes(TZ_LIST[n].0);
            f.focus = false;
            time_save_msg(&mut f, &alloc::format!("Mintaqa: {}", tz_label(TZ_LIST[n].0)));
            return true;
        }
    }
    if hit(4) {
        f.focus = false;
        f.msg = Some(if !crate::net::is_configured() {
            (String::from("Tarmoq sozlanmagan"), true)
        } else {
            crate::net::sntp::request_sync();
            (alloc::format!("Sörov yuborildi: {}", crate::net::sntp::server_label()), false)
        });
        return true;
    }
    if f.focus {
        f.focus = false;
        return true;
    }
    false
}

fn time_key(code: u16, shift: bool) {
    let mut f = TFORM.lock();
    if !f.focus {
        return;
    }
    match code {
        1 => {
            f.focus = false;
            f.server = crate::net::sntp::server();
            f.msg = None;
        }
        28 => {
            let s = String::from(f.server.trim());
            let ok = !s.is_empty() && s.len() <= 63 && !s.starts_with(['.', '-']) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
            if !ok {
                f.msg = Some((String::from("Server nomi notöğri (harf, raqam, '.', '-')"), true));
                return;
            }
            crate::net::sntp::set_server(&s);
            f.server = crate::net::sntp::server();
            f.focus = false;
            time_save_msg(&mut f, &alloc::format!("NTP server: {}", s));
            if crate::net::sntp::auto() {
                crate::net::sntp::request_sync();
            }
        }
        14 => {
            f.server.pop();
            f.msg = None;
        }
        _ => {
            if let Some(ch) = keycode_char(code, shift).map(|c| c.to_ascii_lowercase()).filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-') {
                if f.server.len() < 63 {
                    f.server.push(ch);
                    f.msg = None;
                }
            }
        }
    }
}

/// Sozlamalar geometriyasi: (yon panel eni, mazmun x, mazmun y, qator balandligi).
fn settings_geo(win: &Window) -> (usize, usize, usize, usize) {
    let u = body();
    let sbw = u * 9;
    (sbw, win.x + sbw + u, win.y + title_h() + u * 2 / 3, u * 7 / 4)
}

/// Ekran bölimidagi fon eskizi joyi (2×2 grid).
fn wall_thumb_rect(win: &Window, i: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (_, x, y, _) = settings_geo(win);
    let rw = (win.x + win.w).saturating_sub(x + u);
    let tw = (rw - u * 2) / 3;
    let th = tw * 9 / 16;
    let y0 = y + u * 2 + small() + u / 2;
    (x + (i % 3) * (tw + u), y0 + (i / 3) * (th + u * 3 / 2), tw, th)
}

/// Asosiy rang namunasi markazi va radiusi.
fn accent_swatch(win: &Window, i: usize) -> (usize, usize, usize) {
    let u = body();
    let (_, x, _, _) = settings_geo(win);
    let (_, ty, _, th) = wall_thumb_rect(win, 3);
    let y = ty + th + u * 2 + small() + u / 2;
    (x + u * 3 / 4 + i * (u * 2), y, u * 3 / 4)
}

/// Kalit–qiymat qatorlari jadvali.
fn kv_table(x: usize, y: usize, rw: usize, rows: &[(&str, String)]) {
    let u = body();
    let rh = u * 3 / 2;
    fill_round_rect_a(x, y, rw, rh * rows.len(), u / 2, 0xffffff, 12);
    for (i, (k, v)) in rows.iter().enumerate() {
        let ry = y + i * rh;
        if i > 0 {
            fill_rect(x + u / 2, ry, rw - u, 1, 0x2a3346);
        }
        let ty = ry + (rh - small()) / 2;
        gfx::draw_text(x + u / 2, ty, k, 0xdbe3ee, small() * 9 / 10);
        let kw = gfx::text_width(k, small() * 9 / 10);
        let v = fit_text(v, (rw / 2).max(rw.saturating_sub(kw + u * 2)), small() * 9 / 10);
        let vw = gfx::text_width(&v, small() * 9 / 10);
        gfx::draw_text((x + rw).saturating_sub(vw + u / 2), ty, &v, 0x8a9ab0, small() * 9 / 10);
    }
}

fn ip_str(ip: [u8; 4]) -> String {
    alloc::format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3])
}

/// Sozlamalar oynasi: çapda bölimlar, öngda tanlangan bölim (+ oçiq dialog).
fn draw_settings(win: &Window) {
    draw_settings_body(win);
    if win.tab == 4 && win.udlg.is_some() {
        draw_udlg(win);
    }
}

fn draw_settings_body(win: &Window) {
    let u = body();
    let top = win.y + title_h();
    let (sbw, x, y0, ih) = settings_geo(win);
    let r = radius();
    let bottom = win.y + win.h;
    fill_rect(win.x, top, sbw, (bottom - top).saturating_sub(r), 0x151b27);
    gfx::fill_round_rect(win.x, bottom.saturating_sub(2 * r), sbw, 2 * r, r, 0x151b27);
    fill_rect(win.x + r, bottom.saturating_sub(2 * r), sbw - r, 2 * r, 0x151b27);
    fill_rect(win.x + sbw, top, 1, bottom - top, 0x2a3346);
    for (i, (name, col)) in SETTINGS_TABS.iter().enumerate() {
        let iy = top + u / 2 + i * ih;
        if i == win.tab {
            fill_round_rect_a(win.x + u / 3, iy, sbw - u * 2 / 3, ih - 2, u / 3, accent(), 90);
        }
        let isz = small();
        gfx::fill_round_rect(win.x + u * 2 / 3, iy + (ih - isz) / 2, isz, isz, isz / 4, *col);
        let lbl = fit_text(name, sbw - u * 3, small() * 9 / 10);
        gfx::draw_text(win.x + u * 2 / 3 + isz + u / 2, iy + (ih - small()) / 2, &lbl, 0xdbe3ee, small() * 9 / 10);
    }
    let rw = (win.x + win.w).saturating_sub(x + u);
    gfx::draw_text(x, y0, SETTINGS_TABS[win.tab].0, OQ, u * 6 / 5);
    let y = y0 + u * 2;
    match win.tab {
        1 => {
            // Ekran: fon rasmi + asosiy rang
            gfx::draw_text(x, y, "Fon rasmi", 0x9fb0c3, small() * 9 / 10);
            let cur = sel_wall();
            for i in 0..win.thumbs.len() {
                let (tx, ty, tw, th) = wall_thumb_rect(win, i);
                if let Some(Some(t)) = win.thumbs.get(i) {
                    gfx::blit_scaled(tx, ty, tw, th, t.w, t.h, &t.px);
                } else {
                    fill_rect(tx, ty, tw, th, 0x222a3a);
                }
                if i == cur {
                    gfx::round_outline(tx.saturating_sub(3), ty.saturating_sub(3), tw + 6, th + 6, u / 3, 3, accent());
                } else {
                    gfx::round_outline(tx, ty, tw, th, 2, 1, 0x3a4458);
                }
                gfx::draw_text_centered(tx + tw / 2, ty + th + u / 4, wall_name(i), if i == cur { OQ } else { 0xaebccf }, small() * 4 / 5);
            }
            let (_, sy, sr) = accent_swatch(win, 0);
            gfx::draw_text(x, sy - sr - small() - u / 3, "Asosiy rang", 0x9fb0c3, small() * 9 / 10);
            let ca = crate::config::UI_ACCENT.load(Ordering::Relaxed) as usize % ACCENTS.len();
            for (i, c) in ACCENTS.iter().enumerate() {
                let (cx2, cy2, rr) = accent_swatch(win, i);
                if i == ca {
                    gfx::fill_circle(cx2, cy2, rr + 4, OQ);
                }
                gfx::fill_circle(cx2, cy2, rr, *c);
            }
            let (lx, ly, _) = accent_swatch(win, ACCENTS.len());
            gfx::draw_text(lx, ly.saturating_sub(small() / 2), ACCENT_NAMES[ca], 0xdbe3ee, small() * 9 / 10);
        }
        2 => {
            let present = crate::audio::sound::present();
            let vol = crate::audio::sound::volume() as usize;
            let muted = crate::audio::sound::muted();
            gfx::draw_text(x, y, "Övoz balandligi", 0x9fb0c3, small() * 9 / 10);
            let (tx, ty, tw, th) = vol_track(win);
            gfx::fill_round_rect(tx, ty, tw, th, th / 2, 0x2a3346);
            let fw = tw * vol / 100;
            let on = if muted { 0x5a6578 } else { accent() };
            if fw > 0 {
                gfx::fill_round_rect(tx, ty, fw.max(th), th, th / 2, on);
            }
            let kr = body() * 2 / 3;
            gfx::fill_circle(tx + fw, ty + th / 2, kr, OQ);
            gfx::fill_circle(tx + fw, ty + th / 2, kr / 3, on);
            let pct = if muted { String::from("Övozsiz") } else { alloc::format!("{}%", vol) };
            gfx::draw_text(tx + tw + body(), ty + th / 2 - small() / 2, &pct, OQ, small());
            let (bx, by, bw, bh) = mute_btn(win);
            fill_round_rect_a(bx, by, bw, bh, bh / 2, if muted { 0xff453a } else { 0xffffff }, if muted { 200 } else { 26 });
            status_speaker(bx + bh * 2 / 3, by + bh / 2, small(), true);
            gfx::draw_text(bx + bh * 4 / 3, by + (bh - small()) / 2, if muted { "Övozni yoqiş" } else { "Övozsiz" }, OQ, small() * 9 / 10);
            let y = by + bh + body();
            kv_table(x, y, rw, &[
                ("Qurilma", String::from(if present { "virtio-sound (faol)" } else { "Topilmadi" })),
                ("Çiqiş", String::from("PCM S16LE, 2 kanal")),
                ("Dekoderlar", String::from("WAV · AIFF · FLAC · MP3 · OGG")),
                ("Kodeklar", String::from("PCM · mu-law · A-law · ADPCM")),
            ]);
            if !present {
                gfx::draw_text(x, y + u * 6, "QEMU: -device virtio-sound-device bilan övoz eşitiladi", 0x6f7f95, small() * 4 / 5);
            }
        }
        3 => draw_net(win),
        4 => draw_users(win),
        6 => draw_time(win),
        5 => {
            let items = [
                ("W^X", "Kod — faqat öqiş, maʼlumot — bajarilmaydi"),
                ("PAN", "Yadro foydalanuvçi xotirasiga faqat nusxa orqali"),
                ("KASLR", "Yadro steklari har yuklanişda tasodifiy joyda"),
                ("Stek qörğoni", "Töliş aniqlanadi — faqat aybdor oqim töxtaydi"),
                ("Disk şifrlaş", "ZaminFS: ChaCha20-Poly1305"),
                ("Parollar", "PBKDF2-SHA256, kalit örab saqlanadi"),
                ("TLS", "X.509: muddat va host nomi tekşiruvi"),
            ];
            let rh = u * 2;
            fill_round_rect_a(x, y, rw, rh * items.len(), u / 2, 0xffffff, 12);
            for (i, (k, v)) in items.iter().enumerate() {
                let ry = y + i * rh;
                if i > 0 {
                    fill_rect(x + u / 2, ry, rw - u, 1, 0x2a3346);
                }
                gfx::fill_circle(x + u, ry + rh / 2, u / 3, 0x2fbf5f);
                gfx::draw_text(x + u * 2, ry + u / 5, k, OQ, small() * 9 / 10);
                gfx::draw_text(x + u * 2, ry + u / 5 + small(), &fit_text(v, rw - u * 3, small() * 4 / 5), 0x8a9ab0, small() * 4 / 5);
            }
        }
        _ => {
            let (sw, sh) = gfx::size();
            let (free_p, total_p) = crate::memory::frame::stats();
            let user = accounts::current().map(|a| a.username).unwrap_or_default();
            kv_table(x, y, rw, &[
                ("Tizim", String::from("Zamin OS")),
                ("Versiya", String::from(env!("CARGO_PKG_VERSION"))),
                ("Foydalanuvçi", user),
                ("Protsessor", String::from("AArch64 · 4 yadro")),
                ("Xotira", alloc::format!("{} / {} MB", (total_p - free_p) * 4 / 1024, total_p * 4 / 1024)),
                ("Ekran", alloc::format!("{} x {}", sw, sh)),
                ("Ish vaqti", { let s = crate::timer::uptime_ms() / 1000; alloc::format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }),
            ]);
        }
    }
}


// ---------------- Sozlamalar → Tarmoq: DHCP yoki qölda (statik IPv4) + IPv6 ----------------

const NET_LABELS: [&str; 6] = ["IP manzil", "Niqob", "Şlyuz", "DNS", "IPv6 manzil/prefiks", "IPv6 şlyuz"];
const NET_HINTS: [&str; 6] = [
    "masalan 203.0.113.7 yoki …/24",
    "255.255.255.0 yoki /24",
    "masalan 203.0.113.1",
    "masalan 1.1.1.1",
    "böş — SLAAC (avtomatik)",
    "masalan fe80::1",
];
const NET_APPLY: &str = "Qöllaş";

/// Tarmoq bölimi formasi: tanlangan rejim, 6 ta maydon (IP, niqob, şlyuz, DNS; IPv6 manzil/prefiks,
/// IPv6 şlyuz), fokus va xabar. IPv6 maydonlari ikkala rejimda ham tahrirlanadi (böş — SLAAC).
struct NetForm {
    manual: bool,
    fields: [String; 6],
    focus: Option<usize>,
    /// (matn, xatomi)
    msg: Option<(String, bool)>,
}

impl NetForm {
    fn new() -> NetForm {
        let mut f = NetForm { manual: false, fields: Default::default(), focus: None, msg: None };
        if let Some(c) = crate::net::static_cfg() {
            f.manual = true;
            f.fields[..4].clone_from_slice(&[ip_str(c.ip), ip_str(c.mask), ip_str(c.gw), ip_str(c.dns)]);
        }
        if let Some(c) = crate::net::ipv6::static_pref() {
            f.fields[4] = alloc::format!("{}/{}", crate::net::ipv6::fmt(&c.addr), c.plen);
            f.fields[5] = crate::net::ipv6::fmt(&c.gw);
        }
        f
    }
    /// Maydon tahrirlanadimi: IPv4 — faqat "Qölda" rejimida, IPv6 — doim.
    fn editable(&self, k: usize) -> bool {
        self.manual || k >= 4
    }
    /// Qölda rejimga ötilganda böş maydonlarni joriy (DHCP dan olingan) manzillar bilan töldiradi.
    fn prefill(&mut self) {
        if self.fields[..4].iter().all(|f| f.is_empty()) && crate::net::is_configured() {
            self.fields[..4].clone_from_slice(&[
                ip_str(crate::net::our_ip()),
                ip_str(crate::net::netmask()),
                ip_str(crate::net::gateway()),
                ip_str(crate::net::dns_server()),
            ]);
        }
    }
}

/// Rejim almaştirgiçi: 0 — "Avtomatik (DHCP)", 1 — "Qölda".
fn net_mode_btn(win: &Window, k: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (_, x, y0, _) = settings_geo(win);
    let rw = (win.x + win.w).saturating_sub(x + u);
    let bw = (rw.min(u * 18)) / 2;
    (x + k * bw, y0 + u * 2, bw, u * 3 / 2)
}

/// k-maydon (2×3 tör): IP | Niqob, Şlyuz | DNS, IPv6 manzil/prefiks | IPv6 şlyuz.
fn net_field(win: &Window, k: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (_, x, _, _) = settings_geo(win);
    let rw = (win.x + win.w).saturating_sub(x + u);
    let (_, my, _, mh) = net_mode_btn(win, 0);
    let fw = rw.saturating_sub(u) / 2;
    let rowh = small() * 4 / 5 + u / 4 + u * 3 / 2 + u / 2;
    let fy = my + mh + u / 2 + (k / 2) * rowh + small() * 4 / 5 + u / 4;
    (x + (k % 2) * (fw + u), fy, fw, u * 3 / 2)
}

fn net_apply_btn(win: &Window) -> (usize, usize, usize, usize) {
    let u = body();
    let (fx, fy, _, fh) = net_field(win, 4);
    let bw = gfx::text_width(NET_APPLY, small() * 9 / 10) + u * 3;
    (fx, fy + fh + u * 2 / 3, bw, u * 3 / 2)
}

fn draw_net(win: &Window) {
    let Some(f) = win.nform.as_ref() else { return };
    let u = body();
    let (_, x, _, _) = settings_geo(win);
    let rw = (win.x + win.w).saturating_sub(x + u);
    let fpx = small() * 9 / 10;
    // Rejim almaştirgiçi (segment)
    let (mx, my, _, mh) = net_mode_btn(win, 0);
    let (_, _, bw1, _) = net_mode_btn(win, 1);
    fill_round_rect_a(mx, my, bw1 * 2, mh, mh / 2, 0xffffff, 18);
    for (k, lbl) in ["Avtomatik (DHCP)", "Qölda"].iter().enumerate() {
        let (bx, by, bw, bh) = net_mode_btn(win, k);
        let on = f.manual == (k == 1);
        if on {
            gfx::fill_round_rect(bx + 2, by + 2, bw - 4, bh - 4, (bh - 4) / 2, accent());
        }
        let l = fit_text(lbl, bw.saturating_sub(u / 2), fpx);
        gfx::draw_text_centered(bx + bw / 2, by + (bh - fpx) / 2, &l, if on { OQ } else { 0xaebccf }, fpx);
    }
    // Maydonlar: DHCP rejimida — joriy manzillar (faqat öqiş uçun)
    let cfg = crate::net::is_configured();
    let live = [
        if cfg { ip_str(crate::net::our_ip()) } else { String::new() },
        if cfg { ip_str(crate::net::netmask()) } else { String::new() },
        if cfg { ip_str(crate::net::gateway()) } else { String::new() },
        if cfg { ip_str(crate::net::dns_server()) } else { String::new() },
    ];
    for k in 0..6 {
        let (fx, fy, fw, fh) = net_field(win, k);
        let ed = f.editable(k);
        gfx::draw_text(fx, fy - small() * 4 / 5 - u / 4, NET_LABELS[k], 0x9fb0c3, small() * 4 / 5);
        gfx::fill_round_rect(fx, fy, fw, fh, u / 3, if ed { 0x0f141d } else { 0x161c28 });
        let focused = ed && f.focus == Some(k);
        gfx::round_outline(fx, fy, fw, fh, u / 3, if focused { 2 } else { 1 }, if focused { accent() } else { 0x3a4458 });
        let ty = fy + (fh - fpx) / 2;
        let (txt, col) = if ed {
            if f.fields[k].is_empty() && !focused { (String::from(NET_HINTS[k]), 0x56637a) } else { (f.fields[k].clone(), OQ) }
        } else if live[k].is_empty() {
            (String::from("—"), 0x6f7f95)
        } else {
            (live[k].clone(), 0x8a9ab0)
        };
        let t = fit_text(&txt, fw.saturating_sub(u), fpx);
        gfx::draw_text(fx + u / 2, ty, &t, col, fpx);
        if focused {
            let cxp = fx + u / 2 + gfx::text_width(&t, fpx) + 1;
            fill_rect(cxp.min(fx + fw - 3), ty, 2, fpx, accent());
        }
    }
    // "Qöllaş" + xabar
    let (bx, by, bw, bh) = net_apply_btn(win);
    let pending = f.manual || crate::net::static_cfg().is_some() || f.fields[4..].iter().any(|x| !x.is_empty()) || crate::net::ipv6::static_pref().is_some();
    if pending {
        gfx::fill_round_rect(bx, by, bw, bh, bh / 2, accent());
    } else {
        fill_round_rect_a(bx, by, bw, bh, bh / 2, 0xffffff, 30);
    }
    gfx::draw_text_centered(bx + bw / 2, by + (bh - fpx) / 2, NET_APPLY, OQ, fpx);
    let mpx = small() * 4 / 5;
    let (mtxt, mcol) = match &f.msg {
        Some((m, true)) => (m.clone(), 0xff6b60),
        Some((m, false)) => (m.clone(), 0x30d158),
        None if f.focus.is_some() => (String::from("Tab — keyingi · Enter — qöllaş · Esc — çiqiş"), 0x6f7f95),
        None => (String::new(), 0),
    };
    if !mtxt.is_empty() {
        let mx0 = bx + bw + u * 2 / 3;
        let t = fit_text(&mtxt, (x + rw).saturating_sub(mx0), mpx);
        gfx::draw_text(mx0, by + (bh - mpx) / 2, &t, mcol, mpx);
    }
    // Joriy holat
    let up = crate::net::present();
    let m = crate::net::our_mac();
    let mac = alloc::format!("{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}", m[0], m[1], m[2], m[3], m[4], m[5]);
    let pfx = crate::net::ipcfg::mask_prefix(crate::net::netmask()).unwrap_or(32);
    let state = if cfg {
        if crate::net::is_static_active() { "Ulangan (statik)" } else { "Ulangan (DHCP)" }
    } else if up {
        "Sozlanmagan"
    } else {
        "—"
    };
    use crate::net::ipv6;
    let v4 = if cfg {
        alloc::format!("{}/{} · şlyuz {} · DNS {}", ip_str(crate::net::our_ip()), pfx, ip_str(crate::net::gateway()), ip_str(crate::net::dns_server()))
    } else {
        String::from("—")
    };
    let gw6 = ipv6::gateway6().map(|g| alloc::format!(" · şlyuz {}", ipv6::fmt(&g))).unwrap_or_default();
    let v6 = match (ipv6::global_addr(), ipv6::link_local_addr()) {
        (Some((a, p)), _) => alloc::format!("{}/{}{}", ipv6::fmt(&a), p, gw6),
        (None, Some(ll)) => alloc::format!("{} (link-local){}", ipv6::fmt(&ll), gw6),
        _ => String::from("—"),
    };
    kv_table(x, by + bh + u * 2 / 3, rw, &[
        ("Qurilma", if up { alloc::format!("virtio-net · {}", mac) } else { String::from("Topilmadi") }),
        ("Holat", String::from(state)),
        ("IPv4", v4),
        ("IPv6", v6),
    ]);
}

/// Tarmoq bölimiga bosiş. Bosildi — true.
fn net_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    let modes = [net_mode_btn(win, 0), net_mode_btn(win, 1)];
    let fields: [_; 6] = core::array::from_fn(|k| net_field(win, k));
    let apply = net_apply_btn(win);
    let Some(f) = win.nform.as_mut() else { return false };
    for (k, r) in modes.iter().enumerate() {
        if in_rect(*r, cx, cy) {
            f.manual = k == 1;
            f.msg = None;
            f.focus = if f.manual { f.prefill(); Some(0) } else { None };
            return true;
        }
    }
    for (k, r) in fields.iter().enumerate() {
        if in_rect(*r, cx, cy) {
            if !f.editable(k) {
                f.manual = true;
                f.prefill();
            }
            f.focus = Some(k);
            f.msg = None;
            return true;
        }
    }
    if in_rect(apply, cx, cy) {
        net_apply(f);
        return true;
    }
    f.focus.take().is_some()
}

/// Tarmoq maydoniga tugma: raqam, '.', '/', IPv6 da a-f va ':', Backspace, Tab (Shift+Tab), Enter.
/// Maydon fokusda bölmasa — klaviatura yutilmaydi.
fn net_key(win: &mut Window, code: u16, shift: bool) {
    let Some(f) = win.nform.as_mut() else { return };
    let Some(k) = f.focus.filter(|&k| f.editable(k)) else { return };
    // Tab aylanişi: "Qölda" — 6 maydon, DHCP — faqat IPv6 maydonlari
    let (first, n) = if f.manual { (0, 6) } else { (4, 2) };
    match code {
        15 => f.focus = Some(first + if shift { (k - first + n - 1) % n } else { (k - first + 1) % n }),
        28 => {
            if k < 5 {
                f.focus = Some(k + 1);
            } else {
                net_apply(f);
            }
            return;
        }
        14 => {
            f.fields[k].pop();
        }
        _ => {
            let v6 = k >= 4;
            let Some(ch) = keycode_char(code, shift)
                .map(|c| c.to_ascii_lowercase())
                .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '/' || (v6 && (matches!(c, 'a'..='f') || *c == ':')))
            else {
                return;
            };
            if f.fields[k].len() < if v6 { 43 } else { 18 } {
                f.fields[k].push(ch);
            }
        }
    }
    f.msg = None;
}

/// "Qöllaş": tekşiradi (IPv4 va IPv6 — ikkalasi ham), darhol qöllaydi va diskka saqlaydi.
fn net_apply(f: &mut NetForm) {
    use crate::net::ipv6;
    let v4 = if f.manual {
        match crate::net::ipcfg::from_fields(&f.fields[0], &f.fields[1], &f.fields[2], &f.fields[3]) {
            Ok(c) => Some(c),
            Err(e) => {
                f.msg = Some((String::from(e), true));
                return;
            }
        }
    } else {
        None
    };
    // IPv6: ikkala maydon böş — SLAAC, aks holda statik manzil/prefiks + şlyuz
    let v6 = match ipv6::from_fields(&f.fields[4], &f.fields[5]) {
        Ok(c) => c,
        Err(e) => {
            f.msg = Some((String::from(e), true));
            return;
        }
    };
    if v6 != ipv6::static_pref() {
        ipv6::set_static_pref(v6);
        ipv6::apply_static(v6);
        if v6.is_some() && crate::net::present() {
            let _ = crate::task::spawn_kernel("ipv6-tekşiruv", ipv6::check_worker, 0);
        }
    }
    let note6 = match v6 {
        Some(c) => {
            f.fields[4] = alloc::format!("{}/{}", ipv6::fmt(&c.addr), c.plen);
            f.fields[5] = ipv6::fmt(&c.gw);
            alloc::format!(" · IPv6 {}/{}", f.fields[4].split('/').next().unwrap_or(""), c.plen)
        }
        None => String::new(),
    };
    f.focus = None;
    let Some(c) = v4 else {
        let was_static = crate::net::static_cfg().is_some();
        crate::net::set_static_pref(None);
        let saved = crate::config::save_current();
        if was_static && crate::net::present() {
            let _ = crate::task::spawn_kernel("dhcp", crate::net::dhcp::rerun, 0);
        }
        let what = alloc::format!("{}{}", if saved { "DHCP tanlandi va saqlandi" } else { "DHCP tanlandi (disk yöq — faqat şu seans)" }, note6);
        notify("Tarmoq", &alloc::format!("Avtomatik (DHCP){}", note6), 0x34c759);
        f.msg = Some((what, false));
        return;
    };
    crate::net::set_static_pref(Some(c));
    crate::net::apply_static(c);
    let saved = crate::config::save_current();
    if crate::net::present() {
        let _ = crate::task::spawn_kernel("tarmoq-tekşiruv", net_check_worker, 0);
    }
    f.fields[..4].clone_from_slice(&[ip_str(c.ip), ip_str(c.mask), ip_str(c.gw), ip_str(c.dns)]);
    let pfx = crate::net::ipcfg::mask_prefix(c.mask).unwrap_or(32);
    let what = alloc::format!("Statik {}/{} qöllandi{}{}", ip_str(c.ip), pfx, if saved { " va saqlandi" } else { " (disk yöq)" }, note6);
    notify("Tarmoq", &what, 0x34c759);
    f.msg = Some((what, false));
}

/// Fon: statik sozlama qöllangandan keyin ping/DNS tekşiruvi (jurnalga).
extern "C" fn net_check_worker(_: usize) {
    if let Some(c) = crate::net::static_cfg() {
        crate::net::dhcp::report_static(c, false);
    }
}

// ---------------- Sozlamalar → Foydalanuvçilar: parol va yangi hisob ----------------

/// Foydalanuvçilar bölimidagi dialog turi.
#[derive(Clone, Copy, PartialEq)]
enum UdlgMode {
    /// Joriy foydalanuvçi parolini özgartiriş: eski, yangi, takror
    Passwd,
    /// Administrator yangi hisob qöşadi: töliq ism, login, parol
    AddUser,
}

struct UserDlg {
    mode: UdlgMode,
    fields: [String; 3],
    focus: usize,
    /// Login qölda tahrirlandimi (yöq bölsa — ismdan taklif qilinadi)
    login_edited: bool,
    err: Option<&'static str>,
}

impl UserDlg {
    fn new(mode: UdlgMode) -> UserDlg {
        UserDlg { mode, fields: [String::new(), String::new(), String::new()], focus: 0, login_edited: false, err: None }
    }
    fn title(&self) -> &'static str {
        match self.mode {
            UdlgMode::Passwd => "Parolni özgartiriş",
            UdlgMode::AddUser => "Yangi foydalanuvçi",
        }
    }
    fn label(&self, k: usize) -> &'static str {
        match (self.mode, k) {
            (UdlgMode::Passwd, 0) => "Eski parol",
            (UdlgMode::Passwd, 1) => "Yangi parol",
            (UdlgMode::Passwd, _) => "Yangi parolni takrorlang",
            (UdlgMode::AddUser, 0) => "Töliq ism",
            (UdlgMode::AddUser, 1) => "Login",
            (UdlgMode::AddUser, _) => "Parol (kamida 4 belgi)",
        }
    }
    /// Maydon yulduzça bilan yaşiriladimi.
    fn masked(&self, k: usize) -> bool {
        self.mode == UdlgMode::Passwd || k == 2
    }
    fn ok_label(&self) -> &'static str {
        match self.mode {
            UdlgMode::Passwd => "Saqlaş",
            UdlgMode::AddUser => "Qöşiş",
        }
    }
}

impl Drop for UserDlg {
    fn drop(&mut self) {
        // Parollar xotirada qolmasin
        for f in self.fields.iter_mut() {
            accounts::forget(core::mem::take(f));
        }
    }
}

/// Foydalanuvçilar röyxati: (x, y, eni, qator balandligi).
fn users_geo(win: &Window) -> (usize, usize, usize, usize) {
    let u = body();
    let (_, x, y0, _) = settings_geo(win);
    let rw = (win.x + win.w).saturating_sub(x + u);
    (x, y0 + u * 2, rw, u * 5 / 2)
}

const PASSWD_BTN: &str = "Parolni özgartiriş";
const ADD_USER_BTN: &str = "+ Foydalanuvçi qöşiş";

/// i-qatordagi "Parolni özgartiriş" tugmasi.
fn passwd_btn(win: &Window, i: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (x, y, rw, rh) = users_geo(win);
    let bw = gfx::text_width(PASSWD_BTN, small() * 4 / 5) + u * 3 / 2;
    let bh = u * 5 / 4;
    ((x + rw).saturating_sub(bw + u / 2), y + i * rh + (rh - bh) / 2, bw, bh)
}

/// Röyxat ostidagi "+ Foydalanuvçi qöşiş" tugmasi (n — hisoblar soni).
fn add_user_btn(win: &Window, n: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (x, y, _, rh) = users_geo(win);
    let bw = gfx::text_width(ADD_USER_BTN, small() * 9 / 10) + u * 2;
    (x, y + rh * n.max(1) + u * 2 / 3, bw, u * 3 / 2)
}

fn draw_users(win: &Window) {
    let u = body();
    let (x, y, rw, rh) = users_geo(win);
    let me = accounts::current();
    let me_name = me.as_ref().map(|a| a.username.clone()).unwrap_or_default();
    let list = accounts::all();
    fill_round_rect_a(x, y, rw, rh * list.len().max(1), u / 2, 0xffffff, 12);
    for (i, a) in list.iter().enumerate() {
        let ry = y + i * rh;
        if i > 0 {
            fill_rect(x + u / 2, ry, rw - u, 1, 0x2a3346);
        }
        let ar = u * 3 / 4;
        gfx::fill_circle(x + u + ar / 2, ry + rh / 2, ar, 0x1f8a46);
        let ini = a.full_name.chars().next().unwrap_or('?').to_uppercase().collect::<String>();
        gfx::draw_text_centered(x + u + ar / 2, ry + rh / 2 - small() / 2, &ini, OQ, small());
        let tx = x + u * 3;
        gfx::draw_text(tx, ry + u / 3, &a.full_name, OQ, small());
        gfx::draw_text(tx, ry + u / 3 + small() + 2, &alloc::format!("@{} · uid {}", a.username, a.uid), 0x8a9ab0, small() * 4 / 5);
        let mut badge = String::new();
        if a.admin {
            badge.push_str("Administrator");
        }
        let mut right = x + rw - u / 2;
        if a.username == me_name {
            if !badge.is_empty() {
                badge.push_str(" · ");
            }
            badge.push_str("Siz");
            let (bx, by, bw, bh) = passwd_btn(win, i);
            fill_round_rect_a(bx, by, bw, bh, bh / 2, accent(), 200);
            gfx::draw_text_centered(bx + bw / 2, by + (bh - small() * 4 / 5) / 2, PASSWD_BTN, OQ, small() * 4 / 5);
            right = bx.saturating_sub(u / 2);
        }
        let bw = gfx::text_width(&badge, small() * 4 / 5);
        gfx::draw_text(right.saturating_sub(bw), ry + (rh - small()) / 2, &badge, accent(), small() * 4 / 5);
    }
    if me.as_ref().is_some_and(|a| a.admin) {
        let (bx, by, bw, bh) = add_user_btn(win, list.len());
        fill_round_rect_a(bx, by, bw, bh, bh / 2, 0xffffff, 26);
        gfx::round_outline(bx, by, bw, bh, bh / 2, 1, 0x3a4458);
        gfx::draw_text_centered(bx + bw / 2, by + (bh - small() * 9 / 10) / 2, ADD_USER_BTN, OQ, small() * 9 / 10);
    } else {
        let (bx, by, _, _) = add_user_btn(win, list.len());
        gfx::draw_text(bx, by, "Yangi hisobni faqat administrator qöşa oladi", 0x6f7f95, small() * 4 / 5);
    }
}

/// Röyxatdagi tugmalarga bosiş (dialog yopiq).
fn users_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    let list = accounts::all();
    let me = accounts::current();
    if let Some(i) = me.as_ref().and_then(|m| list.iter().position(|a| a.username == m.username)) {
        if in_rect(passwd_btn(win, i), cx, cy) {
            win.udlg = Some(Box::new(UserDlg::new(UdlgMode::Passwd)));
            return true;
        }
    }
    if me.as_ref().is_some_and(|a| a.admin) && in_rect(add_user_btn(win, list.len()), cx, cy) {
        win.udlg = Some(Box::new(UserDlg::new(UdlgMode::AddUser)));
        return true;
    }
    false
}

/// Dialog kartasi: (x, y, eni, böyi).
fn udlg_card(win: &Window) -> (usize, usize, usize, usize) {
    let u = body();
    let top = win.y + title_h();
    let ch_area = (win.y + win.h).saturating_sub(top);
    let cw = (u * 22).min(win.w.saturating_sub(u * 2));
    let ch = u * 3 + 3 * (small() + u * 2) + u * 3 / 2 + u * 2;
    (win.x + (win.w - cw) / 2, top + ch_area.saturating_sub(ch) / 2, cw, ch)
}

/// k-maydon kiriş qutisi.
fn udlg_field(win: &Window, k: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (x, y, w, _) = udlg_card(win);
    let fy = y + u * 3 + k * (small() + u * 2) + small() + u / 6;
    (x + u, fy, w - u * 2, u * 3 / 2)
}

/// Pastki tugmalar: 0 — bekor, 1 — tasdiq.
fn udlg_btn(win: &Window, k: usize) -> (usize, usize, usize, usize) {
    let u = body();
    let (x, y, w, h) = udlg_card(win);
    let (bw, bh) = (u * 6, u * 3 / 2);
    let by = y + h - bh - u * 2 / 3;
    let bx = x + w - u - bw - if k == 0 { bw + u / 2 } else { 0 };
    (bx, by, bw, bh)
}

fn draw_udlg(win: &Window) {
    let Some(d) = win.udlg.as_ref() else { return };
    let u = body();
    let top = win.y + title_h();
    // Oynani xiralaştiriş
    fill_round_rect_a(win.x, top, win.w, (win.y + win.h).saturating_sub(top), radius(), 0x000000, 130);
    let (x, y, w, h) = udlg_card(win);
    gfx::fill_round_rect(x, y, w, h, u / 2, 0x1c2433);
    gfx::round_outline(x, y, w, h, u / 2, 1, 0x3a4458);
    gfx::draw_text(x + u, y + u * 2 / 3, d.title(), OQ, u * 11 / 10);
    for k in 0..3 {
        let (fx, fy, fw, fh) = udlg_field(win, k);
        gfx::draw_text(fx, fy - small() - u / 6, d.label(k), 0x9fb0c3, small() * 4 / 5);
        gfx::fill_round_rect(fx, fy, fw, fh, u / 3, 0x0f141d);
        let focused = k == d.focus;
        gfx::round_outline(fx, fy, fw, fh, u / 3, if focused { 2 } else { 1 }, if focused { accent() } else { 0x3a4458 });
        let shown: String = if d.masked(k) { d.fields[k].chars().map(|_| '*').collect() } else { d.fields[k].clone() };
        let px = small() * 9 / 10;
        let mut t = shown;
        // Uzun matnning oxiri körinadi
        while gfx::text_width(&t, px) > fw.saturating_sub(u) && !t.is_empty() {
            t.remove(0);
        }
        let ty = fy + (fh - px) / 2;
        gfx::draw_text(fx + u / 2, ty, &t, OQ, px);
        if focused {
            let cxp = fx + u / 2 + gfx::text_width(&t, px) + 1;
            fill_rect(cxp, ty, 2, px, accent());
        }
    }
    if let Some(e) = d.err {
        let (fx, fy, _, fh) = udlg_field(win, 2);
        gfx::draw_text(fx, fy + fh + u / 3, e, 0xff6b60, small() * 9 / 10);
    }
    for k in 0..2 {
        let (bx, by, bw, bh) = udlg_btn(win, k);
        if k == 1 {
            gfx::fill_round_rect(bx, by, bw, bh, bh / 2, accent());
        } else {
            fill_round_rect_a(bx, by, bw, bh, bh / 2, 0xffffff, 30);
        }
        let lbl = if k == 1 { d.ok_label() } else { "Bekor" };
        gfx::draw_text_centered(bx + bw / 2, by + (bh - small() * 9 / 10) / 2, lbl, OQ, small() * 9 / 10);
    }
    // Yordam — tugmalar çapida, ular bilan bir qatorda (ustma-ust tuşmaydi)
    let (b0x, b0y, _, b0h) = udlg_btn(win, 0);
    let hpx = small() * 7 / 10;
    let avail = b0x.saturating_sub(x + u + u / 2);
    let hint = if gfx::text_width("Tab — keyingi · Enter — tasdiq · Esc — bekor", hpx) <= avail { "Tab — keyingi · Enter — tasdiq · Esc — bekor" } else { "Tab · Enter · Esc" };
    gfx::draw_text(x + u, b0y + (b0h - hpx) / 2, &fit_text(hint, avail, hpx), 0x6f7f95, hpx);
}

/// Dialog oçiq: bosiş maydonni tanlaydi yoki tugmani bosadi; oyna içida hammasini yutadi.
fn udlg_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    if in_rect(udlg_btn(win, 0), cx, cy) {
        win.udlg = None;
        return true;
    }
    if in_rect(udlg_btn(win, 1), cx, cy) {
        udlg_submit(win);
        return true;
    }
    let mut hit = None;
    for k in 0..3 {
        if in_rect(udlg_field(win, k), cx, cy) {
            hit = Some(k);
        }
    }
    if let (Some(k), Some(d)) = (hit, win.udlg.as_mut()) {
        d.focus = k;
    }
    win.contains(cx, cy)
}

/// Dialogga tugma bosiş: harflar, Backspace, Tab (Shift+Tab), Enter.
fn udlg_key(win: &mut Window, code: u16, shift: bool) {
    if win.tab != 4 {
        return;
    }
    let Some(d) = win.udlg.as_mut() else { return };
    match code {
        15 => d.focus = if shift { (d.focus + 2) % 3 } else { (d.focus + 1) % 3 },
        28 => {
            if d.focus < 2 {
                d.focus += 1;
            } else {
                udlg_submit(win);
            }
            return;
        }
        14 => {
            d.fields[d.focus].pop();
            if d.mode == UdlgMode::AddUser && d.focus == 1 {
                d.login_edited = !d.fields[1].is_empty();
            }
        }
        _ => {
            let Some(ch) = keycode_char(code, shift) else { return };
            if d.fields[d.focus].chars().count() >= 64 {
                return;
            }
            d.fields[d.focus].push(ch);
            if d.mode == UdlgMode::AddUser && d.focus == 1 {
                d.login_edited = true;
            }
        }
    }
    if d.mode == UdlgMode::AddUser && d.focus == 0 && !d.login_edited {
        d.fields[1] = if d.fields[0].trim().is_empty() { String::new() } else { accounts::suggest_username(&d.fields[0]) };
    }
    d.err = None;
}

/// Tasdiq: tekşiradi va saqlaydi; xato bölsa dialogda körsatadi.
fn udlg_submit(win: &mut Window) {
    let Some(d) = win.udlg.as_mut() else { return };
    let res = match d.mode {
        UdlgMode::Passwd => passwd_apply(&d.fields[0], &d.fields[1], &d.fields[2]),
        UdlgMode::AddUser => add_user_apply(d.fields[0].trim(), &d.fields[1], &d.fields[2]),
    };
    match res {
        Ok(()) => win.udlg = None,
        Err(e) => {
            d.err = Some(e);
            // Eski parol notöğri — boşidan; mos kelmasa — takrorni qayta yozdiramiz
            if d.mode == UdlgMode::Passwd {
                d.focus = if e == "Eski parol notöğri" { 0 } else { 1 };
                for k in d.focus..3 {
                    accounts::forget(core::mem::take(&mut d.fields[k]));
                }
            }
        }
    }
}

/// Joriy foydalanuvçi parolini almaştiradi: disk kaliti qayta öraladi va sozlamalar saqlanadi.
fn passwd_apply(old: &str, new: &str, repeat: &str) -> Result<(), &'static str> {
    let mut me = accounts::current().ok_or("Tizimga heç kim kirmagan")?;
    // Avval arzon tekşiruvlar, keyin PBKDF2 (sekin)
    accounts::validate_password_change(true, new, repeat)?;
    accounts::validate_password_change(accounts::verify(&me, old), new, repeat)?;
    let key = accounts::master_key().ok_or("Disk kaliti oçilmagan")?;
    accounts::set_password(&mut me, &key, new);
    accounts::upsert(me.clone());
    accounts::set_current(Some(me));
    if crate::config::save_current() {
        notify("Parol özgartirildi", "Keyingi kirişda yangi parol işlatiladi", 0x2fbf5f);
    } else {
        notify("Parol özgartirildi", "Disk yöq — faqat şu seans uçun", 0xff9f0a);
    }
    Ok(())
}

/// Administrator yangi hisob qöşadi (uy papkasi bilan).
fn add_user_apply(full_name: &str, login: &str, password: &str) -> Result<(), &'static str> {
    if !accounts::current().is_some_and(|a| a.admin) {
        return Err("Faqat administrator qöşa oladi");
    }
    accounts::validate_new_user(full_name, login, password)?;
    let key = accounts::master_key().ok_or("Disk kaliti oçilmagan")?;
    let uid = accounts::next_uid();
    accounts::upsert(accounts::create(login, full_name, password, uid, false, &key));
    let _ = crate::config::save_current();
    let home = fs::setup_home(login, uid).unwrap_or_default();
    notify("Foydalanuvçi qöşildi", &alloc::format!("{} · @{} · uid {} · {}", full_name, login, uid, home), 0x2fbf5f);
    Ok(())
}

/// Övoz bölimidagi slayder yöli (x, y, eni, qalinligi).
fn vol_track(win: &Window) -> (usize, usize, usize, usize) {
    let u = body();
    let (_, x, y0, _) = settings_geo(win);
    let rw = (win.x + win.w).saturating_sub(x + u);
    let th = (u / 3).max(4);
    let y = y0 + u * 2 + small() + u;
    (x + u * 2 / 3, y, rw.saturating_sub(u * 5), th)
}

/// "Övozsiz" tugmasi.
fn mute_btn(win: &Window) -> (usize, usize, usize, usize) {
    let u = body();
    let (_, x, _, _) = settings_geo(win);
    let (_, ty, _, _) = vol_track(win);
    (x, ty + u * 3 / 2, u * 8, u * 3 / 2)
}

/// Slayder sudralayotganmi (tugma qöyib yuborilganda saqlanadi).
static VOL_DRAG: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Kursor x boʻyiça övoz balandligini örnatadi.
fn vol_set_from(win: &Window, cx: usize) {
    let (tx, _, tw, _) = vol_track(win);
    let v = (cx.saturating_sub(tx) * 100 + tw / 2) / tw.max(1);
    crate::audio::sound::set_volume(v.min(100) as u8);
}

/// Sozlamalar oynasiga bosiş (bölim, fon, rang). Bosildi — true.
fn settings_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    let u = body();
    let (sbw, _, _, ih) = settings_geo(win);
    let top = win.y + title_h();
    if cx >= win.x && cx < win.x + sbw && cy >= top + u / 2 {
        let i = (cy - top - u / 2) / ih;
        if i < SETTINGS_TABS.len() {
            win.tab = i;
            win.udlg = None;
            if let Some(f) = win.nform.as_mut() {
                f.focus = None;
            }
            TFORM.lock().focus = false;
            return true;
        }
    }
    if win.udlg.is_some() {
        if win.tab == 4 {
            return udlg_click(win, cx, cy);
        }
        win.udlg = None;
    }
    if win.tab == 4 && users_click(win, cx, cy) {
        return true;
    }
    if win.tab == 3 && net_click(win, cx, cy) {
        return true;
    }
    if win.tab == 6 && time_click(win, cx, cy) {
        return true;
    }
    if win.tab == 2 {
        let (tx, ty, tw, th) = vol_track(win);
        let kr = u * 2 / 3;
        if cx + kr >= tx && cx <= tx + tw + kr && cy + kr >= ty && cy <= ty + th + kr {
            vol_set_from(win, cx);
            VOL_DRAG.store(true, Ordering::Relaxed);
            return true;
        }
        let (bx, by, bw, bh) = mute_btn(win);
        if cx >= bx && cx < bx + bw && cy >= by && cy < by + bh {
            let m = !crate::audio::sound::muted();
            crate::audio::sound::set_muted(m);
            let _ = crate::config::save_current();
            return true;
        }
    }
    if win.tab == 1 {
        for i in 0..win.thumbs.len() {
            let (tx, ty, tw, th) = wall_thumb_rect(win, i);
            if cx >= tx && cx < tx + tw && cy >= ty && cy < ty + th {
                crate::config::UI_WALL.store(i as u8, Ordering::Relaxed);
                let _ = crate::config::save_current();
                notify("Sozlamalar", &alloc::format!("Fon: {}", wall_name(i)), 0x8a93a6);
                return true;
            }
        }
        for i in 0..ACCENTS.len() {
            let (sx, sy, sr) = accent_swatch(win, i);
            let (dx, dy) = (cx as isize - sx as isize, cy as isize - sy as isize);
            if ((dx * dx + dy * dy) as usize) <= (sr + 3) * (sr + 3) {
                crate::config::UI_ACCENT.store(i as u8, Ordering::Relaxed);
                let _ = crate::config::save_current();
                notify("Sozlamalar", &alloc::format!("Asosiy rang: {}", ACCENT_NAMES[i]), ACCENTS[i]);
                return true;
            }
        }
    }
    false
}

/// Brauzer oynasi: manzil qatori + boşlang'iç sahifa.


/// Rasm köruvçi: namunaviy "Zamin" manzarasi (osmon, quyoş, togʻlar).
fn draw_scene(win: &Window) {
    let (x, y) = (win.x + 1, win.y + title_h() + 1);
    let (w, h) = (win.w - 2, (win.y + win.h).saturating_sub(y + 1));
    // Osmon gradienti (quyoş botişi)
    gfx::gradient_rect(x, y, w, h * 5 / 6, 0x2b4a8c, 0xf0b36a);
    // Quyoş
    gfx::fill_circle(x + w * 3 / 4, y + h / 3, (h / 7).max(10), 0xfff1c0);
    gfx::fill_circle(x + w * 3 / 4, y + h / 3, (h / 9).max(7), SARIQ);
    // Togʻlar
    hill(x, y, w, h, w / 3, h * 2 / 3, 0x2a4740);
    hill(x, y, w, h, w * 2 / 3, h / 2, 0x1f5141);
    // Yer
    fill_rect(x, y + h * 5 / 6, w, h - h * 5 / 6, 0x143026);
}

/// Ijro holatini övoz qurilmasi bilan moslaştiradi (qurilma bölsa chaladi).
fn audio_sync(win: &Window) {
    if let Some(clip) = &win.clip {
        if win.playing {
            crate::audio::sound::play(&clip.samples, clip.rate, clip.channels, win.play_pos);
        } else {
            crate::audio::sound::stop();
        }
    }
}

/// Yumaloq burçakli vertikal gradient (qatorma-qator, burçak çeti hisoblanadi).
fn gradient_round_rect(x: usize, y: usize, w: usize, h: usize, r: usize, top: Color, bot: Color) {
    let lerp = |a: u32, b: u32, t: u32, n: u32| -> u32 {
        let ch = |sh: u32| -> u32 {
            let (ca, cb) = ((a >> sh) & 0xff, (b >> sh) & 0xff);
            ((ca * (n - t) + cb * t) / n) << sh
        };
        ch(16) | ch(8) | ch(0)
    };
    let r = r.min(w / 2).min(h / 2);
    for dy in 0..h {
        let inset = if dy < r || dy >= h - r {
            let d = if dy < r { r - dy } else { dy + 1 - (h - r) } as f32 - 0.5;
            let rr = r as f32;
            (rr - crate::image::vector::fsqrt((rr * rr - d * d).max(0.0))) as usize
        } else {
            0
        };
        let c = lerp(top, bot, dy as u32, h.max(1) as u32);
        fill_rect(x + inset, y + dy, w.saturating_sub(inset * 2), 1, c);
    }
}

/// Musiqa pleeri: muqova, nom, toʻlqin (ijro qilingan qismi rangli), tugma.
fn draw_audio(win: &Window) {
    let Some(clip) = &win.clip else { return };
    let u = body();
    let (a, x0, w0, ct) = win.audio_geo();
    // Muqova
    let ax = win.x + u;
    gradient_round_rect(ax, ct, a, a, u / 2, 0xff8a3d, 0x7a3cff);
    let (nc, ny) = (ax + a / 2, ct + a / 2);
    let s = a / 2;
    gfx::fill_circle(nc - s / 4, ny + s / 4, s / 7, OQ);
    gfx::fill_circle(nc + s / 4, ny + s / 6, s / 7, OQ);
    fill_rect(nc - s / 4 + s / 7 - 2, ny - s / 3, (s / 14).max(2), s * 7 / 12, OQ);
    fill_rect(nc + s / 4 + s / 7 - 2, ny - s * 2 / 5, (s / 14).max(2), s * 7 / 12, OQ);
    gfx::fill_poly(
        &[
            ((nc - s / 4 + s / 7 - 2) as f32, (ny - s / 3) as f32),
            ((nc + s / 4 + s / 7) as f32, (ny - s * 2 / 5) as f32),
            ((nc + s / 4 + s / 7) as f32, (ny - s * 2 / 5 + s / 7) as f32),
            ((nc - s / 4 + s / 7 - 2) as f32, (ny - s / 3 + s / 7) as f32),
        ],
        OQ,
    );
    // Nom va maʼlumot
    let name = win.path.rsplit('/').next().unwrap_or("");
    let stem = name.rsplit_once('.').map(|(n, _)| n).unwrap_or(name);
    let fmt = name.rsplit_once('.').map(|(_, e)| e.to_ascii_uppercase()).unwrap_or_default();
    gfx::draw_text(x0, ct, &fit_text(stem, w0, u * 6 / 5), 0xffffff, u * 6 / 5);
    let dur = clip.duration_ms();
    let info = alloc::format!(
        "{} · {} Hz · {} kanal · {}:{:02}",
        fmt,
        clip.rate,
        clip.channels,
        dur / 60000,
        (dur / 1000) % 60
    );
    gfx::draw_text(x0, ct + u * 3 / 2 + 2, &fit_text(&info, w0, small() * 9 / 10), 0x8ea0b6, small() * 9 / 10);
    // Toʻlqin
    let (_, _, r) = win.play_btn();
    let wy = ct + u * 3;
    let wh = a.saturating_sub(u * 3 + r * 2 + u);
    let mid = wy + wh / 2;
    let n = win.env.len().max(1);
    let played = if dur > 0 { win.play_pos.min(dur) as usize * w0 / dur as usize } else { 0 };
    let bw = (w0 / n).max(1);
    let peak = win.env.iter().map(|&(mn, mx)| (mn as i32).abs().max((mx as i32).abs())).max().unwrap_or(1).max(1) as usize;
    for (i, &(mn, mx)) in win.env.iter().enumerate() {
        let bx = x0 + i * w0 / n;
        let amp = ((mx as i32).abs().max((mn as i32).abs()) as usize * (wh / 2) * 9 / 10 / peak).max(1);
        let col = if bx < x0 + played { 0x34c759 } else { 0x3a4458 };
        gfx::fill_rect(bx, mid - amp, bw.saturating_sub(1).max(1), amp * 2, col);
    }
    // Tugma + vaqt
    let (px, py, r) = win.play_btn();
    gfx::fill_circle(px, py, r, if win.playing { 0xffd426 } else { 0x34c759 });
    if win.playing {
        fill_rect(px - r / 3, py - r / 2, r / 4, r, 0x06230f);
        fill_rect(px + r / 8, py - r / 2, r / 4, r, 0x06230f);
    } else {
        let t = r * 2 / 5;
        gfx::fill_poly(
            &[((px - t / 2) as f32, (py - t) as f32), ((px + t) as f32, py as f32), ((px - t / 2) as f32, (py + t) as f32)],
            0x06230f,
        );
    }
    let pos = win.play_pos.min(dur);
    let tt = alloc::format!("{}:{:02} / {}:{:02}", pos / 60000, (pos / 1000) % 60, dur / 60000, (dur / 1000) % 60);
    gfx::draw_text(px + r + u, py.saturating_sub(small() / 2), &tt, 0xe7edf6, small());
}

/// Dok: markazlashgan shaffof panel + ilova ikonalari (siçqon tagida kattaroq).
fn draw_dock(sw: usize, sh: usize, cx: usize, cy: usize, windows: &[Window]) {
    let (dx, dy, dw, dh, _icon, _gap) = dock_geom(sw, sh);
    let dr = dh * 3 / 8;
    gfx::shadow(dx, dy, dw, dh, dr, 8);
    fill_round_rect_a(dx, dy, dw, dh, dr, 0x1b2436, 210);
    fill_round_rect_a(dx + dr, dy, dw - 2 * dr, 1, 0, 0xffffff, 30); // yuqori yorugʻlik
    gfx::round_outline(dx, dy, dw, dh, dr, 1, 0x39435a);
    for (i, l) in LAUNCHERS.iter().enumerate() {
        let (ix, iy, isz) = dock_icon_rect(sw, sh, i);
        let hover = cx >= ix && cx < ix + isz && cy >= dy && cy < dy + dh;
        let open = windows.iter().any(|w| win_of_launcher(w, l.kind));
        if hover {
            // Fon yoritgichi + nomi (tooltip)
            fill_round_rect_a(ix - isz / 8, iy - isz / 8, isz + isz / 4, isz + isz / 4, isz / 4, 0xffffff, 24);
            let lw = gfx::text_width(l.label, small());
            let tx = (ix + isz / 2).saturating_sub(lw / 2 + body() / 2);
            let tipw = lw + body();
            let tipy = dy.saturating_sub(small() + body());
            fill_round_rect_a(tx, tipy, tipw, small() + body() / 2, (small() + body() / 2) / 3, 0x0b1424, 230);
            gfx::draw_text_centered(ix + isz / 2, tipy + body() / 4, l.label, OQ, small());
        }
        draw_icon(l.kind, l.color, ix, iy, isz);
        if l.kind == Kind::Trash && trash_count() > 0 {
            // Tola savat: ustida qogʻozlar
            gfx::fill_circle(ix + isz * 2 / 5, iy + isz * 3 / 10, isz / 10, 0xf4f6fa);
            gfx::fill_circle(ix + isz * 3 / 5, iy + isz / 4, isz / 11, 0xdfe6f0);
            gfx::fill_circle(ix + isz / 2, iy + isz / 5, isz / 12, 0xffffff);
        }
        if open {
            // Ishlayotgan ilova belgisi (nuqta)
            let d = (isz / 12).max(2);
            gfx::fill_circle(ix + isz / 2, dy + dh - d - 1, d, 0xcdd7e6);
        }
    }
}

/// Bitta ilova ikonasini chizadi (squircle plitka + belgisi).
fn draw_icon(kind: Kind, color: Color, x: usize, y: usize, s: usize) {
    let r = s * 3 / 10; // squircle
    // Plitka: rang + yuqori yorugʻlik + chegara
    fill_round_rect(x, y, s, s, r, color);
    gfx::fill_round_rect_a(x, y, s, s / 2, r, 0xffffff, 32);
    gfx::round_outline(x, y, s, s, r, 1, 0x000000);
    let c = x + s / 2;
    let m = s / 2;
    match kind {
        Kind::Terminal => {
            gfx::draw_text_mono(x + s / 5, y + s / 3, ">_", OQ, m * 4 / 5);
        }
        Kind::Files => {
            let fw = s * 11 / 20;
            let fh = s * 2 / 5;
            let fx = x + (s - fw) / 2;
            let fy = y + (s - fh) / 2 + s / 20;
            gfx::fill_round_rect(fx, fy - fh / 4, fw * 2 / 5, fh / 3, fh / 8, 0xffe9a8);
            gfx::fill_round_rect(fx, fy, fw, fh, fh / 5, 0xffcf5e);
        }
        Kind::Editor => {
            let dw = s * 2 / 5;
            let dh = s * 3 / 5;
            let dxp = x + (s - dw) / 2;
            let dyp = y + (s - dh) / 2;
            gfx::fill_round_rect(dxp, dyp, dw, dh, dw / 6, OQ);
            for k in 0..3 {
                fill_rect(dxp + dw / 5, dyp + dh / 4 + k * dh / 5, dw * 3 / 5, (s / 22).max(1), 0x8392a8);
            }
        }
        Kind::Clock => {
            let rr = s * 2 / 5;
            gfx::fill_circle(c, y + m, rr, OQ);
            gfx::fill_circle(c, y + m, rr * 17 / 20, 0x1b2740);
            fill_rect(c, y + m - rr / 2, (s / 20).max(1), rr / 2, OQ);
            fill_rect(c, y + m, rr * 3 / 5, (s / 20).max(1), OQ);
            gfx::fill_circle(c, y + m, (s / 20).max(2), 0xff6b5c);
        }
        Kind::Image => {
            let iw = s * 3 / 5;
            let ih = s * 7 / 15;
            let ix = x + (s - iw) / 2;
            let iy = y + (s - ih) / 2;
            gfx::gradient_rect(ix, iy, iw, ih, 0x8fd0ff, 0xffd59e);
            gfx::fill_circle(ix + iw * 3 / 4, iy + ih / 3, (ih / 5).max(2), 0xfff6d8);
            hill(ix, iy, iw, ih, iw / 2, ih * 3 / 5, 0x2e8b58);
        }
        Kind::About => {
            // Zamin logosi — olmos-yulduz
            gfx::fill_poly(
                &[
                    (c as f32, (y + s / 5) as f32),
                    ((x + s * 4 / 5) as f32, (y + m) as f32),
                    (c as f32, (y + s * 4 / 5) as f32),
                    ((x + s / 5) as f32, (y + m) as f32),
                ],
                OQ,
            );
            gfx::fill_poly(
                &[
                    (c as f32, (y + s * 7 / 20) as f32),
                    ((x + s * 13 / 20) as f32, (y + m) as f32),
                    (c as f32, (y + s * 13 / 20) as f32),
                    ((x + s * 7 / 20) as f32, (y + m) as f32),
                ],
                color,
            );
        }
        Kind::Audio | Kind::Music => {
            // nota belgisi
            gfx::fill_circle(c - s / 6, y + s * 2 / 3, s / 9, OQ);
            gfx::fill_circle(c + s / 5, y + s * 3 / 5, s / 9, OQ);
            fill_rect(c - s / 6 + s / 9, y + s / 4, (s / 16).max(1), s * 5 / 12, OQ);
            fill_rect(c + s / 5 + s / 9, y + s / 5, (s / 16).max(1), s * 2 / 5, OQ);
            fill_rect(c - s / 6 + s / 9, y + s / 4, s * 13 / 36, (s / 16).max(1), OQ);
        }
        Kind::Browser => {
            let rr = s * 7 / 20;
            gfx::fill_circle(c, y + m, rr, 0xdff0ff);
            gfx::fill_circle(c, y + m, rr * 9 / 10, color);
            // meridianlar
            gfx::round_outline(c - rr * 2 / 5, y + m - rr, rr * 4 / 5, rr * 2, rr * 2 / 5, (s / 24).max(1), 0xdff0ff);
            fill_rect(c - rr, y + m, rr * 2, (s / 24).max(1), 0xdff0ff);
            // kompas strelkasi
            gfx::fill_poly(
                &[
                    (c as f32, (y + m - rr / 2) as f32),
                    ((c + rr / 4) as f32, (y + m + rr / 5) as f32),
                    (c as f32, (y + m) as f32),
                    ((c - rr / 4) as f32, (y + m + rr / 5) as f32),
                ],
                0xff5f57,
            );
        }
        Kind::Code => {
            gfx::draw_text_centered(c, y + s / 4, "</>", OQ, s * 9 / 20);
        }
        Kind::Video => {
            let pr = s / 4;
            gfx::fill_circle(c, y + m, s * 7 / 20, 0xffffff);
            gfx::fill_poly(
                &[
                    ((c - pr / 2) as f32, (y + m - pr) as f32),
                    ((c + pr) as f32, (y + m) as f32),
                    ((c - pr / 2) as f32, (y + m + pr) as f32),
                ],
                color,
            );
        }
        Kind::Settings => {
            // tişli gʻildirak (oddiy)
            let rr = s * 3 / 10;
            for k in 0..8 {
                let a = k as f32 * core::f32::consts::FRAC_PI_4;
                let fx = c as f32 + crate::image::vector::cos(a) * (rr as f32 * 1.35);
                let fy = (y + m) as f32 + crate::image::vector::sin(a) * (rr as f32 * 1.35);
                gfx::fill_circle(fx as usize, fy as usize, s / 12, 0xe7edf6);
            }
            gfx::fill_circle(c, y + m, rr, 0xe7edf6);
            gfx::fill_circle(c, y + m, rr / 2, color);
        }
        Kind::Calc => {
            fill_round_rect(x + s / 4, y + s / 5, s / 2, s / 6, s / 24, 0x3a2400);
            let q = s / 9;
            let g = s / 18;
            let gx = c - (q * 3 + g * 2) / 2;
            for row in 0..2 {
                for col in 0..3 {
                    let cc = if row == 1 && col == 2 { 0x3a2400 } else { OQ };
                    gfx::fill_round_rect(gx + col * (q + g), y + s * 9 / 20 + row * (q + g), q, q, q / 3, cc);
                }
            }
        }
        Kind::Monitor => {
            fill_round_rect(x + s / 6, y + s / 4, s * 2 / 3, s / 2, s / 12, 0x0b2a18);
            let t = (s as f32 / 26.0).max(1.0);
            let (bx, by) = ((x + s / 6) as f32, (y + s / 2) as f32);
            let w = (s * 2 / 3) as f32;
            let pts = [(0.08, 0.0), (0.3, 0.0), (0.4, -0.16), (0.52, 0.14), (0.62, -0.06), (0.7, 0.0), (0.92, 0.0)];
            for k in 0..pts.len() - 1 {
                let (a, b) = (pts[k], pts[k + 1]);
                seg(bx + a.0 * w, by + a.1 * s as f32, bx + b.0 * w, by + b.1 * s as f32, t, 0x5cf08e);
            }
        }
        Kind::Info => {
            gfx::draw_text_centered(c, y + s / 6, "i", OQ, s * 3 / 5);
        }
        Kind::Paint => {
            // palitra
            let r = s * 3 / 10;
            gfx::fill_circle(c, y + m, r, OQ);
            gfx::fill_circle(c + r / 2, y + m + r / 3, r / 4, color);
            for (k, col) in [0xff3b30u32, 0xffcc00, 0x007aff, 0x34c759].iter().enumerate() {
                let a = -2.6 + k as f32 * 0.75;
                let px = c as f32 + crate::image::vector::cos(a) * r as f32 * 0.55;
                let py = (y + m) as f32 + crate::image::vector::sin(a) * r as f32 * 0.55;
                gfx::fill_circle(px as usize, py as usize, (r / 6).max(2), *col);
            }
        }
        Kind::Puzzle => {
            let q = s * 9 / 40;
            let g = s / 20;
            let x0 = c - q - g / 2;
            let y0 = y + s / 2 - q - g / 2;
            for k in 0..4 {
                if k == 3 {
                    continue;
                }
                let (tx, ty) = (x0 + (k % 2) * (q + g), y0 + (k / 2) * (q + g));
                gfx::fill_round_rect(tx, ty, q, q, q / 4, OQ);
                gfx::draw_text_centered(tx + q / 2, ty + q / 8, ["1", "2", "3"][k], color, q * 3 / 4);
            }
        }
        Kind::Trash => {
            let tw = s * 2 / 5;
            let th = s * 9 / 20;
            let tx = c - tw / 2;
            let tyy = y + s / 2 - th / 3;
            gfx::fill_round_rect(tx - tw / 6, tyy - s / 10, tw * 4 / 3, s / 10, s / 24, 0x3a4252);
            gfx::fill_round_rect(tx, tyy, tw, th, tw / 8, 0x4a5366);
            for k in 0..3 {
                fill_rect(tx + tw / 4 + k * tw / 4, tyy + th / 6, (s / 24).max(1), th * 2 / 3, 0x2b3240);
            }
        }
    }
}

/// Oddiy togʻ (uçburçak): (peak_x, peak_y) çöqqisi, poydevori pastda.
fn hill(bx: usize, by: usize, _bw: usize, bh: usize, peak_x: usize, peak_h: usize, color: Color) {
    let base_y = by + bh * 5 / 6;
    let peak_y = base_y.saturating_sub(peak_h);
    let span = peak_h; // 45° yonbagʻir
    for row in 0..=(base_y - peak_y) {
        let yy = peak_y + row;
        if yy >= by + bh {
            break;
        }
        let half = row.min(span);
        let left = (bx + peak_x).saturating_sub(half);
        fill_rect(left, yy, half * 2 + 1, 1, color);
    }
}

fn keycode_char(code: u16, shift: bool) -> Option<char> {
    if let Some(c) = altgr_char(code, shift) {
        return Some(c);
    }
    let c = match code {
        2..=11 => {
            let row = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];
            let sh = ['!', '@', '#', '$', '%', '^', '&', '*', '(', ')'];
            return Some(if shift { sh } else { row }[(code - 2) as usize]);
        }
        12 => return Some(if shift { '_' } else { '-' }),
        13 => return Some(if shift { '+' } else { '=' }),
        26 => return Some(if shift { '{' } else { '[' }),
        27 => return Some(if shift { '}' } else { ']' }),
        39 => return Some(if shift { ':' } else { ';' }),
        40 => return Some(if shift { '"' } else { '\'' }),
        41 => return Some(if shift { '~' } else { '`' }),
        43 => return Some(if shift { '|' } else { '\\' }),
        51 => return Some(if shift { '<' } else { ',' }),
        52 => return Some(if shift { '>' } else { '.' }),
        53 => return Some(if shift { '?' } else { '/' }),
        16 => 'q', 17 => 'w', 18 => 'e', 19 => 'r', 20 => 't', 21 => 'y', 22 => 'u', 23 => 'i', 24 => 'o', 25 => 'p',
        30 => 'a', 31 => 's', 32 => 'd', 33 => 'f', 34 => 'g', 35 => 'h', 36 => 'j', 37 => 'k', 38 => 'l',
        44 => 'z', 45 => 'x', 46 => 'c', 47 => 'v', 48 => 'b', 49 => 'n', 50 => 'm',
        57 => ' ',
        _ => return None,
    };
    Some(if shift { c.to_ascii_uppercase() } else { c })
}

// ---------------- Yordamçi chiziq va belgilar ----------------

/// Qalin kesma (to'rtburçak poligon).
fn seg(x0: f32, y0: f32, x1: f32, y1: f32, t: f32, c: Color) {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let l = crate::image::vector::fsqrt(dx * dx + dy * dy).max(0.001);
    let (nx, ny) = (-dy / l * t, dx / l * t);
    gfx::fill_poly(&[(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)], c);
}

/// Arifmetik amal belgisi (+ − × ÷ =) — shriftda yöq belgilar uçun chiziladi.
fn op_glyph(cx: usize, cy: usize, s: usize, op: &str, c: Color) {
    let (x, y, h) = (cx as f32, cy as f32, s as f32 / 2.0);
    let t = (s as f32 / 14.0).max(1.0);
    match op {
        "+" => {
            seg(x - h, y, x + h, y, t, c);
            seg(x, y - h, x, y + h, t, c);
        }
        "-" => seg(x - h, y, x + h, y, t, c),
        "*" => {
            let d = h * 0.75;
            seg(x - d, y - d, x + d, y + d, t, c);
            seg(x - d, y + d, x + d, y - d, t, c);
        }
        "/" => {
            seg(x - h, y, x + h, y, t, c);
            let r = (t * 1.4) as usize + 1;
            gfx::fill_circle(cx, (y - h * 0.6) as usize, r, c);
            gfx::fill_circle(cx, (y + h * 0.6) as usize, r, c);
        }
        "=" => {
            seg(x - h, y - h * 0.35, x + h, y - h * 0.35, t, c);
            seg(x - h, y + h * 0.35, x + h, y + h * 0.35, t, c);
        }
        _ => gfx::draw_text_centered(cx, cy.saturating_sub(s / 2), op, c, s),
    }
}

// ---------------- Savat (haqiqiy: ~/.Savat) ----------------

const TRASH_DIR: &str = "~/.Savat";
const TRASH_INDEX: &str = "~/.Savat/.joylar";
/// Savatdagi elementlar soni (dok ikonasi uçun keş); MAX — hali hisoblanmagan.
static TRASH_N: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Savat tarkibi: (savatdagi nom, asl yöl).
fn trash_entries() -> Vec<(String, String)> {
    let text = fs::read_all(TRASH_INDEX).map(|b| String::from(String::from_utf8_lossy(&b))).unwrap_or_default();
    let mut v: Vec<(String, String)> =
        text.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (String::from(a), String::from(b))).collect();
    let present: Vec<String> =
        fs::list(TRASH_DIR).unwrap_or_default().into_iter().filter(|e| !e.name.starts_with('.')).map(|e| e.name).collect();
    v.retain(|(n, _)| present.contains(n));
    for n in present {
        if !v.iter().any(|(a, _)| *a == n) {
            let orig = path_join("~", &n);
            v.push((n, orig));
        }
    }
    v
}

fn write_trash_index(v: &[(String, String)]) {
    use crate::abi::{OPEN_CREATE, OPEN_TRUNCATE, OPEN_WRITE};
    let mut text = String::new();
    for (a, b) in v {
        text.push_str(a);
        text.push('\t');
        text.push_str(b);
        text.push('\n');
    }
    if let Ok(id) = fs::open(TRASH_INDEX, OPEN_CREATE | OPEN_TRUNCATE | OPEN_WRITE) {
        let _ = fs::write(id, Some(0), text.as_bytes());
    }
    TRASH_N.store(v.len(), Ordering::Relaxed);
}

fn trash_count() -> usize {
    let n = TRASH_N.load(Ordering::Relaxed);
    if n != usize::MAX {
        return n;
    }
    let n = trash_entries().len();
    TRASH_N.store(n, Ordering::Relaxed);
    n
}

/// Band bölmagan yöl: "nom.txt" → "nom (2).txt" va h.k.
fn unique_dest(p: &str) -> String {
    if fs::node_of(p).is_err() {
        return String::from(p);
    }
    let (dir, name) = p.rsplit_once('/').unwrap_or(("", p));
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, alloc::format!(".{}", e)),
        _ => (name, String::new()),
    };
    for n in 2..1000 {
        let c = alloc::format!("{}/{} ({}){}", dir, stem, n, ext);
        if fs::node_of(&c).is_err() {
            return c;
        }
    }
    String::from(p)
}

/// Papkani içidagilari bilan birga öçiradi.
fn remove_path(p: &str) -> Result<(), fs::FsError> {
    if let Ok(list) = fs::list(p) {
        for e in list {
            remove_path(&path_join(p, &e.name))?;
        }
    }
    fs::remove(p)
}

/// Fayl yoki papkani (içidagilari bilan) nusxalaydi.
fn copy_path(src: &str, dst: &str, depth: usize) -> Result<(), String> {
    use crate::abi::{OPEN_CREATE, OPEN_TRUNCATE, OPEN_WRITE};
    if depth > 16 {
        return Err(String::from("juda çuqur papka"));
    }
    match fs::list(src) {
        Ok(list) => {
            fs::mkdir(dst).map_err(|e| alloc::format!("{:?}", e))?;
            for e in list {
                copy_path(&path_join(src, &e.name), &path_join(dst, &e.name), depth + 1)?;
            }
            Ok(())
        }
        Err(_) => {
            let data = fs::read_all(src).map_err(|e| alloc::format!("{:?}", e))?;
            let id = fs::open(dst, OPEN_CREATE | OPEN_TRUNCATE | OPEN_WRITE).map_err(|e| alloc::format!("{:?}", e))?;
            fs::write(id, Some(0), &data).map_err(|e| alloc::format!("{:?}", e))?;
            Ok(())
        }
    }
}

/// Faylni savatga köçiradi (savatning özidagisi — butunlay öçiriladi).
fn to_trash(p: &str) -> Result<String, String> {
    let name = String::from(p.rsplit('/').next().unwrap_or(p));
    if p.starts_with("~/.Savat/") {
        remove_path(p).map_err(|e| alloc::format!("{}: {:?}", name, e))?;
        TRASH_N.store(usize::MAX, Ordering::Relaxed);
        let _ = fs::commit();
        return Ok(name);
    }
    let _ = fs::mkdir(TRASH_DIR);
    let dest = unique_dest(&path_join(TRASH_DIR, &name));
    fs::rename(p, &dest).map_err(|e| alloc::format!("{}: {:?}", name, e))?;
    let tname = String::from(dest.rsplit('/').next().unwrap_or(""));
    let mut v = trash_entries();
    v.retain(|(a, _)| *a != tname);
    v.push((tname, String::from(p)));
    write_trash_index(&v);
    let _ = fs::commit();
    Ok(name)
}

/// Savatdan asl joyiga qaytaradi (asl papka yöq bölsa — uy papkasiga).
fn trash_restore(tname: &str) -> Result<String, String> {
    let mut v = trash_entries();
    let orig = v.iter().find(|(a, _)| a == tname).map(|(_, b)| b.clone()).unwrap_or_else(|| path_join("~", tname));
    let parent_ok = orig.rsplit_once('/').is_some_and(|(d, _)| fs::list(if d.is_empty() { "/" } else { d }).is_ok());
    let base_name = String::from(orig.rsplit('/').next().unwrap_or(tname));
    let target = if parent_ok { orig.clone() } else { path_join("~", &base_name) };
    let dest = unique_dest(&target);
    fs::rename(&path_join(TRASH_DIR, tname), &dest).map_err(|e| alloc::format!("{:?}", e))?;
    v.retain(|(a, _)| a != tname);
    write_trash_index(&v);
    let _ = fs::commit();
    Ok(dest)
}

/// Bitta elementni savatdan butunlay öçiradi.
fn trash_purge(tname: &str) -> Result<(), String> {
    remove_path(&path_join(TRASH_DIR, tname)).map_err(|e| alloc::format!("{:?}", e))?;
    let mut v = trash_entries();
    v.retain(|(a, _)| a != tname);
    write_trash_index(&v);
    let _ = fs::commit();
    Ok(())
}

/// Savatni böşatadi. Natija — öçirilganlar soni.
fn empty_trash() -> usize {
    let v = trash_entries();
    let n = v.iter().filter(|(a, _)| remove_path(&path_join(TRASH_DIR, a)).is_ok()).count();
    let rest = trash_entries();
    write_trash_index(&rest);
    let _ = fs::commit();
    n
}

fn load_trash(win: &mut Window) {
    let v = trash_entries();
    TRASH_N.store(v.len(), Ordering::Relaxed);
    win.rows = v
        .iter()
        .map(|(n, _)| (n.clone(), FKind::of(n, fs::list(&path_join(TRASH_DIR, n)).is_ok())))
        .collect();
    win.side = v.into_iter().map(|(_, o)| o).collect();
    win.fsel = win.fsel.filter(|&s| s < win.rows.len());
    win.title = if win.rows.is_empty() {
        String::from("Savat")
    } else {
        alloc::format!("Savat — {} ta element", win.rows.len())
    };
}

/// Saralaş/körinış özgarganda barça Fayllar oynalarini qayta tartiblaydi
/// (tanlangan element nomi böyiça saqlanadi).
fn files_resort_all(windows: &mut [Window]) {
    for w in windows.iter_mut().filter(|w| w.kind == Kind::Files) {
        let p = w.path.clone();
        let sel = w.fsel.and_then(|s| w.rows.get(s)).map(|r| r.0.clone());
        load_dir(w, &p);
        w.fsel = sel.and_then(|n| w.rows.iter().position(|r| r.0 == n));
    }
}

/// Barça Fayllar va Savat oynalarini yangilaydi (fayl tizimi özgarganda).
fn reload_all_files(windows: &mut [Window]) {
    for w in windows.iter_mut() {
        match w.kind {
            Kind::Files => {
                let p = w.path.clone();
                let sel = w.fsel;
                load_dir(w, &p);
                w.fsel = sel.filter(|&s| s < w.rows.len());
            }
            Kind::Trash => load_trash(w),
            _ => {}
        }
    }
}

/// Savat oynasi: (ro'yxat x, y, eni, qator balandligi, sigʻadigan qatorlar).
fn trash_list_geo(win: &Window) -> (usize, usize, usize, usize, usize) {
    let u = body();
    let ly = win.y + title_h() + u * 5 / 2 + u / 4;
    let rh = u * 2;
    let max = (win.y + win.h).saturating_sub(ly + u / 2) / rh;
    (win.x + u / 2, ly, win.w.saturating_sub(u), rh, max)
}

fn trash_row_at(win: &Window, cx: usize, cy: usize) -> Option<usize> {
    let (lx, ly, lw, rh, max) = trash_list_geo(win);
    if cx < lx || cx >= lx + lw || cy < ly {
        return None;
    }
    let i = (cy - ly) / rh;
    if i < max && i < win.rows.len() { Some(i) } else { None }
}

/// Savat tugmalari: [Tiklaş, Böşatiş] — (x, y, w, h).
fn trash_btns(win: &Window) -> [(usize, usize, usize, usize); 2] {
    let u = body();
    let bar = u * 5 / 2;
    let bh = u * 3 / 2;
    let by = win.y + title_h() + (bar - bh) / 2;
    let w1 = gfx::text_width("Böşatiş", small()) + u * 2;
    let x1 = (win.x + win.w).saturating_sub(u / 2 + w1);
    let w0 = gfx::text_width("Tiklaş", small()) + u * 2;
    let x0 = x1.saturating_sub(u / 2 + w0);
    [(x0, by, w0, bh), (x1, by, w1, bh)]
}

fn in_rect(r: (usize, usize, usize, usize), cx: usize, cy: usize) -> bool {
    cx >= r.0 && cx < r.0 + r.2 && cy >= r.1 && cy < r.1 + r.3
}

/// Savat oynasiga bosiş: 0 — tegişli emas, 1 — işlandi, 2 — fayl tizimi özgardi.
fn trash_click(win: &mut Window, cx: usize, cy: usize) -> u8 {
    if win.rows.is_empty() {
        return 0;
    }
    let [rb, eb] = trash_btns(win);
    if in_rect(rb, cx, cy) {
        if let Some(name) = win.fsel.and_then(|s| win.rows.get(s)).map(|r| r.0.clone()) {
            match trash_restore(&name) {
                Ok(dest) => notify("Tiklandi", &dest, 0x2fbf5f),
                Err(e) => notify("Tiklab bölmadi", &e, 0xff453a),
            }
            win.fsel = None;
            return 2;
        }
        return 1;
    }
    if in_rect(eb, cx, cy) {
        let n = empty_trash();
        notify("Savat böşatildi", &alloc::format!("{} ta element butunlay öçirildi", n), 0xff453a);
        win.fsel = None;
        return 2;
    }
    if let Some(r) = trash_row_at(win, cx, cy) {
        win.fsel = Some(r);
        return 1;
    }
    0
}

/// Savat oynasi: böş holat yoki elementlar ro'yxati.
fn draw_trash(win: &Window) {
    let u = body();
    if win.rows.is_empty() {
        let cx = win.x + win.w / 2;
        let top = win.y + title_h();
        let s = u * 4;
        let tw = s * 3 / 5;
        let th = s * 2 / 3;
        let x = cx - tw / 2;
        let y = top + (win.h.saturating_sub(title_h() + s + u * 4)) / 2;
        gfx::fill_round_rect(x - tw / 8, y, tw * 5 / 4, s / 10, s / 30, 0x8a93a6);
        gfx::fill_round_rect(x, y + s / 8, tw, th, tw / 8, 0x5a6476);
        for k in 0..3 {
            fill_rect(x + tw / 4 + k * tw / 4 - 1, y + s / 8 + th / 6, (s / 30).max(2), th * 2 / 3, 0x3a4252);
        }
        gfx::draw_text_centered(cx, y + s / 8 + th + u, "Savat böş", 0xe7edf6, body());
        gfx::draw_text_centered(cx, y + s / 8 + th + u * 5 / 2, "Öçirilgan fayllar şu yerda turadi", 0x6f7f95, small() * 9 / 10);
        return;
    }
    // Asboblar qatori
    let top = win.y + title_h();
    let bar = u * 5 / 2;
    fill_rect(win.x + 1, top, win.w - 2, bar, 0x1f2636);
    fill_rect(win.x + 1, top + bar, win.w - 2, 1, 0x2a3346);
    let info = alloc::format!("{} ta element", win.rows.len());
    gfx::draw_text(win.x + u, top + (bar - small()) / 2, &info, 0xaebccf, small());
    let [rb, eb] = trash_btns(win);
    let can = win.fsel.is_some();
    gfx::fill_round_rect(rb.0, rb.1, rb.2, rb.3, rb.3 / 3, if can { accent() } else { 0x323b4d });
    gfx::draw_text_centered(rb.0 + rb.2 / 2, rb.1 + (rb.3 - small()) / 2, "Tiklaş", if can { OQ } else { 0x6f7f95 }, small());
    gfx::fill_round_rect(eb.0, eb.1, eb.2, eb.3, eb.3 / 3, 0x5c2427);
    gfx::draw_text_centered(eb.0 + eb.2 / 2, eb.1 + (eb.3 - small()) / 2, "Böşatiş", 0xff8a80, small());
    // Ro'yxat
    let (lx, ly, lw, rh, max) = trash_list_geo(win);
    for (i, (name, kind)) in win.rows.iter().enumerate().take(max) {
        let ry = ly + i * rh;
        if win.fsel == Some(i) {
            fill_round_rect_a(lx, ry, lw, rh - 2, u / 3, accent(), 90);
        } else if i % 2 == 1 {
            fill_round_rect_a(lx, ry, lw, rh - 2, u / 3, 0xffffff, 8);
        }
        let isz = rh * 3 / 4;
        big_icon(*kind, name, lx + u / 2, ry + (rh - isz) / 2 - 1, isz);
        let nx = lx + u / 2 + isz + u / 2;
        gfx::draw_text(nx, ry + (rh - small()) / 2 - 1, &fit_text(name, lw / 2, small()), 0xe7edf6, small());
        let orig = win.side.get(i).map(|o| o.rsplit_once('/').map(|(d, _)| d).unwrap_or("~")).unwrap_or("~");
        let o = fit_text(&alloc::format!("Asl joyi: {}", orig), lw / 2 - u, small() * 4 / 5);
        let ow = gfx::text_width(&o, small() * 4 / 5);
        gfx::draw_text((lx + lw).saturating_sub(ow + u / 2), ry + (rh - small() * 4 / 5) / 2, &o, 0x7d8ca3, small() * 4 / 5);
    }
}

// ---------------- Fayllar: tanlaş, klaviatura, bufer ----------------

/// Nomini özgartirişni yakunlaydi (yangi nom böş yoki öşa bölsa — bekor).
fn files_rename_commit(win: &mut Window) {
    let Some(new) = win.rename.take() else { return };
    let Some(old) = win.fsel.and_then(|s| win.rows.get(s)).map(|r| r.0.clone()) else { return };
    let new = String::from(new.trim());
    if new.is_empty() || new == old || new.contains('/') || new.starts_with('.') {
        return;
    }
    let from = path_join(&win.path, &old);
    let to = path_join(&win.path, &new);
    match fs::rename(&from, &to) {
        Ok(()) => {
            let _ = fs::commit();
            notify("Nomi özgartirildi", &alloc::format!("{} — {}", old, new), 0x2f88ff);
        }
        Err(e) => notify("Nomini özgartirib bölmadi", &alloc::format!("{}: {:?}", old, e), 0xff453a),
    }
    let p = win.path.clone();
    load_dir(win, &p);
    win.fsel = win.rows.iter().position(|r| r.0 == new);
}

/// Tanlangan faylni savatga tashlaydi.
fn files_trash_sel(windows: &mut Vec<Window>, wi: usize, desk: &mut Desk) {
    let w = &windows[wi];
    let Some(name) = w.fsel.and_then(|s| w.rows.get(s)).map(|r| r.0.clone()) else { return };
    let p = path_join(&w.path, &name);
    match to_trash(&p) {
        Ok(n) => notify("Savatga tashlandi", &n, 0xff9f0a),
        Err(e) => notify("Savatga tashlab bölmadi", &e, 0xff453a),
    }
    reload_all_files(windows);
    desk.icons = home_icons();
}

/// Buferga olish (nusxa yoki kesish).
fn clip_set(desk: &mut Desk, p: String, cut: bool) {
    let name = String::from(p.rsplit('/').next().unwrap_or(""));
    notify(if cut { "Kesildi" } else { "Nusxa olindi" }, &alloc::format!("{} — joylaş: Alt+V", name), 0x2f88ff);
    desk.fclip = Some((p, cut));
}

/// Buferdagini `dir` papkasiga joylaydi.
fn paste_into(windows: &mut Vec<Window>, desk: &mut Desk, dir: &str) {
    let Some((src, cut)) = desk.fclip.clone() else {
        notify("Bufer böş", "Avval nusxa oling yoki kesing", 0x8a93a6);
        return;
    };
    let name = String::from(src.rsplit('/').next().unwrap_or(""));
    let src_dir = src.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    if cut && src_dir == dir {
        desk.fclip = None;
        return;
    }
    let dst = unique_dest(&path_join(dir, &name));
    if dst.starts_with(&alloc::format!("{}/", src)) {
        notify("Joylab bölmadi", "Papkani öz içiga joylab bölmaydi", 0xff453a);
        return;
    }
    let r = if cut { fs::rename(&src, &dst).map_err(|e| alloc::format!("{:?}", e)) } else { copy_path(&src, &dst, 0) };
    match r {
        Ok(()) => {
            let _ = fs::commit();
            if cut {
                desk.fclip = None;
            }
            notify(if cut { "Köçirildi" } else { "Nusxalandi" }, dst.rsplit('/').next().unwrap_or(""), 0x2fbf5f);
        }
        Err(e) => notify("Joylab bölmadi", &alloc::format!("{}: {}", name, e), 0xff453a),
    }
    reload_all_files(windows);
    desk.icons = home_icons();
}

/// Alt+C / Alt+X / Alt+V — faol Fayllar oynasida. Işlangan bölsa true.
fn files_clip_key(windows: &mut Vec<Window>, desk: &mut Desk, code: u16) -> bool {
    let Some(w) = windows.last().filter(|w| !w.hidden && w.kind == Kind::Files) else { return false };
    match code {
        46 | 45 => {
            if let Some(name) = w.fsel.and_then(|s| w.rows.get(s)).map(|r| r.0.clone()) {
                let p = path_join(&w.path, &name);
                clip_set(desk, p, code == 45);
            }
        }
        _ => {
            let dir = w.path.clone();
            paste_into(windows, desk, &dir);
        }
    }
    true
}

/// Fayllar oynasi klaviaturasi: strelkalar, Enter, Backspace, Delete, F2.
fn files_key(windows: &mut Vec<Window>, desk: &mut Desk, code: u16, shift: bool, opened: &mut usize) {
    let wi = windows.len() - 1;
    {
        let w = &mut windows[wi];
        if let Some(r) = w.rename.as_mut() {
            match code {
                28 => {
                    files_rename_commit(w);
                    desk.icons = home_icons();
                }
                14 => {
                    r.pop();
                }
                _ => {
                    if let Some(c) = keycode_char(code, shift) {
                        if c != '/' && r.chars().count() < 60 {
                            r.push(c);
                        }
                    }
                }
            }
            return;
        }
        // Tezkor filtr: harflar — so'rovga, Backspace — öçiradi (böş bölsa yopadi).
        // Strelkalar, Enter, F2, Delete — filtrlangan röyxatda odatdagidek.
        let ch = keycode_char(code, shift).filter(|c| !c.is_control() && *c != '/');
        if let Some(q) = w.ffilter.as_mut() {
            if code == 14 {
                if q.pop().is_none() {
                    w.ffilter = None;
                }
                files_apply_filter(w);
                w.fsel = if w.rows.is_empty() { None } else { Some(0) };
                return;
            }
            if let Some(c) = ch {
                if q.chars().count() < 40 {
                    q.push(c);
                }
                files_apply_filter(w);
                w.fsel = if w.rows.is_empty() { None } else { Some(0) };
                return;
            }
        } else if let Some(c) = ch.filter(|c| *c != ' ') {
            // harf yozilsa — filtr oçiladi
            w.ffilter = Some(String::from(c));
            files_apply_filter(w);
            w.fsel = if w.rows.is_empty() { None } else { Some(0) };
            return;
        }
    }
    let (n, cols, cur) = {
        let w = &windows[wi];
        (w.rows.len(), if files_prefs().list { 1 } else { files_geo(w).cols }, w.fsel)
    };
    match code {
        105 | 106 | 103 | 108 if n > 0 => {
            let c = match (cur, code) {
                (None, _) => 0,
                (Some(c), 105) => c.saturating_sub(1),
                (Some(c), 106) => (c + 1).min(n - 1),
                (Some(c), 103) => if c >= cols { c - cols } else { c },
                (Some(c), _) => if c + cols < n { c + cols } else { c },
            };
            windows[wi].fsel = Some(c);
        }
        28 => {
            if let Some(c) = cur {
                files_activate(windows, wi, c, opened);
            }
        }
        14 => {
            let w = &mut windows[wi];
            if w.path != "~" && w.path != "/" {
                let p = path_join(&w.path, "..");
                load_dir(w, &p);
            }
        }
        111 => files_trash_sel(windows, wi, desk),
        60 => {
            let w = &mut windows[wi];
            if let Some(c) = cur {
                w.rename = Some(w.rows[c].0.clone());
            }
        }
        _ => {}
    }
}

// ---------------- Kalkulyator ----------------

/// Tugmalar: (yozuv, tur) — 0: amal (kulrang), 1: arifmetika, 2: raqam, 3: "=".
const CALC_KEYS: [(&str, u8); 19] = [
    ("C", 0), ("+/-", 0), ("%", 0), ("/", 1),
    ("7", 2), ("8", 2), ("9", 2), ("*", 1),
    ("4", 2), ("5", 2), ("6", 2), ("-", 1),
    ("1", 2), ("2", 2), ("3", 2), ("+", 1),
    ("0", 2), (".", 2), ("=", 3),
];

/// Kalkulyator geometriyasi: displey (x, y, w, h) va tugma töğriburçaklari.
fn calc_geo(win: &Window) -> ((usize, usize, usize, usize), Vec<(usize, usize, usize, usize)>) {
    let u = body();
    let pad = u * 2 / 3;
    let dx = win.x + pad;
    let dy = win.y + title_h() + pad;
    let dw = win.w.saturating_sub(pad * 2);
    let dh = u * 4;
    let gy = dy + dh + pad;
    let gap = u / 2;
    let bw = dw.saturating_sub(gap * 3) / 4;
    let bh = ((win.y + win.h).saturating_sub(gy + pad)).saturating_sub(gap * 4) / 5;
    let mut r = Vec::new();
    for k in 0..CALC_KEYS.len() {
        let (row, col, w) = match k {
            16 => (4, 0, bw * 2 + gap),
            17 => (4, 2, bw),
            18 => (4, 3, bw),
            _ => (k / 4, k % 4, bw),
        };
        r.push((dx + col * (bw + gap), gy + row * (bh + gap), w, bh));
    }
    ((dx, dy, dw, dh), r)
}

fn calc_eval(e: &str) -> Option<f64> {
    calc(&alloc::format!("0+({})", e))
}

/// Tugma bosilişini bajaradi (`tab == 1` — natija körsatilmoqda).
fn calc_press(win: &mut Window, key: &str) {
    let fresh = win.tab == 1;
    let ops = "+-*/";
    match key {
        "C" => {
            win.input = String::from("0");
            win.lines.clear();
            win.tab = 0;
        }
        "=" => {
            let e = win.input.clone();
            match calc_eval(&e) {
                Some(v) if v.is_finite() => {
                    win.lines = alloc::vec![alloc::format!("{} =", e)];
                    win.input = fmt_num(v);
                    win.tab = 1;
                }
                _ => win.lines = alloc::vec![String::from("Xato")],
            }
        }
        "+/-" => {
            let s = win.input.clone();
            win.input = if let Some(inner) = s.strip_prefix("-(").and_then(|r| r.strip_suffix(')')) {
                String::from(inner)
            } else if let Some(r) = s.strip_prefix('-').filter(|r| !r.contains(|c| ops.contains(c))) {
                String::from(r)
            } else if s == "0" {
                s
            } else if s.contains(|c| ops.contains(c)) {
                alloc::format!("-({})", s)
            } else {
                alloc::format!("-{}", s)
            };
        }
        "%" => {
            if let Some(v) = calc_eval(&win.input) {
                win.input = fmt_num(v / 100.0);
                win.tab = 1;
            }
        }
        "back" => {
            win.input.pop();
            if win.input.is_empty() {
                win.input = String::from("0");
            }
            win.tab = 0;
        }
        k => {
            let is_op = ops.contains(k);
            if fresh && !is_op {
                win.input.clear();
            }
            win.tab = 0;
            if win.input == "0" && !is_op && k != "." && k != ")" {
                win.input.clear();
            }
            if is_op && win.input.chars().last().is_some_and(|l| ops.contains(l)) {
                win.input.pop();
            }
            if win.input.len() < 28 {
                win.input.push_str(k);
            }
        }
    }
}

fn calc_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    let (_, keys) = calc_geo(win);
    if let Some(k) = keys.iter().position(|&r| in_rect(r, cx, cy)) {
        calc_press(win, CALC_KEYS[k].0);
        win.lclick = (crate::timer::uptime_ms(), k); // bosilgan tugma (yorituv uçun)
        return true;
    }
    false
}

fn calc_key(win: &mut Window, code: u16, shift: bool) {
    match code {
        28 => calc_press(win, "="),
        14 => calc_press(win, "back"),
        111 => calc_press(win, "C"),
        _ => match keycode_char(code, shift) {
            Some('=') => calc_press(win, "="),
            Some('c') | Some('C') => calc_press(win, "C"),
            Some(',') => calc_press(win, "."),
            Some(c) if c.is_ascii_digit() || "+-*/.%()".contains(c) => {
                let mut b = [0u8; 4];
                let s = c.encode_utf8(&mut b);
                if c == '%' {
                    calc_press(win, "%");
                } else {
                    let s = String::from(&*s);
                    calc_press(win, &s);
                }
            }
            _ => {}
        },
    }
}

fn draw_calc(win: &Window) {
    let u = body();
    let ((dx, dy, dw, dh), keys) = calc_geo(win);
    gfx::fill_round_rect(dx, dy, dw, dh, u / 2, 0x10151f);
    if let Some(l) = win.lines.first() {
        let t = fit_text(l, dw - u, small());
        let tw = gfx::text_width(&t, small());
        let col = if l == "Xato" { 0xff6b61 } else { 0x7d8ca3 };
        gfx::draw_text(dx + dw - tw - u / 2, dy + u / 2, &t, col, small());
    }
    // Asosiy son: sigʻmasa — kiçraytiriladi
    let mut px = u * 2;
    while px > small() && gfx::text_width(&win.input, px) > dw - u {
        px -= 2;
    }
    let shown = if gfx::text_width(&win.input, px) > dw - u {
        let v: Vec<char> = win.input.chars().collect();
        let mut k = v.len();
        let mut s = String::new();
        while k > 0 {
            let t: String = v[k - 1..].iter().collect();
            if gfx::text_width(&t, px) > dw - u {
                break;
            }
            s = t;
            k -= 1;
        }
        s
    } else {
        win.input.clone()
    };
    let tw = gfx::text_width(&shown, px);
    gfx::draw_text(dx + dw - tw - u / 2, dy + dh - px - u / 2, &shown, OQ, px);
    let flash = crate::timer::uptime_ms().saturating_sub(win.lclick.0) < 150;
    for (k, &(x, y, w, h)) in keys.iter().enumerate() {
        let (label, t) = CALC_KEYS[k];
        let mut c = match t {
            0 => 0x5a6476,
            1 | 3 => 0xff9f0a,
            _ => 0x2c3446,
        };
        if flash && win.lclick.1 == k {
            c = mix(c, 0xffffff, 90);
        }
        gfx::fill_round_rect(x, y, w, h, h.min(w) / 2, c);
        let (bx, by) = (x + w / 2, y + h / 2);
        let gs = (h * 2 / 5).min(u * 3 / 2);
        if t == 1 || t == 3 {
            op_glyph(bx, by, gs, label, OQ);
        } else {
            let px = if label.len() > 1 { small() } else { u * 6 / 5 };
            gfx::draw_text_centered(bx, by.saturating_sub(px / 2 + 1), label, OQ, px);
        }
    }
}

// ---------------- Tizim monitori ----------------

/// Oxirgi 60 soniya CPU yuklanişi (%).
static CPU_HIST: crate::sync::SpinLock<Vec<u32>> = crate::sync::SpinLock::new(Vec::new());

fn state_name(s: &task::State) -> &'static str {
    match s {
        task::State::Ready => "Tayyor",
        task::State::Running => "Işlayapti",
        task::State::Sleeping(_) => "Uxlayapti",
        task::State::WaitingInput => "Kiriş kutmoqda",
        task::State::WaitingPid(_) => "Kutmoqda",
        task::State::WaitingChannel(_) => "Kanal kutmoqda",
        task::State::WaitingEvent(_) => "Hodisa kutmoqda",
        task::State::Dead(_) => "Tugagan",
    }
}

/// Monitor geometriyasi: (kartalar y, karta balandligi, jadval y, qator, Tugatiş tugmasi).
fn monitor_geo(win: &Window) -> (usize, usize, usize, usize, (usize, usize, usize, usize)) {
    let u = body();
    let pad = u * 2 / 3;
    let cy = win.y + title_h() + pad;
    let ch = u * 6;
    let ty = cy + ch + pad;
    let rh = u * 3 / 2;
    let bh = u * 3 / 2;
    let bw = gfx::text_width("Tugatiş", small()) + u * 2;
    let btn = ((win.x + win.w).saturating_sub(pad + bw), (win.y + win.h).saturating_sub(pad + bh), bw, bh);
    (cy, ch, ty, rh, btn)
}

fn monitor_tasks() -> Vec<task::TaskInfo> {
    let mut v = task::snapshot();
    v.retain(|t| !matches!(t.state, task::State::Dead(_)));
    v.sort_by_key(|t| t.pid);
    v
}

/// Tanlov kaliti: PID (boş vazifalar hammasi PID 0 — ular qator raqami bilan).
fn task_key(t: &task::TaskInfo, idx: usize) -> usize {
    if t.pid == 0 { usize::MAX - idx } else { t.pid }
}

fn task_sel<'a>(tasks: &'a [task::TaskInfo], sel: Option<usize>) -> Option<&'a task::TaskInfo> {
    let k = sel?;
    tasks.iter().enumerate().find(|(i, t)| task_key(t, *i) == k).map(|(_, t)| t)
}

fn monitor_rows_max(win: &Window) -> usize {
    let (_, _, ty, rh, btn) = monitor_geo(win);
    btn.1.saturating_sub(ty + rh + body() / 3) / rh
}

fn monitor_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    let (_, _, ty, rh, btn) = monitor_geo(win);
    if in_rect(btn, cx, cy) {
        let tasks = monitor_tasks();
        if let Some(t) = task_sel(&tasks, win.fsel) {
            if !t.user {
                notify("Tugatib bölmaydi", &alloc::format!("{} — yadro vazifasi", t.name), 0xff9f0a);
            } else if task::kill(t.pid) {
                notify("Jarayon tugatildi", &alloc::format!("{} (PID {})", t.name, t.pid), 0xff453a);
                win.fsel = None;
            } else {
                notify("Tugatib bölmadi", &alloc::format!("{}: ruxsat yöq", t.name), 0xff453a);
            }
        }
        return true;
    }
    let first = ty + rh;
    if cy >= first && cx >= win.x && cx < win.x + win.w {
        let i = (cy - first) / rh;
        if i < monitor_rows_max(win) {
            let tasks = monitor_tasks();
            if let Some(t) = tasks.get(i) {
                win.fsel = Some(task_key(t, i));
                return true;
            }
        }
    }
    false
}

fn draw_monitor(win: &Window) {
    let u = body();
    let pad = u * 2 / 3;
    let (cy, ch, ty, rh, btn) = monitor_geo(win);
    let iw = win.w.saturating_sub(pad * 2);
    let cw0 = iw * 11 / 20;
    let cw1 = iw - cw0 - pad;
    let x0 = win.x + pad;
    let x1 = x0 + cw0 + pad;
    // --- CPU kartasi ---
    gfx::fill_round_rect(x0, cy, cw0, ch, u / 2, 0x141a26);
    let hist = CPU_HIST.lock().clone();
    let cur = hist.last().copied().unwrap_or(0);
    gfx::draw_text(x0 + u * 2 / 3, cy + u / 2, "Protsessor", 0xaebccf, small());
    let pct = alloc::format!("{}%", cur);
    let pw = gfx::text_width(&pct, u * 6 / 5);
    gfx::draw_text(x0 + cw0 - pw - u * 2 / 3, cy + u / 3, &pct, 0x34c759, u * 6 / 5);
    let (gx, gy) = (x0 + u * 2 / 3, cy + u * 2);
    let (gw, gh) = (cw0.saturating_sub(u * 4 / 3), ch.saturating_sub(u * 5 / 2));
    for k in 1..4 {
        fill_rect(gx, gy + gh * k / 4, gw, 1, 0x222b3b);
    }
    if hist.len() >= 2 && gw > 0 {
        let n = 60usize;
        let off = n.saturating_sub(hist.len()); // böş boşlanişi — öngda
        for px in 0..gw {
            let pos = px * (n - 1) * 16 / gw.max(1);
            let (i, f) = (pos / 16, (pos % 16) as u32);
            if i < off {
                continue;
            }
            let a = hist[(i - off).min(hist.len() - 1)];
            let b = hist[(i + 1 - off).min(hist.len() - 1)];
            let v = (a * (16 - f) + b * f) / 16;
            let h = (v as usize * gh / 100).min(gh);
            if h > 0 {
                fill_rect(gx + px, gy + gh - h, 1, h, 0x1d5a35);
                fill_rect(gx + px, gy + gh - h, 1, 2.min(h), 0x34c759);
            }
        }
    }
    // --- Xotira kartasi ---
    gfx::fill_round_rect(x1, cy, cw1, ch, u / 2, 0x141a26);
    gfx::draw_text(x1 + u * 2 / 3, cy + u / 2, "Xotira", 0xaebccf, small());
    let (free_p, total_p) = crate::memory::frame::stats();
    let used_p = total_p.saturating_sub(free_p);
    let mpct = used_p * 100 / total_p.max(1);
    let mtxt = alloc::format!("{}%", mpct);
    let mw = gfx::text_width(&mtxt, u * 6 / 5);
    gfx::draw_text(x1 + cw1 - mw - u * 2 / 3, cy + u / 3, &mtxt, 0x2f9bff, u * 6 / 5);
    let (bx, by, bw, bh) = (x1 + u * 2 / 3, cy + u * 2 + u / 4, cw1.saturating_sub(u * 4 / 3), u / 2);
    gfx::fill_round_rect(bx, by, bw, bh, bh / 2, 0x262f40);
    gfx::fill_round_rect(bx, by, (bw * mpct / 100).max(bh), bh, bh / 2, 0x2f9bff);
    let (hu, ht) = crate::memory::heap::stats();
    let (files, dirs, bytes) = fs::stats();
    let lines = [
        alloc::format!("RAM: {} / {} MB", used_p * 4 / 1024, total_p * 4 / 1024),
        alloc::format!("Uyum: {} / {} KB", hu / 1024, ht / 1024),
        alloc::format!("Disk: {} fayl, {} papka, {} KB", files, dirs, bytes / 1024),
    ];
    for (k, l) in lines.iter().enumerate() {
        gfx::draw_text(bx, by + bh + u / 2 + k * (small() + 3), &fit_text(l, bw, small() * 4 / 5), 0x8ea0b6, small() * 4 / 5);
    }
    // --- Jarayonlar jadvali ---
    let tasks = monitor_tasks();
    let cols = [x0 + u / 2, x0 + u * 3, x0 + iw * 9 / 20, x0 + iw * 7 / 10, x0 + iw * 7 / 8];
    fill_round_rect_a(x0, ty, iw, rh, u / 3, 0xffffff, 12);
    for (k, h) in ["PID", "Nomi", "Holati", "Turi", "Yadro"].iter().enumerate() {
        gfx::draw_text(cols[k], ty + (rh - small() * 4 / 5) / 2, h, 0x8ea0b6, small() * 4 / 5);
    }
    let max = monitor_rows_max(win);
    for (i, t) in tasks.iter().take(max).enumerate() {
        let ry = ty + rh + i * rh;
        if win.fsel == Some(task_key(t, i)) {
            fill_round_rect_a(x0, ry, iw, rh, u / 3, accent(), 110);
        } else if i % 2 == 1 {
            fill_round_rect_a(x0, ry, iw, rh, u / 3, 0xffffff, 6);
        }
        let ty2 = ry + (rh - small() * 9 / 10) / 2;
        let px = small() * 9 / 10;
        let col = if t.user { 0xe7edf6 } else { 0xaab6c8 };
        gfx::draw_text(cols[0], ty2, &alloc::format!("{}", t.pid), col, px);
        gfx::draw_text(cols[1], ty2, &fit_text(&t.name, cols[2] - cols[1] - u / 2, px), col, px);
        let sc = match t.state {
            task::State::Running => 0x34c759,
            task::State::Ready => 0x64d2ff,
            _ => 0x8ea0b6,
        };
        gfx::draw_text(cols[2], ty2, state_name(&t.state), sc, px);
        gfx::draw_text(cols[3], ty2, if t.user { "Dastur" } else { "Yadro" }, col, px);
        gfx::draw_text(cols[4], ty2, &alloc::format!("{}", t.cpu), col, px);
    }
    // --- Pastki qator ---
    let info = alloc::format!("{} ta vazifa · {} ta dastur", tasks.len(), tasks.iter().filter(|t| t.user).count());
    gfx::draw_text(x0, btn.1 + (btn.3 - small()) / 2, &info, 0x8ea0b6, small());
    let can = task_sel(&tasks, win.fsel).is_some_and(|t| t.user);
    gfx::fill_round_rect(btn.0, btn.1, btn.2, btn.3, btn.3 / 3, if can { 0xd83b33 } else { 0x323b4d });
    gfx::draw_text_centered(btn.0 + btn.2 / 2, btn.1 + (btn.3 - small()) / 2, "Tugatiş", if can { OQ } else { 0x6f7f95 }, small());
}

fn monitor_key(win: &mut Window, code: u16) {
    let tasks = monitor_tasks();
    if tasks.is_empty() {
        return;
    }
    let cur = win.fsel.and_then(|k| tasks.iter().enumerate().position(|(i, t)| task_key(t, i) == k));
    let i = match (code, cur) {
        (103, Some(c)) => c.saturating_sub(1),
        (108, Some(c)) => (c + 1).min(tasks.len() - 1),
        (103 | 108, None) => 0,
        _ => return,
    };
    win.fsel = Some(task_key(&tasks[i], i));
}

// ---------------- Rasm va video köruvçi boşqaruvi ----------------

/// Köruvçi geometriyasi: rasm maydoni (x, y, w, h) va pastki qator y, balandligi.
fn viewer_geo(win: &Window) -> (usize, usize, usize, usize, usize, usize) {
    let pad = body() / 2;
    let x = win.x + pad;
    let y = win.content_top();
    let w = win.w.saturating_sub(pad * 2);
    let foot = if win.video { body() * 2 } else { small() + pad };
    let h = (win.y + win.h).saturating_sub(y + pad + foot);
    (x, y, w, h, y + h + pad / 2, foot)
}

/// Video boşqaruvi: (play markazi x, y, radius, chiziq x0, x1).
fn video_bar(win: &Window) -> (usize, usize, usize, usize, usize) {
    let u = body();
    let (x, _, w, _, fy, foot) = viewer_geo(win);
    let r = u * 2 / 3;
    let py = fy + foot / 2;
    (x + r, py, r, x + r * 2 + u, (x + w).saturating_sub(u * 5))
}

/// Oldingi/keyingi strelkalari markazlari (rasm uçun).
fn viewer_arrows(win: &Window) -> [(usize, usize, usize); 2] {
    let u = body();
    let (x, y, w, h, _, _) = viewer_geo(win);
    let r = u;
    let my = y + h / 2;
    [(x + r + u / 3, my, r), ((x + w).saturating_sub(r + u / 3), my, r)]
}

fn in_circle(c: (usize, usize, usize), px: usize, py: usize) -> bool {
    let (dx, dy) = (px as isize - c.0 as isize, py as isize - c.1 as isize);
    (dx * dx + dy * dy) as usize <= (c.2 + 3) * (c.2 + 3)
}

fn viewer_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    if win.video {
        if win.frames.is_empty() {
            return false;
        }
        let (px, py, r, x0, x1) = video_bar(win);
        if in_circle((px, py, r), cx, cy) {
            video_toggle(win);
            return true;
        }
        if cx + 4 >= x0 && cx <= x1 + 4 && cy + r >= py && cy <= py + r && x1 > x0 {
            let f = (cx.clamp(x0, x1) - x0) * (win.frames.len() - 1) / (x1 - x0);
            win.frame = f;
            win.frame_ms = crate::timer::uptime_ms();
            return true;
        }
        return false;
    }
    if win.path.is_empty() || (win.img.is_none() && win.frames.is_empty()) {
        return false;
    }
    let [l, r] = viewer_arrows(win);
    if in_circle(l, cx, cy) {
        image_step(win, -1);
        return true;
    }
    if in_circle(r, cx, cy) {
        image_step(win, 1);
        return true;
    }
    false
}

fn video_toggle(win: &mut Window) {
    win.playing = !win.playing;
    if win.playing && win.frame + 1 >= win.frames.len() {
        win.frame = 0; // oxirida — boşidan
    }
    win.frame_ms = crate::timer::uptime_ms();
}

fn image_key(win: &mut Window, code: u16) {
    if win.video {
        let n = win.frames.len();
        match code {
            57 => video_toggle(win),
            105 if n > 0 => {
                win.playing = false;
                win.frame = win.frame.saturating_sub(1);
            }
            106 if n > 0 => {
                win.playing = false;
                win.frame = (win.frame + 1).min(n - 1);
            }
            _ => {}
        }
        return;
    }
    match code {
        105 => image_step(win, -1),
        106 => image_step(win, 1),
        _ => {}
    }
}

fn draw_image(win: &Window) {
    let img = if !win.frames.is_empty() {
        &win.frames[win.frame.min(win.frames.len() - 1)].0
    } else if let Some(img) = &win.img {
        img
    } else {
        return;
    };
    let u = body();
    let (x, y, w, h, fy, foot) = viewer_geo(win);
    gfx::fill_rect(x, y, w, h, 0x11151d);
    let (ix, iy, iw, ih) = gfx::blit_fit(x, y, w, h, img.w, img.h, &img.px);
    gfx::round_outline(ix.saturating_sub(1), iy.saturating_sub(1), iw + 2, ih + 2, 1, 1, 0x3a4458);
    if win.video {
        let (px, py, r, x0, x1) = video_bar(win);
        gfx::fill_circle(px, py, r, accent());
        if win.playing {
            fill_rect(px - r / 3, py - r / 2, (r / 4).max(2), r, OQ);
            fill_rect(px + r / 8, py - r / 2, (r / 4).max(2), r, OQ);
        } else {
            let t = r * 2 / 5;
            gfx::fill_poly(
                &[((px - t / 2) as f32, (py - t) as f32), ((px + t) as f32, py as f32), ((px - t / 2) as f32, (py + t) as f32)],
                OQ,
            );
        }
        let n = win.frames.len().max(1);
        let th = (u / 4).max(3);
        gfx::fill_round_rect(x0, py - th / 2, x1.saturating_sub(x0), th, th / 2, 0x2a3346);
        let kx = x0 + if n > 1 { win.frame * (x1 - x0) / (n - 1) } else { 0 };
        gfx::fill_round_rect(x0, py - th / 2, (kx - x0).max(th), th, th / 2, accent());
        gfx::fill_circle(kx, py, th * 3 / 2, OQ);
        // vaqt: kadrlar davomiyligi yiğindisi
        let ms = |k: usize| -> u32 { win.frames.iter().take(k).map(|f| f.1.max(20)).sum() };
        let (pos, dur) = (ms(win.frame), ms(n));
        let tt = alloc::format!("{}:{:02} / {}:{:02}", pos / 60000, (pos / 1000) % 60, dur / 60000, (dur / 1000) % 60);
        gfx::draw_text(x1 + u / 2, py.saturating_sub(small() * 4 / 10), &tt, 0xaebccf, small() * 4 / 5);
        let _ = (fy, foot);
        return;
    }
    // Oldingi / keyingi (papkada bir nechta rasm bölsa)
    let sib = if win.path.is_empty() { Vec::new() } else { image_siblings(&win.path) };
    if sib.len() > 1 {
        for (k, (ax, ay, r)) in viewer_arrows(win).into_iter().enumerate() {
            fill_round_rect_a(ax - r, ay - r, r * 2, r * 2, r, 0x000000, 130);
            let d = r as f32 * 0.35;
            let (fx, fy2) = (ax as f32, ay as f32);
            let s = if k == 0 { 1.0 } else { -1.0 };
            let t = (r as f32 / 9.0).max(1.2);
            seg(fx + d * 0.5 * s, fy2 - d, fx - d * 0.5 * s, fy2, t, OQ);
            seg(fx - d * 0.5 * s, fy2, fx + d * 0.5 * s, fy2 + d, t, OQ);
        }
    }
    let pos = sib.iter().position(|p| *p == win.path);
    let info = match pos {
        Some(p) if sib.len() > 1 => alloc::format!("{}x{} · {} / {} · strelkalar bilan almaştiring", img.w, img.h, p + 1, sib.len()),
        _ => alloc::format!("{}x{} · {} piksel", img.w, img.h, img.w * img.h),
    };
    gfx::draw_text(x, fy + (foot - small()) / 2, &fit_text(&info, w, small()), 0x8aa0bc, small());
}

// ---------------- Matn muharriri (haqiqiy kursor) ----------------

fn byte_at(s: &str, col: usize) -> usize {
    s.char_indices().nth(col).map(|(i, _)| i).unwrap_or(s.len())
}

/// Muharrir geometriyasi: (matn y boşi, matn x, qator balandligi, körinadigan qatorlar, gutter).
fn editor_geo(win: &Window) -> (usize, usize, usize, usize, usize) {
    let px = small();
    let lh = gfx::line_height(px, Font::Mono).max(px + 3);
    let u = body();
    let (_, by, _, bh) = win.save_btn();
    let top = by + bh + u / 3;
    let ty0 = top + u / 3;
    let digits = if win.lines.len() > 999 { 4 } else { 3 };
    let gut = gfx::mono_advance(px) * digits + u / 2;
    let bar = if win.find.is_some() { find_bar_h() } else { 0 };
    let rows = ((win.y + win.h).saturating_sub(u / 2 + ty0 + bar) / lh).max(1);
    (ty0, win.x + gut + u / 2, lh, rows, gut)
}

/// Qidiruv paneli balandligi (muharrir pastida).
fn find_bar_h() -> usize {
    body() * 2
}

fn editor_fix(w: &mut Window) {
    if w.lines.is_empty() {
        w.lines.push(String::new());
    }
    w.crow = w.crow.min(w.lines.len() - 1);
    w.ccol = w.ccol.min(w.lines[w.crow].chars().count());
    let (_, _, _, rows, _) = editor_geo(w);
    if w.crow < w.scroll {
        w.scroll = w.crow;
    }
    if w.crow >= w.scroll + rows {
        w.scroll = w.crow + 1 - rows;
    }
}

fn editor_insert(w: &mut Window, s: &str) {
    if w.lines[w.crow].chars().count() >= 400 {
        return;
    }
    let ws = s.chars().all(|c| c == ' ' || c == '\t');
    editor_record(w, if s.chars().count() == 1 || ws { crate::edit::EditKind::Type { ws } } else { crate::edit::EditKind::Paste });
    let line = &mut w.lines[w.crow];
    let b = byte_at(line, w.ccol);
    line.insert_str(b, s);
    w.ccol += s.chars().count();
    w.dirty = true;
}

/// Tahrirdan oldin holatni tarixga yozadi.
fn editor_record(w: &mut Window, kind: crate::edit::EditKind) {
    let (lines, r, c) = (&w.lines, w.crow, w.ccol);
    w.hist.record(kind, lines, r, c);
}

/// Alt+Z — bekor qiliş, Alt+Shift+Z — qaytariş. Holat va kursor tiklanadi.
fn editor_undo(w: &mut Window, redo: bool) -> bool {
    let cur = crate::edit::Snapshot { lines: core::mem::take(&mut w.lines), row: w.crow, col: w.ccol };
    let back = cur.clone();
    let got = if redo { w.hist.redo(cur) } else { w.hist.undo(cur) };
    let ok = got.is_some();
    let snap = got.unwrap_or(back);
    w.lines = snap.lines;
    w.crow = snap.row;
    w.ccol = snap.col;
    if ok {
        w.dirty = true;
        w.cur = Vec::new();
    } else {
        w.cur = String::from(if redo { "Qaytariladigan amal yöq" } else { "Bekor qilinadigan amal yöq" }).into_bytes();
    }
    editor_fix(w);
    ok
}

/// Alt+K — qidiruv panelini oçadi/yopadi.
fn editor_find_toggle(w: &mut Window) {
    w.find = if w.find.is_some() { None } else { Some(String::new()) };
    w.find_at = 0;
    editor_fix(w);
}

/// Qidiruv: `step` — keyingi moslikka ötiş (oxiridan boşiga aylanadi);
/// aks holda kursordan boşlab birinçi moslikka.
fn editor_find_go(w: &mut Window, step: bool) {
    let Some(q) = w.find.as_ref() else { return };
    let m = crate::edit::find_in_lines(&w.lines, q);
    if m.is_empty() {
        w.find_at = 0;
        return;
    }
    w.find_at = if step {
        (w.find_at + 1) % m.len()
    } else {
        m.iter().position(|&p| p >= (w.crow, w.ccol)).unwrap_or(0)
    };
    let (r, c) = m[w.find_at];
    w.crow = r;
    w.ccol = c;
    w.hist.break_group();
    editor_fix(w);
}

/// Qidiruv maydoni oçiq: tugmalar unga tegişli.
fn editor_find_key(w: &mut Window, code: u16, shift: bool) {
    let Some(q) = w.find.as_mut() else { return };
    match code {
        28 => editor_find_go(w, true),
        14 => {
            q.pop();
            editor_find_go(w, false);
        }
        _ => {
            if let Some(ch) = keycode_char(code, shift) {
                if q.chars().count() < 60 {
                    q.push(ch);
                }
                editor_find_go(w, false);
            }
        }
    }
}

fn editor_key(w: &mut Window, code: u16, shift: bool) {
    editor_fix(w);
    if w.find.is_some() {
        editor_find_key(w, code, shift);
        return;
    }
    use crate::edit::EditKind;
    let (_, _, _, rows, _) = editor_geo(w);
    let (r, c) = (w.crow, w.ccol);
    let len = w.lines[r].chars().count();
    if w.sel == Some((r, c)) {
        w.sel = None; // böş tanlaş
    }
    let nav = matches!(code, 102..=109);
    if nav {
        w.hist.break_group(); // kursor harakati — söz guruhi yopiladi
    } else if w.sel.is_some() {
        // Tanlangan matn ustiga yoziş / Enter / öçiriş — tanlaş almaştiriladi (bitta qadam)
        let mut b = [0u8; 4];
        let rep: Option<(EditKind, &str)> = match code {
            28 => Some((EditKind::Enter, "\n")),
            14 | 111 => Some((EditKind::Delete, "")),
            15 => Some((EditKind::Type { ws: true }, "    ")),
            _ => keycode_char(code, shift).map(|ch| (EditKind::Type { ws: ch == ' ' }, &*ch.encode_utf8(&mut b))),
        };
        if let Some((kind, txt)) = rep {
            editor_replace(w, kind, txt);
            editor_fix(w);
        }
        return;
    }
    match code {
        28 => {
            editor_record(w, EditKind::Enter);
            let b = byte_at(&w.lines[r], c);
            let rest = w.lines[r].split_off(b);
            w.lines.insert(r + 1, rest);
            w.crow += 1;
            w.ccol = 0;
            w.dirty = true;
        }
        14 => {
            if c > 0 || r > 0 {
                editor_record(w, EditKind::Delete);
            }
            if c > 0 {
                let b = byte_at(&w.lines[r], c - 1);
                w.lines[r].remove(b);
                w.ccol -= 1;
                w.dirty = true;
            } else if r > 0 {
                let l = w.lines.remove(r);
                w.crow = r - 1;
                w.ccol = w.lines[r - 1].chars().count();
                w.lines[r - 1].push_str(&l);
                w.dirty = true;
            }
        }
        111 => {
            if c < len || r + 1 < w.lines.len() {
                editor_record(w, EditKind::Delete);
            }
            if c < len {
                let b = byte_at(&w.lines[r], c);
                w.lines[r].remove(b);
                w.dirty = true;
            } else if r + 1 < w.lines.len() {
                let n = w.lines.remove(r + 1);
                w.lines[r].push_str(&n);
                w.dirty = true;
            }
        }
        105 => {
            if c > 0 {
                w.ccol -= 1;
            } else if r > 0 {
                w.crow -= 1;
                w.ccol = usize::MAX;
            }
        }
        106 => {
            if c < len {
                w.ccol += 1;
            } else if r + 1 < w.lines.len() {
                w.crow += 1;
                w.ccol = 0;
            }
        }
        103 => w.crow = r.saturating_sub(1),
        108 => w.crow = r + 1,
        102 => w.ccol = 0,
        107 => w.ccol = usize::MAX,
        104 => w.crow = r.saturating_sub(rows),
        109 => w.crow = r + rows,
        15 => editor_insert(w, "    "),
        _ => {
            if let Some(ch) = keycode_char(code, shift) {
                let mut b = [0u8; 4];
                let s = String::from(&*ch.encode_utf8(&mut b));
                editor_insert(w, &s);
            }
        }
    }
    editor_fix(w);
    if nav {
        // Shift+strelka/Home/End — tanlaşni kengaytiradi/toraytiradi (langarga qaytilsa —
        // bekor); Shift siz — tanlaş bekor qilinadi
        crate::edit::nav_select(&mut w.sel, (r, c), (w.crow, w.ccol), shift);
    }
}

/// Tanlangan matnni (bölsa) `s` bilan almaştiradi (bitta tarix qadami).
fn editor_replace(w: &mut Window, kind: crate::edit::EditKind, s: &str) {
    let mut cur = (w.crow, w.ccol);
    let mut anchor = w.sel;
    if crate::edit::replace_sel(&mut w.hist, kind, &mut w.lines, &mut cur, &mut anchor, s) {
        w.dirty = true;
        w.cur = Vec::new();
    }
    w.sel = anchor;
    (w.crow, w.ccol) = cur;
    editor_fix(w);
}

/// Tanlangan matn (böş bölmasa).
fn editor_sel_text(w: &Window) -> Option<String> {
    let a = w.sel.filter(|&a| a != (w.crow, w.ccol))?;
    Some(crate::edit::range_text(&w.lines, a, (w.crow, w.ccol)))
}

/// Alt+C — nusxa, Alt+X — kesiş, Alt+V — joylaş (tizim almaşuv buferi orqali).
fn editor_clip(w: &mut Window, code: u16) {
    if w.find.is_some() {
        return;
    }
    editor_fix(w);
    match code {
        46 | 45 => {
            let Some(t) = editor_sel_text(w) else {
                w.cur = String::from("Avval matnni tanlang (Shift+strelka yoki siçqon)").into_bytes();
                return;
            };
            crate::clip::set(&t);
            let n = t.chars().count();
            if code == 45 {
                editor_replace(w, crate::edit::EditKind::Paste, "");
                w.cur = alloc::format!("Kesildi: {} belgi", n).into_bytes();
            } else {
                w.cur = alloc::format!("Nusxa olindi: {} belgi", n).into_bytes();
            }
        }
        _ => {
            let t = crate::clip::get();
            if t.is_empty() && editor_sel_text(w).is_none() {
                w.cur = String::from("Almaşuv buferi böş").into_bytes();
                return;
            }
            editor_replace(w, crate::edit::EditKind::Paste, &t);
        }
    }
}

/// Muharrir matn sohasida siçqon sudralmoqda (tanlaş).
static ED_DRAG: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Ekran nuqtasi → (qator, ustun) — matn sohasidan taşqarisi çekka qatorga keltiriladi.
fn editor_pos_at(w: &Window, cx: usize, cy: usize) -> (usize, usize) {
    let (ty0, tx, lh, rows, _) = editor_geo(w);
    let k = (cy.saturating_sub(ty0) / lh).min(rows.saturating_sub(1));
    let row = (w.scroll + k).min(w.lines.len().saturating_sub(1));
    let adv = gfx::mono_advance(small()).max(1);
    let col = (cx.saturating_sub(tx) + adv / 2) / adv;
    (row, col.min(w.lines.get(row).map_or(0, |l| l.chars().count())))
}

/// Sudraş: kursor siljiydi, langar joyida qoladi.
fn editor_drag(w: &mut Window, cx: usize, cy: usize) {
    let (ty0, _, lh, rows, _) = editor_geo(w);
    // çekkadan taşqariga sudralsa — aylantiriş
    if cy < ty0 && w.scroll > 0 {
        w.scroll -= 1;
    } else if cy >= ty0 + rows * lh && w.scroll + rows < w.lines.len() {
        w.scroll += 1;
    }
    let p = editor_pos_at(w, cx, cy);
    (w.crow, w.ccol) = p;
    if w.sel.is_none() {
        w.sel = Some(p);
    }
}

fn editor_click(w: &mut Window, cx: usize, cy: usize) -> bool {
    let (ty0, tx, lh, rows, _) = editor_geo(w);
    if cy < ty0 || cy >= ty0 + rows * lh || cx < w.x || cx >= w.x + w.w {
        return false;
    }
    let _ = tx;
    w.hist.break_group();
    (w.crow, w.ccol) = editor_pos_at(w, cx, cy);
    editor_fix(w);
    // yangi bosiş — eski tanlaş bekor, langar shu nuqtada (sudralsa tanlaş boşlanadi)
    w.sel = Some((w.crow, w.ccol));
    ED_DRAG.store(true, Ordering::Relaxed);
    true
}

fn draw_editor(win: &Window) {
    let px = small();
    let u = body();
    let (bx, by, bw, bh) = win.save_btn();
    let fname = win.path.rsplit('/').next().unwrap_or("");
    let status = String::from_utf8_lossy(&win.cur);
    let name = if win.dirty { alloc::format!("{} *", fname) } else { String::from(fname) };
    let left = if status.is_empty() { name } else { alloc::format!("{}  ·  {}", name, status) };
    let matches = win.find.as_ref().map(|q| crate::edit::find_in_lines(&win.lines, q)).unwrap_or_default();
    let mtxt = match win.find.as_ref() {
        Some(q) if !q.is_empty() => {
            let k = if matches.is_empty() { 0 } else { win.find_at.min(matches.len() - 1) + 1 };
            alloc::format!("{}/{} moslik  ·  ", k, matches.len())
        }
        _ => String::new(),
    };
    let stxt = match editor_sel_text(win) {
        Some(t) => alloc::format!("  ·  tanlangan: {} belgi", t.chars().count()),
        None => String::new(),
    };
    let pos = alloc::format!("{}Qator {}, ustun {}{}", mtxt, win.crow + 1, win.ccol + 1, stxt);
    let pw = gfx::text_width(&pos, small() * 4 / 5);
    let px_pos = bx.saturating_sub(pw + u);
    gfx::draw_text(win.x + u, by + (bh.saturating_sub(small())) / 2, &fit_text(&left, px_pos.saturating_sub(win.x + u * 2), small()), 0x9fb0c3, small());
    gfx::draw_text(px_pos, by + (bh.saturating_sub(small() * 4 / 5)) / 2, &pos, 0x6f7f95, small() * 4 / 5);
    gfx::fill_round_rect(bx, by, bw, bh, bh / 2, if win.dirty { 0x30c85a } else { 0x2a6b3d });
    gfx::draw_text_centered(bx + bw / 2, by + (bh.saturating_sub(small())) / 2, "Saqla", 0x06230f, small());
    let top = by + bh + u / 3;
    fill_rect(win.x + 1, top - 1, win.w.saturating_sub(2), 1, 0x2a3346);
    let (ty0, tx, lh, rows, gut) = editor_geo(win);
    let bottom = (win.y + win.h).saturating_sub(radius());
    fill_rect(win.x + 1, top, gut, bottom.saturating_sub(top), 0x161b26);
    let digits = if win.lines.len() > 999 { 4 } else { 3 };
    let sel = win.sel.map(|a| crate::edit::ordered(a, (win.crow, win.ccol)));
    for k in 0..rows {
        let li = win.scroll + k;
        let Some(line) = win.lines.get(li) else { break };
        let ty = ty0 + k * lh;
        let cur = li == win.crow;
        if cur {
            gfx::blend_rect(win.x + gut, ty.saturating_sub(1), win.w.saturating_sub(gut + 2), lh, accent(), 28);
        }
        // Tanlangan hudud — asosiy rang (accent) foni; qator oxiri ham tanlangan bölsa,
        // yangi qator belgisi örnida bir belgi kenglik qöşiladi
        if let Some((sa, sb)) = sel.filter(|&(sa, sb)| li >= sa.0 && li <= sb.0 && sa != sb) {
            let n = line.chars().count();
            let c0 = if li == sa.0 { sa.1.min(n) } else { 0 };
            let c1 = if li == sb.0 { sb.1.min(n) } else { n };
            let adv = gfx::mono_advance(px);
            let x0 = tx + gfx::text_width_mono(&line.chars().take(c0).collect::<String>(), px);
            let x1 = tx + gfx::text_width_mono(&line.chars().take(c1).collect::<String>(), px) + if li < sb.0 { adv / 2 } else { 0 };
            let right = (win.x + win.w).saturating_sub(2);
            if x1 > x0 && x0 < right {
                gfx::blend_rect(x0, ty.saturating_sub(1), x1.min(right) - x0, lh, accent(), 150);
            }
        }
        let num = alloc::format!("{:>w$}", li + 1, w = digits);
        gfx::draw_text_mono(win.x + u / 4, ty, &num, if cur { 0x9fb0c3 } else { 0x55627a }, px);
        gfx::draw_text_mono(tx, ty, line, 0xe7edf6, px);
        // Qidiruv mosliklari — sariq fon (joriysi yorqinroq)
        if let Some(q) = win.find.as_ref() {
            let qw = gfx::text_width_mono(q, px);
            for (mi, &(mr, mc)) in matches.iter().enumerate() {
                if mr != li {
                    continue;
                }
                let pre: String = line.chars().take(mc).collect();
                let mx = tx + gfx::text_width_mono(&pre, px);
                let right = (win.x + win.w).saturating_sub(2);
                if mx >= right {
                    continue;
                }
                let col = if mi == win.find_at { 0xffd426 } else { 0xb8961c };
                fill_rect(mx, ty.saturating_sub(1), qw.min(right - mx), lh, col);
                gfx::draw_text_mono(mx, ty, q, 0x1b1400, px);
            }
        }
        if cur {
            let pre: String = line.chars().take(win.ccol).collect();
            let cw = gfx::text_width_mono(&pre, px);
            fill_rect(tx + cw, ty, (px / 10).max(2), px + 2, 0x7fb0ea);
        }
    }
    // Qidiruv paneli (pastki qator)
    if let Some(q) = win.find.as_ref() {
        let fh = find_bar_h();
        let fy = bottom.saturating_sub(fh);
        fill_rect(win.x + 1, fy, win.w.saturating_sub(2), fh, 0x161b26);
        fill_rect(win.x + 1, fy, win.w.saturating_sub(2), 1, 0x2a3346);
        let lbl = "Qidir:";
        let lx = win.x + u;
        let ly = fy + (fh.saturating_sub(small())) / 2;
        gfx::draw_text(lx, ly, lbl, 0x9fb0c3, small());
        let ix = lx + gfx::text_width(lbl, small()) + u / 2;
        let info = if q.is_empty() {
            String::from("Enter — keyingisi · Esc — yopiş")
        } else if matches.is_empty() {
            String::from("Topilmadi")
        } else {
            alloc::format!("{}/{} moslik", win.find_at.min(matches.len() - 1) + 1, matches.len())
        };
        let iw = gfx::text_width(&info, small() * 4 / 5);
        let ir = (win.x + win.w).saturating_sub(u);
        let fw = ir.saturating_sub(iw + u + ix);
        let ih = fh * 3 / 4;
        let iy = fy + (fh - ih) / 2;
        gfx::fill_round_rect(ix, iy, fw, ih, ih / 3, 0x0f131c);
        let shown = fit_text(q, fw.saturating_sub(u), small());
        gfx::draw_text_mono(ix + u / 3, iy + (ih.saturating_sub(px)) / 2, &shown, 0xe7edf6, px);
        let cw = gfx::text_width_mono(&shown, px);
        fill_rect(ix + u / 3 + cw, iy + (ih.saturating_sub(px + 2)) / 2, (px / 10).max(2), px + 2, 0xffd426);
        let icol = if !q.is_empty() && matches.is_empty() { 0xff6b5e } else { 0x6f7f95 };
        gfx::draw_text(ir.saturating_sub(iw), fy + (fh.saturating_sub(small() * 4 / 5)) / 2, &info, icol, small() * 4 / 5);
    }
}

// ---------------- Oʻzbekça harflar: AltGr (öng Alt) ----------------

static ALTGR: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// AltGr + s/c/o/g/' → ş ç ö ğ ʼ (Shift bilan — bosh harf).
fn altgr_char(code: u16, shift: bool) -> Option<char> {
    if !ALTGR.load(Ordering::Relaxed) {
        return None;
    }
    let c = match code {
        31 => 'ş',
        46 => 'ç',
        24 => 'ö',
        34 => 'ğ',
        40 => return Some('ʼ'),
        _ => return None,
    };
    Some(if shift { c.to_uppercase().next().unwrap_or(c) } else { c })
}

// ---------------- Oyna yopiştiriş (snap) ----------------

/// Siçqon ekran çetida bölsa — oyna yopişadigan maydon.
fn snap_zone(cx: usize, cy: usize) -> Option<(usize, usize, usize, usize)> {
    let (sw, _) = gfx::size();
    let (zx, zy, zw, zh) = zoom_rect();
    let m = body() / 3;
    if cy <= menubar_h() + 1 {
        Some((zx, zy, zw, zh))
    } else if cx <= 2 {
        Some((zx, zy, (zw - m) / 2, zh))
    } else if cx + 3 >= sw {
        let hw = (zw - m) / 2;
        Some((zx + zw - hw, zy, hw, zh))
    } else {
        None
    }
}

static TITLE_CLICK: crate::sync::SpinLock<(u64, usize)> = crate::sync::SpinLock::new((0, 0));

// ---------------- Fayllarni sudrab tashlaş (drag & drop) ----------------

/// Fayllar oynasida bosilgan element: (yöl, nom, tur, x, y) — siljisa sudraş boşlanadi.
static FDRAG_PENDING: crate::sync::SpinLock<Option<(String, String, FKind, usize, usize)>> = crate::sync::SpinLock::new(None);

struct FDrag {
    path: String,
    name: String,
    kind: FKind,
}

/// Tashlaş nişoni: (papka yöli yoki "" — savat, yoritiladigan töğriburçak).
fn drop_target(windows: &[Window], desk: &Desk, cx: usize, cy: usize) -> Option<(String, (usize, usize, usize, usize))> {
    let (sw, sh) = gfx::size();
    if let Some(ti) = LAUNCHERS.iter().position(|l| l.kind == Kind::Trash) {
        let (ix, iy, isz) = dock_icon_rect(sw, sh, ti);
        if in_rect((ix, iy, isz, isz), cx, cy) {
            return Some((String::new(), (ix, iy, isz, isz)));
        }
    }
    if let Some(i) = windows.iter().rposition(|w| !w.hidden && w.contains(cx, cy)) {
        let w = &windows[i];
        match w.kind {
            Kind::Trash => return Some((String::new(), (w.x, w.y, w.w, w.h))),
            Kind::Files => {
                let g = files_geo(w);
                if let Some(r) = file_row_at(w, cx, cy) {
                    if w.rows[r].1 == FKind::Dir {
                        return Some((path_join(&w.path, &w.rows[r].0), file_cell_rect(w, r)));
                    }
                }
                if let Some(p) = files_side_at(w, cx, cy) {
                    let k = (cy - g.side_y) / g.item_h;
                    return Some((p, (w.x + body() / 3, g.side_y + k * g.item_h, g.sbw - body() * 2 / 3, g.item_h)));
                }
                if cx >= g.gx && cy >= g.gy {
                    return Some((w.path.clone(), (g.tx, g.top + g.th, w.x + w.w - g.tx, (w.y + w.h).saturating_sub(g.top + g.th))));
                }
            }
            _ => {}
        }
        return None;
    }
    (0..desk.icons.len()).find_map(|k| {
        let r = desk_icon_rect(k);
        in_rect(r, cx, cy).then(|| (alloc::format!("~/{}", desk.icons[k]), r))
    })
}

fn draw_fdrag(windows: &[Window], desk: &Desk, d: &FDrag, cx: usize, cy: usize) {
    let u = body();
    if let Some((_, (x, y, w, h))) = drop_target(windows, desk, cx, cy) {
        fill_round_rect_a(x, y, w, h, u / 2, accent(), 60);
        gfx::round_outline(x, y, w, h, u / 2, 2, accent());
    }
    let s = u * 2;
    big_icon(d.kind, &d.name, cx + u / 2, cy + u / 2, s);
    let lbl = fit_text(&d.name, u * 8, small() * 9 / 10);
    let lw = gfx::text_width(&lbl, small() * 9 / 10) + u;
    fill_round_rect_a(cx + u / 2, cy + u / 2 + s + 2, lw, small() + u / 3, u / 3, accent(), 220);
    gfx::draw_text(cx + u, cy + u / 2 + s + 2 + u / 6, &lbl, OQ, small() * 9 / 10);
}

/// Sudralgan faylni tashlaydi: papkaga köçiradi (Shift — nusxalaydi) yoki savatga.
fn drop_file(windows: &mut Vec<Window>, desk: &mut Desk, d: FDrag, cx: usize, cy: usize, copy: bool) {
    let Some((dir, _)) = drop_target(windows, desk, cx, cy) else { return };
    if dir.is_empty() {
        match to_trash(&d.path) {
            Ok(n) => notify("Savatga tashlandi", &n, 0xff9f0a),
            Err(e) => notify("Savatga tashlab bölmadi", &e, 0xff453a),
        }
    } else {
        let src_dir = d.path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        if dir == d.path || (src_dir == dir && !copy) {
            return;
        }
        if dir.starts_with(&alloc::format!("{}/", d.path)) {
            notify("Köçirib bölmadi", "Papkani öz içiga köçirib bölmaydi", 0xff453a);
            return;
        }
        let dst = unique_dest(&path_join(&dir, &d.name));
        let r = if copy { copy_path(&d.path, &dst, 0) } else { fs::rename(&d.path, &dst).map_err(|e| alloc::format!("{:?}", e)) };
        let to = dir.rsplit('/').next().unwrap_or("");
        let to = if dir == "~" { "Uy" } else { to };
        match r {
            Ok(()) => {
                let _ = fs::commit();
                notify(if copy { "Nusxalandi" } else { "Köçirildi" }, &alloc::format!("{} — {} papkasiga", d.name, to), 0x2fbf5f);
            }
            Err(e) => notify("Köçirib bölmadi", &alloc::format!("{}: {}", d.name, e), 0xff453a),
        }
    }
    reload_all_files(windows);
    desk.icons = home_icons();
}

// ---------------- Ekran rasmi (PNG) ----------------

static SHOT_REQ: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Ekranni (kursorsiz) PNG qilib ~/Rasmlar ga saqlaydi.
fn take_screenshot(windows: &[Window], wp: &Option<crate::image::Image>, desk: &Desk) {
    use crate::abi::{OPEN_CREATE, OPEN_TRUNCATE, OPEN_WRITE};
    let (sw, sh) = gfx::size();
    draw(windows, sw + 64, sh + 64, wp, desk);
    let px = gfx::read_pixels();
    let t0 = crate::timer::uptime_ms();
    let png = crate::image::png_enc::encode(sw, sh, &px);
    let ms = crate::timer::uptime_ms().saturating_sub(t0);
    let t = time::now();
    let name = alloc::format!("ekran-{:04}{:02}{:02}-{:02}{:02}{:02}.png", t.year, t.month, t.day, t.hour, t.minute, t.second);
    let dir = if fs::list("~/Rasmlar").is_ok() { "~/Rasmlar" } else { "~" };
    let path = unique_dest(&path_join(dir, &name));
    let r = fs::open(&path, OPEN_CREATE | OPEN_TRUNCATE | OPEN_WRITE).and_then(|id| fs::write(id, Some(0), &png));
    match r {
        Ok(_) => {
            let _ = fs::commit();
            notify(
                "Ekran rasmi saqlandi",
                &alloc::format!("{} · {} KB · {} ms", path.rsplit('/').next().unwrap_or(""), png.len() / 1024, ms),
                0x2fbf5f,
            );
        }
        Err(e) => notify("Ekran rasmini saqlab bölmadi", &alloc::format!("{:?}", e), 0xff453a),
    }
}

// ---------------- Boşqotirma (15 ta raqamli plitka) ----------------

fn puzzle_new(win: &mut Window) {
    win.tiles = (1..16).chain(core::iter::once(0)).collect();
    let mut blank = 15usize;
    let mut last = usize::MAX;
    for _ in 0..400 {
        let (r, c) = (blank / 4, blank % 4);
        let mut nb: Vec<usize> = Vec::new();
        if r > 0 { nb.push(blank - 4); }
        if r < 3 { nb.push(blank + 4); }
        if c > 0 { nb.push(blank - 1); }
        if c < 3 { nb.push(blank + 1); }
        nb.retain(|&n| n != last);
        let n = nb[(crate::random::u64() % nb.len() as u64) as usize];
        win.tiles.swap(blank, n);
        last = blank;
        blank = n;
    }
    win.play_pos = 0;
    win.play_t = crate::timer::uptime_ms();
    win.tab = 0;
}

fn puzzle_solved(t: &[u8]) -> bool {
    t.iter().enumerate().all(|(i, &v)| if i == 15 { v == 0 } else { v as usize == i + 1 })
}

/// Taxta geometriyasi: (x, y, ölçam, katak) va "Yangi öyin" tugmasi.
fn puzzle_geo(win: &Window) -> ((usize, usize, usize, usize), (usize, usize, usize, usize)) {
    let u = body();
    let head = u * 5 / 2;
    let top = win.y + title_h() + head;
    let avail_w = win.w.saturating_sub(u * 2);
    let avail_h = (win.y + win.h).saturating_sub(top + u);
    let bs = avail_w.min(avail_h);
    let bx = win.x + (win.w - bs) / 2;
    let bw = gfx::text_width("Yangi öyin", small()) + u * 2;
    let bh = u * 3 / 2;
    let btn = ((win.x + win.w).saturating_sub(u + bw), win.y + title_h() + (head - bh) / 2, bw, bh);
    ((bx, top, bs, bs / 4), btn)
}

/// Plitkani (yoki qator/ustundagi bir nechtasini) böş joyga suradi.
fn puzzle_move(win: &mut Window, idx: usize) -> bool {
    let Some(blank) = win.tiles.iter().position(|&v| v == 0) else { return false };
    let (br, bc, r, c) = (blank / 4, blank % 4, idx / 4, idx % 4);
    if idx == blank || (br != r && bc != c) {
        return false;
    }
    let step: isize = if br == r { if c > bc { 1 } else { -1 } } else if r > br { 4 } else { -4 };
    let mut b = blank as isize;
    while b != idx as isize {
        let n = b + step;
        win.tiles.swap(b as usize, n as usize);
        b = n;
    }
    win.play_pos += 1;
    if puzzle_solved(&win.tiles) {
        win.tab = 1;
        win.frame_ms = crate::timer::uptime_ms();
        let s = win.frame_ms.saturating_sub(win.play_t) / 1000;
        notify("Barakalla!", &alloc::format!("{} ta yuriş · {}:{:02}", win.play_pos, s / 60, s % 60), 0x2fbf5f);
    }
    true
}

fn puzzle_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    let ((bx, by, bs, cs), btn) = puzzle_geo(win);
    if in_rect(btn, cx, cy) {
        puzzle_new(win);
        return true;
    }
    if win.tab == 1 || !in_rect((bx, by, bs, bs), cx, cy) || cs == 0 {
        return in_rect((bx, by, bs, bs), cx, cy);
    }
    let idx = ((cy - by) / cs).min(3) * 4 + ((cx - bx) / cs).min(3);
    puzzle_move(win, idx);
    true
}

fn puzzle_key(win: &mut Window, code: u16) {
    if win.tab == 1 {
        return;
    }
    let Some(blank) = win.tiles.iter().position(|&v| v == 0) else { return };
    let (r, c) = (blank / 4, blank % 4);
    // Strelka plitkani shu tomonga suradi (böş joy teskari tomonga ketadi)
    let idx = match code {
        105 if c < 3 => blank + 1,
        106 if c > 0 => blank - 1,
        103 if r < 3 => blank + 4,
        108 if r > 0 => blank - 4,
        _ => return,
    };
    puzzle_move(win, idx);
}

fn draw_puzzle(win: &Window) {
    let u = body();
    let ((bx, by, bs, cs), btn) = puzzle_geo(win);
    let hy = win.y + title_h();
    let head = u * 5 / 2;
    let end = if win.tab == 1 { win.frame_ms } else { crate::timer::uptime_ms() };
    let s = end.saturating_sub(win.play_t) / 1000;
    let info = alloc::format!("Yurişlar: {}   Vaqt: {}:{:02}", win.play_pos, s / 60, s % 60);
    gfx::draw_text(win.x + u, hy + (head - small()) / 2, &info, 0xdbe3ee, small());
    gfx::fill_round_rect(btn.0, btn.1, btn.2, btn.3, btn.3 / 3, accent());
    gfx::draw_text_centered(btn.0 + btn.2 / 2, btn.1 + (btn.3 - small()) / 2, "Yangi öyin", OQ, small());
    gfx::fill_round_rect(bx, by, bs, bs, u / 2, 0x111622);
    let gap = (cs / 14).max(2);
    for (i, &v) in win.tiles.iter().enumerate() {
        if v == 0 {
            continue;
        }
        let (x, y) = (bx + (i % 4) * cs + gap, by + (i / 4) * cs + gap);
        let ts = cs - gap * 2;
        let ok = v as usize == i + 1;
        let base = if ok { mix(accent(), 0x34c759, 110) } else { accent() };
        gradient_round_rect(x, y, ts, ts, ts / 5, mix(base, 0xffffff, 50), mix(base, 0x000000, 40));
        let txt = alloc::format!("{}", v);
        let px = ts * 2 / 5;
        gfx::draw_text_centered(x + ts / 2, y + (ts - px) / 2 - px / 10, &txt, OQ, px);
    }
    if win.tab == 1 {
        fill_round_rect_a(bx, by, bs, bs, u / 2, 0x000000, 150);
        gfx::draw_text_centered(bx + bs / 2, by + bs / 2 - u * 2, "Barakalla!", 0x5cf08e, u * 2);
        gfx::draw_text_centered(bx + bs / 2, by + bs / 2 + u / 2, &alloc::format!("{} ta yurişda yeçildi", win.play_pos), OQ, small());
    }
}

// ---------------- Brauzer (HTTP/HTTPS + HTML + CSS + JS) ----------------

use crate::html::{Doc, Kind as HK, NO_EL};

struct Web {
    url: String,
    doc: Doc,
    scroll: usize,
    hist: Vec<String>,
    status: String,
    editing: bool,
    edit: String,
    loading: Option<u64>,         // kutilayotgan yuklaş vazifasi
    images: Vec<(String, crate::image::Image)>, // (src, rasm)
    js: Option<crate::js::Engine>,
    console: bool,                // F12 — JS konsoli
    t0: u64,
    focus: Option<usize>,         // fokusdagi forma maydoni
    fetches: Vec<(u64, u32)>,     // (yuklaş vazifasi, JS fetch raqami)
    select_open: Option<usize>,   // oçiq <select> ro'yxati
    refresh: Option<(u64, String)>, // <meta refresh>: (vaqt, manzil)
    anchor: Option<String>,       // yuklanganda aylantiriladigan #yakor
    scripts: Vec<String>,         // sahifa skriptlari (@media qayta tahlilida qayta bajariladi)
    media_key: (usize, usize),    // @media oxirgi baholangan sahifa ölçami (ekran px)
    hover_rules: bool,            // sahifada :hover qoidalari bormi
    vbytes: Vec<(String, Vec<u8>)>, // <video> manbalari
    players: Vec<Option<VPlay>>,  // <video> ijroçilari (doc.videos bilan bir xil tartib)
    vt_last: u64,                 // oxirgi video tiki
}

/// <video> ijro holati: dekoder, boşlang'iç vaqt (uptime − joriy ms), oxirgi timeupdate.
struct VPlay {
    p: crate::video::Player,
    t0: u64,
    last_tu: u64,
    sound: bool,
    was_playing: bool,
}

/// WItem.img: shu qiymatdan boşlab — <canvas> buferi (doc.canvases[i - CANVAS_IMG]).
const CANVAS_IMG: usize = 1 << 30;

struct WItem {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    text: String,
    col: Color,
    px: usize,
    mono: bool,
    link: Option<String>,
    el: u16,
    button: bool,
    underline: bool,
    img: Option<usize>,
    input: u16,
    fx: u16,   // html::FX_* effektlari
    bold: bool,
    det: u16,  // <summary> belgisi: bosilsa — <details> oçiladi/yopiladi
    clip: Option<(usize, usize, usize, usize)>, // overflow: hidden — qirqiş sohasi (sahifa px)
    z: i16,    // z-index qatlami (çiziş tartibi; 0 — oddiy oqim)
    ls: i16,   // letter-spacing (ekran px; har belgidan keyin)
    tsh: Option<(i16, i16, Color)>, // text-shadow (ekran px)
    filt: Option<crate::css::Filt>, // filter: rasm piksellariga çizişda
    ioff: (i16, i16), // rasm: çiziş siljişi (object-fit: cover — çap / yuqori çetdan taşqari qismi)
    deco: u32, // css::Sty::tdeco; TD_GRAD bilan — matn gradienti (past 24 bit — öng çet rangi)
    rot: i16,  // transform: rotate — matn burilişi (gradus)
    vs: u8,    // vertikal siqiş (foiz; 0 — yöq): scaleY / rotateX dan
    font: u16, // @font-face shrifti (gfx::ttf; 0 — standart atlas)
}

/// WItem::deco: matn gorizontal gradient bilan (col — çap, past 24 bit — öng çet rangi).
const TD_GRAD: u32 = 1 << 30;

/// Fonda yuklaş navbati: (raqam, manzil, olindimi, natija).
struct WebJob {
    id: u64,
    url: String,
    taken: bool,
    result: Option<WebRes>,
    post: Option<String>,                  // forma tanasi (POST)
    raw: Option<(String, Option<String>)>, // JS fetch: (usul, tana)
}

struct WebRes {
    doc: Doc,
    url: String,
    status: String,
    images: Vec<(String, crate::image::Image)>,
    scripts: Vec<String>,
    raw: Option<Result<(u16, String, String), String>>, // JS fetch natijasi
    videos: Vec<(String, Vec<u8>)>, // <video> manbalari (src, baytlar)
}

/// Körilgan sahifalar tarixi: (manzil, sarlavha, vaqt).
static WEB_HIST: crate::sync::SpinLock<Vec<(String, String, String)>> = crate::sync::SpinLock::new(Vec::new());

/// zamin://tarix — tarix sahifasi (dinamik).
fn history_page() -> String {
    let h = WEB_HIST.lock();
    let mut s = String::from("<title>Tarix</title><style>.vaqt{color:#8e8e93;font-size:13px}.k{border:1px solid #3a4458;border-radius:8px;padding:10px}</style><h1>Tarix</h1>");
    if h.is_empty() {
        s.push_str("<p>Hali hech qanday sahifa oçilmagan.</p>");
    } else {
        s.push_str(&alloc::format!("<p>Oxirgi {} ta sahifa (yangisi tepada):</p><div class=\"k\"><ol>", h.len()));
        for (u, t, tm) in h.iter().rev() {
            let esc = |x: &str| x.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
            s.push_str(&alloc::format!("<li><a href=\"{}\">{}</a> <span class=\"vaqt\">{} · {}</span></li>", esc(u), esc(t), tm, esc(u)));
        }
        s.push_str("</ol></div>");
    }
    s.push_str("<p><a href=\"zamin://bosh\">Bosh sahifa</a></p>");
    s
}

static WEB_Q: crate::sync::SpinLock<Vec<WebJob>> = crate::sync::SpinLock::new(Vec::new());
static WEB_NEXT: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);
static WEB_WORKER: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

fn builtin_page(url: &str) -> Option<&'static str> {
    let url = url.split(['?', '#']).next().unwrap_or(url);
    Some(match url.trim_end_matches('/') {
        "zamin://html" => r##"<!DOCTYPE html><html lang="uz"><head><meta charset="utf-8"><title>To‘liq HTML sinovi</title></head><body>
<h1 id="bosh">HTML elementlari</h1>
<p><a href="#jadval">→ Jadvalga ötiş</a> · <a href="#forma">→ Formaga</a> · <a href="#media">→ Mediaga</a></p>
<h2>Matn teglari</h2>
<p><b>qalin</b>, <strong>kuçli</strong>, <i>kursiv</i>, <em>urğu</em>, <u>tagi çizilgan</u>, <s>öçirilgan</s>, <del>del</del> → <ins>ins</ins>,
<mark>belgilangan</mark>, <small>kiçik</small>, <big>katta</big>, H<sub>2</sub>O, E = mc<sup>2</sup>, <kbd>Ctrl</kbd>+<kbd>C</kbd>,
<code>kod()</code>, <abbr title="HyperText Markup Language">HTML</abbr>, <q>iqtibos</q>, <cite>asar nomi</cite>, <var>x</var>, <samp>natija</samp>.</p>
<p>Belgilar: &copy; &reg; &trade; &euro; &pound; &yen; &sect; &para; &deg; &plusmn; &times; &divide; &frac12; &frac34; &ne; &le; &ge; &infin; &sum; &radic; &larr; &rarr; &uarr; &darr; &hArr; &hearts; &spades; &alpha;&beta;&gamma;&delta; &Omega; &laquo;Salom&raquo; &bdquo;matn&ldquo; &hellip; &#8364; &#x2713;</p>
<p>Lotin: Ñandú, Ölçam, Gödel, Straße, façade, Øre, Łódź · Kirill: Ўзбекистон, Қорақалпоқ, Ғалаба, Ҳаёт · Yunon: Ελληνικά</p>
<h3>Sarlavha 3</h3><h4>Sarlavha 4</h4><h5>Sarlavha 5</h5><h6>Sarlavha 6</h6>
<h2>Ro'yxatlar</h2>
<ol type="A"><li>Birinçi</li><li>Ikkinçi<ul><li>ichki</li><li>ichki<ul><li>yanada ichki</li></ul></li></ul></li><li>Uçinçi</li></ol>
<ol type="i" start="4"><li>tört</li><li>besh</li><li value="10">ön</li></ol>
<ol reversed><li>uç</li><li>ikki</li><li>bir</li></ol>
<dl><dt>HTML</dt><dd>Gipermatn belgilaş tili</dd><dt>CSS</dt><dd>Kaskadli uslublar jadvali</dd></dl>
<details><summary>Batafsil (bosing — oçiladi)</summary><p>Bu yaşirin matn <b>details/summary</b> bilan oçildi.</p></details>
<details open><summary>Oçiq details</summary><p>Boşidan oçiq.</p></details>
<figure><svg width="220" height="90" viewBox="0 0 220 90" xmlns="http://www.w3.org/2000/svg"><rect x="5" y="5" width="210" height="80" rx="14" fill="#1e88e5"/><circle cx="45" cy="45" r="26" fill="#ffd166"/><text x="85" y="55" font-size="26" fill="#ffffff">SVG</text></svg>
<figcaption>Ichki &lt;svg&gt; — öz SVG dekoderimiz bilan</figcaption></figure>
<p><img alt="data: URI rasm" width="48" height="48" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'%3E%3Ccircle cx='5' cy='5' r='4' fill='%2334c759'/%3E%3C/svg%3E"> ← data: URI (SVG)</p>
<h2 id="jadval">Jadval</h2>
<table border="1">
<caption>Zamin OS komponentlari</caption>
<thead><tr><th>Qism</th><th>Til</th><th>Holat</th></tr></thead>
<tbody><tr><td>Yadro</td><td>Rust</td><td>tayyor</td></tr>
<tr><td>Brauzer</td><td>Rust</td><td>tayyor</td></tr>
<tr><td colspan="2">Ikki ustunli katak (colspan)</td><td>ok</td></tr></tbody>
</table>
<table border="1">
<caption>Haftalik jadval (rowspan)</caption>
<tr><th>Kun</th><th>Vaqt</th><th>Dars</th></tr>
<tr><td rowspan="2">Duşanba</td><td>09:00</td><td>Rust</td></tr>
<tr><td>11:00</td><td>Tarmoq</td></tr>
<tr><td>Seşanba</td><td rowspan="2">14:00</td><td>Grafika</td></tr>
<tr><td>Çorşanba</td><td>Fayl tizimi</td></tr>
</table>
<h2 id="forma">Forma maydonlari</h2>
<fieldset><legend>Anketa</legend>
<p><label for="ism">Ism:</label> <input id="ism" name="ism" placeholder="Ismingiz"> <input type="email" placeholder="nom@pochta.uz"></p>
<p>Jins: <label><input type="radio" name="j" value="e" checked> Erkak</label> <label><input type="radio" name="j" value="a"> Ayol</label></p>
<p>Rang: <input type="color" value="#ff9500"> Ovoz: <input type="range" min="0" max="10" value="7"> <input type="number" placeholder="yosh"></p>
<p>Yuklanish: <progress value="70" max="100"></progress> Daraja: <meter value="0.4"></meter></p>
<p><select><optgroup label="Osiyo"><option>Toshkent</option><option>Seul</option></optgroup><optgroup label="Yevropa"><option>Berlin</option></optgroup></select> <input type="file"></p>
</fieldset>
<h2 id="media">Media</h2>
<video src="/videolar/zamin.avi" width="320" height="120" poster="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='320' height='120'%3E%3Crect width='320' height='120' fill='%2313213a'/%3E%3Ccircle cx='160' cy='60' r='34' fill='%23ff9500'/%3E%3Cpath d='M148 42 L180 60 L148 78 Z' fill='%23ffffff'/%3E%3C/svg%3E" controls>Brauzer videoni qöllamaydi</video>
<audio controls><source src="/musiqa/kuy.mp3" type="audio/mpeg"><source src="zamin://namuna.wav" type="audio/wav">audio yöq</audio>
<iframe src="https://example.com/"></iframe>
<h2 id="iframe">Ichki hujjat (iframe)</h2>
<iframe width="80%" srcdoc="<style>body{background:#fff8e1;color:#4e342e} h3{color:#d84315}</style><h3>srcdoc hujjati</h3><p>Bu matn <b>alohida</b> hujjatda — öz CSS i bilan.</p><ul><li>bir</li><li>ikki</li></ul>"></iframe>
<iframe src="zamin://haqida" width="90%"></iframe>
<h2 id="canvas">Canvas 2D</h2>
<canvas id="kanvas" width="320" height="120">canvas yöq</canvas>
<script>
const kv = document.getElementById('kanvas');
const g = kv.getContext('2d');
g.fillStyle = '#13213a'; g.fillRect(0, 0, 320, 120);
g.strokeStyle = '#64d2ff'; g.lineWidth = 3; g.strokeRect(6, 6, 308, 108);
g.fillStyle = '#ff9500'; g.fillRect(20, 60, 30, 40); g.fillRect(60, 40, 30, 60); g.fillRect(100, 25, 30, 75);
g.beginPath(); g.moveTo(150, 95); g.lineTo(190, 50); g.lineTo(225, 70); g.lineTo(270, 25); g.strokeStyle = '#34c759'; g.lineWidth = 4; g.stroke();
g.fillStyle = 'rgba(255, 214, 38, 0.8)'; g.beginPath(); g.arc(285, 85, 18, 0, Math.PI * 2); g.fill();
g.fillStyle = '#ffffff'; g.font = '16px sans-serif'; g.fillText('Zamin canvas', 150, 112);
</script>
<hr><address>Muallif: Abbosjon Dev · zamin.app</address>
<p><a href="#bosh">↑ Yuqoriga</a></p>
</body></html>"##,
        "zamin://veb" => r##"<title>Töliqroq veb</title>
<style>
body { background: #0f1724; color: #dbe3ee; }
h1 { text-align: center; color: #ffffff; }
.qator { display: flex; gap: 12px; }
.karta { background: #13213a; border: 1px solid #3a7bd5; border-radius: 10px; padding: 10px; }
.karta > h3 { color: #64d2ff; }
.panjara { display: grid; grid-template-columns: repeat(2, 1fr); gap: 10px; }
.yacheyka { background: #1d2a40; border-radius: 8px; padding: 8px; text-align: center; }
table { border: 1px solid #3a4458; }
th { color: #ffd166; }
.yashirin { display: none; }
.faol { color: #2fbf5f; font-weight: bold; }
#natija { color: #ffd166; }
</style>
<h1>Flex, grid, jadval va zamonaviy JS</h1>
<div class="qator">
  <div class="karta"><h3>Flex 1</h3><p>display:flex — ustunlar yonma-yon.</p></div>
  <div class="karta"><h3>Flex 2</h3><p>gap: 12px, teng kenglik.</p></div>
  <div class="karta"><h3>Flex 3</h3><p id="sanoq">querySelectorAll…</p></div>
</div>
<h2>Grid (2 ustun)</h2>
<div class="panjara">
  <div class="yacheyka">A</div><div class="yacheyka">B</div><div class="yacheyka">C</div><div class="yacheyka">D</div>
</div>
<h2>Jadval</h2>
<table>
<tr><th>Til</th><th>Imkoniyat</th><th>Holat</th></tr>
<tr><td>HTML</td><td>formalar, jadval, select</td><td>tayyor</td></tr>
<tr><td>CSS</td><td>flex, grid, quti modeli</td><td>tayyor</td></tr>
<tr><td>JS</td><td>async/await, DOM, localStorage</td><td>tayyor</td></tr>
</table>
<h2>Tanlov va JS</h2>
<p>Shahar: <select id="shahar"><option value="tsh">Toshkent</option><option value="sam" selected>Samarqand</option><option value="bux">Buxoro</option></select>
<button id="kor">Körsat</button> <button id="almash">Yaşir / körsat</button></p>
<p id="tanlov" class="faol">—</p>
<p id="sir" class="yashirin">Bu matn classList.toggle bilan körinadi!</p>
<p><button id="kel">async/await fetch</button> <button id="qosh">Element qöşiş</button></p>
<p id="natija">—</p>
<ul id="royxat"><li>Boşlanğiç element</li></ul>
<p id="xotira">—</p>
<script>
document.getElementById("sanoq").textContent = "Kartalar soni: " + document.querySelectorAll(".karta").length + ", yacheykalar: " + document.querySelectorAll(".yacheyka").length;
document.getElementById("kor").onclick = () => {
  const s = document.getElementById("shahar");
  document.getElementById("tanlov").innerHTML = "Tanlandi: <b>" + s.value + "</b>";
};
document.getElementById("almash").addEventListener("click", () => {
  document.getElementById("sir").classList.toggle("yashirin");
});
async function yukla() {
  const r = await fetch("zamin://malumot.json");
  const d = await r.json();
  return d.tizim + " " + d.versiya + " — " + d.imkoniyatlar.length + " ta imkoniyat";
}
document.getElementById("kel").onclick = async () => {
  document.getElementById("natija").textContent = "Kutilmoqda…";
  const t = await yukla();
  document.getElementById("natija").textContent = "await natijasi: " + t;
};
let n = 0;
document.getElementById("qosh").onclick = () => {
  n++;
  const li = document.createElement("li");
  li.textContent = "Yangi element #" + n;
  document.getElementById("royxat").appendChild(li);
};
const k = Number(localStorage.getItem("tashrif") || "0") + 1;
localStorage.setItem("tashrif", String(k));
document.cookie = "til=uz; path=/";
document.getElementById("xotira").textContent = "localStorage: bu sahifa " + k + "-marta oçildi · cookie: " + document.cookie;
</script>"##,
        "zamin://malumot.json" => r##"{"tizim": "Zamin OS", "versiya": "0.0.44", "til": "Rust", "imkoniyatlar": ["JavaScript", "CSS", "fetch", "Promise", "formalar"], "yadrolar": 4, "ochiq": true}"##,
        "zamin://forma" => r##"<title>Formalar va fetch()</title>
<style>
body { background: #0f1724; color: #dbe3ee; }
h1 { color: #ffffff; text-align: center; }
.karta { max-width: 560px; margin: 14px auto; padding: 14px; border: 2px solid #3a7bd5; border-radius: 12px; background: #13213a; }
.yashil { border: 1px solid #2fbf5f; border-radius: 10px; padding: 10px; background: #0f2a1a; max-width: 560px; margin: 14px auto; }
.izoh { color: #8ea0b6; font-size: 13px; }
#javob { color: #ffd166; font-weight: bold; }
</style>
<h1>Formalar, fetch() va quti modeli</h1>
<div class="karta">
<h3>1. Ro'yxatdan ötiş (GET)</h3>
<form action="zamin://natija" method="get">
<p>Ism: <input name="ism" placeholder="Ismingiz" size="18"></p>
<p>Parol: <input type="password" name="parol" size="12"></p>
<p><input type="checkbox" name="obuna" checked> Yangiliklarga obuna</p>
<p><input type="submit" value="Yuboriş"></p>
</form>
<p class="izoh">Natija sahifasi qiymatlarni <code>location.search</code> va <code>URLSearchParams</code> bilan öqiydi.</p>
</div>
<div class="yashil">
<h3>2. fetch() + JSON.parse</h3>
<p><button id="olish">Maʼlumot olish</button></p>
<p id="javob">—</p>
</div>
<div class="karta">
<h3>3. JS submit hodisasi (preventDefault)</h3>
<form id="hisob">
<p><input id="a" name="a" value="12" size="6"> + <input id="b" name="b" value="30" size="6"> <button>Hisobla</button></p>
</form>
<p id="yigindi" class="izoh">Natija shu yerda.</p>
</div>
<script>
document.getElementById("olish").addEventListener("click", () => {
  document.getElementById("javob").textContent = "Yuklanmoqda…";
  fetch("zamin://malumot.json")
    .then(r => r.json())
    .then(d => {
      document.getElementById("javob").textContent =
        `${d.tizim} ${d.versiya} (${d.til}): ${d.imkoniyatlar.join(", ")} · yadrolar: ${d.yadrolar}`;
    })
    .catch(e => { document.getElementById("javob").textContent = "Xato: " + e; });
});
document.getElementById("hisob").addEventListener("submit", ev => {
  ev.preventDefault();
  const a = Number(document.getElementById("a").value);
  const b = Number(document.getElementById("b").value);
  document.getElementById("yigindi").textContent = `${a} + ${b} = ${a + b}`;
});
</script>"##,
        "zamin://natija" => r##"<title>Forma natijasi</title>
<style>.karta { max-width: 520px; margin: 20px auto; padding: 16px; border: 2px solid #2fbf5f; border-radius: 12px; background: #0f2a1a; }</style>
<div class="karta"><h2>Forma qabul qilindi</h2>
<p id="ism">…</p><p id="parol">…</p><p id="obuna">…</p>
<p>Sörov satri: <code id="qs">…</code></p></div>
<p><a href="zamin://forma">Formaga qaytiş</a></p>
<script>
const p = new URLSearchParams(location.search);
document.getElementById("ism").textContent = "Salom, " + (p.get("ism") || "mehmon") + "!";
document.getElementById("parol").textContent = "Parol uzunligi: " + (p.get("parol") || "").length + " belgi";
document.getElementById("obuna").textContent = p.has("obuna") ? "Obuna: ha" : "Obuna: yöq";
document.getElementById("qs").textContent = location.search;
</script>"##,
        "zamin://joylasuv" => r##"<title>CSS joylaşuv: position va float</title>
<style>
.karta{position:relative;background:#e8eefc;color:#1a2233;padding:12px;border:1px solid #9bb0e0;border-radius:8px}
.nishon{position:absolute;top:8px;right:8px;background:#d93025;color:#fff;padding:2px 8px;border-radius:10px}
.chap{float:left;width:140px;background:#fde7c4;color:#3a2a10;padding:8px;margin:0 8px 0 0}
.ong{float:right;width:120px;background:#d6f5dd;color:#103a1a;padding:8px}
.siljish{position:relative;left:24px;top:6px;color:#1e6fd9}
</style>
<h1>position va float</h1>
<div class="karta"><h3>Karta (position: relative)</h3><p>Öng yuqori burçakdagi nişon — position: absolute; top/right: 8px.</p><span class="nishon">Yangi</span></div>
<p class="siljish">Bu paragraf position: relative bilan 24px öngga va 6px pastga siljitilgan.</p>
<div class="chap"><b>float: left</b><p>Çap ustun</p></div>
<div class="ong"><b>float: right</b><p>Öng ustun</p></div>
<p>Bu matn ikki float element orasidan oqadi. Zamin Brauzer endi CSS position (relative, absolute, fixed) va float (left, right) xossalarini, shuningdek clear xossasini tuşunadi. Matn float lar yonida toraygan sohada joylaşadi.</p>
<p style="clear:both;background:#eee;color:#222;padding:6px">clear: both — bu blok float lar ostidan boşlanadi.</p>
"##,
        "zamin://matn" => r##"<title>Matn tekislaşi va dir=rtl</title>
<style>
.q{background:#eef2f8;color:#1a2233;padding:8px;border-radius:6px}
.j{text-align:justify}
.e{text-align:end}
</style>
<h1>text-align va dir</h1>
<p class="q" style="text-align:left">text-align: left — çapga tekislangan matn.</p>
<p class="q" style="text-align:center">text-align: center — markazda.</p>
<p class="q" style="text-align:right">text-align: right — öngga tekislangan matn.</p>
<p class="q j">text-align: justify — bu paragrafdagi sözlar orasidagi bo'şliqlar kengaytiriladi, şunda har bir qator (oxirgisidan taşqari) ikkala çetga ham teng taqaladi. Zamin Brauzer buni noldan hisoblaydi.</p>
<h2>dir="rtl"</h2>
<div dir="rtl">
<p class="q">dir="rtl" — matn öngdan boşlanadi (text-align: start).</p>
<p class="q e">text-align: end — rtl da çapga.</p>
<ul><li>Birinçi band</li><li>Ikkinçi band</li></ul>
<blockquote>Iqtibos çizig'i öng tomonda.</blockquote>
<div style="display:flex;gap:8px"><p class="q">1</p><p class="q">2</p><p class="q">3</p></div>
</div>
<h2>height, line-height va text-transform</h2>
<style>.m{margin:6px 0}</style>
<div style="min-height:90px;background:#dfe9fb;color:#1a2233;padding:6px;border-radius:6px">min-height: 90px — qisqa kontent, quti kamida 90px.</div>
<div style="min-height:60px"></div>
<p class="q">Yuqorida — böş div (min-height: 60px): bu paragraf pastga surildi.</p>
<div style="height:30px;background:#fde7c8;color:#1a2233">height: 30px — keyingi blok 30px dan keyin boşlanadi,<br>uzun kontent esa taşib çiqadi (bu qator qutidan taşqarida).</div>
<div style="height:24px"></div>
<p class="q m" style="line-height:1">line-height: 1 — zich qatorlar. Zamin Brauzer qator balandligini noldan hisoblaydi, şuning uçun bu paragraf ikki-uç qatorga bölinadi va qatorlar bir-biriga yaqin turadi.</p>
<p class="q m" style="line-height:2">line-height: 2 — keng qatorlar. Zamin Brauzer qator balandligini noldan hisoblaydi, şuning uçun bu paragraf ikki-uç qatorga bölinadi va qatorlar orasi ikki baravar.</p>
<p class="q m" style="text-transform:uppercase">uppercase: şahar öy, ğalla, çiroq, oʻzbek — шаҳар ўзбек</p>
<p class="q m" style="text-transform:lowercase">LOWERCASE: ŞAHAR ÖY, ĞALLA, ÇIROQ — ШАҲАР ЎЗБЕК</p>
<p class="q m" style="text-transform:capitalize">capitalize: oʻzbek tili, gʻaroyib çiroq, maʼno</p>
<h2>border-radius: çegara, soya, gradient</h2>
<style>
.b{background:#eef2f8;color:#1a2233;padding:10px;border-radius:10px;border:2px solid #3a7bd5;margin:8px 0}
.t{background:#ffffff;color:#1a2233;padding:10px;border-radius:12px;box-shadow:0 4px 12px rgba(0,0,0,.35);margin:14px 0}
.gr{background:linear-gradient(135deg,#4f8cff,#1e3a8a);color:#ffffff;padding:10px;border-radius:14px;margin:8px 0}
.gb{background:linear-gradient(to right,#ff5f6d,#ffc371);color:#1a2233;padding:10px;border-radius:8px;border:3px solid #1e3a8a;margin:8px 0}
.ota{background:#1e3a8a;color:#ffffff;padding:12px;border-radius:16px;margin:8px 0}
.bola{background:#dfe9fb;color:#1a2233;padding:8px;border-radius:8px;margin:6px 0}
.ic{background:#fde7c8;color:#1a2233;padding:6px;border-radius:6px;border:1px solid #b06a00}
</style>
<div class="b">border: 2px solid — yumaloq çegara (border-radius: 10px).</div>
<div class="t">box-shadow: 0 4px 12px — soya ostidagi yumaloq quti.</div>
<div class="gr">linear-gradient(135deg) — gradient fonli yumaloq quti.</div>
<div class="gb">gradient + border: 3px solid — çegarali gradient quti.</div>
<div class="ota">Ota blok (radius 16px, töq fon) — bola bloklar uning foni, padding'i içida.
<div class="bola" style="max-width:70%">Bola blok (radius 8px) ota fon ustida.</div>
<div class="bola" style="border:2px solid #3a7bd5">Bola blok çegara bilan.
<div class="ic">Nevara blok — 3-daraja içma-içlik.</div>
</div>
</div>
<div style="display:flex;gap:10px"><div class="b">flex 1</div><div class="t">flex 2</div><div class="gr">flex 3</div></div>
<div dir="rtl" style="display:flex;gap:10px"><div class="ic">rtl 1</div><div class="gb">rtl 2</div><div class="bola">rtl 3</div></div>
<div class="b" style="border-width:4px;border-radius:20px">border: 4px, radius 20px.</div>
<div class="b" style="border-width:1px;border-radius:3px">border: 1px, radius 3px.</div>
<h2>Har burçak alohida, foiz va katta radius</h2>
<style>
.rr{background:#dfe9fb;color:#1a2233;padding:10px;margin:8px 0}
.av{width:64px;height:64px;padding:0;border-radius:50%;background:#3a7bd5}
.tq{background:#1a2233;color:#e6e9ef;padding:12px;margin:8px 0}
</style>
<div class="rr" style="border-radius:10px 0 20px 5px;border:2px solid #3a7bd5">border-radius: 10px 0 20px 5px — 4 qiymat, çegara 2px.</div>
<div class="rr" style="border-radius:30px 6px 0">border-radius: 30px 6px 0 — 3 qiymat (pastki öng burçak töğri).</div>
<div class="rr" style="border-top-left-radius:24px;border-bottom-right-radius:24px">border-top-left / bottom-right-radius: 24px, qolganlari 0.</div>
<div style="display:flex;gap:16px"><div class="av"></div><div class="av" style="height:58px;border:3px solid #1e3a8a;background:#fde7c8"></div><div class="av" style="border-radius:50% 0 50% 50%"></div></div>
<div class="rr" style="border:10px solid #3a7bd5;border-radius:80px;padding:26px 40px">border: 10px, radius 80px — qalin çegara va katta radius.</div>
<div class="tq" style="border-radius:0 40px 0 40px">Qorong'i fon: border-radius 0 40px 0 40px.</div>
<div class="rr" style="border-radius:999px;padding:12px 24px">border-radius: 999px — "tabletka" (yiğindi oşdi → kiçraytirildi).</div>
"##,
        "zamin://bezak" => r##"<title>CSS bezak: gradient va soya</title>
<style>
body{background:#f3f5f9;color:#1a2233}
.k{padding:14px;border-radius:14px;color:#ffffff;box-shadow:0 6px 16px rgba(0,0,0,.30)}
.v{background:linear-gradient(to bottom,#4f8cff,#1e3a8a)}
.g{background:linear-gradient(to right,#ff5f6d,#ffc371)}
.d{background-image:linear-gradient(45deg,#11998e,#38ef7d 60%,#d4fc79)}
.u{background:linear-gradient(90deg,#8e2de2,#4a00e0,#00c6ff);border-radius:4px;margin:20px 0}
.s{background:#ffffff;color:#1a2233;border-radius:10px;box-shadow:4px 4px 0 #1e3a8a}
.y{background:#ffffff;color:#1a2233;border-radius:18px;box-shadow:0 0 20px 2px rgba(79,140,255,.6)}
.x{background:linear-gradient(#ff0000;color:#1a2233;box-shadow:bad}
</style>
<h1>Gradient va box-shadow</h1>
<p>linear-gradient (to bottom / to right / burçak), border-radius va box-shadow — noldan çiziladi.</p>
<div style="display:flex;gap:14px">
<div class="k v"><b>to bottom</b><p>Vertikal gradient</p></div>
<div class="k g"><b>to right</b><p>Gorizontal gradient</p></div>
<div class="k d"><b>45deg</b><p>Uç töxtaş, diagonal</p></div>
</div>
<div class="k u"><b>90deg, 3 rang</b> — kenglik böyiça binafşadan havoranggaça.</div>
<h2>box-shadow</h2>
<div style="display:flex;gap:18px">
<div class="s"><b>Qattiq soya</b><p>4px 4px 0</p></div>
<div class="y"><b>Yorug'lik</b><p>0 0 20px 2px</p></div>
<div class="x"><b>Yaroqsiz CSS</b><p>e'tiborsiz qoldirildi</p></div>
</div>
<h2>Har burçak alohida radius</h2>
<style>
.r4{background:#ffffff;color:#1a2233;padding:12px}
.ava{width:72px;height:72px;padding:0;border-radius:50%}
</style>
<div style="display:flex;gap:16px">
<div class="r4" style="border-radius:24px 0 24px 0;box-shadow:0 4px 12px rgba(0,0,0,.30)"><b>24px 0 24px 0</b><p>soya bilan</p></div>
<div class="k v" style="border-radius:40px 8px"><b>40px 8px</b><p>gradient, 2 qiymat</p></div>
<div class="r4" style="border:8px solid #1e3a8a;border-radius:70px 70px 12px 12px"><b>8px çegara</b><p>radius 70px</p></div>
<div style="background:#1a2233;color:#e6e9ef;padding:12px;border-radius:0 32px"><b>Qorong'i</b><p>0 32px</p></div>
</div>
<div style="display:flex;gap:18px;margin:18px 0">
<div class="ava" style="background:#3a7bd5"></div>
<div class="ava" style="background:linear-gradient(135deg,#ff5f6d,#ffc371)"></div>
<div class="ava" style="height:64px;background:#ffffff;border:4px solid #3a7bd5;box-shadow:0 0 12px rgba(0,0,0,.25)"></div>
<div class="ava" style="background:#1e3a8a;border-radius:50% 50% 0 50%"></div>
</div>
"##,
        "zamin://inline" => r##"<title>CSS inline-block va visibility</title>
<style>
body{background:#f3f5f9;color:#1a2233}
.nav{background:#ffffff;border:1px solid #c7ccd6;border-radius:10px;padding:8px}
.btn{display:inline-block;width:150px;padding:8px 12px;background:#3a7bd5;color:#ffffff;border-radius:10px;text-align:center}
.nis{display:inline-block;padding:2px 8px;background:#fde7c8;color:#b06a00;border-radius:8px}
.mid{vertical-align:middle}
.kat{display:inline-block;width:110px;height:60px;background:#1e3a8a;color:#ffffff;border-radius:8px;padding:6px}
.yoq{visibility:hidden}
</style>
<h2>Uç inline-block tugma bir qatorda</h2>
<p>Har biri width: 150px, padding, fon va border-radius bilan; oyna torayganda keyingi qatorga ötadi.</p>
<div class="nav"><a class="btn" href="zamin://bosh">Bosh sahifa</a> <a class="btn" href="zamin://veb">Veb sinov</a> <span class="btn mid">Yaşirin: <span class="yoq">SIR</span> joyi bor</span></div>
<h2>Nişonlar (mazmunga teng kenglik)</h2>
<p>Holat: <span class="nis">yangi</span> <span class="nis">beta</span> <span class="nis">Zamin OS</span></p>
<h2>vertical-align</h2>
<div><span class="kat">baseline</span> <span class="kat mid" style="height:30px">middle</span> <span class="kat" style="vertical-align:top;height:24px">top</span> <span class="kat" style="vertical-align:bottom;height:24px">bottom</span></div>
<h2>visibility: hidden va display: none</h2>
<p>A <span class="yoq">[yaşirin, joyi saqlanadi]</span> B — oraliq bo'ş qoldi.</p>
<p>A <span style="display:none">[olib taşlangan]</span> B — oraliq yöq.</p>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://qatlam" => r##"<title>CSS z-index, box-sizing va ro'yxat belgilari</title>
<style>
body{background:#f3f5f9;color:#1a2233}
.sahna{position:relative;height:150px;background:#ffffff;border:1px solid #c7ccd6;border-radius:10px;padding:10px;margin-bottom:14px}
.k{position:absolute;width:190px;padding:10px;border-radius:12px;color:#ffffff;box-sizing:border-box}
.qizil{top:40px;left:20px;z-index:3;background:#d6455d}
.yasil{top:66px;left:190px;z-index:2;background:#2f9e62}
.kok{top:92px;left:360px;z-index:1;background:#3a7bd5}
.orqa{top:-8px;left:360px;width:330px;z-index:-1;background:#dfe4ee;color:#55607a;padding:22px 10px}
.q{width:260px;padding:14px;border:4px solid #1e3a8a;background:#dbe7ff;border-radius:8px;margin-bottom:8px}
.bb{box-sizing:border-box}
.ust{display:inline-block;vertical-align:top;width:220px}
</style>
<h2>z-index: ustma-ust kartalar</h2>
<p>Hujjatda tartib: qizil, yaşil, kök, kulrang. z-index: 3, 2, 1, −1 — qizil eng ustda, kulrang oqim ostida.</p>
<div class="sahna"><p>Sahna — position: relative (langar). Kartalar uning çap yuqori burçagiga nisbatan joylaşgan.</p><div class="k qizil">z-index: 3 — eng ustda</div><div class="k yasil">z-index: 2</div><div class="k kok">z-index: 1</div></div>
<div style="position:relative"><p>Bu oddiy oqim matni (z-index: auto) — kulrang karta (z-index: −1) uning ostida çizilgan, matn ustida qoladi.</p><div class="k orqa">z-index: −1 (oqim ostida)</div></div>
<h2>box-sizing</h2>
<div class="q">content-box: width 260px + padding 14px + çegara 4px → 296px</div>
<div class="q bb">border-box: taşqi en aynan 260px (padding içkariga)</div>
<h2>list-style-type</h2>
<div><div class="ust"><ul style="list-style-type:square"><li>square</li><li>kvadrat</li></ul><ul style="list-style-type:circle"><li>circle</li><li>aylana</li></ul><ul style="list-style:none"><li>none — belgisiz</li><li>ikkinçi</li></ul></div>
<div class="ust"><ol style="list-style-type:upper-roman"><li>upper-roman</li><li>ikkinçi</li><li>uçinçi</li></ol><ol start="4" style="list-style-type:lower-alpha"><li>lower-alpha, start=4</li><li>keyingi</li></ol></div>
<div class="ust"><ol start="9"><li>decimal, start=9</li><li>önta</li></ol><ul style="list-style-type:decimal"><li>ul + decimal</li><li>ikki</li></ul></div></div>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://psevdo" => r##"<title>CSS ::before, ::after va letter-spacing</title>
<style>
body{background:#f3f5f9;color:#1a2233}
h2.r::before{content:attr(data-n) ". ";color:#3a7bd5}
a.tashqi::after{content:" ↗";color:#8a94a6}
.izoh::before{content:"Eslatma: ";font-weight:bold;color:#b06a00}
.izoh{background:#fff4e0;border:1px solid #f0c890;border-radius:8px;padding:8px}
.iq::before{content:open-quote;color:#d6455d}
.iq::after{content:close-quote;color:#d6455d}
.qadam li::before{content:"✓ ";color:#2f9e62;font-weight:bold}
.qadam{list-style:none}
.ajrat::after{content:"";display:block;height:4px;background:#3a7bd5;border-radius:2px}
.keng{letter-spacing:6px;text-transform:uppercase;color:#55607a}
.tor{letter-spacing:-1px}
.blok::after{content:"— ::after blok (display: block) —";display:block;background:#e2e6ee;color:#55607a;padding:6px;border-radius:6px}
</style>
<h2 class="r" data-n="1">Sarlavha raqami — attr(data-n)</h2>
<p>Taşqi havola belgisi: <a class="tasqi tashqi" href="zamin://bosh">Bosh sahifa</a> va <a class="tashqi" href="zamin://haqida">Brauzer haqida</a>.</p>
<p class="izoh">psevdo-element matni qalin va rangli, elementning birinçi bolasi.</p>
<p>Iqtibos: <span class="iq">Zamin — noldan yozilgan tizim</span> (open-quote / close-quote).</p>
<h2 class="r" data-n="2">Belgili ro'yxat</h2>
<ul class="qadam"><li>Yadro</li><li>Brauzer</li><li>Terminal</li></ul>
<div class="ajrat">Bezak çiziği — böş content + display: block + height</div>
<h2 class="r" data-n="3">letter-spacing</h2>
<p class="keng">harflar orasi 6px</p>
<p class="tor">Manfiy oraliq: −1px bilan zihroq matn</p>
<div class="blok">Asosiy mazmun</div>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://overflow" => r##"<title>CSS overflow, white-space va opacity</title>
<style>
body{background:#f3f5f9;color:#1a2233}
.q{background:#ffffff;border:1px solid #c7ccd6;border-radius:10px;padding:10px}
.cut{height:70px;overflow:hidden}
.nw{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;width:320px}
.pre{white-space:pre;background:#e8eefc;padding:8px;border-radius:6px}
.o{background:#1e3a8a;color:#ffffff;padding:10px;border-radius:8px}
</style>
<h2>overflow: hidden (height: 70px)</h2>
<div class="q cut"><p>Birinçi qator — körinadi.</p><p>Ikkinçi qator — körinadi.</p><p>Üçinçi qator — qisman.</p><p>Törtinçi qator — qirqildi.</p><p>Beşinçi qator — qirqildi.</p></div>
<h2>white-space: nowrap + text-overflow: ellipsis</h2>
<div style="display:flex;gap:12px">
<div class="q nw">Zamin OS brauzeri bu uzun qatorni o'ramaydi va oxirini uç nuqta bilan qisqartiradi</div>
<div class="q" style="white-space:nowrap;overflow:hidden;width:320px">Ellipsis yöq: matn şunçaki quti çetida qirqiladi, davomi körinmaydi</div>
</div>
<h2>white-space: pre / pre-line</h2>
<div style="display:flex;gap:12px">
<div class="pre">funksiya  salom() {
    qayt  "Zamin";
}</div>
<div style="white-space:pre-line">pre-line:   bo'şliqlar    yig'iladi,
lekin yangi qatorlar saqlanadi.</div>
</div>
<h2>opacity</h2>
<div style="display:flex;gap:12px">
<div class="o">opacity: 1</div>
<div class="o" style="opacity:0.6">opacity: 0.6</div>
<div class="o" style="opacity:0.3">opacity: 0.3</div>
</div>
"##,
        "zamin://ozgaruvchi" => r##"<title>CSS özgaruvçilar: var() va calc()</title>
<style>
:root{--accent:#2563eb;--accent2:#16a34a;--ink:#1a2233;--bg:#eef2f8;--card:#ffffff;--r:12px;--gap:20px;--pad:calc(var(--gap) - 6px)}
body{background:var(--bg);color:var(--ink)}
h1{color:var(--accent)}
.btn{background:var(--accent);color:#ffffff;padding:var(--pad);border-radius:var(--r);font-weight:bold}
.btn.ikki{--accent:var(--accent2)}
.btn.qizil{--accent:#dc2626}
.btn.zaxira{background:var(--yoq, #7c3aed)}
.ustunlar{display:flex;gap:var(--gap)}
.karta{width:calc(50% - 20px);background:var(--card);border:2px solid var(--accent);border-radius:var(--r);padding:var(--pad)}
.karta h3{color:var(--accent)}
.toq{--accent:#ea580c;--card:#fff7ed}
.tor{max-width:calc(100% - 4em);margin-top:calc(var(--gap) / 2);background:var(--card);border-radius:calc(var(--r) * 2);padding:calc(1em + 4px)}
.sikl{--a:var(--b);--b:var(--a);color:var(--a, #0891b2)}
.xato{width:calc(50% - );color:var(--yoq)}
</style>
<h1>CSS özgaruvçilar va calc()</h1>
<p><code>:root</code> da e'lon qilingan <code>--accent</code>, <code>--r</code>, <code>--gap</code> — barça tugma va kartalarga meros bo'ladi.</p>
<div style="display:flex;gap:12px">
<div class="btn">--accent</div>
<div class="btn ikki">qayta belgilangan</div>
<div class="btn qizil">--accent: qizil</div>
<div class="btn zaxira">var(--yoq, zaxira)</div>
</div>
<h2>width: calc(50% - 20px) — ikki ustun</h2>
<div class="ustunlar">
<div class="karta"><h3>Birinçi ustun</h3><p>Çegara va sarlavha rangi — var(--accent).</p></div>
<div class="karta toq"><h3>Ikkinçi ustun</h3><p>Bu karta --accent va --card ni öziga qayta belgilaydi.</p></div>
</div>
<div class="tor"><b>max-width: calc(100% - 4em)</b>, padding: calc(1em + 4px), border-radius: calc(var(--r) * 2).</div>
<p class="sikl">Sikl (--a va --b) — panic yöq, zaxira rang işlatildi.</p>
<p class="xato">Noto'g'ri calc() va zaxirasiz var() — xossa e'tiborsiz qoldirildi.</p>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://tanlagich" => r##"<title>CSS tanlagiçlar: birikmalar, atributlar, :nth-child</title>
<style>
body{background:#f4f6fb;color:#1a2233}
h1{color:#2563eb}
h2{color:#334155}
.zebra{border:1px solid #cbd5e1;border-radius:10px}
.zebra td{padding:4px}
.zebra tr:nth-child(odd) td{background:#e0e7ff}
.zebra tr:nth-child(even) td{background:#ffffff}
.zebra tr:first-child td{background:#1e3a8a;color:#ffffff;font-weight:bold}
.qator li + li{border-top:1px solid #94a3b8}
.qator > li{padding:4px}
.qator > li:last-child{color:#16a34a;font-weight:bold}
.qator ul li{color:#9333ea}
h2 ~ p.izoh{color:#64748b}
h2 + p.izoh{color:#b45309}
.forma input[type=password]{background:#fff1f2;border:2px solid #e11d48;color:#9f1239}
.forma input[type="text" i]{background:#ecfeff;border:2px solid #0891b2}
a[href^="https"]{color:#059669}
a[href$=".pdf"]{color:#dc2626}
.kartalar{display:flex;gap:12px}
.karta{background:#ffffff;border:2px solid #2563eb;border-radius:12px;padding:12px}
.karta:not(.faol){background:#f1f5f9;border:2px solid #cbd5e1;color:#64748b}
.karta.faol{background:#dbeafe}
.xato:hover:focus, li:nth-child(2n+), a[ { color:#ff0000 }
.xato::before, :not(p > a), [=x] { color:#ff0000 }
</style>
<h1>CSS tanlagiçlar</h1>
<p>Birikmalar <code>&gt;</code>, <code>+</code>, <code>~</code>; atribut tanlagiçlari; <code>:first-child</code>, <code>:last-child</code>, <code>:nth-child(an+b)</code>, <code>:not()</code>.</p>
<h2>tr:nth-child(odd) — zebra jadval</h2>
<p class="izoh">h2 + p — darhol keyingi xatboşi (jigarrang).</p>
<p class="izoh">h2 ~ p — keyingi barça xatboşilar (kulrang).</p>
<table class="zebra">
<tr><td>Sarlavha (:first-child)</td><td>Qiymat</td></tr>
<tr><td>Ikkinçi (even)</td><td>2</td></tr>
<tr><td>Uçinçi (odd)</td><td>3</td></tr>
<tr><td>Törtinçi (even)</td><td>4</td></tr>
</table>
<h2>li + li — ajratgiç çiziq</h2>
<ul class="qator">
<li>Birinçi band (çiziqsiz)</li>
<li>Ikkinçi band<ul><li>Ichma-ich band (ul li)</li></ul></li>
<li>Uçinçi band</li>
<li>Oxirgi band (:last-child)</li>
</ul>
<h2>input[type=password] — atribut tanlagiçi</h2>
<div class="forma"><p>Login: <input type="TEXT" placeholder="foydalanuvçi"> Parol: <input type="password" value="maxfiy"></p></div>
<p><a href="https://zamin.app">https:// havola (yaşil)</a> · <a href="zamin://haqida">ichki havola</a> · <a href="hujjat.pdf">.pdf havola (qizil)</a></p>
<h2>.karta:not(.faol)</h2>
<div class="kartalar">
<div class="karta">Oddiy karta (:not(.faol) — xira)</div>
<div class="karta faol">Faol karta</div>
<div class="karta">Yana oddiy karta</div>
</div>
<p>Noto'g'ri tanlagiçli qoidalar (qizil rang) taşlandi — sahifaning qolgan qismi bezakli.</p>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://bosh" => r##"<title>Bosh sahifa</title>
<style>
.hero{background:#1e3a8a;color:#ffffff;text-align:center}
.tip{color:#9fb0c3}
.ok{color:#34c759;font-weight:bold}
</style>
<div class="hero"><h1>Zamin Brauzer</h1><p>HTML · CSS · JavaScript · HTTP/HTTPS — hammasi noldan</p></div>
<p>Bu brauzer sahifalarni <b>fonda</b> yuklaydi (ekran qotmaydi), <b>CSS</b> uslublarini qöllaydi,
<b>JavaScript</b>ni öz interpretatorimizda bajaradi va <b>rasmlarni</b> körsatadi.</p>
<p id="vaqt" class="ok">Soat: …</p>
<p><button id="tugma">Bosing: 0</button></p>
<h2>Tez havolalar</h2>
<ul>
<li><a href="zamin://sinov">JavaScript va CSS sinovi</a></li>
<li><a href="zamin://js2">JavaScript ES6+ sinovi: class, destrukturlaş, RegExp, Map/Set</a></li>
<li><a href="~/Hujjatlar/zamin.html">Zamin OS qöllanmasi</a> — mahalliy HTML fayl</li>
<li><a href="zamin://forma">Formalar va fetch() sinovi</a></li>
<li><a href="zamin://veb">Flex, grid, jadval, async/await sinovi</a></li>
<li><a href="zamin://html">Barça HTML elementlari sinovi</a></li>
<li><a href="zamin://html2">HTML bardoşi: yopilmagan teglar, ruby, dialog, xmp, frameset</a></li>
<li><a href="zamin://css3">CSS3: transform, animation, transition, flex-wrap, aspect-ratio, object-fit</a></li>
<li><a href="zamin://css4">CSS: filter, :is/:where, border-left, outline, order, auto-fill grid</a></li>
<li><a href="zamin://css5">CSS: padding/margin, background-image, dashed, counter(), grid span, :has(), :focus-within</a></li>
<li><a href="zamin://css6">CSS yakuniy: rang funksiyalari, gradientlar, ustunlar, line-clamp, matn bezaklari, outline, backdrop-filter, blend, skew</a></li>
<li><a href="zamin://joylasuv">CSS position va float sinovi</a></li>
<li><a href="zamin://ramka">iframe: ichki hujjatlar sinovi</a></li>
<li><a href="zamin://matn">text-align, dir=rtl, height, line-height va text-transform sinovi</a></li>
<li><a href="zamin://bezak">CSS gradient va box-shadow sinovi</a></li>
<li><a href="zamin://inline">CSS display: inline-block va visibility: hidden sinovi</a></li>
<li><a href="zamin://overflow">CSS overflow, white-space, ellipsis va opacity sinovi</a></li>
<li><a href="zamin://ozgaruvchi">CSS özgaruvçilar var(--x) va calc() sinovi</a></li>
<li><a href="zamin://tanlagich">CSS tanlagiçlar: &gt; + ~, [atribut], :nth-child, :not() sinovi</a></li>
<li><a href="zamin://qatlam">CSS z-index, box-sizing va list-style-type sinovi</a></li>
<li><a href="zamin://psevdo">CSS ::before / ::after va letter-spacing sinovi</a></li>
<li><a href="zamin://tarix">Tarix</a> — körilgan sahifalar</li>
<li><a href="zamin://haqida">Brauzer haqida</a></li>
<li><a href="https://example.com/">example.com</a> (HTTPS, haqiqiy internet)</li>
</ul>
<p class="tip">Klaviatura: strelkalar, PgUp/PgDn, Space — aylantiriş; Backspace — orqaga; F5 — yangilaş; F12 — JS konsoli.</p>
<script>
let n = 0;
const t = document.getElementById("tugma");
t.addEventListener("click", function () {
  n++;
  t.textContent = "Bosing: " + n;
  if (n % 5 == 0) { t.style.color = "#ff9f0a"; }
});
function soat() {
  const d = new Date();
  const p = x => String(x).padStart(2, "0");
  document.getElementById("vaqt").textContent = `Soat: ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}
soat();
setInterval(soat, 1000);
console.log("Bosh sahifa tayyor");
</script>"##,
        "zamin://sinov" => r##"<title>JS va CSS sinovi</title>
<style>
body{background:#f5f5f7;color:#1d1d1f}
h1{color:#0a58ca}
.karta{background:#ffffff}
.qizil{color:#d70015}
#natija{font-size:20px;font-weight:bold;color:#248a3d}
.markaz{text-align:center}
.yashirin{display:none}
</style>
<h1>JavaScript va CSS sinovi</h1>
<p class="karta">Bu sahifa <b>och fon</b> (CSS <code>body{background}</code>) bilan. <span class="qizil">Qizil matn</span> — klass orqali.</p>
<p class="yashirin">Bu xatboşi körinmasligi kerak (display:none).</p>
<p class="markaz">Markazlaşgan matn (text-align:center)</p>
<h2>Fibonaçi (JS)</h2>
<p id="fib">…</p>
<h2>Massiv amallari</h2>
<p id="arr">…</p>
<h2>Hisoblagiç</h2>
<p id="natija">0</p>
<p><button onclick="qosh(1)">+1</button> <button onclick="qosh(10)">+10</button> <button onclick="nol()">Nol</button></p>
<h2>document.write</h2>
<script>
function fib(n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
let s = [];
for (let i = 0; i < 15; i++) s.push(fib(i));
document.getElementById("fib").textContent = s.join(", ");
const a = [5, 3, 8, 1, 9, 2];
const sorted = [...a].sort((x, y) => x - y);
document.getElementById("arr").textContent =
  "Saralangan: " + a.sort((x, y) => x - y).join(" ") + " · yiğindi: " + a.reduce((p, x) => p + x, 0) +
  " · juftlari: " + a.filter(x => x % 2 == 0).join(",") + " · max: " + Math.max(...a);
let jami = 0;
function qosh(k) { jami += k; document.getElementById("natija").textContent = jami; }
function nol() { jami = 0; document.getElementById("natija").textContent = "0"; }
document.write("<p>Bu qator <b>document.write</b> bilan qöşildi. Sana: " + new Date().toLocaleDateString() + "</p>");
console.log("Sinov sahifasi:", s.length, "ta Fibonaçi soni");
</script>
<p><a href="zamin://bosh">Bosh sahifa</a></p>"##,
        "zamin://css3" => r##"<title>CSS3: transform, animation, transition</title>
<style>
body{background:#f5f5f7;color:#1d1d1f}
h1{color:#0a58ca;text-shadow:2px 2px #b8c7e0}
.izoh{color:#6e6e73;font-size:14px}
.yopish{position:sticky;top:0;background:#1d1d1f;color:#ffffff;padding:6px 10px;z-index:5}
.qator{display:flex;gap:24px;align-items:center;padding:8px 0}
.k{background:#0a58ca;color:#ffffff;padding:10px;border-radius:8px;width:110px}
.sur{transform:translate(12px,8px)}
.kat{transform:scale(1.2);background:#34c759}
.bur{transform:rotate(12deg);background:#ff9f0a}
.wrap{display:flex;flex-wrap:wrap;gap:10px;background:#e4e7ec;padding:10px;border-radius:8px}
.wrap div{width:230px;background:#ffffff;border:1px solid #c7ccd6;padding:8px;border-radius:6px}
.mark{display:flex;align-items:center;gap:12px;background:#e8f0fe;padding:8px;border-radius:8px}
.baland{height:90px;background:#5e5ce6;width:80px;color:#ffffff;padding:6px}
.nisbat{aspect-ratio:16/9;width:240px;background:linear-gradient(90deg,#0a58ca,#64d2ff);color:#ffffff;padding:8px;border-radius:8px}
.rasm{display:flex;gap:16px}
.rasm img{width:100px;height:100px;border:1px solid #888888;background:#ffffff}
.puls{animation:puls 2s ease-in-out infinite;background:#ff375f;color:#ffffff;padding:10px;width:220px;border-radius:10px}
@keyframes puls{0%{opacity:1}50%{opacity:.25}100%{opacity:1}}
.yur{animation:yur 3s linear infinite alternate;background:#5e5ce6;color:#ffffff;padding:10px;width:160px;border-radius:10px}
@keyframes yur{from{transform:translateX(0)}to{transform:translateX(260px)}}
.aylan{width:48px;height:48px;background:#30d158;animation:aylan 1.6s linear infinite;margin:12px}
@keyframes aylan{to{transform:rotate(360deg)}}
.rang{animation:rang 4s infinite;padding:10px;color:#ffffff;width:240px;border-radius:10px;background:#ff3b30}
@keyframes rang{0%{background:#ff3b30}33%{background:#ff9f0a}66%{background:#34c759}100%{background:#ff3b30}}
.tugma{transition:transform .3s ease,background-color .3s;background:#0a58ca;color:#ffffff;padding:10px 16px;border-radius:8px;width:200px}
.tugma:hover{transform:scale(1.12);background:#ff9f0a}
@supports (display:grid){.qollab{color:#1f8f3a;font-weight:bold}}
@font-face{font-family:Bezak;src:url(bezak.woff2)}
</style>
<div class="yopish">position: sticky — sahifa aylantirilganda tepada qoladi</div>
<h1>CSS3: effektlar va joylaşuv</h1>
<p class="izoh">transform, @keyframes animatsiyalari, transition, flex-wrap, align-items, aspect-ratio, object-fit, text-shadow, @supports.</p>
<p class="qollab">@supports (display: grid) — şart bajarildi, bu qator yaşil va qalin.</p>
<h2>transform</h2>
<div class="qator"><div class="k">Oddiy</div><div class="k sur">translate</div><div class="k kat">scale(1.2)</div><div class="k bur">rotate(12°)</div></div>
<h2>@keyframes animatsiyalari</h2>
<div class="puls">opacity: miltillaş (puls)</div>
<p></p>
<div class="yur">translateX: yuriş</div>
<div class="aylan"></div>
<div class="rang">background: rang almaşişi</div>
<h2>transition (siçqonçani olib boring)</h2>
<div class="tugma">Ustiga olib boring</div>
<h2>flex-wrap: wrap</h2>
<div class="wrap"><div>Birinçi</div><div>Ikkinçi</div><div>Uçinçi</div><div>Törtinçi</div><div>Beşinçi</div><div>Oltinçi</div></div>
<h2>align-items: center</h2>
<div class="mark"><div class="baland">Baland</div><div>Örtada tekislangan matn</div></div>
<h2>aspect-ratio va object-fit</h2>
<div class="nisbat">aspect-ratio: 16 / 9</div>
<div class="rasm">
<img style="object-fit:fill" alt="fill" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='80' height='40' viewBox='0 0 80 40'%3E%3Crect width='80' height='40' fill='%230a58ca'/%3E%3Ccircle cx='40' cy='20' r='16' fill='%23ffcc00'/%3E%3C/svg%3E">
<img style="object-fit:contain" alt="contain" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='80' height='40' viewBox='0 0 80 40'%3E%3Crect width='80' height='40' fill='%230a58ca'/%3E%3Ccircle cx='40' cy='20' r='16' fill='%23ffcc00'/%3E%3C/svg%3E">
<img style="object-fit:cover" alt="cover" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='80' height='40' viewBox='0 0 80 40'%3E%3Crect width='80' height='40' fill='%230a58ca'/%3E%3Ccircle cx='40' cy='20' r='16' fill='%23ffcc00'/%3E%3C/svg%3E">
</div>
<p class="izoh">Çapdan: fill (çözilgan), contain (butun rasm), cover (qirqilgan).</p>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://css4" => r##"<title>CSS: filter, selektorlar, çegaralar</title>
<style>
body{background:#f5f5f7;color:#1d1d1f}
h1{color:#0a58ca}
.izoh{color:#6e6e73;font-size:14px}
.filtr{display:flex;gap:14px}
.filtr img{width:90px;height:60px}
.qator{display:flex;gap:12px;align-items:center}
.k{width:110px;padding:8px;border-radius:8px;background:#0a58ca;color:#ffffff}
.kul{filter:grayscale(1)}
.ter{filter:invert(1)}
.yor{filter:brightness(1.6)}
.sep{filter:sepia(1)}
.hue{filter:hue-rotate(120deg)}
.soya{filter:drop-shadow(4px 4px 4px rgba(0,0,0,.4))}
.iqtibos{border-left:5px solid #ff9f0a;background:#fff8ec;padding:8px 12px}
.ost{border-bottom:3px solid #0a58ca;padding:4px}
.chiz{outline:3px solid #34c759;padding:8px;width:220px}
.kod{font-family:'Courier New',monospace;background:#e8ebf0;padding:6px}
.kichik{font-variant:small-caps}
.abzas{text-indent:40px}
ul.t li:is(.muhim, .shoshilinch){color:#ff3b30;font-weight:bold}
ul.t li:where(.oddiy){color:#6e6e73}
input:checked + label{color:#34c759;font-weight:bold}
.tartib{display:flex;gap:8px;background:#e4e7ec;padding:8px;border-radius:8px}
.tartib div{background:#ffffff;padding:6px 10px;border-radius:6px}
.ora{display:flex;justify-content:space-evenly;background:#e8f0fe;padding:8px;border-radius:8px}
.ora div{width:80px;background:#5e5ce6;color:#ffffff;padding:6px;border-radius:6px}
.tor{display:grid;grid-template-columns:repeat(auto-fill,minmax(160px,1fr));gap:8px}
.tor div{background:#ffffff;border:1px solid #c7ccd6;padding:8px;border-radius:6px}
.avatar{width:70px;height:70px;background:linear-gradient(135deg,#ff375f,#5e5ce6);clip-path:circle(50%)}
</style>
<h1>CSS: filter, selektorlar va çegaralar</h1>
<p class="izoh">filter, :is() / :where() / :checked, border-left, outline, font-family, small-caps, text-indent, order, align-self, space-evenly, auto-fill grid, clip-path.</p>
<h2>filter</h2>
<div class="filtr">
<img alt="asl" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='90' height='60' viewBox='0 0 90 60'%3E%3Crect width='90' height='60' fill='%23ff3b30'/%3E%3Crect y='20' width='90' height='20' fill='%2334c759'/%3E%3Ccircle cx='45' cy='30' r='14' fill='%230a58ca'/%3E%3C/svg%3E"><img class="kul" alt="grayscale" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='90' height='60' viewBox='0 0 90 60'%3E%3Crect width='90' height='60' fill='%23ff3b30'/%3E%3Crect y='20' width='90' height='20' fill='%2334c759'/%3E%3Ccircle cx='45' cy='30' r='14' fill='%230a58ca'/%3E%3C/svg%3E"><img class="ter" alt="invert" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='90' height='60' viewBox='0 0 90 60'%3E%3Crect width='90' height='60' fill='%23ff3b30'/%3E%3Crect y='20' width='90' height='20' fill='%2334c759'/%3E%3Ccircle cx='45' cy='30' r='14' fill='%230a58ca'/%3E%3C/svg%3E"><img class="sep" alt="sepia" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='90' height='60' viewBox='0 0 90 60'%3E%3Crect width='90' height='60' fill='%23ff3b30'/%3E%3Crect y='20' width='90' height='20' fill='%2334c759'/%3E%3Ccircle cx='45' cy='30' r='14' fill='%230a58ca'/%3E%3C/svg%3E"><img class="hue" alt="hue-rotate" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='90' height='60' viewBox='0 0 90 60'%3E%3Crect width='90' height='60' fill='%23ff3b30'/%3E%3Crect y='20' width='90' height='20' fill='%2334c759'/%3E%3Ccircle cx='45' cy='30' r='14' fill='%230a58ca'/%3E%3C/svg%3E">
</div>
<p class="izoh">asl · grayscale · invert · sepia · hue-rotate(120°)</p>
<div class="qator"><div class="k">Oddiy</div><div class="k yor">brightness</div><div class="k kul">grayscale</div><div class="k soya">drop-shadow</div><div class="avatar"></div></div>
<h2>Tomonlama çegara, outline, şrift</h2>
<div class="iqtibos">border-left — iqtibos uslubi (faqat çap tomonda çiziq).</div>
<p class="ost">border-bottom — sarlavha osti çizig'i</p>
<div class="chiz">outline: joylaşuvga ta'sir qilmaydi</div>
<p class="kod">font-family: monospace — let x = 42;</p>
<p class="kichik">font-variant: small-caps matni</p>
<p class="abzas">text-indent: birinçi qator 40px içkaridan boşlanadi. Bu abzas uzunroq bölişi uçun yana bir neça söz qöşildi, şunda ikkinçi qator çap çetdan boşlanişi körinadi.</p>
<h2>:is(), :where(), :checked</h2>
<ul class="t"><li class="muhim">Muhim (:is)</li><li class="oddiy">Oddiy (:where)</li><li class="shoshilinch">Şoşilinç (:is)</li></ul>
<p><input type="checkbox" checked id="c1"><label for="c1">Belgilangan (:checked + label)</label></p>
<h2>order, space-evenly, auto-fill</h2>
<div class="tartib"><div style="order:3">Uçinçi (order 3)</div><div style="order:1">Birinçi (order 1)</div><div style="order:2">Ikkinçi (order 2)</div></div>
<p></p>
<div class="ora"><div>A</div><div>B</div><div>C</div></div>
<p></p>
<div class="tor"><div>Karta 1</div><div>Karta 2</div><div>Karta 3</div><div>Karta 4</div><div>Karta 5</div><div>Karta 6</div><div>Karta 7</div></div>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://css5" => r##"<title>CSS: quti, fon rasmi, hisoblagiçlar</title>
<style>
body{background:#f5f5f7;color:#1d1d1f;counter-reset:bob}
h1{color:#0a58ca}
h2{counter-increment:bob}
h2::before{content:counter(bob) ". ";color:#ff9f0a}
.izoh{color:#6e6e73;font-size:14px}
.pad{padding:28px 10px;background:#ffffff;border:1px solid #c7ccd6;border-radius:8px}
.chet{margin:0 80px 0 40px;background:#e8f0fe;padding:8px;border-radius:8px}
.naqs{background:url("data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='24' height='24'%3E%3Crect width='24' height='24' fill='%23e8f0fe'/%3E%3Crect width='12' height='12' fill='%23c7d7fb'/%3E%3Crect x='12' y='12' width='12' height='12' fill='%23c7d7fb'/%3E%3C/svg%3E");padding:18px;border-radius:8px}
.manzara{background:#64d2ff url("data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='300' height='150'%3E%3Crect width='300' height='150' fill='%2364d2ff'/%3E%3Ccircle cx='240' cy='40' r='22' fill='%23ffd60a'/%3E%3Cpolygon points='0,150 90,50 170,150' fill='%2334c759'/%3E%3Cpolygon points='110,150 210,70 300,150' fill='%23248a3d'/%3E%3C/svg%3E") center / cover no-repeat;height:140px;border-radius:10px;padding:12px;color:#ffffff;font-weight:bold}
.belgi{background:#ffffff url("data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='32' height='32'%3E%3Ccircle cx='16' cy='16' r='15' fill='%23ff375f'/%3E%3Cpath d='M9 16 l5 5 l9 -10' stroke='white' stroke-width='3' fill='none'/%3E%3C/svg%3E") right center / 32px no-repeat;padding:14px;border:1px solid #c7ccd6;border-radius:8px}
.uzuq{border:2px dashed #ff3b30;padding:10px;border-radius:6px}
.nuqta{border:3px dotted #5e5ce6;padding:10px}
ol.q{counter-reset:q 4;list-style:none}
ol.q li{counter-increment:q 2}
ol.q li::before{content:counter(q, upper-roman) ") ";color:#5e5ce6;font-weight:bold}
.panel{display:grid;grid-template-columns:repeat(3,1fr);gap:8px}
.panel div{background:#ffffff;border:1px solid #c7ccd6;padding:8px;border-radius:6px}
.panel .bosh{grid-column:1 / -1;background:#0a58ca;color:#ffffff}
.panel .keng{grid-column:span 2;background:#e8f0fe}
.karta{padding:8px;border-radius:8px;background:#ffffff;border:1px solid #c7ccd6}
.karta:has(img){background:#fff8ec;border-color:#ff9f0a}
.forma{padding:10px;border:2px solid #c7ccd6;border-radius:8px}
.forma:focus-within{background:#eafbee;border-color:#34c759}
input:focus{background:#fffbe6}
.xira{filter:blur(3px)}
.rasmlar{display:flex;gap:14px}
</style>
<h1>CSS: quti modeli, fon rasmi va hisoblagiçlar</h1>
<p class="izoh">padding V H, margin, background-image (cover / contain / position / repeat), dashed / dotted, counter(), grid-column span, :has(), :focus-within, filter: blur.</p>
<h2>Quti: padding va margin</h2>
<div class="pad">padding: 28px 10px — yuqori/past keng, yon tor</div>
<p></p>
<div class="chet">margin: 0 80px 0 40px — çapdan 40, öngdan 80 px</div>
<h2>Fon rasmi</h2>
<div class="naqs">background: url(naqş) — takrorlanadi (repeat)</div>
<p></p>
<div class="manzara">background: url() center / cover no-repeat</div>
<p></p>
<div class="belgi">Belgi öngda: right center / 32px no-repeat</div>
<h2>Uzuq çegaralar</h2>
<div class="uzuq">border: 2px dashed</div>
<p></p>
<div class="nuqta">border: 3px dotted</div>
<h2>Hisoblagiçlar</h2>
<ol class="q"><li>counter-reset: q 4</li><li>counter-increment: q 2</li><li>upper-roman uslubi</li></ol>
<h2>Grid span</h2>
<div class="panel"><div class="bosh">grid-column: 1 / -1 (butun qator)</div><div class="keng">span 2</div><div>1</div><div>2</div><div>3</div><div>4</div></div>
<h2>:has() va :focus-within</h2>
<div class="karta"><img src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='32' height='32'%3E%3Ccircle cx='16' cy='16' r='15' fill='%23ff375f'/%3E%3Cpath d='M9 16 l5 5 l9 -10' stroke='white' stroke-width='3' fill='none'/%3E%3C/svg%3E"> Rasmli karta (:has(img) — sariq)</div>
<p></p>
<div class="karta">Rasmsiz karta — oddiy</div>
<p></p>
<div class="forma"><p>Maydonni bosing — forma yaşil böladi</p><input placeholder="Ism"></div>
<h2>filter: blur</h2>
<div class="rasmlar"><img src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='300' height='150'%3E%3Crect width='300' height='150' fill='%2364d2ff'/%3E%3Ccircle cx='240' cy='40' r='22' fill='%23ffd60a'/%3E%3Cpolygon points='0,150 90,50 170,150' fill='%2334c759'/%3E%3Cpolygon points='110,150 210,70 300,150' fill='%23248a3d'/%3E%3C/svg%3E" width="150" height="75"><img class="xira" src="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='300' height='150'%3E%3Crect width='300' height='150' fill='%2364d2ff'/%3E%3Ccircle cx='240' cy='40' r='22' fill='%23ffd60a'/%3E%3Cpolygon points='0,150 90,50 170,150' fill='%2334c759'/%3E%3Cpolygon points='110,150 210,70 300,150' fill='%23248a3d'/%3E%3C/svg%3E" width="150" height="75"></div>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://css6" => r##"<title>CSS: yakuniy — selektorlar, ranglar, maket, effektlar</title>
<style>
body{background:#f5f5f7;color:#1d1d1f}
h1{color:#0a58ca}
.izoh{color:#6e6e73;font-size:14px}
.qator{display:flex;gap:10px;flex-wrap:wrap}
.r{width:90px;height:48px;border-radius:8px;color:#ffffff;font-size:13px;padding:6px}
.r1{background:hsl(210 90% 50%)}
.r2{background:oklch(70% 0.2 30)}
.r3{background:hwb(140 10% 20%)}
.r4{background:color-mix(in srgb, #ff3b30 50%, #0a84ff)}
.r5{background:lab(60 60 -40)}
.r6{background:light-dark(#34c759, #1f6f35)}
.g1{height:70px;border-radius:10px;background:radial-gradient(circle at 30% 40%, #ffd60a, #ff9f0a 40%, #ff375f)}
.g2{height:70px;border-radius:10px;background:conic-gradient(from 0deg, #ff3b30, #ffd60a, #34c759, #0a84ff, #ff3b30)}
.g3{height:40px;border-radius:10px;background:repeating-linear-gradient(45deg, #0a58ca 0 10px, #e8f0fe 10px 20px)}
.ust{column-count:3;column-gap:24px;background:#ffffff;padding:10px;border-radius:8px}
.qisqa{-webkit-line-clamp:2;display:-webkit-box;-webkit-box-orient:vertical;overflow:hidden;background:#ffffff;padding:8px;border-radius:8px}
.uz{overflow-wrap:anywhere;background:#fff8ec;padding:6px;border-radius:6px}
.boy{font-size:clamp(14px, 4vw, 26px);color:#5e5ce6}
.u1{text-decoration:underline wavy #ff3b30}
.u2{text-decoration:underline double #0a84ff}
.u3{text-decoration:overline dotted #34c759}
.u4{text-decoration:line-through #ff9f0a}
.u5{text-decoration:underline dashed #5e5ce6}
.gm{font-size:34px;font-weight:bold;background:linear-gradient(90deg,#ff375f,#ff9f0a,#5e5ce6);-webkit-background-clip:text;background-clip:text;color:transparent}
.ol{outline:2px solid #0a84ff;outline-offset:6px;padding:10px;background:#ffffff;border-radius:8px;margin:14px}
.ol2{outline:3px dashed #ff3b30;padding:8px;margin:8px}
.fon{background:repeating-linear-gradient(90deg,#ff9f0a 0 14px,#0a84ff 14px 28px);padding:18px;border-radius:10px}
.shisha{backdrop-filter:blur(6px);background:rgba(255,255,255,0.35);padding:14px;border-radius:10px;font-weight:bold}
.aralash{display:flex;gap:10px}
.aralash div{width:110px;height:50px;padding:6px;font-size:13px;color:#1d1d1f}
.m1{background:#ff9f0a;mix-blend-mode:multiply}
.m2{background:#5e5ce6;mix-blend-mode:screen}
.m3{background:#ffffff;mix-blend-mode:difference}
.qiya{transform:skewX(-14deg);background:#34c759;color:#ffffff;padding:10px;width:220px;border-radius:6px}
.bur{transform:rotate(-8deg);background:#ff375f;color:#ffffff;padding:10px;width:240px;margin:24px 0}
.yassi{transform:rotateX(55deg);background:#0a84ff;color:#ffffff;padding:10px;width:260px}
.ötmas{pointer-events:none;opacity:0.6}
li:nth-last-of-type(1){color:#ff3b30}
li::marker{color:#ff9f0a}
p.bosh::first-letter{font-size:30px;color:#0a58ca;font-weight:bold}
input::placeholder{color:#ff9f0a}
@font-face{font-family:"Zamin Serif";src:url("zamin://shrift/dejavu-serif.ttf") format("truetype")}
@font-face{font-family:"Zamin Serif";src:url("zamin://shrift/dejavu-serif-bold.woff") format("woff");font-weight:700}
.serif{font-family:"Zamin Serif", Georgia, serif;font-size:22px}
.serif-katta{font:bold 30px/1.3 "Zamin Serif", serif;color:#0a58ca}
.sup{padding:8px;border-radius:8px;background:#ffe5e5}
@supports (display:grid) and (backdrop-filter:blur(2px)) { .sup{background:#eafbee;border:2px solid #34c759} }
@supports (-zamin-yoq:1) { .sup{background:#ff0000} }
.cq{display:flex;gap:10px}
.cq div{background:#ffffff;border:1px solid #c7ccd6;border-radius:8px;padding:8px}
@container (min-width: 400px) { .cq p{color:#0a58ca;font-weight:bold} }
@container (max-width: 399px) { .cq p{color:#ff9f0a} }
@property --urg { syntax:'<color>'; inherits:true; initial-value:#ff375f }
.prop{color:var(--urg);font-weight:bold}
@scope (.skop) { p{color:#5e5ce6} :scope{border-left:4px solid #5e5ce6;padding-left:8px} }
@counter-style yulduz { system: cyclic; symbols: "★" "☆"; suffix: " "; }
@counter-style bosqiç { system: fixed; symbols: "Bir" "Ikki" "Uç"; suffix: ": "; }
ul.yulduz{list-style-type:yulduz}
ol.bosq{list-style-type:bosqiç}
.ar{color:#6e6e73}
@media (min-aspect-ratio: 4/3) or (orientation: portrait) { .ar{color:#34c759;font-weight:bold} }
</style>
<h1>CSS: yakuniy bosqiç</h1>
<p class="izoh">Rang funksiyalari, gradientlar, ustunlar, line-clamp, matn bezaklari, gradient matn, outline-offset, backdrop-filter, mix-blend-mode, skew, rotate va 3D proyeksiya.</p>
<h2>@font-face shriftlari</h2>
<p class="serif-katta">Zamin OS — Serif shrift (WOFF, qalin)</p>
<p class="serif">TrueType: Şahar, Çöl, Ğalla, Öröl — <b>qalin yuz</b> va oddiy. Кириллица: Ўзбекистон.</p>
<p>Standart shrift bilan solişţiring: Şahar, Çöl, Ğalla, Öröl.</p>
<h2>Rang funksiyalari</h2>
<div class="qator"><div class="r r1">hsl()</div><div class="r r2">oklch()</div><div class="r r3">hwb()</div><div class="r r4">color-mix()</div><div class="r r5">lab()</div><div class="r r6">light-dark()</div></div>
<h2>Gradientlar</h2>
<div class="qator"><div class="g1" style="flex:1">radial</div><div class="g2" style="flex:1">conic</div></div>
<p></p>
<div class="g3"></div>
<h2>Matn bezaklari</h2>
<p><span class="u1">wavy</span> · <span class="u2">double</span> · <span class="u3">overline dotted</span> · <span class="u4">line-through</span> · <span class="u5">dashed</span></p>
<p class="gm">Gradient matn — Zamin OS</p>
<p class="boy">clamp(14px, 4vw, 26px) — moslanuvçan ölçam</p>
<p class="bosh">Birinçi harf (::first-letter) katta va kök rangda yoziladi, qolgan matn oddiy.</p>
<h2>Ustunlar va qirqiş</h2>
<div class="ust"><p>Birinçi xatboşi ustunlarda.</p><p>Ikkinçi xatboşi.</p><p>Uçinçi xatboşi.</p><p>Törtinçi xatboşi.</p><p>Beşinçi xatboşi.</p><p>Oltinçi xatboşi.</p></div>
<p></p>
<div class="qisqa">-webkit-line-clamp: 2 — bu uzun matn faqat ikki qatorda körsatiladi, qolgani qirqiladi. Zamin OS brauzeri endi bu xossani qöllaydi va kartalardagi qisqa tavsiflar töğri çiqadi. Bu qism körinmasligi kerak, çunki u uçinçi qatorga tuşadi va undan keyin ham davom etadi.</div>
<p></p>
<div class="uz">overflow-wrap:anywhere — Juda_uzun_bölinmaydigan_söz_Zamin_OS_brauzeri_uni_qator_çetida_bölib_yuboradi_va_sahifa_kengayib_ketmaydi</div>
<h2>Outline va effektlar</h2>
<div class="ol">outline: 2px solid + outline-offset: 6px</div>
<div class="ol2">outline: 3px dashed</div>
<p></p>
<div class="fon"><div class="shisha">backdrop-filter: blur(6px) — orqa fon xiralaşadi</div></div>
<p></p>
<div class="fon aralash"><div class="m1">multiply</div><div class="m2">screen</div><div class="m3">difference</div></div>
<h2>Transform</h2>
<div class="qiya">transform: skewX(-14deg)</div>
<div class="bur">transform: rotate(-8deg) — matn ham buriladi</div>
<div class="yassi">transform: rotateX(55deg)</div>
<h2>At-qoidalar</h2>
<div class="sup">@supports (display:grid) and (backdrop-filter:blur(2px)) — yaşil bölsa, şart töğri tekşirildi</div>
<p></p>
<div class="cq"><div style="width:180px"><p>@container — tor (to'q sariq)</p></div><div style="flex:1"><p>@container — keng (kök, qalin)</p></div></div>
<p class="prop">@property --urg: initial-value orqali rang</p>
<div class="skop"><p>@scope (.skop) — faqat içkarida binafşa</p></div>
<p>@scope dan taşqarida — oddiy rang</p>
<ul class="yulduz"><li>@counter-style yulduz (cyclic)</li><li>ikkinçi belgi</li><li>yana birinçi</li></ul>
<ol class="bosq"><li>fixed tizim</li><li>söz bilan raqamlaş</li><li>uçinçi</li></ol>
<p class="ar">@media (min-aspect-ratio: 4/3) or (orientation: portrait) — yaşil</p>
<h2>Selektorlar</h2>
<ul><li>Birinçi</li><li>Ikkinçi</li><li>Oxirgisi — :nth-last-of-type(1) qizil</li></ul>
<p><input placeholder="::placeholder — to'q sariq"></p>
<p class="ötmas"><a href="zamin://bosh">pointer-events: none — bu havola bosilmaydi</a></p>
<p><a href="zamin://bosh">Bosh sahifa</a></p>
"##,
        "zamin://html2" => r##"<title>HTML bardoşi va kamdan-kam teglar</title>
<style>
body{background:#f5f5f7;color:#1d1d1f}
h1{color:#0a58ca}
.izoh{color:#6e6e73;font-size:14px}
</style>
<h1>HTML: kamdan-kam teglar va "iflos" yozuv</h1>
<p class="izoh">Bu sahifa ataylab noto'g'ri yozilgan: yopilmagan teglar, katta harflar, qöştirnoqsiz atributlar.</p>
<h2>Yopilmagan teglar</h2>
<UL><LI>Birinçi element<LI>Ikkinçi (&lt;/LI&gt; yöq)<LI>Uçinçi</UL>
<table border=1><tr><th>Ism<th>Ball<tr><td>Ali<td>95<tr><td>Vali<td>87</table>
<p>Matnda belgilar: 3 < 5 va 7 > 2 — teg emas &amp &copy 2026
<h2>Ruby (talaffuz izohi)</h2>
<p><ruby>Тошкент<rp>(</rp><rt>Toşkent</rt><rp>)</rp></ruby> · <ruby>Самарқанд<rp>(</rp><rt>Samarqand</rt><rp>)</rp></ruby> — asosiy matn va uning öqilişi (rt)</p>
<h2>Dialog</h2>
<dialog>Bu yopiq dialog — körinmaydi</dialog>
<dialog open><b>Oçiq dialog</b> (open atributi bilan)</dialog>
<h2>xmp — teglar aynan matn</h2>
<xmp><b>qalin emas</b> <i>kursiv emas</i></xmp>
<h2>Boşqalar</h2>
<p><bdo dir="rtl">Zamin</bdo> · <output>42</output> · <nobr>uzilmaydigan uzun qator</nobr> · <my-widget>maxsus element</my-widget></p>
<marquee>marquee — yuguruvçi qator (statik körsatiladi)</marquee>
<frameset><frame src="zamin://bosh"><frame src="zamin://js2"></frameset>
<p><a href="zamin://bosh">Bosh sahifa</a></p>"##,
        "zamin://js2" => r##"<title>JavaScript ES6+ sinovi</title>
<style>
body{background:#f5f5f7;color:#1d1d1f}
h1{color:#0a58ca}
table{border-collapse:collapse}
td,th{border:1px solid #c7c7cc;padding:3px 8px}
th{background:#e5e5ea}
.ok{color:#248a3d;font-weight:bold}
.xato{color:#d70015;font-weight:bold}
#jami{font-size:20px;font-weight:bold}
</style>
<h1>JavaScript ES6+ sinovi</h1>
<p>Har bir qator — öz interpretatorimizda bajarilgan ifoda va kutilgan natija bilan solişitiriş.</p>
<p id="jami">…</p>
<table><thead><tr><th>Imkoniyat</th><th>Natija</th><th>Holat</th></tr></thead><tbody id="qatorlar"></tbody></table>
<script>
class Hayvon {
  #oyoq = 4;
  static soni = 0;
  constructor(nom) { this.nom = nom; Hayvon.soni++; }
  get tavsif() { return `${this.nom} (${this.#oyoq} oyoq)`; }
  ovoz() { return "..."; }
}
class It extends Hayvon {
  ovoz() { return "vov! " + super.ovoz(); }
}
const sinovlar = [
  ["Destrukturlaş", () => { const [a, , b = 7, ...r] = [1, 2, undefined, 4, 5]; const {x, y: z = 3} = {x: 9}; return [a, b, r.length, x, z].join(","); }, "1,7,2,9,3"],
  ["Standart va ...rest parametrlar", () => { const f = (a, b = a * 2, ...c) => a + b + c.length; return f(2) + f(1, 1, 0, 0); }, "10"],
  ["switch / case", () => { const t = x => { switch (x) { case 1: return "bir"; case 2: case 3: return "kichik"; default: return "katta"; } }; return [1, 3, 9].map(t).join(" "); }, "bir kichik katta"],
  ["Obyekt spread, hisoblangan kalit", () => { const k = "rang"; return JSON.stringify({...{a: 1, b: 2}, [k + "1"]: "kök", b: 5}); }, '{"a":1,"b":5,"rang1":"kök"}'],
  ["??= ||= &&=", () => { let a = null, b = 0, c = 1; a ??= "x"; b ||= "y"; c &&= "z"; return a + b + c; }, "xyz"],
  ["class, extends, super, get, #xususiy", () => { const it = new It("Boboy"); return it.tavsif + " " + it.ovoz() + " " + (it instanceof Hayvon); }, "Boboy (4 oyoq) vov! ... true"],
  ["static maydon", () => { new Hayvon("Mushuk"); return Hayvon.soni; }, "2"],
  ["RegExp: test, guruhlar", () => { const m = "Sana: 2026-12-04".match(/(\d{4})-(\d\d)-(\d\d)/); return /^[\w.]+@\w+\.uz$/.test("info@zamin.uz") + " " + m[1] + "/" + m[2]; }, "true 2026/12"],
  ["RegExp: replace funksiya bilan", () => "salom katta dunyo".replace(/\b\w/g, h => h.toUpperCase()), "Salom Katta Dunyo"],
  ["RegExp: split, $1 almaştiriş", () => "a1b22c333".split(/\d+/).join("-") + " " + "Ali Vali".replace(/(\w+) (\w+)/, "$2 $1"), "a-b-c- Vali Ali"],
  ["Map", () => { const m = new Map([["olma", 3]]); m.set("nok", 5).set("olma", 4); let s = ""; for (const [k, v] of m) s += k + "=" + v + " "; return s + m.size; }, "olma=4 nok=5 2"],
  ["Set", () => { const s = new Set([3, 1, 3, 2, 1]); return [...s].join("") + " " + s.has(2) + " " + s.size; }, "312 true 3"],
  ["Strelkali funksiya: leksik this", () => { const o = {t: 0, qosh(xs) { xs.forEach(x => { this.t += x; }); return this.t; }}; return o.qosh([1, 2, 3]); }, "6"],
  ["async / await", () => typeof (async () => 1)().then, "function"],
];
let ok = 0, html = "";
for (const [nom, f, kutilgan] of sinovlar) {
  let natija;
  try { natija = String(f()); } catch (e) { natija = "xato: " + e; }
  const yaxshi = natija === kutilgan;
  if (yaxshi) ok++;
  html += `<tr><td>${nom}</td><td>${natija.replace(/</g, "&lt;")}</td><td class="${yaxshi ? "ok" : "xato"}">${yaxshi ? "OK" : "XATO (kutilgan " + kutilgan + ")"}</td></tr>`;
}
document.getElementById("qatorlar").innerHTML = html;
const j = document.getElementById("jami");
j.textContent = `${ok} / ${sinovlar.length} ta sinov ötdi`;
j.className = ok === sinovlar.length ? "ok" : "xato";
console.log("js2:", ok, "/", sinovlar.length);
</script>
<p><a href="zamin://bosh">Bosh sahifa</a></p>"##,
        "zamin://web7" => r##"<title>Web komponentlar, shriftlar va video</title>
<style>
@font-face{font-family:"Fraunces";src:url(zamin://shrift/fraunces-600.woff2) format("woff2")}
@font-face{font-family:"ZaminCFF";src:url(zamin://shrift/zamin-test-cff.otf) format("opentype")}
body{background:#f5f5f7;color:#1d1d1f}
h1{font-family:"Fraunces",serif;color:#0a58ca;font-size:34px;margin-bottom:4px}
h2{border-bottom:1px solid #d2d2d7;padding-bottom:3px}
.izoh{color:#6e6e73;font-size:14px}
.qator{display:flex;gap:16px;flex-wrap:wrap;align-items:flex-start}
.shrift{background:#fff;border-radius:12px;padding:10px 14px;box-shadow:0 1px 3px #0002}
.f1{font-family:"Fraunces",serif;font-size:28px}
.f2{font-family:"ZaminCFF",sans-serif;font-size:24px}
#jami{font-weight:bold}
.ok{color:#248a3d}.xato{color:#d70015}
video{border-radius:10px}
zamin-karta,zamin-hisob{display:block;min-width:220px}
</style>
<h1>Web komponentlar, shriftlar va video</h1>
<p class="izoh">&lt;template&gt;, maxsus elementlar (customElements), Shadow DOM va &lt;slot&gt;, WOFF2 / OpenType-CFF shriftlar, &lt;video&gt; (WebM VP8 + Vorbis) — hammasi öz dvigatelimizda.</p>
<p id="jami">…</p>
<h2>Shriftlar</h2>
<div class="qator">
<div class="shrift"><div class="izoh">WOFF2 (Brotli) — Fraunces 600</div><div class="f1">Zamin OS — Ölçam, Ğayrat, Şahar</div></div>
<div class="shrift"><div class="izoh">OpenType CFF (.otf)</div><div class="f2">Kubik egri çiziqlar 0123</div></div>
</div>
<h2>Maxsus elementlar va Shadow DOM</h2>
<template id="karta-sablon"><style>.k{border:2px solid #0a58ca;border-radius:12px;padding:8px 12px;background:#eef4ff}.k b{color:#0a58ca}</style><div class="k"><b><slot name="sarlavha">Sarlavha</slot></b><div><slot>matn</slot></div></div></template>
<div class="qator">
<zamin-karta><span slot="sarlavha">Shadow DOM</span>Uslublar faqat ichida amal qiladi.</zamin-karta>
<zamin-karta><span slot="sarlavha">Slot</span>Bu matn &lt;slot&gt; orqali joylandi.</zamin-karta>
<zamin-hisob boshi="5"></zamin-hisob>
</div>
<h2>Video</h2>
<div class="qator">
<video id="vid" src="zamin://video/demo.webm" width="320" controls loop></video>
<div><p class="izoh">Bosing — ijro / pauza; pastki çiziq — qidiriş.</p><p>Holat: <b id="vholat">yuklanmoqda</b></p><p>Hodisalar: <span id="vhod"></span></p>
<video src="zamin://video/yoq.mp4" width="200" height="112" controls></video></div>
</div>
<h2>marquee</h2>
<marquee>Zamin OS 0.0.44 — HTML, CSS va JS bir bosqiçda</marquee>
<script>
const sab = document.getElementById("karta-sablon");
class ZaminKarta extends HTMLElement {
  constructor() { super(); this.attachShadow({mode: "open"}).appendChild(sab.content.cloneNode(true)); }
}
customElements.define("zamin-karta", ZaminKarta);
class ZaminHisob extends HTMLElement {
  static get observedAttributes() { return ["boshi"]; }
  connectedCallback() { this.n = +this.getAttribute("boshi"); this.render(); }
  attributeChangedCallback(nom, eski, yangi) { this.n = +yangi; this.render(); }
  render() { this.innerHTML = "<b>Hisoblagiç:</b> " + this.n; }
}
customElements.define("zamin-hisob", ZaminHisob);
const h = document.querySelector("zamin-hisob");
h.setAttribute("boshi", "7");
const sinov = [
  ["template.content", sab.content.childNodes.length > 0],
  ["customElements.get", customElements.get("zamin-karta") === ZaminKarta],
  ["shadowRoot", !!document.querySelector("zamin-karta").shadowRoot],
  ["attributeChangedCallback", h.textContent.indexOf("7") > 0],
  ["video.canPlayType", document.createElement("video").canPlayType("video/webm") !== ""],
];
const ok = sinov.filter(s => s[1]).length;
const j = document.getElementById("jami");
j.textContent = ok + " / " + sinov.length + " ta sinov ötdi: " + sinov.map(s => s[0] + (s[1] ? " ✓" : " ✗")).join(", ");
j.className = ok === sinov.length ? "ok" : "xato";
const v = document.getElementById("vid"), vh = document.getElementById("vholat"), hd = document.getElementById("vhod");
for (const e of ["loadedmetadata", "play", "pause", "ended", "seeked"]) v.addEventListener(e, () => { hd.textContent = (hd.textContent + " " + e).slice(-60); });
v.addEventListener("loadedmetadata", () => { vh.textContent = v.videoWidth + "×" + v.videoHeight + ", " + v.duration.toFixed(1) + " s"; });
v.addEventListener("timeupdate", () => { vh.textContent = v.currentTime.toFixed(1) + " / " + v.duration.toFixed(1) + " s" + (v.paused ? " (pauza)" : " ▶"); });
console.log("web7:", ok, "/", sinov.length);
</script>
<p><a href="zamin://bosh">Bosh sahifa</a></p>"##,
        "zamin://ramka" => r##"<title>iframe sinovi</title>
<h1>Ichki hujjatlar (iframe)</h1>
<p>Quyidagi ramkalar — alohida hujjatlar: öz CSS i, öz foni.</p>
<iframe width="80%" srcdoc="<style>body{background:#fff8e1;color:#4e342e} h3{color:#d84315}</style><h3>srcdoc hujjati</h3><p>Bu matn <b>alohida</b> hujjatda — öz CSS i bilan.</p><ul><li>bir</li><li>ikki</li></ul>"></iframe>
<p>Bir xil manbali <code>src</code> (zamin://haqida):</p>
<iframe src="zamin://haqida" width="90%"></iframe>
<p>Boşqa manbali — havola: <iframe src="https://example.com/"></iframe></p>
<p><a href="zamin://bosh">Bosh sahifa</a></p>"##,
        "zamin://haqida" => r##"<title>Brauzer haqida</title>
<h1>Brauzer haqida</h1>
<p>Hamma qatlam noldan yozilgan:</p>
<ol>
<li><b>Tarmoq</b>: virtio-net, ARP, IPv4, TCP, UDP, DHCP, DNS</li>
<li><b>Xavfsizlik</b>: TLS 1.3 — X25519, ChaCha20-Poly1305, SHA-256, X.509</li>
<li><b>HTTP/1.1</b>: yönaltiriş, chunked, Content-Length</li>
<li><b>HTML</b>: bloklar, ro'yxatlar, havolalar, rasmlar, tugmalar, belgilar</li>
<li><b>CSS</b>: teg/klass/id/avlod tanlagiçlari, rang, fon, shrift, tekislaş, display</li>
<li><b>JavaScript</b>: funksiyalar, yopilmalar, massiv/obyekt, shablonlar, DOM, taymerlar, hodisalar</li>
<li><b>Rasmlar</b>: PNG, JPEG, GIF, BMP, SVG va boşqalar — öz dekoderlarimiz</li>
</ol>
<blockquote>Yuklaş fonda — alohida yadro vazifasida; ekran qotmaydi.</blockquote>
<p><a href="zamin://bosh">Bosh sahifaga qaytiş</a></p>"##,
        _ => return None,
    })
}

fn error_doc(title: &str, msg: &str) -> Doc {
    let src = alloc::format!(
        "<title>{}</title><h1>{}</h1><p>{}</p><p><a href=\"zamin://bosh\">Bosh sahifa</a></p>",
        title,
        title,
        crate::html::decode_entities(msg).replace('<', "&lt;")
    );
    crate::html::parse(&src)
}

/// Resursni oladi: (baytlar, turi, yakuniy manzil).
fn web_bytes(url: &str, post: Option<&str>) -> Result<(Vec<u8>, String, String), String> {
    if url.trim_end_matches('/') == "zamin://tarix" {
        return Ok((history_page().into_bytes(), String::from("text/html"), String::from(url)));
    }
    if let Some(src) = builtin_page(url) {
        let mut b = Vec::from(src.as_bytes());
        // ?fon=RGB yoki ?fon=RRGGBB — sinov sahifasini boşqa sahifa foni ustida körsatiş
        // (masalan, zamin://matn?fon=111 — qorong'i fondagi yumaloq burçaklar tekşiruvi)
        if let Some(f) = url.split(['?', '&']).find_map(|p| p.strip_prefix("fon=")) {
            let f = f.split('#').next().unwrap_or("");
            if (f.len() == 3 || f.len() == 6) && f.bytes().all(|c| c.is_ascii_hexdigit()) {
                let h = |i: usize| u32::from_str_radix(&f[i..i + 1], 16).unwrap_or(0);
                let c = if f.len() == 3 { h(0) * 17 << 16 | h(1) * 17 << 8 | h(2) * 17 } else { u32::from_str_radix(f, 16).unwrap_or(0) };
                let ink = if luma(c) < 128 { "e6e9ef" } else { "1a2233" };
                b.extend_from_slice(alloc::format!("<style>body{{background:#{};color:#{}}}</style>", f, ink).as_bytes());
            }
        }
        return Ok((b, String::from("text/html"), String::from(url)));
    }
    // Ichki shriftlar (@font-face sinovi uçun): DejaVu Serif qism-töplami
    match url {
        "zamin://shrift/dejavu-serif.ttf" => return Ok((Vec::from(&include_bytes!("gfx/fonts/dejavu-serif.ttf")[..]), String::from("font/ttf"), String::from(url))),
        "zamin://shrift/fraunces-600.woff2" => return Ok((Vec::from(&include_bytes!("gfx/fonts/fraunces-600.woff2")[..]), String::from("font/woff2"), String::from(url))),
        "zamin://video/demo.webm" => return Ok((Vec::from(&include_bytes!("video/testdata/demo.webm")[..]), String::from("video/webm"), String::from(url))),
        "zamin://shrift/zamin-test-cff.otf" => return Ok((Vec::from(&include_bytes!("gfx/fonts/zamin-test-cff.otf")[..]), String::from("font/otf"), String::from(url))),
        "zamin://shrift/dejavu-serif-bold.woff" => return Ok((Vec::from(&include_bytes!("gfx/fonts/dejavu-serif-bold.woff")[..]), String::from("font/woff"), String::from(url))),
        _ => {}
    }
    if url == "zamin://namuna.wav" {
        return Ok((Vec::from(crate::audio::SAMPLE_WAV), String::from("audio/wav"), String::from(url)));
    }
    if !url.contains("://") {
        let p = url.strip_prefix("file:").unwrap_or(url);
        let d = fs::read_all(p).map_err(|e| alloc::format!("{}: {:?}", p, e))?;
        let low = p.to_ascii_lowercase();
        let ct = if low.ends_with(".html") || low.ends_with(".htm") {
            "text/html"
        } else if low.ends_with(".css") {
            "text/css"
        } else if low.ends_with(".js") {
            "text/javascript"
        } else if FKind::of(p.rsplit('/').next().unwrap_or(p), false) == FKind::Image {
            "image/*"
        } else {
            "text/plain"
        };
        return Ok((d, String::from(ct), String::from(p)));
    }
    let r = match post {
        Some(b) => crate::net::http::send("POST", url, Some(("application/x-www-form-urlencoded", b.as_bytes())))?,
        None => crate::net::http::get(url)?,
    };
    if r.status >= 400 {
        return Err(alloc::format!("HTTP {} — {}", r.status, r.url));
    }
    let ct = String::from(r.header("content-type").unwrap_or("text/html")).to_ascii_lowercase();
    Ok((r.body, ct, r.url))
}

/// Base64 (data: URI uçun).
fn base64_decode(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        })
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut n) = (0u32, 0);
    for c in s.bytes() {
        if let Some(v) = val(c) {
            acc = (acc << 6) | v;
            n += 6;
            if n >= 8 {
                n -= 8;
                out.push((acc >> n) as u8);
            }
        }
    }
    out
}

/// Katta rasmni kiçraytiradi (xotirani tejaş).
fn shrink(img: crate::image::Image, max: usize) -> crate::image::Image {
    if img.w <= max && img.h <= max { img } else { make_thumb(&img, max) }
}

/// Yuklaş vazifasi (fonda): sahifa, tashqi CSS, skriptlar, rasmlar.
/// JS fetch: (holat kodi, tana, yakuniy manzil) — xato kodlarida ham.
fn web_raw(method: &str, url: &str, body: Option<&str>) -> Result<(u16, String, String), String> {
    if !url.contains("://") || url.starts_with("zamin:") {
        let (d, _, u) = web_bytes(url, None)?;
        return Ok((200, String::from_utf8_lossy(&d).into_owned(), u));
    }
    let ct = match body {
        Some(b) if b.trim_start().starts_with('{') || b.trim_start().starts_with('[') => "application/json",
        _ => "text/plain;charset=UTF-8",
    };
    let r = crate::net::http::send(method, url, body.map(|b| (ct, b.as_bytes())))?;
    Ok((r.status, String::from_utf8_lossy(&r.body).into_owned(), r.url))
}

/// Manba (origin): "sxema://xost[:port]"; ichki (zamin:) va mahalliy fayllar — öz guruhi.
fn web_origin(url: &str) -> String {
    match url.split_once("://") {
        Some((sch, rest)) if !sch.eq_ignore_ascii_case("zamin") => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            alloc::format!("{}://{}", sch.to_ascii_lowercase(), host.to_ascii_lowercase())
        }
        Some(_) => String::from("zamin:"),
        None => String::from("file:"),
    }
}

/// Bir xil manbali `<iframe src>` larni (4 tagaça, `depth` daraja ichma-ich) srcdoc ga aylantiradi.
/// Boşqa manbali iframe lar havola-kartoçka bölib qoladi.
fn inline_frames(text: &str, base: &str, depth: u8) -> String {
    if depth == 0 {
        return String::from(text);
    }
    let me = web_origin(base);
    crate::html::inline_iframes(text, 4, |src| {
        let full = crate::net::http::join(base, src);
        if web_origin(&full) != me || full.trim_end_matches('/') == base.trim_end_matches('/') {
            return None; // boşqa manba yoki özini özi
        }
        let (d, ct, fu) = web_bytes(&full, None).ok()?;
        if !ct.contains("html") || d.len() > 256 * 1024 || web_origin(&fu) != me {
            return None;
        }
        let inner = crate::html::decode_bytes(&d, &ct);
        Some(inline_frames(&inner, &fu, depth - 1))
    })
}

fn web_load(url: &str, post: Option<&str>) -> WebRes {
    let t0 = crate::timer::uptime_ms();
    let (bytes, ct, final_url) = match web_bytes(url, post) {
        Ok(x) => x,
        Err(e) => {
            return WebRes { doc: error_doc("Sahifani oçib bölmadi", &e), url: String::from(url), status: String::from("Xato"), images: Vec::new(), scripts: Vec::new(), raw: None, videos: Vec::new() };
        }
    };
    let name = final_url.rsplit('/').next().unwrap_or("fayl").split('?').next().unwrap_or("fayl");
    let mut images = Vec::new();
    let mut videos: Vec<(String, Vec<u8>)> = Vec::new();
    let mut scripts = Vec::new();
    let doc = if ct.contains("html") {
        let text = crate::html::decode_bytes(&bytes, &ct);
        // Bir xil manbali <iframe src> — ichki hujjat yuklanib srcdoc sifatida qöşiladi
        let text = inline_frames(&text, &final_url, 2);
        // Tashqi CSS
        let mut css = String::new();
        for href in crate::html::stylesheet_links(&text).into_iter().take(4) {
            if let Ok((d, _, _)) = web_bytes(&crate::net::http::join(&final_url, &href), None) {
                if d.len() < 512 * 1024 {
                    css.push_str(&String::from_utf8_lossy(&d));
                    css.push('\n');
                }
            }
        }
        // @import: <style> va tashqi jadvallar boşidagi import lar — avval ular (manba tartibi)
        let mut imported = String::new();
        let mut seen_imp: Vec<String> = Vec::new();
        for href in crate::css::imports(&text).into_iter().chain(crate::css::imports(&css)) {
            if seen_imp.contains(&href) || seen_imp.len() >= 6 {
                continue;
            }
            seen_imp.push(href.clone());
            if let Ok((d, _, _)) = web_bytes(&crate::net::http::join(&final_url, &href), None) {
                if d.len() < 512 * 1024 {
                    imported.push_str(&String::from_utf8_lossy(&d));
                    imported.push('\n');
                }
            }
        }
        let css = if imported.is_empty() { css } else { imported + &css };
        let doc = crate::html::parse_with(&text, &css);
        // Skriptlar (tartib saqlanadi)
        for s in doc.scripts.iter().take(12) {
            match s {
                crate::html::Script::Inline(c) => scripts.push(c.clone()),
                crate::html::Script::Src(u) => {
                    if let Ok((d, _, _)) = web_bytes(&crate::net::http::join(&final_url, u), None) {
                        if d.len() < 1024 * 1024 {
                            scripts.push(String::from_utf8_lossy(&d).into_owned());
                        }
                    }
                }
                // Modullar: "\u{1}module:<manzil>\n<kod>" — import lar bajariliş paytida yuklanadi
                crate::html::Script::ModInline(c) => scripts.push(alloc::format!("\u{1}module:{}\n{}", final_url, c)),
                crate::html::Script::ModSrc(u) => {
                    let full = crate::net::http::join(&final_url, u);
                    if let Ok((d, _, _)) = web_bytes(&full, None) {
                        if d.len() < 1024 * 1024 {
                            scripts.push(alloc::format!("\u{1}module:{}\n{}", full, String::from_utf8_lossy(&d)));
                        }
                    }
                }
            }
        }
        // Rasmlar
        let mut seen: Vec<String> = Vec::new();
        // <img> manbalari va CSS background-image: url(...) lar
        let srcs: Vec<String> = doc.blocks.iter().filter(|b| b.kind == HK::Img && !b.src.is_empty()).map(|b| b.src.clone()).chain(doc.bgurls.iter().cloned()).collect();
        for src in srcs {
            if seen.contains(&src) || seen.len() >= 32 {
                continue;
            }
            seen.push(src.clone());
            // Ichki SVG va data: URI — tarmoqsiz
            if let Some(n) = src.strip_prefix("svg:").and_then(|n| n.parse::<usize>().ok()) {
                if let Some(img) = doc.svgs.get(n).and_then(|m| crate::image::decode_file("ichki.svg", m.as_bytes())) {
                    images.push((src.clone(), shrink(img, 1200)));
                }
                continue;
            }
            if let Some(rest) = src.strip_prefix("data:") {
                let (meta, data) = rest.split_once(',').unwrap_or((rest, ""));
                let bytes = if meta.ends_with(";base64") { base64_decode(data) } else { crate::js::url_decode(data).into_bytes() };
                let ext = if meta.contains("svg") { "a.svg" } else if meta.contains("png") { "a.png" } else if meta.contains("gif") { "a.gif" } else if meta.contains("jpeg") || meta.contains("jpg") { "a.jpg" } else { "a.bin" };
                if let Some(img) = crate::image::decode_file(ext, &bytes).or_else(|| crate::image::decode(&bytes)) {
                    // CSS fon rasmi (SVG): tabiiy ölçamda (naqş plitkalari 1000 px ga çözilmasin)
                    let img = match crate::image::svg::intrinsic(&bytes).filter(|_| ext == "a.svg" && doc.bgurls.contains(&src)) {
                        Some((w, h)) if w.max(h) < img.w.max(img.h) => make_thumb(&img, w.max(h)),
                        _ => img,
                    };
                    images.push((src.clone(), shrink(img, 1200)));
                }
                continue;
            }
            let full = crate::net::http::join(&final_url, &src);
            if let Ok((d, _, fu)) = web_bytes(&full, None) {
                if d.len() < 4 * 1024 * 1024 {
                    let nm = fu.rsplit('/').next().unwrap_or("rasm").split('?').next().unwrap_or("rasm");
                    if let Some(img) = crate::image::decode_file(nm, &d).or_else(|| crate::image::decode(&d)) {
                        let img = match crate::image::svg::intrinsic(&d).filter(|_| nm.ends_with(".svg") && doc.bgurls.contains(&src)) {
                            Some((w, h)) if w.max(h) < img.w.max(img.h) => make_thumb(&img, w.max(h)),
                            _ => img,
                        };
                        images.push((src.clone(), shrink(img, 1200)));
                    }
                }
            }
        }
        // <video> manbalari va posterlari
        for v in doc.videos.iter().take(4) {
            if !v.poster.is_empty() && !images.iter().any(|(s, _)| *s == v.poster) {
                let full = crate::net::http::join(&final_url, &v.poster);
                if let Ok((d, _, fu)) = web_bytes(&full, None) {
                    let nm = fu.rsplit('/').next().unwrap_or("poster").split('?').next().unwrap_or("poster");
                    if let Some(img) = crate::image::decode_file(nm, &d).or_else(|| crate::image::decode(&d)) {
                        images.push((v.poster.clone(), shrink(img, 1200)));
                    }
                }
            }
            if v.src.is_empty() || videos.iter().any(|(s, _): &(String, Vec<u8>)| *s == v.src) {
                continue;
            }
            let bytes = if let Some(rest) = v.src.strip_prefix("data:") {
                let (meta, data) = rest.split_once(',').unwrap_or((rest, ""));
                Some(if meta.ends_with(";base64") { base64_decode(data) } else { crate::js::url_decode(data).into_bytes() })
            } else {
                web_bytes(&crate::net::http::join(&final_url, &v.src), None).ok().map(|r| r.0)
            };
            if let Some(b) = bytes.filter(|b| b.len() < 24 * 1024 * 1024) {
                videos.push((v.src.clone(), b));
            }
        }
        // @font-face shriftlari: yuklanib, oila nomi bilan röyxatga olinadi
        for (fam, url, bold, italic) in crate::css::font_faces(&doc.rules).into_iter().take(8) {
            let bytes = if let Some(rest) = url.strip_prefix("data:") {
                let (meta, data) = rest.split_once(',').unwrap_or((rest, ""));
                Some(if meta.ends_with(";base64") { base64_decode(data) } else { crate::js::url_decode(data).into_bytes() })
            } else {
                web_bytes(&crate::net::http::join(&final_url, &url), None).ok().map(|r| r.0)
            };
            if let Some(b) = bytes.filter(|b| b.len() < 8 * 1024 * 1024) {
                gfx::ttf::register(crate::css::name_hash(&fam), bold, italic, &b);
            }
        }
        doc
    } else if ct.starts_with("image/") {
        match crate::image::decode_file(name, &bytes).or_else(|| crate::image::decode(&bytes)) {
            Some(img) => {
                let src = alloc::format!("<title>{}</title><img src=\"{}\">", name, final_url);
                images.push((final_url.clone(), shrink(img, 1600)));
                crate::html::parse(&src)
            }
            None => error_doc("Rasmni oçib bölmadi", name),
        }
    } else if ct.starts_with("text/") || ct.contains("json") || ct.contains("javascript") || ct.contains("xml") {
        crate::html::plain(&String::from_utf8_lossy(&bytes))
    } else {
        // Boşqa fayl — Yuklamalar papkasiga
        use crate::abi::{OPEN_CREATE, OPEN_TRUNCATE, OPEN_WRITE};
        let dir = if fs::list("~/Yuklamalar").is_ok() { "~/Yuklamalar" } else { "~" };
        let path = unique_dest(&path_join(dir, if name.is_empty() { "yuklama" } else { name }));
        match fs::open(&path, OPEN_CREATE | OPEN_TRUNCATE | OPEN_WRITE).and_then(|id| fs::write(id, Some(0), &bytes)) {
            Ok(_) => {
                let _ = fs::commit();
                notify("Yuklab olindi", &alloc::format!("{} · {} KB", path, bytes.len() / 1024), 0x2fbf5f);
                crate::html::parse(&alloc::format!(
                    "<title>Yuklab olindi</title><h1>Fayl yuklab olindi</h1><p><b>{}</b></p><p>Turi: {} · {} KB</p><p>Saqlandi: <code>{}</code></p>",
                    name, ct, bytes.len() / 1024, path
                ))
            }
            Err(e) => error_doc("Saqlab bölmadi", &alloc::format!("{:?}", e)),
        }
    };
    let ms = crate::timer::uptime_ms().saturating_sub(t0);
    let status = if final_url.contains("://") && !final_url.starts_with("zamin:") {
        alloc::format!(
            "{} KB · {} ms{}{}",
            bytes.len() / 1024,
            ms,
            if final_url.starts_with("https") { " · TLS 1.3" } else { "" },
            if images.is_empty() { String::new() } else { alloc::format!(" · {} rasm", images.len()) }
        )
    } else if final_url.starts_with("zamin:") {
        String::from("Ichki sahifa")
    } else {
        alloc::format!("Fayl · {} bayt", bytes.len())
    };
    WebRes { doc, url: final_url, status, images, scripts, raw: None, videos }
}

extern "C" fn web_worker(_: usize) {
    loop {
        let job = {
            let mut q = WEB_Q.lock();
            q.iter_mut().find(|j| !j.taken).map(|j| {
                j.taken = true;
                (j.id, j.url.clone(), j.post.clone(), j.raw.clone())
            })
        };
        match job {
            Some((id, url, post, raw)) => {
                let res = match raw {
                    Some((m, b)) => WebRes {
                        doc: Doc::empty(),
                        url: url.clone(),
                        status: String::new(),
                        images: Vec::new(),
                        scripts: Vec::new(),
                        raw: Some(web_raw(&m, &url, b.as_deref())),
                        videos: Vec::new(),
                    },
                    None => web_load(&url, post.as_deref()),
                };
                let mut q = WEB_Q.lock();
                if let Some(j) = q.iter_mut().find(|j| j.id == id) {
                    j.result = Some(res);
                }
            }
            None => task::sleep_ms(25),
        }
    }
}

fn web_new() -> Box<Web> {
    Box::new(Web {
        url: String::new(),
        doc: Doc::empty(),
        scroll: 0,
        hist: Vec::new(),
        status: String::new(),
        editing: false,
        edit: String::new(),
        loading: None,
        images: Vec::new(),
        js: None,
        console: false,
        t0: 0,
        focus: None,
        fetches: Vec::new(),
        select_open: None,
        refresh: None,
        anchor: None,
        scripts: Vec::new(),
        media_key: (0, 0),
        hover_rules: false,
        vbytes: Vec::new(),
        players: Vec::new(),
        vt_last: 0,
    })
}

/// Natijani oynaga qöllaydi va skriptlarni bajaradi.
fn web_apply(win: &mut Window, res: WebRes) {
    let w = win.web.get_or_insert_with(web_new);
    apply_web(w, res);
    web_title(win);
}

fn apply_web(w: &mut Web, res: WebRes) {
    apply_web_ex(w, res, false);
}

/// `quiet` — @media qayta tahlili: tarix va ogohlantiriş (alert) xabarlari takrorlanmaydi.
fn apply_web_ex(w: &mut Web, res: WebRes, quiet: bool) {
    let old_videos = core::mem::take(&mut w.doc.videos);
    w.doc = res.doc;
    if quiet {
        // @media qayta tahlili: ijro holati saqlanadi
        for (k, v) in w.doc.videos.iter_mut().enumerate() {
            if let Some(o) = old_videos.get(k).filter(|o| o.src == v.src) {
                let (el, canvas) = (v.el, v.canvas);
                *v = o.clone();
                v.el = el;
                v.canvas = canvas;
            }
        }
    } else {
        sound_stop_if_video(w);
        w.players.clear();
        w.vbytes = res.videos;
    }
    w.media_key = (0, 0);
    w.hover_rules = w.doc.rules.iter().any(|r| crate::css::hover_kind(r) != (false, false));
    w.scripts = res.scripts.clone();
    w.url = res.url;
    w.images = res.images;
    w.scroll = 0;
    w.loading = None;
    w.focus = None;
    w.fetches.clear();
    w.select_open = None;
    w.anchor = w.url.split_once('#').map(|(_, f)| String::from(f)).filter(|f| !f.is_empty());
    let tg = w.anchor.clone().unwrap_or_default();
    w.doc.set_target(&tg);
    w.refresh = w.doc.refresh.clone().map(|(secs, u)| {
        let target = if u.is_empty() { w.url.clone() } else { crate::net::http::join(&w.url, &u) };
        (crate::timer::uptime_ms() + secs as u64 * 1000, target)
    });
    let mut eng = crate::js::Engine::new();
    eng.url = w.url.clone();
    eng.fetch_hook = Some(web_raw); // await fetch(...) — joyida
    let now = crate::timer::uptime_ms();
    if !quiet && !w.url.starts_with("zamin://tarix") {
        let t = time::now();
        let title = if w.doc.title.is_empty() { w.url.clone() } else { w.doc.title.clone() };
        let mut h = WEB_HIST.lock();
        h.retain(|(u, _, _)| *u != w.url);
        h.push((w.url.clone(), title, alloc::format!("{:02}:{:02}", t.hour, t.minute)));
        if h.len() > 50 {
            h.remove(0);
        }
    }
    // Oddiy skriptlar avval, modullar (defer kabi) — keyin
    for s in res.scripts.iter().filter(|s| !s.starts_with("\u{1}module:")) {
        let _ = eng.run(s, &mut w.doc, now);
    }
    for s in res.scripts.iter().filter_map(|s| s.strip_prefix("\u{1}module:")) {
        let (u, code) = s.split_once('\n').unwrap_or((s, ""));
        let _ = eng.run_module(code, u, &mut w.doc, now);
    }
    // Sahifa tayyor: DOMContentLoaded (hujjat), load (oyna)
    if !res.scripts.is_empty() {
        eng.fire(crate::js::TGT_DOC, "DOMContentLoaded", &[], &mut w.doc, now);
        eng.fire(crate::js::TGT_WIN, "load", &[], &mut w.doc, now);
    }
    for a in eng.alerts.drain(..) {
        if !quiet {
            notify("Sahifa xabari", &a, 0x2f88ff);
        }
    }
    let js_info = if res.scripts.is_empty() {
        String::new()
    } else if eng.errors > 0 {
        alloc::format!(" · JS: {} xato (F12)", eng.errors)
    } else {
        alloc::format!(" · JS: {} skript", res.scripts.len())
    };
    w.status = alloc::format!("{}{}", res.status, js_info);
    w.js = Some(eng);
    web_video_init(w);
}

/// Sahifa ölçami özgargan bölsa: kö'riş maydoni (CSS px) yangilanadi, @media qoidalari holati
/// özgarsa — hujjat qayta tahlil qilinadi (skriptlar qayta bajariladi, aylantiriş saqlanadi).
fn web_media(win: &mut Window) -> bool {
    let (_, _, _, _, (_, _, pw, ph)) = web_geo(win);
    let Some(web) = win.web.as_mut() else { return false };
    let key = (pw, ph);
    if web.media_key == key {
        return false;
    }
    web.media_key = key;
    let k = (small() * 11 / 10) as f32 / 16.0;
    crate::css::set_viewport(pw.saturating_sub(body()) as f32 / k, ph as f32 / k);
    if web.doc.media_on.is_empty() || crate::css::media_state(&web.doc.rules) == web.doc.media_on {
        return false;
    }
    let doc = crate::html::parse_with(&web.doc.src, &web.doc.extra_css);
    let (scroll, status, refresh, focus) = (web.scroll, web.status.clone(), web.refresh.clone(), web.focus);
    let res = WebRes { doc, url: web.url.clone(), status: String::new(), images: core::mem::take(&mut web.images), scripts: core::mem::take(&mut web.scripts), raw: None, videos: Vec::new() };
    apply_web_ex(web, res, true);
    web.scroll = scroll;
    web.status = status;
    web.refresh = refresh;
    web.anchor = None;
    web.focus = focus.filter(|&f| f < web.doc.inputs.len());
    web.media_key = key;
    true
}

/// :hover — siçqonça ostidagi sahifa elementi (va ajdodlari) uçun uslub qayta qöllanadi.
fn web_hover(win: &mut Window, cx: usize, cy: usize) -> bool {
    let (_, _, _, _, (px0, py0, pw, ph)) = web_geo(win);
    let Some(web) = win.web.as_mut() else { return false };
    let wants = web.js.as_ref().is_some_and(|e| e.wants("mouseover") || e.wants("mouseout") || e.wants("mouseenter") || e.wants("mouseleave") || e.wants("mousemove"));
    if !web.hover_rules && !wants {
        return false;
    }
    let mut pos = (0.0, 0.0);
    let inside = cx >= px0 && cx < px0 + pw && cy >= py0 && cy < py0 + ph && web.select_open.is_none();
    let el = if inside {
        let (items, _, total) = web_layout(web, pw.saturating_sub(body()));
        let sc = web.scroll.min(total.saturating_sub(ph));
        let (x, y) = (cx - px0, cy - py0 + sc);
        pos = (x as f64, (cy - py0) as f64);
        items.iter().rev().find(|i| i.el != NO_EL && i.fx & crate::html::FX_NOPTR == 0 && x >= i.x && x < i.x + i.w && y >= i.y && y < i.y + i.h).map(|i| i.el).unwrap_or(NO_EL)
    } else {
        NO_EL
    };
    let mut changed = if web.hover_rules { web.doc.set_hover(el) } else { false };
    if wants {
        if let Some(eng) = web.js.as_mut() {
            let errs = eng.errors;
            let n = web.doc.blocks.len();
            eng.pointer_move(if el == NO_EL { usize::MAX } else { el as usize }, pos.0, pos.1, &mut web.doc, crate::timer::uptime_ms());
            changed |= eng.errors != errs || web.doc.blocks.len() != n || true;
        }
    }
    changed
}

fn web_title(win: &mut Window) {
    if let Some(w) = &win.web {
        let title = if w.doc.title.is_empty() { w.url.clone() } else { w.doc.title.clone() };
        win.title = alloc::format!("{} — Zamin Brauzer", title);
    }
}

// --- Tablar ---
fn tab_count(win: &Window) -> usize {
    win.web_tabs.len() + 1
}

/// k-tabga ötiş (faol tab boşqalari orasiga qaytadi).
fn tab_switch(win: &mut Window, k: usize) {
    if k == win.tab || k >= tab_count(win) {
        return;
    }
    let Some(cur) = win.web.take() else { return };
    let mut all = core::mem::take(&mut win.web_tabs);
    all.insert(win.tab.min(all.len()), cur);
    win.web = Some(all.remove(k));
    win.web_tabs = all;
    win.tab = k;
    web_title(win);
}

fn tab_new(win: &mut Window, url: &str) {
    if let Some(cur) = win.web.take() {
        let at = win.tab.min(win.web_tabs.len());
        win.web_tabs.insert(at, cur);
    }
    win.tab = win.web_tabs.len();
    web_go(win, url, false);
}

/// Faol tabni yopadi. Oxirgi tab bölsa — false (oyna yopilsin).
fn tab_close(win: &mut Window) -> bool {
    if win.web_tabs.is_empty() {
        return false;
    }
    let k = win.tab.min(win.web_tabs.len() - 1);
    win.web = Some(win.web_tabs.remove(k));
    win.tab = k;
    web_title(win);
    true
}

/// Tablar paneli: (y, balandlik, [(x, w)], "+" x).
fn tab_geo(win: &Window) -> (usize, usize, Vec<(usize, usize)>, usize) {
    let u = body();
    let y = win.y + title_h();
    let h = u * 3 / 2;
    let n = tab_count(win);
    let avail = win.w.saturating_sub(u * 3);
    let tw = (avail / n).min(u * 11).max(u * 3);
    let tabs = (0..n).map(|k| (win.x + u / 3 + k * tw, tw)).collect();
    (y, h, tabs, win.x + u / 3 + n * tw + u / 4)
}

fn draw_tabs(win: &Window) {
    let u = body();
    let (y, h, tabs, plus) = tab_geo(win);
    fill_rect(win.x + 1, y, win.w.saturating_sub(2), h, 0x1a2030);
    for (k, &(x, w)) in tabs.iter().enumerate() {
        let web = if k == win.tab { win.web.as_deref() } else { win.web_tabs.get(if k < win.tab { k } else { k - 1 }).map(|b| &**b) };
        let Some(web) = web else { continue };
        let active = k == win.tab;
        if active {
            gfx::fill_round_rect(x, y + 3, w - 2, h - 3, u / 3, WIN_BODY);
            fill_rect(x, y + h - u / 3, w - 2, u / 3, WIN_BODY);
        } else {
            fill_rect(x + w - 2, y + u / 3, 1, h - u * 2 / 3, 0x34405a);
        }
        let t = if web.doc.title.is_empty() { web.url.clone() } else { web.doc.title.clone() };
        let px = small() * 4 / 5;
        let lbl = fit_text(&t, w.saturating_sub(u * 2), px);
        let tx = x + u / 2;
        if web.loading.is_some() {
            gfx::fill_circle(tx + 3, y + h / 2 + 1, 3, accent());
        }
        gfx::draw_text(tx + if web.loading.is_some() { 9 } else { 0 }, y + (h - px) / 2 + 1, &lbl, if active { 0xeef3fa } else { 0x8696ac }, px);
        // yopiş belgisi
        let (cx, cy) = ((x + w - u * 3 / 4) as f32, (y + h / 2 + 1) as f32);
        let d = u as f32 / 5.0;
        seg(cx - d, cy - d, cx + d, cy + d, 1.1, 0x8696ac);
        seg(cx - d, cy + d, cx + d, cy - d, 1.1, 0x8696ac);
    }
    let (pc, pm) = ((plus + u / 2) as f32, (y + h / 2 + 1) as f32);
    let d = u as f32 / 3.5;
    seg(pc - d, pm, pc + d, pm, 1.3, 0xaebccf);
    seg(pc, pm - d, pc, pm + d, 1.3, 0xaebccf);
}

/// Tablar paneliga bosiş. Natija: Some(true) — işlandi, Some(false) — oxirgi tab yopildi (oynani yopiş).
fn tabs_click(win: &mut Window, cx: usize, cy: usize) -> Option<bool> {
    let u = body();
    let (y, h, tabs, plus) = tab_geo(win);
    if cy < y || cy >= y + h {
        return None;
    }
    if cx >= plus && cx < plus + u {
        tab_new(win, "zamin://bosh");
        return Some(true);
    }
    for (k, &(x, w)) in tabs.iter().enumerate() {
        if cx >= x && cx < x + w {
            if cx + u + u / 4 >= x + w {
                // × — yopiş
                tab_switch(win, k);
                return Some(tab_close(win));
            }
            tab_switch(win, k);
            return Some(true);
        }
    }
    Some(true)
}

fn web_go(win: &mut Window, url: &str, push: bool) {
    web_go_ex(win, url, push, None);
}

/// Yuklaş: `post` — forma tanasi (POST usuli).
fn web_go_ex(win: &mut Window, url: &str, push: bool, post: Option<String>) {
    let mut url = String::from(url.trim());
    if !url.contains("://") && !url.starts_with('~') && !url.starts_with('/') && !url.starts_with("file:") && !url.starts_with("zamin:") {
        url = alloc::format!("http://{}", url);
    }
    let w = win.web.get_or_insert_with(web_new);
    if push && !w.url.is_empty() && w.url != url {
        w.hist.push(w.url.clone());
    }
    w.editing = false;
    if post.is_none() && (builtin_page(&url).is_some() || url.starts_with("zamin:")) {
        let res = web_load(&url, None);
        web_apply(win, res);
        return;
    }
    // Fonda yuklaymiz — ekran qotmaydi
    if !WEB_WORKER.swap(true, Ordering::Relaxed) {
        let _ = task::spawn_kernel("brauzer", web_worker, 0);
    }
    let id = WEB_NEXT.fetch_add(1, Ordering::Relaxed);
    {
        let mut q = WEB_Q.lock();
        q.retain(|j| !(j.result.is_some() && j.id < id.saturating_sub(8)));
        q.push(WebJob { id, url: url.clone(), taken: false, result: None, post, raw: None });
    }
    w.loading = Some(id);
    w.t0 = crate::timer::uptime_ms();
    w.url = url.clone();
    w.status = alloc::format!("Yuklanmoqda… {}", url);
}

/// GUI sikli: tayyor yuklaşlar va JS taymerlari. Özgariş bölsa — true.
/// CSS animatsiyalari uçun oxirgi qayta çiziş vaqti (ms).
static WEB_ANIM_T: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

fn web_poll(windows: &mut [Window]) -> bool {
    let mut changed = false;
    let now = crate::timer::uptime_ms();
    for win in windows.iter_mut().filter(|w| w.kind == Kind::Browser) {
        // <video> ijrosi
        if !win.hidden {
            if let Some(w) = win.web.as_mut().filter(|w| w.loading.is_none()) {
                if web_video_tick(w, now) {
                    changed = true;
                }
            }
        }
        // CSS animation / transition: ~30 kadr/s qayta çiziş (faqat davom etayotgan bölsa)
        if !win.hidden && win.web.as_ref().is_some_and(|w| w.loading.is_none()) && now.wrapping_sub(WEB_ANIM_T.load(Ordering::Relaxed)) >= 33 && win.web.as_ref().is_some_and(|w| web_animating(w)) {
            WEB_ANIM_T.store(now, Ordering::Relaxed);
            changed = true;
        }
        // Nofaol tablarda tugagan yuklaşlar
        for t in win.web_tabs.iter_mut() {
            if let Some(id) = t.loading {
                let res = {
                    let mut q = WEB_Q.lock();
                    q.iter().position(|j| j.id == id && j.result.is_some()).map(|k| q.remove(k).result.unwrap())
                };
                if let Some(r) = res {
                    let mut tmp = core::mem::replace(t, web_new());
                    apply_web(&mut tmp, r);
                    *t = tmp;
                    changed = true;
                }
            }
        }
        // JS fetch(): yangi sörovlarni navbatga, tayyorlarini promise larga
        if let Some(w) = win.web.as_mut().filter(|w| w.loading.is_none()) {
            if let Some(eng) = w.js.as_mut() {
                for (fid, method, url, body) in core::mem::take(&mut eng.fetch_out) {
                    if !WEB_WORKER.swap(true, Ordering::Relaxed) {
                        let _ = task::spawn_kernel("brauzer", web_worker, 0);
                    }
                    let id = WEB_NEXT.fetch_add(1, Ordering::Relaxed);
                    let full = crate::net::http::join(&w.url, &url);
                    WEB_Q.lock().push(WebJob { id, url: full, taken: false, result: None, post: None, raw: Some((method, body)) });
                    w.fetches.push((id, fid));
                }
                let mut k = 0;
                while k < w.fetches.len() {
                    let (jid, fid) = w.fetches[k];
                    let done = {
                        let mut q = WEB_Q.lock();
                        q.iter().position(|j| j.id == jid && j.result.is_some()).map(|p| q.remove(p).result.unwrap())
                    };
                    match done {
                        Some(r) => {
                            w.fetches.remove(k);
                            eng.fetch_done(fid, r.raw.unwrap_or(Err(String::from("javob yöq"))), &mut w.doc);
                            for a in eng.alerts.drain(..) {
                                notify("Sahifa xabari", &a, 0x2f88ff);
                            }
                            changed = true;
                        }
                        None => k += 1,
                    }
                }
            }
        }
        // #yakor va <meta refresh>
        if let Some(f) = win.web.as_mut().and_then(|w| w.anchor.take()) {
            web_anchor(win, &f);
            changed = true;
        }
        if let Some((at, u)) = win.web.as_ref().and_then(|w| w.refresh.clone()) {
            if now >= at {
                if let Some(w) = win.web.as_mut() {
                    w.refresh = None;
                }
                web_go(win, &u, true);
                changed = true;
            }
        }
        let Some(id) = win.web.as_ref().and_then(|w| w.loading) else {
            let mut scroll_to = None;
            if let Some(w) = win.web.as_mut() {
                if let Some(eng) = w.js.as_mut() {
                    let a = eng.tick(&mut w.doc, now);
                    let b = eng.net_poll(&mut w.doc, now);
                    let c = eng.geom_tick(&mut w.doc, now);
                    if a || b || c {
                        changed = true;
                        for a in eng.alerts.drain(..) {
                            notify("Sahifa xabari", &a, 0x2f88ff);
                        }
                    }
                    scroll_to = eng.scroll_req.take();
                }
            }
            if let Some(y) = scroll_to {
                let k = ((small() * 11 / 10) as f32 / 16.0).max(0.1);
                if let Some(w) = win.web.as_mut() {
                    w.scroll = (y * k) as usize;
                }
                changed = true;
            }
            continue;
        };
        let res = {
            let mut q = WEB_Q.lock();
            q.iter().position(|j| j.id == id && j.result.is_some()).map(|k| q.remove(k).result.unwrap())
        };
        match res {
            Some(r) => {
                web_apply(win, r);
                changed = true;
            }
            None => {
                // aylanuvçi körsatkiç uçun qayta chizamiz
                if now.wrapping_sub(win.play_t) >= 120 {
                    win.play_t = now;
                    changed = true;
                }
            }
        }
    }
    changed
}

/// Brauzer geometriyasi: (asboblar y, balandligi, tugmalar x[3], manzil (x,y,w,h), sahifa (x,y,w,h)).
fn web_geo(win: &Window) -> (usize, usize, [usize; 3], (usize, usize, usize, usize), (usize, usize, usize, usize)) {
    let u = body();
    let top = win.y + title_h() + u * 3 / 2; // tablar paneli ostida
    let bh = u * 3 / 2;
    let by = top + u / 3;
    let b0 = win.x + u / 2;
    let step = bh + u / 4;
    let btns = [b0, b0 + step, b0 + step * 2];
    let ax = b0 + step * 3 + u / 4;
    let addr = (ax, by, (win.x + win.w).saturating_sub(ax + u / 2), bh);
    let ptop = by + bh + u / 3 + 1;
    let foot = small() + u / 2;
    let page = (win.x + 1, ptop, win.w.saturating_sub(2), (win.y + win.h).saturating_sub(ptop + foot));
    (by, bh, btns, addr, page)
}

fn luma(c: Color) -> u32 {
    (((c >> 16) & 0xff) * 3 + ((c >> 8) & 0xff) * 6 + (c & 0xff)) / 10
}

/// Sahifa ranglari: (fon, matn, havola, kod, sarlavha).
fn web_palette(doc: &Doc) -> (Color, Color, Color, Color, Color) {
    let bg = doc.bg.unwrap_or(0x161b26);
    let dark = luma(bg) < 128;
    let text = doc.color.unwrap_or(if dark { 0xd3dbe6 } else { 0x1d1d1f });
    if dark { (bg, text, 0x5aa9ff, 0xffc777, doc.color.unwrap_or(OQ)) } else { (bg, text, 0x0b57d0, 0xa3501a, doc.color.unwrap_or(0x000000)) }
}

/// Bezak: töğriburçak (to'ldirilgan va/yoki çegarali, yumaloq burçakli).
#[derive(Clone, Copy)]
struct Deco {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    fill: Option<Color>,
    radius: [f32; 4], // ekran px (manfiy — foiz), çizişda css::radius_px bilan butun songa
    bw: usize,
    bc: Color,
    grad: Option<crate::css::Grad>,
    // box-shadow (ekran px): dx, dy, blur, spread, rang, alfa
    shadow: Option<(i32, i32, usize, i32, Color, u8)>,
    clip: Option<(usize, usize, usize, usize)>, // overflow: hidden — qirqiş sohasi
    alpha: u8,                                  // opacity (255 — şaffof emas)
    z: i16,                                     // z-index qatlami
    ser: u32,                                   // konteyner elementi seriyasi (0 — yöq): effektlar uçun
    rot: f32,                                   // transform: rotate (gradus) — to'ldirilgan quti burilib çiziladi
    bside: u8,                                  // çegara tomonlari (15 — hammasi)
    // background-image: (rasm raqami web.images da, parametrlar; size 3 — eni ekran px da)
    bgimg: Option<(u16, crate::css::BgImg)>,
    bsty: u8, // border-style: 0 — solid, 1 — dashed, 2 — dotted
    ol: Option<(i32, usize, Color, u8)>, // outline: (offset, eni, rang, uslub) — ekran px
    bdf: u8,   // backdrop-filter: blur radiusi (ekran px)
    blend: u8, // mix-blend-mode (css::BL_*)
    kx: f32,   // transform: skew (gradus)
    ky: f32,
    pd: f32, // perspective (ekran px; 0 — yöq)
    rx: f32, // rotateX / rotateY (gradus) — trapetsiya proyeksiyasi uçun
    ry: f32,
}

fn dfill(x: usize, y: usize, w: usize, h: usize, c: Color) -> Deco {
    Deco { x, y, w, h, fill: Some(c), radius: [0.0; 4], bw: 0, bc: 0, grad: None, shadow: None, clip: None, alpha: 255, z: 0, ser: 0, rot: 0.0, bside: 15, bgimg: None, bsty: 0, ol: None, bdf: 0, blend: 0, kx: 0.0, ky: 0.0, pd: 0.0, rx: 0.0, ry: 0.0 }
}

/// Animatsiya kadrlari orasidagi qiymat: `get` berilgan kadrlar (yöq bölsa — `base` 0% / 100% da).
fn kf_sample<T: Copy>(frames: &[crate::html::KfFrame], p: f32, get: impl Fn(&crate::html::KfFrame) -> Option<T>, base: T, lerp: impl Fn(&T, &T, f32) -> T, ease: &crate::css::Ease) -> T {
    let mut a = (0.0f32, base, *ease);
    let mut b: Option<(f32, T)> = None;
    for f in frames {
        if let Some(v) = get(f) {
            if f.at <= p {
                a = (f.at, v, f.ease.unwrap_or(*ease));
            } else {
                b = Some((f.at, v));
                break;
            }
        }
    }
    let (bt, bv) = b.unwrap_or((1.0, base));
    if bt <= a.0 {
        return a.1;
    }
    lerp(&a.1, &bv, crate::css::ease_at(&a.2, (p - a.0) / (bt - a.0)))
}

/// Animatsiya holati `t` ms da (boşlanişdan): qiymat (yöq — ta'sirsiz) va hali davom etyaptimi.
fn anim_at(an: &crate::css::Anim, kf: &crate::html::Kf, t: i64, base: &crate::html::FxV) -> (Option<crate::html::FxV>, bool) {
    use crate::html::FxV;
    if an.dur == 0 || kf.frames.is_empty() {
        return (None, false);
    }
    let t = if an.paused { an.delay.max(0) as i64 } else { t } - an.delay as i64;
    let d = an.dur as f32;
    let (iter, frac, running) = if t < 0 {
        if an.fill & 1 == 0 {
            return (None, true);
        }
        (0.0, 0.0, true)
    } else {
        let tf = t as f32;
        let total = an.iter * d;
        if an.iter.is_finite() && tf >= total {
            if an.fill & 2 == 0 {
                return (None, false);
            }
            let it = if an.iter <= 0.0 { 0.0 } else { let f = an.iter - (an.iter as i64 as f32); if f == 0.0 { an.iter - 1.0 } else { an.iter as i64 as f32 } };
            let fr = if an.iter <= 0.0 { 0.0 } else { let f = an.iter - (an.iter as i64 as f32); if f == 0.0 { 1.0 } else { f } };
            (it, fr, false)
        } else {
            let it = (tf / d) as i64 as f32;
            (it, (tf - it * d) / d, true)
        }
    };
    let odd = (iter as i64) % 2 == 1;
    let rev = match an.dir {
        1 => true,
        2 => odd,
        3 => !odd,
        _ => false,
    };
    let p = if rev { 1.0 - frac } else { frac };
    let fr = &kf.frames;
    let col = |x: &Option<u32>, y: &Option<u32>, t: f32| match (x, y) {
        (Some(x), Some(y)) => Some(crate::html::mix_rgb(*x, *y, t)),
        _ => if t < 0.5 { *x } else { *y },
    };
    let v = FxV {
        tf: kf_sample(fr, p, |f| f.tf, base.tf, |a, b, t| crate::css::Tf::lerp(a, b, t), &an.ease),
        op: kf_sample(fr, p, |f| f.op, base.op, |a, b, t| a + (b - a) * t, &an.ease),
        color: kf_sample(fr, p, |f| f.color.map(Some), base.color, col, &an.ease),
        bg: kf_sample(fr, p, |f| f.bg.map(Some), base.bg, col, &an.ease),
    };
    (Some(v), running)
}

/// Effektli elementning joriy holati: (qiymat, animatsiya / transition davom etyaptimi).
fn fx_state(web: &Web, f: &crate::html::ElFx, now: u64) -> (crate::html::FxV, bool) {
    let mut v = f.to;
    let mut active = false;
    if let Some(tr) = f.tr {
        let el = now.saturating_sub(f.t0) as f32 - tr.delay as f32;
        let t = el / tr.dur.max(1) as f32;
        if t < 1.0 && f.from != f.to {
            v = crate::html::FxV::lerp(&f.from, &f.to, crate::css::ease_at(&tr.ease, t.max(0.0)));
            active = true;
        }
    }
    if let Some(an) = f.an {
        if let Some(kf) = web.doc.kf.iter().find(|k| k.name == an.name) {
            let (av, run) = anim_at(&an, kf, now as i64 - f.t0 as i64, &v);
            if let Some(av) = av {
                v = av;
            }
            active |= run && !an.paused;
        }
    }
    (v, active)
}

/// Sahifada hozir davom etayotgan animatsiya / transition bormi (qayta çiziş kerakmi).
/// Sahifadagi videoni tanlaş ovozini töxtatadi (sahifa yopilganda / almaşganda).
fn sound_stop_if_video(w: &Web) {
    if w.players.iter().flatten().any(|p| p.sound) {
        crate::audio::sound::stop();
    }
}

/// <video> ijroçilarini yaratadi (manba baytlari yuklangan bölsa) va birinçi kadrni çizadi.
fn web_video_init(w: &mut Web) {
    let n = w.doc.videos.len();
    w.players.resize_with(n, || None);
    for k in 0..n {
        if w.players[k].is_some() || w.doc.videos[k].state == 2 {
            continue;
        }
        let src = w.doc.videos[k].src.clone();
        let bytes = w.vbytes.iter().find(|(s, _)| *s == src).map(|(_, b)| b.clone());
        let player = bytes.and_then(crate::video::Player::open);
        let v = &mut w.doc.videos[k];
        match player {
            Some(p) => {
                v.state = 1;
                v.dur_ms = p.duration_ms;
                v.vw = p.w as u16;
                v.vh = p.h as u16;
                if v.autoplay {
                    v.playing = true;
                    v.dirty = true;
                }
                w.players[k] = Some(VPlay { p, t0: 0, last_tu: 0, sound: false, was_playing: false });
            }
            None => v.state = 2,
        }
        let el = v.el as usize;
        if let Some(eng) = w.js.as_mut() {
            let now = crate::timer::uptime_ms();
            let ev = if w.doc.videos[k].state == 1 { ["loadedmetadata", "loadeddata", "canplay"] } else { ["error", "", ""] };
            for e in ev.iter().filter(|e| !e.is_empty()) {
                eng.fire(el, e, &[], &mut w.doc, now);
            }
        }
        web_video_paint(w, k);
    }
}

/// Video tiki: ijro vaqti, kadrlar, hodisalar (play, pause, timeupdate, ended), ovoz.
fn web_video_tick(w: &mut Web, now: u64) -> bool {
    if w.players.is_empty() || now.wrapping_sub(w.vt_last) < 30 {
        return false;
    }
    w.vt_last = now;
    let mut changed = false;
    for k in 0..w.players.len().min(w.doc.videos.len()) {
        let mut events: Vec<&str> = Vec::new();
        let Some(vp) = w.players[k].as_mut() else { continue };
        let v = &mut w.doc.videos[k];
        let mut repaint = false;
        if v.dirty {
            v.dirty = false;
            if let Some(t) = v.seek.take() {
                let t = t.min(v.dur_ms);
                vp.p.seek(t);
                v.cur_ms = t;
                v.ended = false;
                vp.t0 = now.wrapping_sub(t);
                events.push("seeked");
                events.push("timeupdate");
                if vp.sound {
                    crate::audio::sound::stop();
                    vp.sound = false;
                }
                repaint = true;
            }
            if v.playing != vp.was_playing {
                vp.was_playing = v.playing;
                if v.playing {
                    if v.ended || v.cur_ms >= v.dur_ms {
                        vp.p.seek(0);
                        v.cur_ms = 0;
                        v.ended = false;
                    }
                    vp.t0 = now.wrapping_sub(v.cur_ms);
                    events.push("play");
                    events.push("playing");
                } else {
                    events.push("pause");
                    if vp.sound {
                        crate::audio::sound::stop();
                        vp.sound = false;
                    }
                }
                repaint = true;
            }
            if v.muted && vp.sound {
                crate::audio::sound::stop();
                vp.sound = false;
            }
        }
        if v.playing {
            let t = now.wrapping_sub(vp.t0);
            v.cur_ms = t.min(v.dur_ms.max(1));
            if !vp.sound && !v.muted {
                if let Some(c) = vp.p.audio.as_ref() {
                    crate::audio::sound::play(&c.samples, c.rate, c.channels, v.cur_ms as u32);
                    vp.sound = true;
                }
            }
            if vp.p.update(t) {
                repaint = true;
            }
            if now.wrapping_sub(vp.last_tu) >= 250 {
                vp.last_tu = now;
                events.push("timeupdate");
                repaint = true; // vaqt yozuvi
            }
            if t >= v.dur_ms && vp.p.at_end() {
                if v.looping {
                    vp.p.seek(0);
                    vp.t0 = now;
                    v.cur_ms = 0;
                    if vp.sound {
                        crate::audio::sound::stop();
                        vp.sound = false;
                    }
                } else {
                    v.playing = false;
                    vp.was_playing = false;
                    v.ended = true;
                    v.cur_ms = v.dur_ms;
                    if vp.sound {
                        crate::audio::sound::stop();
                        vp.sound = false;
                    }
                    events.push("pause");
                    events.push("ended");
                }
                repaint = true;
            }
        }
        let el = v.el as usize;
        if repaint {
            web_video_paint(w, k);
            changed = true;
        }
        if !events.is_empty() {
            if let Some(eng) = w.js.as_mut() {
                for e in events {
                    eng.fire(el, e, &[], &mut w.doc, now);
                }
            }
        }
    }
    changed
}

fn fmt_time(ms: u64) -> String {
    let s = ms / 1000;
    alloc::format!("{}:{:02}", s / 60, s % 60)
}

/// Video kadrini (yoki posterni) canvas ga çizadi: nisbat saqlanadi, boşqaruv paneli ustida.
fn web_video_paint(w: &mut Web, k: usize) {
    let Some(v) = w.doc.videos.get(k).cloned() else { return };
    let poster = if v.poster.is_empty() { None } else { w.images.iter().find(|(s, _)| *s == v.poster).map(|(_, i)| i) };
    let frame: Option<(&[u32], usize, usize)> = match w.players.get(k).and_then(|p| p.as_ref()) {
        Some(p) if !p.p.frame.is_empty() && !(poster.is_some() && !v.playing && v.cur_ms == 0 && !v.autoplay) => Some((&p.p.frame, p.p.w, p.p.h)),
        _ => poster.map(|i| (&i.px[..], i.w, i.h)),
    };
    let Some(cv) = w.doc.canvases.get_mut(v.canvas) else { return };
    let (cw, ch) = (cv.w, cv.h);
    for p in cv.px.iter_mut() {
        *p = 0xff000000;
    }
    if let Some((px, fw, fh)) = frame.filter(|f| f.1 > 0 && f.2 > 0 && f.0.len() >= f.1 * f.2) {
        // letterbox: nisbatni saqlab markazga
        let (dw, dh) = if cw * fh > ch * fw { (fw * ch / fh, ch) } else { (cw, fh * cw / fw) };
        let (ox, oy) = ((cw - dw.min(cw)) / 2, (ch - dh.min(ch)) / 2);
        for y in 0..dh.min(ch) {
            let sy = y * fh / dh.max(1);
            let row = &px[sy * fw..sy * fw + fw];
            let dst = (oy + y) * cw + ox;
            for x in 0..dw.min(cw) {
                cv.px[dst + x] = row[x * fw / dw.max(1)] | 0xff000000;
            }
        }
    }
    let blend = |c: u32, o: u32, a: u32| -> u32 {
        let ch = |s: u32| ((((o >> s) & 255) * a + ((c >> s) & 255) * (255 - a)) / 255) << s;
        0xff000000 | ch(16) | ch(8) | ch(0)
    };
    if v.state == 2 {
        cv.fill_text("Video formati qöllanmaydi", cw as f32 / 2.0, ch as f32 / 2.0, 14, 1, 2, 0xffffff, 255);
        cv.fill_text("(WebM VP8 / AVI MJPEG kutiladi)", cw as f32 / 2.0, ch as f32 / 2.0 + 18.0, 11, 1, 2, 0xbbbbbb, 255);
        return;
    }
    if v.state == 0 {
        cv.fill_text("Yuklanmoqda…", cw as f32 / 2.0, ch as f32 / 2.0, 13, 1, 2, 0xdddddd, 255);
    }
    // katta ▶ belgisi (to'xtatilgan va boşlanmagan)
    if !v.playing && v.state == 1 && (v.cur_ms == 0 || v.ended) {
        let (cx, cy) = (cw as i32 / 2, ch as i32 / 2);
        let r = (ch.min(cw) as i32 / 6).clamp(10, 40);
        for y in -r..=r {
            for x in -r..=r {
                let (px, py) = (cx + x, cy + y);
                if px < 0 || py < 0 || px as usize >= cw || py as usize >= ch || x * x + y * y > r * r {
                    continue;
                }
                let i = py as usize * cw + px as usize;
                let tri = x > -r / 3 - 2 && x < r / 2 && y.abs() * 3 < (r / 2 - x) * 2;
                cv.px[i] = if tri { 0xffffffff } else { blend(cv.px[i], 0x000000, 150) };
            }
        }
    }
    if !v.controls {
        return;
    }
    // boşqaruv paneli: ▶/❚❚, jarayon çizig'i, vaqt
    let bh = 24usize.min(ch);
    let y0 = ch - bh;
    for y in y0..ch {
        for x in 0..cw {
            let i = y * cw + x;
            cv.px[i] = blend(cv.px[i], 0x000000, 170);
        }
    }
    let cyb = y0 + bh / 2;
    for dy in 0..10usize {
        for dx in 0..10usize {
            let (x, y) = (8 + dx, cyb - 5 + dy);
            if x >= cw || y >= ch {
                continue;
            }
            let on = if v.playing { dx < 3 || (6..9).contains(&dx) } else { dy.abs_diff(5) * 2 <= 10 - dx };
            if on {
                cv.px[y * cw + x] = 0xffffffff;
            }
        }
    }
    let label = alloc::format!("{} / {}", fmt_time(v.cur_ms), fmt_time(v.dur_ms));
    let tw = crate::gfx::text_width(&label, 11);
    let (bx0, bx1) = (28usize, cw.saturating_sub(tw + 14));
    if bx1 > bx0 + 10 {
        let frac = if v.dur_ms > 0 { (v.cur_ms.min(v.dur_ms) as usize * (bx1 - bx0)) / v.dur_ms as usize } else { 0 };
        for x in bx0..bx1 {
            for y in cyb - 2..cyb + 2 {
                cv.px[y * cw + x] = if x - bx0 <= frac { 0xffff9500 } else { 0xff6a6a6a };
            }
        }
        let kx = bx0 + frac;
        for dy in 0..9usize {
            for dx in 0..9usize {
                let (x, y) = (kx + dx, cyb + dy);
                if dx.abs_diff(4) * dx.abs_diff(4) + dy.abs_diff(4) * dy.abs_diff(4) <= 16 && x >= 4 && x - 4 < cw && y >= 4 && y - 4 < ch {
                    cv.px[(y - 4) * cw + x - 4] = 0xffffffff;
                }
            }
        }
    }
    cv.fill_text(&label, cw as f32 - 6.0, cyb as f32, 11, 2, 2, 0xffffff, 255);
}

/// Video ustiga bosiş: panel jarayon çizig'ida — qidiriş, boşqa joyda — ijro / pauza.
fn web_video_click(w: &mut Web, k: usize, fx: f32, fy: f32) {
    let Some(v) = w.doc.videos.get_mut(k) else { return };
    if v.state != 1 {
        return;
    }
    let cw = w.doc.canvases.get(v.canvas).map(|c| c.w).unwrap_or(1) as f32;
    let ch = w.doc.canvases.get(v.canvas).map(|c| c.h).unwrap_or(1) as f32;
    let (x, y) = (fx * cw, fy * ch);
    let label = alloc::format!("{} / {}", fmt_time(v.cur_ms), fmt_time(v.dur_ms));
    let bx1 = cw - crate::gfx::text_width(&label, 11) as f32 - 14.0;
    if v.controls && y >= ch - 24.0 && x >= 24.0 && x <= bx1 + 4.0 && bx1 > 38.0 {
        let frac = ((x - 28.0) / (bx1 - 28.0)).clamp(0.0, 1.0);
        v.seek = Some((frac * v.dur_ms as f32) as u64);
    } else {
        v.playing = !v.playing;
    }
    v.dirty = true;
}

fn web_animating(web: &Web) -> bool {
    if web.doc.fx.is_empty() {
        return false;
    }
    let now = crate::html::now_ms();
    web.doc.fx.iter().any(|f| (f.tr.is_some() || f.an.is_some()) && fx_state(web, f, now).1)
}

/// CSS effektlari joylaşuvdan keyin: transform (siljiş / masştab / burilş — quti fonlari),
/// @keyframes animatsiyasi va transition (şaffoflik, rang, fon, transform), position: sticky.
fn apply_fx(web: &Web, items: &mut [WItem], deco: &mut [Deco], page_bg: Color) {
    let doc = &web.doc;
    if doc.fx.is_empty() {
        return;
    }
    let k = (small() * 11 / 10) as f32 / 16.0;
    let now = crate::html::now_ms();
    for f in &doc.fx {
        let (v, _) = fx_state(web, f, now);
        let el_end = if f.ser_end == 0 { u16::MAX - 1 } else { f.el_end };
        let ser_end = if f.ser_end == 0 { u32::MAX } else { f.ser_end };
        let in_it = |it: &WItem| it.el != NO_EL && it.el >= f.el && it.el <= el_end;
        let in_d = |d: &Deco| d.ser != 0 && d.ser >= f.ser && d.ser <= ser_end;
        // Rang va fon (animatsiya / transition paytida) — elementning özi
        if v.color != f.to.color {
            if let Some(c) = v.color {
                for it in items.iter_mut().filter(|it| it.el == f.el && it.img.is_none()) {
                    it.col = c;
                }
            }
        }
        if v.bg != f.to.bg {
            for d in deco.iter_mut().filter(|d| d.ser == f.ser) {
                d.fill = v.bg;
            }
        }
        // filter: ranglar (matn, soya, fon, çegara, gradient) va rasmlar
        let mut v = v;
        if let Some(fl) = f.filt {
            v.op *= fl.op;
            if fl.blur > 0.0 {
                for it in items.iter_mut().filter(|it| in_it(it) && it.img.is_some()) {
                    it.filt = Some(fl);
                }
            }
            if fl.is_color() {
                for it in items.iter_mut().filter(|it| in_it(it)) {
                    if it.img.is_some() {
                        it.filt = Some(fl);
                    } else {
                        it.col = fl.apply(it.col);
                    }
                    if let Some(t) = it.tsh.as_mut() {
                        t.2 = fl.apply(t.2);
                    }
                }
                for d in deco.iter_mut().filter(|d| in_d(d)) {
                    d.fill = d.fill.map(|c| fl.apply(c));
                    d.bc = fl.apply(d.bc);
                    if let Some(g) = d.grad.as_mut() {
                        for st in g.stops.iter_mut() {
                            st.0 = fl.apply(st.0);
                        }
                    }
                }
            }
        }
        // Şaffoflik: matn sahifa foni bilan aralaşadi, qutilar alfasi kamayadi
        if v.op < 0.999 {
            let a = (v.op.clamp(0.0, 1.0) * 256.0) as u32;
            for it in items.iter_mut().filter(|it| in_it(it)) {
                it.col = mix(page_bg, it.col, a);
                if let Some(t) = it.tsh.as_mut() {
                    t.2 = mix(page_bg, t.2, a);
                }
                if v.op < 0.02 {
                    it.text.clear();
                    it.img = None;
                }
            }
            for d in deco.iter_mut().filter(|d| in_d(d)) {
                d.alpha = ((d.alpha as u32 * a) / 256) as u8;
            }
        }
        // Transform: element qutisi (avlodlar çegarasi) markazi atrofida
        let t = v.tf;
        let sticky = f.sticky;
        if t.is_id() && sticky.is_none() {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
        for it in items.iter().filter(|it| in_it(it)) {
            (x0, y0, x1, y1) = (x0.min(it.x), y0.min(it.y), x1.max(it.x + it.w), y1.max(it.y + it.h));
        }
        for d in deco.iter().filter(|d| in_d(d)) {
            (x0, y0, x1, y1) = (x0.min(d.x), y0.min(d.y), x1.max(d.x + d.w), y1.max(d.y + d.h));
        }
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
        let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
        let tx = if t.txp { t.tx * bw / 100.0 } else { t.tx * k };
        let ty = if t.typ { t.ty * bh / 100.0 } else { t.ty * k };
        // position: sticky — kö'riş maydoni tepasiga yopişadi (ota element çegarasidan çiqmaydi)
        let mut sdy = 0.0f32;
        if let Some(top) = sticky {
            let par = doc.elems.get(f.el as usize).map(|e| e.parent).unwrap_or(NO_EL);
            let pbot = items.iter().filter(|it| par == NO_EL || doc.within(it.el, par)).map(|it| it.y + it.h).max().unwrap_or(y1);
            let want = web.scroll as f32 + top * k - y0 as f32;
            if want > 0.0 {
                sdy = want.min(pbot.saturating_sub(y1) as f32).max(0.0);
            }
        }
        let map = |x: usize, y: usize, w: usize, h: usize| -> (usize, usize, usize, usize) {
            let nx = cx + (x as f32 - cx) * t.sx + tx;
            let ny = cy + (y as f32 - cy) * t.sy + ty + sdy;
            (nx.max(0.0) as usize, ny.max(0.0) as usize, (w as f32 * t.sx).max(0.0) as usize, (h as f32 * t.sy).max(0.0) as usize)
        };
        let (tkx, tky) = (crate::css::tan_deg(t.kx), crate::css::tan_deg(t.ky));
        let (rs, rc) = if t.rot.abs() > 0.01 { let a = t.rot * 0.017453292; (crate::image::vector::sin(a), crate::image::vector::cos(a)) } else { (0.0, 1.0) };
        let (mcx, mcy) = (cx + tx, cy + ty + sdy);
        for it in items.iter_mut().filter(|it| in_it(it)) {
            (it.x, it.y, it.w, it.h) = map(it.x, it.y, it.w, it.h);
            // bir xil masştab — şrift ölçami; turliça (scaleY, rotateX) — eniga ölçam, böyiga siqiş
            if t.sx == t.sy && t.sy != 1.0 {
                it.px = ((it.px as f32 * t.sy) as usize).max(1);
            } else if t.sx != t.sy {
                it.px = ((it.px as f32 * t.sx) as usize).max(1);
                let v = (if it.vs == 0 { 1.0 } else { it.vs as f32 / 100.0 }) * t.sy / t.sx.max(0.01);
                it.vs = (v * 100.0).clamp(1.0, 255.0) as u8;
            }
            // skew: element markazidan uzoqlik böyiça siljiş; rotate: söz markazi element markazi atrofida
            let (icx, icy) = (it.x as f32 + it.w as f32 / 2.0, it.y as f32 + it.h as f32 / 2.0);
            let (mut nx, mut ny) = (icx + (icy - mcy) * tkx, icy + (icx - mcx) * tky);
            if rs != 0.0 {
                let (dx, dy) = (nx - mcx, ny - mcy);
                (nx, ny) = (mcx + dx * rc - dy * rs, mcy + dx * rs + dy * rc);
                it.rot = (it.rot as f32 + t.rot) as i16;
            }
            it.x = (nx - it.w as f32 / 2.0).max(0.0) as usize;
            it.y = (ny - it.h as f32 / 2.0).max(0.0) as usize;
            if sdy > 0.0 {
                it.z = it.z.max(1);
            }
        }
        for d in deco.iter_mut().filter(|d| in_d(d)) {
            (d.x, d.y, d.w, d.h) = map(d.x, d.y, d.w, d.h);
            d.rot += t.rot;
            (d.kx, d.ky) = (d.kx + t.kx, d.ky + t.ky);
            if t.pd > 0.0 && (t.rx != 0.0 || t.ry != 0.0) {
                (d.pd, d.rx, d.ry) = (t.pd * k, d.rx + t.rx, d.ry + t.ry);
            }
            if t.sx != 1.0 {
                d.radius = d.radius.map(|r| if r > 0.0 { r * t.sx } else { r });
            }
            if sdy > 0.0 {
                d.z = d.z.max(1);
            }
        }
    }
}

/// Sahifa joylaşuvi: elementlar, bezaklar va toʻliq balandlik.
/// Quti modeli: konteyner (fon / çegara / padding / kenglik) — qöşni bloklar bitta qutiga birlaşadi.
/// Flex / grid / jadval: konteyner bolalari yonma-yon ustunlar bölib joylaşadi (rekursiv).
fn web_layout(web: &Web, width: usize) -> (Vec<WItem>, Vec<Deco>, usize) {
    let u = body();
    let mut items: Vec<WItem> = Vec::new();
    let mut deco: Vec<Deco> = Vec::new();
    let vis: Vec<&crate::html::Block> = web
        .doc
        .blocks
        .iter()
        .filter(|b| !b.hidden && !(b.kind == HK::P && b.spans.iter().all(|s| s.text.is_empty() && s.input == NO_EL)))
        .collect();
    let mut anc = alloc::vec![(0u32, u, u / 2, width.saturating_sub(u * 2))];
    let y = lay(web, &vis, u, width.saturating_sub(u * 2), u / 2, 0, &mut items, &mut deco, &mut anc);
    // visibility: hidden — joyi hisoblangan, özi çizilmaydi va bosilmaydi
    items.retain(|i| i.fx & crate::html::FX_INVIS == 0);
    // overflow: hidden — qirqiş sohasidan butunlay taşqaridagilar taşlanadi, içidagilar qirqişsiz
    let inside = |r: (usize, usize, usize, usize), c: (usize, usize, usize, usize)| rect_isect(r, c) == r;
    items.retain_mut(|i| match i.clip {
        Some(c) => {
            let r = (i.x, i.y, i.w.max(1), i.h.max(1));
            let k = rect_isect(r, c);
            if inside(r, c) {
                i.clip = None;
            }
            k.2 > 0 && k.3 > 0
        }
        None => true,
    });
    deco.retain_mut(|d| match d.clip {
        Some(c) => {
            let r = (d.x, d.y, d.w.max(1), d.h.max(1));
            let k = rect_isect(r, c);
            if inside(r, c) {
                d.clip = None;
            }
            k.2 > 0 && k.3 > 0
        }
        None => true,
    });
    // absolute elementlar ham sahifa balandligiga kiradi (qirqilganlari — qirqiş sohasi böyiça)
    let y = items.iter().map(|i| i.y + i.clip.map_or(i.h, |c| (c.1 + c.3).saturating_sub(i.y).min(i.h))).fold(y, usize::max);
    // CSS effektlari (transform / animation / transition / sticky) — sahifa balandligiga ta'sir qilmaydi
    apply_fx(web, &mut items, &mut deco, web_palette(&web.doc).0);
    (items, deco, y + u)
}

/// CSS3 effektlari va joylaşuvi: transform / transition / animation tahlili, @keyframes,
/// flex-wrap, align-items, aspect-ratio, text-shadow, kadrlar orasidagi qiymat.
pub fn self_test_css3() -> Result<usize, String> {
    use crate::css;
    let mut n = 0;
    let mut ok = |c: bool, m: &str| -> Result<(), String> {
        n += 1;
        if c { Ok(()) } else { Err(String::from(m)) }
    };
    let t = css::parse_transform("translate(10px, -50%) scale(1.5)", 16.0).ok_or("transform tahlili")?;
    ok(t.tx == 10.0 && t.ty == -50.0 && t.typ && !t.txp && t.sx == 1.5 && t.sy == 1.5, "translate + scale")?;
    let r = css::parse_transform("rotate(0.25turn) translateY(4px)", 16.0).ok_or("rotate")?;
    ok((r.rot - 90.0).abs() < 0.01 && r.ty == 4.0, "rotate turn")?;
    ok(css::parse_transform("none", 16.0).is_none(), "transform: none")?;
    let tr = css::parse_transition("transform .3s ease-in, opacity 200ms").ok_or("transition")?;
    ok(tr.dur == 300 && tr.props == css::TP_TF | css::TP_OP, "transition xossalari")?;
    let an = css::parse_animation("spin 2s linear 0.5s infinite alternate both").ok_or("animation")?;
    ok(an.dur == 2000 && an.delay == 500 && an.iter.is_infinite() && an.dir == 2 && an.fill == 3 && an.name == css::name_hash("spin") && an.ease == css::LINEAR, "animation qisqa yozuvi")?;
    ok((css::ease_at(&css::LINEAR, 0.5) - 0.5).abs() < 1e-4, "linear")?;
    let e = css::parse_ease("ease-in-out").ok_or("ease-in-out")?;
    ok((css::ease_at(&e, 0.5) - 0.5).abs() < 0.01 && css::ease_at(&e, 0.2) < 0.2, "ease-in-out egri çizig'i")?;
    let st = css::parse_ease("steps(4)").ok_or("steps")?;
    ok((css::ease_at(&st, 0.3) - 0.25).abs() < 1e-4, "steps(4)")?;
    // @keyframes va effektli elementlar
    let d = crate::html::parse("<style>@keyframes puls{0%{opacity:1}50%{opacity:.3}to{opacity:1}} .p{animation:puls 2s infinite} .s{transform:translateX(20px)} @supports (display:grid){.g{color:#ff0000}}</style><div class=p id=p>A</div><div class=s id=s>B</div><p class=g id=g>C</p>");
    let kf = d.kf.iter().find(|k| k.name == css::name_hash("puls")).ok_or("@keyframes puls yöq")?;
    ok(kf.frames.len() == 3 && kf.frames[1].at == 0.5 && kf.frames[1].op == Some(0.3), "@keyframes kadrlari")?;
    ok(d.fx.len() == 2, "effektli elementlar soni")?;
    let pe = d.find_id("p").ok_or("p")? as u16;
    let f = d.fx.iter().find(|f| f.el == pe).ok_or("p effekti")?;
    let base = f.to;
    let (v, run) = anim_at(&f.an.ok_or("p anim")?, kf, 1000, &base);
    ok(run && v.is_some_and(|v| (v.op - 0.3).abs() < 0.02), "animatsiya yarmida opacity .3")?;
    let (v2, _) = anim_at(&f.an.unwrap(), kf, 500, &base);
    ok(v2.is_some_and(|v| v.op < 0.95 && v.op > 0.3), "çorakda oraliq qiymat")?;
    let gs = d.blocks.iter().find(|b| b.el == d.find_id("g").unwrap_or(0) as u16).and_then(|b| b.spans.first()).and_then(|s| s.color);
    ok(gs == Some(0xff0000), "@supports içidagi qoida")?;
    // transform: translateX(20px) — matn öngga siljiydi
    let (its, _) = layout_probe_rects(d, 640);
    let k = (small() * 11 / 10) as f32 / 16.0;
    let se = crate::html::parse("<div id=s>B</div>");
    let (its0, _) = layout_probe_rects(se, 640);
    let xa = its.iter().find(|i| i.5.starts_with('B')).map(|i| i.1).ok_or("B")?;
    let xb = its0.iter().find(|i| i.5.starts_with('B')).map(|i| i.1).ok_or("B0")?;
    ok(((xa as f32 - xb as f32) - 20.0 * k).abs() <= 2.0, "translateX siljişi")?;
    // flex-wrap: 5 ta 200px quti 640px da bir nečta qatorga
    let box5 = "<div class=c>1</div><div class=c>2</div><div class=c>3</div><div class=c>4</div><div class=c>5</div>";
    let ys = |wrap: bool| -> Vec<usize> {
        let src = alloc::format!("<style>.w{{display:flex;{}gap:8px}} .c{{width:200px;background:#eee}}</style><div class=w>{}</div>", if wrap { "flex-wrap:wrap;" } else { "" }, box5);
        let (its, _) = layout_probe_rects(crate::html::parse(&src), 640);
        ["1", "2", "3", "4", "5"].iter().filter_map(|t| its.iter().find(|i| i.5.trim() == *t).map(|i| i.2)).collect()
    };
    let (yw, yn) = (ys(true), ys(false));
    ok(yw.len() == 5 && yn.len() == 5, "flex bolalari")?;
    ok(yn.iter().all(|y| *y == yn[0]), "nowrap — bitta qator")?;
    ok(yw[0] == yw[1] && yw[4] > yw[0], "wrap — keyingi qatorga ötadi")?;
    // align-items: center — past element baland qöşnisi örtasida
    let src = "<style>.r{display:flex;align-items:center} .t{height:120px;background:#ccc} </style><div class=r><div class=t>Baland</div><div>Past</div></div>";
    let (its, _) = layout_probe_rects(crate::html::parse(src), 640);
    let yt = its.iter().find(|i| i.5.starts_with("Baland")).map(|i| i.2).ok_or("Baland")?;
    let yp = its.iter().find(|i| i.5.starts_with("Past")).map(|i| i.2).ok_or("Past")?;
    ok(yp > yt + (30.0 * k) as usize, "align-items: center")?;
    // aspect-ratio: 200px × 2/1 → balandlik ~100px
    let src = "<div style=\"width:200px;aspect-ratio:2/1;background:#08f\">A</div><p>Keyin</p>";
    let (its, dec) = layout_probe_rects(crate::html::parse(src), 640);
    let bx = dec.iter().find(|d| d.4 == Some(0x0088ff)).ok_or("aspect quti")?;
    // (content-box: nisbat kontent sohasiga, padding ustiga qöşiladi)
    ok(bx.3 as f32 >= 100.0 * k - 3.0 && (bx.3 as f32) <= 100.0 * k + 24.0 * k, &alloc::format!("aspect-ratio balandligi {} (kutilgan ~{})", bx.3, 100.0 * k))?;
    ok(its.iter().any(|i| i.5.starts_with("Keyin") && i.2 >= bx.1 + bx.3), "keyingi blok qutidan pastda")?;
    // text-shadow — span maydoni
    let d = crate::html::parse("<h1 style=\"text-shadow: 2px 3px #808080\">S</h1>");
    let sp = d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text == "S").ok_or("S")?;
    ok(sp.tsh == Some((2.0, 3.0, 0x808080)), "text-shadow")?;
    Ok(n)
}

/// CSS to'liq (2-bosqich): filter, :is/:where/:checked, tomonlama çegara, outline, order,
/// align-self, space-evenly, auto-fill grid, text-indent, font-family: monospace, small-caps.
pub fn self_test_css4() -> Result<usize, String> {
    use crate::css;
    let mut n = 0;
    let mut ok = |c: bool, m: &str| -> Result<(), String> {
        n += 1;
        if c { Ok(()) } else { Err(String::from(m)) }
    };
    let (g, _) = css::parse_filter("grayscale(100%)", 16.0);
    let c = g.ok_or("grayscale")?.apply(0xff0000);
    ok(c >> 16 & 255 == c >> 8 & 255 && c & 255 == c >> 8 & 255, "grayscale — kulrang")?;
    let (i, _) = css::parse_filter("invert(1)", 16.0);
    ok(i.ok_or("invert")?.apply(0xffffff) == 0x000000, "invert(1)")?;
    let (b, sh) = css::parse_filter("brightness(50%) drop-shadow(2px 2px 3px rgba(0,0,0,.5))", 16.0);
    ok(b.ok_or("brightness")?.apply(0x804020) == 0x402010, "brightness(50%)")?;
    ok(sh.is_some_and(|s| s.dx == 2.0 && s.blur == 3.0), "drop-shadow")?;
    let (h, _) = css::parse_filter("hue-rotate(180deg)", 16.0);
    let hc = h.ok_or("hue")?.apply(0xff0000);
    ok(hc & 0xff > hc >> 16 & 0xff, "hue-rotate(180) qizil → moviy-yaşil")?;
    let span_col = |src: &str, id: &str| -> Option<u32> {
        let d = crate::html::parse(src);
        let e = d.find_id(id)? as u16;
        d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.el == e).and_then(|s| s.color)
    };
    ok(span_col("<style>p:is(.a, .b){color:#ff0000}</style><p class=b id=x>T</p>", "x") == Some(0xff0000), ":is()")?;
    // :where() specificity 0 — keyingi oddiy teg qoidasi ustun
    ok(span_col("<style>p:where(.a){color:#ff0000} p{color:#0000ff}</style><p class=a id=x>T</p>", "x") == Some(0x0000ff), ":where() specificity 0")?;
    ok(span_col("<style>p:is(.a){color:#ff0000} p{color:#0000ff}</style><p class=a id=x>T</p>", "x") == Some(0xff0000), ":is() specificity")?;
    ok(span_col("<style>div:not(:disabled) b{color:#00ff00}</style><div><b id=x>T</b></div>", "x") == Some(0x00ff00), ":enabled/:disabled atribut orqali")?;
    // Tomonlama çegara va outline
    let d = crate::html::parse("<div style=\"border-left:4px solid #ff0000;background:#eee\">Q</div><div style=\"outline:2px solid #00f\">O</div>");
    let q = d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text == "Q")).ok_or("Q")?;
    ok(q.bside == 8 && q.bw == 4.0 && q.bc == Some(0xff0000), "border-left — faqat çap tomon")?;
    let o = d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text == "O")).ok_or("O")?;
    ok(o.bx.ol == Some((2.0, 0x0000ff, 0.0, 0)), "outline → halqa")?;
    // font-family / small-caps / text-indent
    let d = crate::html::parse("<p style=\"font-family: 'Courier New', monospace\">M</p><p style=\"font-variant:small-caps\">kiçik</p>");
    ok(d.blocks.iter().flat_map(|b| b.spans.iter()).any(|s| s.text == "M" && s.code), "font-family: monospace")?;
    ok(d.blocks.iter().flat_map(|b| b.spans.iter()).any(|s| s.text.starts_with("KI")), "small-caps — bosh harflar")?;
    let xi = |src: &str| -> Option<usize> { layout_probe_rects(crate::html::parse(src), 640).0.iter().find(|i| i.5.starts_with("Abz")).map(|i| i.1) };
    ok(xi("<p style=\"text-indent:40px\">Abzas</p>").unwrap_or(0) > xi("<p>Abzas</p>").unwrap_or(0) + 20, "text-indent")?;
    // order: B (order 1) A (order 2) dan oldin
    let (its, _) = layout_probe_rects(crate::html::parse("<div style=\"display:flex\"><div style=\"order:2\">Alfa</div><div style=\"order:1\">Beta</div></div>"), 640);
    let xa = its.iter().find(|i| i.5.starts_with("Alfa")).map(|i| i.1).ok_or("Alfa")?;
    let xb = its.iter().find(|i| i.5.starts_with("Beta")).map(|i| i.1).ok_or("Beta")?;
    ok(xb < xa, "order")?;
    // auto-fill grid: 640 px da 150 px li ustunlar — bir qatorda bir nečta
    let (its, _) = layout_probe_rects(crate::html::parse("<div style=\"display:grid;grid-template-columns:repeat(auto-fill, minmax(150px, 1fr));gap:8px\"><div>G1</div><div>G2</div><div>G3</div><div>G4</div><div>G5</div><div>G6</div><div>G7</div><div>G8</div></div>"), 640);
    let ys: Vec<usize> = (1..=8).filter_map(|k| its.iter().find(|i| i.5.trim() == alloc::format!("G{}", k)).map(|i| i.2)).collect();
    ok(ys.len() == 8 && ys[0] == ys[1] && ys[7] > ys[0], "repeat(auto-fill, minmax())")?;
    // space-evenly: birinçi element çetdan surilgan
    let (its, _) = layout_probe_rects(crate::html::parse("<div style=\"display:flex;justify-content:space-evenly\"><div style=\"width:60px\">E1</div><div style=\"width:60px\">E2</div></div>"), 640);
    let (its0, _) = layout_probe_rects(crate::html::parse("<div style=\"display:flex\"><div style=\"width:60px\">E1</div><div style=\"width:60px\">E2</div></div>"), 640);
    let e1 = its.iter().find(|i| i.5.starts_with("E1")).map(|i| i.1).ok_or("E1")?;
    let e0 = its0.iter().find(|i| i.5.starts_with("E1")).map(|i| i.1).ok_or("E1b")?;
    ok(e1 > e0 + 40, "justify-content: space-evenly")?;
    // align-self: center — konteyner align-items siz ham
    let (its, _) = layout_probe_rects(crate::html::parse("<div style=\"display:flex\"><div style=\"height:120px\">Baland</div><div style=\"align-self:center\">Orta</div></div>"), 640);
    let yb = its.iter().find(|i| i.5.starts_with("Baland")).map(|i| i.2).ok_or("Baland")?;
    let yo = its.iter().find(|i| i.5.starts_with("Orta")).map(|i| i.2).ok_or("Orta")?;
    ok(yo > yb + 20, "align-self: center")?;
    Ok(n)
}

/// CSS 5-bosqiç: padding V H, margin-left/right, background-image, border-style, hisoblagiçlar, grid span, :has(), :focus.
pub fn self_test_css5() -> Result<usize, String> {
    use crate::css;
    let mut n = 0;
    let mut ok = |c: bool, m: &str| -> Result<(), String> {
        n += 1;
        if c { Ok(()) } else { Err(String::from(m)) }
    };
    let blk = |d: &Doc, t: &str| -> Option<crate::html::Block> { d.blocks.iter().find(|b| b.spans.iter().any(|s| s.text.contains(t))).cloned() };
    // padding: V H — vertikal alohida
    let d = crate::html::parse("<div style=\"padding:30px 4px;background:#eee\">P</div><div style=\"padding:6px\">Q</div>");
    let p = blk(&d, "P").ok_or("P")?;
    ok(p.pad == 4.0 && p.bx.padv == Some(30.0), "padding: 30px 4px")?;
    ok(blk(&d, "Q").ok_or("Q")?.bx.padv.is_none(), "padding: 6px — bir xil")?;
    let yo = |src: &str, t: &str| -> Option<usize> { layout_probe_rects(crate::html::parse(src), 640).0.iter().find(|i| i.5.starts_with(t)).map(|i| i.2) };
    let y1 = yo("<div style=\"padding:40px 2px;background:#eee\">Matn</div>", "Matn").unwrap_or(0);
    let y0 = yo("<div style=\"padding:2px;background:#eee\">Matn</div>", "Matn").unwrap_or(0);
    ok(y1 > y0 + 20, "vertikal padding matnni pastga suradi")?;
    // margin-left: quti va matn öngga
    let xo = |src: &str| -> Option<usize> { layout_probe_rects(crate::html::parse(src), 640).0.iter().find(|i| i.5.starts_with("Chet")).map(|i| i.1) };
    ok(xo("<div style=\"margin-left:80px;background:#eee\">Chet</div>").unwrap_or(0) > xo("<div style=\"background:#eee\">Chet</div>").unwrap_or(0) + 60, "margin-left")?;
    let (_, dc) = layout_probe_rects(crate::html::parse("<div style=\"margin:0 100px 0 0;background:#ff0000\">Tor</div><div style=\"background:#00ff00\">Keng</div>"), 640);
    let wr = dc.iter().find(|d| d.4 == Some(0xff0000)).map(|d| d.2).ok_or("qizil quti")?;
    let wg = dc.iter().find(|d| d.4 == Some(0x00ff00)).map(|d| d.2).ok_or("yaşil quti")?;
    ok(wr + 60 < wg, "margin-right qutini toraytiradi")?;
    // background-image / size / position / repeat
    let d = crate::html::parse("<div style=\"background:url('a.png') center / cover no-repeat #123456\">B</div><div style=\"background-image:url(b.svg);background-size:40px;background-position:right bottom\">C</div>");
    let b = blk(&d, "B").ok_or("B")?;
    let g = b.bx.bgimg.ok_or("bgimg B")?;
    ok(g.url == css::name_hash("a.png") && g.size == 1 && g.pos == 4 && !g.rep && b.bg == Some(0x123456), "background: url() center / cover no-repeat rang")?;
    let g = blk(&d, "C").ok_or("C")?.bx.bgimg.ok_or("bgimg C")?;
    ok(g.size == 3 && g.w == 40.0 && g.pos == 8 && g.rep, "background-size: 40px; position: right bottom")?;
    ok(d.bgurls.iter().any(|u| u == "a.png") && d.bgurls.iter().any(|u| u == "b.svg"), "fon rasmlari yuklaş ro'yxatida")?;
    // border-style
    let d = crate::html::parse("<div style=\"border:2px dashed #f00\">D</div><div style=\"border-style:dotted;border-width:3px\">E</div>");
    ok(blk(&d, "D").ok_or("D")?.bx.bsty == 1, "border: dashed")?;
    ok(blk(&d, "E").ok_or("E")?.bx.bsty == 2, "border-style: dotted")?;
    // CSS hisoblagiçlari
    let d = crate::html::parse("<style>body{counter-reset:bob} h3{counter-increment:bob} h3::before{content:counter(bob) \". \"}</style><h3>Bir</h3><h3>Ikki</h3><h3>Uç</h3>");
    let txt: String = d.blocks.iter().flat_map(|b| b.spans.iter()).map(|s| s.text.as_str()).collect();
    ok(txt.contains("1. Bir") && txt.contains("2. Ikki") && txt.contains("3. Uç"), "counter-reset / increment / counter()")?;
    let d = crate::html::parse("<style>ol{counter-reset:x 4} li{counter-increment:x 2} li::before{content:counter(x, upper-roman) \") \"}</style><ol style=\"list-style:none\"><li>A</li><li>B</li></ol>");
    let txt: String = d.blocks.iter().flat_map(|b| b.spans.iter()).map(|s| s.text.as_str()).collect();
    ok(txt.contains("VI) A") && txt.contains("VIII) B"), "counter-reset N, increment N, upper-roman")?;
    // grid-column: span 2 — birinçi element ikki ustun eni
    let (its, _) = layout_probe_rects(crate::html::parse("<div style=\"display:grid;grid-template-columns:1fr 1fr 1fr;gap:8px\"><div style=\"grid-column:span 2\">Keng</div><div>Tor1</div><div>Tor2</div><div>Tor3</div></div>"), 640);
    let f = |t: &str| its.iter().find(|i| i.5.starts_with(t)).map(|i| (i.1, i.2));
    let (k, t1, t2) = (f("Keng").ok_or("Keng")?, f("Tor1").ok_or("Tor1")?, f("Tor2").ok_or("Tor2")?);
    ok(k.1 == t1.1 && t2.1 > t1.1, "span 2: 1-qatorda 2 element, keyingisi pastda")?;
    ok(t1.0 > k.0 + 300, "span 2: ikkinçi element üçinçi ustunda")?;
    let (its, _) = layout_probe_rects(crate::html::parse("<div style=\"display:grid;grid-template-columns:repeat(3,1fr)\"><div style=\"grid-column:1 / -1\">Sarlavha</div><div>S1</div><div>S2</div></div>"), 640);
    let ys = |t: &str| its.iter().find(|i| i.5.starts_with(t)).map(|i| i.2);
    ok(ys("S1") > ys("Sarlavha") && ys("S1") == ys("S2"), "grid-column: 1 / -1 — butun qator")?;
    // :has()
    let span_col = |src: &str, id: &str| -> Option<u32> {
        let d = crate::html::parse(src);
        let e = d.find_id(id)? as u16;
        d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.el == e).and_then(|s| s.color)
    };
    ok(span_col("<style>div:has(img) p{color:#ff0000}</style><div><img src=x.png><p id=x>T</p></div>", "x") == Some(0xff0000), "div:has(img) p")?;
    ok(span_col("<style>div:has(img) p{color:#ff0000}</style><div><p id=x>T</p></div>", "x") != Some(0xff0000), ":has() — mos kelmasa qöllanmaydi")?;
    ok(span_col("<style>.k:has(> b){color:#00ff00}</style><p class=k id=x>a<b>b</b></p>", "x") == Some(0x00ff00), ":has(> b) bevosita bola")?;
    // :focus / :focus-within
    let mut d = crate::html::parse("<style>.f:focus-within{background:#00ff00} input:focus{background:#ffff00}</style><div class=f><p>Forma</p><input id=i></div>");
    let i = d.find_id("i").ok_or("input")? as u16;
    ok(blk(&d, "Forma").ok_or("Forma")?.bg != Some(0x00ff00), "fokussiz — oddiy fon")?;
    ok(d.set_focus(i), "set_focus özgariş")?;
    ok(blk(&d, "Forma").ok_or("Forma2")?.bg == Some(0x00ff00), ":focus-within — konteyner foni")?;
    ok(d.inputs.iter().find(|x| x.el == i).is_some_and(|x| x.bg == Some(0xffff00)), "input:focus foni")?;
    d.set_focus(NO_EL);
    ok(blk(&d, "Forma").ok_or("Forma3")?.bg != Some(0x00ff00), "fokus ketdi — fon qaytdi")?;
    // filter: blur — rang emas, rasmga
    let (fl, _) = css::parse_filter("blur(4px)", 16.0);
    let fl = fl.ok_or("blur")?;
    ok(fl.blur == 4.0 && !fl.is_color(), "filter: blur(4px)")?;
    let mut px = alloc::vec![0u32; 9];
    px[4] = 0xffffff;
    box_blur(&mut px, 3, 3, 1);
    ok(px[0] & 255 > 0 && px[4] & 255 < 255, "quti xiralaşi")?;
    Ok(n)
}

/// CSS yakuniy bosqiç: qolgan selektorlar, psevdo-elementlar, qiymatlar, maket va effektlar.
pub fn self_test_css6() -> Result<usize, String> {
    use crate::css;
    let mut n = 0;
    let mut ok = |c: bool, m: &str| -> Result<(), String> {
        n += 1;
        if c { Ok(()) } else { Err(String::from(m)) }
    };
    let col = |src: &str, t: &str| -> Option<u32> {
        let d = crate::html::parse(src);
        d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text.contains(t)).and_then(|s| s.color)
    };
    // --- Selektorlar ---
    let r = "<style>li:last-of-type{color:#ff0000} li:only-of-type{color:#00ff00} p:nth-last-of-type(2){color:#0000ff}</style>";
    ok(col(&alloc::format!("{}<ul><li>A1</li><li>A2</li><li>A3</li></ul>", r), "A3") == Some(0xff0000), ":last-of-type")?;
    ok(col(&alloc::format!("{}<ul><li>A1</li><li>A2</li><li>A3</li></ul>", r), "A2") != Some(0xff0000), ":last-of-type — oxirgisi emas")?;
    ok(col(&alloc::format!("{}<ul><li>Yolg'iz</li></ul>", r), "Yolg") == Some(0x00ff00), ":only-of-type")?;
    ok(col(&alloc::format!("{}<div><p>P1</p><p>P2</p><p>P3</p><span>s</span></div>", r), "P2") == Some(0x0000ff), ":nth-last-of-type(2)")?;
    let d = crate::html::parse("<style>div:empty{background:#ff0000;height:10px} div{color:#000001}</style><div id=a></div><div id=b>Matn</div>");
    let has_red = d.blocks.iter().any(|b| b.bg == Some(0xff0000));
    let txt_red = d.blocks.iter().any(|b| b.spans.iter().any(|s| s.text.contains("Matn")) && b.bg == Some(0xff0000));
    ok(has_red && !txt_red, ":empty")?;
    css::set_target("");
    let mut d = crate::html::parse("<style>p:target{color:#ff0000}</style><p id=bob>Bob</p><p id=x>X</p>");
    d.set_target("bob");
    let c = d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text == "Bob").and_then(|s| s.color);
    css::set_target("");
    ok(c == Some(0xff0000), ":target")?;
    let mut d = crate::html::parse("<style>p:active{color:#ff0000}</style><p id=x>Bos</p>");
    let x = d.find_id("x").ok_or("x")? as u16;
    d.set_hover(x);
    css::set_active(true);
    d.refresh_active();
    let c = d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text == "Bos").and_then(|s| s.color);
    css::set_active(false);
    d.refresh_active();
    let c2 = d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text == "Bos").and_then(|s| s.color);
    ok(c == Some(0xff0000) && c2 != Some(0xff0000), ":active")?;
    // Psevdo-elementlar
    let d = crate::html::parse("<style>p::first-letter{color:#ff0000;font-size:40px}</style><p>Zamin OS</p>");
    let sp: Vec<&crate::html::Span> = d.blocks.iter().flat_map(|b| b.spans.iter()).collect();
    ok(sp.first().is_some_and(|s| s.text == "Z" && s.color == Some(0xff0000) && s.size == 40.0) && sp.iter().any(|s| s.text == "amin OS"), "::first-letter")?;
    let d = crate::html::parse("<style>li::marker{color:#00ff00}</style><ol><li>M</li></ol>");
    ok(d.blocks.iter().any(|b| b.mcol == Some(0x00ff00)), "::marker rangi")?;
    let d = crate::html::parse("<style>input::placeholder{color:#ff00ff}</style><input placeholder=Ism>");
    ok(d.inputs.first().is_some_and(|i| i.phc == Some(0xff00ff)), "::placeholder rangi")?;
    let d = crate::html::parse("<style>::selection{color:red} p{color:#123456} input:placeholder-shown{color:#010203}</style><p>S</p>");
    ok(d.blocks.iter().flat_map(|b| b.spans.iter()).any(|s| s.text == "S" && s.color == Some(0x123456)), "::selection xatosiz")?;
    // --- Qiymatlar: rang funksiyalari ---
    ok(css::parse_color("hsl(120, 100%, 50%)") == Some(0x00ff00), "hsl()")?;
    ok(css::parse_color_a("hsl(240deg 100% 50% / .5)") == Some((0x0000ff, 128)), "hsl() / alfa")?;
    ok(css::parse_color("hwb(0 0% 0%)") == Some(0xff0000) && css::parse_color("hwb(0 50% 50%)") == Some(0x808080), "hwb()")?;
    let red = |c: Option<u32>| c.is_some_and(|c| c >> 16 & 255 > 235 && c >> 8 & 255 < 40 && c & 255 < 40);
    ok(red(css::parse_color("oklch(0.628 0.2577 29.23)")), "oklch()")?;
    ok(red(css::parse_color("oklab(0.628 0.2249 0.1258)")), "oklab()")?;
    ok(red(css::parse_color("lab(54.29 80.8 69.89)")) && red(css::parse_color("lch(54.29 106.8 40.85)")), "lab() / lch()")?;
    ok(css::parse_color("color-mix(in srgb, red 50%, blue)") == Some(0x800080), "color-mix()")?;
    ok(css::parse_color("color(srgb 1 0 0)") == Some(0xff0000) && css::parse_color("Canvas") == Some(0xffffff), "color() / tizim ranglari")?;
    let d = crate::html::parse("<div style=\"color:#ff0000;border:2px solid currentColor\">C</div>");
    ok(d.blocks.iter().any(|b| b.bc == Some(0xff0000) && b.bw == 2.0), "currentColor")?;
    // min() / max() / clamp()
    let d = crate::html::parse("<p style=\"font-size:clamp(12px, 5px, 30px)\">F1</p><p style=\"font-size:min(40px, 2em)\">F2</p><p style=\"font-size:max(10px, 1.5rem)\">F3</p>");
    let fsz = |t: &str| d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text == t).map(|s| s.size);
    ok(fsz("F1") == Some(12.0) && fsz("F2") == Some(32.0) && fsz("F3") == Some(24.0), "clamp() / min() / max()")?;
    ok(css::eval_len_expr("2rem + 10px", 16.0, 100.0) == Some(42.0) && css::eval_len_expr("50% - 4px * 2", 16.0, 200.0) == Some(92.0), "ifoda: + − *")?;
    // gradientlar
    let g = css::parse_gradient("radial-gradient(circle at top left, #ff0000, #0000ff)").ok_or("radial")?;
    ok(g.angle & css::G_RADIAL != 0 && g.angle & css::G_CIRCLE != 0 && g.angle & 0xf == 0 && g.n == 2, "radial-gradient(circle at top left)")?;
    let g = css::parse_gradient("conic-gradient(from 90deg, red, yellow, green)").ok_or("conic")?;
    ok(g.angle & css::G_CONIC != 0 && g.angle & 0x1ff == 90 && g.n == 3, "conic-gradient(from 90deg)")?;
    let g = css::parse_gradient("repeating-linear-gradient(45deg, #000 0 10px, #fff 10px 20px)").ok_or("repeating")?;
    ok(g.angle & css::G_REP != 0 && g.angle & css::G_PX != 0 && g.angle & 0x1ff == 45 && g.n == 4 && g.stops[1].1 == 100, "repeating-linear-gradient (px, ikki joy)")?;
    let g = css::parse_gradient("linear-gradient(to right, transparent, #ff0000)").ok_or("transparent")?;
    ok(g.stops[0].0 == 0xff0000, "transparent to'xtaş qora emas")?;
    // --- Maket ---
    let pr = |src: &str| layout_probe_rects(crate::html::parse(src), 640);
    // min-width: tor quti kengayadi
    let (_, dc) = pr("<div style=\"width:50px;min-width:300px;background:#ff0000\">M</div>");
    ok(dc.iter().find(|d| d.4 == Some(0xff0000)).is_some_and(|d| d.2 > 200), "min-width")?;
    // max-height: quti balandligi çeklanadi
    let long = "<p>Satr</p>".repeat(30);
    let (_, dc) = pr(&alloc::format!("<div style=\"max-height:100px;overflow:hidden;background:#00ff00\">{}</div>", long));
    ok(dc.iter().find(|d| d.4 == Some(0x00ff00)).is_some_and(|d| d.3 < 120), "max-height")?;
    // line-clamp: 2 qator
    let txt = "Uzun matn ".repeat(60);
    let (_, dc) = pr(&alloc::format!("<p style=\"display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;background:#0000ff\">{}</p>", txt));
    ok(dc.iter().find(|d| d.4 == Some(0x0000ff)).is_some_and(|d| d.3 < 60), "-webkit-line-clamp: 2")?;
    // column-count: 3 ustun — elementlar uç xil x da
    let ps: String = (1..=9).map(|k| alloc::format!("<p>Ustun{}</p>", k)).collect();
    let (its, _) = pr(&alloc::format!("<div style=\"column-count:3\">{}</div>", ps));
    let mut xs: Vec<usize> = its.iter().filter(|i| i.5.starts_with("Ustun")).map(|i| i.1).collect();
    xs.sort_unstable();
    xs.dedup();
    ok(xs.len() == 3, "column-count: 3")?;
    let y1 = its.iter().find(|i| i.5 == "Ustun1").map(|i| i.2);
    let y4 = its.iter().find(|i| i.5 == "Ustun4").map(|i| i.2);
    ok(y1.is_some() && y1 == y4, "ikkinçi ustun yuqoridan boşlanadi")?;
    // word-break: uzun söz bölinadi
    let w = "A".repeat(200);
    let (its, _) = pr(&alloc::format!("<p style=\"overflow-wrap:anywhere\">{}</p>", w));
    let parts = its.iter().filter(|i| i.5.starts_with("AAA")).count();
    let right = its.iter().map(|i| i.1 + i.3).max().unwrap_or(0);
    ok(parts >= 2 && right <= 640, "overflow-wrap: anywhere")?;
    // list-style-position: inside
    let d = crate::html::parse("<ul style=\"list-style-position:inside\"><li>Ichki</li></ul>");
    ok(d.blocks.iter().flat_map(|b| b.spans.iter()).any(|s| s.text.starts_with("•")), "list-style-position: inside")?;
    // grid-row: span 2 — keyingi qatorda shu ustun band
    let (its, _) = pr("<div style=\"display:grid;grid-template-columns:1fr 1fr 1fr;gap:4px\"><div style=\"grid-row:span 2\">Baland</div><div>G2</div><div>G3</div><div>G4</div><div>G5</div></div>");
    let f = |t: &str| its.iter().find(|i| i.5.starts_with(t)).map(|i| (i.1, i.2));
    let (bl, g2, g4) = (f("Baland").ok_or("Baland")?, f("G2").ok_or("G2")?, f("G4").ok_or("G4")?);
    ok(g4.1 > g2.1 && g4.0 == g2.0 && g4.0 > bl.0, "grid-row: span 2 — joy band")?;
    // flex: 0 0 120px; display: flow-root
    let d = crate::html::parse("<div style=\"display:flex\"><div style=\"flex:0 0 120px\">FB</div></div><div style=\"display:flow-root\">FR</div>");
    ok(d.blocks.iter().any(|b| b.fw == Some((120.0, false))), "flex: 0 0 120px")?;
    // flex-wrap + flex: 1 — bir qatorda bölişadi; flex konteyner foni va padding i çiziladi
    let (i1, _) = pr("<div style=\"display:flex;flex-wrap:wrap;gap:10px\"><div style=\"flex:1;background:#ff0000\">fa</div><div style=\"flex:1;background:#0000ff\">fb</div></div>");
    let (fa, fb) = (i1.iter().find(|i| i.5 == "fa").ok_or("fa")?, i1.iter().find(|i| i.5 == "fb").ok_or("fb")?);
    ok(fa.2 == fb.2 && fb.1 > fa.1 + 200, "flex-wrap + flex: 1")?;
    let (i2, d2) = pr("<div style=\"display:flex;gap:10px;background:#00ff00;padding:18px\"><div>m1</div><div>m2</div></div>");
    let m1 = i2.iter().find(|i| i.5 == "m1").ok_or("m1")?;
    let bx = d2.iter().find(|d| d.4 == Some(0x00ff00)).ok_or("flex konteyner foni")?;
    ok(m1.1 >= bx.0 + 10 && m1.2 >= bx.1 + 10 && bx.1 + bx.3 > m1.2 + m1.4, &alloc::format!("flex konteyner: fon va padding {:?} {:?}", (m1.1, m1.2, m1.4), bx))?;
    // --- Vizual effektlar ---
    let sp = |src: &str, t: &str| crate::html::parse(src).blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text.contains(t)).cloned();
    let s1 = sp("<p style=\"text-decoration:underline wavy #ff0000\">Tolqin</p>", "Tolqin").ok_or("Tolqin")?;
    ok(s1.fx & crate::html::FX_UNDER != 0 && css::td_style(s1.deco) == 4 && s1.deco & 0xff_ffff == 0xff0000 && s1.deco & css::TD_COL != 0, "text-decoration: underline wavy rang")?;
    let s1 = sp("<p style=\"text-decoration-line:overline;text-decoration-style:double\">Ust</p>", "Ust").ok_or("Ust")?;
    ok(s1.deco & css::TD_OVER != 0 && css::td_style(s1.deco) == 1, "overline + double")?;
    let s1 = sp("<p style=\"pointer-events:none\">Ötkaz</p>", "Ötkaz").ok_or("Ötkaz")?;
    ok(s1.fx & crate::html::FX_NOPTR != 0, "pointer-events: none")?;
    let d = crate::html::parse("<div style=\"outline:2px dashed #ff0000;outline-offset:4px\">O</div><div style=\"backdrop-filter:blur(8px);mix-blend-mode:multiply\">B</div>");
    ok(d.blocks.iter().any(|b| b.bx.ol == Some((2.0, 0xff0000, 4.0, 1))), "outline + outline-offset")?;
    ok(d.blocks.iter().any(|b| b.bx.bdf == 8.0 && b.bx.blend == css::BL_MULTIPLY), "backdrop-filter, mix-blend-mode")?;
    ok(gfx::blend_chan(css::BL_MULTIPLY, 255, 128) == 128 && gfx::blend_chan(css::BL_SCREEN, 0, 128) == 128 && gfx::blend_chan(css::BL_DIFFERENCE, 200, 50) == 150, "aralaştiriş rejimlari")?;
    let t = css::parse_transform("skewX(20deg) rotateY(60deg)", 16.0).ok_or("skew")?;
    ok(t.kx == 20.0 && (t.sx - 0.5).abs() < 0.02 && !t.is_id(), "skewX + rotateY (proyeksiya)")?;
    // background-clip: text — fon çizilmaydi, söz ranglari gradient böyiça
    let mut w = web_new();
    w.doc = crate::html::parse("<h1 style=\"background:linear-gradient(90deg,#ff0000,#0000ff);-webkit-background-clip:text;color:transparent\">Gradient matn bu yerda</h1>");
    let (items, deco, _) = web_layout(&w, 640);
    let words: Vec<&WItem> = items.iter().filter(|i| i.text.trim().len() > 1).collect();
    let first = words.first().ok_or("gradient so'z")?;
    let last = words.last().ok_or("gradient so'z")?;
    ok(first.deco & TD_GRAD != 0 && (first.col >> 16) > (first.col & 0xff) && (last.deco & 0xff) > (last.deco >> 16 & 0xff), "background-clip: text gradient")?;
    ok(!deco.iter().any(|d| d.grad.is_some()), "background-clip: text — quti foni yöq")?;
    // rotate: matn ham buriladi
    w.doc = crate::html::parse("<div style=\"transform:rotate(90deg);width:200px\">Burilgan matn</div>");
    let (items, _, _) = web_layout(&w, 640);
    ok(items.iter().any(|i| i.text.starts_with("Burilgan") && i.rot == 90), "rotate: matn burilişi")?;
    // --- @font-face: TrueType / WOFF ---
    let ttf_b: &[u8] = include_bytes!("gfx/fonts/dejavu-serif.ttf");
    let woff_b: &[u8] = include_bytes!("gfx/fonts/dejavu-serif-bold.woff");
    let t = gfx::ttf::Ttf::parse(ttf_b).ok_or("TTF tahlili")?;
    ok(t.upem == 2048 && t.glyph_index('A' as u32) != 0 && t.glyph_index('Ş' as u32) != 0 && t.glyph_index('ж' as u32) != 0, "TTF: cmap 4")?;
    ok(t.glyph_index(0x4e00) == 0, "TTF: yöq belgi — 0")?;
    let o = t.raster(t.glyph_index('O' as u32), 40.0).ok_or("O rasteri")?;
    let at = |x: usize, y: usize| o.a.get(y * o.w + x).copied().unwrap_or(0);
    ok(o.w > 20 && o.h > 25 && at(o.w / 2, o.h / 2) < 30 && (0..o.w).any(|x| at(x, o.h / 2) > 200), "TTF: O rasteri (içi bo'ş, çeti töla)")?;
    let i_w = t.advance(t.glyph_index('i' as u32));
    let w_w = t.advance(t.glyph_index('W' as u32));
    ok(w_w > i_w * 2, "TTF: hmtx kengliklari")?;
    let c = t.raster(t.glyph_index('Ş' as u32), 40.0).ok_or("Ş rasteri")?;
    ok(c.h > o.h, "TTF: tarkibiy glif (Ş = S + ostki belgi)")?;
    let wf = gfx::ttf::Ttf::parse(woff_b).ok_or("WOFF tahlili")?;
    ok(wf.glyph_index('Z' as u32) != 0 && wf.raster(wf.glyph_index('Z' as u32), 30.0).is_some_and(|g| g.w > 10), "WOFF 1.0 (zlib jadvallar)")?;
    ok(gfx::ttf::Ttf::parse(b"wOF2\0\0\0\0").is_none() && gfx::ttf::Ttf::parse(b"OTTO").is_none(), "noto'g'ri WOFF2 / OTTO — rad etiladi")?;
    let rules = css::parse_sheet("@font-face{font-family:'Zamin Sinov';src:url(a.woff2) format('woff2'), url(a.woff) format('woff');font-weight:700} p{color:red}");
    let ff = css::font_faces(&rules);
    ok(ff.len() == 1 && ff[0].0 == "zamin sinov" && ff[0].1 == "a.woff2" && ff[0].2, "@font-face: src tanlaş (WOFF2 birinçi), font-weight")?;
    ok(css::parse_families("'Zamin Sinov', Georgia, serif")[0] == css::name_hash("zamin sinov") && css::parse_families("serif, sans-serif")[0] == 0, "font-family röyxati")?;
    let s1 = sp("<p style=\"font:italic bold 30px/1.3 'Zamin Sinov', serif\">Qisqa</p>", "Qisqa").ok_or("Qisqa")?;
    ok(s1.size == 30.0 && s1.bold && s1.fx & crate::html::FX_ITALIC != 0 && s1.fams[0] == css::name_hash("zamin sinov"), "font: qisqa yozuv (ölçam/qator, oila)")?;
    let fam = css::name_hash("sinov serif");
    // --- At-qoidalar ---
    ok(css::supports("(display: grid)") && css::supports("(backdrop-filter: blur(2px))") && !css::supports("(-zamin-yöq: 1)") && css::supports("not (-zamin-yöq: 1)"), "@supports: xossa tekşiruvi")?;
    ok(css::supports("(display: flex) and (gap: 1rem)") && css::supports("(-x-y: 1) or (color: red)") && !css::supports("(display: grid) and (-x-y: 1)") && css::supports("selector(:has(a))"), "@supports: and / or / selector()")?;
    ok(col("<style>@supports not (display:grid){p{color:#ff0000}} @supports (display:grid){p{color:#00ff00}}</style><p>Sup</p>", "Sup") == Some(0x00ff00), "@supports: qoidalar faqat şart rost bölsa")?;
    let vp = css::viewport();
    css::set_viewport(1000.0, 600.0);
    let mq = |q: &str| css::media_ok(&[css::parse_media(q)]);
    ok(mq("(min-aspect-ratio: 4/3)") && !mq("(max-aspect-ratio: 1/1)") && mq("(max-width: 500px) or (min-width: 900px)") && !mq("(max-width: 500px) or (max-height: 300px)"), "@media: aspect-ratio, or")?;
    let extra = mq("(scripting: enabled)") && mq("(display-mode: browser)") && !mq("(forced-colors: active)") && mq("(min-device-width: 800px)") && !mq("print");
    css::set_viewport(vp.0, vp.1);
    ok(extra, "@media: qöşimça xususiyatlar")?;
    let d = crate::html::parse("<style>@container (min-width: 500px){p{color:#ff0000}} @container karta (max-width: 300px){p{color:#0000ff}}</style><div style=\"width:200px\"><p>Tor</p></div><div style=\"width:800px\"><p>Keng</p></div>");
    let cc = |t: &str| d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text.contains(t)).and_then(|s| s.color);
    ok(cc("Tor") == Some(0x0000ff) && cc("Keng") == Some(0xff0000), "@container: konteyner eni böyiça")?;
    ok(col("<style>@property --rang { syntax: '<color>'; inherits: true; initial-value: #00ff00 } p{color:var(--rang)}</style><p>Xos</p>", "Xos") == Some(0x00ff00), "@property: initial-value")?;
    ok(col("<style>@scope (.karta) { p { color:#ff0000 } :scope { color:#0000ff } }</style><div class=karta><p>Içki</p></div><p>Taşqi</p>", "Içki") == Some(0xff0000)
        && col("<style>@scope (.karta) { p { color:#ff0000 } }</style><div class=karta><p>Içki</p></div><p>Taşqi</p>", "Taşqi") != Some(0xff0000), "@scope: faqat ildiz ostida")?;
    let d = crate::html::parse("<style>@counter-style yulduz { system: cyclic; symbols: \"★\" \"☆\"; suffix: \" \"; } @counter-style harf { system: alphabetic; symbols: a b c; suffix: \") \"; } ul.y{list-style-type:yulduz} ol.h{list-style:harf}</style><ul class=y><li>Bir</li><li>Ikki</li></ul><ol class=h><li>A</li><li>B</li><li>C</li><li>D</li></ol>");
    let marks: Vec<&str> = d.blocks.iter().map(|b| b.mark.as_str()).filter(|m| !m.is_empty()).collect();
    ok(marks.len() >= 6 && marks[0].starts_with('★') && marks[1].starts_with('☆') && marks[5].starts_with("aa)"), &alloc::format!("@counter-style: cyclic, alphabetic {:?}", marks))?;
    ok(css::imports("@import url(\"a.css\"); @import 'b.css' screen; p{}") == alloc::vec![String::from("a.css"), String::from("b.css")], "@import manzillari")?;
    ok(gfx::ttf::register(fam, false, false, ttf_b) && gfx::ttf::register(fam, true, false, woff_b), "shriftni röyxatga oliş")?;
    let (id, _) = gfx::ttf::find(fam, false, false);
    let (idb, exact) = gfx::ttf::find(fam, true, false);
    ok(id != 0 && idb != 0 && id != idb && exact, "oila + qalinlik böyiça tanlaş")?;
    w.doc = crate::html::parse("<p style=\"font-family:'Sinov Serif', serif\">Zamin serif</p><p>Zamin oddiy</p>");
    let (items, _, _) = web_layout(&w, 640);
    let sf = items.iter().find(|i| i.text.starts_with("serif")).ok_or("serif so'z")?;
    let df = items.iter().find(|i| i.text.starts_with("oddiy")).ok_or("oddiy so'z")?;
    ok(sf.font == id && df.font == 0, "maket: span shrifti")?;
    let zs = items.iter().find(|i| i.text.starts_with("Zamin") && i.font == id).ok_or("Zamin serif")?;
    let zd = items.iter().find(|i| i.text.starts_with("Zamin") && i.font == 0).ok_or("Zamin oddiy")?;
    ok(zs.w != zd.w, "maket: shrift kengliklari bilan ölçanadi")?;
    Ok(n)
}

/// Sinov uçun: hujjatni `width` kenglikda joylaştiradi — (element, y, h) ro'yxati va umumiy balandlik.
/// Üçinçi qiymat — CSS piksel → ekran piksel kö'paytuvçisi.
pub fn layout_probe(doc: Doc, width: usize) -> (Vec<(u16, usize, usize, String)>, usize, f32) {
    let mut w = web_new();
    w.doc = doc;
    let (items, _, total) = web_layout(&w, width);
    let k = (small() * 11 / 10) as f32 / 16.0;
    (items.into_iter().map(|i| (i.el, i.y, i.h, i.text)).collect(), total, k)
}

/// Sinov uçun (overflow): elementlar (element, x, y, eni, balandligi, matn) — qirqiş sohasi bilan kesişgan
/// körinadigan to'rtburçak — va bezaklar (x, y, eni, balandligi, fon rangi, alfa).
#[allow(clippy::type_complexity)]
/// Sinovlar uçun: maket elementlari (matn, x, y, rang, qalin).
pub fn layout_probe_text(doc: Doc, width: usize) -> Vec<(String, usize, usize, u32, bool)> {
    let mut w = web_new();
    w.doc = doc;
    let (items, _, _) = web_layout(&w, width);
    items.into_iter().map(|i| (i.text, i.x, i.y, i.col, i.bold)).collect()
}

pub fn layout_probe_rects(doc: Doc, width: usize) -> (Vec<(u16, usize, usize, usize, usize, String)>, Vec<(usize, usize, usize, usize, Option<u32>, u8)>) {
    let mut w = web_new();
    w.doc = doc;
    let (items, deco, _) = web_layout(&w, width);
    let its = items
        .into_iter()
        .map(|i| {
            let r = (i.x, i.y, i.w, i.h);
            let r = i.clip.map_or(r, |c| rect_isect(r, c));
            (i.el, r.0, r.1, r.2, r.3, i.text)
        })
        .collect();
    (its, deco.into_iter().map(|d| (d.x, d.y, d.w, d.h, d.fill, d.alpha)).collect())
}

/// letter-spacing: CSS px → ekran px (manfiy ham, eng yaqin butunga).
fn spx_ls(v: f32, k: f32) -> i16 {
    let t = v * k;
    (if t < 0.0 { t - 0.5 } else { t + 0.5 }) as i16
}

/// z-index: `items[i0..]` va `deco[d0..]` ga qatlam beradi (içma-iç — ichkisi allaqaçon belgilagan qoladi).
fn set_z((i0, d0, z): (usize, usize, i16), items: &mut [WItem], deco: &mut [Deco]) {
    let (ni, nd) = (items.len(), deco.len());
    for it in items[i0.min(ni)..].iter_mut().filter(|i| i.z == 0) {
        it.z = z;
    }
    for d in deco[d0.min(nd)..].iter_mut().filter(|d| d.z == 0) {
        d.z = z;
    }
}

/// Çiziş tartibi: qatlamlar (z) ösiş tartibida; teng z — hujjat tartibi (barqaror).
fn z_layers(items: &[WItem], deco: &[Deco]) -> Vec<i16> {
    let mut v: Vec<i16> = items.iter().map(|i| i.z).chain(deco.iter().map(|d| d.z)).collect();
    v.sort_unstable();
    v.dedup();
    if v.is_empty() {
        v.push(0);
    }
    v
}

/// position / float: oqimdan taşqari blokning (nusxa) quti maydonlarini tozalaydi — kenglikni lay() beradi.
fn out_of_flow(run: &[&crate::html::Block]) -> Vec<crate::html::Block> {
    run.iter()
        .map(|b| {
            let mut c = (*b).clone();
            if c.bgk != 0 && c.bgk < c.oser {
                // quti tasqaridagi ajdodniki — bu yerda çizilmaydi
                (c.bg, c.bgk, c.pad, c.bw, c.bc, c.radius) = (None, 0, 0.0, 0.0, None, [0.0; 4]);
                (c.grad, c.shadow) = (None, None);
            }
            if c.bgk == c.oser || c.bgk == 0 {
                (c.maxw, c.center) = (None, false);
            }
            // taşqi qutilar: faqat joylaşgan elementning özi va uning içidagilari
            let os = c.oser;
            c.outer.retain(|o| o.ser >= os);
            for o in c.outer.iter_mut().filter(|o| o.ser == os) {
                (o.maxw, o.center) = (None, false);
            }
            c.oser = 0;
            c.okind = 0;
            c
        })
        .collect()
}

/// Blokning joriy darajada oçiladigan konteynerlari: inline-block qatoridagi blok uçun —
/// faqat inline-block elementdan taşqaridagi (ajdod) qutilar; qolganlari ustun içida oçiladi.
/// Blok oçadigan qutilar: flex / grid guruhi boşi — konteyner zanjiri, aks holda — öz zanjiri.
fn blk_chain(b: &crate::html::Block, skip: u32) -> Vec<crate::html::Cbox> {
    if b.flex != 0 && b.flex != skip && (b.fmode == 1 || b.fmode == 3) { b.fchain.clone() } else { lay_chain(b) }
}

fn lay_chain(b: &crate::html::Block) -> Vec<crate::html::Cbox> {
    let mut c = b.chain();
    if b.ibg != 0 && b.okind == 0 {
        c.retain(|x| x.ser < b.ibc);
    }
    c
}

/// inline-block qatori: bloklarni qutilarga (ustunlarga) guruhlaydi; nusxalarda inline-block
/// belgisi olib taşlanadi, taşqi (ajdod) qutilar — qatorda allaqaçon oçilgan, quti eni — ustun eni.
fn ib_columns(run: &[&crate::html::Block]) -> Vec<(u32, Vec<crate::html::Block>)> {
    let mut cols: Vec<(u32, Vec<crate::html::Block>)> = Vec::new();
    for x in run {
        let mut c = (*x).clone();
        let s = c.ibc;
        c.ibg = 0;
        if c.bgk != 0 && c.bgk < s {
            (c.bg, c.bgk, c.pad, c.bw, c.bc, c.radius) = (None, 0, 0.0, 0.0, None, [0.0; 4]);
            (c.grad, c.shadow) = (None, None);
        }
        if c.bgk == s {
            (c.maxw, c.center) = (None, false);
        }
        c.outer.retain(|o| o.ser >= s);
        for o in c.outer.iter_mut().filter(|o| o.ser == s) {
            (o.maxw, o.center) = (None, false);
        }
        match cols.iter_mut().find(|k| k.0 == s) {
            Some(k) => k.1.push(c),
            None => cols.push((s, alloc::vec![c])),
        }
    }
    cols
}

/// x=0 dan joylangan elementlarning tabiiy kengligi (shrink-to-fit): matn öng çeti + çap içki çekiniş (padding).
fn items_right(items: &[WItem]) -> usize {
    let r = items.iter().map(|i| i.x + i.w).max().unwrap_or(0);
    let l = items.iter().map(|i| i.x).min().unwrap_or(0);
    r + l
}

/// overflow: hidden guruhi: (seriya, items boşi, deco boşi, x, y, kenglik, birinçi deco — konteynerning öz qutisimi).
type ClipGrp = (u32, usize, usize, usize, usize, usize, bool);

/// Ikki töğri to'rtburçak kesişmasi (böş bölsa — eni/balandligi 0).
fn rect_isect(a: (usize, usize, usize, usize), b: (usize, usize, usize, usize)) -> (usize, usize, usize, usize) {
    let (x0, y0) = (a.0.max(b.0), a.1.max(b.1));
    let (x1, y1) = ((a.0 + a.2).min(b.0 + b.2), (a.1 + a.3).min(b.1 + b.3));
    (x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
}

/// overflow: hidden — guruh elementlari konteyner to'rtburçagi bilan qirqiladi (çizişda set_clip).
/// Konteyner qutisi (fon / çegara) bölsa — uning to'rtburçagi, aks holda guruh egallagan soha.
fn clip_group(g: ClipGrp, y: usize, items: &mut [WItem], deco: &mut [Deco]) {
    let (_, i0, d0, x, y0, w, own) = g;
    let (r, ds) = match deco.get(d0).filter(|_| own) {
        // padding qutisi böyiça (çegara içidan)
        Some(d) => ((d.x + d.bw, d.y + d.bw, d.w.saturating_sub(d.bw * 2), d.h.saturating_sub(d.bw * 2)), d0 + 1),
        None => ((x, y0, w, y.saturating_sub(y0)), d0),
    };
    for it in items.iter_mut().skip(i0) {
        it.clip = Some(it.clip.map_or(r, |c| rect_isect(c, r)));
    }
    for d in deco.iter_mut().skip(ds) {
        d.clip = Some(d.clip.map_or(r, |c| rect_isect(c, r)));
    }
}

/// opacity: blok matni fon bilan aralaşadi, bezaklari alfa oladi.
fn apply_fade(f: (usize, usize, u8, Color), items: &mut [WItem], deco: &mut [Deco]) {
    let (i0, d0, op, back) = f;
    for it in items.iter_mut().skip(i0) {
        it.col = mix(back, it.col, op as u32 + 1);
    }
    for d in deco.iter_mut().skip(d0) {
        d.alpha = (d.alpha as u32 * op as u32 / 255) as u8;
    }
}

/// text-overflow: ellipsis — [a, e) qatori `xr` dan oşsa, sig'magan qismi '…' bilan almaşadi.
fn ellipsize(items: &mut Vec<WItem>, a: usize, e: usize, xr: usize) {
    let e = e.min(items.len());
    if a >= e || items[a..e].iter().all(|i| i.x + i.w <= xr) {
        return;
    }
    let tw = |t: &str, it: &WItem| (if it.mono { gfx::text_width_mono(t, it.px) } else if it.font != 0 { gfx::ttf::text_width(it.font, t, it.px) } else { gfx::text_width(t, it.px) }) + it.bold as usize;
    let mut j = a;
    while j + 1 < e && items[j].x + items[j].w + tw("…", &items[j]) <= xr {
        j += 1;
    }
    let it = &mut items[j];
    if it.img.is_some() || it.input != NO_EL {
        (it.img, it.input, it.text) = (None, NO_EL, String::new());
    }
    let chars: Vec<char> = it.text.chars().collect();
    let mut n = chars.len();
    loop {
        let mut t: String = chars[..n].iter().collect::<String>().trim_end().into();
        t.push('…');
        let w = tw(&t, it);
        if it.x + w <= xr || n == 0 {
            (it.text, it.w, it.button) = (t, w, false);
            break;
        }
        n -= 1;
    }
    items.drain(j + 1..e);
}

/// Bloklar ro'yxatini (x, kenglik) sohaga joylaydi; `skip` — joriy ustun içidagi flex (qayta guruhlamaslik uçun).
/// `anc` — joylaşgan (position) elementlar langarlari: (raqam, x, y, kenglik); [0] — sahifa.
#[allow(clippy::too_many_arguments)]
fn lay(web: &Web, vis: &[&crate::html::Block], page_pad0: usize, full0: usize, y0: usize, skip: u32, items: &mut Vec<WItem>, deco: &mut Vec<Deco>, anc: &mut Vec<(u32, usize, usize, usize)>) -> usize {
    let doc = &web.doc;
    let u = body();
    let k = (small() * 11 / 10) as f32 / 16.0;
    let pxs = |size: f32| ((size * k) as usize).clamp(8, 90);
    // CSS px → ekran px: eng yaqin butunga (kesib taşlaş turli ekran ölçamlarida radius/çetni kiçraytirardi)
    let lpx = |v: f32| gfx::px_round(v * k);
    let (page_bg, text_col, link_col, code_col, head_col) = web_palette(doc);
    let dark = luma(page_bg) < 128;
    let mut y = y0;
    // Ochiq konteynerlar steki (taşqaridan içkariga): (seriya, deco raqami, inset, kontent x, kontent eni, pastki chekiniş)
    let mut open_box: Vec<(u32, usize, usize, usize, usize, usize)> = Vec::new();
    // rowspan: pastki qatorlarga çoziladigan katak qutilari (deco raqami, qolgan qatorlar)
    let mut rs_pend: Vec<(usize, u8)> = Vec::new();
    // float: (egallangan kenglik, pastki çeti) — çap va öng
    let mut lf = (0usize, 0usize);
    let mut rf = (0usize, 0usize);
    // position: relative — siljitiladigan diapazonlar (items boşi, deco boşi, dx, dy) va quti fonlari
    let spx = |v: f32| { let t = v * k; if t < 0.0 { -(gfx::px_round(-t) as isize) } else { gfx::px_round(t) as isize } };
    // foizli kenglik + calc() px bölagi (calc(50% - 20px)) → piksel
    let pcw = |base: usize, v: f32, add: f32| ((base * (v as usize).min(100) / 100) as isize + spx(add)).max(0) as usize;
    let mut shifts: Vec<(usize, usize, usize, usize, isize, isize)> = Vec::new();
    let mut box_shifts: Vec<(usize, isize, isize)> = Vec::new();
    let mut pend: Option<(usize, usize, isize, isize)> = None;
    // height / min-height: joriy guruh (element seriyasi, kontent boşi y)
    let mut hgrp: Option<(u32, usize)> = None;
    // overflow: hidden — joriy qirquvçi guruh (seriya, items boşi, deco boşi, x, y, kenglik, quti özinikimi)
    let mut cgrp: Option<ClipGrp> = None;
    // opacity: oldingi blok elementlari (items boşi, deco boşi, alfa, fon)
    let mut fade: Option<(usize, usize, u8, Color)> = None;
    // inline-block qatori joylandi — keyingi blok raqami
    let mut skip_to: Option<usize> = None;
    // z-index: (items boşi, deco boşi, qatlam) — keyingi blokdan oldin belgilanadi
    let mut zpend: Option<(usize, usize, i16)> = None;
    let mut bi = 0;
    while bi < vis.len() {
        if let Some(s) = skip_to.take() {
            bi = s;
            if bi >= vis.len() {
                break;
            }
        }
        if let Some((i0, d0, dx, dy)) = pend.take() {
            shifts.push((i0, items.len(), d0, deco.len(), dx, dy));
        }
        if let Some(f) = fade.take() {
            apply_fade(f, items, deco);
        }
        if let Some(zp) = zpend.take() {
            set_z(zp, items, deco);
        }
        let b = vis[bi];
        // z-index: şu blok (yoki oqimdan taşqari guruh) çiqargan hamma narsa uning qatlamida
        if b.z != 0 {
            zpend = Some((items.len(), deco.len(), b.z));
        }
        // clear: float lardan pastga
        if b.clear & 1 != 0 && lf.1 > y {
            y = lf.1;
        }
        if b.clear & 2 != 0 && rf.1 > y {
            y = rf.1;
        }
        if y >= lf.1 {
            lf.0 = 0;
        }
        if y >= rf.1 {
            rf.0 = 0;
        }
        // float bilan torayişgan soha
        let (page_pad, full) = if lf.0 + rf.0 + u * 4 < full0 { (page_pad0 + lf.0, full0 - lf.0 - rf.0) } else { (page_pad0, full0) };
        // Konteynerlar zanjiri va ochiq stek bilan umumiy qism
        // flex / grid guruhi: konteyner va uni öragan qutilar — guruh atrofida
        let fg_end = if b.flex != 0 && b.flex != skip && (b.fmode == 1 || b.fmode == 3) {
            let mut j = bi;
            while j < vis.len() && vis[j].flex == b.flex {
                j += 1;
            }
            Some(j)
        } else {
            None
        };
        let chain = if fg_end.is_some() { b.fchain.clone() } else { lay_chain(b) };
        let keep = open_box.iter().zip(chain.iter()).take_while(|(o, c)| o.0 == c.ser).count();
        // overflow: hidden — guruh almaşdi: oldingisini qirqamiz, yangisini boşlaymiz
        if cgrp.map(|g| g.0) != Some(b.clip) {
            if let Some(g) = cgrp.take() {
                clip_group(g, y, items, deco);
            }
            if b.clip != 0 {
                let own = chain.get(keep).map(|c| c.ser) == Some(b.clip) && b.okind == 0 && !(b.flex != 0 && b.flex != skip && (b.fmode == 1 || b.fmode == 3));
                cgrp = Some((b.clip, items.len(), deco.len(), page_pad, y, full, own));
            }
        }
        // --- position: absolute / fixed va float: oqimdan taşqari ---
        if b.oser != 0 && b.okind != 0 {
            let mut j = bi;
            while j < vis.len() && vis[j].oser == b.oser {
                j += 1;
            }
            let run = out_of_flow(&vis[bi..j]);
            let refs: Vec<&crate::html::Block> = run.iter().collect();
            let gap = u / 2;
            let ins = b.oins;
            if b.okind >= 3 {
                // langar: eng yaqin joylaşgan ajdod (yoki sahifa)
                let a = if b.okind == 4 { anc[0] } else { anc.iter().rev().find(|a| a.0 == b.pk && b.pk != 0).copied().unwrap_or(anc[0]) };
                let (l, r) = (ins[3].map(spx), ins[1].map(spx));
                let given = match b.ow {
                    Some((v, true)) => Some(pcw(a.3, v, b.owpx)),
                    Some((v, false)) => Some(lpx(v)),
                    None => None,
                };
                let mut w = match (given, l, r) {
                    (Some(w), _, _) => w,
                    (None, Some(l), Some(r)) => (a.3 as isize - l - r).max(u as isize * 2) as usize,
                    (None, Some(l), None) => (a.3 as isize - l).max(u as isize * 4) as usize,
                    (None, None, Some(r)) => (a.3 as isize - r).max(u as isize * 4) as usize,
                    _ => full,
                }
                .max(u * 2);
                if given.is_none() && !(l.is_some() && r.is_some()) {
                    // shrink-to-fit: avval ölçab olamiz
                    let (mut ti, mut td, mut ta): (Vec<WItem>, Vec<Deco>, _) = (Vec::new(), Vec::new(), anc.clone());
                    lay(web, &refs, 0, w, 0, skip, &mut ti, &mut td, &mut ta);
                    w = items_right(&ti).clamp(u, w);
                }
                let x = match (l, r) {
                    (Some(l), _) => (a.1 as isize + l).max(0) as usize,
                    (None, Some(r)) => (a.1 as isize + a.3 as isize - r - w as isize).max(0) as usize,
                    _ => page_pad,
                };
                let yy = match ins[0] {
                    Some(t) => (a.2 as isize + spx(t)).max(0) as usize,
                    None => y,
                };
                let (i0, d0) = (items.len(), deco.len());
                lay(web, &refs, x, w, yy, skip, items, deco, anc);
                if l.is_none() && r.is_some() {
                    // quti minimal kenglikdan kengroq çiqqan bölsa — öng çet joyida qolsin
                    let real = items[i0..].iter().map(|i| i.x + i.w).chain(deco[d0..].iter().map(|d| d.x + d.w)).max().unwrap_or(x + w);
                    let over = real.saturating_sub(x + w);
                    if over > 0 {
                        for it in items[i0..].iter_mut() {
                            it.x = it.x.saturating_sub(over);
                        }
                        for d in deco[d0..].iter_mut() {
                            d.x = d.x.saturating_sub(over);
                        }
                    }
                }
            } else {
                // float: çap yoki öng çetga, matn yonidan oqadi
                let mut w = match b.ow {
                    Some((v, true)) => pcw(full0, v, b.owpx),
                    Some((v, false)) => lpx(v).min(full0),
                    None => {
                        let (mut ti, mut td, mut ta): (Vec<WItem>, Vec<Deco>, _) = (Vec::new(), Vec::new(), anc.clone());
                        lay(web, &refs, 0, full0 / 2, 0, skip, &mut ti, &mut td, &mut ta);
                        items_right(&ti).clamp(u * 2, full0 / 2)
                    }
                }
                .max(u * 2);
                if lf.0 + rf.0 + w > full0 && (lf.0 > 0 || rf.0 > 0) {
                    // sig'madi — float lar ostiga
                    y = y.max(if b.okind == 1 { lf.1 } else { rf.1 }).max(lf.1.min(rf.1));
                    if y >= lf.1 {
                        lf.0 = 0;
                    }
                    if y >= rf.1 {
                        rf.0 = 0;
                    }
                }
                w = w.min(full0.saturating_sub(lf.0 + rf.0)).max(u * 2);
                let x = if b.okind == 1 { page_pad0 + lf.0 } else { page_pad0 + full0 - rf.0 - w };
                let bottom = lay(web, &refs, x, w, y, skip, items, deco, anc);
                let f = if b.okind == 1 { &mut lf } else { &mut rf };
                if f.1 <= y {
                    f.1 = 0;
                }
                f.0 += w + gap;
                f.1 = f.1.max(bottom + u / 4);
            }
            open_box.clear();
            bi = j;
            continue;
        }
        // langar (position: relative va boşqalar) — joylaşgan elementning boşi
        if b.aser != 0 && !anc.iter().any(|a| a.0 == b.aser) && (b.flex == 0 || b.flex == skip || b.aser <= b.flex) {
            anc.push((b.aser, page_pad, y, full));
        }
        let b0 = bi;
        bi = match fg_end {
            Some(j) => j,
            None => {
                rs_pend.clear();
                bi + 1
            }
        };
        let bi = b0;
        let base_px = pxs(b.size);
        // --- Konteyner (quti) geometriyasi ---
        // Oldingi blokdan qolgan (yopilmagan) ortiqça qutilar yopiladi
        while open_box.len() > keep {
            let (_, di, ins, _, _, mb) = open_box.pop().unwrap();
            y += ins;
            deco[di].h = y - deco[di].y;
            y += mb;
        }
        // Yangi (ichma-ich) qutilar: har biri ota qutining kontent sohasida
        let opened = chain.len() > keep;
        // column-count: faqat ko'p ustunli konteynergaça bölgan qutilar oçiladi (içkilari — ustunlarda)
        let col_mode = b.cser != 0 && b.ccols > 1 && b.cser != skip && b.okind == 0 && b.ibg == 0;
        for c in chain[keep..].iter().filter(|c| !col_mode || c.ser <= b.cser) {
            let (px, pw) = open_box.last().map(|o| (o.3, o.4)).unwrap_or((page_pad, full));
            // flex ustunining özi bölgan quti: eni ustun kengligida allaqaçon hisoblangan
            let own = if c.ser == b.fcol && b.fmode == 1 && b.fw.is_some() { None } else { c.maxw };
            let cw = match own {
                Some((v, true)) => pcw(pw, v, c.wpx).min(pw),
                Some((v, false)) => lpx(v).min(pw),
                None => pw,
            }
            // inline-block qutisi: eni — ustun eni (tor nişonlar kengaytirilmaydi)
            .max(if c.ser == b.ibc { 1 } else { u * 4 });
            // min-width: kamida şunça (ota eni çegarasida)
            let cw = if c.bx.minw > 0.0 { cw.max(lpx(c.bx.minw)).min(pw.max(cw)) } else { cw };
            let cx = px + if c.center { pw.saturating_sub(cw) / 2 } else { 0 };
            let bwp = if c.bw > 0.0 { lpx(c.bw).max(1) } else { 0 };
            // aniq "padding: 0" (-0.0) — eng kiçik çekiniş qöşilmaydi
            let has_vis = c.bg.is_some() || bwp > 0 || c.bx.bgimg.is_some();
            let padp = if c.pad.is_sign_negative() { 0 } else { lpx(c.pad).max(if has_vis { u / 2 } else { 0 }) };
            // padding: V H — vertikal çekiniş alohida
            let padvp = match c.bx.padv {
                Some(v) if v.is_sign_negative() => 0,
                Some(v) => lpx(v).max(if has_vis { u / 4 } else { 0 }),
                None => padp,
            };
            let inset = padp + bwp;
            let insv = padvp + bwp;
            // margin-left / margin-right: quti siljiydi va torayadi
            let (ml, mr) = (lpx(c.bx.ml.max(0.0)).min(cw / 2), lpx(c.bx.mr.max(0.0)).min(cw / 2));
            let (cx, cw) = (cx + ml, cw.saturating_sub(ml + mr).max(u * 2));
            y += lpx(c.mt);
            let shadow = c.shadow.map(|s| (spx(s.dx) as i32, spx(s.dy) as i32, lpx(s.blur), spx(s.spread) as i32, s.color, s.alpha));
            // background-image: yuklangan rasm topilsa; ölçam ekran px ga aylantiriladi (size 3)
            let bgimg = c.bx.bgimg.and_then(|g| {
                let i = web.images.iter().position(|(s, _)| crate::css::name_hash(s) == g.url)?;
                let im = &web.images[i].1;
                let mut g = g;
                match g.size {
                    0 => (g.size, g.w) = (3, lpx(im.w as f32) as f32),
                    3 => g.w = lpx(g.w) as f32,
                    4 => (g.size, g.w) = (3, cw as f32 * g.w / 100.0),
                    _ => {}
                }
                Some((i as u16, g))
            });
            deco.push(Deco { x: cx, y, w: cw, h: 0, fill: c.bg, radius: c.radius.map(|r| if r < 0.0 { r } else { r * k }), bw: bwp, bc: c.bc.unwrap_or(0x808080), grad: c.grad, shadow, clip: None, alpha: if c.bx.bga > 0 && c.grad.is_none() { (c.op as u32 * c.bx.bga as u32 / 255).max(1) as u8 } else { c.op }, z: 0, ser: c.ser, rot: 0.0, bside: c.bside, bgimg, bsty: c.bx.bsty, ol: c.bx.ol.filter(|o| o.0 > 0.0).map(|o| (spx(o.2) as i32, lpx(o.0).max(1), o.1, o.3)), bdf: lpx(c.bx.bdf).min(60) as u8, blend: c.bx.blend, kx: 0.0, ky: 0.0, pd: 0.0, rx: 0.0, ry: 0.0 });
            if c.dx != 0.0 || c.dy != 0.0 {
                box_shifts.push((deco.len() - 1, spx(c.dx), spx(c.dy)));
            }
            y += insv;
            open_box.push((c.ser, deco.len() - 1, insv, cx + inset, cw.saturating_sub(inset * 2), lpx(c.mb)));
        }
        let (bx, bwid) = open_box.last().map(|o| (o.3, o.4)).unwrap_or((page_pad, full));
        // --- Flex / grid / jadval: ketma-ket bloklarni ustunlarga ajratamiz ---
        if fg_end.is_some() {
            let j = fg_end.unwrap_or(bi + 1);
            // konteyner qutisi (fon, padding, çegara) allaqaçon oçilgan — guruh uning kontent sohasida
            let (page_pad, full) = (bx, bwid);
            let run = &vis[bi..j];
            let mut cols: Vec<(u32, Vec<&crate::html::Block>)> = Vec::new();
            for x in run {
                match cols.iter_mut().find(|c| c.0 == x.fcol) {
                    Some(c) => c.1.push(x),
                    None => cols.push((x.fcol, alloc::vec![*x])),
                }
            }
            // order: ustunlar tartibi (barqaror saralaş — teng qiymatlar hujjat tartibida)
            if cols.iter().any(|c| c.1[0].ford != 0) {
                cols.sort_by_key(|c| c.1[0].ford);
            }
            // grid: repeat(auto-fill, minmax(N, 1fr)) — sig'adigan ustunlar soni
            let gcols = if b.fmode == 3 && b.fgmin > 0.0 {
                let g = if b.fgap > 0.0 { lpx(b.fgap) } else { u / 2 };
                ((full + g) / (lpx(b.fgmin) + g).max(1)).clamp(1, 12)
            } else {
                b.gcols.max(1) as usize
            };
            let per_row = if b.fmode == 3 { gcols.min(cols.len().max(1)) } else { cols.len().clamp(1, 8) };
            // fgap < 0 — border-collapse: kataklar bir-biriga tegib turadi
            let gap = if b.fgap > 0.0 { lpx(b.fgap) } else if b.fgap < 0.0 { 0 } else { u / 2 };
            let row_gap = if b.fgap < 0.0 { 0 } else if b.fgap > 0.0 { gap } else { u / 4 };
            y += row_gap;
            // flex-wrap: wrap — bolalar öz (belgilangan yoki tabiiy) kengligida, sig'maganlari keyingi qatorga
            let wrap = b.fopt & 1 != 0 && b.fmode == 1;
            let natural: Vec<usize> = if wrap {
                cols.iter()
                    .map(|c| match c.1[0].fw {
                        Some((v, true)) => pcw(full, v, c.1[0].fwpx).min(full),
                        Some((v, false)) => lpx(v).min(full),
                        None => {
                            let (mut ti, mut td, mut ta): (Vec<WItem>, Vec<Deco>, _) = (Vec::new(), Vec::new(), anc.clone());
                            lay(web, &c.1, 0, full, 0, b.flex, &mut ti, &mut td, &mut ta);
                            // flex: 1 (asos 0) — faqat mazmun eni; boşqalari quti foni bilan
                            let r = if c.1[0].fgrow > 0.0 { items_right(&ti) } else { td.iter().filter(|d| d.h > 0 || d.fill.is_some()).map(|d| d.x + d.w).fold(items_right(&ti), usize::max) };
                            r.clamp(u * 2, full)
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let span_of = |c: &(u32, Vec<&crate::html::Block>)| match c.1[0].fspan {
                0 | 1 => 1,
                v => (v as usize).min(gcols),
            };
            let gspan = b.fmode == 3 && cols.iter().any(|c| c.1[0].fspan > 1 || c.1[0].rspan > 1);
            let mut rows: Vec<core::ops::Range<usize>> = Vec::new();
            // grid: har elementning ustun raqami (span va grid-row: span band qilgan joylar hisobga olinadi)
            let mut gcol: Vec<usize> = alloc::vec![0; cols.len()];
            if wrap {
                let (mut s0, mut acc) = (0, 0);
                for (k, w) in natural.iter().enumerate() {
                    let need = if k == s0 { *w } else { acc + gap + w };
                    if k > s0 && need > full {
                        rows.push(s0..k);
                        s0 = k;
                        acc = *w;
                    } else {
                        acc = need;
                    }
                }
                rows.push(s0..cols.len());
            } else if gspan {
                // grid-column: span N / grid-row: span N — qator bo'ş ustun joylariga (slot) töldiriladi
                let mut occ = alloc::vec![0u8; gcols];
                let (mut s0, mut cur, mut k, mut guard) = (0usize, 0usize, 0usize, 0usize);
                let mut pend: Vec<(usize, usize, u8)> = Vec::new();
                while k < cols.len() && guard < 10_000 {
                    guard += 1;
                    let sp = span_of(&cols[k]);
                    let fit = (cur..=gcols.saturating_sub(sp)).find(|&c| occ[c..c + sp].iter().all(|&o| o == 0));
                    match fit {
                        Some(c) => {
                            gcol[k] = c;
                            cur = c + sp;
                            let rs = cols[k].1[0].rspan;
                            if rs > 1 {
                                pend.push((c, sp, rs - 1));
                            }
                            k += 1;
                        }
                        None => {
                            // qator tugadi: band joylar bir qatorga kamayadi, yangilari qöşiladi
                            if k > s0 {
                                rows.push(s0..k);
                            }
                            s0 = k;
                            cur = 0;
                            for o in occ.iter_mut() {
                                *o = o.saturating_sub(1);
                            }
                            for (c, sp, r) in pend.drain(..) {
                                for o in occ[c..c + sp].iter_mut() {
                                    *o = (*o).max(r);
                                }
                            }
                        }
                    }
                }
                if s0 < cols.len() {
                    rows.push(s0..cols.len());
                }
            } else {
                let mut k = 0;
                while k < cols.len() {
                    rows.push(k..(k + per_row).min(cols.len()));
                    k += per_row;
                }
            }
            for rr in rows {
                let row = &cols[rr.clone()];
                let n = row.len();
                let avail = full.saturating_sub(gap * (n.saturating_sub(1)));
                // Kengliklar: belgilanganlari (px / %) — qolgani teng (yoki flex-grow ulushida)
                let fixed: Vec<Option<usize>> = row
                    .iter()
                    .enumerate()
                    .map(|(k, c)| match c.1[0].fw {
                        Some((v, true)) if b.fmode != 3 => Some(pcw(full, v, c.1[0].fwpx).min(avail)),
                        Some((v, false)) if b.fmode != 3 => Some(lpx(v).min(avail)),
                        // wrap: o'smaydigan bola — tabiiy kengligida
                        _ if wrap && c.1[0].fgrow <= 0.0 => Some(natural[rr.start + k].min(avail)),
                        _ => None,
                    })
                    .collect();
                let used: usize = fixed.iter().flatten().sum();
                let grows: Vec<f32> = row.iter().zip(fixed.iter()).map(|(c, f)| if f.is_some() { 0.0 } else if c.1[0].fgrow > 0.0 { c.1[0].fgrow } else { 1.0 }).collect();
                let gsum: f32 = grows.iter().sum::<f32>().max(0.001);
                let rest = avail.saturating_sub(used);
                let widths: Vec<usize> = fixed.iter().zip(grows.iter()).map(|(f, g)| f.unwrap_or((rest as f32 * g / gsum) as usize).max(u * 2)).collect();
                let widths: Vec<usize> = if gspan {
                    let slot = full.saturating_sub(gap * (gcols - 1)) / gcols;
                    row.iter().map(|c| {
                        let sp = span_of(c);
                        slot * sp + gap * (sp - 1)
                    }).collect()
                } else {
                    widths
                };
                let total: usize = widths.iter().sum::<usize>() + gap * (n.saturating_sub(1));
                let extra = full.saturating_sub(total);
                let (mut x, step_extra) = match b.fjust {
                    1 => (page_pad + extra / 2, 0),
                    3 => (page_pad + extra, 0),
                    2 if n > 1 => (page_pad, extra / (n - 1)),
                    4 => (page_pad + extra / (2 * n), extra / n),
                    5 => (page_pad + extra / (n + 1), extra / (n + 1)),
                    _ => (page_pad, 0),
                };
                let mut bottom = y;
                let mut rs_new: Vec<(usize, u8)> = Vec::new();
                let mut spans: Vec<(usize, usize, usize, usize, usize)> = Vec::new(); // align-items uçun
                let slot = if gspan { full.saturating_sub(gap * (gcols - 1)) / gcols } else { 0 };
                for (ri, (c, w)) in row.iter().zip(widths.iter()).enumerate() {
                    if gspan {
                        x = page_pad + gcol[rr.start + ri] * (slot + gap);
                    }
                    let d0 = deco.len();
                    let i0 = items.len();
                    // dir="rtl": ustunlar (flex / grid / jadval kataklari) öngdan çapga
                    let cx = if b.rtl { (page_pad * 2 + full).saturating_sub(x + w) } else { x };
                    let yy = lay(web, &c.1, cx, *w, y, b.flex, items, deco, anc);
                    spans.push((i0, items.len(), d0, deco.len(), yy));
                    bottom = bottom.max(yy);
                    if c.1[0].rspan > 1 && deco.len() > d0 {
                        rs_new.push((d0, c.1[0].rspan - 1));
                    }
                    x += w + gap + step_extra;
                }
                // align-items: center / flex-end — past bölaklar qator balandligida suriladi
                let al0 = (b.fopt >> 1) & 3;
                if b.fmode == 1 {
                    for (ci, &(i0, i1, d0, d1, yy)) in spans.iter().enumerate() {
                        // align-self ustun uçun konteyner align-items ni almaştiradi
                        let al = match row[ci].1[0].fself {
                            0 => al0,
                            3 => 0,
                            v => v,
                        };
                        if al == 0 {
                            continue;
                        }
                        let dy = if al == 1 { (bottom - yy) / 2 } else { bottom - yy };
                        if dy > 0 {
                            for it in items[i0..i1].iter_mut() {
                                it.y += dy;
                            }
                            for d in deco[d0..d1].iter_mut() {
                                d.y += dy;
                            }
                        }
                    }
                }
                // Yuqoridan kelayotgan rowspan kataklari shu qator pastigaça çoziladi
                for (di, left) in rs_pend.iter_mut() {
                    if let Some(d) = deco.get_mut(*di) {
                        d.h = d.h.max(bottom.saturating_sub(d.y));
                    }
                    *left -= 1;
                }
                rs_pend.retain(|p| p.1 > 0);
                rs_pend.extend(rs_new);
                y = bottom + row_gap;
            }
            // keyingi blok bilan umumiy bölmagan qutilar (konteyner) yopiladi
            let nk = vis.get(j).map_or(0, |n| {
                let nc = blk_chain(n, skip);
                open_box.iter().zip(nc.iter()).take_while(|(o, c)| o.0 == c.ser).count()
            });
            while open_box.len() > nk {
                let (_, di, ins, _, _, mb) = open_box.pop().unwrap();
                y += ins;
                deco[di].h = y - deco[di].y;
                y += mb;
            }
            for o in open_box.iter() {
                deco[o.1].h = y - deco[o.1].y;
            }
            continue;
        }
        // --- display: inline-block: ketma-ket qutilar qatorda yonma-yon, sig'masa keyingi qatorga ---
        if b.ibg != 0 && b.okind == 0 {
            let mut j = bi + 1;
            while j < vis.len() && vis[j].ibg == b.ibg && vis[j].okind == 0 {
                j += 1;
            }
            let cols = ib_columns(&vis[bi..j]);
            let gap = gfx::text_width(" ", pxs(b.size)).max(2);
            y += u / 8;
            // kengliklar: width (px / %) yoki mazmunga teng (shrink-to-fit)
            let widths: Vec<usize> = cols
                .iter()
                .map(|c| {
                    let h = &c.1[0];
                    match h.ibw {
                        Some((v, true)) => pcw(bwid, v, h.ibwpx).min(bwid),
                        Some((v, false)) => lpx(v).min(bwid),
                        None => {
                            let refs: Vec<&crate::html::Block> = c.1.iter().collect();
                            let (mut ti, mut td, mut ta): (Vec<WItem>, Vec<Deco>, _) = (Vec::new(), Vec::new(), anc.clone());
                            lay(web, &refs, 0, bwid, 0, skip, &mut ti, &mut td, &mut ta);
                            items_right(&ti).clamp(u, bwid)
                        }
                    }
                    .max(2)
                })
                .collect();
            // qatorlarga bölaş: sig'magan quti keyingi qatorga
            let mut rows: Vec<(usize, usize)> = Vec::new();
            let (mut r0, mut used) = (0usize, 0usize);
            for (k, w) in widths.iter().enumerate() {
                let need = if k > r0 { used + gap + w } else { *w };
                if k > r0 && need > bwid {
                    rows.push((r0, k));
                    (r0, used) = (k, *w);
                } else {
                    used = need;
                }
            }
            rows.push((r0, cols.len()));
            let mut first = true;
            for &(a, e) in &rows {
                if !first {
                    y += u / 6;
                }
                first = false;
                let row_w: usize = widths[a..e].iter().sum::<usize>() + gap * (e - a - 1);
                let x0 = bx + match b.ijust {
                    1 => bwid.saturating_sub(row_w) / 2,
                    3 => bwid.saturating_sub(row_w),
                    _ => 0,
                };
                // (items boşi, oxiri, deco boşi, oxiri, balandlik, birinçi matn qatori pastki çeti, vertical-align)
                let mut laid: Vec<(usize, usize, usize, usize, usize, usize, u8)> = Vec::new();
                let mut x = x0;
                for k in a..e {
                    let refs: Vec<&crate::html::Block> = cols[k].1.iter().collect();
                    let (i0, d0) = (items.len(), deco.len());
                    let cx = if b.rtl { (bx * 2 + bwid).saturating_sub(x + widths[k]) } else { x };
                    let bot = lay(web, &refs, cx, widths[k], y, skip, items, deco, anc);
                    let h = bot.saturating_sub(y);
                    let base = items[i0..].iter().find(|i| i.img.is_none()).map(|i| (i.y + i.h).saturating_sub(y)).unwrap_or(h);
                    laid.push((i0, items.len(), d0, deco.len(), h, base, cols[k].1[0].iva));
                    x += widths[k] + gap;
                }
                // vertical-align: baseline — birinçi qator pastki çetlari bir çiziqda; middle / top / bottom — qator balandligida
                let maxb = laid.iter().filter(|l| l.6 == 0).map(|l| l.5).max().unwrap_or(0);
                let rowh = laid.iter().map(|l| if l.6 == 0 { l.4 + (maxb - l.5) } else { l.4 }).max().unwrap_or(0);
                for l in &laid {
                    let dy = match l.6 {
                        0 => maxb - l.5,
                        1 => rowh.saturating_sub(l.4) / 2,
                        3 => rowh.saturating_sub(l.4),
                        _ => 0,
                    };
                    if dy > 0 {
                        for it in items[l.0..l.1].iter_mut() {
                            it.y += dy;
                        }
                        for d in deco[l.2..l.3].iter_mut() {
                            d.y += dy;
                        }
                    }
                }
                y += rowh;
            }
            y += u / 8;
            // keyingi blok bilan umumiy bölmagan qutilar yopiladi
            let nk = vis.get(j).map_or(0, |n| {
                let nc = lay_chain(n);
                open_box.iter().zip(nc.iter()).take_while(|(o, c)| o.0 == c.ser).count()
            });
            while open_box.len() > nk {
                let (_, di, ins, _, _, mb) = open_box.pop().unwrap();
                y += ins;
                deco[di].h = y - deco[di].y;
                y += mb;
            }
            for o in open_box.iter() {
                deco[o.1].h = y - deco[o.1].y;
            }
            skip_to = Some(j);
            continue;
        }
        // --- column-count: konteyner bloklari ustunlarga taqsimlanadi ---
        if col_mode {
            let mut j = bi + 1;
            while j < vis.len() && vis[j].cser == b.cser {
                j += 1;
            }
            let n = b.ccols as usize;
            let cg = lpx(b.cgap).max(u / 2);
            let colw = bwid.saturating_sub(cg * (n - 1)) / n;
            let cs = b.cser;
            let copies: Vec<crate::html::Block> = vis[bi..j]
                .iter()
                .map(|x| {
                    let mut c = (*x).clone();
                    c.outer.retain(|o| o.ser > cs);
                    if c.bgk != 0 && c.bgk <= cs {
                        (c.bg, c.bgk, c.pad, c.bw, c.bc, c.radius) = (None, 0, 0.0, 0.0, None, [0.0; 4]);
                        (c.grad, c.shadow, c.bx) = (None, None, crate::css::BoxX::NONE);
                    }
                    c.cser = 0;
                    c
                })
                .collect();
            let refs: Vec<&crate::html::Block> = copies.iter().collect();
            let (mut ti, mut td): (Vec<WItem>, Vec<Deco>) = (Vec::new(), Vec::new());
            let bot = lay(web, &refs, bx, colw, y, skip, &mut ti, &mut td, anc);
            let h = bot.saturating_sub(y);
            let target = h.div_ceil(n).max(1);
            // ustun boşlari: maqsad balandlikdan keyingi birinçi element yuqorisi
            let mut tops: Vec<usize> = ti.iter().map(|i| i.y.saturating_sub(y)).collect();
            tops.sort_unstable();
            let mut br = alloc::vec![0usize; n];
            for c in 1..n {
                br[c] = tops.iter().copied().find(|&t| t >= c * target).unwrap_or(h).max(br[c - 1]);
            }
            let col_of = |t: usize| (0..n).rev().find(|&c| br[c] <= t).unwrap_or(0);
            // ustunlar bir xil balandlikdan boşlanadi (birinçi qator bo'şligi saqlanadi)
            let t0 = tops.first().copied().unwrap_or(0);
            let sh: Vec<usize> = br.iter().enumerate().map(|(c, &v)| if c == 0 { 0 } else { v.saturating_sub(t0) }).collect();
            let mut newbot = y;
            for it in ti.iter_mut() {
                let c = col_of(it.y.saturating_sub(y));
                it.x += c * (colw + cg);
                it.y -= sh[c];
                newbot = newbot.max(it.y + it.h);
            }
            for d in td.iter_mut() {
                let c = col_of(d.y.saturating_sub(y));
                d.x += c * (colw + cg);
                d.y = d.y.saturating_sub(sh[c]);
                newbot = newbot.max(d.y + d.h);
            }
            items.extend(ti);
            deco.extend(td);
            y = newbot + u / 4;
            let nk = vis.get(j).map_or(0, |nb| {
                let nc = lay_chain(nb);
                open_box.iter().zip(nc.iter()).take_while(|(o, c)| o.0 == c.ser).count()
            });
            while open_box.len() > nk {
                let (_, di, ins, _, _, mb) = open_box.pop().unwrap();
                y += ins;
                deco[di].h = y - deco[di].y;
                y += mb;
            }
            for o in open_box.iter() {
                deco[o.1].h = y - deco[o.1].y;
            }
            skip_to = Some(j);
            continue;
        }
        if b.op < 255 {
            // quti özi ham şaffof bölsa — matn uning ortidagi (sahifa) fon bilan aralaşadi
            let back = if b.bop < 255 { page_bg } else { b.bg.unwrap_or(page_bg) };
            fade = Some((items.len(), deco.len(), b.op, back));
        }
        if b.rdx != 0.0 || b.rdy != 0.0 {
            pend = Some((items.len(), deco.len(), spx(b.rdx), spx(b.rdy)));
        }
        let pad = bx;
        let maxw = bwid;
        let (indent, gap_top, gap_bot) = match b.kind {
            HK::H(1) => (0, u, u / 2),
            HK::H(_) => (0, u * 2 / 3, u / 4),
            HK::Li(d, _) => (d as usize * u * 3 / 2, u / 8, u / 8),
            HK::Pre => (u / 2, u / 2, u / 2),
            HK::Quote => (u * 3 / 2, u / 2, u / 2),
            HK::Hr => (0, u / 2, u / 2),
            HK::Img => (0, u / 3, u / 3),
            HK::P => (0, u / 4, u / 3),
            HK::Indent(d) => (d as usize * u * 2, u / 8, u / 4),
        };
        let bcol = b.color.unwrap_or(match b.kind {
            HK::H(_) => head_col,
            HK::Quote => mix(text_col, page_bg, 70),
            _ => text_col,
        });
        // birinçi blok qutida — yuqori bo'şliqsiz
        let first_in_box = b.bgk != 0 && opened;
        y += if first_in_box { 0 } else { gap_top } + if b.bgk == 0 { lpx(b.mt) } else { 0 };
        let y_block = y;
        // keyingi blok bilan umumiy konteynerlar soni — qolganlari şu blokdan keyin yopiladi
        let next_keep = vis.get(bi + 1).map_or(0, |n| {
            let nc = blk_chain(n, skip);
            open_box.iter().zip(nc.iter()).take_while(|(o, c)| o.0 == c.ser).count()
        });
        let last_in_box = b.bgk != 0 && next_keep < open_box.len();
        if b.hser != 0 && hgrp.map(|g| g.0) != Some(b.hser) {
            hgrp = Some((b.hser, y_block));
        }
        let last_in_h = b.hser != 0 && vis.get(bi + 1).is_none_or(|n| n.hser != b.hser);
        let close_box = |y: &mut usize, deco: &mut Vec<Deco>, open_box: &mut Vec<(u32, usize, usize, usize, usize, usize)>| {
            // height: keyingi blok belgilangan balandlikdan keyin (kontent taşib çiqişi mumkin);
            // min-height: kamida şunça
            if let Some((_, y0)) = hgrp.filter(|_| last_in_h) {
                let t = y0 + lpx(b.hmin);
                *y = if b.hfix { t } else { (*y).max(t) };
                // max-height / line-clamp: ortiqça mazmun quti ostidan çiqadi (overflow: hidden — qirqiladi)
                if b.hmax > 0.0 {
                    *y = (*y).min(y0 + lpx(b.hmax));
                }
            }
            while open_box.len() > next_keep {
                let (_, di, ins, _, _, mb) = open_box.pop().unwrap();
                *y += ins;
                deco[di].h = *y - deco[di].y;
                *y += mb;
            }
            for o in open_box.iter() {
                deco[o.1].h = *y - deco[o.1].y;
            }
        };
        if b.kind == HK::Hr {
            deco.push(dfill(pad, y, maxw, 1, if dark { 0x34405a } else { 0xc7ccd6 }));
            y += 1 + gap_bot;
            close_box(&mut y, deco, &mut open_box);
            continue;
        }
        if b.kind == HK::Img {
            let (aw, ah) = (b.iw as f32, b.ih as f32);
            // <canvas>: öz piksel buferi (JS çizadi), şaffof joylarda sahifa foni
            if let Some(n) = b.src.strip_prefix("canvas:").and_then(|n| n.parse::<usize>().ok()).filter(|&n| n < doc.canvases.len()) {
                let cv = &doc.canvases[n];
                let nw = lpx(cv.w as f32).max(1);
                let w = nw.min(maxw).max(1);
                let h = (lpx(cv.h as f32) * w / nw).max(1);
                let x = pad + match b.align {
                    1 => (maxw - w) / 2,
                    2 => maxw - w,
                    _ => 0,
                };
                items.push(WItem {
                    x, y, w, h, text: String::new(), col: text_col, px: small(), mono: false, link: b.spans.first().and_then(|s| s.link.clone()),
                    el: b.el, button: false, underline: false, img: Some(CANVAS_IMG + n), input: NO_EL, fx: 0, bold: false, det: NO_EL, clip: None, z: 0, ls: 0, tsh: None, ioff: (0, 0), filt: None, deco: 0, rot: 0, vs: 0, font: 0 });
                y += h + if last_in_box { 0 } else { gap_bot };
                close_box(&mut y, deco, &mut open_box);
                continue;
            }
            let found = web.images.iter().position(|(s, _)| *s == b.src);
            let (w, h) = match found {
                Some(i) => {
                    let im = &web.images[i].1;
                    // width/height atributlari (CSS px) bölsa — şunday, aks holda tabiiy ölçam
                    let (nw, nh) = match (b.iw, b.ih) {
                        (0, 0) => (im.w, im.h),
                        (_, 0) => (lpx(aw), lpx(aw) * im.h / im.w.max(1)),
                        (0, _) => (lpx(ah) * im.w / im.h.max(1), lpx(ah)),
                        _ => (lpx(aw), lpx(ah)),
                    };
                    let w = nw.min(maxw).max(1);
                    (w, nh * w / nw.max(1))
                }
                None if b.iw > 0 => (lpx(aw).min(maxw), if b.ih > 0 { lpx(ah) } else { u * 3 }),
                None => (maxw.min(u * 12), u * 3),
            };
            let x = pad + match b.align {
                1 => (maxw - w) / 2,
                2 => maxw - w,
                _ => 0,
            };
            let alt = b.spans.first().map(|s| s.text.clone()).unwrap_or_default();
            let link = b.spans.first().and_then(|s| s.link.clone());
            if found.is_none() {
                deco.push(dfill(x, y, w, h, if dark { 0x232a38 } else { 0xe4e7ec }));
            }
            // object-fit: rasm qutiga (w × h) nisbati saqlangan holda joylanadi, kerak bölsa qirqiladi
            let (mut ix, mut iy, mut iw, mut ih, mut iclip, mut ioff) = (x, y, w, h, None, (0i16, 0i16));
            if let (Some(i), true) = (found, b.fit != 0 && b.iw > 0 && b.ih > 0) {
                let im = &web.images[i].1;
                                let (fw, fh) = (im.w.max(1) as f32, im.h.max(1) as f32);
                let (nw, nh) = (fw, fh); // tabiiy ölçam (ekran px)
                let (sc_c, sc_v) = ((w as f32 / fw).min(h as f32 / fh), (w as f32 / fw).max(h as f32 / fh));
                let scale = match b.fit {
                    1 => sc_c,
                    2 => sc_v,
                    3 => nw / fw,
                    _ => sc_c.min(nw / fw).min(nh / fh),
                };
                let (dw, dh) = (((fw * scale) as usize).max(1), ((fh * scale) as usize).max(1));
                // çap çetdan çiqsa — element çegarasida, çiziş siljişi (ioff) bilan
                let ox = (w as isize - dw as isize) / 2;
                ix = (x as isize + ox).max(x as isize).max(0) as usize;
                ioff.0 = ox.min(0) as i16;
                iy = (y as isize + (h as isize - dh as isize) / 2).max(0) as usize;
                (iw, ih) = (dw, dh);
                if dw > w || dh > h {
                    iclip = Some((x, y, w, h));
                }
            }
            items.push(WItem {
                x: ix, y: iy, w: iw, h: ih,
                text: if found.is_some() { String::new() } else { alloc::format!("[rasm] {}", alt) },
                col: mix(text_col, page_bg, 110),
                px: small(), mono: false, link, el: b.el, button: false, underline: false, img: found, input: NO_EL, fx: 0, bold: false, det: NO_EL, clip: iclip, z: 0, ls: 0, tsh: None, ioff, filt: b.ifilt.filter(|f| f.is_color() || f.blur > 0.0), deco: 0, rot: 0, vs: 0, font: 0 });
            y += h + if last_in_box { 0 } else { gap_bot };
            close_box(&mut y, deco, &mut open_box);
            continue;
        }
        // dir="rtl": chekiniş (ro'yxat, iqtibos) öng tomonda, belgilar — öngda
        let rtl = b.rtl;
        let x0 = pad + if rtl { 0 } else { indent };
        let xr = pad + maxw - if rtl { indent } else { 0 };
        if b.summary {
            // ▶ / ▼ — bosilsa <details> oçiladi
            let open = doc.details.get(b.det as usize).copied().unwrap_or(false);
            let t = String::from(if open { "▼" } else { "▶" });
            let tw = gfx::text_width(&t, base_px);
            items.push(WItem { x: if rtl { xr.saturating_sub(tw) } else { x0 }, y, w: tw + u / 2, h: base_px, text: t, col: mix(bcol, page_bg, 60), px: base_px, mono: false, link: None, el: NO_EL, button: false, underline: false, img: None, input: NO_EL, fx: 0, bold: false, det: b.det, clip: None, z: 0, ls: 0, tsh: None, ioff: (0, 0), filt: None, deco: 0, rot: 0, vs: 0, font: 0 });
        }
        let x0 = if b.summary && !rtl { x0 + base_px + u / 3 } else { x0 };
        let xr = if b.summary && rtl { xr.saturating_sub(base_px + u / 3) } else { xr };
        // ro'yxat belgisi: ltr — matndan çapda, rtl — öngda
        let mark_x = |tw: usize| if rtl { xr + u / 3 } else { x0.saturating_sub(tw + u / 3) };
        if let HK::Li(d, n) = b.kind {
            if b.mark == crate::html::MARK_NONE {
                // list-style-type: none — belgisiz
            } else if b.mark.is_empty() && n == 0 {
                // ichma-ich ro'yxatlar: ● ○ ■
                let t = String::from(match (d.max(1) - 1) % 3 {
                    0 => "•",
                    1 => "◦",
                    _ => "▪",
                });
                let tw = gfx::text_width(&t, base_px);
                items.push(WItem { x: mark_x(tw), y, w: tw, h: base_px, text: t, col: b.mcol.unwrap_or(mix(bcol, page_bg, 60)), px: base_px, mono: false, link: None, el: NO_EL, button: false, underline: false, img: None, input: NO_EL, fx: 0, bold: false, det: NO_EL, clip: None, z: 0, ls: 0, tsh: None, ioff: (0, 0), filt: None, deco: 0, rot: 0, vs: 0, font: 0 });
            } else {
                let t = if b.mark.is_empty() { alloc::format!("{}.", n) } else { b.mark.clone() };
                let tw = gfx::text_width(&t, base_px);
                items.push(WItem { x: mark_x(tw), y, w: tw, h: base_px, text: t, col: b.mcol.unwrap_or(mix(bcol, page_bg, 70)), px: base_px, mono: false, link: None, el: NO_EL, button: false, underline: false, img: None, input: NO_EL, fx: 0, bold: false, det: NO_EL, clip: None, z: 0, ls: 0, tsh: None, ioff: (0, 0), filt: None, deco: 0, rot: 0, vs: 0, font: 0 });
            }
        }
        if b.kind == HK::Pre {
            let all: String = b.spans.iter().map(|s| s.text.as_str()).collect();
            let lhm = if b.lh > 0.0 { ((base_px as f32 * b.lh) as usize).max(1) } else { gfx::line_height(base_px, Font::Mono).max(base_px + 3) };
            let lines: Vec<&str> = all.lines().collect();
            let h = lines.len() * lhm + u;
            deco.push(dfill(pad, y, maxw, h, if b.bgk != 0 && b.bg.is_some() { mix(b.bg.unwrap(), 0x000000, 20) } else if dark { 0x10151f } else { 0xeef0f3 }));
            let mut yy = y + u / 2;
            for l in lines {
                let w = gfx::text_width_mono(l, base_px);
                let off = match b.align {
                    1 => (xr - x0).saturating_sub(w) / 2,
                    2 => (xr - x0).saturating_sub(w),
                    _ => 0,
                };
                items.push(WItem { x: x0 + off, y: yy, w, h: base_px, text: String::from(l), col: b.color.unwrap_or(if dark { 0xd7e3c8 } else { 0x24292f }), px: base_px, mono: true, link: None, el: b.el, button: false, underline: false, img: None, input: NO_EL, fx: 0, bold: false, det: NO_EL, clip: None, z: 0, ls: 0, tsh: None, ioff: (0, 0), filt: None, deco: 0, rot: 0, vs: 0, font: 0 });
                yy += lhm;
            }
            y += h + if last_in_box { 0 } else { gap_bot };
            close_box(&mut y, deco, &mut open_box);
            continue;
        }
        // Qatorlarga bölib joylaş (tekislaş bilan); white-space: nowrap / pre — o'ralmaydi,
        // pre / pre-wrap / pre-line — \n yangi qator
        let nowrap = b.ws == 1 || b.ws == 2;
        let keepnl = b.ws >= 2;
        // text-indent: birinçi qator çekinişi (ltr)
        let mut x = if !rtl && b.tind > 0.0 { (x0 + lpx(b.tind)).min(xr.saturating_sub(u)) } else { x0 };
        let mut line_start = items.len();
        let mut starts = alloc::vec![line_start];
        // line-height: kö'paytuvçi (0 — normal = 1.4); matn qator içida markazlanadi (yarim oraliq)
        let lhf = b.lh;
        let norm = |px: usize| if lhf > 0.0 { ((px as f32 * lhf) as usize).max(1) } else { px * 14 / 10 };
        let lead = if lhf > 0.0 { norm(base_px).saturating_sub(base_px) / 2 } else { 0 };
        let mut line_h = norm(base_px);
        let line_w = xr - x0;
        // Qatorni tekislaş: 1 — markaz, 2 — öng, 3 — justify (oxirgi qatordan taşqari).
        // Qator oxiridagi böşliq hisobga olinmaydi (öngga tekislangan matn çetga taqaladi).
        let finish = |items: &mut Vec<WItem>, start: usize, x: usize, last: bool| {
            if b.align == 0 || start >= items.len() {
                return;
            }
            let tail = items.last().map(|it| {
                if it.img.is_none() && it.input == NO_EL && it.text.ends_with(' ') {
                    if it.mono { gfx::text_width_mono(" ", it.px) } else { gfx::text_width(" ", it.px) }
                } else {
                    0
                }
            }).unwrap_or(0);
            let used = (x - x0).saturating_sub(tail);
            let free = line_w.saturating_sub(used);
            if b.align == 3 {
                if last {
                    if rtl {
                        for it in items[start..].iter_mut() {
                            it.x += free;
                        }
                    }
                    return;
                }
                // bo'şliqlar (söz oxiridagi ' ') orasida teng taqsimlaymiz
                let n = items.len() - start;
                let gaps = items[start..n + start - 1].iter().filter(|it| it.text.ends_with(' ')).count();
                if gaps == 0 {
                    return;
                }
                let mut k = 0;
                for it in items[start..].iter_mut() {
                    it.x += free * k / gaps;
                    if it.text.ends_with(' ') {
                        k += 1;
                    }
                }
                return;
            }
            let off = if b.align == 1 { free / 2 } else { free };
            for it in items[start..].iter_mut() {
                it.x += off;
            }
        };
        for s in &b.spans {
            let spx = pxs(s.size);
            // @font-face: span oilasi uçun röyxatdan ötgan shrift (0 — standart atlas) va u aynan qalin yuzmi
            let (sfont, sexact) = if s.code { (0, false) } else { s.fams.iter().filter(|&&f| f != 0).map(|&f| gfx::ttf::find(f, s.bold, s.fx & crate::html::FX_ITALIC != 0)).find(|r| r.0 != 0).unwrap_or((0, false)) };
            let meas = |t: &str| if sfont != 0 { gfx::ttf::text_width(sfont, t, spx) } else { gfx::text_width(t, spx) };
            if s.br {
                finish(items, line_start, x, true);
                x = x0;
                y += line_h;
                line_start = items.len();
                starts.push(line_start);
                line_h = norm(base_px);
                continue;
            }
            // Forma maydoni (matn, parol, belgilaş, yuboriş)
            if s.input != NO_EL && !s.button {
                let inp = &doc.inputs[s.input as usize];
                let (ww, hh) = match inp.kind {
                    2 => (spx + u / 2, spx),
                    7 => (spx * 2, spx * 6 / 5),
                    8 => ((u * 8).min(maxw), spx),
                    9 => ((u * 8).min(maxw), spx * 2 / 3),
                    1 => (gfx::text_width(&inp.value, spx) + u * 3 / 2, spx * 7 / 5),
                    _ => ((inp.size.clamp(4, 60) as usize * spx * 11 / 20).min(maxw), spx * 8 / 5),
                };
                if x + ww > xr && x > x0 && !nowrap {
                    finish(items, line_start, x, false);
                    x = x0;
                    y += line_h;
                    line_start = items.len();
                    starts.push(line_start);
                }
                line_h = line_h.max(hh + u / 2);
                items.push(WItem { x, y, w: ww, h: hh, text: String::new(), col: bcol, px: spx, mono: false, link: None, el: s.el, button: false, underline: false, img: None, input: s.input, fx: 0, bold: false, det: NO_EL, clip: None, z: 0, ls: 0, tsh: None, ioff: (0, 0), filt: None, deco: 0, rot: 0, vs: 0, font: 0 });
                x += ww + u / 3;
                continue;
            }
            let c = s.color.unwrap_or(if s.link.is_some() { link_col } else if s.code { code_col } else { bcol });
            let mut rest = s.text.as_str();
            while !rest.is_empty() {
                let cut = if s.button {
                    rest.len()
                } else if keepnl && rest.starts_with('\n') {
                    1
                } else if keepnl {
                    match rest.find([' ', '\n']) {
                        Some(i) if rest.as_bytes()[i] == b'\n' => i,
                        Some(i) => i + 1,
                        None => rest.len(),
                    }
                } else {
                    rest.find(' ').map(|i| i + 1).unwrap_or(rest.len())
                };
                let mut word = &rest[..cut];
                rest = &rest[cut..];
                // word-break: break-all / overflow-wrap — qatorga sig'maydigan söz bölinadi
                if b.wb && !nowrap && word.len() > 1 {
                    let room = if x > x0 { xr.saturating_sub(x) } else { xr.saturating_sub(x0) };
                    if meas(word.trim_end()) > xr.saturating_sub(x0) {
                        let mut p = 0;
                        for (i, ch) in word.char_indices().skip(1).take(400) {
                            if meas(&word[..i]) > room {
                                break;
                            }
                            p = i;
                            let _ = ch;
                        }
                        if p == 0 && x > x0 {
                            p = 0; // keyingi qatorda qayta urinib köriladi
                        } else if p == 0 {
                            p = word.chars().next().map(|c| c.len_utf8()).unwrap_or(word.len());
                        }
                        if p > 0 && p < word.len() {
                            let start = word.as_ptr() as usize - s.text.as_ptr() as usize;
                            rest = &s.text[start + p..];
                            word = &word[..p];
                        } else if p == 0 {
                            // hozirgi qatorni yopib, sözni yangi qatordan boşlaymiz
                            finish(items, line_start, x, false);
                            x = x0;
                            y += line_h;
                            line_start = items.len();
                            starts.push(line_start);
                            line_h = norm(base_px);
                            let start = word.as_ptr() as usize - s.text.as_ptr() as usize;
                            rest = &s.text[start..];
                            continue;
                        }
                    }
                }
                if word == "\n" {
                    finish(items, line_start, x, true);
                    x = x0;
                    y += line_h;
                    line_start = items.len();
                    starts.push(line_start);
                    line_h = norm(base_px);
                    continue;
                }
                // letter-spacing: har belgidan keyin qöşimça (manfiy — qisiş) oraliq
                let lsp = spx_ls(s.ls, k);
                let ww = ((if s.code { gfx::text_width_mono(word, spx) } else { meas(word) }) as isize + lsp as isize * word.chars().count() as isize).max(1) as usize
                    + if s.button || s.fx & crate::html::FX_KBD != 0 { u / 2 } else { 0 }
                    + if s.bold && !sexact { 1 } else { 0 };
                if x + ww > xr && x > x0 && !nowrap {
                    finish(items, line_start, x, false);
                    x = x0;
                    y += line_h;
                    line_start = items.len();
                    starts.push(line_start);
                    line_h = norm(base_px);
                    if word == " " {
                        continue;
                    }
                }
                line_h = line_h.max(norm(spx));
                // Tayanç çiziq (baseline) böyiça tekislaş: kiçik matn pastga suriladi
                let off = base_px.saturating_sub(spx) * 4 / 5;
                let yo = lead + if s.fx & crate::html::FX_SUP != 0 { y.saturating_sub(spx / 6) } else if s.fx & crate::html::FX_SUB != 0 { y + base_px * 2 / 5 } else { y + off };
                items.push(WItem { x, y: yo, w: ww, h: spx, text: String::from(word), col: c, px: spx, mono: s.code, link: s.link.clone(), el: s.el, button: s.button, underline: s.link.is_some() && s.underline, img: None, input: s.input, fx: s.fx, bold: s.bold && !sexact, det: if b.summary { b.det } else { NO_EL }, clip: None, z: 0, ls: lsp, tsh: s.tsh.map(|(dx, dy, c)| (spx_ls(dx, k), spx_ls(dy, k), c)), ioff: (0, 0), filt: None, deco: s.deco, rot: 0, vs: 0, font: sfont });
                x += ww;
            }
        }
        finish(items, line_start, x, true);
        // text-overflow: ellipsis — sig'magan qator '…' bilan tugaydi (oxiridan boşlab, indekslar siljimasin)
        if b.ellip {
            for k in (0..starts.len()).rev() {
                let e = starts.get(k + 1).copied().unwrap_or(items.len());
                ellipsize(items, starts[k], e, xr);
            }
        }
        // -webkit-line-clamp: oxirgi körinadigan qator '…' bilan tugaydi
        let lc = b.bx.lclamp as usize;
        if lc > 0 && starts.len() > lc {
            let (a, e) = (starts[lc - 1], starts[lc].min(items.len()));
            if let Some(j) = (a..e).rev().find(|&j| !items[j].text.trim().is_empty() && items[j].img.is_none()) {
                let it = &items[j];
                let tw = |t: &str| (if it.mono { gfx::text_width_mono(t, it.px) } else if it.font != 0 { gfx::ttf::text_width(it.font, t, it.px) } else { gfx::text_width(t, it.px) }) + it.bold as usize;
                let ew = tw("…");
                if it.x + it.w + ew <= xr {
                    let it = &mut items[j];
                    it.text = alloc::format!("{}…", it.text.trim_end());
                    it.w += ew;
                } else {
                    ellipsize(items, a, j + 1, (it.x + it.w).saturating_sub(1));
                }
            }
        }
        // ::first-line — birinçi qator sözlari rang / qalinlik / bezakni oladi
        if let Some((fc, fb, fd)) = b.fline {
            let e = starts.get(1).copied().unwrap_or(items.len());
            for it in items[starts[0]..e].iter_mut().filter(|it| !it.text.is_empty() && it.img.is_none()) {
                if let Some(c) = fc {
                    it.col = c;
                }
                it.bold |= fb;
                if fd != 0 {
                    it.deco = fd;
                }
            }
        }
        // background-clip: text — blok matni gradient bilan: har söz öz örnidagi rang oraliğini oladi
        if let Some(g) = b.tgrad.filter(|g| g.n >= 2) {
            let s0 = starts[0];
            let (gx0, gx1) = items[s0..].iter().filter(|it| !it.text.trim().is_empty()).fold((usize::MAX, 0), |a, it| (a.0.min(it.x), a.1.max(it.x + it.w)));
            let (gy0, gy1) = items[s0..].iter().fold((usize::MAX, 0), |a, it| (a.0.min(it.y), a.1.max(it.y + it.h)));
            if gx0 < gx1 {
                let ang = g.angle & 0x3ff;
                let horiz = g.angle & 0xf000 == 0 && ((45..=135).contains(&ang) || (225..=315).contains(&ang));
                let rev = horiz && ang > 180;
                let gw = (gx1 - gx0).max(1);
                let gh = gy1.saturating_sub(gy0).max(1);
                for it in items[s0..].iter_mut().filter(|it| !it.text.is_empty()) {
                    let at = |v: usize| -> Color {
                        let t = if horiz { (v.saturating_sub(gx0) * 1000 / gw).min(1000) } else { ((it.y + it.h / 2).saturating_sub(gy0) * 1000 / gh).min(1000) };
                        gfx::grad_color(&g.stops[..g.n as usize], if rev { 1000 - t } else { t } as u32)
                    };
                    let (c0, c1) = (at(it.x), at(it.x + it.w));
                    it.col = c0;
                    it.deco = (it.deco & !0xff_ffff) | TD_GRAD | (c1 & 0xff_ffff);
                }
            }
        }
        y += line_h;
        if b.kind == HK::Quote {
            deco.push(dfill(if rtl { (pad + maxw).saturating_sub(u / 2 + 3) } else { pad + u / 2 }, y_block, 3, y - y_block, accent()));
        }
        if b.kind == HK::H(1) && b.bgk == 0 {
            deco.push(dfill(pad, y + u / 6, maxw, 1, if dark { 0x2a3346 } else { 0xd0d5dd }));
            y += u / 3;
        }
        if !last_in_box {
            y += gap_bot;
        }
        if b.bgk == 0 {
            y += lpx(b.mb);
        }
        close_box(&mut y, deco, &mut open_box);
    }
    if let Some((i0, d0, dx, dy)) = pend.take() {
        shifts.push((i0, items.len(), d0, deco.len(), dx, dy));
    }
    if let Some(zp) = zpend.take() {
        set_z(zp, items, deco);
    }
    if let Some(f) = fade.take() {
        apply_fade(f, items, deco);
    }
    if let Some(g) = cgrp.take() {
        clip_group(g, y, items, deco);
    }
    // position: relative — joylaşuvdan keyin siljitamiz (oqimdagi joyi saqlanadi)
    let mv = |v: usize, d: isize| (v as isize + d).max(0) as usize;
    for (i0, i1, d0, d1, dx, dy) in shifts {
        for it in items[i0..i1].iter_mut() {
            (it.x, it.y) = (mv(it.x, dx), mv(it.y, dy));
        }
        for d in deco[d0..d1].iter_mut() {
            (d.x, d.y) = (mv(d.x, dx), mv(d.y, dy));
        }
    }
    for (di, dx, dy) in box_shifts {
        if let Some(d) = deco.get_mut(di) {
            (d.x, d.y) = (mv(d.x, dx), mv(d.y, dy));
        }
    }
    // float lar konteyner içida qoladi
    y.max(lf.1).max(rf.1)
}

fn draw_browser(win: &Window) {
    let u = body();
    draw_tabs(win);
    let Some(web) = &win.web else { return };
    let (by, bh, btns, (ax, ay, aw, ah), (px0, py0, pw, ph)) = web_geo(win);
    for (k, bx) in btns.iter().enumerate() {
        let (c, m) = ((*bx + bh / 2) as f32, (by + bh / 2) as f32);
        let on = k != 0 || !web.hist.is_empty();
        fill_round_rect_a(*bx, by, bh, bh, bh / 3, 0xffffff, if on { 18 } else { 8 });
        let col = if on { 0xdbe3ee } else { 0x4a5568 };
        let d = u as f32 / 3.5;
        let t = (u as f32 / 12.0).max(1.2);
        match k {
            0 => {
                seg(c + d * 0.4, m - d, c - d * 0.5, m, t, col);
                seg(c - d * 0.5, m, c + d * 0.4, m + d, t, col);
            }
            1 => {
                use crate::image::vector::{cos, sin};
                if web.loading.is_some() {
                    // yuklanmoqda: X (töxtatiş belgisi)
                    seg(c - d * 0.7, m - d * 0.7, c + d * 0.7, m + d * 0.7, t, col);
                    seg(c - d * 0.7, m + d * 0.7, c + d * 0.7, m - d * 0.7, t, col);
                } else {
                    for i in 0..18 {
                        let a0 = 0.6 + i as f32 * 0.29;
                        let a1 = a0 + 0.29;
                        seg(c + cos(a0) * d, m + sin(a0) * d, c + cos(a1) * d, m + sin(a1) * d, t, col);
                    }
                    seg(c + cos(0.6) * d, m + sin(0.6) * d, c + cos(0.6) * d + d * 0.5, m + sin(0.6) * d - d * 0.1, t, col);
                }
            }
            _ => {
                gfx::fill_poly(&[(c, m - d), (c + d, m), (c - d, m)], col);
                fill_rect((c - d * 0.65) as usize, m as usize, (d * 1.3) as usize, (d * 0.85) as usize, col);
            }
        }
    }
    gfx::fill_round_rect(ax, ay, aw, ah, ah / 2, 0x10151f);
    gfx::round_outline(ax, ay, aw, ah, ah / 2, if web.editing { 2 } else { 1 }, if web.editing { accent() } else { 0x2a3346 });
    let secure = web.url.starts_with("https://");
    let local = !web.url.contains("://") || web.url.starts_with("zamin:");
    gfx::fill_circle(ax + u * 3 / 4, ay + ah / 2, (u / 5).max(2), if secure { 0x34c759 } else if local { 0x64d2ff } else { 0xff9f0a });
    let shown = if web.editing { &web.edit } else { &web.url };
    let maxw = aw.saturating_sub(u * 2);
    let t = if web.editing {
        let v: Vec<char> = shown.chars().collect();
        let mut k = v.len();
        while k > 0 && gfx::text_width(&v[k - 1..].iter().collect::<String>(), small()) < maxw {
            k -= 1;
        }
        v[k..].iter().collect::<String>()
    } else {
        fit_text(shown, maxw, small())
    };
    let ex = gfx::draw_text(ax + u * 3 / 2, ay + (ah - small()) / 2, &t, 0xdbe3ee, small());
    if web.editing {
        fill_rect(ex + 1, ay + 4, 2, ah - 8, 0x63a8ff);
    }
    // Yuklaş çizigʻi
    fill_rect(win.x + 1, py0 - 1, win.w.saturating_sub(2), 1, 0x2a3346);
    if web.loading.is_some() {
        let el = crate::timer::uptime_ms().saturating_sub(web.t0);
        let span = win.w / 4;
        let pos = (el as usize / 4) % (win.w + span);
        let x0 = (win.x + pos).saturating_sub(span);
        let x1 = (win.x + pos).min(win.x + win.w);
        if x1 > x0.max(win.x) {
            fill_rect(x0.max(win.x), py0 - 2, x1 - x0.max(win.x), 3, accent());
        }
    }
    let (page_bg, ..) = web_palette(&web.doc);
    fill_rect(px0, py0, pw, ph, page_bg);
    gfx::set_clip(px0, py0, pw, ph);
    let (items, deco, total) = web_layout(web, pw.saturating_sub(u));
    let sc = web.scroll.min(total.saturating_sub(ph));
    // JS geometriyasi (getBoundingClientRect, kuzatuvçilar): CSS px da
    if web.js.is_some() {
        let k = ((small() * 11 / 10) as f32 / 16.0).max(0.1);
        let g: Vec<(u16, f32, f32, f32, f32)> = items.iter().filter(|i| i.el != NO_EL).map(|i| (i.el, i.x as f32 / k, i.y as f32 / k, i.w as f32 / k, i.h as f32 / k)).collect();
        crate::js::set_geom(g, pw as f32 / k, ph as f32 / k, sc as f32 / k);
    }
    // overflow: hidden — element qirqiş sohasi (sahifa px) → ekran, sahifa sohasi bilan kesişma
    let clip_on = |c: Option<(usize, usize, usize, usize)>| match c {
        Some((cx, cy, cw, ch)) => {
            let top = cy.max(sc);
            let r = rect_isect((px0 + cx, py0 + top - sc, cw, (cy + ch).saturating_sub(top)), (px0, py0, pw, ph));
            gfx::set_clip(r.0, r.1, r.2, r.3);
        }
        None => gfx::set_clip(px0, py0, pw, ph),
    };
    // z-index: qatlamlar ösiş tartibida (manfiy — oddiy oqimdan oldin); har qatlamda — bezaklar, keyin matn
    for zl in z_layers(&items, &deco) {
        for d in deco.iter().filter(|d| d.z == zl) {
            if d.h > 0 && d.y + d.h >= sc && d.y < sc + ph {
                if d.clip.is_some() {
                    clip_on(d.clip);
                }
                let top = d.y.max(sc);
                let (dx, dy, dh) = (px0 + d.x, py0 + top - sc, d.y + d.h - top);
                // Burçak radiusi — TÖLIQ quti böyiça (aylantirilganda ham özgarmaydi); yuqoridan
                // qisman aylantirilgan quti körinmaydigan `skip` qatorlari bilan çiziladi, şunda
                // qisman körinadigan yoy va çegara ham haqiqiy geometriya böyiça çiqadi.
                let r = crate::css::radius_px(d.radius, d.w, d.h);
                let skip = top - d.y;
                // opacity: alfa < 255 — fon yarim şaffof (fill_round_rect_a), gradient/çegara sahifa foni bilan aralaşadi
                let al = d.alpha as u32;
                let fade = |c: Color| if al >= 255 { c } else { mix(page_bg, c, al + 1) };
                if let Some((sx, sy, blur, spread, c, a)) = d.shadow {
                    // soya — butun quti böyiça (yuqorisi aylantirilgan bölsa ham), qirqiş sohasi çeklaydi
                    let ey = py0 as i32 + d.y as i32 - sc as i32;
                    gfx::box_shadow(dx as i32, ey, d.w, d.h, r, sx, sy, blur, spread, c, a as u32 * al / 255);
                }
                // transform: rotate — quti burilgan köpburçak bölib (to'ldiriş va çegara çiziqlari)
                // backdrop-filter: blur — quti ostidagi körinadigan soha xiralaşadi
                if d.bdf > 0 && dh > 0 && d.w > 0 && d.w * dh < 8 << 20 {
                    let mut px = gfx::read_rect(dx, dy, d.w, dh);
                    box_blur(&mut px, d.w, dh, d.bdf as usize);
                    gfx::write_rect(dx, dy, d.w, dh, &px);
                }
                let rot = d.rot % 360.0;
                let skew = d.kx != 0.0 || d.ky != 0.0;
                let persp = d.pd > 0.0 && (d.rx != 0.0 || d.ry != 0.0);
                if rot.abs() > 0.01 || skew || persp {
                    use crate::image::vector::{cos, sin};
                    let a = rot * 0.017453292;
                    let (ca, sa) = (cos(a), sin(a));
                    let (ccx, ccy) = ((px0 + d.x) as f32 + d.w as f32 / 2.0, py0 as f32 + d.y as f32 - sc as f32 + d.h as f32 / 2.0);
                    let (hw, hh) = (d.w as f32 / 2.0, d.h as f32 / 2.0);
                    let rr = (crate::css::radius_px(d.radius, d.w, d.h)[0][0] as f32).min(hw.min(hh));
                    // yumaloq burçaklar: har burçakda yoy nuqtalari
                    let mut pts: Vec<(f32, f32)> = Vec::new();
                    let corners = [(hw - rr, -hh + rr, -90.0f32), (hw - rr, hh - rr, 0.0), (-hw + rr, hh - rr, 90.0), (-hw + rr, -hh + rr, 180.0)];
                    for (ox, oy, a0) in corners {
                        let steps = if rr > 1.0 { 6 } else { 1 };
                        for k in 0..steps {
                            let t = (a0 + 90.0 * k as f32 / (steps.max(2) - 1) as f32) * 0.017453292;
                            let (px, py) = (ox + rr * cos(t), oy + rr * sin(t));
                            let (qx, qy) = (px * ca - py * sa, px * sa + py * ca);
                            let (qx, qy) = if skew { (qx + qy * crate::css::tan_deg(d.kx), qy + qx * crate::css::tan_deg(d.ky)) } else { (qx, qy) };
                            // perspective: nuqta chuqurligi (z, tomoşabinga qarab +) böyiça masştab
                            let (qx, qy) = if persp {
                                let (ax, ay) = (d.rx * 0.017453292, d.ry * 0.017453292);
                                let (cx_, cy_) = (cos(ax).abs().max(0.02), cos(ay).abs().max(0.02));
                                let (ox, oy) = (qx / cy_, qy / cx_);
                                let z = oy * sin(ax) - ox * sin(ay);
                                let f = d.pd / (d.pd - z).max(d.pd * 0.1);
                                (qx * f, qy * f)
                            } else {
                                (qx, qy)
                            };
                            pts.push((ccx + qx, ccy + qy));
                        }
                    }
                    let c = d.grad.filter(|g| g.n >= 2).map(|g| g.stops[0].0).or(d.fill);
                    if let Some(c) = c {
                        gfx::fill_poly(&pts, fade(c));
                    }
                    if d.bw > 0 {
                        for k in 0..pts.len() {
                            let (p0, p1) = (pts[k], pts[(k + 1) % pts.len()]);
                            seg(p0.0, p0.1, p1.0, p1.1, d.bw as f32, fade(d.bc));
                        }
                    }
                    if d.clip.is_some() {
                        clip_on(None);
                    }
                    continue;
                }
                let mut stops = [(0u32, 0u16); crate::css::GRAD_MAX];
                let fill = match (d.grad.as_ref().filter(|g| g.n >= 2), d.fill) {
                    (Some(g), _) => {
                        let n = g.n as usize;
                        for (o, st) in stops.iter_mut().zip(g.stops[..n].iter()) {
                            *o = (fade(st.0), st.1);
                        }
                        gfx::BoxFill::Grad(g.angle, &stops[..n])
                    }
                    (None, Some(c)) => gfx::BoxFill::Solid(c),
                    (None, None) => gfx::BoxFill::None,
                };
                // Faqat ayrim tomonlar (border-left …) yoki uzuq çegara: avval fon çegarasiz, keyin tomonlar
                let dash = d.bw > 0 && d.bsty != 0;
                let part = d.bw > 0 && (d.bside != 15 || dash);
                let (sbw, sides, sbc) = (d.bw, d.bside, fade(d.bc));
                let d_bw = if part { 0 } else { d.bw };
                let d = &Deco { bw: d_bw, ..*d };
                match fill {
                    // mix-blend-mode: fon orqadagi piksellar bilan aralaşadi
                    gfx::BoxFill::Solid(c) if d.blend != 0 => {
                        gfx::blend_mode_rect(dx, dy, d.w, dh, c, d.blend, al);
                        if d.bw > 0 {
                            gfx::round_box(dx, dy, d.w, d.h, skip, r, gfx::BoxFill::None, d.bw, fade(d.bc));
                        }
                    }
                    // (aylantirilganda ham pastki burçaklar yumaloq qoladi — töliq geometriya, skip bilan)
                    gfx::BoxFill::Solid(c) if al < 255 && d.bw == 0 => gfx::round_box_a(dx, dy, d.w, d.h, skip, r, gfx::BoxFill::Solid(c), 0, c, al),
                    gfx::BoxFill::Solid(c) if al < 255 => gfx::round_box(dx, dy, d.w, d.h, skip, r, gfx::BoxFill::Solid(fade(c)), d.bw, fade(d.bc)),
                    // oddiy töğri burçakli quti — tez yöl
                    gfx::BoxFill::Solid(c) if r == [[0, 0]; 4] && d.bw == 0 => fill_rect(dx, dy, d.w, dh, c),
                    _ => gfx::round_box(dx, dy, d.w, d.h, skip, r, fill, d.bw, fade(d.bc)),
                }
                // background-image: quti içida (cover / contain / ölçam, joy, takrorlaş)
                if let Some((ii, g)) = d.bgimg {
                    if let Some((_, im)) = web.images.get(ii as usize) {
                        let (iw, ih) = (im.w.max(1), im.h.max(1));
                        let (tw, th) = match g.size {
                            1 | 2 => {
                                let (sx, sy) = (d.w as f32 / iw as f32, d.h as f32 / ih as f32);
                                let s = if g.size == 1 { sx.max(sy) } else { sx.min(sy) };
                                ((iw as f32 * s) as usize, (ih as f32 * s) as usize)
                            }
                            _ => {
                                let w = (g.w as usize).max(1);
                                (w, (w * ih / iw).max(1))
                            }
                        };
                        let ox = (d.w as isize - tw as isize) * (g.pos % 3) as isize / 2;
                        let oy = (d.h as isize - th as isize) * (g.pos / 3) as isize / 2;
                        let by = py0 as isize + d.y as isize - sc as isize;
                        let rep = g.rep && g.size != 1;
                        gfx::bg_image((px0 + d.x) as isize, by, d.w, d.h, tw.max(1), th.max(1), ox, oy, rep, iw, ih, &im.px);
                    }
                }
                // outline: quti atrofida offset masofada halqa (joylaşuvga ta'sirsiz)
                if let Some((off, ow, oc, ost)) = d.ol {
                    let e = off + ow as i32;
                    let (ox, oy) = (dx as isize - e as isize, py0 as isize + d.y as isize - sc as isize - e as isize);
                    let (ow2, oh2) = ((d.w as i32 + 2 * e).max(1) as usize, (d.h as i32 + 2 * e).max(1) as usize);
                    if ost != 0 || ox < 0 || oy < 0 {
                        gfx::dash_border(ox, oy, ow2, oh2, ow, fade(oc), if ost == 0 { 3 } else { ost }, 15);
                    } else {
                        let ro = crate::css::radius_px(d.radius.map(|v| if v > 0.0 { v + e as f32 } else { v }), ow2, oh2);
                        gfx::round_box(ox as usize, oy as usize, ow2, oh2, 0, ro, gfx::BoxFill::None, ow, fade(oc));
                    }
                }
                if dash {
                    gfx::dash_border(dx as isize, py0 as isize + d.y as isize - sc as isize, d.w, d.h, sbw, sbc, d.bsty, sides);
                } else if part {
                    if sides & 8 != 0 {
                        fill_rect(dx, dy, sbw.min(d.w), dh, sbc);
                    }
                    if sides & 2 != 0 {
                        fill_rect(dx + d.w.saturating_sub(sbw), dy, sbw.min(d.w), dh, sbc);
                    }
                    if sides & 1 != 0 && d.y >= sc {
                        fill_rect(dx, dy, d.w, sbw.min(d.h), sbc);
                    }
                    if sides & 4 != 0 && d.y + d.h >= sc + sbw {
                        fill_rect(dx, py0 + d.y + d.h - sc - sbw, d.w, sbw.min(d.h), sbc);
                    }
                }
                if d.clip.is_some() {
                    clip_on(None);
                }
            }
        }
        for it in items.iter().filter(|i| i.z == zl) {
            if it.y + it.h < sc || it.y > sc + ph {
                continue;
            }
            let (x, y) = (px0 + it.x, (py0 + it.y).saturating_sub(sc));
            // overflow: hidden — qirqilgan element (keyingi elementdan oldin sahifa sohasi tiklanadi)
            clip_on(it.clip);
            if let Some(i) = it.img.filter(|&i| i >= CANVAS_IMG) {
                if let Some(cv) = web.doc.canvases.get(i - CANVAS_IMG) {
                    if it.y >= sc {
                        gfx::blit_alpha(x, y, it.w, it.h, cv.w, cv.h, &cv.px);
                    } else {
                        let skip = sc - it.y;
                        let sy = (skip * cv.h / it.h.max(1)).min(cv.h.saturating_sub(1));
                        let dh = it.h.saturating_sub(skip);
                        if dh > 0 {
                            gfx::blit_alpha(x, py0, it.w, dh, cv.w, cv.h - sy, &cv.px[sy * cv.w..]);
                        }
                    }
                }
                continue;
            }
            if let Some(i) = it.img {
                let im = &web.images[i].1;
                let x = (x as isize + it.ioff.0 as isize).max(0) as usize;
                // filter: piksellarning filtrlangan nusxasi (katta rasmlar — kiçraytirilgan holda)
                let filtered;
                let im = match it.filt {
                    Some(fl) if im.w * im.h <= 2_000_000 => {
                        let mut px = im.px.clone();
                        if fl.is_color() {
                            for p in px.iter_mut() {
                                *p = (*p & 0xff00_0000) | fl.apply(*p & 0x00ff_ffff);
                            }
                        }
                        // blur(N): CSS px → rasm pikseli; ikki ötişli quti xiralaşi
                        if fl.blur > 0.0 {
                            let k = (small() * 11 / 10) as f32 / 16.0;
                            let r = (fl.blur * k * im.w as f32 / it.w.max(1) as f32) as usize;
                            box_blur(&mut px, im.w, im.h, r.clamp(1, 40));
                        }
                        filtered = crate::image::Image { w: im.w, h: im.h, px };
                        &filtered
                    }
                    _ => im,
                };
                if it.y >= sc {
                    gfx::blit_scaled(x, y, it.w, it.h, im.w, im.h, &im.px);
                } else {
                    // Yuqoridan qisman körinadi: manba qatorlarining pastki qismini çizamiz
                    let skip = sc - it.y; // ekranda yaşiringan qator (piksel)
                    let sy = (skip * im.h / it.h.max(1)).min(im.h.saturating_sub(1));
                    let rest_h = im.h - sy;
                    let dh = it.h.saturating_sub(skip);
                    if dh > 0 {
                        gfx::blit_scaled(x, py0, it.w, dh, im.w, rest_h, &im.px[sy * im.w..]);
                    }
                }
                continue;
            }
            if it.input != NO_EL && !it.button {
                let inp = &web.doc.inputs[it.input as usize];
                let focused = web.focus == Some(it.input as usize);
                let dark = luma(page_bg) < 128;
                let (fbg, fbd, ftx) = if dark { (0x10151f, 0x3a4458, 0xe7edf6) } else { (0xffffff, 0xb8bec9, 0x1d1d1f) };
                match inp.kind {
                    2 if inp.radio => {
                        let r = it.px / 2;
                        let (cx2, cy2) = (x + r, y + r);
                        gfx::fill_circle(cx2, cy2, r, if inp.checked { accent() } else { fbd });
                        gfx::fill_circle(cx2, cy2, r.saturating_sub(1), if inp.checked { accent() } else { fbg });
                        if inp.checked {
                            gfx::fill_circle(cx2, cy2, r * 2 / 5, OQ);
                        }
                    }
                    7 => {
                        let c = crate::css::parse_color(&inp.value).unwrap_or(0);
                        gfx::fill_round_rect(x, y, it.w, it.h, u / 4, fbg);
                        gfx::round_outline(x, y, it.w, it.h, u / 4, 1, fbd);
                        gfx::fill_round_rect(x + 3, y + 3, it.w - 6, it.h - 6, u / 6, c);
                    }
                    8 => {
                        let v: f32 = inp.value.trim().parse().unwrap_or(inp.min);
                        let t = ((v - inp.min) / (inp.max - inp.min).max(0.0001)).clamp(0.0, 1.0);
                        let my = y + it.h / 2;
                        gfx::fill_round_rect(x, my - 2, it.w, 4, 2, fbd);
                        let kx = x + (t * (it.w.saturating_sub(it.h)) as f32) as usize + it.h / 2;
                        gfx::fill_round_rect(x, my - 2, kx - x, 4, 2, accent());
                        gfx::fill_circle(kx, my, it.h / 2, OQ);
                        gfx::fill_circle(kx, my, it.h / 2 - 2, accent());
                    }
                    9 => {
                        let v: f32 = inp.value.trim().parse().unwrap_or(0.0);
                        let t = ((v - inp.min) / (inp.max - inp.min).max(0.0001)).clamp(0.0, 1.0);
                        gfx::fill_round_rect(x, y, it.w, it.h, it.h / 2, fbd);
                        let fw = ((it.w as f32) * t) as usize;
                        if fw > 0 {
                            gfx::fill_round_rect(x, y, fw.max(it.h), it.h, it.h / 2, if t > 0.8 { 0x2fbf5f } else { accent() });
                        }
                    }
                    2 => {
                        let b = it.px;
                        gfx::fill_round_rect(x, y, b, b, b / 5, if inp.checked { accent() } else { fbg });
                        gfx::round_outline(x, y, b, b, b / 5, 1, if inp.checked { accent() } else { fbd });
                        if inp.checked {
                            let (fx, fy, q) = (x as f32, y as f32, b as f32);
                            seg(fx + q * 0.22, fy + q * 0.52, fx + q * 0.42, fy + q * 0.72, (q / 9.0).max(1.2), OQ);
                            seg(fx + q * 0.42, fy + q * 0.72, fx + q * 0.8, fy + q * 0.28, (q / 9.0).max(1.2), OQ);
                        }
                    }
                    6 => {
                        gfx::fill_round_rect(x, y, it.w, it.h, u / 4, fbg);
                        gfx::round_outline(x, y, it.w, it.h, u / 4, 1, if web.select_open == Some(it.input as usize) { accent() } else { fbd });
                        let label = inp.options.iter().find(|o| o.0 == inp.value).map(|o| o.1.clone()).unwrap_or_default();
                        gfx::draw_text(x + u / 3, y + (it.h - it.px) / 2, &fit_text(&label, it.w.saturating_sub(u * 3 / 2), it.px), ftx, it.px);
                        let (ax, ay) = ((x + it.w - u * 2 / 3) as f32, (y + it.h / 2) as f32);
                        let d = it.px as f32 / 4.0;
                        gfx::fill_poly(&[(ax - d, ay - d * 0.5), (ax + d, ay - d * 0.5), (ax, ay + d * 0.7)], ftx);
                    }
                    1 => {
                        gfx::fill_round_rect(x, y, it.w, it.h, it.h / 3, if dark { 0x3a4458 } else { 0xe8ebf0 });
                        gfx::round_outline(x, y, it.w, it.h, it.h / 3, 1, fbd);
                        gfx::draw_text_centered(x + it.w / 2, y + (it.h - it.px) / 2, &inp.value, ftx, it.px);
                    }
                    _ => {
                        // CSS ranglari (input[type=password] { background … }) bölsa — ular
                        let (fbg, fbd, ftx) = (inp.bg.unwrap_or(fbg), inp.bc.unwrap_or(fbd), inp.fg.unwrap_or(ftx));
                        gfx::fill_round_rect(x, y, it.w, it.h, u / 4, fbg);
                        gfx::round_outline(x, y, it.w, it.h, u / 4, if focused { 2 } else { 1 }, if focused { accent() } else { fbd });
                        let shown: String = if inp.kind == 3 { inp.value.chars().map(|_| '*').collect() } else { inp.value.clone() };
                        let tx = x + u / 3;
                        let ty = y + (it.h - it.px) / 2;
                        let avail = it.w.saturating_sub(u * 2 / 3);
                        if shown.is_empty() && !focused {
                            gfx::draw_text(tx, ty, &fit_text(&inp.placeholder, avail, it.px), inp.phc.unwrap_or(mix(ftx, fbg, 140)), it.px);
                        } else {
                            // oxiri körinsin
                            let v: Vec<char> = shown.chars().collect();
                            let mut k = v.len();
                            while k > 0 && gfx::text_width(&v[k - 1..].iter().collect::<String>(), it.px) <= avail {
                                k -= 1;
                            }
                            let t: String = v[k..].iter().collect();
                            let ex = gfx::draw_text(tx, ty, &t, ftx, it.px);
                            if focused {
                                fill_rect(ex + 1, y + 3, 2, it.h.saturating_sub(6), accent());
                            }
                        }
                    }
                }
                continue;
            }
            let light = luma(page_bg) >= 128;
            if it.button {
                let (bf, bb) = if light { (0xe8ebf0, 0xb8bec9) } else { (0x3a4458, 0x5a6478) };
                gfx::fill_round_rect(x, y.saturating_sub(it.px / 5), it.w.saturating_sub(u / 6), it.px * 7 / 5, it.px / 3, bf);
                gfx::round_outline(x, y.saturating_sub(it.px / 5), it.w.saturating_sub(u / 6), it.px * 7 / 5, it.px / 3, 1, bb);
            }
            use crate::html::{FX_DOTTED, FX_ITALIC, FX_KBD, FX_MARK, FX_STRIKE, FX_SUB, FX_SUP, FX_UNDER};
            let tx = if it.button || it.fx & FX_KBD != 0 { x + u / 4 } else { x };
            let col = if it.button && !light && it.col == web_palette(&web.doc).1 { OQ } else { it.col };
            let px = if it.fx & (FX_SUP | FX_SUB) != 0 { it.px * 3 / 4 } else { it.px };
            let tw = it.w.saturating_sub(if it.text.ends_with(' ') { gfx::text_width(" ", px) } else { 0 });
            if it.fx & FX_MARK != 0 {
                fill_rect(x, y.saturating_sub(1), it.w, px + 4, if light { 0xfff1a8 } else { 0x6b5a00 });
            }
            if it.fx & FX_KBD != 0 {
                gfx::fill_round_rect(x, y.saturating_sub(2), tw, px + 5, 3, if light { 0xeef0f3 } else { 0x262f40 });
                gfx::round_outline(x, y.saturating_sub(2), tw, px + 5, 3, 1, if light { 0xb8bec9 } else { 0x4a5568 });
            }
            let col = if it.fx & FX_MARK != 0 && light { 0x1d1d1f } else { col };
            let draw_c = |dx: usize, ox: isize, oy: isize, col: Color| {
                let (tx, y) = ((tx as isize + ox).max(0) as usize, (y as isize + oy).max(0) as usize);
                if it.ls != 0 {
                    // letter-spacing: belgima-belgi
                    let mut cx = (tx + dx) as isize;
                    let mut b = [0u8; 4];
                    for ch in it.text.chars() {
                        let t = ch.encode_utf8(&mut b);
                        let w = if it.mono { gfx::draw_text_mono(cx.max(0) as usize, y, t, col, px) } else if it.font != 0 { gfx::ttf::draw(it.font, cx.max(0) as usize, y, t, col, px) } else { gfx::draw_text(cx.max(0) as usize, y, t, col, px) };
                        cx = w as isize + it.ls as isize;
                    }
                } else if it.mono {
                    gfx::draw_text_mono(tx + dx, y, &it.text, col, px);
                } else if it.font != 0 {
                    gfx::ttf::draw(it.font, tx + dx, y, &it.text, col, px);
                } else {
                    gfx::draw_text(tx + dx, y, &it.text, col, px);
                }
            };
            // text-shadow: avval soya (siljigan, öz rangida), keyin matnning özi
            let draw_one = |dx: usize| {
                if let Some((sx, sy, sc)) = it.tsh {
                    draw_c(dx, sx as isize, sy as isize, sc);
                }
                draw_c(dx, 0, 0, col);
            };
            // Burilgan (transform: rotate) yoki gradientli (background-clip: text) matn — niqob orqali
            if (it.rot != 0 || it.vs != 0 || it.deco & TD_GRAD != 0) && !it.mono && it.ls == 0 {
                let (mw, mh, _, m) = gfx::text_mask_font(&it.text, px, it.font);
                let c1 = if it.deco & TD_GRAD != 0 { it.deco & 0xff_ffff } else { col };
                let (rx, ry) = (tx as f32 + it.w as f32 / 2.0, y as f32 + px as f32 / 2.0);
                if let Some((sx, sy, shc)) = it.tsh {
                    gfx::draw_mask(tx as isize + sx as isize, y as isize + sy as isize, mw, mh, &m, shc, shc, it.rot as f32, rx + sx as f32, ry + sy as f32, it.w, it.vs as f32 / 100.0);
                }
                gfx::draw_mask(tx as isize, y as isize, mw, mh, &m, col, c1, it.rot as f32, rx, ry, it.w, it.vs as f32 / 100.0);
                if it.bold {
                    gfx::draw_mask(tx as isize + 1, y as isize, mw, mh, &m, col, c1, it.rot as f32, rx + 1.0, ry, it.w, it.vs as f32 / 100.0);
                }
                if it.rot != 0 || it.vs != 0 {
                    continue;
                }
            } else if it.fx & FX_ITALIC != 0 {
                // Kursiv: matn gorizontal tasmalarga bölinib, yuqorisi öngga suriladi (qiyalik)
                let bands = 4usize;
                let bh = (px + 4).div_ceil(bands);
                for k in 0..bands {
                    let by = y + k * bh;
                    let shift = (bands - 1 - k) * (px / 10).max(1) / 2;
                    let band = (px0, by.max(py0), pw, bh);
                    let r = match it.clip {
                        Some((cx, cy, cw, ch)) => {
                            let top = cy.max(sc);
                            rect_isect(band, (px0 + cx, py0 + top - sc, cw, (cy + ch).saturating_sub(top)))
                        }
                        None => band,
                    };
                    gfx::set_clip(r.0, r.1, r.2, r.3);
                    draw_one(shift);
                    if it.bold {
                        draw_one(shift + 1);
                    }
                }
                clip_on(it.clip);
            } else {
                draw_one(0);
                if it.bold {
                    draw_one(1); // haqiqiy qalinlik: bir piksel surib qayta chiziş
                }
            }
            let lc = mix(it.col, page_bg, 90);
            // text-decoration: rang, uslub (double / dotted / dashed / wavy), overline
            let dc = if it.deco & crate::css::TD_COL != 0 && it.deco & TD_GRAD == 0 { it.deco & 0xff_ffff } else { lc };
            let dst = if it.deco & TD_GRAD != 0 { 0 } else { crate::css::td_style(it.deco) };
            let th = (px / 16).max(1);
            let dline = |ly: usize, c: Color| match dst {
                1 => {
                    fill_rect(x, ly, tw, th, c);
                    fill_rect(x, ly + th + 1, tw, th, c);
                }
                2 | 3 => {
                    let (on, off) = if dst == 2 { (th, th) } else { (th * 4, th * 2) };
                    let mut dx = 0;
                    while dx < tw {
                        fill_rect(x + dx, ly, on.min(tw - dx), th, c);
                        dx += on + off;
                    }
                }
                4 => {
                    let amp = th + 1;
                    let per = (amp * 4).max(4);
                    for dx in 0..tw {
                        let ph = dx % per;
                        let o = if ph < per / 2 { ph * 2 * amp / per } else { (per - ph) * 2 * amp / per };
                        fill_rect(x + dx, ly + o, 1, th, c);
                    }
                }
                _ => fill_rect(x, ly, tw, th, c),
            };
            if it.underline || it.fx & FX_UNDER != 0 || (it.link.is_some() && !it.button) {
                dline(y + px + 1, if it.deco & crate::css::TD_COL != 0 { dc } else { lc });
            }
            if it.deco & crate::css::TD_OVER != 0 {
                dline(y.saturating_sub(th), dc);
            }
            if it.fx & FX_DOTTED != 0 {
                let mut dx = 0;
                while dx < tw {
                    fill_rect(x + dx, y + px + 1, 1, 1, lc);
                    dx += 3;
                }
            }
            if it.fx & FX_STRIKE != 0 {
                dline(y + px * 11 / 20, if it.deco & crate::css::TD_COL != 0 { dc } else { col });
            }
        }
    }
    clip_on(None);
    // Oçiq <select> ro'yxati
    if let Some((x, y, w, rh, opts, cur)) = select_popup(web, &items, sc, px0, py0) {
        let h = rh * opts.len();
        gfx::shadow(x, y, w, h, 4, 8);
        gfx::fill_round_rect(x, y, w, h, 4, 0x1a2131);
        gfx::round_outline(x, y, w, h, 4, 1, 0x34405a);
        for (k, (_, l)) in opts.iter().enumerate() {
            if k == cur {
                fill_rect(x + 2, y + k * rh + 1, w - 4, rh - 2, accent());
            }
            gfx::draw_text(x + u / 2, y + k * rh + (rh - small()) / 2, &fit_text(l, w - u, small()), OQ, small());
        }
    }
    if total > ph {
        let th = (ph * ph / total).max(u);
        let ty = py0 + sc * (ph - th) / (total - ph).max(1);
        fill_round_rect_a(px0 + pw - 7, ty, 4, th, 2, if luma(page_bg) < 128 { 0xffffff } else { 0x000000 }, 60);
    }
    // JS konsoli (F12)
    if web.console {
        let chh = (ph / 3).max(u * 5);
        let cy = py0 + ph - chh;
        fill_round_rect_a(px0, cy, pw, chh, 0, 0x0b0f16, 235);
        fill_rect(px0, cy, pw, 1, accent());
        gfx::draw_text(px0 + u / 2, cy + u / 4, "Konsol (F12)", 0x8ea0b6, small() * 4 / 5);
        let log: Vec<String> = web.js.as_ref().map(|e| e.log.clone()).unwrap_or_default();
        let lh = small() + 2;
        let rows = (chh.saturating_sub(u + 4)) / lh;
        for (k, l) in log.iter().rev().take(rows).rev().enumerate() {
            let col = if l.starts_with("Xato") || l.starts_with("Sintaksis") { 0xff6b61 } else { 0xd7e3c8 };
            gfx::draw_text_mono(px0 + u / 2, cy + u + k * lh, &fit_text(l, pw - u, small() * 9 / 10), col, small() * 9 / 10);
        }
    }
    gfx::set_clip(win.x + 1, win.y + title_h(), win.w.saturating_sub(2), win.h.saturating_sub(title_h() + 1));
    gfx::draw_text(win.x + u / 2, py0 + ph + (small() + u / 2 - small() * 4 / 5) / 2, &fit_text(&web.status, win.w - u, small() * 4 / 5), 0x7d8ca3, small() * 4 / 5);
}

/// Oçiq <select> ro'yxati geometriyasi: (x, y, w, qator balandligi, variantlar, tanlangan).
fn select_popup(web: &Web, items: &[WItem], sc: usize, px0: usize, py0: usize) -> Option<(usize, usize, usize, usize, Vec<(String, String)>, usize)> {
    let k = web.select_open?;
    let it = items.iter().find(|it| it.input as usize == k)?;
    let inp = web.doc.inputs.get(k)?;
    let rh = small() + body() / 2;
    let cur = inp.options.iter().position(|o| o.0 == inp.value).unwrap_or(0);
    Some((px0 + it.x, (py0 + it.y + it.h).saturating_sub(sc), it.w.max(body() * 6), rh, inp.options.clone(), cur))
}

/// #yakor: id (yoki <a name>) li elementgaça aylantiradi.
fn web_anchor(win: &mut Window, frag: &str) {
    let Some(web) = &win.web else { return };
    let frag = crate::js::url_decode(frag);
    let Some(target) = web.doc.find_id(&frag) else { return };
    let (_, _, _, _, (_, _, pw, _)) = web_geo(win);
    let (items, _, _) = web_layout(web, pw.saturating_sub(body()));
    let y = items.iter().filter(|it| web.doc.within(it.el, target as u16)).map(|it| it.y).min();
    let max = web_max_scroll(win);
    if let (Some(y), Some(w)) = (y, win.web.as_mut()) {
        w.scroll = y.saturating_sub(body()).min(max);
    }
}

fn web_max_scroll(win: &Window) -> usize {
    let Some(web) = &win.web else { return 0 };
    let (_, _, _, _, (_, _, pw, ph)) = web_geo(win);
    let (_, _, total) = web_layout(web, pw.saturating_sub(body()));
    total.saturating_sub(ph)
}

fn web_scroll(win: &mut Window, d: isize) {
    let max = web_max_scroll(win);
    if let Some(w) = win.web.as_mut() {
        w.scroll = (w.scroll.min(max) as isize + d).clamp(0, max as isize) as usize;
    }
}

fn web_back(win: &mut Window) {
    if let Some(prev) = win.web.as_mut().and_then(|w| w.hist.pop()) {
        web_go(win, &prev, false);
    }
}

fn web_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    if let Some(r) = tabs_click(win, cx, cy) {
        if !r {
            // oxirgi tab yopildi — oynaning özi yopilsin
            win.web = None;
        }
        return true;
    }
    // Oçiq <select> ro'yxati: tanlaş
    if let Some(web) = &win.web {
        if web.select_open.is_some() {
            let (_, _, _, _, (px0, py0, pw, ph)) = web_geo(win);
            let (items, _, total) = web_layout(web, pw.saturating_sub(body()));
            let sc = web.scroll.min(total.saturating_sub(ph));
            let pop = select_popup(web, &items, sc, px0, py0);
            let k = web.select_open.unwrap();
            let w = win.web.as_mut().unwrap();
            w.select_open = None;
            if let Some((x, y, pw2, rh, opts, _)) = pop {
                if cx >= x && cx < x + pw2 && cy >= y && cy < y + rh * opts.len() {
                    let v = opts[(cy - y) / rh].0.clone();
                    let changed = w.doc.inputs[k].value != v;
                    w.doc.inputs[k].value = v;
                    let el = w.doc.inputs[k].el;
                    if changed && el != NO_EL {
                        if let Some(eng) = w.js.as_mut() {
                            let now = crate::timer::uptime_ms();
                            eng.fire(el as usize, "input", &[], &mut w.doc, now);
                            eng.fire(el as usize, "change", &[], &mut w.doc, now);
                        }
                    }
                }
            }
            return true;
        }
    }
    let Some(web) = &win.web else { return false };
    let (by, bh, btns, addr, (px0, py0, pw, ph)) = web_geo(win);
    if cy >= by && cy < by + bh {
        if let Some(k) = btns.iter().position(|&bx| cx >= bx && cx < bx + bh) {
            match k {
                0 => web_back(win),
                1 => {
                    if web.loading.is_some() {
                        let w = win.web.as_mut().unwrap();
                        w.loading = None;
                        w.status = String::from("Töxtatildi");
                    } else {
                        let u = web.url.clone();
                        web_go(win, &u, false);
                    }
                }
                _ => web_go(win, "zamin://bosh", true),
            }
            return true;
        }
    }
    if in_rect(addr, cx, cy) {
        let w = win.web.as_mut().unwrap();
        w.editing = true;
        w.edit = w.url.clone();
        return true;
    }
    if in_rect((px0, py0, pw, ph), cx, cy) {
        let (items, _, total) = web_layout(web, pw.saturating_sub(body()));
        let sc = web.scroll.min(total.saturating_sub(ph));
        let (lx, ly) = (cx - px0, cy - py0 + sc);
        // Nuqta ostidagilar ichidan bosiladiganini (havola / JS) afzal köramiz
        let under: Vec<&WItem> = items.iter().filter(|it| it.fx & crate::html::FX_NOPTR == 0 && lx >= it.x && lx < it.x + it.w && ly + it.h / 5 >= it.y && ly < it.y + it.h * 7 / 5).collect();
        let hit = under
            .iter()
            .find(|it| it.input != NO_EL || it.link.is_some() || it.el != NO_EL)
            .or(under.first())
            .map(|it| (it.el, it.link.clone(), it.input));
        let det_hit = under.iter().find(|it| it.det != NO_EL).map(|it| it.det);
        let vid_hit = under.iter().find_map(|it| {
            let ci = it.img.filter(|&i| i >= CANVAS_IMG)? - CANVAS_IMG;
            let k = web.doc.videos.iter().position(|v| v.canvas == ci)?;
            Some((k, (lx.saturating_sub(it.x)) as f32 / it.w.max(1) as f32, (ly.saturating_sub(it.y)) as f32 / it.h.max(1) as f32))
        });
        let range_t = under.iter().find(|it| it.input != NO_EL).map(|it| (lx.saturating_sub(it.x)) as f32 / it.w.max(1) as f32);
        let base = match &web.doc.base {
            Some(b) => crate::net::http::join(&web.url, b),
            None => web.url.clone(),
        };
        let w = win.web.as_mut().unwrap();
        w.editing = false;
        if w.focus.take().is_some() {
            if let Some(eng) = w.js.as_mut() {
                eng.focus_change(None, &mut w.doc, crate::timer::uptime_ms());
            }
        }
        if let Some((k, fx, fy)) = vid_hit {
            web_video_click(w, k, fx, fy);
            let now = crate::timer::uptime_ms();
            w.vt_last = 0;
            web_video_tick(w, now);
            return true;
        }
        // <summary> — <details> ni oçiş/yopiş
        if let Some(d) = det_hit {
            w.doc.toggle_details(d);
            return true;
        }
        // <label>: for="id" yoki içidagi maydon — öşa maydon bosilgandek
        let mut hit = hit;
        if let Some((el, link, NO_EL)) = hit.clone() {
            let mut cur = el;
            let mut n = 0;
            while cur != NO_EL && n < 16 {
                let Some(info) = w.doc.elems.get(cur as usize) else { break };
                if info.tag == "label" {
                    let target = if !info.label_for.is_empty() {
                        w.doc.find_id(&info.label_for).and_then(|e| w.doc.input_of(e))
                    } else {
                        let le = cur;
                        (0..w.doc.inputs.len()).find(|&k| w.doc.within(w.doc.inputs[k].el, le) && w.doc.inputs[k].el != NO_EL)
                    };
                    if let Some(k) = target {
                        hit = Some((w.doc.inputs[k].el, link, k as u16));
                    }
                    break;
                }
                cur = info.parent;
                n += 1;
            }
        }
        if let Some((el, _, inp)) = hit.clone().filter(|h| h.2 != NO_EL) {
            let (kind, form) = (w.doc.inputs[inp as usize].kind, w.doc.inputs[inp as usize].form);
            match kind {
                2 if w.doc.inputs[inp as usize].radio => {
                    // radio: guruhda (bir xil name va forma) faqat bittasi
                    let (name, f) = (w.doc.inputs[inp as usize].name.clone(), w.doc.inputs[inp as usize].form);
                    for (k, i) in w.doc.inputs.iter_mut().enumerate() {
                        if i.radio && i.name == name && i.form == f {
                            i.checked = k == inp as usize;
                        }
                    }
                }
                8 => {
                    let i = &mut w.doc.inputs[inp as usize];
                    let t = range_t.unwrap_or(0.5).clamp(0.0, 1.0);
                    let v = i.min + (i.max - i.min) * t;
                    i.value = alloc::format!("{}", (v + 0.5) as i64);
                }
                7 => {
                    // rang: tayyor palitra böyiça aylanadi
                    const PAL: [&str; 8] = ["#000000", "#ff3b30", "#ff9500", "#ffcc00", "#34c759", "#007aff", "#af52de", "#ffffff"];
                    let i = &mut w.doc.inputs[inp as usize];
                    let k = PAL.iter().position(|c| c.eq_ignore_ascii_case(&i.value)).map(|k| (k + 1) % PAL.len()).unwrap_or(0);
                    i.value = String::from(PAL[k]);
                }
                9 => return true,
                0 | 3 => {
                    w.focus = Some(inp as usize);
                    if let Some(eng) = w.js.as_mut() {
                        if el != NO_EL {
                            let now = crate::timer::uptime_ms();
                            eng.click(el as usize, &mut w.doc, now);
                            eng.focus_change(Some(el as usize), &mut w.doc, now);
                        }
                    }
                    return true;
                }
                6 => {
                    w.select_open = Some(inp as usize);
                    return true;
                }
                2 => {
                    let c = &mut w.doc.inputs[inp as usize].checked;
                    *c = !*c;
                }
                _ => {}
            }
            // JS: click, va qiymat özgargan maydonlar uçun input / change
            let mut stop = false;
            if el != NO_EL {
                if let Some(eng) = w.js.as_mut() {
                    let now = crate::timer::uptime_ms();
                    let (_, prevented) = eng.click_ex(el as usize, &mut w.doc, now);
                    stop = prevented;
                    if matches!(kind, 2 | 7 | 8) {
                        eng.fire(el as usize, "input", &[], &mut w.doc, now);
                        eng.fire(el as usize, "change", &[], &mut w.doc, now);
                    }
                    for a in eng.alerts.drain(..) {
                        notify("Sahifa xabari", &a, 0x2f88ff);
                    }
                }
            }
            if (kind == 1 || kind == 5) && form != NO_EL && !stop {
                web_submit(win, form as usize, Some(inp as usize));
            }
            return true;
        }
        if let Some((el, link, _)) = hit {
            // JS hodisasi (onclick / addEventListener): preventDefault bölmasa havola ham oçiladi
            if el != NO_EL {
                if let Some(eng) = w.js.as_mut() {
                    if eng.has_handler(el as usize, &w.doc) {
                        let (ran, prevented) = eng.click_ex(el as usize, &mut w.doc, crate::timer::uptime_ms());
                        for a in eng.alerts.drain(..) {
                            notify("Sahifa xabari", &a, 0x2f88ff);
                        }
                        if prevented || (ran && link.is_none()) {
                            return true;
                        }
                    }
                }
            }
            if let Some(href) = link {
                if href.starts_with("javascript:") {
                    let code = String::from(&href[11..]);
                    if let Some(eng) = w.js.as_mut() {
                        let _ = eng.run(&code, &mut w.doc, crate::timer::uptime_ms());
                    }
                    return true;
                }
                if let Some(frag) = href.strip_prefix('#') {
                    let frag = String::from(frag);
                    web_anchor(win, &frag);
                    return true;
                }
                if let Some(m) = href.strip_prefix("zamin-play:") {
                    let target = if m.starts_with("data:") { String::from(m) } else { crate::net::http::join(&base, m) };
                    web_media_play(&target);
                    return true;
                }
                let target = crate::net::http::join(&base, &href);
                // Şu sahifaning yakori — qayta yuklamasdan aylantiramiz
                let cur = win.web.as_ref().map(|w| String::from(w.url.split('#').next().unwrap_or(""))).unwrap_or_default();
                if let Some((page, frag)) = target.split_once('#') {
                    if page == cur {
                        let frag = String::from(frag);
                        web_anchor(win, &frag);
                        return true;
                    }
                }
                web_go(win, &target, true);
            }
        }
        return true;
    }
    false
}

/// Hozir çalinayotgan <audio> manbasi (qayta bosilsa — töxtatiladi).
static MEDIA_NOW: crate::sync::SpinLock<String> = crate::sync::SpinLock::new(String::new());

/// <audio> ijrosi: faylni oladi, dekodlaydi (WAV · AIFF · FLAC · MP3 · OGG), virtio-sound ga beradi.
fn web_media_play(url: &str) {
    {
        let mut now = MEDIA_NOW.lock();
        if *now == url && crate::audio::sound::playing() {
            crate::audio::sound::stop();
            now.clear();
            notify("Audio", "Ijro töxtatildi", 0x8e8e93);
            return;
        }
    }
    let bytes = if let Some(rest) = url.strip_prefix("data:") {
        let (meta, data) = rest.split_once(',').unwrap_or((rest, ""));
        Ok(if meta.ends_with(";base64") { base64_decode(data) } else { crate::js::url_decode(data).into_bytes() })
    } else {
        web_bytes(url, None).map(|(d, _, _)| d)
    };
    let d = match bytes {
        Ok(d) if d.len() <= 32 * 1024 * 1024 => d,
        Ok(_) => return notify("Audio", "Fayl juda katta", 0xff9500),
        Err(e) => return notify("Audio yuklanmadi", &e, 0xff3b30),
    };
    let name = url.rsplit('/').next().unwrap_or("media").split('?').next().unwrap_or("media");
    let Some(clip) = crate::audio::decode(name, &d) else {
        return notify("Audio", "Format qöllanmaydi (WAV · AIFF · FLAC · MP3 · OGG)", 0xff9500);
    };
    let secs = clip.duration_ms() / 1000;
    if !crate::audio::sound::present() {
        notify("Audio", &alloc::format!("{} · {}:{:02} — övoz qurilmasi yöq (virtio-sound)", name, secs / 60, secs % 60), 0xff9500);
        return;
    }
    crate::audio::sound::play(&clip.samples, clip.rate, clip.channels, 0);
    *MEDIA_NOW.lock() = String::from(url);
    notify("Ijro etilmoqda", &alloc::format!("♪ {} · {} Hz · {}:{:02}", name, clip.rate, secs / 60, secs % 60), 0x2fbf5f);
}

/// Formani yuboradi: JS submit işlovçilari → GET (so'rov satri) yoki POST (tana).
fn web_submit(win: &mut Window, f: usize, submitter: Option<usize>) {
    let Some(w) = win.web.as_mut() else { return };
    let Some(form) = w.doc.forms.get(f).cloned() else { return };
    if form.el != NO_EL {
        if let Some(eng) = w.js.as_mut() {
            let prevented = eng.submit(form.el as usize, &mut w.doc, crate::timer::uptime_ms());
            for a in eng.alerts.drain(..) {
                notify("Sahifa xabari", &a, 0x2f88ff);
            }
            if prevented {
                return; // sahifa özi işladi (preventDefault)
            }
        }
    }
    let enc = |x: &str| crate::js::url_encode(x, false).replace("%20", "+");
    let mut q = String::new();
    for (k, i) in w.doc.inputs.iter().enumerate().filter(|(_, i)| i.form as usize == f && !i.name.is_empty()) {
        let v = match i.kind {
            0 | 3 | 4 | 6 => Some(i.value.clone()),
            2 if i.checked => Some(if i.value.is_empty() { String::from("on") } else { i.value.clone() }),
            1 | 5 if Some(k) == submitter => Some(i.value.clone()),
            _ => None,
        };
        if let Some(v) = v {
            if !q.is_empty() {
                q.push('&');
            }
            q.push_str(&enc(&i.name));
            q.push('=');
            q.push_str(&enc(&v));
        }
    }
    let base = w.url.clone();
    let action = if form.action.is_empty() { base.clone() } else { crate::net::http::join(&base, &form.action) };
    if form.method == "post" {
        web_go_ex(win, &action, true, Some(q));
    } else {
        let a = action.split('?').next().unwrap_or(&action).split('#').next().unwrap_or("");
        let target = alloc::format!("{}?{}", a, q);
        web_go(win, &target, true);
    }
}

/// Alt+V — brauzerda joylaş: fokusdagi <input> maydoniga yoki tahrirlanayotgan manzil
/// qatoriga (bir qatorli: yangi qatorlar boşliqqa aylanadi). Joylaş bölsa — true.
fn web_paste(win: &mut Window) -> bool {
    let t = crate::clip::get();
    let one: String = t.trim_end_matches(['\n', '\r']).chars().map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c }).collect();
    if one.is_empty() {
        return false;
    }
    let Some(w) = win.web.as_mut() else { return false };
    if let Some(k) = w.focus {
        if let Some(i) = w.doc.inputs.get_mut(k) {
            let room = 500usize.saturating_sub(i.value.chars().count());
            i.value.extend(one.chars().take(room));
            return true;
        }
        return false;
    }
    if w.editing {
        for c in one.chars() {
            if w.edit.len() + c.len_utf8() > 300 {
                break;
            }
            w.edit.push(c);
        }
        return true;
    }
    false
}

/// evdev kodi → KeyboardEvent.key va .code
fn key_names(code: u16, shift: bool) -> (String, String) {
    let named = match code {
        28 => Some(("Enter", "Enter")),
        14 => Some(("Backspace", "Backspace")),
        15 => Some(("Tab", "Tab")),
        1 => Some(("Escape", "Escape")),
        57 => Some((" ", "Space")),
        103 => Some(("ArrowUp", "ArrowUp")),
        108 => Some(("ArrowDown", "ArrowDown")),
        105 => Some(("ArrowLeft", "ArrowLeft")),
        106 => Some(("ArrowRight", "ArrowRight")),
        102 => Some(("Home", "Home")),
        107 => Some(("End", "End")),
        104 => Some(("PageUp", "PageUp")),
        109 => Some(("PageDown", "PageDown")),
        111 => Some(("Delete", "Delete")),
        42 => Some(("Shift", "ShiftLeft")),
        54 => Some(("Shift", "ShiftRight")),
        29 => Some(("Control", "ControlLeft")),
        56 => Some(("Alt", "AltLeft")),
        59..=68 => None,
        _ => None,
    };
    if let Some((k, c)) = named {
        return (String::from(k), String::from(c));
    }
    if (59..=68).contains(&code) {
        let f = alloc::format!("F{}", code - 58);
        return (f.clone(), f);
    }
    match keycode_char(code, shift) {
        Some(ch) => {
            let base = keycode_char(code, false).unwrap_or(ch);
            let c = if base.is_ascii_alphabetic() {
                alloc::format!("Key{}", base.to_ascii_uppercase())
            } else if base.is_ascii_digit() {
                alloc::format!("Digit{}", base)
            } else {
                String::from(match base {
                    '-' => "Minus",
                    '=' => "Equal",
                    '[' => "BracketLeft",
                    ']' => "BracketRight",
                    ';' => "Semicolon",
                    '\'' => "Quote",
                    ',' => "Comma",
                    '.' => "Period",
                    '/' => "Slash",
                    '\\' => "Backslash",
                    '`' => "Backquote",
                    _ => "Unidentified",
                })
            };
            (alloc::format!("{}", ch), c)
        }
        None => (String::from("Unidentified"), String::from("Unidentified")),
    }
}

fn web_key(win: &mut Window, code: u16, shift: bool) {
    // JS: keydown / keyup — fokusdagi maydonga yoki hujjatga (manzil satri tahrirlanmayotgan bölsa)
    if win.web.as_ref().is_some_and(|w| !w.editing || w.focus.is_some()) {
        let w = win.web.as_mut().unwrap();
        let el = w.focus.and_then(|k| w.doc.inputs.get(k)).map(|i| i.el).filter(|e| *e != NO_EL).map(|e| e as usize);
        if let Some(eng) = w.js.as_mut() {
            let (key, kc) = key_names(code, shift);
            let now = crate::timer::uptime_ms();
            let prevented = eng.key_event("keydown", el, &key, &kc, shift, false, &mut w.doc, now);
            eng.key_event("keyup", el, &key, &kc, shift, false, &mut w.doc, now);
            for a in eng.alerts.drain(..) {
                notify("Sahifa xabari", &a, 0x2f88ff);
            }
            if prevented {
                return;
            }
        }
    }
    // Forma maydoni fokusda: matn kiritiş
    if let Some(k) = win.web.as_ref().and_then(|w| w.focus) {
        let w = win.web.as_mut().unwrap();
        let n = w.doc.inputs.len();
        let el = w.doc.inputs.get(k).map(|i| i.el).filter(|e| *e != NO_EL).map(|e| e as usize);
        let before = w.doc.inputs.get(k).map(|i| i.value.clone()).unwrap_or_default();
        match code {
            28 => {
                let form = w.doc.inputs.get(k).map(|i| i.form).unwrap_or(NO_EL);
                w.focus = None;
                if let Some(eng) = w.js.as_mut() {
                    eng.focus_change(None, &mut w.doc, crate::timer::uptime_ms());
                }
                if form != NO_EL {
                    web_submit(win, form as usize, None);
                }
                return;
            }
            14 => {
                if let Some(i) = w.doc.inputs.get_mut(k) {
                    i.value.pop();
                }
            }
            15 => {
                // Tab — keyingi matn maydoni
                w.focus = (1..=n).map(|d| (k + d) % n).find(|&j| matches!(w.doc.inputs[j].kind, 0 | 3));
                let nel = w.focus.and_then(|j| w.doc.inputs.get(j)).map(|i| i.el).filter(|e| *e != NO_EL).map(|e| e as usize);
                if let Some(eng) = w.js.as_mut() {
                    eng.focus_change(nel, &mut w.doc, crate::timer::uptime_ms());
                }
                return;
            }
            _ => {
                if let Some(c) = keycode_char(code, shift) {
                    if let Some(i) = w.doc.inputs.get_mut(k) {
                        if i.value.chars().count() < 500 {
                            i.value.push(c);
                        }
                    }
                }
            }
        }
        let after = w.doc.inputs.get(k).map(|i| i.value.clone()).unwrap_or_default();
        if after != before {
            if let (Some(el), Some(eng)) = (el, w.js.as_mut()) {
                eng.fire(el, "input", &[("inputType", crate::js::Value::str(if code == 14 { "deleteContentBackward" } else { "insertText" }))], &mut w.doc, crate::timer::uptime_ms());
            }
        }
        return;
    }
    let Some(web) = win.web.as_mut() else { return };
    if web.editing {
        match code {
            28 => {
                let u = web.edit.clone();
                web_go(win, &u, true);
            }
            14 => {
                web.edit.pop();
            }
            _ => {
                if let Some(c) = keycode_char(code, shift) {
                    if web.edit.len() < 300 {
                        web.edit.push(c);
                    }
                }
            }
        }
        return;
    }
    let (_, _, _, _, (_, _, _, ph)) = web_geo(win);
    let step = (body() * 2) as isize;
    match code {
        103 => web_scroll(win, -step),
        108 => web_scroll(win, step),
        104 => web_scroll(win, -(ph as isize - step)),
        109 | 57 => web_scroll(win, ph as isize - step),
        102 => web_scroll(win, -(1 << 30)),
        107 => web_scroll(win, 1 << 30),
        14 => web_back(win),
        63 => {
            let u = win.web.as_ref().map(|w| w.url.clone()).unwrap_or_default();
            web_go(win, &u, false);
        }
        88 => {
            if let Some(w) = win.web.as_mut() {
                w.console = !w.console;
            }
        }
        _ => {}
    }
}

// ---------------- Chizma (rasm chiziş) ----------------

const PAINT_COLORS: [Color; 10] = [0x111111, 0xffffff, 0xff3b30, 0xff9500, 0xffcc00, 0x34c759, 0x00c7be, 0x007aff, 0xaf52de, 0x8e5a35];
const PAINT_SIZES: [usize; 3] = [2, 5, 11];

fn paint_new(win: &mut Window) {
    let (w, h) = (720, 450);
    win.img = Some(crate::image::Image { w, h, px: alloc::vec![0xffffff; w * h] });
    win.frame = 0;
    win.play_pos = 1;
    win.tab = 0;
    win.dirty = false;
}

/// Chizma geometriyasi: asboblar qatori y, balandligi; tuval ekrandagi töğriburçagi.
fn paint_geo(win: &Window) -> (usize, usize, (usize, usize, usize, usize)) {
    let u = body();
    let ty = win.y + title_h();
    let th = u * 5 / 2;
    let (cw, ch) = win.img.as_ref().map(|i| (i.w, i.h)).unwrap_or((1, 1));
    let ax = win.x + u / 2;
    let ay = ty + th + u / 3;
    let aw = win.w.saturating_sub(u);
    let ah = (win.y + win.h).saturating_sub(ay + u / 2);
    let (w, h) = if aw * ch <= ah * cw { (aw, aw * ch / cw) } else { (ah * cw / ch, ah) };
    (ty, th, (ax + (aw - w) / 2, ay + (ah - h) / 2, w.max(1), h.max(1)))
}

/// Asboblar: 0..2 — qalam/öçirgiç/…, ranglar, ölçamlar, tugmalar (x, y, w, h, amal).
fn paint_tools(win: &Window) -> Vec<((usize, usize, usize, usize), u8, usize)> {
    let u = body();
    let (ty, th, _) = paint_geo(win);
    let s = u * 3 / 2;
    let y = ty + (th - s) / 2;
    let mut v = Vec::new();
    let mut x = win.x + u / 2;
    for k in 0..2 {
        v.push(((x, y, s, s), 0u8, k));
        x += s + u / 4;
    }
    x += u / 2;
    for k in 0..PAINT_SIZES.len() {
        v.push(((x, y, s, s), 1, k));
        x += s + u / 6;
    }
    x += u / 2;
    let cs = s * 3 / 4;
    for k in 0..PAINT_COLORS.len() {
        v.push(((x, y + (s - cs) / 2, cs, cs), 2, k));
        x += cs + u / 5;
    }
    let bw = gfx::text_width("Saqlaş", small()) + u;
    let xs = (win.x + win.w).saturating_sub(u / 2 + bw);
    v.push(((xs, y, bw, s), 3, 1));
    let bw0 = gfx::text_width("Tozalaş", small()) + u;
    v.push(((xs.saturating_sub(bw0 + u / 3), y, bw0, s), 3, 0));
    v
}

fn paint_stamp(win: &mut Window, x: isize, y: isize) {
    let r = PAINT_SIZES[win.play_pos as usize % PAINT_SIZES.len()] as isize;
    let col = if win.tab == 1 { 0xffffff } else { PAINT_COLORS[win.frame % PAINT_COLORS.len()] };
    let Some(img) = win.img.as_mut() else { return };
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                let (px, py) = (x + dx, y + dy);
                if px >= 0 && py >= 0 && (px as usize) < img.w && (py as usize) < img.h {
                    img.px[py as usize * img.w + px as usize] = col;
                }
            }
        }
    }
    win.dirty = true;
}

fn paint_map(win: &Window, cx: usize, cy: usize) -> (isize, isize) {
    let (_, _, (x, y, w, h)) = paint_geo(win);
    let (cw, ch) = win.img.as_ref().map(|i| (i.w, i.h)).unwrap_or((1, 1));
    (((cx as isize - x as isize) * cw as isize / w as isize), ((cy as isize - y as isize) * ch as isize / h as isize))
}

/// Oxirgi nuqtadan joriy nuqtagaça chiziq.
fn paint_drag(win: &mut Window, cx: usize, cy: usize) {
    let Some((lx, ly)) = win.pen else { return };
    let (x, y) = paint_map(win, cx, cy);
    let (lx, ly) = (lx as isize, ly as isize);
    let r = PAINT_SIZES[win.play_pos as usize % PAINT_SIZES.len()] as isize;
    let d = ((x - lx).abs().max((y - ly).abs())).max(1);
    let step = (r / 2).max(1);
    let n = d / step + 1;
    for k in 1..=n {
        paint_stamp(win, lx + (x - lx) * k / n, ly + (y - ly) * k / n);
    }
    win.pen = Some((x.max(0) as usize, y.max(0) as usize));
}

fn paint_save(win: &mut Window) {
    use crate::abi::{OPEN_CREATE, OPEN_TRUNCATE, OPEN_WRITE};
    let Some(img) = win.img.as_ref() else { return };
    let png = crate::image::png_enc::encode(img.w, img.h, &img.px);
    let t = time::now();
    let dir = if fs::list("~/Rasmlar").is_ok() { "~/Rasmlar" } else { "~" };
    let path = unique_dest(&path_join(dir, &alloc::format!("chizma-{:02}{:02}{:02}.png", t.hour, t.minute, t.second)));
    match fs::open(&path, OPEN_CREATE | OPEN_TRUNCATE | OPEN_WRITE).and_then(|id| fs::write(id, Some(0), &png)) {
        Ok(_) => {
            let _ = fs::commit();
            win.dirty = false;
            notify("Chizma saqlandi", &alloc::format!("{} · {} KB", path.rsplit('/').next().unwrap_or(""), png.len() / 1024), 0x2fbf5f);
        }
        Err(e) => notify("Saqlab bölmadi", &alloc::format!("{:?}", e), 0xff453a),
    }
}

fn paint_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    for (r, kind, k) in paint_tools(win) {
        if in_rect(r, cx, cy) {
            match kind {
                0 => win.tab = k,
                1 => win.play_pos = k as u32,
                2 => {
                    win.frame = k;
                    win.tab = 0;
                }
                _ => {
                    if k == 0 {
                        let (w, h) = win.img.as_ref().map(|i| (i.w, i.h)).unwrap_or((720, 450));
                        win.img = Some(crate::image::Image { w, h, px: alloc::vec![0xffffff; w * h] });
                        win.dirty = false;
                    } else {
                        paint_save(win);
                    }
                }
            }
            return true;
        }
    }
    let (_, _, cr) = paint_geo(win);
    if in_rect(cr, cx, cy) {
        let (x, y) = paint_map(win, cx, cy);
        paint_stamp(win, x, y);
        win.pen = Some((x.max(0) as usize, y.max(0) as usize));
        return true;
    }
    false
}

fn draw_paint(win: &Window) {
    let u = body();
    let (ty, th, (x, y, w, h)) = paint_geo(win);
    fill_rect(win.x + 1, ty, win.w.saturating_sub(2), th, 0x1f2636);
    fill_rect(win.x + 1, ty + th, win.w.saturating_sub(2), 1, 0x2a3346);
    for (r, kind, k) in paint_tools(win) {
        let (bx, by, bw, bh) = r;
        match kind {
            0 => {
                let on = win.tab == k;
                fill_round_rect_a(bx, by, bw, bh, bh / 4, if on { accent() } else { 0xffffff }, if on { 230 } else { 16 });
                let (c, m) = ((bx + bw / 2) as f32, (by + bh / 2) as f32);
                let d = bw as f32 * 0.28;
                if k == 0 {
                    seg(c - d, m + d, c + d, m - d, (bw as f32 / 9.0).max(1.5), OQ);
                    gfx::fill_circle((c - d) as usize, (m + d) as usize, (bw / 10).max(2), PAINT_COLORS[win.frame % 10]);
                } else {
                    gfx::fill_round_rect((c - d) as usize, (m - d * 0.6) as usize, (d * 2.0) as usize, (d * 1.2) as usize, 3, 0xff9fb4);
                    fill_rect((c - d) as usize, (m + d * 0.2) as usize, (d * 2.0) as usize, (d * 0.4) as usize, 0xe0e6ee);
                }
            }
            1 => {
                let on = win.play_pos as usize == k;
                fill_round_rect_a(bx, by, bw, bh, bh / 4, 0xffffff, if on { 60 } else { 12 });
                gfx::fill_circle(bx + bw / 2, by + bh / 2, (PAINT_SIZES[k] * bw / 30).clamp(2, bw / 2 - 2), 0xe7edf6);
            }
            2 => {
                let on = win.frame == k && win.tab == 0;
                if on {
                    gfx::fill_circle(bx + bw / 2, by + bh / 2, bw / 2 + 3, OQ);
                }
                gfx::fill_circle(bx + bw / 2, by + bh / 2, bw / 2, PAINT_COLORS[k]);
                gfx::fill_circle(bx + bw / 2, by + bh / 2, bw / 2, PAINT_COLORS[k]);
            }
            _ => {
                let (lbl, col) = if k == 0 { ("Tozalaş", 0x3a4458) } else { ("Saqlaş", if win.dirty { 0x30c85a } else { 0x2a6b3d }) };
                gfx::fill_round_rect(bx, by, bw, bh, bh / 3, col);
                gfx::draw_text_centered(bx + bw / 2, by + (bh - small()) / 2, lbl, OQ, small());
            }
        }
    }
    gfx::shadow(x, y, w, h, 2, 6);
    if let Some(img) = &win.img {
        gfx::blit_scaled(x, y, w, h, img.w, img.h, &img.px);
    }
    let _ = u;
}

// ---------------- Soat: sekundomer va taymer ----------------

const CLOCK_TABS: [&str; 3] = ["Soat", "Sekundomer", "Taymer"];

fn clock_tabs(win: &Window) -> Vec<(usize, usize, usize, usize)> {
    let u = body();
    let tw = (win.w.saturating_sub(u * 2)).min(u * 18);
    let x0 = win.x + (win.w - tw) / 2;
    let y = win.y + title_h() + u / 2;
    let h = u * 3 / 2;
    (0..3).map(|k| (x0 + k * tw / 3, y, tw / 3, h)).collect()
}

/// Sekundomer/taymer tugmalari: [chap, öng] (x, y, w, h).
fn clock_btns(win: &Window) -> [(usize, usize, usize, usize); 2] {
    let u = body();
    let bw = u * 6;
    let bh = u * 2;
    let y = (win.y + win.h).saturating_sub(u + bh);
    let cx = win.x + win.w / 2;
    [(cx - bw - u / 2, y, bw, bh), (cx + u / 2, y, bw, bh)]
}

fn sw_elapsed(win: &Window) -> u64 {
    win.play_pos as u64 + if win.playing { crate::timer::uptime_ms().saturating_sub(win.play_t) } else { 0 }
}

fn clock_click(win: &mut Window, cx: usize, cy: usize) -> bool {
    if let Some(k) = clock_tabs(win).iter().position(|&r| in_rect(r, cx, cy)) {
        win.tab = k;
        return true;
    }
    let [l, r] = clock_btns(win);
    let now = crate::timer::uptime_ms();
    match win.tab {
        1 => {
            if in_rect(l, cx, cy) {
                win.playing = false;
                win.play_pos = 0;
                win.lines.clear();
                return true;
            }
            if in_rect(r, cx, cy) {
                if win.playing {
                    win.play_pos = sw_elapsed(win) as u32;
                    win.playing = false;
                } else {
                    win.play_t = now;
                    win.playing = true;
                }
                return true;
            }
        }
        2 => {
            if in_rect(l, cx, cy) {
                if win.frame_ms != 0 {
                    win.frame_ms = 0; // bekor
                } else {
                    win.frame = match win.frame {
                        60 => 180,
                        180 => 300,
                        300 => 600,
                        600 => 30,
                        _ => 60,
                    };
                }
                return true;
            }
            if in_rect(r, cx, cy) {
                if win.frame_ms == 0 {
                    win.frame_ms = now + win.frame as u64 * 1000;
                }
                return true;
            }
        }
        _ => {}
    }
    false
}

fn fmt_ms(ms: u64, cs: bool) -> String {
    let (m, s) = (ms / 60000, (ms / 1000) % 60);
    if cs { alloc::format!("{:02}:{:02}.{:02}", m, s, (ms / 10) % 100) } else { alloc::format!("{:02}:{:02}", m, s) }
}

fn draw_clock_tabs(win: &Window) {
    let u = body();
    let tabs = clock_tabs(win);
    let (x0, y, _, h) = tabs[0];
    let tw: usize = tabs.iter().map(|t| t.2).sum();
    gfx::fill_round_rect(x0, y, tw, h, h / 2, 0x10151f);
    for (k, &(x, y, w, h)) in tabs.iter().enumerate() {
        if k == win.tab {
            gfx::fill_round_rect(x + 2, y + 2, w - 4, h - 4, (h - 4) / 2, 0x3a4458);
        }
        gfx::draw_text_centered(x + w / 2, y + (h - small() * 9 / 10) / 2, CLOCK_TABS[k], if k == win.tab { OQ } else { 0x8ea0b6 }, small() * 9 / 10);
    }
    let _ = u;
}

fn draw_clock_extra(win: &Window) {
    let u = body();
    let top = clock_tabs(win)[0].1 + u * 2;
    let [l, r] = clock_btns(win);
    let mid = (top + l.1) / 2;
    let big = (u * 3).min(win.w / 6);
    let btn = |rc: (usize, usize, usize, usize), lbl: &str, col: Color| {
        gfx::fill_round_rect(rc.0, rc.1, rc.2, rc.3, rc.3 / 2, col);
        gfx::draw_text_centered(rc.0 + rc.2 / 2, rc.1 + (rc.3 - small()) / 2, lbl, OQ, small());
    };
    if win.tab == 1 {
        let t = fmt_ms(sw_elapsed(win), true);
        gfx::draw_text_centered(win.x + win.w / 2, mid.saturating_sub(big / 2), &t, OQ, big);
        btn(l, "Qayta", 0x3a4458);
        if win.playing { btn(r, "Töxtatiş", 0xd83b33) } else { btn(r, "Boşlaş", 0x2fbf5f) }
    } else {
        let now = crate::timer::uptime_ms();
        let left = if win.frame_ms != 0 { win.frame_ms.saturating_sub(now) } else { win.frame as u64 * 1000 };
        let total = (win.frame as u64 * 1000).max(1);
        let cx = win.x + win.w / 2;
        let rr = ((l.1 - top) / 2).saturating_sub(u / 2).max(u * 2);
        let pct = if win.frame_ms != 0 { (left * 100 / total) as u32 } else { 100 };
        ring(cx, top + (l.1 - top) / 2, rr, (u / 2).max(6), pct, 0x262f40, 0xff9f0a);
        let t = fmt_ms(left + 999, false);
        let tb = big * 3 / 4;
        gfx::draw_text_centered(cx, top + (l.1 - top) / 2 - tb / 2, &t, OQ, tb);
        if win.frame_ms != 0 {
            btn(l, "Bekor", 0x3a4458);
            btn(r, "Ketyapti…", 0x7a5200);
        } else {
            btn(l, "Vaqtni almaşt.", 0x3a4458);
            btn(r, "Boşlaş", 0xff9f0a);
        }
    }
}

// ---------------- Dok kontekst menyusi ----------------

fn dock_ctx(windows: &[Window], cx: usize, cy: usize) -> Option<Ctx> {
    let (sw, sh) = gfx::size();
    let i = (0..LAUNCHERS.len()).find(|&i| {
        let (ix, iy, isz) = dock_icon_rect(sw, sh, i);
        in_rect((ix, iy, isz, isz), cx, cy)
    })?;
    let l = &LAUNCHERS[i];
    let s = |t: &str| String::from(t);
    let open = windows.iter().filter(|w| win_of_launcher(w, l.kind)).count();
    let mut items: Vec<(String, CAct)> = alloc::vec![(String::from(l.label), CAct::Sep), (s("Sep"), CAct::Sep)];
    items.clear();
    if open > 0 {
        items.push((s("Körsatiş"), CAct::Focus(l.kind)));
    }
    items.push((s(if open > 0 { "Yangi oyna" } else { "Oçiş" }), CAct::App(l.kind)));
    if l.kind == Kind::Trash && trash_count() > 0 {
        items.push((s("Sep"), CAct::Sep));
        items.push((s("Savatni böşatiş"), CAct::EmptyTrash));
    }
    if open > 0 {
        items.push((s("Sep"), CAct::Sep));
        items.push((alloc::format!("Yopiş ({})", open), CAct::CloseApp(l.kind)));
    }
    let (ix, _, isz) = dock_icon_rect(sw, sh, i);
    Some(Ctx { x: ix + isz / 2, y: usize::MAX, items })
}

/// Ikki ötişli (gorizontal + vertikal) quti xiralaşi — CSS filter: blur() taxmini.
fn box_blur(px: &mut [u32], w: usize, h: usize, r: usize) {
    if w == 0 || h == 0 || r == 0 || px.len() < w * h {
        return;
    }
    let mut tmp = alloc::vec![0u32; w * h];
    for pass in 0..2 {
        let (n, m, step, line) = if pass == 0 { (h, w, 1, w) } else { (w, h, w, 1) };
        for a in 0..n {
            let base = a * line;
            let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
            let at = |i: isize| -> u32 { px[base + (i.clamp(0, m as isize - 1) as usize) * step] };
            for i in -(r as isize)..=(r as isize) {
                let c = at(i);
                sr += (c >> 16) & 255;
                sg += (c >> 8) & 255;
                sb += c & 255;
            }
            let d = (2 * r + 1) as u32;
            for i in 0..m {
                tmp[base + i * step] = (px[base + i * step] & 0xff00_0000) | ((sr / d) << 16) | ((sg / d) << 8) | (sb / d);
                let (o, nn) = (at(i as isize - r as isize), at(i as isize + r as isize + 1));
                sr = sr + ((nn >> 16) & 255) - ((o >> 16) & 255);
                sg = sg + ((nn >> 8) & 255) - ((o >> 8) & 255);
                sb = sb + (nn & 255) - (o & 255);
            }
        }
        px[..w * h].copy_from_slice(&tmp);
    }
}
