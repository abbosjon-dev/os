//! Ixtiyoriy aniqlikdagi butun sonlar (JS BigInt uçun): ishora + 32 bitli
//! raqamlar (kiçikdan kattaga). Qöşiş, ayiriş, köpaytiriş, böliş (qoldiq bilan),
//! daraja, siljitiş, bit amallari (ikkilik töldiruvçi kod semantikasi), taqqoslaş.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Big {
    pub neg: bool,
    pub mag: Vec<u32>, // bo'sh — nol
}

fn trim(v: &mut Vec<u32>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
    if a.len() != b.len() {
        return a.len().cmp(&b.len());
    }
    for i in (0..a.len()).rev() {
        if a[i] != b[i] {
            return a[i].cmp(&b[i]);
        }
    }
    Ordering::Equal
}

fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut r = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut c = 0u64;
    for i in 0..a.len().max(b.len()) {
        let s = *a.get(i).unwrap_or(&0) as u64 + *b.get(i).unwrap_or(&0) as u64 + c;
        r.push(s as u32);
        c = s >> 32;
    }
    if c > 0 {
        r.push(c as u32);
    }
    r
}

/// a - b (|a| >= |b|)
fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut r = Vec::with_capacity(a.len());
    let mut br = 0i64;
    for i in 0..a.len() {
        let mut d = a[i] as i64 - *b.get(i).unwrap_or(&0) as i64 - br;
        br = 0;
        if d < 0 {
            d += 1 << 32;
            br = 1;
        }
        r.push(d as u32);
    }
    trim(&mut r);
    r
}

fn mul_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut r = vec![0u32; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        let mut c = 0u64;
        for (j, &y) in b.iter().enumerate() {
            let t = r[i + j] as u64 + x as u64 * y as u64 + c;
            r[i + j] = t as u32;
            c = t >> 32;
        }
        let mut k = i + b.len();
        while c > 0 {
            let t = r[k] as u64 + c;
            r[k] = t as u32;
            c = t >> 32;
            k += 1;
        }
    }
    trim(&mut r);
    r
}

/// Kiçik son bilan böliş: (bölinma, qoldiq).
fn divrem_small(a: &[u32], d: u32) -> (Vec<u32>, u32) {
    let mut q = vec![0u32; a.len()];
    let mut r = 0u64;
    for i in (0..a.len()).rev() {
        let cur = (r << 32) | a[i] as u64;
        q[i] = (cur / d as u64) as u32;
        r = cur % d as u64;
    }
    trim(&mut q);
    (q, r as u32)
}

fn bits(a: &[u32]) -> usize {
    match a.last() {
        None => 0,
        Some(&t) => (a.len() - 1) * 32 + (32 - t.leading_zeros() as usize),
    }
}

fn shl_mag(a: &[u32], n: usize) -> Vec<u32> {
    if a.is_empty() {
        return Vec::new();
    }
    let (w, b) = (n / 32, n % 32);
    let mut r = vec![0u32; w];
    if b == 0 {
        r.extend_from_slice(a);
    } else {
        let mut c = 0u32;
        for &x in a {
            r.push((x << b) | c);
            c = x >> (32 - b);
        }
        if c > 0 {
            r.push(c);
        }
    }
    r
}

fn shr_mag(a: &[u32], n: usize) -> Vec<u32> {
    let (w, b) = (n / 32, n % 32);
    if w >= a.len() {
        return Vec::new();
    }
    let mut r: Vec<u32> = Vec::with_capacity(a.len() - w);
    for i in w..a.len() {
        let lo = a[i] >> b;
        let hi = if b > 0 { a.get(i + 1).map_or(0, |&x| x << (32 - b)) } else { 0 };
        r.push(lo | hi);
    }
    trim(&mut r);
    r
}

