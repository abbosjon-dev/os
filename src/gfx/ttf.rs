//! TrueType (glyf konturli) shriftlar: @font-face uçun yuklaş, rasterlaş va çiziş.
//!
//! Qöllanadi: sfnt (TrueType, `glyf` konturlari), WOFF 1.0 (zlib bilan siqilgan jadvallar),
//! cmap 4 va 12 formatlari, oddiy va tarkibiy (composite) glifler, hmtx kengliklari.
//! Rasterlaş — qamrov yig'indisi (signed area accumulation) usuli: kvadratik Bezye
//! egriliklari kesmalarga bölinadi, har kesma pikselga tuşgan maydonini qöşadi,
//! keyin qator böyiça yig'indi olinadi — natija silliq (anti-aliased) alfa niqob.

use super::{blend, Color, Fb, FB};
use crate::sync::SpinLock;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

fn rd16(d: &[u8], o: usize) -> u16 {
    if o + 2 <= d.len() { u16::from_be_bytes([d[o], d[o + 1]]) } else { 0 }
}
fn rdi16(d: &[u8], o: usize) -> i16 {
    rd16(d, o) as i16
}
fn rd32(d: &[u8], o: usize) -> u32 {
    if o + 4 <= d.len() { u32::from_be_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) } else { 0 }
}

fn floorf(x: f32) -> f32 {
    let i = x as i32 as f32;
    if i > x { i - 1.0 } else { i }
}
fn ceilf(x: f32) -> f32 {
    let i = x as i32 as f32;
    if i < x { i + 1.0 } else { i }
}
fn absf(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

/// Yuklangan shrift.
pub struct Ttf {
    data: Vec<u8>,
    glyf: usize,
    glyf_len: usize,
    loca: usize,
    long_loca: bool,
    pub upem: u16,
    ng: u16,
    nhm: u16,
    hmtx: usize,
    cmap: usize, // tanlangan cmap jadvali boşi (format 4 yoki 12); 0 — yöq
    pub asc: i16,
    pub desc: i16,
    /// OpenType CFF (OTTO) konturlari
    cff: Option<super::cff::Cff>,
}

/// WOFF 1.0 → sfnt: jadvallar zlib dan oçilib, oddiy jadval katalogi bilan qayta yig'iladi.
pub fn woff_to_sfnt(w: &[u8]) -> Option<Vec<u8>> {
    if w.len() < 44 || &w[0..4] != b"wOFF" {
        return None;
    }
    let flavor = rd32(w, 4);
    let n = rd16(w, 12) as usize;
    if n == 0 || n > 64 || 44 + n * 20 > w.len() {
        return None;
    }
    let mut tabs: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for i in 0..n {
        let e = 44 + i * 20;
        let tag = [w[e], w[e + 1], w[e + 2], w[e + 3]];
        let (off, clen, olen) = (rd32(w, e + 4) as usize, rd32(w, e + 8) as usize, rd32(w, e + 12) as usize);
        if off + clen > w.len() || olen > 16 << 20 {
            return None;
        }
        let raw = &w[off..off + clen];
        let t = if clen < olen { crate::image::inflate::zlib(raw, olen)? } else { raw.to_vec() };
        if t.len() < olen {
            return None;
        }
        tabs.push((tag, t[..olen].to_vec()));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&flavor.to_be_bytes());
    out.extend_from_slice(&(n as u16).to_be_bytes());
    out.extend_from_slice(&[0u8; 6]);
    let mut off = 12 + n * 16;
    let mut body = Vec::new();
    for (tag, t) in &tabs {
        out.extend_from_slice(tag);
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&((off + body.len()) as u32).to_be_bytes());
        out.extend_from_slice(&(t.len() as u32).to_be_bytes());
        body.extend_from_slice(t);
        while body.len() % 4 != 0 {
            body.push(0);
        }
    }
    off += body.len();
    out.extend_from_slice(&body);
    debug_assert!(out.len() == off);
    Some(out)
}

