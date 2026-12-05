// Matroska / WebM (EBML) demultipleksori: Segment → Info (TimecodeScale, Duration),
// Tracks (raqam, tur, kodek, CodecPrivate, ölçam, chastota), Cluster → SimpleBlock /
// BlockGroup (Xiph, EBML va belgilangan uzunlikli lacing). Nomaʼlum uzunlikli
// (jonli oqim) Segment / Cluster lar ham qöllanadi.

use alloc::string::String;
use alloc::vec::Vec;

/// EBML (MKV/WebM) mi? (0x1A45DFA3 sarlavha).
pub fn is_mkv(d: &[u8]) -> bool {
    d.len() >= 4 && d[0] == 0x1a && d[1] == 0x45 && d[2] == 0xdf && d[3] == 0xa3
}

/// WebM mi? (DocType = "webm").
pub fn is_webm(d: &[u8]) -> bool {
    is_mkv(d) && contains(&d[..d.len().min(256)], b"webm")
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || hay.len() < needle.len() {
        return false;
    }
    (0..=hay.len() - needle.len()).any(|i| &hay[i..i + needle.len()] == needle)
}

pub struct Track {
    pub num: u64,
    /// 1 — video, 2 — audio
    pub kind: u8,
    pub codec: String,
    pub private: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub rate: f64,
    pub channels: u8,
}

/// Bitta kadr / paket: (yöl, vaqt ms, kalit kadrmi, maʼlumot oralig'i).
#[derive(Clone, Copy)]
pub struct Frame {
    pub track: u64,
    pub ts_ms: i64,
    pub key: bool,
    pub off: usize,
    pub len: usize,
}

pub struct Webm {
    pub tracks: Vec<Track>,
    pub frames: Vec<Frame>,
    pub duration_ms: u64,
}

const UNKNOWN: u64 = u64::MAX;

/// EBML ID (marker biti bilan) va uzunlik.
fn vint(d: &[u8], p: &mut usize, keep_marker: bool) -> Option<u64> {
    let b = *d.get(*p)?;
    if b == 0 {
        return None;
    }
    let len = b.leading_zeros() as usize + 1;
    if len > 8 || *p + len > d.len() {
        return None;
    }
    let mut v = if keep_marker { b as u64 } else { (b as u64) & (0xff >> len) };
    let mut all_ones = v == (0xff >> len) as u64;
    for k in 1..len {
        let x = d[*p + k];
        all_ones &= x == 0xff;
        v = (v << 8) | x as u64;
    }
    *p += len;
    if !keep_marker && all_ones {
        return Some(UNKNOWN);
    }
    Some(v)
}

fn uint(d: &[u8]) -> u64 {
    d.iter().take(8).fold(0u64, |a, &b| (a << 8) | b as u64)
}

fn float(d: &[u8]) -> f64 {
    match d.len() {
        4 => f32::from_bits(uint(d) as u32) as f64,
        8 => f64::from_bits(uint(d)),
        _ => 0.0,
    }
}

/// Elementlar ketma-ketligi: (ID, maʼlumot boşi, oxiri).
fn children(d: &[u8], start: usize, end: usize) -> Vec<(u32, usize, usize)> {
    let mut v = Vec::new();
    let mut p = start;
    while p < end && v.len() < 100_000 {
        let Some(id) = vint(d, &mut p, true) else { break };
        let Some(sz) = vint(d, &mut p, false) else { break };
        let e = if sz == UNKNOWN { end } else { p.saturating_add(sz as usize).min(end) };
        v.push((id as u32, p, e));
        if sz == UNKNOWN {
            break; // çaqiruvçi özi davom ettiradi
        }
        p = e;
    }
    v
}

const SEGMENT: u32 = 0x1853_8067;
const INFO: u32 = 0x1549_A966;
const TRACKS: u32 = 0x1654_AE6B;
const CLUSTER: u32 = 0x1F43_B675;

