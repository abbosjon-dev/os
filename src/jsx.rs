//! JS kutubxonasi yordamçilari: Intl (son va sana formatlari, taqqoslaş,
//! ko'plik qoidalari) va base64 (atob / btoa). Til: uz (asosiy), en, ru, de, fr…

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Intl.NumberFormat parametrlari.
#[derive(Clone, Default)]
pub struct NumOpts {
    pub style: u8, // 0 decimal, 1 currency, 2 percent, 3 unit
    pub currency: String,
    pub unit: String,
    pub min_fd: Option<u32>,
    pub max_fd: Option<u32>,
    pub grouping: bool,
    pub compact: bool,
}

fn lang(locale: &str) -> &str {
    let l = locale.split(['-', '_']).next().unwrap_or("");
    if l.is_empty() { "uz" } else { l }
}

/// Guruh va kasr ajratgiçlari.
fn seps(locale: &str) -> (&'static str, &'static str) {
    match lang(locale) {
        "en" | "ja" | "zh" | "ko" | "he" | "th" => (",", "."),
        "de" | "it" | "es" | "nl" | "pt" | "tr" | "id" | "da" => (".", ","),
        "ch" => ("'", "."),
        _ => ("\u{a0}", ","), // uz, ru, fr, pl, uk, kk, cs …
    }
}

fn pow10(n: u32) -> f64 {
    let mut p = 1.0;
    for _ in 0..n {
        p *= 10.0;
    }
    p
}

/// Sonni guruhlab yozish (kasr qismi min..max raqam).
pub fn group_num(n: f64, locale: &str, min_fd: u32, max_fd: u32, grouping: bool) -> String {
    if n.is_nan() {
        return String::from("NaN");
    }
    if n.is_infinite() {
        return String::from(if n < 0.0 { "-∞" } else { "∞" });
    }
    let (g, d) = seps(locale);
    let neg = n < 0.0;
    let a = if neg { -n } else { n };
    let p = pow10(max_fd);
    let r = (a * p + 0.5) as u128; // yaxlitlaş
    let int = r / p as u128;
    let mut frac = r % p as u128;
    let mut fd = max_fd;
    // ortiqça nollarni olib taşlaş (min_fd gaça)
    while fd > min_fd && frac % 10 == 0 {
        frac /= 10;
        fd -= 1;
    }
    let is = format!("{}", int);
    let mut out = String::new();
    if neg && (int > 0 || frac > 0) {
        out.push('-');
    }
    // uz/ru: 4 xonali sonlar guruhlanmaydi (1234 → "1234"), en: 1,234
    let min_group = if matches!(lang(locale), "en" | "de" | "it" | "es" | "nl" | "pt" | "tr" | "ja" | "zh" | "ko") { 4 } else { 5 };
    let do_group = grouping && is.len() >= min_group;
    for (k, c) in is.chars().enumerate() {
        if do_group && k > 0 && (is.len() - k) % 3 == 0 {
            out.push_str(g);
        }
        out.push(c);
    }
    if fd > 0 {
        out.push_str(d);
        out.push_str(&format!("{:0width$}", frac, width = fd as usize));
    }
    out
}

fn cur_symbol(code: &str, locale: &str) -> String {
    let l = lang(locale);
    String::from(match (code, l) {
        ("USD", "en") => "$",
        ("USD", _) => "$",
        ("EUR", _) => "€",
        ("GBP", _) => "£",
        ("JPY", _) => "¥",
        ("RUB", "ru") => "₽",
        ("RUB", _) => "RUB",
        ("UZS", "uz") => "soʻm",
        ("UZS", "ru") => "сўм",
        ("UZS", _) => "UZS",
        ("KZT", _) => "₸",
        ("TRY", _) => "₺",
        (c, _) => return String::from(c),
    })
}