impl Ttf {
    /// TrueType, OpenType CFF (OTTO), WOFF yoki WOFF2 baytlaridan.
    pub fn parse(bytes: &[u8]) -> Option<Ttf> {
        let data = if bytes.starts_with(b"wOFF") {
            woff_to_sfnt(bytes)?
        } else if bytes.starts_with(b"wOF2") {
            super::woff2::to_sfnt(bytes)?
        } else {
            bytes.to_vec()
        };
        let ver = rd32(&data, 0);
        if ver != 0x0001_0000 && ver != 0x7472_7565 && ver != 0x4F54_544F {
            return None;
        }
        let n = rd16(&data, 4) as usize;
        let find = |name: &[u8; 4]| -> Option<(usize, usize)> {
            (0..n).map(|i| 12 + i * 16).find(|&e| e + 16 <= data.len() && &data[e..e + 4] == name).map(|e| (rd32(&data, e + 8) as usize, rd32(&data, e + 12) as usize))
        };
        let (head, _) = find(b"head")?;
        let (hhea, _) = find(b"hhea")?;
        let (maxp, _) = find(b"maxp")?;
        let (hmtx, _) = find(b"hmtx")?;
        let cff = match find(b"CFF ") {
            Some((o, l)) if ver == 0x4F54_544F => Some(super::cff::Cff::parse(data.get(o..o + l)?)?),
            _ => None,
        };
        let (loca, _) = if cff.is_some() { (0, 0) } else { find(b"loca")? };
        let (glyf, glyf_len) = if cff.is_some() { (0, 0) } else { find(b"glyf")? };
        let (cm, _) = find(b"cmap")?;
        let upem = rd16(&data, head + 18);
        if !(16..=16384).contains(&upem) || glyf + glyf_len > data.len() {
            return None;
        }
        // cmap: (3,10) format 12 afzal, keyin (3,1) / (0,*) format 4
        let mut cmap = 0;
        let mut best = 0;
        for i in 0..rd16(&data, cm + 2) as usize {
            let e = cm + 4 + i * 8;
            let (pid, eid, off) = (rd16(&data, e), rd16(&data, e + 2), rd32(&data, e + 4) as usize);
            let fmt = rd16(&data, cm + off);
            let score = match (pid, eid, fmt) {
                (3, 10, 12) | (0, 4, 12) | (0, 6, 12) => 3,
                (3, 1, 4) | (0, _, 4) => 2,
                _ => 0,
            };
            if score > best {
                (best, cmap) = (score, cm + off);
            }
        }
        if cmap == 0 {
            return None;
        }
        Some(Ttf {
            glyf,
            glyf_len,
            loca,
            long_loca: rdi16(&data, head + 50) == 1,
            upem,
            ng: rd16(&data, maxp + 4),
            nhm: rd16(&data, hhea + 34).max(1),
            hmtx,
            cmap,
            asc: rdi16(&data, hhea + 4),
            desc: rdi16(&data, hhea + 6),
            cff,
            data,
        })
    }