/// Umumiy böliş (ikkilik uzun böliş): (bölinma, qoldiq) modullar uçun.
fn divrem_mag(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if cmp_mag(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    if b.len() == 1 {
        let (q, r) = divrem_small(a, b[0]);
        return (q, if r == 0 { Vec::new() } else { vec![r] });
    }
    let n = bits(a);
    let mut q = vec![0u32; a.len()];
    let mut r: Vec<u32> = Vec::new();
    for i in (0..n).rev() {
        r = shl_mag(&r, 1);
        if (a[i / 32] >> (i % 32)) & 1 == 1 {
            if r.is_empty() {
                r.push(1);
            } else {
                r[0] |= 1;
            }
        }
        if cmp_mag(&r, b) != Ordering::Less {
            r = sub_mag(&r, b);
            q[i / 32] |= 1 << (i % 32);
        }
    }
    trim(&mut q);
    (q, r)
}

impl Big {
    pub fn zero() -> Big {
        Big { neg: false, mag: Vec::new() }
    }
    fn mk(neg: bool, mut mag: Vec<u32>) -> Big {
        trim(&mut mag);
        Big { neg: neg && !mag.is_empty(), mag }
    }
    pub fn is_zero(&self) -> bool {
        self.mag.is_empty()
    }
    pub fn from_i64(v: i64) -> Big {
        let neg = v < 0;
        let m = v.unsigned_abs();
        Big::mk(neg, vec![m as u32, (m >> 32) as u32])
    }
    /// Butun f64 dan (kasr qismi bölsa — None).
    pub fn from_f64(v: f64) -> Option<Big> {
        if !v.is_finite() || v != (v as i128) as f64 && v.abs() < 1e38 {
            return None;
        }
        if v.abs() < 9.0e18 {
            return Some(Big::from_i64(v as i64));
        }
        // katta qiymat: mantissa * 2^eksponenta
        let bitsv = v.to_bits();
        let exp = ((bitsv >> 52) & 0x7ff) as i64 - 1075;
        let mant = (bitsv & ((1 << 52) - 1)) | (1 << 52);
        let m = Big::mk(false, vec![mant as u32, (mant >> 32) as u32]);
        let r = if exp >= 0 { Big::mk(false, shl_mag(&m.mag, exp as usize)) } else { Big::mk(false, shr_mag(&m.mag, (-exp) as usize)) };
        Some(Big { neg: v < 0.0 && !r.is_zero(), ..r })
    }
    /// Satrdan: "123", "-45", "0x1f", "0b101", "0o17" (böşliqlar kesiladi).
    pub fn parse(s: &str) -> Option<Big> {
        let t = s.trim();
        let (neg, t) = match t.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, t.strip_prefix('+').unwrap_or(t)),
        };
        let (radix, digits) = if let Some(r) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
            (16, r)
        } else if let Some(r) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
            (2, r)
        } else if let Some(r) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
            (8, r)
        } else {
            (10, t)
        };
        if digits.is_empty() {
            return if t.is_empty() { Some(Big::zero()) } else { None };
        }
        let mut mag: Vec<u32> = Vec::new();
        for c in digits.chars().filter(|c| *c != '_') {
            let d = c.to_digit(radix)?;
            // mag = mag * radix + d
            let mut carry = d as u64;
            for x in mag.iter_mut() {
                let t = *x as u64 * radix as u64 + carry;
                *x = t as u32;
                carry = t >> 32;
            }
            if carry > 0 {
                mag.push(carry as u32);
            }
        }
        Some(Big::mk(neg, mag))
    }
    pub fn to_f64(&self) -> f64 {
        let mut v = 0.0f64;
        for &x in self.mag.iter().rev() {
            v = v * 4294967296.0 + x as f64;
        }
        if self.neg { -v } else { v }
    }
    pub fn to_string_radix(&self, radix: u32) -> String {
        if self.is_zero() {
            return String::from("0");
        }
        let radix = radix.clamp(2, 36);
        let mut digs: Vec<u8> = Vec::new();
        let mut m = self.mag.clone();
        while !m.is_empty() {
            let (q, r) = divrem_small(&m, radix);
            digs.push(core::char::from_digit(r, radix).unwrap_or('0') as u8);
            m = q;
        }
        if self.neg {
            digs.push(b'-');
        }
        digs.reverse();
        String::from_utf8(digs).unwrap_or_default()
    }
    pub fn cmp(&self, o: &Big) -> Ordering {
        match (self.neg, o.neg) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => cmp_mag(&self.mag, &o.mag),
            (true, true) => cmp_mag(&o.mag, &self.mag),
        }
    }
    pub fn neg(&self) -> Big {
        Big::mk(!self.neg, self.mag.clone())
    }
    pub fn add(&self, o: &Big) -> Big {
        if self.neg == o.neg {
            return Big::mk(self.neg, add_mag(&self.mag, &o.mag));
        }
        match cmp_mag(&self.mag, &o.mag) {
            Ordering::Less => Big::mk(o.neg, sub_mag(&o.mag, &self.mag)),
            _ => Big::mk(self.neg, sub_mag(&self.mag, &o.mag)),
        }
    }
    pub fn sub(&self, o: &Big) -> Big {
        self.add(&o.neg())
    }
    pub fn mul(&self, o: &Big) -> Big {
        Big::mk(self.neg != o.neg, mul_mag(&self.mag, &o.mag))
    }
    /// Nolga tomon kesuvçi böliş (JS semantikasi); nolga böliş — None.
    pub fn divrem(&self, o: &Big) -> Option<(Big, Big)> {
        if o.is_zero() {
            return None;
        }
        let (q, r) = divrem_mag(&self.mag, &o.mag);
        Some((Big::mk(self.neg != o.neg, q), Big::mk(self.neg, r)))
    }
    pub fn pow(&self, e: &Big) -> Option<Big> {
        if e.neg {
            return None;
        }
        let mut n = e.to_f64() as u64;
        if n > 1_000_000 {
            return None;
        }
        let mut base = self.clone();
        let mut r = Big::from_i64(1);
        while n > 0 {
            if n & 1 == 1 {
                r = r.mul(&base);
            }
            n >>= 1;
            if n > 0 {
                base = base.mul(&base);
            }
        }
        Some(r)
    }
    pub fn shl(&self, n: i64) -> Big {
        if n < 0 {
            return self.shr(-n);
        }
        Big::mk(self.neg, shl_mag(&self.mag, n.min(1 << 20) as usize))
    }
    /// Arifmetik siljitiş (manfiy sonlar −∞ ga yaxlitlanadi).
    pub fn shr(&self, n: i64) -> Big {
        if n < 0 {
            return self.shl(-n);
        }
        let n = n as usize;
        if !self.neg {
            return Big::mk(false, shr_mag(&self.mag, n));
        }
        // -((|a| - 1) >> n) - 1
        let one = Big::from_i64(1);
        let a1 = Big::mk(false, self.mag.clone()).sub(&one);
        Big::mk(false, shr_mag(&a1.mag, n)).add(&one).neg()
    }
    /// Ikkilik töldiruvçi kodda w sözlik ifoda.
    fn twos(&self, w: usize) -> Vec<u32> {
        let mut m = self.mag.clone();
        m.resize(w, 0);
        if self.neg {
            for x in m.iter_mut() {
                *x = !*x;
            }
            let mut c = 1u64;
            for x in m.iter_mut() {
                let t = *x as u64 + c;
                *x = t as u32;
                c = t >> 32;
            }
        }
        m
    }
    fn from_twos(mut m: Vec<u32>) -> Big {
        let neg = m.last().is_some_and(|&t| t & 0x8000_0000 != 0);
        if neg {
            for x in m.iter_mut() {
                *x = !*x;
            }
            let mut c = 1u64;
            for x in m.iter_mut() {
                let t = *x as u64 + c;
                *x = t as u32;
                c = t >> 32;
            }
        }
        Big::mk(neg, m)
    }
    pub fn bitop(&self, o: &Big, op: u8) -> Big {
        let w = self.mag.len().max(o.mag.len()) + 1;
        let (a, b) = (self.twos(w), o.twos(w));
        let r: Vec<u32> = a.iter().zip(b.iter()).map(|(x, y)| match op {
            b'&' => x & y,
            b'|' => x | y,
            _ => x ^ y,
        }).collect();
        Big::from_twos(r)
    }
}

