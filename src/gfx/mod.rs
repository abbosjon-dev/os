#![allow(dead_code)] // grafika API
//! Grafika: framebufferga çiziş. Piksel — u32: 0x00RRGGBB.
//! Matn silliq (anti-aliased) va masshtablanadigan; oynalar mac uslubida
//! (yumaloq burçaklar, soya, shaffoflik). Hamma narsa alfa aralaştiriş bilan.

use crate::drivers::virtio_gpu as gpu;
use crate::gfx_font::{self, Face, Glyph};
use crate::sync::SpinLock;

pub mod ttf;
pub mod brotli;
pub mod cff;
pub mod woff2;

pub type Color = u32;

// Asosiy ranglar
pub const QORA: Color = 0x000000;
pub const OQ: Color = 0xffffff;
pub const ZAMIN_KOK: Color = 0x2f7fe0;
pub const ZAMIN_TUN: Color = 0x0d1b2a;
pub const KULRANG: Color = 0x9fb0c3;
pub const YASHIL: Color = 0x30d158;
pub const SARIQ: Color = 0xffd426;
pub const QIZIL: Color = 0xff5f57;

// Matn oʻlchamlari (piksel, EM balandligi)
pub const T_KICHIK: usize = 15;
pub const T_ODDIY: usize = 18;
pub const T_KATTA: usize = 24;
pub const T_SARLAVHA: usize = 30;
pub const T_HERO: usize = 54;

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    Ui,
    Mono,
}

fn face(f: Font) -> &'static Face {
    match f {
        Font::Ui => &gfx_font::UI,
        Font::Mono => &gfx_font::MONO,
    }
}

struct Fb {
    ptr: usize,
    w: usize,
    h: usize,
    noclip: bool, // xotiradagi bufer (canvas matni): ekran qirqişi qöllanmaydi
}

static FB: SpinLock<Option<Fb>> = SpinLock::new(None);

// Qirqiş (clip) töğriburçagi — chiziş şu soha bilan çeklanadi (oyna içidagi matn
// çetga çiqib ketmasligi uçun). Boşlangʼiç holatda — butun ekran.
use core::sync::atomic::{AtomicUsize, Ordering};
static CLIP_X0: AtomicUsize = AtomicUsize::new(0);
static CLIP_Y0: AtomicUsize = AtomicUsize::new(0);
static CLIP_X1: AtomicUsize = AtomicUsize::new(usize::MAX);
static CLIP_Y1: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Chiziş sohasini çeklaydi (oyna mazmuni uçun).
pub fn set_clip(x: usize, y: usize, w: usize, h: usize) {
    CLIP_X0.store(x, Ordering::Relaxed);
    CLIP_Y0.store(y, Ordering::Relaxed);
    CLIP_X1.store(x + w, Ordering::Relaxed);
    CLIP_Y1.store(y + h, Ordering::Relaxed);
}

/// Qirqişni olib taşlaydi (butun ekran).
pub fn reset_clip() {
    CLIP_X0.store(0, Ordering::Relaxed);
    CLIP_Y0.store(0, Ordering::Relaxed);
    CLIP_X1.store(usize::MAX, Ordering::Relaxed);
    CLIP_Y1.store(usize::MAX, Ordering::Relaxed);
}

#[inline]
fn in_clip(x: usize, y: usize) -> bool {
    x >= CLIP_X0.load(Ordering::Relaxed)
        && x < CLIP_X1.load(Ordering::Relaxed)
        && y >= CLIP_Y0.load(Ordering::Relaxed)
        && y < CLIP_Y1.load(Ordering::Relaxed)
}

/// Ekran qurilmasi: avval virtio-gpu, bölmasa — UEFI GOP chiziqli framebufferi.
pub fn init(width: u32, height: u32) -> bool {
    let dev = gpu::init(width, height).or_else(|| {
        let e = crate::efi::boot_info()?;
        // QEMU sinovi: opt/zamin/ramfb bölsa — ramfb boşqa ölçam / qadam / formatda (fwcfg.rs)
        let g = match crate::drivers::fwcfg::ramfb_override() {
            Some(g) => {
                crate::println!(
                    "  ramfb: qayta sozlandi {}x{}, format {}, qator {} piksel, framebuffer {:#x}",
                    g.width, g.height, if g.format == crate::efi::GOP_RGBX { "RGBX" } else { "BGRX" }, g.stride, g.base
                );
                g
            }
            None => *e.gop()?,
        };
        crate::drivers::fb::init(&g, (e.ram_lo as usize, e.ram_hi as usize))
    });
    match dev {
        Some((w, h, fb)) => {
            *FB.lock() = Some(Fb { ptr: fb, w: w as usize, h: h as usize, noclip: false });
            reset_clip();
            true
        }
        None => false,
    }
}

pub fn present() -> bool {
    FB.lock().is_some()
}

pub fn size() -> (usize, usize) {
    FB.lock().as_ref().map_or((0, 0), |f| (f.w, f.h))
}

#[inline]
fn put(f: &Fb, x: usize, y: usize, c: Color) {
    if x < f.w && y < f.h && (f.noclip || in_clip(x, y)) {
        unsafe { core::ptr::write_volatile((f.ptr + (y * f.w + x) * 4) as *mut u32, c) };
    }
}

#[inline]
fn get(f: &Fb, x: usize, y: usize) -> Color {
    if x < f.w && y < f.h {
        unsafe { core::ptr::read_volatile((f.ptr + (y * f.w + x) * 4) as *const u32) }
    } else {
        0
    }
}

/// Alfa (0..255) bilan aralaştirib qöyadi.
#[inline]
fn blend(f: &Fb, x: usize, y: usize, c: Color, a: u32) {
    if a == 0 || x >= f.w || y >= f.h || !(f.noclip || in_clip(x, y)) {
        return;
    }
    if a >= 255 {
        put(f, x, y, c);
        return;
    }
    let bg = get(f, x, y);
    let ia = 255 - a;
    let r = (((c >> 16) & 0xff) * a + ((bg >> 16) & 0xff) * ia) / 255;
    let g = (((c >> 8) & 0xff) * a + ((bg >> 8) & 0xff) * ia) / 255;
    let b = ((c & 0xff) * a + (bg & 0xff) * ia) / 255;
    put(f, x, y, (r << 16) | (g << 8) | b);
}

/// Ekrandagi barça piksellar (0xRRGGBB) — ekran rasmi uçun.
pub fn read_pixels() -> alloc::vec::Vec<u32> {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return alloc::vec::Vec::new() };
    let mut v = alloc::vec::Vec::with_capacity(f.w * f.h);
    for y in 0..f.h {
        for x in 0..f.w {
            v.push(get(f, x, y) & 0xff_ffff);
        }
    }
    v
}

pub fn clear(c: Color) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    for i in 0..f.w * f.h {
        unsafe { core::ptr::write_volatile((f.ptr + i * 4) as *mut u32, c) };
    }
}

pub fn fill_rect(x: usize, y: usize, w: usize, h: usize, c: Color) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    for dy in 0..h {
        for dx in 0..w {
            put(f, x + dx, y + dy, c);
        }
    }
}

/// Shaffof töğriburçak (alfa 0..255).
pub fn blend_rect(x: usize, y: usize, w: usize, h: usize, c: Color, a: u32) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    for dy in 0..h {
        for dx in 0..w {
            blend(f, x + dx, y + dy, c, a);
        }
    }
}

pub fn rect_outline(x: usize, y: usize, w: usize, h: usize, c: Color) {
    fill_rect(x, y, w, 1, c);
    fill_rect(x, y + h - 1, w, 1, c);
    fill_rect(x, y, 1, h, c);
    fill_rect(x + w - 1, y, 1, h, c);
}

/// Vertikal gradient.
pub fn gradient(top: Color, bottom: Color) {
    gradient_rect(0, 0, usize::MAX, usize::MAX, top, bottom);
}

/// Berilgan sohada vertikal gradient.
pub fn gradient_rect(x: usize, y: usize, w: usize, h: usize, top: Color, bottom: Color) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    let x1 = (x + w).min(f.w);
    let y1 = (y + h).min(f.h);
    let span = (y1.saturating_sub(y)).max(1);
    for yy in y..y1 {
        let t = (yy - y) * 255 / span;
        let mix = |a: u32, b: u32| ((a * (255 - t as u32) + b * t as u32) / 255) & 0xff;
        let r = mix(top >> 16 & 0xff, bottom >> 16 & 0xff);
        let gr = mix(top >> 8 & 0xff, bottom >> 8 & 0xff);
        let bl = mix(top & 0xff, bottom & 0xff);
        let c = (r << 16) | (gr << 8) | bl;
        for xx in x..x1 {
            put(f, xx, yy, c);
        }
    }
}

/// Berilgan sohada gorizontal gradient (çapdan öngga).
pub fn gradient_rect_h(x: usize, y: usize, w: usize, h: usize, left: Color, right: Color) {
    gradient_round_rect(x, y, w, h, 0, 0, 90, &[(left, 0), (right, 1000)], 0);
}

/// sin / cos (butun gradus) — no_std: çorakka keltirib, Teylor qatori (xato < 1e-4).
fn sin_cos_deg(a: u16) -> (f32, f32) {
    let s = |d: u32| -> f32 {
        // d — 0..=360, natija sin(d°)
        let (q, r) = (d / 90 % 4, d % 90);
        let r = if q % 2 == 1 { 90 - r } else { r };
        let x = r as f32 * 0.017453292;
        let x2 = x * x;
        let v = x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0))));
        if q >= 2 { -v } else { v }
    };
    let a = a as u32 % 360;
    (s(a), s((a + 90) % 360))
}

#[inline]
fn absf(v: f32) -> f32 {
    if v < 0.0 { -v } else { v }
}

/// Kvadrat ildiz (no_std): bit taxmini + 3 Nyuton qadami.
fn sqrtf(v: f32) -> f32 {
    if v <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((v.to_bits() >> 1) + 0x1fbd_1df5);
    for _ in 0..3 {
        y = 0.5 * (y + v / y);
    }
    y
}

/// Gradient rangi t (0..=1000) nuqtada (background-clip: text uçun).
pub fn grad_color(stops: &[(Color, u16)], t: u32) -> Color {
    if stops.is_empty() { 0 } else { stop_color(stops, t) }
}

/// Rang töxtaşlari böyiça t (0..=1000) nuqtadagi rang.
fn stop_color(stops: &[(Color, u16)], t: u32) -> Color {
    let first = stops[0];
    if t <= first.1 as u32 {
        return first.0;
    }
    for w in stops.windows(2) {
        let ((c0, p0), (c1, p1)) = (w[0], w[1]);
        if t <= p1 as u32 {
            let span = (p1 as u32).saturating_sub(p0 as u32).max(1);
            let k = (t - p0 as u32).min(span) * 255 / span;
            let mix = |a: u32, b: u32| (a * (255 - k) + b * k) / 255;
            return mix(c0 >> 16 & 0xff, c1 >> 16 & 0xff) << 16 | mix(c0 >> 8 & 0xff, c1 >> 8 & 0xff) << 8 | mix(c0 & 0xff, c1 & 0xff);
        }
    }
    stops[stops.len() - 1].0
}