    /// Belgi → glif raqami (0 — yöq).
    pub fn glyph_index(&self, c: u32) -> u16 {
        let d = &self.data;
        let t = self.cmap;
        match rd16(d, t) {
            4 => {
                if c > 0xffff {
                    return 0;
                }
                let seg = rd16(d, t + 6) as usize / 2;
                let (ends, starts, deltas, ros) = (t + 14, t + 16 + seg * 2, t + 16 + seg * 4, t + 16 + seg * 6);
                // ikkilik qidiruv: c <= end bölgan birinçi segment
                let (mut lo, mut hi) = (0usize, seg);
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    if (rd16(d, ends + mid * 2) as u32) < c { lo = mid + 1 } else { hi = mid }
                }
                if lo >= seg {
                    return 0;
                }
                let start = rd16(d, starts + lo * 2) as u32;
                if c < start {
                    return 0;
                }
                let delta = rd16(d, deltas + lo * 2);
                let ro = rd16(d, ros + lo * 2) as usize;
                if ro == 0 {
                    (c as u16).wrapping_add(delta)
                } else {
                    let g = rd16(d, ros + lo * 2 + ro + (c - start) as usize * 2);
                    if g == 0 { 0 } else { g.wrapping_add(delta) }
                }
            }
            12 => {
                let n = rd32(d, t + 12) as usize;
                let (mut lo, mut hi) = (0usize, n);
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    let e = t + 16 + mid * 12;
                    if rd32(d, e + 4) < c { lo = mid + 1 } else { hi = mid }
                }
                if lo >= n {
                    return 0;
                }
                let e = t + 16 + lo * 12;
                let (s, g) = (rd32(d, e), rd32(d, e + 8));
                if c < s { 0 } else { (g + c - s).min(0xffff) as u16 }
            }
            _ => 0,
        }
    }

    /// Glif kengligi (shrift birliklarida).
    pub fn advance(&self, g: u16) -> u16 {
        let i = (g.min(self.nhm - 1)) as usize;
        rd16(&self.data, self.hmtx + i * 4)
    }

    fn glyph_range(&self, g: u16) -> Option<(usize, usize)> {
        if g >= self.ng {
            return None;
        }
        let g = g as usize;
        let (a, b) = if self.long_loca {
            (rd32(&self.data, self.loca + g * 4) as usize, rd32(&self.data, self.loca + g * 4 + 4) as usize)
        } else {
            (rd16(&self.data, self.loca + g * 2) as usize * 2, rd16(&self.data, self.loca + g * 2 + 2) as usize * 2)
        };
        if b <= a || b > self.glyf_len {
            return None;
        }
        Some((self.glyf + a, self.glyf + b))
    }

    /// Glif konturlari (shrift birliklarida, matritsa [a, b, c, d, e, f] bilan): nuqta (x, y, egri çiziqdami).
    fn contours(&self, g: u16, m: [f32; 6], depth: u8, out: &mut Vec<Vec<(f32, f32, bool)>>) {
        if let Some(c) = &self.cff {
            if (g as usize) < c.glyph_count() {
                c.contours(g, out);
            }
            return;
        }
        let Some((s, e)) = self.glyph_range(g) else { return };
        let d = &self.data[..e];
        let nc = rdi16(d, s);
        let tf = |x: f32, y: f32| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
        if nc >= 0 {
            let nc = nc as usize;
            let mut p = s + 10;
            let mut ends = Vec::with_capacity(nc);
            for _ in 0..nc {
                ends.push(rd16(d, p) as usize);
                p += 2;
            }
            let np = ends.last().map_or(0, |&x| x + 1);
            if np == 0 || np > 4000 {
                return;
            }
            let il = rd16(d, p) as usize;
            p += 2 + il;
            let mut flags = Vec::with_capacity(np);
            while flags.len() < np && p < e {
                let f = d[p];
                p += 1;
                flags.push(f);
                if f & 8 != 0 && p < e {
                    let r = d[p];
                    p += 1;
                    for _ in 0..r {
                        if flags.len() < np {
                            flags.push(f);
                        }
                    }
                }
            }
            if flags.len() < np {
                return;
            }
            let mut xs = Vec::with_capacity(np);
            let mut v = 0i32;
            for &f in &flags {
                if f & 2 != 0 {
                    let dx = *d.get(p).unwrap_or(&0) as i32;
                    p += 1;
                    v += if f & 16 != 0 { dx } else { -dx };
                } else if f & 16 == 0 {
                    v += rdi16(d, p) as i32;
                    p += 2;
                }
                xs.push(v);
            }
            let mut ys = Vec::with_capacity(np);
            v = 0;
            for &f in &flags {
                if f & 4 != 0 {
                    let dy = *d.get(p).unwrap_or(&0) as i32;
                    p += 1;
                    v += if f & 32 != 0 { dy } else { -dy };
                } else if f & 32 == 0 {
                    v += rdi16(d, p) as i32;
                    p += 2;
                }
                ys.push(v);
            }
            let mut st = 0;
            for &en in &ends {
                if en < st || en >= np {
                    break;
                }
                let c: Vec<(f32, f32, bool)> = (st..=en).map(|k| {
                    let (x, y) = tf(xs[k] as f32, ys[k] as f32);
                    (x, y, flags[k] & 1 != 0)
                }).collect();
                out.push(c);
                st = en + 1;
            }
        } else if depth < 6 {
            // tarkibiy glif: qismlar öz matritsasi bilan
            let mut p = s + 10;
            loop {
                let fl = rd16(d, p);
                let gi = rd16(d, p + 2);
                p += 4;
                let (a1, a2) = if fl & 1 != 0 {
                    p += 4;
                    (rdi16(d, p - 4) as f32, rdi16(d, p - 2) as f32)
                } else {
                    p += 2;
                    (d.get(p - 2).map_or(0, |&b| b as i8) as f32, d.get(p - 1).map_or(0, |&b| b as i8) as f32)
                };
                let f2 = |o: usize| rdi16(d, o) as f32 / 16384.0;
                let mut cm = [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0];
                if fl & 8 != 0 {
                    cm[0] = f2(p);
                    cm[3] = cm[0];
                    p += 2;
                } else if fl & 0x40 != 0 {
                    (cm[0], cm[3]) = (f2(p), f2(p + 2));
                    p += 4;
                } else if fl & 0x80 != 0 {
                    (cm[0], cm[1], cm[2], cm[3]) = (f2(p), f2(p + 2), f2(p + 4), f2(p + 6));
                    p += 8;
                }
                if fl & 2 != 0 {
                    (cm[4], cm[5]) = (a1, a2);
                }
                // natija = m · cm
                let mm = [
                    m[0] * cm[0] + m[2] * cm[1],
                    m[1] * cm[0] + m[3] * cm[1],
                    m[0] * cm[2] + m[2] * cm[3],
                    m[1] * cm[2] + m[3] * cm[3],
                    m[0] * cm[4] + m[2] * cm[5] + m[4],
                    m[1] * cm[4] + m[3] * cm[5] + m[5],
                ];
                self.contours(gi, mm, depth + 1, out);
                if fl & 0x20 == 0 || p >= e {
                    break;
                }
            }
        }
    }

    /// Glifni `px` ölçamda rasterlaş: (eni, böyi, x siljişi, yuqori çet — tayanç çiziqdan, alfa niqob).
    pub fn glyph_count(&self) -> u16 {
        self.ng
    }

    pub fn raster(&self, g: u16, px: f32) -> Option<GlyphBmp> {
        let mut cs = Vec::new();
        self.contours(g, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0, &mut cs);
        let s = px / self.upem as f32;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for c in &cs {
            for &(x, y, _) in c {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
        let adv = (self.advance(g) as f32 * s * 64.0) as u32;
        if cs.is_empty() || x0 > x1 {
            return Some(GlyphBmp { w: 0, h: 0, xoff: 0, top: 0, adv64: adv, a: Vec::new() });
        }
        let (bx, by) = (floorf(x0 * s) - 1.0, ceilf(y1 * s) + 1.0);
        let w = (ceilf(x1 * s) - bx + 2.0) as usize;
        let h = (by - floorf(y0 * s) + 2.0) as usize;
        if w == 0 || h == 0 || w * h > 1 << 20 {
            return None;
        }
        let mut acc = alloc::vec![0.0f32; w * h + w + 4];
        let map = |x: f32, y: f32| (x * s - bx, by - y * s);
        for c in &cs {
            let n = c.len();
            if n < 2 {
                continue;
            }
            // boşlang'iç nuqta: birinçi egri bölmagan nuqta (yoki ikki egri nuqta örtasi)
            let st = c.iter().position(|p| p.2);
            let (sx, sy) = match st {
                Some(i) => (c[i].0, c[i].1),
                None => ((c[0].0 + c[n - 1].0) / 2.0, (c[0].1 + c[n - 1].1) / 2.0),
            };
            let order: Vec<usize> = match st {
                Some(i) => (1..=n).map(|k| (i + k) % n).collect(),
                None => (0..n).collect(),
            };
            let mut cur = (sx, sy);
            let mut ctrl: Option<(f32, f32)> = None;
            for k in order {
                let p = c[k];
                if p.2 {
                    match ctrl.take() {
                        Some(q) => quad(&mut acc, w, h, map(cur.0, cur.1), map(q.0, q.1), map(p.0, p.1)),
                        None => line(&mut acc, w, h, map(cur.0, cur.1), map(p.0, p.1)),
                    }
                    cur = (p.0, p.1);
                } else {
                    if let Some(q) = ctrl {
                        let mid = ((q.0 + p.0) / 2.0, (q.1 + p.1) / 2.0);
                        quad(&mut acc, w, h, map(cur.0, cur.1), map(q.0, q.1), map(mid.0, mid.1));
                        cur = mid;
                    }
                    ctrl = Some((p.0, p.1));
                }
            }
            // kontur yopiladi
            match ctrl {
                Some(q) => quad(&mut acc, w, h, map(cur.0, cur.1), map(q.0, q.1), map(sx, sy)),
                None if cur != (sx, sy) => line(&mut acc, w, h, map(cur.0, cur.1), map(sx, sy)),
                None => {}
            }
        }
        let mut a = Vec::with_capacity(w * h);
        let mut sum = 0.0f32;
        for v in acc.iter().take(w * h) {
            sum += *v;
            let c = absf(sum).min(1.0);
            a.push((c * 255.0 + 0.5) as u8);
        }
        Some(GlyphBmp { w, h, xoff: bx as i32, top: by as i32, adv64: adv, a })
    }
}

/// Rasterlangan glif: niqob (w×h), çap siljiş, tayanç çiziqdan yuqori çet, kenglik (1/64 px).
#[derive(Clone)]
pub struct GlyphBmp {
    pub w: usize,
    pub h: usize,
    pub xoff: i32,
    pub top: i32,
    pub adv64: u32,
    pub a: Vec<u8>,
}

/// Kvadratik Bezye egri çizig'i — kesmalarga bölib.
fn quad(acc: &mut [f32], w: usize, h: usize, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) {
    let dd = absf(p0.0 - 2.0 * p1.0 + p2.0) + absf(p0.1 - 2.0 * p1.1 + p2.1);
    let n = (1 + (dd * 3.0) as usize).min(32);
    let mut prev = p0;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        let p = (mt * mt * p0.0 + 2.0 * mt * t * p1.0 + t * t * p2.0, mt * mt * p0.1 + 2.0 * mt * t * p1.1 + t * t * p2.1);
        line(acc, w, h, prev, p);
        prev = p;
    }
}

