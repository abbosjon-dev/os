//! CFF (Compact Font Format) va Type 2 charstring interpretatori — OpenType (OTTO) shriftlari.
//!
//! Qöllanadi: Top DICT, Private DICT (lokal Subrs, defaultWidthX/nominalWidthX), global
//! subroutinlar, CID shriftlar (FDArray + FDSelect 0/3 formatlari), barça yöl operatorlari
//! (rmoveto…hhcurveto, rcurveline, rlinecurve, vv/hh/vh/hvcurveto, flex, hflex, hflex1, flex1),
//! hint operatorlari (stem soni hintmask baytlari uçun hisoblanadi), endchar seac aksentlari.
//! Natija — kubik Bezye egriliklari kesmalarga bölingan konturlar.

use alloc::vec::Vec;

fn rd16(d: &[u8], o: usize) -> usize {
    if o + 2 <= d.len() { ((d[o] as usize) << 8) | d[o + 1] as usize } else { 0 }
}

/// CFF INDEX: elementlar (boşi, oxiri) — maʼlumotlar massividagi absolyut ofsetlar.
fn index(d: &[u8], at: usize) -> Option<(Vec<(usize, usize)>, usize)> {
    let count = rd16(d, at);
    if count == 0 {
        return Some((Vec::new(), at + 2));
    }
    let osz = *d.get(at + 2)? as usize;
    if !(1..=4).contains(&osz) {
        return None;
    }
    let base = at + 3 + (count + 1) * osz - 1;
    let off = |i: usize| -> usize {
        let p = at + 3 + i * osz;
        (0..osz).fold(0usize, |a, k| (a << 8) | *d.get(p + k).unwrap_or(&0) as usize)
    };
    let mut v = Vec::with_capacity(count);
    for i in 0..count {
        let (s, e) = (base + off(i), base + off(i + 1));
        if e < s || e > d.len() {
            return None;
        }
        v.push((s, e));
    }
    let end = base + off(count);
    Some((v, end))
}

/// DICT: (operator, operandlar).
fn dict(d: &[u8]) -> Vec<(u16, Vec<f32>)> {
    let mut out = Vec::new();
    let mut ops: Vec<f32> = Vec::new();
    let mut i = 0;
    while i < d.len() {
        let b = d[i];
        match b {
            0..=21 => {
                let op = if b == 12 {
                    i += 1;
                    1200 + *d.get(i).unwrap_or(&0) as u16
                } else {
                    b as u16
                };
                out.push((op, core::mem::take(&mut ops)));
                i += 1;
            }
            28 => {
                ops.push(rd16(d, i + 1) as i16 as f32);
                i += 3;
            }
            29 => {
                let v = ((rd16(d, i + 1) << 16) | rd16(d, i + 3)) as i32;
                ops.push(v as f32);
                i += 5;
            }
            30 => {
                // haqiqiy son (BCD)
                let mut s = alloc::string::String::new();
                i += 1;
                'r: while i < d.len() {
                    for nib in [d[i] >> 4, d[i] & 15] {
                        match nib {
                            0..=9 => s.push((b'0' + nib) as char),
                            0xa => s.push('.'),
                            0xb => s.push('E'),
                            0xc => s.push_str("E-"),
                            0xe => s.push('-'),
                            0xf => {
                                i += 1;
                                break 'r;
                            }
                            _ => {}
                        }
                    }
                    i += 1;
                }
                ops.push(s.parse::<f32>().unwrap_or(0.0));
            }
            32..=246 => {
                ops.push(b as f32 - 139.0);
                i += 1;
            }
            247..=250 => {
                ops.push(((b as f32 - 247.0) * 256.0) + *d.get(i + 1).unwrap_or(&0) as f32 + 108.0);
                i += 2;
            }
            251..=254 => {
                ops.push(-((b as f32 - 251.0) * 256.0) - *d.get(i + 1).unwrap_or(&0) as f32 - 108.0);
                i += 2;
            }
            _ => i += 1,
        }
    }
    out
}

fn dget(dc: &[(u16, Vec<f32>)], op: u16) -> Option<&Vec<f32>> {
    dc.iter().find(|(o, _)| *o == op).map(|(_, v)| v)
}

/// Bitta Private DICT dan: lokal subroutinlar, nominal kenglik.
#[derive(Clone)]
struct Priv {
    subrs: Vec<(usize, usize)>,
}