/// Ixtiyoriy burçakli (CSS gradus: 0 — yuqoriga, 90 — öngga, 180 — pastga) chiziqli
/// gradient, yumaloq burçaklar (rt — yuqori, rb — pastki) bilan. `stops` — (rang, joy 0..=1000).
/// `skip` — gradient qutisining yuqoridan körinmaydigan (aylantirilgan) qatorlari:
/// rang chizigʻi (h + skip) balandlikdagi butun quti böyiça hisoblanadi.
pub fn gradient_round_rect(x: usize, y: usize, w: usize, h: usize, rt: usize, rb: usize, angle: u16, stops: &[(Color, u16)], skip: usize) {
    if w == 0 || h == 0 || stops.is_empty() {
        return;
    }
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    let r4 = tb4(w, h, rt, rb);
    // 256 rangli jadval (har piksel uçun töxtaş qidirmaslik uçun)
    let mut lut = [0u32; 256];
    for (i, c) in lut.iter_mut().enumerate() {
        *c = stop_color(stops, i as u32 * 1000 / 255);
    }
    let (sn, cs) = sin_cos_deg(angle);
    let (dxv, dyv) = (sn, -cs); // yönaliş vektori (ekran: y pastga)
    let full_h = (h + skip) as f32;
    let len = (absf(w as f32 * dxv) + absf(full_h * dyv)).max(1.0);
    let (cx, cy) = (w as f32 / 2.0, full_h / 2.0);
    for dy in 0..h {
        let py = (dy + skip) as f32 + 0.5 - cy;
        for dx in 0..w {
            let cov = rr_cov(dx, dy, w, h, &r4);
            if cov == 0 {
                continue;
            }
            let px = dx as f32 + 0.5 - cx;
            let t = ((px * dxv + py * dyv) / len + 0.5).clamp(0.0, 1.0);
            blend(f, x + dx, y + dy, lut[(t * 255.0 + 0.5) as usize], cov);
        }
    }
}

/// Yumaloq töğriburçakning işorali masofasi (manfiy — içkarida). (cx, cy) — markaz,
/// (hw, hh) — yarim ölçamlar, r — burçak radiusi.
#[inline]
fn rrect_sdf(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let r = r.min(hw).min(hh);
    rrect4_sdf(px, py, cx - hw, cy - hh, hw * 2.0, hh * 2.0, [[r, r]; 4])
}

/// Har burçagi alohida radiusli (TL, TR, BR, BL) töğriburçakning işorali masofasi:
/// (x0, y0) — çap-yuqori nuqta, w×h ölçam. Töğri burçakli quti masofasi va burçak
/// doiralari masofasining kattasi (yoy markazidan taşqaridagi çorak sohada).
#[inline]
fn rrect4_sdf(px: f32, py: f32, x0: f32, y0: f32, w: f32, h: f32, r: [[f32; 2]; 4]) -> f32 {
    let (x1, y1) = (x0 + w, y0 + h);
    let qx = (x0 - px).max(px - x1);
    let qy = (y0 - py).max(py - y1);
    let (mx, my) = (qx.max(0.0), qy.max(0.0));
    let mut d = sqrtf(mx * mx + my * my) + qx.max(qy).min(0.0);
    // burçak (ellips) markazlari va yönalişlari (taşqariga)
    let [a, b, c, e] = r;
    for (cx, cy, sx, sy, [rx, ry]) in [(x0 + a[0], y0 + a[1], -1.0, -1.0, a), (x1 - b[0], y0 + b[1], 1.0, -1.0, b), (x1 - c[0], y1 - c[1], 1.0, 1.0, c), (x0 + e[0], y1 - e[1], -1.0, 1.0, e)] {
        if rx > 0.0 && ry > 0.0 && (px - cx) * sx > 0.0 && (py - cy) * sy > 0.0 {
            let (ex, ey) = (px - cx, py - cy);
            let dc = if rx == ry {
                sqrtf(ex * ex + ey * ey) - rx
            } else {
                // ellips: k = |(ex/rx, ey/ry)|, masofa ≈ (k − 1) / |∇k| (çegara yaqinida aniq)
                let (ux, uy) = (ex / rx, ey / ry);
                let k = sqrtf(ux * ux + uy * uy).max(1e-6);
                let g = sqrtf(ux * ux / (rx * rx) + uy * uy / (ry * ry)) / k;
                (k - 1.0) / g.max(1e-6)
            };
            d = d.max(dc);
        }
    }
    d
}

/// CSS box-shadow: element (ex, ey, ew, eh, burçak radiusi er) soyasi — (dx, dy) ga
/// surilgan, spread ga kengaygan, blur bilan yumşatilgan; rang c, eng katta alfa `alpha`.
/// Elementning öz (töliq qoplangan) sohasiga çizilmaydi.
#[allow(clippy::too_many_arguments)]
pub fn box_shadow(ex: i32, ey: i32, ew: usize, eh: usize, er: Radii, dx: i32, dy: i32, blur: usize, spread: i32, c: Color, alpha: u32) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    box_shadow_on(f, ex, ey, ew, eh, er, dx, dy, blur, spread, c, alpha);
}

#[allow(clippy::too_many_arguments)]
fn box_shadow_on(f: &Fb, ex: i32, ey: i32, ew: usize, eh: usize, er: Radii, dx: i32, dy: i32, blur: usize, spread: i32, c: Color, alpha: u32) {
    if ew == 0 || eh == 0 || alpha == 0 {
        return;
    }
    let (sw, sh) = (ew as i32 + spread * 2, eh as i32 + spread * 2);
    if sw <= 0 || sh <= 0 {
        return;
    }
    let (sx, sy) = (ex + dx - spread, ey + dy - spread);
    // element radiuslari (quti çizişi bilan bir xil moslaş) va soyaniki (+ spread)
    let er = fit_radii(er.map(|p| p.map(|v| v as f32)), ew, eh);
    let sr = fit_radii(er.map(|p| p.map(|v| if v == 0 { 0.0 } else { (v as i32 + spread).max(0) as f32 })), sw as usize, sh as usize);
    let srf = sr.map(|p| p.map(|v| v as f32));
    let bl = blur as i32;
    let (sxf, syf, swf, shf) = (sx as f32, sy as f32, sw as f32, sh as f32);
    let x0 = (sx - bl).max(0);
    let y0 = (sy - bl).max(0);
    let x1 = (sx + sw + bl).min(f.w as i32);
    let y1 = (sy + sh + bl).min(f.h as i32);
    let alpha = alpha.min(255);
    // Yumşatiş jadvali: töğri qirralar böylab masofa yarim piksel qadamli (d2 = 2·d, butun),
    // şuning uçun smoothstep bir marta hisoblanadi (softfloat nişonida har piksel uçun float
    // amallari juda qimmat). Faqat burçak zonalarida (yoy) haqiqiy masofa (sqrt) olinadi.
    let smooth = |d: f32| -> u32 {
        let t = ((bl as f32 - d) / (2.0 * bl as f32)).clamp(0.0, 1.0);
        (t * t * (3.0 - 2.0 * t) * alpha as f32) as u32
    };
    let lut: alloc::vec::Vec<u32> = if bl > 0 { (-2 * bl..=2 * bl).map(|d2| smooth(d2 as f32 / 2.0)).collect() } else { alloc::vec::Vec::new() };
    let (sx1, sy1) = (sx + sw, sy + sh);
    for py in y0..y1 {
        for px in x0..x1 {
            // Elementning piksel qamrovi (ke) — quti çizişi bilan AYNAN bir xil butun sonli
            // qamrov (rr_cov). Töliq qoplangan pikselga çizmaymiz: CSS da taşqi soya faqat
            // element TAŞQARISIDA; çet (AA) pikselda soya elementning öz qamrovi bilan ikki
            // marta qöşilmasligi kerak — aks holda burçak yoyida "tişça" piksellar çiqadi.
            let (lx, ly) = (px - ex, py - ey);
            let ke = if lx >= 0 && ly >= 0 && (lx as usize) < ew && (ly as usize) < eh { rr_cov(lx as usize, ly as usize, ew, eh, &er) } else { 0 };
            if ke >= 255 {
                continue;
            }
            let a = if bl == 0 {
                // keskin soya: pikselning element taşqarisidagi qismini qança qoplaydi
                let (qx, qy) = (px - sx, py - sy);
                let ks = if qx >= 0 && qy >= 0 && qx < sw && qy < sh { rr_cov(qx as usize, qy as usize, sw as usize, sh as usize, &sr) } else { 0 };
                if ks <= ke { 0 } else { (ks - ke) * 255 / (255 - ke) * alpha / 255 }
            } else {
                // burçak zonasi (yoy markazidan taşqarida) — haqiqiy masofa, aks holda jadval
                let (hx, hy) = (2 * px + 1, 2 * py + 1); // piksel markazi, yarim piksel birligida
                let corner = (hx < 2 * (sx + sr[0][0] as i32) && hy < 2 * (sy + sr[0][1] as i32))
                    || (hx > 2 * (sx1 - sr[1][0] as i32) && hy < 2 * (sy + sr[1][1] as i32))
                    || (hx > 2 * (sx1 - sr[2][0] as i32) && hy > 2 * (sy1 - sr[2][1] as i32))
                    || (hx < 2 * (sx + sr[3][0] as i32) && hy > 2 * (sy1 - sr[3][1] as i32));
                let qx2 = (2 * sx - hx).max(hx - 2 * sx1);
                let qy2 = (2 * sy - hy).max(hy - 2 * sy1);
                if corner || (qx2 > 0 && qy2 > 0) {
                    smooth(rrect4_sdf(px as f32 + 0.5, py as f32 + 0.5, sxf, syf, swf, shf, srf))
                } else {
                    let d2 = qx2.max(qy2);
                    if d2 >= 2 * bl { 0 } else if d2 <= -2 * bl { smooth(-(bl as f32)) } else { lut[(d2 + 2 * bl) as usize] }
                }
            };
            if a > 0 {
                blend(f, px as usize, py as usize, c, a);
            }
        }
    }
}