/// Kesma: har qatordagi pikselga tuşgan (belgili) maydon qöşiladi.
fn line(acc: &mut [f32], w: usize, h: usize, p0: (f32, f32), p1: (f32, f32)) {
    if p0.1 == p1.1 {
        return;
    }
    let (dir, p0, p1) = if p0.1 < p1.1 { (1.0f32, p0, p1) } else { (-1.0f32, p1, p0) };
    let dxdy = (p1.0 - p0.0) / (p1.1 - p0.1);
    let mut x = p0.0;
    let ys = if p0.1 < 0.0 {
        x -= p0.1 * dxdy;
        0usize
    } else {
        p0.1 as usize
    };
    let ye = (ceilf(p1.1) as usize).min(h);
    let wl = w as i32;
    let idx = |ls: usize, xi: i32| ls + xi.clamp(0, wl) as usize;
    for y in ys..ye {
        let ls = y * w;
        let dy = (y as f32 + 1.0).min(p1.1) - (y as f32).max(p0.1);
        let xn = x + dxdy * dy;
        let d = dy * dir;
        let (xa, xb) = if x < xn { (x, xn) } else { (xn, x) };
        let xaf = floorf(xa);
        let xai = xaf as i32;
        let xbc = ceilf(xb);
        let xbi = xbc as i32;
        if xbi <= xai + 1 {
            let xmf = 0.5 * (x + xn) - xaf;
            acc[idx(ls, xai)] += d - d * xmf;
            acc[idx(ls, xai + 1)] += d * xmf;
        } else {
            let s = 1.0 / (xb - xa);
            let x0f = xa - xaf;
            let a0 = 0.5 * s * (1.0 - x0f) * (1.0 - x0f);
            let x1f = xb - xbc + 1.0;
            let am = 0.5 * s * x1f * x1f;
            acc[idx(ls, xai)] += d * a0;
            if xbi == xai + 2 {
                acc[idx(ls, xai + 1)] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - x0f);
                acc[idx(ls, xai + 1)] += d * (a1 - a0);
                for xi in xai + 2..xbi - 1 {
                    acc[idx(ls, xi)] += d * s;
                }
                let a2 = a1 + (xbi - xai - 3) as f32 * s;
                acc[idx(ls, xbi - 1)] += d * (1.0 - a2 - am);
            }
            acc[idx(ls, xbi)] += d * am;
        }
        x = xn;
    }
}