pub struct Cff {
    data: Vec<u8>,
    charstrings: Vec<(usize, usize)>,
    gsubrs: Vec<(usize, usize)>,
    privs: Vec<Priv>,
    fdselect: Vec<u8>, // glif → FD (CID shriftlarda), aks holda böş
    /// Standart kodlaş → glif (seac uçun): böş bölsa seac qöllanmaydi
    std_glyph: Vec<u16>,
}

fn bias(n: usize) -> i32 {
    if n < 1240 { 107 } else if n < 33900 { 1131 } else { 32768 }
}

impl Cff {
    pub fn parse(data: &[u8]) -> Option<Cff> {
        let data = data.to_vec();
        let d = &data[..];
        let hdr = *d.get(2)? as usize;
        let (_names, p) = index(d, hdr)?;
        let (tops, p) = index(d, p)?;
        let (strings, p) = index(d, p)?;
        let (gsubrs, _) = index(d, p)?;
        let &(ts, te) = tops.first()?;
        let top = dict(&d[ts..te]);
        let cs_off = *dget(&top, 17)?.first()? as usize;
        let (charstrings, _) = index(d, cs_off)?;
        if charstrings.is_empty() {
            return None;
        }
        let read_priv = |pv: Option<&Vec<f32>>| -> Priv {
            let mut subrs = Vec::new();
            if let Some(pv) = pv {
                if pv.len() >= 2 {
                    let (sz, off) = (pv[0] as usize, pv[1] as usize);
                    if let Some(pd) = d.get(off..off + sz) {
                        let pdict = dict(pd);
                        if let Some(s) = dget(&pdict, 19).and_then(|v| v.first()) {
                            if let Some((v, _)) = index(d, off + *s as usize) {
                                subrs = v;
                            }
                        }
                    }
                }
            }
            Priv { subrs }
        };
        let mut privs = Vec::new();
        let mut fdselect = Vec::new();
        if let (Some(fda), Some(fds)) = (dget(&top, 1236), dget(&top, 1237)) {
            // CID shrift
            let (fds_list, _) = index(d, *fda.first()? as usize)?;
            for &(s, e) in &fds_list {
                let fd = dict(&d[s..e]);
                privs.push(read_priv(dget(&fd, 18)));
            }
            let at = *fds.first()? as usize;
            let ng = charstrings.len();
            match *d.get(at)? {
                0 => fdselect = d.get(at + 1..at + 1 + ng)?.to_vec(),
                3 => {
                    fdselect = alloc::vec![0u8; ng];
                    let nr = rd16(d, at + 1);
                    for r in 0..nr {
                        let e = at + 3 + r * 3;
                        let (first, fd, next) = (rd16(d, e), *d.get(e + 2)?, rd16(d, e + 3));
                        for g in first..next.min(ng) {
                            fdselect[g] = fd;
                        }
                    }
                }
                _ => return None,
            }
        } else {
            privs.push(read_priv(dget(&top, 18)));
        }
        // seac uçun: charset orqali standart nomlar → glif (faqat standart satrlar, SID < 391)
        let mut std_glyph = Vec::new();
        if dget(&top, 1230).is_none() {
            let cs_at = dget(&top, 15).and_then(|v| v.first()).map(|v| *v as usize).unwrap_or(0);
            let ng = charstrings.len();
            let mut sids = alloc::vec![0u16; ng];
            if cs_at > 2 {
                let fmt = *d.get(cs_at)?;
                let mut g = 1;
                let mut p = cs_at + 1;
                while g < ng && p < d.len() {
                    match fmt {
                        0 => {
                            sids[g] = rd16(d, p) as u16;
                            p += 2;
                            g += 1;
                        }
                        1 | 2 => {
                            let first = rd16(d, p);
                            let n = if fmt == 1 { *d.get(p + 2)? as usize } else { rd16(d, p + 2) };
                            p += if fmt == 1 { 3 } else { 4 };
                            for k in 0..=n {
                                if g < ng {
                                    sids[g] = (first + k) as u16;
                                    g += 1;
                                }
                            }
                        }
                        _ => break,
                    }
                }
            } else if cs_at == 0 {
                for (g, s) in sids.iter_mut().enumerate() {
                    *s = g as u16; // ISOAdobe
                }
            }
            // standart kodlaş: kod → SID (Adobe Standard Encoding)
            std_glyph = alloc::vec![0u16; 256];
            for (code, &sid) in STD_ENC.iter().enumerate() {
                if sid != 0 {
                    if let Some(g) = sids.iter().position(|&s| s == sid as u16) {
                        std_glyph[code] = g as u16;
                    }
                }
            }
            let _ = strings;
        }
        Some(Cff { data, charstrings, gsubrs, privs, fdselect, std_glyph })
    }