/// Gradient/soya tekşiruvi: burçak trigonometriyasi, töxtaş ranglari, SDF.
pub fn self_test_decor() -> Result<usize, &'static str> {
    let near = |a: f32, b: f32| absf(a - b) < 0.002;
    for (a, s, c) in [(0u16, 0.0, 1.0), (90, 1.0, 0.0), (180, 0.0, -1.0), (270, -1.0, 0.0), (45, 0.70711, 0.70711)] {
        let (ss, cc) = sin_cos_deg(a);
        if !near(ss, s) || !near(cc, c) {
            return Err("gradient: sin/cos notöğri");
        }
    }
    let st = [(0xff0000, 0u16), (0x00ff00, 500), (0x0000ff, 1000)];
    if stop_color(&st, 0) != 0xff0000 || stop_color(&st, 500) != 0x00ff00 || stop_color(&st, 1000) != 0x0000ff || stop_color(&st, 250) & 0xff != 0 {
        return Err("gradient: töxtaş rangi notöğri");
    }
    if !near(sqrtf(2.0), 1.41421) || rrect_sdf(5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 2.0) >= 0.0 || !near(rrect_sdf(13.0, 5.0, 5.0, 5.0, 5.0, 5.0, 0.0), 3.0) {
        return Err("soya: masofa funksiyasi notöğri");
    }
    Ok(4)
}

// --- Yumaloq burçakli shakllar (mac uslubi) ---

/// Burçak qamrovi (0..255). (ox, oy) — aylana markazidan hisoblangan piksel
/// indeksi (0 — markazga eng yaqin piksel), piksel [ox, ox+1]×[oy, oy+1] sohani
/// egallaydi. 4×4 namuna piksel içida teng taqsimlangan (markaz siljimagan).
/// Yoy kesib ötgan har piksel kamida kiçik qamrov oladi (teşik qolmaydi).
#[inline]
fn corner_cov(ox: i32, oy: i32, r: i32) -> u32 {
    if r <= 0 || ox < 0 || oy < 0 {
        return 0;
    }
    let rr = (r as i64 * 8) * (r as i64 * 8);
    let d2 = |a: i64, b: i64| a * a + b * b;
    let (x0, y0) = (ox as i64 * 8, oy as i64 * 8);
    if d2(x0, y0) >= rr {
        return 0; // yaqin burçak ham taşqarida
    }
    if d2(x0 + 8, y0 + 8) <= rr {
        return 255; // uzoq burçak ham içkarida
    }
    let mut inside = 0u32;
    for sy in [1i64, 3, 5, 7] {
        for sx in [1i64, 3, 5, 7] {
            if d2(x0 + sx, y0 + sy) <= rr {
                inside += 1;
            }
        }
    }
    (inside * 255 / 16).max(4)
}

/// Burçak radiuslari: TL, TR, BR, BL tartibida, har biri [gorizontal, vertikal] (piksel).
/// Doiraviy burçakda ikkalasi teng; CSS foizi nokvadrat qutida elliptik burçak beradi.
pub type Radii = [[usize; 2]; 4];

/// Doiraviy radiuslar (TL, TR, BR, BL) → `Radii`.
#[inline]
pub fn circ(r: [usize; 4]) -> Radii {
    r.map(|v| [v, v])
}

/// Burçak radiuslarini (kasr piksel, [gorizontal, vertikal]) w×h qutiga moslaydi: bir
/// tomondagi ikki radius yiğindisi (yuqori/pastki — gorizontal, çap/öng — vertikal) tomondan
/// oşsa, hammasi bir xil koeffitsiyentga kiçraytiriladi (CSS qoidasi), keyin pastga
/// yaxlitlanadi — yiğindi heç qaçon tomondan oşmaydi, şuning uçun yonma-yon burçak
/// zonalari ustma-ust tuşmaydi. Bir komponenti 0 bölgan burçak — töğri (ikkalasi 0).
pub fn fit_radii(v: [[f32; 2]; 4], w: usize, h: usize) -> Radii {
    let v = v.map(|p| if p[0] <= 0.0 || p[1] <= 0.0 { [0.0, 0.0] } else { p });
    let (wf, hf) = (w as f32, h as f32);
    let mut f = 1.0f32;
    for (sum, side) in [(v[0][0] + v[1][0], wf), (v[3][0] + v[2][0], wf), (v[0][1] + v[3][1], hf), (v[1][1] + v[2][1], hf)] {
        if sum > side && sum > 0.0 {
            f = f.min(side / sum);
        }
    }
    let mut o = v.map(|p| p.map(|x| if f < 1.0 { (x * f + 1e-3) as usize } else { (x + 0.5) as usize }));
    for (a, b, k, side) in [(0, 1, 0, w), (3, 2, 0, w), (0, 3, 1, h), (1, 2, 1, h)] {
        while o[a][k] + o[b][k] > side {
            if o[a][k] >= o[b][k] { o[a][k] -= 1 } else { o[b][k] -= 1 }
        }
    }
    // doiraviy burçak doiraviy qoladi (yaxlitlaş tuzatişi bir komponentni kamaytirgan bölsa)
    for (p, q) in o.iter_mut().zip(v.iter()) {
        if q[0] == q[1] {
            let m = p[0].min(p[1]);
            *p = [m, m];
        }
    }
    o.map(|p| if p[0] == 0 || p[1] == 0 { [0, 0] } else { p })
}

/// Elliptik burçak qamrovi (0..255): `corner_cov` ning rx ≠ ry varianti (4×4 namuna,
/// (x/rx)² + (y/ry)² ≤ 1). rx = ry bölsa — aynan `corner_cov`.
#[inline]
fn corner_cov_e(ox: i32, oy: i32, rx: i32, ry: i32) -> u32 {
    if rx == ry {
        return corner_cov(ox, oy, rx);
    }
    if rx <= 0 || ry <= 0 || ox < 0 || oy < 0 {
        return 0;
    }
    let (ax, ay) = ((rx as i128 * 8) * (rx as i128 * 8), (ry as i128 * 8) * (ry as i128 * 8));
    let inside = |x: i128, y: i128| x * x * ay + y * y * ax <= ax * ay;
    let (x0, y0) = (ox as i128 * 8, oy as i128 * 8);
    if !inside(x0, y0) {
        return 0;
    }
    if inside(x0 + 8, y0 + 8) {
        return 255;
    }
    let mut n = 0u32;
    for sy in [1i128, 3, 5, 7] {
        for sx in [1i128, 3, 5, 7] {
            if inside(x0 + sx, y0 + sy) {
                n += 1;
            }
        }
    }
    (n * 255 / 16).max(4)
}

/// Piksel (dx, dy) ning w×h yumaloq qutidagi qamrovi (0..255). r — burçak radiuslari
/// (`fit_radii` dan ötgan). Piksel bir neçta burçak zonasiga tuşsa (qarama-qarşi katta
/// radiuslar) — eng kiçik qamrov (şakllar kesişmasi).
#[inline]
fn rr_cov(dx: usize, dy: usize, w: usize, h: usize, r: &Radii) -> u32 {
    let mut c = 255u32;
    let (rx, by) = (w - 1 - dx, h - 1 - dy);
    // (gorizontal masofa çetdan, vertikal masofa çetdan, radiuslar)
    for (ex, ey, [qx, qy]) in [(dx, dy, r[0]), (rx, dy, r[1]), (rx, by, r[2]), (dx, by, r[3])] {
        if ex < qx && ey < qy {
            c = c.min(corner_cov_e((qx - 1 - ex) as i32, (qy - 1 - ey) as i32, qx as i32, qy as i32));
        }
    }
    c
}

fn round_rect_on(f: &Fb, x: usize, y: usize, w: usize, h: usize, r: Radii, c: Color, alpha: u32) {
    if w == 0 || h == 0 || alpha == 0 {
        return;
    }
    let r = fit_radii(r.map(|p| p.map(|v| v as f32)), w, h);
    for dy in 0..h {
        for dx in 0..w {
            let cov = rr_cov(dx, dy, w, h, &r);
            blend(f, x + dx, y + dy, c, cov * alpha.min(255) / 255);
        }
    }
}

/// Yumaloq burçakli töldirilgan töğriburçak (silliq chetlar).
pub fn fill_round_rect(x: usize, y: usize, w: usize, h: usize, r: usize, c: Color) {
    fill_round_rect_tb(x, y, w, h, r, r, c);
}

/// Yuqori (rt) va pastki (rb) burçaklari har xil radiusli töldirilgan töğriburçak
/// (masalan, yuqoridan qisman aylantirilgan quti: rt = 0, pastkisi yumaloq qoladi).
pub fn fill_round_rect_tb(x: usize, y: usize, w: usize, h: usize, rt: usize, rb: usize, c: Color) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    round_rect_on(f, x, y, w, h, tb4(w, h, rt, rb), c, 255);
}

/// Yuqori/pastki radius (eski API) → 4 burçak, har biri w/2, h/2 bilan çeklangan.
#[inline]
fn tb4(w: usize, h: usize, rt: usize, rb: usize) -> Radii {
    let (rt, rb) = (rt.min(w / 2).min(h / 2), rb.min(w / 2).min(h / 2));
    circ([rt, rt, rb, rb])
}

/// Yumaloq burçakli shaffof töğriburçak (alfa 0..255).
pub fn fill_round_rect_a(x: usize, y: usize, w: usize, h: usize, r: usize, c: Color, alpha: u32) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    round_rect_on(f, x, y, w, h, tb4(w, h, r, r), c, alpha);
}

/// Yumaloq burçakli ramka (ichi boʻsh).
pub fn round_outline(x: usize, y: usize, w: usize, h: usize, r: usize, t: usize, c: Color) {
    round_outline_tb(x, y, w, h, r, r, t, c);
}

/// Ramka: yuqori va pastki burçaklar radiusi alohida.
pub fn round_outline_tb(x: usize, y: usize, w: usize, h: usize, rt: usize, rb: usize, t: usize, c: Color) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    round_ring(f, x, y, w, h, rt, rb, t, c);
}

/// t qalinlikdagi yumaloq ramka (içi böş): taşqi radius rt/rb, içki radius — (r − t),
/// markazi bir xil (CSS kabi). Bitta ötişda çiziladi — qatlamlar orasida çok qolmaydi.
#[allow(clippy::too_many_arguments)]
fn round_ring(f: &Fb, x: usize, y: usize, w: usize, h: usize, rt: usize, rb: usize, t: usize, c: Color) {
    round_box_on(f, x, y, w, h, 0, tb4(w, h, rt, rb), BoxFill::None, t, c, 255);
}

/// Yumaloq quti foni: yöq, bir rang yoki chiziqli gradient (CSS burçagi, töxtaşlar).
#[derive(Clone, Copy)]
pub enum BoxFill<'a> {
    None,
    Solid(Color),
    Grad(u16, &'a [(Color, u16)]),
}

/// Ikki rangni k (0..=255; 255 — töliq `b`) nisbatda aralaştiradi.
#[inline]
fn mix_rgb(a: Color, b: Color, k: u32) -> Color {
    let ik = 255 - k;
    let m = |s: u32| (((a >> s) & 0xff) * ik + ((b >> s) & 0xff) * k) / 255;
    m(16) << 16 | m(8) << 8 | m(0)
}