/// Röyxatdan ötgan shrift: oila nomi xeşi, qalin / kursivmi, glif keşi ((belgi, px) → niqob).
struct Entry {
    fam: u64,
    bold: bool,
    italic: bool,
    ttf: Ttf,
    cache: BTreeMap<(u32, u16), GlyphBmp>,
}

static FONTS: SpinLock<Vec<Entry>> = SpinLock::new(Vec::new());
const MAX_FONTS: usize = 24;

/// @font-face shriftini röyxatga oladi (oila, qalinlik, kursiv). Natija: muvaffaqiyatmi.
pub fn register(fam: u64, bold: bool, italic: bool, bytes: &[u8]) -> bool {
    let Some(ttf) = Ttf::parse(bytes) else { return false };
    let mut f = FONTS.lock();
    f.retain(|e| !(e.fam == fam && e.bold == bold && e.italic == italic));
    if f.len() >= MAX_FONTS {
        f.remove(0);
    }
    f.push(Entry { fam, bold, italic, ttf, cache: BTreeMap::new() });
    true
}

/// Oila uçun shrift raqami (1 dan; 0 — yöq) va u aynan qalin yuzmi.
pub fn find(fam: u64, bold: bool, italic: bool) -> (u16, bool) {
    if fam == 0 {
        return (0, false);
    }
    let f = FONTS.lock();
    let mut best: Option<(usize, u8)> = None;
    for (i, e) in f.iter().enumerate().filter(|(_, e)| e.fam == fam) {
        let sc = (e.bold == bold) as u8 * 2 + (e.italic == italic) as u8;
        if best.is_none_or(|b| sc > b.1) {
            best = Some((i, sc));
        }
    }
    match best {
        Some((i, _)) => (i as u16 + 1, f[i].bold && bold),
        None => (0, false),
    }
}

