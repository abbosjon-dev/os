//! WOFF2 → sfnt (W3C WOFF 2.0): Brotli bilan siqilgan jadvallar, transformatsiyalangan
//! `glyf`/`loca` (alohida oqimlar: konturlar soni, nuqtalar, bayroqlar, uçlik koordinatalar,
//! tarkibiy glifler, bbox, instruksiyalar) va `hmtx` (lsb lar glif xMin idan tiklanadi).

use alloc::vec::Vec;

const TAGS: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm", b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT",
    b"EBLC", b"gasp", b"hdmx", b"kern", b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC", b"JSTF", b"MATH",
    b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar", b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar",
    b"gvar", b"hsty", b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat", b"Gloc", b"Feat", b"Sill",
];

fn rd16(d: &[u8], o: usize) -> u16 {
    if o + 2 <= d.len() { u16::from_be_bytes([d[o], d[o + 1]]) } else { 0 }
}
fn rd32(d: &[u8], o: usize) -> u32 {
    if o + 4 <= d.len() { u32::from_be_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) } else { 0 }
}

/// Ketma-ket öquvçi.
struct Rd<'a> {
    d: &'a [u8],
    p: usize,
}

impl Rd<'_> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.d.get(self.p)?;
        self.p += 1;
        Some(v)
    }
    fn u16(&mut self) -> Option<u16> {
        Some(((self.u8()? as u16) << 8) | self.u8()? as u16)
    }
    fn i16(&mut self) -> Option<i16> {
        Some(self.u16()? as i16)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(((self.u16()? as u32) << 16) | self.u16()? as u32)
    }
    fn bytes(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.d.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }
    fn base128(&mut self) -> Option<u32> {
        let mut v = 0u32;
        for i in 0..5 {
            let b = self.u8()?;
            if i == 0 && b == 0x80 {
                return None;
            }
            if v & 0xFE00_0000 != 0 {
                return None;
            }
            v = (v << 7) | (b & 0x7f) as u32;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    fn u255(&mut self) -> Option<u16> {
        match self.u8()? {
            253 => self.u16(),
            255 => Some(253 + self.u8()? as u16),
            254 => Some(506 + self.u8()? as u16),
            c => Some(c as u16),
        }
    }
}

/// WOFF2 baytlarini oddiy sfnt (TrueType / OpenType) ga aylantiradi.
pub fn to_sfnt(w: &[u8]) -> Option<Vec<u8>> {
    if w.len() < 48 || &w[0..4] != b"wOF2" {
        return None;
    }
    let flavor = rd32(w, 4);
    if flavor == 0x7474_6366 {
        return None; // ttcf to'plami — qöllanmaydi
    }
    let n = rd16(w, 12) as usize;
    let total_comp = rd32(w, 20) as usize;
    if n == 0 || n > 128 {
        return None;
    }
    let mut r = Rd { d: w, p: 48 };
    // (teg, asl uzunlik, oqimdagi uzunlik, transformatsiyalanganmi)
    let mut dir: Vec<([u8; 4], usize, usize, bool)> = Vec::with_capacity(n);
    for _ in 0..n {
        let f = r.u8()?;
        let tag = if f & 63 == 63 { r.bytes(4)?.try_into().ok()? } else { *TAGS[(f & 63) as usize] };
        let ver = f >> 6;
        let orig = r.base128()? as usize;
        let transformed = if &tag == b"glyf" || &tag == b"loca" { ver == 0 } else { ver != 0 };
        let len = if transformed { r.base128()? as usize } else { orig };
        if orig > 32 << 20 || len > 32 << 20 {
            return None;
        }
        dir.push((tag, orig, len, transformed));
    }
    let comp = w.get(r.p..r.p.checked_add(total_comp)?)?;
    let total: usize = dir.iter().map(|t| t.2).sum();
    let data = super::brotli::decompress(comp, total + 16)?;
    if data.len() < total {
        return None;
    }
    // jadvallar
    let mut tabs: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(n);
    let mut off = 0;
    let mut glyf_src: Option<(usize, usize)> = None;
    let mut hmtx_src: Option<(usize, usize)> = None;
    for &(tag, orig, len, tr) in &dir {
        let s = &data[off..off + len];
        if tr && &tag == b"glyf" {
            glyf_src = Some((off, len));
            tabs.push((tag, Vec::new()));
        } else if tr && &tag == b"loca" {
            tabs.push((tag, Vec::new()));
        } else if tr && &tag == b"hmtx" {
            hmtx_src = Some((off, len));
            tabs.push((tag, Vec::new()));
        } else if tr {
            return None; // nomaʼlum transformatsiya
        } else {
            tabs.push((tag, s[..orig.min(len)].to_vec()));
        }
        off += len;
    }
    let find = |tabs: &Vec<([u8; 4], Vec<u8>)>, t: &[u8; 4]| tabs.iter().position(|(x, _)| x == t);
    let mut xmins: Vec<i16> = Vec::new();
    if let Some((o, l)) = glyf_src {
        let (glyf, loca, mins) = rebuild_glyf(&data[o..o + l])?;
        xmins = mins;
        let gi = find(&tabs, b"glyf")?;
        tabs[gi].1 = glyf;
        let li = find(&tabs, b"loca")?;
        tabs[li].1 = loca;
    }
    if let Some((o, l)) = hmtx_src {
        let hhea = &tabs[find(&tabs, b"hhea")?].1;
        let maxp = &tabs[find(&tabs, b"maxp")?].1;
        let nhm = rd16(hhea, 34) as usize;
        let ng = rd16(maxp, 4) as usize;
        let h = rebuild_hmtx(&data[o..o + l], nhm, ng, &xmins)?;
        let hi = find(&tabs, b"hmtx")?;
        tabs[hi].1 = h;
    }
    // sfnt: jadval katalogi teg böyiça tartiblangan
    tabs.sort_by(|a, b| a.0.cmp(&b.0));
    let nt = tabs.len();
    let mut out = Vec::new();
    out.extend_from_slice(&flavor.to_be_bytes());
    out.extend_from_slice(&(nt as u16).to_be_bytes());
    let mut es = 0u16;
    while (2u32 << es) <= nt as u32 {
        es += 1;
    }
    let sr = (1u16 << es) * 16;
    out.extend_from_slice(&sr.to_be_bytes());
    out.extend_from_slice(&es.to_be_bytes());
    out.extend_from_slice(&((nt as u16 * 16).saturating_sub(sr)).to_be_bytes());
    let mut pos = 12 + nt * 16;
    let mut body = Vec::new();
    for (tag, t) in &tabs {
        out.extend_from_slice(tag);
        let sum = t.chunks(4).fold(0u32, |a, c| {
            let mut b = [0u8; 4];
            b[..c.len()].copy_from_slice(c);
            a.wrapping_add(u32::from_be_bytes(b))
        });
        out.extend_from_slice(&sum.to_be_bytes());
        out.extend_from_slice(&(pos as u32).to_be_bytes());
        out.extend_from_slice(&(t.len() as u32).to_be_bytes());
        body.extend_from_slice(t);
        while body.len() % 4 != 0 {
            body.push(0);
        }
        pos = 12 + nt * 16 + body.len();
    }
    out.extend_from_slice(&body);
    Some(out)
}

/// Transformatsiyalangan glyf → (glyf, loca, har glif xMin).
fn rebuild_glyf(t: &[u8]) -> Option<(Vec<u8>, Vec<u8>, Vec<i16>)> {
    let mut h = Rd { d: t, p: 0 };
    h.u16()?; // reserved
    let opt = h.u16()?;
    let ng = h.u16()? as usize;
    let index_fmt = h.u16()?;
    let mut sizes = [0usize; 7];
    for s in sizes.iter_mut() {
        *s = h.u32()? as usize;
    }
    let mut p = h.p;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = t.get(p..p.checked_add(n)?)?;
        p += n;
        Some(s)
    };
    let s_nc = take(sizes[0])?;
    let s_np = take(sizes[1])?;
    let s_fl = take(sizes[2])?;
    let s_gl = take(sizes[3])?;
    let s_cp = take(sizes[4])?;
    let s_bb = take(sizes[5])?;
    let s_in = take(sizes[6])?;
    let _overlap = if opt & 1 != 0 { take(ng.div_ceil(8)) } else { None };
    let mut nc = Rd { d: s_nc, p: 0 };
    let mut np = Rd { d: s_np, p: 0 };
    let mut fl = Rd { d: s_fl, p: 0 };
    let mut gl = Rd { d: s_gl, p: 0 };
    let mut cp = Rd { d: s_cp, p: 0 };
    let bm_len = 4 * ng.div_ceil(32);
    let bbox_bm = s_bb.get(..bm_len)?;
    let mut bb = Rd { d: s_bb, p: bm_len };
    let mut ins = Rd { d: s_in, p: 0 };
    let mut glyf: Vec<u8> = Vec::new();
    let mut loca: Vec<u32> = Vec::with_capacity(ng + 1);
    let mut xmins = alloc::vec![0i16; ng];
    let push16 = |v: &mut Vec<u8>, x: i16| v.extend_from_slice(&x.to_be_bytes());
    for g in 0..ng {
        loca.push(glyf.len() as u32);
        let has_bbox = bbox_bm[g >> 3] & (0x80 >> (g & 7)) != 0;
        let n_cont = nc.i16()?;
        if n_cont == 0 {
            if has_bbox {
                return None;
            }
            continue;
        }
        if n_cont > 0 {
            let mut ends: Vec<u16> = Vec::with_capacity(n_cont as usize);
            let mut total = 0usize;
            for _ in 0..n_cont {
                total += np.u255()? as usize;
                if total == 0 || total > 0xffff {
                    return None;
                }
                ends.push((total - 1) as u16);
            }
            let mut pts: Vec<(i32, i32, bool)> = Vec::with_capacity(total);
            let (mut x, mut y) = (0i32, 0i32);
            for _ in 0..total {
                let f = fl.u8()?;
                let on = f >> 7 == 0;
                let f = f & 0x7f;
                let ws = |fl: u8, v: i32| if fl & 1 != 0 { v } else { -v };
                let (dx, dy) = if f < 10 {
                    (0, ws(f, (((f & 14) as i32) << 7) + gl.u8()? as i32))
                } else if f < 20 {
                    (ws(f, ((((f - 10) & 14) as i32) << 7) + gl.u8()? as i32), 0)
                } else if f < 84 {
                    let b0 = (f - 20) as i32;
                    let b1 = gl.u8()? as i32;
                    (ws(f, 1 + (b0 & 0x30) + (b1 >> 4)), ws(f >> 1, 1 + ((b0 & 0x0c) << 2) + (b1 & 0x0f)))
                } else if f < 120 {
                    let b0 = (f - 84) as i32;
                    let (a, b) = (gl.u8()? as i32, gl.u8()? as i32);
                    (ws(f, 1 + ((b0 / 12) << 8) + a), ws(f >> 1, 1 + (((b0 % 12) >> 2) << 8) + b))
                } else if f < 124 {
                    let (a, b, c) = (gl.u8()? as i32, gl.u8()? as i32, gl.u8()? as i32);
                    (ws(f, (a << 4) + (b >> 4)), ws(f >> 1, ((b & 0x0f) << 8) + c))
                } else {
                    let (a, b, c, d) = (gl.u8()? as i32, gl.u8()? as i32, gl.u8()? as i32, gl.u8()? as i32);
                    (ws(f, (a << 8) + b), ws(f >> 1, (c << 8) + d))
                };
                x += dx;
                y += dy;
                pts.push((x, y, on));
            }
            let ilen = gl.u255()? as usize;
            let instr = ins.bytes(ilen)?;
            let (bx0, by0, bx1, by1) = if has_bbox {
                (bb.i16()?, bb.i16()?, bb.i16()?, bb.i16()?)
            } else {
                let mut b = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
                for &(x, y, _) in &pts {
                    b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
                }
                (b.0 as i16, b.1 as i16, b.2 as i16, b.3 as i16)
            };
            xmins[g] = bx0;
            push16(&mut glyf, n_cont);
            for v in [bx0, by0, bx1, by1] {
                push16(&mut glyf, v);
            }
            for e in &ends {
                glyf.extend_from_slice(&e.to_be_bytes());
            }
            glyf.extend_from_slice(&(ilen as u16).to_be_bytes());
            glyf.extend_from_slice(instr);
            // bayroqlar: faqat on-curve biti; koordinatalar — int16 deltalar
            for &(_, _, on) in &pts {
                glyf.push(on as u8);
            }
            let (mut px, mut py) = (0i32, 0i32);
            for &(x, _, _) in &pts {
                push16(&mut glyf, (x - px) as i16);
                px = x;
            }
            for &(_, y, _) in &pts {
                push16(&mut glyf, (y - py) as i16);
                py = y;
            }
        } else {
            // tarkibiy glif: bbox majburiy
            if !has_bbox {
                return None;
            }
            let b = [bb.i16()?, bb.i16()?, bb.i16()?, bb.i16()?];
            xmins[g] = b[0];
            push16(&mut glyf, -1);
            for v in b {
                push16(&mut glyf, v);
            }
            let start = cp.p;
            let mut have_instr = false;
            loop {
                let flags = cp.u16()?;
                cp.u16()?; // glif raqami
                let mut skip = if flags & 1 != 0 { 4 } else { 2 };
                if flags & 8 != 0 {
                    skip += 2;
                } else if flags & 0x40 != 0 {
                    skip += 4;
                } else if flags & 0x80 != 0 {
                    skip += 8;
                }
                cp.bytes(skip)?;
                if flags & 0x100 != 0 {
                    have_instr = true;
                }
                if flags & 0x20 == 0 {
                    break;
                }
            }
            glyf.extend_from_slice(&s_cp[start..cp.p]);
            if have_instr {
                let ilen = gl.u255()? as usize;
                glyf.extend_from_slice(&(ilen as u16).to_be_bytes());
                glyf.extend_from_slice(ins.bytes(ilen)?);
            }
        }
        while glyf.len() % 4 != 0 {
            glyf.push(0);
        }
    }
    loca.push(glyf.len() as u32);
    let mut lo = Vec::with_capacity(loca.len() * 4);
    for v in loca {
        if index_fmt == 0 {
            lo.extend_from_slice(&((v / 2) as u16).to_be_bytes());
        } else {
            lo.extend_from_slice(&v.to_be_bytes());
        }
    }
    Some((glyf, lo, xmins))
}

/// Transformatsiyalangan hmtx: tuşirilgan lsb lar glif xMin idan.
fn rebuild_hmtx(t: &[u8], nhm: usize, ng: usize, xmins: &[i16]) -> Option<Vec<u8>> {
    let mut r = Rd { d: t, p: 0 };
    let f = r.u8()?;
    if nhm == 0 || nhm > ng {
        return None;
    }
    let mut adv = Vec::with_capacity(nhm);
    for _ in 0..nhm {
        adv.push(r.u16()?);
    }
    let x = |g: usize| xmins.get(g).copied().unwrap_or(0);
    let mut lsb = Vec::with_capacity(ng);
    for g in 0..nhm {
        lsb.push(if f & 1 == 0 { r.i16()? } else { x(g) });
    }
    for g in nhm..ng {
        lsb.push(if f & 2 == 0 { r.i16()? } else { x(g) });
    }
    let mut out = Vec::with_capacity(nhm * 4 + (ng - nhm) * 2);
    for g in 0..ng {
        if g < nhm {
            out.extend_from_slice(&adv[g].to_be_bytes());
        }
        out.extend_from_slice(&lsb[g].to_be_bytes());
    }
    Some(out)
}