/// Veb quti: fon (rang/gradient) + t qalinlikdagi çegara, yumaloq burçaklar bilan —
/// hammasi BITTA ötişda: har piksel uçun taşqi (A) va içki (I) qamrov hisoblanib, rang
/// = çegara va fonning I/A nisbatdagi aralaşmasi, fonga A alfa bilan qöyiladi. Şunda
/// fon çetidagi AA pikseli çegara ostidan körinmaydi va çegara/fon orasida teşik qolmaydi.
/// `h` — qutining TÖLIQ balandligi; `skip` — yuqoridan körinmaydigan (aylantirilgan)
/// qatorlar, ekrandagi `y` — `skip`-qatorning örni. Burçaklar haqiqiy geometriya böyiça
/// (qisman körinadigan yoy ham töğri) çiziladi, pastdan kesilganini qirqiş çeklaydi.
#[allow(clippy::too_many_arguments)]
pub fn round_box(x: usize, y: usize, w: usize, h: usize, skip: usize, r: Radii, fill: BoxFill, t: usize, bc: Color) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    round_box_on(f, x, y, w, h, skip, r, fill, t, bc, 255);
}

/// `round_box` ning yarim şaffof (opacity) varianti: butun quti alfa (0..255) bilan
/// fonga qöyiladi; aylantirilganda ham burçaklar töliq geometriya böyiça çiqadi.
#[allow(clippy::too_many_arguments)]
pub fn round_box_a(x: usize, y: usize, w: usize, h: usize, skip: usize, r: Radii, fill: BoxFill, t: usize, bc: Color, alpha: u32) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    round_box_on(f, x, y, w, h, skip, r, fill, t, bc, alpha);
}

#[allow(clippy::too_many_arguments)]
fn round_box_on(f: &Fb, x: usize, y: usize, w: usize, h: usize, skip: usize, r: Radii, fill: BoxFill, t: usize, bc: Color, alpha: u32) {
    if w == 0 || h == 0 || skip >= h || alpha == 0 {
        return;
    }
    if t == 0 && matches!(fill, BoxFill::None) {
        return;
    }
    let r = fit_radii(r.map(|p| p.map(|v| v as f32)), w, h);
    let t = t.min(w.div_ceil(2)).min(h.div_ceil(2));
    // içki (çegaradan içkaridagi) quti: radiuslar (r − t), markazlar taşqi yoy bilan bir xil
    let (iw, ih) = (w.saturating_sub(2 * t), h.saturating_sub(2 * t));
    let ir = r.map(|p| p.map(|v| v.saturating_sub(t)));
    // gradient: 1024 rangli jadval va yönaliş (radial / konik — piksel böyiça indeks)
    let mut lut = [0u32; 1024];
    let (mut dxv, mut dyv, mut len) = (0.0f32, 0.0f32, 1.0f32);
    let mut gkind = 0u16;
    // radial: markaz (piksel) va 16.16 teskari radiuslar
    let (mut gcx, mut gcy, mut irx, mut iry) = (0i64, 0i64, 0i64, 0i64);
    let mut conic0 = 0u32;
    if let BoxFill::Grad(angle, stops) = fill {
        if stops.is_empty() {
            return;
        }
        gkind = angle & 0x3000;
        let ang = angle & 0x1ff;
        if gkind == 0 {
            let (sn, cs) = sin_cos_deg(ang);
            (dxv, dyv) = (sn, -cs);
            len = (absf(w as f32 * dxv) + absf(h as f32 * dyv)).max(1.0);
        } else if gkind == 0x1000 {
            let pos = (angle & 0xf).min(8) as usize;
            gcx = (w * (pos % 3) / 2) as i64;
            gcy = (h * (pos / 3) / 2) as i64;
            // farthest-corner: eng uzoq burçakkaça
            let fx = gcx.max(w as i64 - gcx).max(1);
            let fy = gcy.max(h as i64 - gcy).max(1);
            let (rx, ry) = if angle & 0x0800 != 0 {
                let r = isqrt64((fx * fx + fy * fy) as u64) as i64;
                (r.max(1), r.max(1))
            } else {
                ((fx * 1414 / 1000).max(1), (fy * 1414 / 1000).max(1))
            };
            // 2^24 / r (aniqlik uçun 8 bit qöşimça)
            irx = (1i64 << 24) / rx.max(1);
            iry = (1i64 << 24) / ry.max(1);
            len = rx.max(ry) as f32;
        } else {
            conic0 = ang as u32 * 1000 / 360;
            len = 1000.0;
        }
        let px = angle & 0x4000 != 0;
        let rep = angle & 0x8000 != 0;
        let (p0, p1) = (stops[0].1 as u32, stops[stops.len() - 1].1 as u32);
        for (i, c) in lut.iter_mut().enumerate() {
            // gradient çizigʻidagi joy: per-mille yoki px×10
            let mut t = if px { (i as f32 * len * 10.0 / 1023.0) as u32 } else { i as u32 * 1000 / 1023 };
            if rep && p1 > p0 {
                t = if t < p0 { t } else { p0 + (t - p0) % (p1 - p0) };
            }
            *c = stop_color(stops, t);
        }
    }
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    // ekrandan taşqaridagi qatorlarni aylanmaymiz
    let end = h.min(skip + f.h.saturating_sub(y));
    for dy in skip..end {
        let sy = y + dy - skip;
        let py = dy as f32 + 0.5 - cy;
        // gradient: qator boşidagi jadval indeksi va qadam (16.16 fiksirlangan nuqta — softfloat
        // nişonida har piksel uçun float amallaridan qoçamiz)
        let (gk0, gstep) = if matches!(fill, BoxFill::Grad(..)) && gkind == 0 {
            let k0 = ((0.5 - cx) * dxv + py * dyv) / len + 0.5;
            ((k0 * 1023.0 * 65536.0) as i64, (dxv / len * 1023.0 * 65536.0) as i64)
        } else {
            (0, 0)
        };
        for dx in 0..w {
            let a = rr_cov(dx, dy, w, h, &r);
            if a == 0 {
                continue;
            }
            // içki qamrov (fon ulushi)
            let i = if t == 0 {
                a
            } else if dx < t || dy < t || dx >= t + iw || dy >= t + ih {
                0
            } else {
                rr_cov(dx - t, dy - t, iw, ih, &ir).min(a)
            };
            let (col, cov) = match fill {
                BoxFill::None => (bc, a - i),
                BoxFill::Solid(c) => (mix_rgb(bc, c, i * 255 / a), a),
                BoxFill::Grad(..) => {
                    let k = match gkind {
                        0 => ((gk0 + gstep * dx as i64 + 32768) >> 16).clamp(0, 1023) as usize,
                        0x1000 => {
                            // radial: sqrt((x/rx)² + (y/ry)²), 2^24 masştabda
                            let ex = (dx as i64 - gcx) * irx;
                            let ey = (dy as i64 - gcy) * iry;
                            let d = isqrt64(((ex >> 8) * (ex >> 8) + (ey >> 8) * (ey >> 8)) as u64) as i64; // 2^16 masştab
                            ((d * 1023) >> 16).clamp(0, 1023) as usize
                        }
                        _ => {
                            // konik: markaz atrofidagi burçak (yuqoridan, soat yönalişida)
                            let t = turn_frac(dx as i64 * 2 + 1 - w as i64, dy as i64 * 2 + 1 - h as i64);
                            (((t + 1000 - conic0) % 1000) * 1023 / 1000) as usize
                        }
                    };
                    (mix_rgb(bc, lut[k], i * 255 / a), a)
                }
            };
            if cov > 0 {
                blend(f, x + dx, sy, col, cov * alpha.min(255) / 255);
            }
        }
    }
}

/// Yumaloq burçak tekşiruvi: qamrov xossalari va yorugʻ fonga çizilganda
/// hech bir piksel fon va quti rangidan töqroq emasligi. Sinovlar soni.
pub fn self_test_round() -> Result<usize, &'static str> {
    let mut n = 0;
    for r in 1..=30i32 {
        let rr = (r * r) as i64;
        let d2 = |a: i32, b: i32| (a as i64) * (a as i64) + (b as i64) * (b as i64);
        for oy in 0..r {
            for ox in 0..r {
                let c = corner_cov(ox, oy, r);
                // markaz içkarida (4·(ox+½)²… ≤ 4r²) yoki yaqin burçak içkarida → > 0
                let cx2 = (2 * ox + 1) as i64 * (2 * ox + 1) as i64 + (2 * oy + 1) as i64 * (2 * oy + 1) as i64;
                if (cx2 <= 4 * rr || d2(ox, oy) < rr) && c == 0 {
                    return Err("yoy içidagi piksel qamrovi 0");
                }
                if d2(ox + 1, oy + 1) <= rr && c != 255 {
                    return Err("toʻliq içkaridagi piksel 255 emas");
                }
                if d2(ox, oy) >= rr && c != 0 {
                    return Err("taşqaridagi piksel 0 emas");
                }
                if ox + 1 < r && corner_cov(ox + 1, oy, r) > c {
                    return Err("qamrov x böyiça monoton emas");
                }
                if oy + 1 < r && corner_cov(ox, oy + 1, r) > c {
                    return Err("qamrov y böyiça monoton emas");
                }
                n += 1;
            }
        }
    }
    // Ofscreen bufer: yorugʻ fon ustida turli radius/öçamdagi qutilar
    let (bw, bh) = (64usize, 48usize);
    let mut buf = alloc::vec![0u32; bw * bh];
    let f = Fb { ptr: buf.as_mut_ptr() as usize, w: bw, h: bh, noclip: true };
    let lum = |c: u32| (c >> 16 & 0xff) + (c >> 8 & 0xff) + (c & 0xff);
    for &(bg, fg) in &[(0xeef2f8u32, 0x3a7bd5u32), (0xffffff, 0xeef2f8), (0x161b26, 0xeef2f8)] {
        for &(w, h, rt, rb) in &[(40usize, 30usize, 6usize, 6usize), (21, 13, 7, 7), (50, 40, 30, 30), (9, 9, 4, 4), (30, 20, 0, 8), (17, 33, 5, 0)] {
            for p in buf.iter_mut() {
                *p = bg;
            }
            round_rect_on(&f, 3, 2, w, h, tb4(w, h, rt, rb), fg, 255);
            round_ring(&f, 3, 2, w, h, rt, rb, 1, fg);
            let min = lum(bg).min(lum(fg));
            for &p in buf.iter() {
                if lum(p) + 3 < min {
                    return Err("burçakda fon va rangdan töqroq piksel");
                }
            }
            // toʻgʻri burçak (r = 0) toʻliq boʻyalgan, yumaloq burçakda fon qoladi
            let tl = buf[2 * bw + 3];
            let bl = buf[(2 + h - 1) * bw + 3];
            if (rt == 0) != (tl == fg) || (rb == 0) != (bl == fg) {
                return Err("yuqori/pastki radius notoʻgʻri qöllandi");
            }
            n += 1;
        }
    }
    n += self_test_round_frac()?;
    n += self_test_round_box()?;
    n += self_test_round_alpha()?;
    n += self_test_round4()?;
    Ok(n)
}