/// Röyxatdagi shriftlar soni.
pub fn count() -> usize {
    FONTS.lock().len()
}

/// Shriftda belgi yöq (bo'şliqlar bundan mustasno) — tizim shriftiga qaytiladi.
fn missing(e: &Entry, ch: char) -> bool {
    !ch.is_whitespace() && (ch as u32) > 0x7f && e.ttf.glyph_index(ch as u32) == 0
}

fn with_glyph<R>(e: &mut Entry, ch: char, px: usize, f: impl FnOnce(&GlyphBmp) -> R) -> Option<R> {
    let key = (ch as u32, px.min(400) as u16);
    if !e.cache.contains_key(&key) {
        if e.cache.len() > 3000 {
            e.cache.clear();
        }
        let mut g = e.ttf.glyph_index(ch as u32);
        if g == 0 {
            // yöq belgi: bo'şliqlar — bo'şliq, boşqasi — "?"
            g = e.ttf.glyph_index(if ch.is_whitespace() { ' ' as u32 } else { '?' as u32 });
        }
        let b = e.ttf.raster(g, px as f32)?;
        e.cache.insert(key, b);
    }
    e.cache.get(&key).map(f)
}

/// Matn eni (px).
pub fn text_width(id: u16, s: &str, px: usize) -> usize {
    let mut f = FONTS.lock();
    let Some(e) = f.get_mut((id as usize).wrapping_sub(1)) else { return 0 };
    let mut w = 0u32;
    for ch in s.chars().filter(|&c| c != '\n') {
        if missing(e, ch) {
            w += (super::text_width(ch.encode_utf8(&mut [0; 4]), px) * 64) as u32;
            continue;
        }
        w += with_glyph(e, ch, px, |g| g.adv64).unwrap_or(0);
    }
    w.div_ceil(64) as usize
}

/// Qator yuqorisidan tayanç çiziqqaça masofa (px) — standart atlas bilan bir xil tayanç çiziq
/// (aralaş shriftli qatorda harflar bir çiziqda turadi).
pub fn ascent(_id: u16, px: usize) -> usize {
    let fc = super::face(super::Font::Ui);
    fc.ascent as usize * px / fc.base as usize
}

/// Matnni `fb` ga çizadi; `top` — qator yuqori çeti. Natija: oxirgi x.
pub(super) fn draw_on(fb: &Fb, id: u16, x: usize, top: usize, s: &str, c: Color, px: usize) -> usize {
    let asc = ascent(id, px) as i32;
    let mut f = FONTS.lock();
    let Some(e) = f.get_mut((id as usize).wrapping_sub(1)) else { return x };
    let mut pen = (x as u32) * 64;
    let base = top as i32 + asc;
    for ch in s.chars().filter(|&c| c != '\n') {
        let gx = (pen / 64) as i32;
        if missing(e, ch) {
            // shriftda yöq belgi (masalan, Ş, Ğ) — tizim shriftidan
            let fc = super::face(super::Font::Ui);
            let gl = &fc.glyphs[super::glyph_index(ch)];
            pen += (super::draw_glyph(fb, gx.max(0) as usize, top, gl, fc, px, c) * 64) as u32;
            continue;
        }
        let adv = with_glyph(e, ch, px, |g| {
            for yy in 0..g.h {
                let sy = base - g.top + yy as i32;
                if sy < 0 {
                    continue;
                }
                for xx in 0..g.w {
                    let a = g.a[yy * g.w + xx] as u32;
                    let sx = gx + g.xoff + xx as i32;
                    if a > 2 && sx >= 0 {
                        blend(fb, sx as usize, sy as usize, c, a);
                    }
                }
            }
            g.adv64
        })
        .unwrap_or(0);
        pen += adv;
    }
    pen.div_ceil(64) as usize
}

/// Ekranga matn çiziş (@font-face shrifti bilan).
pub fn draw(id: u16, x: usize, top: usize, s: &str, c: Color, px: usize) -> usize {
    let g = FB.lock();
    let Some(fb) = g.as_ref() else { return x };
    draw_on(fb, id, x, top, s, c, px)
}

fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| (h ^ x as u64).wrapping_mul(0x100_0000_01b3))
}

/// Brotli (RFC 7932 rasmiy sinov vektorlari), WOFF2 va OpenType CFF tekşiruvi.
pub fn self_test_formats() -> Result<usize, alloc::string::String> {
    use alloc::format;
    let mut n = 0;
    let vectors: &[(&str, &[u8], usize, u64)] = &[
        ("10x10y.compressed", include_bytes!("testdata/brotli/10x10y.compressed"), 20, 0xa3bf4914cd5ee457),
        ("64x.compressed", include_bytes!("testdata/brotli/64x.compressed"), 64, 0xcb00f1df2e627825),
        ("asyoulik.txt.compressed", include_bytes!("testdata/brotli/asyoulik.txt.compressed"), 125179, 0xa2fc547834afc050),
        ("backward65536.compressed", include_bytes!("testdata/brotli/backward65536.compressed"), 65792, 0xfb0730fde489f725),
        ("cp1251-utf16le.compressed", include_bytes!("testdata/brotli/cp1251-utf16le.compressed"), 1554, 0x36dd467e1aab400b),
        ("cp852-utf8.compressed", include_bytes!("testdata/brotli/cp852-utf8.compressed"), 706, 0xff1a027cb502bf6c),
        ("empty.compressed.16", include_bytes!("testdata/brotli/empty.compressed.16"), 0, 0xcbf29ce484222325),
        ("monkey.compressed", include_bytes!("testdata/brotli/monkey.compressed"), 843, 0x244171ecf2d7b46d),
        ("quickfox.compressed", include_bytes!("testdata/brotli/quickfox.compressed"), 43, 0xf3f9b7f5e7e47110),
        ("quickfox_repeated.compressed", include_bytes!("testdata/brotli/quickfox_repeated.compressed"), 176128, 0xd4a0509b616e5325),
        ("ukkonooa.compressed", include_bytes!("testdata/brotli/ukkonooa.compressed"), 119, 0x319cfd585a0caaf5),
        ("x.compressed", include_bytes!("testdata/brotli/x.compressed"), 1, 0xaf64154c86024d67),
        ("x.compressed.03", include_bytes!("testdata/brotli/x.compressed.03"), 1, 0xaf64154c86024d67),
        ("xyzzy.compressed", include_bytes!("testdata/brotli/xyzzy.compressed"), 5, 0x83393f114df672f5),
        ("zeros.compressed", include_bytes!("testdata/brotli/zeros.compressed"), 262144, 0x9c735bed0a722325),
    ];
    for &(name, c, len, h) in vectors {
        match super::brotli::decompress(c, 1 << 20) {
            Some(o) if o.len() == len && fnv(&o) == h => n += 1,
            Some(o) => return Err(format!("brotli {}: {} bayt (kutilgan {})", name, o.len(), len)),
            None => return Err(format!("brotli {}: oçilmadi", name)),
        }
    }
    // buzilgan oqimlar: panikasiz rad etiladi
    let uk = vectors.iter().find(|v| v.0.starts_with("ukko")).map(|v| v.1).unwrap_or(&[]);
    for cut in [1, 5, 20, 40, uk.len() - 1] {
        if super::brotli::decompress(&uk[..cut], 1 << 20).is_some_and(|o| o.len() == 119) {
            return Err(format!("brotli: kesilgan oqim ({} bayt) qabul qilindi", cut));
        }
    }
    let mut bad = uk.to_vec();
    bad[10] ^= 0x5a;
    let _ = super::brotli::decompress(&bad, 1 << 20);
    if super::brotli::decompress(vectors[0].1, 5).is_some() {
        return Err("brotli: hajm çegarasi işlamadi".into());
    }
    n += 1;
    // OpenType CFF: DejaVu TrueType dan yasalgan test shrifti bilan solishtirish
    let ttf = Ttf::parse(include_bytes!("fonts/dejavu-serif.ttf")).ok_or("TTF")?;
    let otf = Ttf::parse(include_bytes!("fonts/zamin-test-cff.otf")).ok_or("CFF shrift tahlil qilinmadi")?;
    if otf.cff.is_none() || otf.glyph_count() != 104 {
        return Err(format!("CFF: glifler soni {}", otf.glyph_count()));
    }
    for ch in "SaŞğ&@0Qx".chars() {
        let (a, b) = (ttf.glyph_index(ch as u32), otf.glyph_index(ch as u32));
        if b == 0 || ttf.advance(a) != otf.advance(b) {
            return Err(format!("CFF: '{}' cmap/hmtx", ch));
        }
        let (ga, gb) = (ttf.raster(a, 36.0).ok_or("TTF raster")?, otf.raster(b, 36.0).ok_or("CFF raster")?);
        if ga.w.abs_diff(gb.w) > 1 || ga.h.abs_diff(gb.h) > 1 || ga.top.abs_diff(gb.top) > 1 {
            return Err(format!("CFF: '{}' ölçami {}x{} (TTF {}x{})", ch, gb.w, gb.h, ga.w, ga.h));
        }
        let (mut diff, mut ink) = (0u64, 0u64);
        for y in 0..ga.h.min(gb.h) {
            for x in 0..ga.w.min(gb.w) {
                let (p, q) = (ga.a[y * ga.w + x] as i64, gb.a[y * gb.w + x] as i64);
                diff += (p - q).unsigned_abs();
                ink += p as u64;
            }
        }
        if ink == 0 || diff * 100 / ink > 6 {
            return Err(format!("CFF: '{}' rasteri TTF dan farqli ({}%)", ch, diff * 100 / ink.max(1)));
        }
        n += 1;
    }
    // WOFF2: Fraunces (Google Fonts, transformatsiyalangan glyf/loca, Brotli)
    let w2 = Ttf::parse(include_bytes!("fonts/fraunces-600.woff2")).ok_or("WOFF2 tahlil qilinmadi")?;
    let ga = w2.glyph_index('A' as u32);
    if w2.upem != 2000 || w2.glyph_count() != 245 || ga == 0 || w2.advance(ga) != 1473 {
        return Err(format!("WOFF2: upem {} glifler {} A→{}", w2.upem, w2.glyph_count(), ga));
    }
    let o = w2.raster(w2.glyph_index('o' as u32), 40.0).ok_or("WOFF2 o")?;
    let at = |x: usize, y: usize| o.a.get(y * o.w + x).copied().unwrap_or(0);
    if !(o.w > 15 && at(o.w / 2, o.h / 2) < 40 && (0..o.w).any(|x| at(x, o.h / 2) > 200)) {
        return Err("WOFF2: 'o' rasteri".into());
    }
    let mut ok_glyphs = 0;
    for g in 0..w2.glyph_count() {
        if w2.raster(g, 16.0).is_some() {
            ok_glyphs += 1;
        }
    }
    if ok_glyphs != 245 {
        return Err(format!("WOFF2: {} glif rasterlandi", ok_glyphs));
    }
    n += 1;
    if super::woff2::to_sfnt(b"wOF2\0\0\0\0").is_some() || Ttf::parse(b"OTTO\0\0\0\0").is_some() {
        return Err("noto'g'ri WOFF2 / OTTO qabul qilindi".into());
    }
    // buzilgan WOFF2 — panikasiz
    let mut b = include_bytes!("fonts/fraunces-600.woff2").to_vec();
    for k in (60..b.len()).step_by(997) {
        b[k] ^= 0x33;
    }
    let _ = Ttf::parse(&b);
    if !register(0x5a17_0001, false, false, include_bytes!("fonts/zamin-test-cff.otf")) || !register(0x5a17_0002, true, false, include_bytes!("fonts/fraunces-600.woff2")) {
        return Err("@font-face röyxati: OTF/WOFF2".into());
    }
    n += 1;
    // shriftda yöq belgilar (Fraunces qism-töplamida Ş, Ğ yöq) — tizim shriftidan, "?" emas
    let (id, _) = find(0x5a17_0002, true, false);
    let fr = Ttf::parse(include_bytes!("fonts/fraunces-600.woff2")).ok_or("Fraunces")?;
    if fr.glyph_index('Ş' as u32) != 0 || fr.glyph_index('A' as u32) == 0 {
        return Err("Fraunces qism-töplami kutilganday emas".into());
    }
    for ch in ["Ş", "Ğ", "ş"] {
        let (w, sys, q) = (text_width(id, ch, 30), super::text_width(ch, 30), text_width(id, "?", 30));
        if w != sys || w == q && sys != q {
            return Err(format!("zaxira shrift: {} eni {} (tizim {}, ? {})", ch, w, sys, q));
        }
    }
    let mix = text_width(id, "AŞA", 30);
    if mix != text_width(id, "AA", 30) + super::text_width("Ş", 30) {
        return Err(format!("aralaş qator eni {}", mix));
    }
    n += 1;
    Ok(n)
}
