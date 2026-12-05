//! Brotli dekompressori (RFC 7932) — WOFF2 shriftlari uçun.
//!
//! To'liq qöllanadi: oddiy va murakkab prefiks kodlari, blok turlari va blok uzunliklari,
//! literal kontekst rejimlari (LSB6, MSB6, UTF8, Signed), kontekst xaritalari (RLE + teskari
//! MTF), masofa halqa buferi, NPOSTFIX/NDIRECT, siqilmagan va metamaʼlumot meta-bloklari,
//! statik lug'at (122 784 bayt) va uning 121 transformatsiyasi.
//! Huffman kodlari bit-bit (puff usuli) — sanoq/simvol jadvallari bilan öqiladi.

use alloc::vec::Vec;

/// RFC 7932 statik lug'ati (Google brotli manbasidan; MIT litsenziyasi).
static DICT: &[u8; 122784] = include_bytes!("fonts/brotli_dict.bin");
const NDBITS: [u8; 25] = [0, 0, 0, 0, 10, 10, 11, 11, 10, 10, 10, 10, 10, 9, 9, 8, 7, 7, 8, 7, 7, 6, 6, 5, 5];

struct Bits<'a> {
    d: &'a [u8],
    pos: usize, // bit örni
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let b = *self.d.get(self.pos >> 3)?;
        let v = (b >> (self.pos & 7)) & 1;
        self.pos += 1;
        Some(v as u32)
    }
    fn read(&mut self, n: u32) -> Option<u32> {
        let mut v = 0u32;
        for i in 0..n {
            v |= self.bit()? << i;
        }
        Some(v)
    }
    fn align(&mut self) -> Option<()> {
        // tekislaş bitlari nol bölişi kerak
        let pad = (8 - (self.pos & 7)) & 7;
        if self.read(pad as u32)? != 0 {
            return None;
        }
        Some(())
    }
}

/// Kanonik Huffman kodi: uzunlik böyiça sanoqlar va tartiblangan simvollar.
struct Huff {
    count: [u16; 16],
    sym: Vec<u16>,
    single: Option<u16>,
}