/// Har burçagi alohida radiusli qutilar (TL, TR, BR, BL; 0 radius bilan aralaş, 60 px dan
/// katta va doira): (1) hech bir piksel fon, quti va çegara ranglarining eng töqidan töq
/// emas ("tişça" yöq); (2) 0 radiusli burçak pikseli töliq böyalgan, yumaloq burçakniki —
/// fon; (3) soya (blur 0) ostidagi element sohasi soyasiz quti bilan bir xil; (4) çegara rangi
/// fon rangiga teng bölsa — oddiy töldirilgan quti bilan aynan bir xil.
fn self_test_round4() -> Result<usize, &'static str> {
    let (bw, bh) = (200usize, 170usize);
    let mut buf = alloc::vec![0u32; bw * bh];
    let mut rb = alloc::vec![0u32; bw * bh];
    let lum = |c: u32| (c >> 16 & 0xff) + (c >> 8 & 0xff) + (c & 0xff);
    let mut n = 0;
    let fc = |v: [f32; 4], w, h| fit_radii(v.map(|x| [x, x]), w, h);
    if fc([200.0; 4], 100, 60) != circ([30; 4]) || fc([90.0, 0.0, 90.0, 0.0], 100, 100) != circ([90, 0, 90, 0]) || fc([7.5, 7.5, 0.0, 0.0], 15, 40) != circ([7, 8, 0, 0])
        || fit_radii([[38.0, 41.0]; 4], 76, 82) != [[38, 41]; 4] || fit_radii([[50.0, 0.0], [9.0, 9.0], [0.0; 2], [0.0; 2]], 76, 82) != circ([0, 9, 0, 0]) {
        return Err("4 radius: fit_radii notöğri");
    }
    for &(bg, fg, bc) in &[(0xeef2f8u32, 0xffffffu32, 0x3a7bd5u32), (0x111111, 0x2a3346, 0x4f8cff), (0xffffff, 0x1e3a8a, 0xffc371)] {
        for &(w, h, r, t) in &[
            (120usize, 70usize, circ([10, 0, 24, 4]), 0usize),
            (120, 70, circ([0, 30, 0, 30]), 3),
            (150, 150, circ([75; 4]), 0),
            (150, 150, circ([75; 4]), 6),
            (190, 120, circ([90, 90, 10, 0]), 8),
            (100, 100, circ([90, 0, 90, 0]), 2),
            (61, 41, circ([200; 4]), 1),
            (76, 82, [[38, 41]; 4], 0),               // 50% nokvadrat qutida — ellips
            (76, 82, [[38, 41]; 4], 3),
            (160, 60, [[80, 30], [80, 30], [0, 0], [16, 16]], 2),
        ] {
            let f = Fb { ptr: buf.as_mut_ptr() as usize, w: bw, h: bh, noclip: true };
            buf.fill(bg);
            let r: Radii = r;
            round_box_on(&f, 4, 3, w, h, 0, r, BoxFill::Solid(fg), t, bc, 255);
            let darkest = lum(bg).min(lum(fg)).min(if t > 0 { lum(bc) } else { 765 });
            if buf.iter().any(|&p| lum(p) + 3 < darkest) {
                return Err("4 radius: fon, quti va çegaradan töqroq piksel");
            }
            let fr = fit_radii(r.map(|p| p.map(|v| v as f32)), w, h);
            let edge = if t > 0 { bc } else { fg };
            for (i, &(cx, cy)) in [(4usize, 3usize), (4 + w - 1, 3), (4 + w - 1, 3 + h - 1), (4, 3 + h - 1)].iter().enumerate() {
                let p = buf[cy * bw + cx];
                if (fr[i][0] == 0 && p != edge) || (fr[i][0] >= 4 && fr[i][1] >= 4 && p != bg) {
                    return Err("4 radius: burçak radiusi notöğri qöllandi");
                }
            }
            // soya (blur 0, siljişsiz) element ostida körinmaydi
            let fs = Fb { ptr: rb.as_mut_ptr() as usize, w: bw, h: bh, noclip: true };
            rb.fill(bg);
            box_shadow_on(&fs, 4, 3, w, h, r, 0, 0, 0, 0, 0x000000, 160);
            round_box_on(&fs, 4, 3, w, h, 0, r, BoxFill::Solid(fg), t, bc, 255);
            if rb != buf {
                return Err("4 radius: soya burçakda quti ostidan körindi");
            }
            if t > 0 {
                rb.fill(bg);
                buf.fill(bg);
                round_box_on(&fs, 4, 3, w, h, 0, r, BoxFill::Solid(fg), t, fg, 255);
                round_rect_on(&f, 4, 3, w, h, r, fg, 255);
                if rb != buf {
                    return Err("4 radius: fon+çegara bir xil rangda oddiy qutidan farq qiladi");
                }
            }
            n += 1;
        }
    }
    Ok(n)
}

/// CSS uzunligi (kasr piksel) → butun piksel: eng yaqin butunga yaxlitlaş (0.5 → yuqoriga).
/// Kesib taşlaş (as usize) turli ekran ölçamlarida (masştab k) radius/çet/ofsetni
/// bir tomonga surib yuborardi; quti çetlari alohida yaxlitlanadi — eni saqlanadi.
#[inline]
pub fn px_round(v: f32) -> usize {
    if v <= 0.0 { 0 } else { (v + 0.5) as usize }
}

/// Kasr boşlanish nuqtasi (x = 10.5, y = 4.5) va toq radius (r = 7) holatlari: çetlar
/// `px_round` bilan yaxlitlanadi, keyin soya (box_shadow_on) + quti + çegara (round_box_on)
/// ofscreen buferga çiziladi (veb deco sikli tartibida). Tekşiriladi:
/// (1) element taşqarisidagi (qamrovi 0) piksellar fon va soyadan töq emas;
/// (2) element ostidagi keskin soya (blur 0, spread 0, siljişsiz) körinmaydi — natija soyasiz
///     çizilgan quti bilan bir xil (AA çetda soya + quti ikki marta qöşilmaydi: "tişça" yöq);
/// (3) hech bir piksel fon, soya, quti va çegara ranglarining eng töqidan töqroq emas.
fn self_test_round_frac() -> Result<usize, &'static str> {
    if px_round(10.5) != 11 || px_round(10.49) != 10 || px_round(-0.3) != 0 || px_round(31.5) - px_round(10.5) != 21 {
        return Err("px_round notoʻgʻri yaxlitlaydi");
    }
    let (bw, bh) = (64usize, 48usize);
    let mut buf = alloc::vec![0u32; bw * bh];
    let mut plain = alloc::vec![0u32; bw * bh];
    let mut shad = alloc::vec![0u32; bw * bh];
    let lum = |c: u32| (c >> 16 & 0xff) + (c >> 8 & 0xff) + (c & 0xff);
    let mut n = 0;
    // (fon, quti, çegara, soya rangi)
    for &(bg, fg, bc, sc) in &[(0xeef2f8u32, 0xffffffu32, 0xc9d3e3u32, 0x000000u32), (0x161b26, 0xeef2f8, 0x3a7bd5, 0x000000), (0xffffff, 0x3a7bd5, 0x1e3a8a, 0x1e3a8a)] {
        // (x, y, eni, böyi — kasr; r; blur; spread; çegara qalinligi)
        for &(fx, fy, fw, fh, r, blur, spread, t) in &[
            (10.5f32, 4.5f32, 21.0f32, 15.0f32, 7usize, 0usize, 0i32, 0usize),
            (10.5, 4.5, 21.5, 15.5, 7, 0, 0, 1),
            (10.5, 3.25, 30.0, 20.0, 7, 3, 0, 1),
            (9.75, 4.5, 25.0, 17.0, 7, 0, 1, 2),
            (10.5, 10.5, 14.0, 14.0, 7, 4, 2, 1),
        ] {
            let (x, y) = (px_round(fx), px_round(fy));
            let (w, h) = (px_round(fx + fw) - x, px_round(fy + fh) - y);
            let draw = |b: &mut [u32], with_shadow: bool, with_box: bool| {
                for p in b.iter_mut() {
                    *p = bg;
                }
                let f = Fb { ptr: b.as_mut_ptr() as usize, w: bw, h: bh, noclip: true };
                if with_shadow {
                    box_shadow_on(&f, x as i32, y as i32, w, h, circ([r; 4]), 0, 0, blur, spread, sc, 160);
                }
                if with_box {
                    round_box_on(&f, x, y, w, h, 0, circ([r; 4]), BoxFill::Solid(fg), t, bc, 255);
                }
            };
            draw(&mut buf, true, true);
            draw(&mut plain, false, true);
            draw(&mut shad, true, false);
            let rr = r.min(w / 2).min(h / 2);
            let darkest = lum(bg).min(lum(fg)).min(if t > 0 { lum(bc) } else { 765 });
            for py in 0..bh {
                for px in 0..bw {
                    let i = py * bw + px;
                    let inside = px >= x && px < x + w && py >= y && py < y + h;
                    let cov = if !inside {
                        0
                    } else {
                        rr_cov(px - x, py - y, w, h, &circ([rr; 4]))
                    };
                    let (p, s0) = (lum(buf[i]), lum(shad[i]));
                    if cov == 0 && p + 3 < lum(bg).min(s0) {
                        return Err("kasr x/toq r: burçak taşqarisi fon/soyadan töq");
                    }
                    if p + 3 < darkest.min(s0) {
                        return Err("kasr x/toq r: fon, soya va qutidan töqroq piksel");
                    }
                    if blur == 0 && spread == 0 && (p as i32 - lum(plain[i]) as i32).abs() > 3 {
                        return Err("kasr x/toq r: element ostidagi soya çetda körindi (tişça)");
                    }
                }
            }
            n += 1;
        }
    }
    Ok(n)
}