    pub fn glyph_count(&self) -> usize {
        self.charstrings.len()
    }

    /// Glif konturlari (shrift birliklarida): har nuqta egri çiziq ustida (kubiklar kesmalanadi).
    pub fn contours(&self, g: u16, out: &mut Vec<Vec<(f32, f32, bool)>>) {
        let mut st = Interp { cs: self, x: 0.0, y: 0.0, stack: Vec::new(), nstems: 0, open: false, width_done: false, out: Vec::new(), cur: Vec::new(), depth: 0, ended: false };
        let fd = self.fdselect.get(g as usize).copied().unwrap_or(0) as usize;
        if let Some(&(s, e)) = self.charstrings.get(g as usize) {
            let _ = st.run(s, e, fd);
        }
        st.close();
        out.extend(st.out);
    }
}

struct Interp<'a> {
    cs: &'a Cff,
    x: f32,
    y: f32,
    stack: Vec<f32>,
    nstems: usize,
    open: bool,
    width_done: bool,
    out: Vec<Vec<(f32, f32, bool)>>,
    cur: Vec<(f32, f32, bool)>,
    depth: u8,
    ended: bool,
}

impl Interp<'_> {
    fn close(&mut self) {
        if self.cur.len() > 1 {
            self.out.push(core::mem::take(&mut self.cur));
        } else {
            self.cur.clear();
        }
        self.open = false;
    }
    fn move_to(&mut self, dx: f32, dy: f32) {
        self.close();
        self.x += dx;
        self.y += dy;
        self.cur.push((self.x, self.y, true));
        self.open = true;
    }
    fn line_to(&mut self, dx: f32, dy: f32) {
        if !self.open {
            self.cur.push((self.x, self.y, true));
            self.open = true;
        }
        self.x += dx;
        self.y += dy;
        self.cur.push((self.x, self.y, true));
    }
    fn curve(&mut self, d: [f32; 6]) {
        if !self.open {
            self.cur.push((self.x, self.y, true));
            self.open = true;
        }
        let p0 = (self.x, self.y);
        let p1 = (p0.0 + d[0], p0.1 + d[1]);
        let p2 = (p1.0 + d[2], p1.1 + d[3]);
        let p3 = (p2.0 + d[4], p2.1 + d[5]);
        let ab = |a: f32| if a < 0.0 { -a } else { a };
        let len = ab(p1.0 - p0.0) + ab(p1.1 - p0.1) + ab(p2.0 - p1.0) + ab(p2.1 - p1.1) + ab(p3.0 - p2.0) + ab(p3.1 - p2.1);
        let n = ((len / 24.0) as usize).clamp(4, 24);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let mt = 1.0 - t;
            let (a, b, c, e) = (mt * mt * mt, 3.0 * mt * mt * t, 3.0 * mt * t * t, t * t * t);
            self.cur.push((a * p0.0 + b * p1.0 + c * p2.0 + e * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + e * p3.1, true));
        }
        (self.x, self.y) = p3;
    }
    /// Birinçi stek-tozalovçi operatorda toq / ortiqça operand — kenglik.
    fn width(&mut self, even: bool) {
        if !self.width_done {
            self.width_done = true;
            let odd = self.stack.len() % 2 == 1;
            if (even && odd) || (!even && !odd && !self.stack.is_empty()) {
                self.stack.remove(0);
            }
        }
    }
    fn run(&mut self, s: usize, e: usize, fd: usize) -> Option<()> {
        if self.depth > 10 {
            return None;
        }
        self.depth += 1;
        let d = &self.cs.data;
        let mut i = s;
        while i < e && !self.ended {
            let b = d[i];
            i += 1;
            match b {
                32..=246 => self.stack.push(b as f32 - 139.0),
                247..=250 => {
                    self.stack.push((b as f32 - 247.0) * 256.0 + d[i] as f32 + 108.0);
                    i += 1;
                }
                251..=254 => {
                    self.stack.push(-(b as f32 - 251.0) * 256.0 - d[i] as f32 - 108.0);
                    i += 1;
                }
                28 => {
                    self.stack.push(rd16(d, i) as i16 as f32);
                    i += 2;
                }
                255 => {
                    let v = ((rd16(d, i) << 16) | rd16(d, i + 2)) as i32;
                    self.stack.push(v as f32 / 65536.0);
                    i += 4;
                }
                1 | 3 | 18 | 23 => {
                    // hstem, vstem, hstemhm, vstemhm
                    self.width(true);
                    self.nstems += self.stack.len() / 2;
                    self.stack.clear();
                }
                19 | 20 => {
                    // hintmask, cntrmask: oldin qolgan juftlar — vstem
                    self.width(true);
                    self.nstems += self.stack.len() / 2;
                    self.stack.clear();
                    i += self.nstems.div_ceil(8);
                }
                21 => {
                    self.width(true);
                    let n = self.stack.len();
                    if n >= 2 {
                        let (dx, dy) = (self.stack[n - 2], self.stack[n - 1]);
                        self.move_to(dx, dy);
                    }
                    self.stack.clear();
                }
                22 => {
                    self.width(false);
                    if let Some(&dx) = self.stack.last() {
                        self.move_to(dx, 0.0);
                    }
                    self.stack.clear();
                }
                4 => {
                    self.width(false);
                    if let Some(&dy) = self.stack.last() {
                        self.move_to(0.0, dy);
                    }
                    self.stack.clear();
                }
                5 => {
                    let s = core::mem::take(&mut self.stack);
                    for p in s.chunks(2).filter(|p| p.len() == 2) {
                        self.line_to(p[0], p[1]);
                    }
                }
                6 | 7 => {
                    // hlineto / vlineto: navbat bilan
                    let s = core::mem::take(&mut self.stack);
                    let mut horiz = b == 6;
                    for &v in &s {
                        if horiz { self.line_to(v, 0.0) } else { self.line_to(0.0, v) }
                        horiz = !horiz;
                    }
                }
                8 => {
                    let s = core::mem::take(&mut self.stack);
                    for c in s.chunks(6).filter(|c| c.len() == 6) {
                        self.curve([c[0], c[1], c[2], c[3], c[4], c[5]]);
                    }
                }
                24 => {
                    // rcurveline
                    let s = core::mem::take(&mut self.stack);
                    if s.len() >= 8 {
                        let nc = (s.len() - 2) / 6;
                        for k in 0..nc {
                            let c = &s[k * 6..k * 6 + 6];
                            self.curve([c[0], c[1], c[2], c[3], c[4], c[5]]);
                        }
                        self.line_to(s[nc * 6], s[nc * 6 + 1]);
                    }
                }
                25 => {
                    // rlinecurve
                    let s = core::mem::take(&mut self.stack);
                    if s.len() >= 8 {
                        let nl = (s.len() - 6) / 2;
                        for k in 0..nl {
                            self.line_to(s[k * 2], s[k * 2 + 1]);
                        }
                        let c = &s[nl * 2..nl * 2 + 6];
                        self.curve([c[0], c[1], c[2], c[3], c[4], c[5]]);
                    }
                }
                26 => {
                    // vvcurveto: [dx1] {dya dxb dyb dyc}+
                    let s = core::mem::take(&mut self.stack);
                    let mut k = 0;
                    let mut dx1 = 0.0;
                    if s.len() % 4 == 1 {
                        dx1 = s[0];
                        k = 1;
                    }
                    while k + 4 <= s.len() {
                        self.curve([dx1, s[k], s[k + 1], s[k + 2], 0.0, s[k + 3]]);
                        dx1 = 0.0;
                        k += 4;
                    }
                }
                27 => {
                    // hhcurveto: [dy1] {dxa dxb dyb dxc}+
                    let s = core::mem::take(&mut self.stack);
                    let mut k = 0;
                    let mut dy1 = 0.0;
                    if s.len() % 4 == 1 {
                        dy1 = s[0];
                        k = 1;
                    }
                    while k + 4 <= s.len() {
                        self.curve([s[k], dy1, s[k + 1], s[k + 2], s[k + 3], 0.0]);
                        dy1 = 0.0;
                        k += 4;
                    }
                }
                30 | 31 => {
                    // vhcurveto / hvcurveto: navbatlaşuvçi, oxirgisida qöşimça d
                    let s = core::mem::take(&mut self.stack);
                    let mut horiz = b == 31;
                    let mut k = 0;
                    while k + 4 <= s.len() {
                        let last = s.len() - k == 5;
                        let ex = if last { s[k + 4] } else { 0.0 };
                        if horiz {
                            self.curve([s[k], 0.0, s[k + 1], s[k + 2], ex, s[k + 3]]);
                        } else {
                            self.curve([0.0, s[k], s[k + 1], s[k + 2], s[k + 3], ex]);
                        }
                        horiz = !horiz;
                        k += 4;
                    }
                }
                10 | 29 => {
                    // callsubr / callgsubr
                    let idx = self.stack.pop()? as i32;
                    let list = if b == 10 { &self.cs.privs.get(fd)?.subrs } else { &self.cs.gsubrs };
                    let k = (idx + bias(list.len())) as usize;
                    let &(ss, se) = list.get(k)?;
                    self.run(ss, se, fd)?;
                }
                11 => break, // return
                14 => {
                    // endchar (seac: adx ady bchar achar); toq operandlar soni — kenglik bor
                    if !self.width_done {
                        self.width_done = true;
                        if self.stack.len() == 1 || self.stack.len() == 5 {
                            self.stack.remove(0);
                        }
                    }
                    if self.stack.len() >= 4 && !self.cs.std_glyph.is_empty() {
                        let n = self.stack.len();
                        let (adx, ady, bc, ac) = (self.stack[n - 4], self.stack[n - 3], self.stack[n - 2] as usize, self.stack[n - 1] as usize);
                        self.close();
                        let bg = *self.cs.std_glyph.get(bc)?;
                        let ag = *self.cs.std_glyph.get(ac)?;
                        let mut base = Vec::new();
                        self.cs.contours(bg, &mut base);
                        let mut acc = Vec::new();
                        self.cs.contours(ag, &mut acc);
                        self.out.extend(base);
                        for c in acc {
                            self.out.push(c.into_iter().map(|(x, y, o)| (x + adx, y + ady, o)).collect());
                        }
                    }
                    self.close();
                    self.ended = true;
                }
                12 => {
                    let op = d[i];
                    i += 1;
                    let s = core::mem::take(&mut self.stack);
                    match op {
                        35 if s.len() >= 12 => {
                            // flex
                            self.curve([s[0], s[1], s[2], s[3], s[4], s[5]]);
                            self.curve([s[6], s[7], s[8], s[9], s[10], s[11]]);
                        }
                        34 if s.len() >= 7 => {
                            // hflex
                            self.curve([s[0], 0.0, s[1], s[2], s[3], 0.0]);
                            self.curve([s[4], 0.0, s[5], -s[2], s[6], 0.0]);
                        }
                        36 if s.len() >= 9 => {
                            // hflex1
                            self.curve([s[0], s[1], s[2], s[3], s[4], 0.0]);
                            self.curve([s[5], 0.0, s[6], s[7], s[8], -(s[1] + s[3] + s[7])]);
                        }
                        37 if s.len() >= 11 => {
                            // flex1
                            let dx = s[0] + s[2] + s[4] + s[6] + s[8];
                            let dy = s[1] + s[3] + s[5] + s[7] + s[9];
                            let ab = |a: f32| if a < 0.0 { -a } else { a };
                            let (l6x, l6y) = if ab(dx) > ab(dy) { (s[10], -dy) } else { (-dx, s[10]) };
                            self.curve([s[0], s[1], s[2], s[3], s[4], s[5]]);
                            self.curve([s[6], s[7], s[8], s[9], l6x, l6y]);
                        }
                        _ => {} // arifmetik operatorlar — kamdan-kam, e'tiborsiz
                    }
                }
                _ => {
                    self.stack.clear();
                }
            }
            if self.stack.len() > 96 {
                return None;
            }
        }
        self.depth -= 1;
        Some(())
    }
}