/// Intl.NumberFormat.format
pub fn format_num(n: f64, locale: &str, o: &NumOpts) -> String {
    let l = lang(locale);
    let nbsp = "\u{a0}";
    match o.style {
        1 => {
            let fd = o.max_fd.unwrap_or(if o.currency == "JPY" { 0 } else { 2 });
            let s = group_num(n, locale, o.min_fd.unwrap_or(fd).min(fd), fd, o.grouping);
            let sym = cur_symbol(&o.currency, locale);
            if l == "en" || l == "ja" || l == "zh" {
                match s.strip_prefix('-') {
                    Some(r) => format!("-{}{}", sym, r),
                    None => format!("{}{}", sym, s),
                }
            } else {
                format!("{}{}{}", s, nbsp, sym)
            }
        }
        2 => {
            let fd = o.max_fd.unwrap_or(0);
            let s = group_num(n * 100.0, locale, o.min_fd.unwrap_or(0).min(fd), fd, o.grouping);
            if matches!(l, "ru" | "fr" | "de" | "uk" | "kk" | "cs" | "pl") {
                format!("{}{}%", s, nbsp)
            } else {
                format!("{}%", s)
            }
        }
        3 => {
            let fd = o.max_fd.unwrap_or(3);
            let s = group_num(n, locale, o.min_fd.unwrap_or(0).min(fd), fd, o.grouping);
            let u = match o.unit.as_str() {
                "kilometer" => "km",
                "meter" => "m",
                "kilogram" => "kg",
                "celsius" => "°C",
                "percent" => "%",
                "second" => "s",
                "kilobyte" => "kB",
                "megabyte" => "MB",
                "gigabyte" => "GB",
                u => u,
            };
            format!("{}{}{}", s, if u == "°C" || u == "%" { "" } else { " " }, u)
        }
        _ => {
            if o.compact {
                let (div, suf) = if n.abs() >= 1e9 {
                    (1e9, if l == "en" { "B" } else if l == "ru" { "\u{a0}млрд" } else { "\u{a0}mlrd" })
                } else if n.abs() >= 1e6 {
                    (1e6, if l == "en" { "M" } else if l == "ru" { "\u{a0}млн" } else { "\u{a0}mln" })
                } else if n.abs() >= 1e3 {
                    (1e3, if l == "en" { "K" } else if l == "ru" { "\u{a0}тыс." } else { "\u{a0}ming" })
                } else {
                    (1.0, "")
                };
                let v = n / div;
                let fd = if v.abs() < 10.0 && div > 1.0 { 1 } else { 0 };
                return format!("{}{}", group_num(v, locale, 0, fd, true), suf);
            }
            let fd = o.max_fd.unwrap_or(3).max(o.min_fd.unwrap_or(0));
            group_num(n, locale, o.min_fd.unwrap_or(0), fd, o.grouping)
        }
    }
}

const MONTHS_UZ: [&str; 12] = ["yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentabr", "oktabr", "noyabr", "dekabr"];
const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
const WDAYS_UZ: [&str; 7] = ["yakşanba", "duşanba", "seşanba", "çorşanba", "payşanba", "juma", "şanba"];
const WDAYS_EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const WDAYS_RU: [&str; 7] = ["воскресенье", "понедельник", "вторник", "среда", "четверг", "пятница", "суббота"];

/// Intl.DateTimeFormat parametrlari.
#[derive(Clone, Default)]
pub struct DateOpts {
    pub year: u8,    // 0 yöq, 1 numeric, 2 2-digit
    pub month: u8,   // 0 yöq, 1 numeric, 2 2-digit, 3 long, 4 short
    pub day: u8,     // 0 yöq, 1 numeric, 2 2-digit
    pub weekday: u8, // 0 yöq, 3 long, 4 short
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub h12: Option<bool>,
}

impl DateOpts {
    pub fn is_empty(&self) -> bool {
        self.year == 0 && self.month == 0 && self.day == 0 && self.weekday == 0 && self.hour == 0 && self.minute == 0 && self.second == 0
    }
}