/// Çegara (round_ring), gradient va bir rangli fon + çegarali yumaloq qutilar: har
/// r = 1..30 va çegara qalinligi 1..4 da, yorugʻ va töq fon ustida ofscreen buferga
/// çiziladi. Tekşiriladi: (1) hech bir piksel fon va quti/çegara ranglarining eng
/// töqidan töqroq emas; (2) çegara rangi fon bilan bir xil bölsa — natija oddiy
/// töldirilgan quti bilan aynan bir xil (qatlamlar orasida teşik/çok yöq); (3) yuqoridan
/// `skip` qator aylantirilgan quti — töliq qutining pastki qismi bilan aynan bir xil.
fn self_test_round_box() -> Result<usize, &'static str> {
    let (bw, bh) = (72usize, 72usize);
    let mut buf = alloc::vec![0u32; bw * bh];
    let mut ref_buf = alloc::vec![0u32; bw * bh];
    let f = Fb { ptr: buf.as_mut_ptr() as usize, w: bw, h: bh, noclip: true };
    let fr = Fb { ptr: ref_buf.as_mut_ptr() as usize, w: bw, h: bh, noclip: true };
    let lum = |c: u32| (c >> 16 & 0xff) + (c >> 8 & 0xff) + (c & 0xff);
    let stops = [(0x4f8cffu32, 0u16), (0x1e3a8a, 500), (0xd4fc79, 1000)];
    let gmin = stops.iter().map(|s| lum(s.0)).min().unwrap_or(0);
    let mut n = 0;
    for &bg in &[0xf3f5f9u32, 0x161b26] {
        for r in 1..=30usize {
            for t in 1..=4usize {
                let (w, h) = (2 * r + 7 + t, 2 * r + 5);
                for (kind, fg, bc) in [(0u8, 0u32, 0x3a7bd5u32), (1, 0xeef2f8, 0x1e3a8a), (1, 0x1e3a8a, 0xeef2f8), (2, 0, 0xffffff), (2, 0, 0x101010)] {
                    let fill = match kind {
                        0 => BoxFill::None,
                        1 => BoxFill::Solid(fg),
                        _ => BoxFill::Grad(135, &stops),
                    };
                    let fmin = match kind {
                        0 => u32::MAX,
                        1 => lum(fg),
                        _ => gmin,
                    };
                    buf.fill(bg);
                    if kind == 0 {
                        round_ring(&f, 3, 2, w, h, r, r, t, bc);
                    } else {
                        round_box_on(&f, 3, 2, w, h, 0, circ([r; 4]), fill, t, bc, 255);
                    }
                    let min = lum(bg).min(lum(bc)).min(fmin);
                    // +8: butun sonli aralaştiriş (3 bosqiç) yaxlitlaşi
                    if buf.iter().any(|&p| lum(p) + 8 < min) {
                        return Err("çegara/gradient burçagida fon va rangdan töqroq piksel");
                    }
                    // burçak nuqtasi (0,0) yumaloq (r ≥ 4): fon qoladi; çegara qalinligi burçakda ham bor
                    if r >= 4 && buf[2 * bw + 3] != bg {
                        return Err("yumaloq burçak nuqtasi böyalgan");
                    }
                    if buf[(2 + h / 2) * bw + 3] != bc || buf[(2 + h / 2) * bw + 3 + t - 1] != bc {
                        return Err("çegara qalinligi notöğri");
                    }
                    // (3) aylantirilgan: skip qator yuqoridan körinmaydi
                    let skip = (r + t) / 2 + 1;
                    ref_buf.fill(bg);
                    if kind == 0 {
                        round_box_on(&fr, 3, 2, w, h, skip, circ([r; 4]), BoxFill::None, t, bc, 255);
                    } else {
                        round_box_on(&fr, 3, 2, w, h, skip, circ([r; 4]), fill, t, bc, 255);
                    }
                    for yy in 2..2 + h - skip {
                        if ref_buf[yy * bw..(yy + 1) * bw] != buf[(yy + skip) * bw..(yy + skip + 1) * bw] {
                            return Err("aylantirilgan yumaloq quti töliq qutidan farq qiladi");
                        }
                    }
                    n += 1;
                }
                // (2) çegara rangi = fon rangi → oddiy töldirilgan quti bilan aynan bir xil
                let c = 0x3a7bd5;
                buf.fill(bg);
                round_box_on(&f, 3, 2, 2 * r + 4, 2 * r + 2, 0, circ([r; 4]), BoxFill::Solid(c), t, c, 255);
                ref_buf.fill(bg);
                round_rect_on(&fr, 3, 2, 2 * r + 4, 2 * r + 2, circ([r; 4]), c, 255);
                if buf != ref_buf {
                    return Err("fon+çegara bir xil rangda oddiy qutidan farq qiladi");
                }
                n += 1;
            }
        }
    }
    Ok(n)
}

/// opacity: alfa 128 bilan çizilgan yumaloq quti (bir rangli va çegarali) yorugʻ va töq
/// fon ustida: (1) hech bir piksel fon va (fon+rang aralaşmasi)dan töqroq emas; (2) burçak
/// nuqtasi fon bölib qoladi, markaz — aralaşma; (3) `fill_round_rect_a` va `round_box_on`
/// (alfa) bir xil natija beradi; (4) aylantirilgan (skip) quti — töliq qutining pastki qismi.
fn self_test_round_alpha() -> Result<usize, &'static str> {
    let (bw, bh) = (72usize, 72usize);
    let mut buf = alloc::vec![0u32; bw * bh];
    let mut ref_buf = alloc::vec![0u32; bw * bh];
    let f = Fb { ptr: buf.as_mut_ptr() as usize, w: bw, h: bh, noclip: true };
    let fr = Fb { ptr: ref_buf.as_mut_ptr() as usize, w: bw, h: bh, noclip: true };
    let lum = |c: u32| (c >> 16 & 0xff) + (c >> 8 & 0xff) + (c & 0xff);
    let a = 128u32;
    let mut n = 0;
    for &bg in &[0xf3f5f9u32, 0x161b26] {
        for &fg in &[0x1e3a8au32, 0xeef2f8] {
            for r in 1..=30usize {
                let (w, h) = (2 * r + 9, 2 * r + 6);
                let mid = mix_rgb(bg, fg, a);
                let min = lum(bg).min(lum(mid)).min(lum(fg));
                // (3) bir rangli: ikki yöl bir xil
                buf.fill(bg);
                round_rect_on(&f, 3, 2, w, h, circ([r; 4]), fg, a);
                ref_buf.fill(bg);
                round_box_on(&fr, 3, 2, w, h, 0, circ([r; 4]), BoxFill::Solid(fg), 0, fg, a);
                if buf != ref_buf {
                    return Err("opacity: fill_round_rect_a va round_box farq qiladi");
                }
                // (1)
                if buf.iter().any(|&p| lum(p) + 8 < min) {
                    return Err("opacity: burçakda fon va rangdan töqroq piksel");
                }
                // (2)
                if r >= 4 && buf[2 * bw + 3] != bg {
                    return Err("opacity: yumaloq burçak nuqtasi böyalgan");
                }
                let c = buf[(2 + h / 2) * bw + 3 + w / 2];
                if lum(c).abs_diff(lum(mid)) > 6 {
                    return Err("opacity: quti markazi aralaşma rangi emas");
                }
                // çegarali yarim şaffof quti
                for t in 1..=3usize {
                    let bc = 0x3a7bd5;
                    buf.fill(bg);
                    round_box_on(&f, 3, 2, w, h, 0, circ([r; 4]), BoxFill::Solid(fg), t, bc, a);
                    let min2 = min.min(lum(mix_rgb(bg, bc, a)));
                    if buf.iter().any(|&p| lum(p) + 8 < min2) {
                        return Err("opacity: çegarali burçakda töq piksel");
                    }
                    // (4) aylantirilgan
                    let skip = (r + t) / 2 + 1;
                    ref_buf.fill(bg);
                    round_box_on(&fr, 3, 2, w, h, skip, circ([r; 4]), BoxFill::Solid(fg), t, bc, a);
                    for yy in 2..2 + h - skip {
                        if ref_buf[yy * bw..(yy + 1) * bw] != buf[(yy + skip) * bw..(yy + skip + 1) * bw] {
                            return Err("opacity: aylantirilgan quti töliq qutidan farq qiladi");
                        }
                    }
                    n += 1;
                }
                n += 1;
            }
        }
    }
    Ok(n)
}

/// Doira qamrovi: markazi (cx,cy) piksel markazida bölgan doira uçun (dx,dy)
/// pikselning 4×4 namunali qamrovi (0..255).
#[inline]
fn circle_cov(dx: i32, dy: i32, r: i32) -> u32 {
    let rr = (r as i64 * 8) * (r as i64 * 8);
    let mut inside = 0u32;
    for sy in [-3i64, -1, 1, 3] {
        for sx in [-3i64, -1, 1, 3] {
            let (a, b) = (dx as i64 * 8 + sx, dy as i64 * 8 + sy);
            if a * a + b * b <= rr {
                inside += 1;
            }
        }
    }
    inside * 255 / 16
}

/// Silliq töldirilgan doira (ikona uçun).
pub fn fill_circle(cx: usize, cy: usize, r: usize, c: Color) {
    if r == 0 {
        return;
    }
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    let ri = r as i32;
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            let a = circle_cov(dx, dy, ri);
            if a > 0 {
                let xx = cx as i32 + dx;
                let yy = cy as i32 + dy;
                if xx >= 0 && yy >= 0 {
                    blend(f, xx as usize, yy as usize, c, a);
                }
            }
        }
    }
}

