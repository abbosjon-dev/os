// Video: konteyner taniş (AVI, MP4/MOV, MKV/WebM) va MJPEG dekodlaş.
// MJPEG kadrlari mavjud JPEG dekoderi orqali tasvirlarga aylantiriladi;
// GUI ularni ketma-ket körsatadi (xuddi GIF/APNG kabi). H.264/HEVC/VP9
// kabi siqilgan kodeklar taniladi, ammo hozircha dekod qilinmaydi.

#![allow(dead_code)]

use crate::image::Image;
use alloc::vec::Vec;

mod avi;
mod mkv;
mod mp4;
#[path = "vp8_stub.rs"]
mod vp8;
mod player;
pub use player::Player;
mod sample_avi;

pub use sample_avi::AVI as SAMPLE_AVI;

/// Video konteyner turini sarlavha böyiça aniqlaydi.
pub fn format_name(d: &[u8]) -> Option<&'static str> {
    if avi::is_avi(d) {
        Some("AVI")
    } else if mp4::is_mp4(d) {
        if d.len() >= 12 && &d[4..8] == b"ftyp" && &d[8..12] == b"qt  " {
            Some("MOV")
        } else {
            Some("MP4")
        }
    } else if mkv::is_webm(d) {
        Some("WebM")
    } else if mkv::is_mkv(d) {
        Some("MKV")
    } else {
        None
    }
}

/// Birlaşgan video metama'lumoti.
pub struct VideoInfo {
    pub container: &'static str,
    pub codec: &'static str,
    pub w: u32,
    pub h: u32,
    pub frames: u32,
    pub fps_x100: u32, // FPS * 100 (kasr uçun)
    pub duration_ms: u32,
    pub decodable: bool,
}

fn fourcc_name(f: &[u8; 4]) -> &'static str {
    match f {
        b"MJPG" | b"mjpg" | b"mjpa" | b"jpeg" | b"AVRn" | b"MJ2C" => "MJPEG",
        b"DIB " | [0, 0, 0, 0] => "RAW",
        b"avc1" | b"h264" | b"H264" => "H.264",
        b"hev1" | b"hvc1" => "HEVC",
        b"mp4v" | b"MP4V" | b"xvid" | b"XVID" | b"DIVX" => "MPEG-4",
        b"vp08" | b"VP80" => "VP8",
        b"vp09" | b"VP90" => "VP9",
        b"av01" => "AV1",
        _ => "?",
    }
}

pub fn info(d: &[u8]) -> Option<VideoInfo> {
    match format_name(d)? {
        "AVI" => {
            let a = avi::parse(d)?;
            let codec = fourcc_name(&a.fourcc);
            let fps = if a.us_per_frame > 0 { 100_000_000 / a.us_per_frame } else { 0 };
            let dur = if a.us_per_frame > 0 {
                (a.total_frames as u64 * a.us_per_frame as u64 / 1000) as u32
            } else {
                0
            };
            Some(VideoInfo {
                container: "AVI",
                codec,
                w: a.w,
                h: a.h,
                frames: a.total_frames,
                fps_x100: fps,
                duration_ms: dur,
                decodable: codec == "MJPEG",
            })
        }
        c @ ("MP4" | "MOV") => {
            let m = mp4::info(d)?;
            let codec = fourcc_name(&m.codec);
            Some(VideoInfo {
                container: c,
                codec,
                w: m.w,
                h: m.h,
                frames: 0,
                fps_x100: 0,
                duration_ms: m.duration_ms,
                decodable: codec == "MJPEG",
            })
        }
        c @ ("MKV" | "WebM") => Some(VideoInfo {
            container: c,
            codec: "?",
            w: 0,
            h: 0,
            frames: 0,
            fps_x100: 0,
            duration_ms: 0,
            decodable: false,
        }),
        _ => None,
    }
}