pub fn parse(d: &[u8]) -> Option<Webm> {
    if !is_mkv(d) {
        return None;
    }
    let mut p = 0;
    vint(d, &mut p, true)?;
    let hs = vint(d, &mut p, false)?;
    p = p.checked_add(hs as usize)?;
    // Segment
    let mut seg = None;
    while p < d.len() {
        let mut q = p;
        let id = vint(d, &mut q, true)? as u32;
        let sz = vint(d, &mut q, false)?;
        let e = if sz == UNKNOWN { d.len() } else { q.saturating_add(sz as usize).min(d.len()) };
        if id == SEGMENT {
            seg = Some((q, e));
            break;
        }
        p = e;
    }
    let (ss, se) = seg?;
    let mut w = Webm { tracks: Vec::new(), frames: Vec::new(), duration_ms: 0 };
    let mut scale = 1_000_000u64; // ns
    let mut dur = 0.0f64;
    let mut p = ss;
    while p < se {
        let mut q = p;
        let Some(id) = vint(d, &mut q, true) else { break };
        let Some(sz) = vint(d, &mut q, false) else { break };
        let id = id as u32;
        // nomaʼlum uzunlikli Cluster: keyingi Cluster / yuqori daraja elementigaça
        let e = if sz == UNKNOWN { find_level1(d, q, se) } else { q.saturating_add(sz as usize).min(se) };
        match id {
            INFO => {
                for (cid, a, b) in children(d, q, e) {
                    match cid {
                        0x2A_D7B1 => scale = uint(&d[a..b]).max(1),
                        0x4489 => dur = float(&d[a..b]),
                        _ => {}
                    }
                }
            }
            TRACKS => {
                for (cid, a, b) in children(d, q, e) {
                    if cid != 0xAE {
                        continue;
                    }
                    let mut t = Track { num: 0, kind: 0, codec: String::new(), private: Vec::new(), w: 0, h: 0, rate: 8000.0, channels: 1 };
                    for (k, x, y) in children(d, a, b) {
                        let v = &d[x..y];
                        match k {
                            0xD7 => t.num = uint(v),
                            0x83 => t.kind = uint(v) as u8,
                            0x86 => t.codec = String::from_utf8_lossy(v).into_owned(),
                            0x63A2 => t.private = v.to_vec(),
                            0xE0 => {
                                for (m, i, j) in children(d, x, y) {
                                    match m {
                                        0xB0 => t.w = uint(&d[i..j]) as u32,
                                        0xBA => t.h = uint(&d[i..j]) as u32,
                                        _ => {}
                                    }
                                }
                            }
                            0xE1 => {
                                for (m, i, j) in children(d, x, y) {
                                    match m {
                                        0xB5 => t.rate = float(&d[i..j]),
                                        0x9F => t.channels = uint(&d[i..j]) as u8,
                                        _ => {}
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    w.tracks.push(t);
                }
            }
            CLUSTER => {
                let mut ctc = 0i64;
                for (cid, a, b) in children(d, q, e) {
                    match cid {
                        0xE7 => ctc = uint(&d[a..b]) as i64,
                        0xA3 => block(d, a, b, ctc, scale, true, &mut w.frames),
                        0xA0 => {
                            for (k, x, y) in children(d, a, b) {
                                if k == 0xA1 {
                                    block(d, x, y, ctc, scale, false, &mut w.frames);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        if e <= p {
            break;
        }
        p = e;
    }
    w.duration_ms = (dur * scale as f64 / 1_000_000.0) as u64;
    if w.duration_ms == 0 {
        w.duration_ms = w.frames.iter().map(|f| f.ts_ms.max(0) as u64).max().unwrap_or(0);
    }
    Some(w)
}

/// Nomaʼlum uzunlikli element oxiri: keyingi 1-daraja elementi (Cluster, Cues, Tags…).
fn find_level1(d: &[u8], from: usize, end: usize) -> usize {
    let ids: [[u8; 4]; 5] = [[0x1F, 0x43, 0xB6, 0x75], [0x1C, 0x53, 0xBB, 0x6B], [0x12, 0x54, 0xC3, 0x67], [0x16, 0x54, 0xAE, 0x6B], [0x11, 0x4D, 0x9B, 0x74]];
    let mut p = from;
    while p + 4 <= end {
        if ids.iter().any(|id| d[p..p + 4] == *id) {
            return p;
        }
        p += 1;
    }
    end
}

/// Block / SimpleBlock: yöl raqami, nisbiy vaqt, bayroqlar, lacing.
fn block(d: &[u8], a: usize, b: usize, ctc: i64, scale: u64, simple: bool, out: &mut Vec<Frame>) {
    let mut p = a;
    let Some(track) = vint(d, &mut p, false) else { return };
    if p + 3 > b {
        return;
    }
    let rel = i16::from_be_bytes([d[p], d[p + 1]]) as i64;
    let flags = d[p + 2];
    p += 3;
    let ts_ms = ((ctc + rel) as i128 * scale as i128 / 1_000_000) as i64;
    let key = simple && flags & 0x80 != 0 || !simple;
    let lacing = (flags >> 1) & 3;
    if lacing == 0 {
        out.push(Frame { track, ts_ms, key, off: p, len: b - p });
        return;
    }
    let Some(&n) = d.get(p) else { return };
    p += 1;
    let n = n as usize + 1;
    let mut sizes: Vec<usize> = Vec::with_capacity(n);
    match lacing {
        1 => {
            // Xiph
            for _ in 0..n - 1 {
                let mut s = 0usize;
                loop {
                    let Some(&x) = d.get(p) else { return };
                    p += 1;
                    s += x as usize;
                    if x != 255 {
                        break;
                    }
                }
                sizes.push(s);
            }
        }
        3 => {
            // EBML: birinçisi vint, keyingilari belgili farq
            let Some(first) = vint(d, &mut p, false) else { return };
            sizes.push(first as usize);
            let mut prev = first as i64;
            for _ in 1..n - 1 {
                let s0 = p;
                let Some(raw) = vint(d, &mut p, false) else { return };
                let len = p - s0;
                let bias = (1i64 << (7 * len - 1)) - 1;
                prev += raw as i64 - bias;
                if prev < 0 {
                    return;
                }
                sizes.push(prev as usize);
            }
        }
        _ => {
            // belgilangan uzunlik
            let each = (b.saturating_sub(p)) / n;
            for _ in 0..n - 1 {
                sizes.push(each);
            }
        }
    }
    let used: usize = sizes.iter().sum();
    if p + used > b {
        return;
    }
    sizes.push(b - p - used);
    for s in sizes {
        out.push(Frame { track, ts_ms, key, off: p, len: s });
        p += s;
    }
}

/// Xiph bilan bog'langan kodek sarlavhalari (Vorbis CodecPrivate) → paketlar.
pub fn xiph_headers(p: &[u8]) -> Option<Vec<Vec<u8>>> {
    let n = *p.first()? as usize + 1;
    let mut i = 1;
    let mut sizes = Vec::new();
    for _ in 0..n - 1 {
        let mut s = 0usize;
        loop {
            let x = *p.get(i)?;
            i += 1;
            s += x as usize;
            if x != 255 {
                break;
            }
        }
        sizes.push(s);
    }
    let mut out = Vec::new();
    for s in sizes {
        out.push(p.get(i..i + s)?.to_vec());
        i += s;
    }
    out.push(p.get(i..)?.to_vec());
    Some(out)
}