impl Huff {
    fn new(lens: &[u8]) -> Option<Huff> {
        let mut count = [0u16; 16];
        for &l in lens {
            count[l as usize] += 1;
        }
        let nz = lens.len() - count[0] as usize;
        if nz == 0 {
            return None;
        }
        if nz == 1 {
            let s = lens.iter().position(|&l| l != 0)? as u16;
            return Some(Huff { count, sym: alloc::vec![s], single: Some(s) });
        }
        let mut offs = [0u16; 16];
        for l in 1..15 {
            offs[l + 1] = offs[l] + count[l];
        }
        let mut sym = alloc::vec![0u16; nz];
        for (s, &l) in lens.iter().enumerate() {
            if l != 0 {
                sym[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        count[0] = 0;
        Some(Huff { count, sym, single: None })
    }
    fn decode(&self, br: &mut Bits) -> Option<u16> {
        if let Some(s) = self.single {
            return Some(s);
        }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            code |= br.bit()? as i32;
            let c = self.count[l] as i32;
            if code - c < first {
                return self.sym.get((index + code - first) as usize).copied();
            }
            index += c;
            first += c;
            first <<= 1;
            code <<= 1;
        }
        None
    }
}

/// Prefiks kodini öqiş (3.4 — oddiy, 3.5 — murakkab).
fn read_code(br: &mut Bits, alpha: usize) -> Option<Huff> {
    let mut lens = alloc::vec![0u8; alpha];
    let hskip = br.read(2)?;
    if hskip == 1 {
        let nbits = 32 - ((alpha as u32).saturating_sub(1)).leading_zeros();
        let nsym = br.read(2)? as usize + 1;
        let mut s = [0usize; 4];
        for k in s.iter_mut().take(nsym) {
            *k = br.read(nbits)? as usize;
            if *k >= alpha {
                return None;
            }
        }
        // takrorlanuvçi simvollar — xato
        for i in 0..nsym {
            for j in i + 1..nsym {
                if s[i] == s[j] {
                    return None;
                }
            }
        }
        match nsym {
            1 => lens[s[0]] = 1, // uzunligi 0 — single
            2 => {
                lens[s[0]] = 1;
                lens[s[1]] = 1;
            }
            3 => {
                lens[s[0]] = 1;
                lens[s[1]] = 2;
                lens[s[2]] = 2;
            }
            _ => {
                if br.bit()? == 0 {
                    for k in s {
                        lens[k] = 2;
                    }
                } else {
                    lens[s[0]] = 1;
                    lens[s[1]] = 2;
                    lens[s[2]] = 3;
                    lens[s[3]] = 3;
                }
            }
        }
        return Huff::new(&lens);
    }
    // murakkab: kod uzunligi kodining uzunliklari
    const ORDER: [usize; 18] = [1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    const PL: [u8; 16] = [2, 2, 2, 3, 2, 2, 2, 4, 2, 2, 2, 3, 2, 2, 2, 4];
    const PV: [u8; 16] = [0, 4, 3, 2, 0, 4, 3, 1, 0, 4, 3, 2, 0, 4, 3, 5];
    let mut cl = [0u8; 18];
    let mut space = 32i32;
    let mut num = 0;
    for &o in ORDER.iter().skip(hskip as usize) {
        // 4 bitni oldindan körib, PL ta bitni olamiz
        let save = br.pos;
        let mut peek = 0usize;
        for i in 0..4 {
            peek |= (br.bit().unwrap_or(0) as usize) << i;
        }
        br.pos = save + PL[peek] as usize;
        if br.pos > br.d.len() * 8 {
            return None;
        }
        let v = PV[peek];
        cl[o] = v;
        if v != 0 {
            space -= 32 >> v;
            num += 1;
            if space <= 0 {
                break;
            }
        }
    }
    if num != 1 && space != 0 {
        return None;
    }
    let clh = Huff::new(&cl)?;
    let mut sym = 0usize;
    let mut prev = 8u8;
    let mut repeat = 0usize;
    let mut rlen = 0u8;
    let mut space = 32768i32;
    while sym < alpha && space > 0 {
        let c = clh.decode(br)? as u8;
        if c < 16 {
            repeat = 0;
            lens[sym] = c;
            sym += 1;
            if c != 0 {
                prev = c;
                space -= 32768 >> c;
            }
        } else {
            let extra = if c == 16 { 2 } else { 3 };
            let nl = if c == 16 { prev } else { 0 };
            if rlen != nl {
                repeat = 0;
                rlen = nl;
            }
            let old = repeat;
            if repeat > 0 {
                repeat -= 2;
                repeat <<= extra;
            }
            repeat += br.read(extra)? as usize + 3;
            let delta = repeat - old;
            if sym + delta > alpha {
                return None;
            }
            for _ in 0..delta {
                lens[sym] = rlen;
                sym += 1;
            }
            if rlen != 0 {
                space -= delta as i32 * (32768 >> rlen);
            }
        }
    }
    if space != 0 {
        return None;
    }
    Huff::new(&lens)
}

/// NBLTYPES / NTREES kabi o'zgaruvçan uzunlikli son (1..256).
fn read_var(br: &mut Bits) -> Option<usize> {
    if br.bit()? == 0 {
        return Some(1);
    }
    let n = br.read(3)?;
    Some((1usize << n) + br.read(n)? as usize + 1)
}

const BLEN_BASE: [u32; 26] = [1, 5, 9, 13, 17, 25, 33, 41, 49, 65, 81, 97, 113, 145, 177, 209, 241, 305, 369, 497, 753, 1265, 2289, 4337, 8433, 16625];
const BLEN_EXTRA: [u8; 26] = [2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 7, 8, 9, 10, 11, 12, 13, 24];
const INS_BASE: [u32; 24] = [0, 1, 2, 3, 4, 5, 6, 8, 10, 14, 18, 26, 34, 50, 66, 98, 130, 194, 322, 578, 1090, 2114, 6210, 22594];
const INS_EXTRA: [u8; 24] = [0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 12, 14, 24];
const CP_BASE: [u32; 24] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 18, 22, 30, 38, 54, 70, 102, 134, 198, 326, 582, 1094, 2118];
const CP_EXTRA: [u8; 24] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 24];

/// Bir kategoriya (literal / buyruq / masofa) blok turi holati.
struct Blocks {
    n: usize,
    types: Option<Huff>,
    counts: Option<Huff>,
    cur: usize,
    last: usize,  // oldingi tur
    left: u32,
}

impl Blocks {
    fn read(br: &mut Bits) -> Option<Blocks> {
        let n = read_var(br)?;
        if n < 2 {
            return Some(Blocks { n, types: None, counts: None, cur: 0, last: 1, left: 1 << 28 });
        }
        let types = read_code(br, n + 2)?;
        let counts = read_code(br, 26)?;
        let left = read_count(br, &counts)?;
        Some(Blocks { n, types: Some(types), counts: Some(counts), cur: 0, last: 1, left })
    }
    fn step(&mut self, br: &mut Bits) -> Option<()> {
        if self.left == 0 {
            let s = self.types.as_ref()?.decode(br)? as usize;
            let t = match s {
                0 => self.last,
                1 => (self.cur + 1) % self.n,
                _ => s - 2,
            };
            if t >= self.n {
                return None;
            }
            self.last = self.cur;
            self.cur = t;
            self.left = read_count(br, self.counts.as_ref()?)?;
        }
        self.left -= 1;
        Some(())
    }
}

fn read_count(br: &mut Bits, h: &Huff) -> Option<u32> {
    let c = h.decode(br)? as usize;
    Some(BLEN_BASE[c] + br.read(BLEN_EXTRA[c] as u32)?)
}

/// Kontekst xaritasi (7.3).
fn read_cmap(br: &mut Bits, size: usize, ntrees: usize) -> Option<Vec<u8>> {
    let mut m = alloc::vec![0u8; size];
    if ntrees < 2 {
        return Some(m);
    }
    let rlemax = if br.bit()? == 1 { br.read(4)? as usize + 1 } else { 0 };
    let h = read_code(br, ntrees + rlemax)?;
    let mut i = 0;
    while i < size {
        let s = h.decode(br)? as usize;
        if s == 0 {
            i += 1;
        } else if s <= rlemax {
            let run = (1usize << s) + br.read(s as u32)? as usize;
            if i + run > size {
                return None;
            }
            i += run; // nollar
        } else {
            m[i] = (s - rlemax) as u8;
            i += 1;
        }
    }
    if br.bit()? == 1 {
        // teskari MTF
        let mut mtf: Vec<u8> = (0..=255u8).collect();
        for v in m.iter_mut() {
            let idx = *v as usize;
            let val = mtf[idx];
            *v = val;
            mtf.remove(idx);
            mtf.insert(0, val);
        }
    }
    Some(m)
}

fn to_upper(w: &mut [u8], i: usize) -> usize {
    if w[i] < 0xC0 {
        if w[i].is_ascii_lowercase() {
            w[i] ^= 32;
        }
        return 1;
    }
    if w[i] < 0xE0 {
        if i + 1 < w.len() {
            w[i + 1] ^= 32;
        }
        return 2;
    }
    if i + 2 < w.len() {
        w[i + 2] ^= 5;
    }
    3
}

/// Lug'at sözi + transformatsiya.
fn dict_word(out: &mut Vec<u8>, len: usize, word_id: usize) -> Option<()> {
    if !(4..=24).contains(&len) {
        return None;
    }
    let nb = NDBITS[len] as usize;
    let idx = word_id & ((1 << nb) - 1);
    let t = word_id >> nb;
    if t >= 121 {
        return None;
    }
    let mut off = 0usize;
    for l in 4..len {
        off += l << NDBITS[l];
    }
    let start = off + idx * len;
    let mut w: Vec<u8> = DICT.get(start..start + len)?.to_vec();
    let (pre, ty, suf) = TRANSFORMS[t];
    match ty {
        1..=9 => w.truncate(len.saturating_sub(ty as usize)),
        12..=20 => {
            let k = (ty as usize - 11).min(w.len());
            w.drain(..k);
        }
        10 => {
            if !w.is_empty() {
                to_upper(&mut w, 0);
            }
        }
        11 => {
            let mut i = 0;
            while i < w.len() {
                i += to_upper(&mut w, i);
            }
        }
        _ => {}
    }
    out.extend_from_slice(pre);
    out.extend_from_slice(&w);
    out.extend_from_slice(suf);
    Some(())
}

/// Brotli oqimini oçadi; `limit` — natija uzunligi çegarasi.
pub fn decompress(src: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut br = Bits { d: src, pos: 0 };
    // WBITS
    let wbits = if br.bit()? == 0 {
        16
    } else {
        let n = br.read(3)?;
        if n != 0 {
            17 + n
        } else {
            let m = br.read(3)?;
            match m {
                0 => 17,
                1 => return None, // katta oyna — RFC dan tashqari
                _ => 8 + m,
            }
        }
    };
    let window = (1usize << wbits) - 16;
    let mut out: Vec<u8> = Vec::new();
    let mut dist_rb = [16usize, 15, 11, 4]; // [3] — oxirgisi
    let mut rb_idx = 0usize; // dist_rb[(rb_idx + 3) & 3] — oxirgi
    let last = |rb: &[usize; 4], idx: usize, k: usize| rb[(idx + 3 - k) & 3];
    loop {
        let islast = br.bit()? == 1;
        if islast && br.bit()? == 1 {
            break;
        }
        let mn = br.read(2)?;
        if mn == 3 {
            // metamaʼlumot
            if br.bit()? != 0 {
                return None;
            }
            let nb = br.read(2)?;
            let mut skip = 0usize;
            for i in 0..nb {
                skip |= (br.read(8)? as usize) << (8 * i);
            }
            if nb > 0 {
                skip += 1;
            }
            br.align()?;
            br.pos += skip * 8;
            if br.pos > src.len() * 8 {
                return None;
            }
            if islast {
                break;
            }
            continue;
        }
        let nib = mn + 4;
        let mlen = br.read(4 * nib)? as usize + 1;
        if out.len() + mlen > limit {
            return None;
        }
        if !islast && br.bit()? == 1 {
            br.align()?;
            let s = br.pos / 8;
            out.extend_from_slice(src.get(s..s + mlen)?);
            br.pos += mlen * 8;
            continue;
        }
        let mut bl = Blocks::read(&mut br)?;
        let mut bi = Blocks::read(&mut br)?;
        let mut bd = Blocks::read(&mut br)?;
        let npostfix = br.read(2)?;
        let ndirect = (br.read(4)? << npostfix) as usize;
        let mut modes = Vec::with_capacity(bl.n);
        for _ in 0..bl.n {
            modes.push(br.read(2)? as usize);
        }
        let ntl = read_var(&mut br)?;
        let cmap_l = read_cmap(&mut br, 64 * bl.n, ntl)?;
        let ntd = read_var(&mut br)?;
        let cmap_d = read_cmap(&mut br, 4 * bd.n, ntd)?;
        let mut hl = Vec::with_capacity(ntl);
        for _ in 0..ntl {
            hl.push(read_code(&mut br, 256)?);
        }
        let mut hi = Vec::with_capacity(bi.n);
        for _ in 0..bi.n {
            hi.push(read_code(&mut br, 704)?);
        }
        let dalpha = 16 + ndirect + (48 << npostfix);
        let mut hd = Vec::with_capacity(ntd);
        for _ in 0..ntd {
            hd.push(read_code(&mut br, dalpha)?);
        }
        let end = out.len() + mlen;
        let pmask = (1usize << npostfix) - 1;
        while out.len() < end {
            bi.step(&mut br)?;
            let cmd = hi.get(bi.cur)?.decode(&mut br)? as usize;
            let cell = cmd >> 6;
            let (ib, cb, implicit) = match cell {
                0 => (0, 0, true),
                1 => (0, 8, true),
                2 => (0, 0, false),
                3 => (0, 8, false),
                4 => (8, 0, false),
                5 => (8, 8, false),
                6 => (0, 16, false),
                7 => (16, 0, false),
                8 => (8, 16, false),
                9 => (16, 8, false),
                _ => (16, 16, false),
            };
            let ic = ib + ((cmd >> 3) & 7);
            let cc = cb + (cmd & 7);
            let ins = (INS_BASE[ic] + br.read(INS_EXTRA[ic] as u32)?) as usize;
            let cpl = (CP_BASE[cc] + br.read(CP_EXTRA[cc] as u32)?) as usize;
            for _ in 0..ins {
                bl.step(&mut br)?;
                let n = out.len();
                let p1 = if n > 0 { out[n - 1] } else { 0 } as usize;
                let p2 = if n > 1 { out[n - 2] } else { 0 } as usize;
                let mode = modes[bl.cur];
                let cid = match mode {
                    0 => p1 & 0x3f,
                    1 => p1 >> 2,
                    2 => (CTX_LUT[(2 << 9) + p1] | CTX_LUT[(2 << 9) + 256 + p2]) as usize,
                    _ => (CTX_LUT[(3 << 9) + p1] | CTX_LUT[(3 << 9) + 256 + p2]) as usize,
                };
                let t = cmap_l[64 * bl.cur + cid] as usize;
                let lit = hl.get(t)?.decode(&mut br)?;
                out.push(lit as u8);
                if out.len() > end {
                    return None;
                }
            }
            if out.len() >= end {
                break;
            }
            // masofa
            let dcode = if implicit {
                0
            } else {
                bd.step(&mut br)?;
                let ctx = if cpl > 4 { 3 } else { cpl - 2 };
                let t = cmap_d[4 * bd.cur + ctx] as usize;
                hd.get(t)?.decode(&mut br)? as usize
            };
            let dist: isize = if dcode < 16 {
                let l = last(&dist_rb, rb_idx, 0) as isize;
                let s = last(&dist_rb, rb_idx, 1) as isize;
                match dcode {
                    0 => l,
                    1 => s,
                    2 => last(&dist_rb, rb_idx, 2) as isize,
                    3 => last(&dist_rb, rb_idx, 3) as isize,
                    4 => l - 1,
                    5 => l + 1,
                    6 => l - 2,
                    7 => l + 2,
                    8 => l - 3,
                    9 => l + 3,
                    10 => s - 1,
                    11 => s + 1,
                    12 => s - 2,
                    13 => s + 2,
                    14 => s - 3,
                    _ => s + 3,
                }
            } else if dcode < 16 + ndirect {
                (dcode - 15) as isize
            } else {
                let x = dcode - ndirect - 16;
                let ndb = 1 + (x >> (npostfix + 1));
                let hc = x >> npostfix;
                let lc = x & pmask;
                let off = ((2 + (hc & 1)) << ndb) - 4;
                (((off + br.read(ndb as u32)? as usize) << npostfix) + lc + ndirect + 1) as isize
            };
            if dist <= 0 {
                return None;
            }
            let dist = dist as usize;
            let maxd = out.len().min(window);
            if dist > maxd {
                // statik lug'at havolasi
                dict_word(&mut out, cpl, dist - maxd - 1)?;
                if out.len() > end {
                    return None;
                }
            } else {
                if dcode != 0 {
                    dist_rb[rb_idx & 3] = dist;
                    rb_idx += 1;
                }
                if out.len() + cpl > end {
                    return None;
                }
                let s = out.len() - dist;
                for k in 0..cpl {
                    let b = out[s + k];
                    out.push(b);
                }
            }
        }
        if islast {
            break;
        }
    }
    Some(out)
}

/// RFC 7932 B ilova: 121 lug'at transformatsiyasi (prefiks, tur, suffiks).
pub(super) const TRANSFORMS: [(&[u8], u8, &[u8]); 121] = [
    (b"", 0, b""),
    (b"", 0, b" "),
    (b" ", 0, b" "),
    (b"", 12, b""),
    (b"", 10, b" "),
    (b"", 0, b" the "),
    (b" ", 0, b""),
    (b"s ", 0, b" "),
    (b"", 0, b" of "),
    (b"", 10, b""),
    (b"", 0, b" and "),
    (b"", 13, b""),
    (b"", 1, b""),
    (b", ", 0, b" "),
    (b"", 0, b", "),
    (b" ", 10, b" "),
    (b"", 0, b" in "),
    (b"", 0, b" to "),
    (b"e ", 0, b" "),
    (b"", 0, b"\x22"),
    (b"", 0, b"."),
    (b"", 0, b"\x22>"),
    (b"", 0, b"\x0a"),
    (b"", 3, b""),
    (b"", 0, b"]"),
    (b"", 0, b" for "),
    (b"", 14, b""),
    (b"", 2, b""),
    (b"", 0, b" a "),
    (b"", 0, b" that "),
    (b" ", 10, b""),
    (b"", 0, b". "),
    (b".", 0, b""),
    (b" ", 0, b", "),
    (b"", 15, b""),
    (b"", 0, b" with "),
    (b"", 0, b"'"),
    (b"", 0, b" from "),
    (b"", 0, b" by "),
    (b"", 16, b""),
    (b"", 17, b""),
    (b" the ", 0, b""),
    (b"", 4, b""),
    (b"", 0, b". The "),
    (b"", 11, b""),
    (b"", 0, b" on "),
    (b"", 0, b" as "),
    (b"", 0, b" is "),
    (b"", 7, b""),
    (b"", 1, b"ing "),
    (b"", 0, b"\x0a\x09"),
    (b"", 0, b":"),
    (b" ", 0, b". "),
    (b"", 0, b"ed "),
    (b"", 20, b""),
    (b"", 18, b""),
    (b"", 6, b""),
    (b"", 0, b"("),
    (b"", 10, b", "),
    (b"", 8, b""),
    (b"", 0, b" at "),
    (b"", 0, b"ly "),
    (b" the ", 0, b" of "),
    (b"", 5, b""),
    (b"", 9, b""),
    (b" ", 10, b", "),
    (b"", 10, b"\x22"),
    (b".", 0, b"("),
    (b"", 11, b" "),
    (b"", 10, b"\x22>"),
    (b"", 0, b"=\x22"),
    (b" ", 0, b"."),
    (b".com/", 0, b""),
    (b" the ", 0, b" of the "),
    (b"", 10, b"'"),
    (b"", 0, b". This "),
    (b"", 0, b","),
    (b".", 0, b" "),
    (b"", 10, b"("),
    (b"", 10, b"."),
    (b"", 0, b" not "),
    (b" ", 0, b"=\x22"),
    (b"", 0, b"er "),
    (b" ", 11, b" "),
    (b"", 0, b"al "),
    (b" ", 11, b""),
    (b"", 0, b"='"),
    (b"", 11, b"\x22"),
    (b"", 10, b". "),
    (b" ", 0, b"("),
    (b"", 0, b"ful "),
    (b" ", 10, b". "),
    (b"", 0, b"ive "),
    (b"", 0, b"less "),
    (b"", 11, b"'"),
    (b"", 0, b"est "),
    (b" ", 10, b"."),
    (b"", 11, b"\x22>"),
    (b" ", 0, b"='"),
    (b"", 10, b","),
    (b"", 0, b"ize "),
    (b"", 11, b"."),
    (b"\xc2\xa0", 0, b""),
    (b" ", 0, b","),
    (b"", 10, b"=\x22"),
    (b"", 11, b"=\x22"),
    (b"", 0, b"ous "),
    (b"", 11, b", "),
    (b"", 10, b"='"),
    (b" ", 10, b","),
    (b" ", 11, b"=\x22"),
    (b" ", 11, b", "),
    (b"", 11, b","),
    (b"", 11, b"("),
    (b"", 11, b". "),
    (b" ", 11, b"."),
    (b"", 11, b"='"),
    (b" ", 11, b". "),
    (b" ", 10, b"=\x22"),
    (b" ", 11, b"='"),
    (b" ", 10, b"='"),
];
/// Literal kontekst jadvali (rejim << 9: p1 uçun 256, p2 uçun 256).
pub(super) const CTX_LUT: [u8; 2048] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 7,
    8, 8, 8, 8, 9, 9, 9, 9, 10, 10, 10, 10, 11, 11, 11, 11, 12, 12, 12, 12, 13, 13, 13, 13, 14, 14, 14, 14, 15, 15, 15, 15,
    16, 16, 16, 16, 17, 17, 17, 17, 18, 18, 18, 18, 19, 19, 19, 19, 20, 20, 20, 20, 21, 21, 21, 21, 22, 22, 22, 22, 23, 23, 23, 23,
    24, 24, 24, 24, 25, 25, 25, 25, 26, 26, 26, 26, 27, 27, 27, 27, 28, 28, 28, 28, 29, 29, 29, 29, 30, 30, 30, 30, 31, 31, 31, 31,
    32, 32, 32, 32, 33, 33, 33, 33, 34, 34, 34, 34, 35, 35, 35, 35, 36, 36, 36, 36, 37, 37, 37, 37, 38, 38, 38, 38, 39, 39, 39, 39,
    40, 40, 40, 40, 41, 41, 41, 41, 42, 42, 42, 42, 43, 43, 43, 43, 44, 44, 44, 44, 45, 45, 45, 45, 46, 46, 46, 46, 47, 47, 47, 47,
    48, 48, 48, 48, 49, 49, 49, 49, 50, 50, 50, 50, 51, 51, 51, 51, 52, 52, 52, 52, 53, 53, 53, 53, 54, 54, 54, 54, 55, 55, 55, 55,
    56, 56, 56, 56, 57, 57, 57, 57, 58, 58, 58, 58, 59, 59, 59, 59, 60, 60, 60, 60, 61, 61, 61, 61, 62, 62, 62, 62, 63, 63, 63, 63,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 4, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    8, 12, 16, 12, 12, 20, 12, 16, 24, 28, 12, 12, 32, 12, 36, 12, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 32, 32, 24, 40, 28, 12,
    12, 48, 52, 52, 52, 48, 52, 52, 52, 48, 52, 52, 52, 52, 52, 48, 52, 52, 52, 52, 52, 48, 52, 52, 52, 52, 52, 24, 12, 28, 12, 12,
    12, 56, 60, 60, 60, 56, 60, 60, 60, 56, 60, 60, 60, 60, 60, 56, 60, 60, 60, 60, 60, 56, 60, 60, 60, 60, 60, 24, 12, 28, 12, 0,
    0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1,
    2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3,
    2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1,
    1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1,
    1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 1, 1, 1, 1, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    0, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16,
    16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16,
    24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24,
    24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24, 24,
    32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32,
    32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32,
    40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40,
    40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 56,
    0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 7,
];