fn isqrt(n: u32) -> u32 {
    if n == 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Yumşoq tuşuvçi soya. Muhim: soya oynaning öz sohasiga (töğriburçak içiga)
/// çizilmaydi — şunda oyna chetining silliq (AA) pikseli qora soya ustiga emas,
/// fon ustiga tuşadi va burçaklarda qora halqa paydo bölmaydi.
/// Soya biroz pastga suriladi (tabiiy tuşiş).
pub fn shadow(x: usize, y: usize, w: usize, h: usize, _r: usize, blur: usize) {
    if blur == 0 || w == 0 || h == 0 {
        return;
    }
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    let off = (blur / 3).max(2) as i32; // pastga suriş
    let (bx, by) = (x as i32, y as i32 + off);
    let (bw, bh) = (w as i32, h as i32);
    let bl = blur as i32;
    let x0 = (bx - bl).max(0);
    let y0 = (by - bl).max(0);
    let x1 = bx + bw + bl;
    let y1 = by + bh + bl;
    for py in y0..y1 {
        for px in x0..x1 {
            // Soya töğriburçagidan tashqaridagi masofa
            let dx = if px < bx { bx - px } else if px >= bx + bw { px - (bx + bw) + 1 } else { 0 };
            let dy = if py < by { by - py } else if py >= by + bh { py - (by + bh) + 1 } else { 0 };
            if dx == 0 && dy == 0 {
                continue; // oyna içi — soyasiz
            }
            // Oynaning asl (surilmagan) sohasini ham chetlab ötamiz
            if (x as i32..x as i32 + bw).contains(&px) && (y as i32..y as i32 + bh).contains(&py) {
                continue;
            }
            let d = isqrt((dx * dx + dy * dy) as u32) as i32;
            if d >= bl {
                continue;
            }
            // Alfa chetga borgan sari pasayadi (kvadratik yumşoqlik)
            let t = (bl - d) as u32;
            let a = 42 * t * t / (bl as u32 * bl as u32);
            blend(f, px as usize, py as usize, 0x000000, a.min(90));
        }
    }
}

/// Yögon chiziq (ikona uçun), AA'siz.
pub fn hline(x: usize, y: usize, len: usize, c: Color) {
    fill_rect(x, y, len, 1, c);
}

/// Silliq (anti-aliased) töldirilgan köpburçak. Nuqtalar — f32 ekran koordinatalari.
/// Her piksel 3x3 supersample bilan baholanadi.
pub fn fill_poly(pts: &[(f32, f32)], c: Color) {
    if pts.len() < 3 {
        return;
    }
    let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in pts {
        minx = minx.min(x);
        miny = miny.min(y);
        maxx = maxx.max(x);
        maxy = maxy.max(y);
    }
    // no_std: musbat f32 uçun `as usize` — floor; ceil uçun +1
    let x0 = minx.max(0.0) as usize;
    let y0 = miny.max(0.0) as usize;
    let x1 = maxx.max(0.0) as usize + 1;
    let y1 = maxy.max(0.0) as usize + 1;
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    let inside = |px: f32, py: f32| -> bool {
        // juft-toq (even-odd) qoida
        let mut c = false;
        let n = pts.len();
        let mut j = n - 1;
        for i in 0..n {
            let (xi, yi) = pts[i];
            let (xj, yj) = pts[j];
            if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
                c = !c;
            }
            j = i;
        }
        c
    };
    for py in y0..=y1 {
        for px in x0..=x1 {
            let mut hit = 0u32;
            for sy in 0..3 {
                for sx in 0..3 {
                    let fx = px as f32 + (sx as f32 + 0.5) / 3.0;
                    let fy = py as f32 + (sy as f32 + 0.5) / 3.0;
                    if inside(fx, fy) {
                        hit += 1;
                    }
                }
            }
            if hit > 0 {
                blend(f, px, py, c, hit * 255 / 9);
            }
        }
    }
}

/// Rasmni (iw×ih piksel) berilgan qutiga (bw×bh) nisbatni saqlab sigdiradi
/// (markazlashgan, nearest). Natija: haqiqiy çizilgan (x, y, w, h).
pub fn blit_fit(bx: usize, by: usize, bw: usize, bh: usize, iw: usize, ih: usize, px: &[u32]) -> (usize, usize, usize, usize) {
    if iw == 0 || ih == 0 || bw == 0 || bh == 0 {
        return (bx, by, 0, 0);
    }
    // Nisbatni saqlab sigdiramiz
    let (tw, th) = if iw * bh > ih * bw {
        (bw, (ih * bw / iw).max(1))
    } else {
        ((iw * bh / ih).max(1), bh)
    };
    let ox = bx + (bw - tw) / 2;
    let oy = by + (bh - th) / 2;
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return (ox, oy, tw, th) };
    for ty in 0..th {
        let sy = ty * ih / th;
        for tx in 0..tw {
            let sx = tx * iw / tw;
            if let Some(&c) = px.get(sy * iw + sx) {
                put(f, ox + tx, oy + ty, c);
            }
        }
    }
    (ox, oy, tw, th)
}

/// Rasmni berilgan töğriburçakni to'liq to'ldirib chizadi (eng-yaqin namuna).
/// Fon (wallpaper) uçun — nisbat saqlashsiz, butun maydonni qoplaydi.
pub fn blit_scaled(bx: usize, by: usize, bw: usize, bh: usize, iw: usize, ih: usize, px: &[u32]) {
    if iw == 0 || ih == 0 || bw == 0 || bh == 0 {
        return;
    }
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    for ty in 0..bh {
        let sy = ty * ih / bh;
        let row = sy * iw;
        for tx in 0..bw {
            let sx = tx * iw / bw;
            if let Some(&c) = px.get(row + sx) {
                put(f, bx + tx, by + ty, c);
            }
        }
    }
}

/// Canvas buferini (0xAARRGGBB, alfa bilan) qutiga masshtablab çizadi.
/// `skip` — yuqoridan yaşiringan manba qatorlari (qisman körinişda).
pub fn blit_alpha(bx: usize, by: usize, bw: usize, bh: usize, iw: usize, ih: usize, px: &[u32]) {
    if iw == 0 || ih == 0 || bw == 0 || bh == 0 {
        return;
    }
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    for ty in 0..bh {
        let row = (ty * ih / bh) * iw;
        for tx in 0..bw {
            if let Some(&c) = px.get(row + tx * iw / bw) {
                blend(f, bx + tx, by + ty, c & 0xffffff, c >> 24);
            }
        }
    }
}

/// Matnning qoplama niqobi: (kenglik, balandlik, ascent, 0..255 qiymatlar).
pub fn text_mask(s: &str, px: usize) -> (usize, usize, usize, alloc::vec::Vec<u8>) {
    text_mask_font(s, px, 0)
}

/// text_mask — @font-face shrifti bilan (font 0 — standart atlas).
pub fn text_mask_font(s: &str, px: usize, font: u16) -> (usize, usize, usize, alloc::vec::Vec<u8>) {
    let fc = face(Font::Ui);
    let w = (if font != 0 { ttf::text_width(font, s, px) } else { text_width(s, px) }) + px / 2 + 2;
    let h = line_height(px, Font::Ui).max(px) + px / 4 + 2;
    if w * h > 4 << 20 {
        return (0, 0, 0, alloc::vec::Vec::new());
    }
    let mut buf = alloc::vec![0u32; w * h];
    let f = Fb { ptr: buf.as_mut_ptr() as usize, w, h, noclip: true };
    if font != 0 {
        ttf::draw_on(&f, font, 0, 0, s, OQ, px);
        let asc = fc.ascent as usize * px / fc.base as usize;
        return (w, h, asc, buf.iter().map(|&c| (c >> 8 & 0xff) as u8).collect());
    }
    let mut cx = 0;
    for ch in s.chars() {
        if ch == '\n' {
            continue;
        }
        let gl = &fc.glyphs[glyph_index(ch)];
        cx += draw_glyph(&f, cx, 0, gl, fc, px, OQ);
    }
    let asc = fc.ascent as usize * px / fc.base as usize;
    (w, h, asc, buf.iter().map(|&c| (c >> 8 & 0xff) as u8).collect())
}

// --- Matn (silliq, masshtablanadigan) ---

fn glyph_index(ch: char) -> usize {
    // Saralangan jadvaldan ikkilik qidiruv; topilmasa — öxşaş belgi yoki "?"
    let find = |c: char| gfx_font::CODES.binary_search(&(c as u32)).ok().map(|k| gfx_font::IDX[k] as usize);
    if let Some(i) = find(ch) {
        return i;
    }
    let alt = match ch {
        '\u{a0}' | '\u{2000}'..='\u{200b}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}' => ' ',
        '\u{2212}' => '-',
        _ if ch.is_control() => ' ',
        _ => '?',
    };
    find(alt).unwrap_or(0)
}

/// Bir belgini chizadi. `top` — qator yuqori chekkasi, `px` — EM balandligi.
/// Natija: keyingi belgi uçun x siljişi.
fn draw_glyph(f: &Fb, x: usize, top: usize, g: &Glyph, face: &Face, px: usize, c: Color) -> usize {
    let base = face.base as usize;
    let adv = (g.adv as usize * px) / base;
    if g.w == 0 || g.h == 0 {
        return adv;
    }
    let tw = (g.w as usize * px).div_ceil(base);
    let th = (g.h as usize * px).div_ceil(base);
    let gx = x as i32 + (g.xoff as i32 * px as i32) / base as i32;
    let gy = top as i32 + (g.yoff as i32 * px as i32) / base as i32;
    let cov = &face.cov[g.off as usize..g.off as usize + (g.w as usize * g.h as usize)];
    let gw = g.w as i32;
    let gh = g.h as i32;
    // Har bir maqsad pikseli — manba qamrovidan 2x2 supersample bilinear namuna
    let sample = |fx_q8: i32, fy_q8: i32| -> u32 {
        let ix = fx_q8 >> 8;
        let iy = fy_q8 >> 8;
        let fxx = (fx_q8 & 255) as u32;
        let fyy = (fy_q8 & 255) as u32;
        let at = |xi: i32, yi: i32| -> u32 {
            if xi < 0 || yi < 0 || xi >= gw || yi >= gh {
                0
            } else {
                cov[(yi * gw + xi) as usize] as u32
            }
        };
        let c00 = at(ix, iy);
        let c10 = at(ix + 1, iy);
        let c01 = at(ix, iy + 1);
        let c11 = at(ix + 1, iy + 1);
        let topm = c00 * (256 - fxx) + c10 * fxx;
        let botm = c01 * (256 - fxx) + c11 * fxx;
        (topm * (256 - fyy) + botm * fyy) >> 16
    };
    for ty in 0..th {
        for tx in 0..tw {
            // 2x2 supersample
            let mut acc = 0u32;
            for &sub in &[64i32, 192] {
                let fx = ((tx as i32 * 256 + sub) * gw) / tw as i32 - 128;
                for &subv in &[64i32, 192] {
                    let fy = ((ty as i32 * 256 + subv) * gh) / th as i32 - 128;
                    acc += sample(fx, fy);
                }
            }
            let a = acc / 4;
            if a > 4 {
                let xx = gx + tx as i32;
                let yy = gy + ty as i32;
                if xx >= 0 && yy >= 0 {
                    blend(f, xx as usize, yy as usize, c, a.min(255));
                }
            }
        }
    }
    adv
}

/// Matn chizadi. `y` — qator yuqori chekkasi. Natija: oxirgi x.
pub fn text(x: usize, y: usize, s: &str, c: Color, px: usize, font: Font) -> usize {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return x };
    let fc = face(font);
    let mut cx = x;
    for ch in s.chars() {
        if ch == '\n' {
            continue;
        }
        let gl = &fc.glyphs[glyph_index(ch)];
        cx += draw_glyph(f, cx, y, gl, fc, px, c);
    }
    cx
}

pub fn draw_text(x: usize, y: usize, s: &str, c: Color, px: usize) -> usize {
    text(x, y, s, c, px, Font::Ui)
}

pub fn draw_text_mono(x: usize, y: usize, s: &str, c: Color, px: usize) -> usize {
    text(x, y, s, c, px, Font::Mono)
}

pub fn text_width_font(s: &str, px: usize, font: Font) -> usize {
    let fc = face(font);
    let base = fc.base as usize;
    s.chars().map(|ch| fc.glyphs[glyph_index(ch)].adv as usize * px / base).sum()
}