/// Adobe Standard Encoding: kod → SID (seac uçun).
const STD_ENC: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut c = 32;
    while c <= 126 {
        t[c] = (c - 31) as u8; // space=1 … asciitilde=95
        c += 1;
    }
    // yuqori kodlar: (kod, SID)
    const HI: [(u8, u8); 61] = [
        (161, 96), (162, 97), (163, 98), (164, 99), (165, 100), (166, 101), (167, 102), (168, 103), (169, 104), (170, 105), (171, 106), (172, 107), (173, 108),
        (174, 109), (175, 110), (177, 111), (178, 112), (179, 113), (180, 114), (182, 115), (183, 116), (184, 117), (185, 118), (186, 119), (187, 120), (188, 121),
        (189, 122), (191, 123), (193, 124), (194, 125), (195, 126), (196, 127), (197, 128), (198, 129), (199, 130), (200, 131), (202, 132), (203, 133), (205, 134),
        (206, 135), (207, 136), (208, 137), (225, 138), (227, 139), (232, 140), (233, 141), (234, 142), (235, 143), (241, 144), (245, 145), (248, 146), (249, 147),
        (250, 148), (251, 149), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0),
    ];
    let mut k = 0;
    while k < HI.len() {
        if HI[k].0 != 0 {
            t[HI[k].0 as usize] = HI[k].1;
        }
        k += 1;
    }
    t
};