/// Intl.DateTimeFormat.format: (yil, oy 1..12, kun, hafta kuni 0..6, soat, daqiqa, soniya).
pub fn format_date(t: (i64, u32, u32, u32, u32, u32, u32), locale: &str, o0: &DateOpts) -> String {
    let (y, mo, d, wd, h, mi, s) = t;
    let l = lang(locale);
    let mut o = o0.clone();
    if o.is_empty() {
        (o.year, o.month, o.day) = (1, 1, 1);
    }
    let two = |v: u32| format!("{:02}", v);
    let dnum = |v: u32, m: u8| if m == 2 { two(v) } else { format!("{}", v) };
    let yr = if o.year == 2 { format!("{:02}", y.rem_euclid(100)) } else { format!("{}", y) };
    let mut date = String::new();
    let mlong = o.month >= 3;
    if mlong {
        let short = o.month == 4;
        let mn = |a: &[&str; 12]| -> String {
            let m = a[(mo as usize + 11) % 12];
            if short { m.chars().take(3).collect() } else { String::from(m) }
        };
        date = match l {
            "en" => {
                let mut s = mn(&MONTHS_EN);
                if o.day > 0 {
                    s = format!("{} {}", s, d);
                }
                if o.year > 0 {
                    s = format!("{}{} {}", s, if o.day > 0 { "," } else { "" }, yr);
                }
                s
            }
            "ru" => {
                let mut s = String::new();
                if o.day > 0 {
                    s = format!("{} ", d);
                }
                s.push_str(&mn(&MONTHS_RU));
                if o.year > 0 {
                    s = format!("{} {} г.", s, yr);
                }
                s
            }
            _ => {
                let mut s = String::new();
                if o.day > 0 {
                    s = format!("{}-", d);
                }
                s.push_str(&mn(&MONTHS_UZ));
                if o.year > 0 {
                    s = format!("{}, {}", s, yr);
                }
                s
            }
        };
    } else if o.year > 0 || o.month > 0 || o.day > 0 {
        let mut parts: Vec<String> = Vec::new();
        let (sep, order): (&str, [u8; 3]) = match l {
            "en" if locale.contains("GB") => ("/", [0, 1, 2]),
            "en" => ("/", [1, 0, 2]),
            "ru" | "de" | "uk" | "kk" | "tr" | "pl" | "cs" => (".", [0, 1, 2]),
            "ja" | "zh" | "ko" | "sv" | "lt" => ("-", [2, 1, 0]),
            "fr" | "es" | "it" | "pt" => ("/", [0, 1, 2]),
            _ => ("/", [0, 1, 2]), // uz: kun/oy/yil
        };
        let pad = !matches!(l, "en" | "de") || locale.contains("GB");
        for k in order {
            match k {
                0 if o.day > 0 => parts.push(if pad { two(d) } else { dnum(d, o.day) }),
                1 if o.month > 0 => parts.push(if pad { two(mo) } else { dnum(mo, o.month) }),
                2 if o.year > 0 => parts.push(yr.clone()),
                _ => {}
            }
        }
        date = parts.join(sep);
    }
    if o.weekday > 0 {
        let w = match l {
            "en" => WDAYS_EN[wd as usize % 7],
            "ru" => WDAYS_RU[wd as usize % 7],
            _ => WDAYS_UZ[wd as usize % 7],
        };
        let w: String = if o.weekday == 4 { w.chars().take(3).collect() } else { String::from(w) };
        date = if date.is_empty() { w } else { format!("{}, {}", w, date) };
    }
    let mut time = String::new();
    if o.hour > 0 || o.minute > 0 || o.second > 0 {
        let h12 = o.h12.unwrap_or(l == "en");
        let hh = if h12 { if h % 12 == 0 { 12 } else { h % 12 } } else { h };
        time = if h12 { format!("{}", hh) } else { two(hh) };
        if o.minute > 0 || o.hour == 0 {
            time = format!("{}:{}", time, two(mi));
        }
        if o.second > 0 {
            time = format!("{}:{}", time, two(s));
        }
        if h12 {
            time = format!("{} {}", time, if h < 12 { "AM" } else { "PM" });
        }
    }
    match (date.is_empty(), time.is_empty()) {
        (false, false) => format!("{}, {}", date, time),
        (true, _) => time,
        (_, true) => date,
    }
}