pub fn text_width(s: &str, px: usize) -> usize {
    text_width_font(s, px, Font::Ui)
}

pub fn text_width_mono(s: &str, px: usize) -> usize {
    text_width_font(s, px, Font::Mono)
}

pub fn draw_text_centered(cx: usize, y: usize, s: &str, c: Color, px: usize) {
    let w = text_width(s, px);
    text(cx.saturating_sub(w / 2), y, s, c, px, Font::Ui);
}

/// Monospace belgi kengligi (ustun hisobi uçun).
pub fn mono_advance(px: usize) -> usize {
    let fc = face(Font::Mono);
    fc.glyphs[glyph_index('M')].adv as usize * px / fc.base as usize
}

/// Qator balandligi.
pub fn line_height(px: usize, font: Font) -> usize {
    let fc = face(font);
    fc.line as usize * px / fc.base as usize
}

pub fn flush() {
    gpu::flush();
    crate::drivers::fb::flush();
}

/// Ekran qurilmasi nomi (jurnal uçun): "virtio-gpu" yoki "UEFI GOP".
pub fn backend() -> &'static str {
    if gpu::present() { "virtio-gpu" } else if crate::drivers::fb::present() { "UEFI GOP" } else { "-" }
}

/// CSS background-image: rasm qutiga (bx, by — ekranda, manfiy bölişi mumkin; bw × bh) `tw × th` ölçamda,
/// quti içidagi (ox, oy) siljişda çiziladi; `rep` — butun quti böyiça takrorlanadi.
#[allow(clippy::too_many_arguments)]
pub fn bg_image(bx: isize, by: isize, bw: usize, bh: usize, tw: usize, th: usize, ox: isize, oy: isize, rep: bool, iw: usize, ih: usize, px: &[u32]) {
    if iw == 0 || ih == 0 || tw == 0 || th == 0 || bw == 0 || bh == 0 {
        return;
    }
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    // körinadigan soha: quti ∩ qirqiş ∩ ekran
    let x0 = bx.max(CLIP_X0.load(Ordering::Relaxed) as isize).max(0);
    let y0 = by.max(CLIP_Y0.load(Ordering::Relaxed) as isize).max(0);
    let x1 = (bx + bw as isize).min(CLIP_X1.load(Ordering::Relaxed).min(isize::MAX as usize) as isize).min(f.w as isize);
    let y1 = (by + bh as isize).min(CLIP_Y1.load(Ordering::Relaxed).min(isize::MAX as usize) as isize).min(f.h as isize);
    let (tw, th) = (tw as isize, th as isize);
    for y in y0..y1 {
        let mut ry = y - by - oy;
        if rep {
            ry = ry.rem_euclid(th);
        } else if ry < 0 || ry >= th {
            continue;
        }
        let row = (ry as usize * ih / th as usize).min(ih - 1) * iw;
        for x in x0..x1 {
            let mut rx = x - bx - ox;
            if rep {
                rx = rx.rem_euclid(tw);
            } else if rx < 0 || rx >= tw {
                continue;
            }
            if let Some(&c) = px.get(row + (rx as usize * iw / tw as usize).min(iw - 1)) {
                put(f, x as usize, y as usize, c);
            }
        }
    }
}

/// border-style: dashed (1) / dotted (2) — quti çegarasi uzuq çiziqlar bilan (yuqori çap burçak manfiy bölişi mumkin).
pub fn dash_border(bx: isize, by: isize, w: usize, h: usize, bw: usize, c: Color, style: u8, sides: u8) {
    let bw = bw.max(1) as isize;
    // 3 — yaxlit (ekrandan çiqib ketgan halqa uçun)
    let (on, off) = if style == 2 { (bw, bw) } else if style == 3 { (1 << 24, 0) } else { (bw * 3, bw * 2) };
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    let dot = |x: isize, y: isize, sw: isize, sh: isize| {
        for yy in y.max(0)..(y + sh).max(0) {
            for xx in x.max(0)..(x + sw).max(0) {
                put(f, xx as usize, yy as usize, c);
            }
        }
    };
    let (w, h) = (w as isize, h as isize);
    let mut t = 0;
    while t < w {
        let l = on.min(w - t);
        if sides & 1 != 0 {
            dot(bx + t, by, l, bw);
        }
        if sides & 4 != 0 {
            dot(bx + t, by + h - bw, l, bw);
        }
        t += on + off;
    }
    let mut t = 0;
    while t < h {
        let l = on.min(h - t);
        if sides & 8 != 0 {
            dot(bx, by + t, bw, l);
        }
        if sides & 2 != 0 {
            dot(bx + w - bw, by + t, bw, l);
        }
        t += on + off;
    }
}

/// Butun sonli kvadrat ildiz.
fn isqrt64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = x.div_ceil(2);
    let mut k = 0;
    while y < x && k < 64 {
        x = y;
        y = (x + n / x) / 2;
        k += 1;
    }
    x
}

/// (x, y) vektor burçagi aylana ulushida (0..1000): 0 — yuqori, soat millari bö'yiça.
fn turn_frac(x: i64, y: i64) -> u32 {
    if x == 0 && y == 0 {
        return 0;
    }
    // atan(t) ≈ π/4·t + 0.273·t·(1−t), t ∈ [0,1] → aylana ulushi: t/8 + 0.04345·t·(1−t)
    let (ax, ay) = (x.abs(), y.abs());
    let (mn, mx) = if ax < ay { (ax, ay) } else { (ay, ax) };
    let t = (mn << 16) / mx.max(1); // 16.16
    let oct = (t * 125 >> 16) + ((t * ((1 << 16) - t) >> 16) * 4345 / 100_000 * 1000 >> 16); // 0..125 (1/8 aylana)
    // yuqoridan (−y) soat yönalişida
    let a = if ax < ay { oct } else { 250 - oct }; // birinçi chorak: yuqori → öng
    let r = match (x >= 0, y < 0) {
        (true, true) => a,
        (true, false) => 500 - a,
        (false, false) => 500 + a,
        (false, true) => 1000 - a,
    };
    (r.clamp(0, 999)) as u32
}

/// Ekran sohasini öqiş (backdrop-filter uçun); ekrandan taşqari qismi 0.
pub fn read_rect(x: usize, y: usize, w: usize, h: usize) -> alloc::vec::Vec<u32> {
    let g = FB.lock();
    let mut v = alloc::vec![0u32; w * h];
    if let Some(f) = g.as_ref() {
        for dy in 0..h {
            for dx in 0..w {
                v[dy * w + dx] = get(f, x + dx, y + dy);
            }
        }
    }
    v
}

/// Ekran sohasiga yoziş (qirqiş sohasi hisobga olinadi).
pub fn write_rect(x: usize, y: usize, w: usize, h: usize, px: &[u32]) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    for dy in 0..h {
        for dx in 0..w {
            if let Some(&c) = px.get(dy * w + dx) {
                put(f, x + dx, y + dy, c & 0xff_ffff);
            }
        }
    }
}

/// Bir kanal uçun mix-blend-mode (b — orqa fon, s — ustki rang).
pub fn blend_chan(mode: u8, b: u32, s: u32) -> u32 {
    match mode {
        1 => b * s / 255,
        2 => 255 - (255 - b) * (255 - s) / 255,
        3 => {
            if b < 128 { 2 * b * s / 255 } else { 255 - 2 * (255 - b) * (255 - s) / 255 }
        }
        4 => b.min(s),
        5 => b.max(s),
        6 => b.abs_diff(s),
        7 => b + s - 2 * b * s / 255,
        _ => s,
    }
}

/// Töğriburçakni orqa fon bilan aralaştiriş rejimida böyaş (mix-blend-mode).
pub fn blend_mode_rect(x: usize, y: usize, w: usize, h: usize, c: Color, mode: u8, alpha: u32) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    for dy in 0..h {
        for dx in 0..w {
            let b = get(f, x + dx, y + dy);
            let ch = |s: u32| blend_chan(mode, (b >> s) & 255, (c >> s) & 255) << s;
            blend(f, x + dx, y + dy, ch(16) | ch(8) | ch(0), alpha);
        }
    }
}

/// Matn niqobini (text_mask) çiziş: gorizontal gradient (c0 → c1) va (rx, ry) markaz atrofida
/// `rot` gradusga burib. Niqob pikseli (mx, my) burilmaganda (x + mx, y + my) da turadi.
#[allow(clippy::too_many_arguments)]
pub fn draw_mask(x: isize, y: isize, w: usize, h: usize, mask: &[u8], c0: Color, c1: Color, rot: f32, rx: f32, ry: f32, cw: usize, vs: f32) {
    let g = FB.lock();
    let Some(f) = g.as_ref() else { return };
    if w == 0 || h == 0 || mask.len() < w * h {
        return;
    }
    let cw = cw.clamp(1, w);
    let col = |mx: usize| if c0 == c1 { c0 } else { mix_rgb(c0, c1, (mx.min(cw) * 255 / cw) as u32) };
    let put_px = |sx: isize, sy: isize, mx: usize, my: usize| {
        let a = mask[my * w + mx] as u32;
        if a > 0 && sx >= 0 && sy >= 0 {
            blend(f, sx as usize, sy as usize, col(mx), a);
        }
    };
    let vs = if vs > 0.01 { vs } else { 1.0 };
    if rot.abs() < 0.01 && (vs - 1.0).abs() < 0.01 {
        for my in 0..h {
            for mx in 0..w {
                put_px(x + mx as isize, y + my as isize, mx, my);
            }
        }
        return;
    }
    let a = rot * 0.017453292;
    let (s, c) = (crate::image::vector::sin(a), crate::image::vector::cos(a));
    // burilgan niqob çegaralari
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (px, py) in [(0.0, 0.0), (w as f32, 0.0), (0.0, h as f32), (w as f32, h as f32)] {
        let (dx, dy) = (x as f32 + px - rx, (y as f32 + py - ry) * vs);
        let (qx, qy) = (rx + dx * c - dy * s, ry + dx * s + dy * c);
        (x0, y0, x1, y1) = (x0.min(qx), y0.min(qy), x1.max(qx), y1.max(qy));
    }
    for sy in (y0 as isize)..=(y1 as isize + 1) {
        for sx in (x0 as isize)..=(x1 as isize + 1) {
            let (dx, dy) = (sx as f32 + 0.5 - rx, sy as f32 + 0.5 - ry);
            let (ux, uy) = (rx + dx * c + dy * s - x as f32, ry + (-dx * s + dy * c) / vs - y as f32);
            if ux < 0.0 || uy < 0.0 {
                continue;
            }
            let (mx, my) = (ux as usize, uy as usize);
            if mx < w && my < h {
                put_px(sx, sy, mx, my);
            }
        }
    }
}