/// Yuklanişdagi self-test.
pub fn self_test() -> Result<usize, String> {
    let p = |s: &str| Big::parse(s).ok_or_else(|| alloc::format!("parse {}", s));
    let mut n = 0;
    let mut ok = |c: bool, m: &str| -> Result<(), String> {
        n += 1;
        if c { Ok(()) } else { Err(String::from(m)) }
    };
    let a = p("123456789012345678901234567890")?;
    let b = p("987654321098765432109876543210")?;
    ok(a.add(&b).to_string_radix(10) == "1111111110111111111011111111100", "qöşiş")?;
    ok(a.sub(&b).to_string_radix(10) == "-864197532086419753208641975320", "ayiriş")?;
    ok(a.mul(&b).to_string_radix(10) == "121932631137021795226185032733622923332237463801111263526900", "köpaytiriş")?;
    let (q, r) = b.divrem(&a).ok_or("böliş")?;
    ok(q.to_string_radix(10) == "8" && r.to_string_radix(10) == "9000000000900000000090", "böliş")?;
    ok(Big::from_i64(2).pow(&Big::from_i64(100)).ok_or("pow")?.to_string_radix(10) == "1267650600228229401496703205376", "2^100")?;
    ok(p("-7")?.divrem(&Big::from_i64(2)).map(|(q, r)| (q.to_string_radix(10), r.to_string_radix(10))) == Some((String::from("-3"), String::from("-1"))), "-7/2")?;
    ok(p("0xff")?.to_string_radix(10) == "255" && Big::from_i64(255).to_string_radix(16) == "ff", "radix")?;
    ok(p("-5")?.shr(1).to_string_radix(10) == "-3" && Big::from_i64(1).shl(70).to_string_radix(10) == "1180591620717411303424", "siljitiş")?;
    ok(p("-6")?.bitop(&Big::from_i64(3), b'&').to_string_radix(10) == "2" && p("-6")?.bitop(&Big::from_i64(3), b'|').to_string_radix(10) == "-5", "bit amallari")?;
    ok(Big::from_f64(1e20).map(|b| b.to_string_radix(10)) == Some(String::from("100000000000000000000")) && Big::from_f64(1.5).is_none(), "from_f64")?;
    Ok(n)
}