/// Intl.Collator.compare: alifbo tartibi (registrsiz asos), numeric — raqamlar son sifatida.
pub fn collate(a: &str, b: &str, numeric: bool, base: bool) -> i32 {
    let key = |c: char| -> (u32, u32) {
        let low: char = c.to_lowercase().next().unwrap_or(c);
        // diakritikalar asos harf yonida: ş → s dan keyin, ç → c dan keyin, ö → o, ğ → g
        let (b, extra) = match low {
            'á' | 'à' | 'â' | 'ä' => ('a', 1),
            'ç' => ('c', 1),
            'é' | 'è' | 'ê' | 'ë' => ('e', 1),
            'ğ' => ('g', 1),
            'í' | 'ì' | 'ï' => ('i', 1),
            'ö' | 'ó' | 'ò' => ('o', 1),
            'ş' => ('s', 1),
            'ü' | 'ú' => ('u', 1),
            c => (c, 0),
        };
        (b as u32 * 4 + extra, if c.is_uppercase() { 1 } else { 0 })
    };
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0, 0);
    let mut tie = 0;
    while i < ca.len() && j < cb.len() {
        if numeric && ca[i].is_ascii_digit() && cb[j].is_ascii_digit() {
            let (s0, t0) = (i, j);
            while i < ca.len() && ca[i].is_ascii_digit() {
                i += 1;
            }
            while j < cb.len() && cb[j].is_ascii_digit() {
                j += 1;
            }
            let na: u128 = ca[s0..i].iter().collect::<String>().parse().unwrap_or(0);
            let nb: u128 = cb[t0..j].iter().collect::<String>().parse().unwrap_or(0);
            if na != nb {
                return if na < nb { -1 } else { 1 };
            }
            continue;
        }
        let (ka, kb) = (key(ca[i]), key(cb[j]));
        if ka.0 != kb.0 {
            return if ka.0 < kb.0 { -1 } else { 1 };
        }
        if tie == 0 && ka.1 != kb.1 && !base {
            tie = if ka.1 < kb.1 { -1 } else { 1 };
        }
        i += 1;
        j += 1;
    }
    if ca.len() - i != cb.len() - j {
        return if ca.len() - i < cb.len() - j { -1 } else { 1 };
    }
    tie
}

/// Intl.PluralRules.select
pub fn plural(n: f64, locale: &str, ordinal: bool) -> &'static str {
    let l = lang(locale);
    let i = n.abs() as u64;
    let int = n == (n as i64) as f64;
    if ordinal {
        if l == "en" {
            return match (i % 10, i % 100) {
                (1, x) if x != 11 => "one",
                (2, x) if x != 12 => "two",
                (3, x) if x != 13 => "few",
                _ => "other",
            };
        }
        return "other";
    }
    match l {
        "ru" | "uk" => {
            if !int {
                return "other";
            }
            match (i % 10, i % 100) {
                (1, x) if x != 11 => "one",
                (2..=4, x) if !(12..=14).contains(&x) => "few",
                _ => "many",
            }
        }
        "ja" | "zh" | "ko" => "other",
        _ => {
            if n == 1.0 { "one" } else { "other" }
        }
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for ch in data.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        for k in 0..4 {
            if k <= ch.len() {
                out.push(B64[((n >> (18 - 6 * k)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        let v = B64.iter().position(|&x| x == c).or(match c {
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        })? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}