/// Video kadrlarini dekodlaydi (hozircha MJPEG/AVI). (tasvir, kechikiş_ms).
pub fn decode_frames(d: &[u8]) -> Option<Vec<(Image, u32)>> {
    if !avi::is_avi(d) {
        return None;
    }
    let a = avi::parse(d)?;
    let codec = fourcc_name(&a.fourcc);
    if codec != "MJPEG" {
        return None;
    }
    let delay = (a.us_per_frame / 1000).max(20);
    let mut out: Vec<(Image, u32)> = Vec::new();
    for fr in avi::frame_slices(d, &a) {
        if fr.len() >= 3 && fr[0] == 0xff && fr[1] == 0xd8 {
            if let Some(img) = crate::image::decode(fr) {
                out.push((img, delay));
            }
        }
        if out.len() >= 1200 {
            break;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Video fayl turimi (kengaytma böyiça)?
pub fn is_video_ext(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    matches!(
        ext.as_str(),
        "avi" | "mp4" | "m4v" | "mov" | "qt" | "mkv" | "webm" | "mjpg" | "mjpeg" | "ogv" | "wmv" | "flv" | "3gp"
    )
}

/// Video quyi tizimini tekşiradi (o'rnatilgan MJPEG/AVI bilan).
pub fn self_test() -> Result<(), &'static str> {
    let d = &sample_avi::AVI;
    let vi = info(d).ok_or("AVI info")?;
    if vi.container != "AVI" || vi.codec != "MJPEG" {
        return Err("AVI/MJPEG taniş");
    }
    if vi.w == 0 || vi.h == 0 || vi.frames == 0 {
        return Err("AVI metama'lumot");
    }
    let frames = decode_frames(d).ok_or("MJPEG dekod")?;
    if frames.len() < 2 {
        return Err("MJPEG kadrlar");
    }
    // Kadr öl'çami sarlavhaga mos kelişi kerak
    let (img, _) = &frames[0];
    if img.w != vi.w as usize || img.h != vi.h as usize {
        return Err("kadr öl'çami");
    }
    Ok(())
}

fn fnv(h: &mut u64, b: &[u8]) {
    for &x in b {
        *h = (*h ^ x as u64).wrapping_mul(0x100000001b3);
    }
}

/// Video sinovlari: WebM demultipleksor, VP8 dekoder (libvpx etalon YUV bilan bit-aniq),
/// Vorbis audio yöli, ijroçi (vaqt, qidiriş), buzilgan fayllarga çidamlilik.
pub fn self_test_player() -> Result<usize, alloc::string::String> {
    use alloc::format;
    let mut n = 0;
    let small: &[u8] = include_bytes!("testdata/vp8-64x48.webm");
    let av: &[u8] = include_bytes!("testdata/vp8-vorbis-176x144.webm");
    // 1. Demultipleksor
    let w = mkv::parse(small).ok_or("vp8-64x48.webm: parse")?;
    let vt = w.tracks.iter().find(|t| t.kind == 1).ok_or("video yöli yöq")?;
    if vt.codec != "V_VP8" || vt.w != 64 || vt.h != 48 {
        return Err(format!("yöl: {} {}x{}", vt.codec, vt.w, vt.h));
    }
    let vf = w.frames.iter().filter(|f| f.track == vt.num).count();
    if vf != 15 {
        return Err(format!("kadrlar soni {} (kutilgan 15)", vf));
    }
    n += 2;
    let w2 = mkv::parse(av).ok_or("vp8-vorbis.webm: parse")?;
    let a = w2.tracks.iter().find(|t| t.kind == 2).ok_or("audio yöli yöq")?;
    if a.codec != "A_VORBIS" || a.channels != 1 || a.rate as u32 != 22050 {
        return Err(format!("audio yöl: {} {} {}", a.codec, a.channels, a.rate));
    }
    let (nv, na) = (w2.frames.iter().filter(|f| f.track != a.num).count(), w2.frames.iter().filter(|f| f.track == a.num).count());
    if nv != 24 || na != 88 {
        return Err(format!("paketlar: video {} audio {} (kutilgan 24/88)", nv, na));
    }
    if !(2000..=2100).contains(&w2.duration_ms) {
        return Err(format!("davomiylik {} ms", w2.duration_ms));
    }
    let hd = mkv::xiph_headers(&a.private).ok_or("Xiph sarlavhalar")?;
    if hd.len() != 3 || hd[0].get(1..7) != Some(b"vorbis") {
        return Err("Vorbis sarlavhalari noto'g'ri".into());
    }
    n += 4;
    // 2. VP8: barça kadrlar libvpx etaloni bilan bit-aniq (I420 FNV-1a)
    for (name, data, frames, want) in [("vp8-64x48", small, 15usize, 0x18a1d3af79623f87u64), ("vp8-vorbis-176x144", av, 24, 0x782b6811cd7cfeeb)] {
        let wm = mkv::parse(data).ok_or("parse")?;
        let vn = wm.tracks.iter().find(|t| t.kind == 1).ok_or("yöl")?.num;
        let mut dec = vp8::Vp8::new();
        let mut h = 0xcbf29ce484222325u64;
        let mut shown = 0;
        for f in wm.frames.iter().filter(|f| f.track == vn) {
            match dec.decode(&data[f.off..f.off + f.len]) {
                Ok(true) => {
                    fnv(&mut h, &dec.yuv420());
                    shown += 1;
                }
                Ok(false) => {}
                Err(e) => return Err(format!("{}: VP8 dekod xatosi: {}", name, e)),
            }
        }
        if shown != frames || h != want {
            return Err(format!("{}: {} kadr, xeş {:#x} (kutilgan {} / {:#x})", name, shown, h, frames, want));
        }
        n += 1;
    }
    // 3. Ijroçi: Vorbis audio, vaqt böyiça kadrlar, qidiriş
    let mut p = Player::open(av.to_vec()).ok_or("Player::open")?;
    if p.w != 176 || p.h != 144 || p.frame.len() != 176 * 144 || p.codec != "VP8" {
        return Err(format!("ijroçi: {}x{} {}", p.w, p.h, p.frame.len()));
    }
    let clip = p.audio.as_ref().ok_or("Vorbis audio dekodlanmadi")?;
    let ns = clip.samples.len();
    if clip.rate != 22050 || clip.channels != 1 || !(42000..=46500).contains(&ns) {
        return Err(format!("audio: {} Hz, {} kanal, {} namuna (ffmpeg: 44544)", clip.rate, clip.channels, ns));
    }
    let peak = clip.samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    if peak < 1000 {
        return Err(format!("audio jim: çöqqi {}", peak));
    }
    n += 2;
    let f0 = p.frame.clone();
    p.update(1000);
    if p.shown_ms < 900 || p.shown_ms > 1000 || p.frame == f0 {
        return Err(format!("update(1000): shown {} ms", p.shown_ms));
    }
    let f1 = p.frame.clone();
    p.update(5000);
    if !p.at_end() {
        return Err("oxiriga yetmadi".into());
    }
    p.seek(1000);
    if p.frame != f1 {
        return Err("seek(1000) — kadr update(1000) bilan bir xil emas".into());
    }
    p.seek(0);
    if p.frame != f0 || p.at_end() {
        return Err("seek(0) — birinçi kadr qaytmadi".into());
    }
    n += 3;
    // 4. Buzilgan / qisqartirilgan fayllar — panika yöq
    for cut in [0usize, 20, 100, 400, av.len() / 2, av.len() - 7] {
        let _ = mkv::parse(&av[..cut]);
        let _ = Player::open(av[..cut].to_vec());
    }
    let mut bad = av.to_vec();
    for i in (300..bad.len()).step_by(97) {
        bad[i] ^= 0x5a;
    }
    let _ = Player::open(bad);
    if Player::open(b"RIFF\0\0\0\0WAVEfmt ".to_vec()).is_some() {
        return Err("WAV video deb qabul qilindi".into());
    }
    n += 2;
    Ok(n)
}
