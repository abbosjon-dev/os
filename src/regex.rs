//! Doimiy ifodalar (RegExp) — noldan. Naqş → AST → buyruqlar dasturi; bajariş —
//! orqaga qaytuvçi (backtracking) VM, aniq stek bilan (yadro steki ösmaydi).
//! Qöllanadi: literal, `.`, `[a-z]`/`[^…]`, `\d \w \s \D \W \S \b \B`, `^ $`,
//! guruhlar `( )`, `(?: )`, nomli `(?<nom> )`, oldinga qaraş `(?= )` `(?! )`,
//! `|`, `* + ? {n} {n,} {n,m}` (va dangasa `*?` …), orqa havola `\1`.
//! Bayroqlar: i (registrsiz), m (köp qatorli ^ $), s (`.` yangi qatorni ham), g/y/u
//! (qidiruv mantiqi çaqiruvçida). Halokatli naqşlardan himoya — qadamlar çeklovi.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone)]
enum Item {
    R(char, char),
    D(bool), // \d (true) / \D (false)
    W(bool),
    S(bool),
}

#[derive(Clone)]
struct Cls {
    neg: bool,
    items: Vec<Item>,
}

#[derive(Clone)]
enum Node {
    Empty,
    Char(char),
    Any,
    Class(Cls),
    Bol,
    Eol,
    WordB(bool),
    Back(usize),
    Group(Option<usize>, Box<Node>),
    Look(bool, Box<Node>), // (inkor, ichki)
    Cat(Vec<Node>),
    Alt(Vec<Node>),
    Rep(Box<Node>, u32, Option<u32>, bool), // (tana, min, max, ochköz)
}

enum Inst {
    Char(char),
    Any,
    Class(Box<Cls>),
    Split(usize, usize),
    Jmp(usize),
    Save(usize),
    Prog(usize), // sikl tanasi böş moslaşsa — muvaffaqiyatsiz (cheksiz siklga qarşi)
    Bol,
    Eol,
    WordB(bool),
    Back(usize),
    Look(bool, usize, usize), // (inkor, boşi, oxiri — asosiy dastur davomi)
    Match,
}

pub struct Regex {
    prog: Vec<Inst>,
    pub groups: usize, // 0 — butun moslik, 1.. — guruhlar
    pub names: Vec<(String, usize)>,
    slots: usize,
    icase: bool,
    multi: bool,
    dotall: bool,
}

const MAX_STEPS: u32 = 2_000_000;
const MAX_PROG: usize = 20_000;

struct P<'a> {
    s: &'a [char],
    i: usize,
    groups: usize,
    names: Vec<(String, usize)>,
}

impl<'a> P<'a> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn alt(&mut self) -> Result<Node, String> {
        let mut v = alloc::vec![self.cat()?];
        while self.peek() == Some('|') {
            self.i += 1;
            v.push(self.cat()?);
        }
        Ok(if v.len() == 1 { v.pop().unwrap() } else { Node::Alt(v) })
    }
    fn cat(&mut self) -> Result<Node, String> {
        let mut v = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let a = self.atom()?;
            v.push(self.quant(a)?);
        }
        Ok(match v.len() {
            0 => Node::Empty,
            1 => v.pop().unwrap(),
            _ => Node::Cat(v),
        })
    }
    fn num(&mut self) -> Option<u32> {
        let st = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if st == self.i {
            return None;
        }
        self.s[st..self.i].iter().collect::<String>().parse().ok()
    }
    fn quant(&mut self, a: Node) -> Result<Node, String> {
        let (min, max) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => {
                let save = self.i;
                self.i += 1;
                let Some(n) = self.num() else {
                    self.i = save;
                    return Ok(a);
                };
                let m = if self.peek() == Some(',') {
                    self.i += 1;
                    if self.peek() == Some('}') { None } else { self.num() }
                } else {
                    Some(n)
                };
                if self.peek() != Some('}') {
                    self.i = save;
                    return Ok(a);
                }
                // self.i '}' da — quyida ötkaziladi
                if m.is_some_and(|m| m < n) {
                    return Err(String::from("{n,m}: m < n"));
                }
                (n.min(1000), m.map(|m| m.min(1000)))
            }
            _ => return Ok(a),
        };
        if matches!(a, Node::Bol | Node::Eol | Node::WordB(_) | Node::Look(..)) {
            return Err(String::from("takrorlab bölmaydigan element"));
        }
        self.i += 1;
        let greedy = if self.peek() == Some('?') {
            self.i += 1;
            false
        } else {
            true
        };
        Ok(Node::Rep(Box::new(a), min, max, greedy))
    }
    fn esc_char(&mut self, c: char) -> char {
        match c {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\u{b}',
            'f' => '\u{c}',
            '0' => '\0',
            'x' | 'u' => {
                let braces = c == 'u' && self.peek() == Some('{');
                if braces {
                    self.i += 1;
                }
                let want = if braces { 6 } else if c == 'x' { 2 } else { 4 };
                let st = self.i;
                while self.i - st < want && self.peek().is_some_and(|h| h.is_ascii_hexdigit()) {
                    self.i += 1;
                }
                if braces && self.peek() == Some('}') {
                    self.i += 1;
                }
                let h: String = self.s[st..self.i].iter().filter(|c| **c != '}').collect();
                u32::from_str_radix(&h, 16).ok().and_then(char::from_u32).unwrap_or(c)
            }
            c => c,
        }
    }
    fn atom(&mut self) -> Result<Node, String> {
        let c = self.peek().ok_or_else(|| String::from("naqş tugab qoldi"))?;
        self.i += 1;
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Bol,
            '$' => Node::Eol,
            '*' | '+' | '?' => return Err(String::from("takrorlaş belgisi oldida heç narsa yöq")),
            '[' => Node::Class(self.class()?),
            '(' => {
                let mut cap = true;
                let mut look = None;
                if self.peek() == Some('?') {
                    self.i += 1;
                    match self.peek() {
                        Some(':') => {
                            self.i += 1;
                            cap = false;
                        }
                        Some('=') | Some('!') => {
                            look = Some(self.peek() == Some('!'));
                            self.i += 1;
                        }
                        Some('<') if !matches!(self.s.get(self.i + 1), Some('=') | Some('!')) => {
                            self.i += 1;
                            let st = self.i;
                            while self.peek().is_some_and(|c| c != '>') {
                                self.i += 1;
                            }
                            let name: String = self.s[st..self.i].iter().collect();
                            self.i += 1;
                            self.names.push((name, self.groups + 1));
                        }
                        _ => return Err(String::from("(?<= … ) orqaga qaraş qöllanmaydi")),
                    }
                }
                let idx = if cap && look.is_none() {
                    self.groups += 1;
                    Some(self.groups)
                } else {
                    None
                };
                let inner = self.alt()?;
                if self.peek() != Some(')') {
                    return Err(String::from("')' yetişmaydi"));
                }
                self.i += 1;
                match look {
                    Some(neg) => Node::Look(neg, Box::new(inner)),
                    None => Node::Group(idx, Box::new(inner)),
                }
            }
            ')' => return Err(String::from("ortiqça ')'")),
            '\\' => {
                let e = self.peek().ok_or_else(|| String::from("'\\' bilan tugadi"))?;
                self.i += 1;
                match e {
                    'd' | 'D' => Node::Class(Cls { neg: false, items: alloc::vec![Item::D(e == 'd')] }),
                    'w' | 'W' => Node::Class(Cls { neg: false, items: alloc::vec![Item::W(e == 'w')] }),
                    's' | 'S' => Node::Class(Cls { neg: false, items: alloc::vec![Item::S(e == 's')] }),
                    'b' => Node::WordB(true),
                    'B' => Node::WordB(false),
                    '1'..='9' => {
                        self.i -= 1;
                        Node::Back(self.num().unwrap_or(1) as usize)
                    }
                    'k' if self.peek() == Some('<') => {
                        self.i += 1;
                        let st = self.i;
                        while self.peek().is_some_and(|c| c != '>') {
                            self.i += 1;
                        }
                        let name: String = self.s[st..self.i].iter().collect();
                        self.i += 1;
                        match self.names.iter().find(|(n, _)| *n == name) {
                            Some((_, g)) => Node::Back(*g),
                            None => return Err(String::from("\\k<…>: bunday guruh yöq")),
                        }
                    }
                    e => Node::Char(self.esc_char(e)),
                }
            }
            c => Node::Char(c),
        })
    }
    fn class(&mut self) -> Result<Cls, String> {
        let mut cls = Cls { neg: false, items: Vec::new() };
        if self.peek() == Some('^') {
            self.i += 1;
            cls.neg = true;
        }
        let mut first = true;
        loop {
            let c = self.peek().ok_or_else(|| String::from("']' yetişmaydi"))?;
            self.i += 1;
            if c == ']' && !first {
                break;
            }
            first = false;
            let lo = if c == '\\' {
                let e = self.peek().ok_or_else(|| String::from("']' yetişmaydi"))?;
                self.i += 1;
                match e {
                    'd' | 'D' => {
                        cls.items.push(Item::D(e == 'd'));
                        continue;
                    }
                    'w' | 'W' => {
                        cls.items.push(Item::W(e == 'w'));
                        continue;
                    }
                    's' | 'S' => {
                        cls.items.push(Item::S(e == 's'));
                        continue;
                    }
                    'b' => '\u{8}',
                    e => self.esc_char(e),
                }
            } else {
                c
            };
            if self.peek() == Some('-') && self.s.get(self.i + 1).is_some_and(|c| *c != ']') {
                self.i += 1;
                let mut hi = self.peek().unwrap();
                self.i += 1;
                if hi == '\\' {
                    let e = self.peek().unwrap_or('\\');
                    self.i += 1;
                    hi = self.esc_char(e);
                }
                if hi < lo {
                    return Err(String::from("[b-a]: oraliq teskari"));
                }
                cls.items.push(Item::R(lo, hi));
            } else {
                cls.items.push(Item::R(lo, lo));
            }
        }
        Ok(cls)
    }
}

struct C {
    prog: Vec<Inst>,
    slots: usize,
}

impl C {
    fn emit(&mut self, i: Inst) -> Result<usize, String> {
        if self.prog.len() >= MAX_PROG {
            return Err(String::from("naqş juda katta"));
        }
        self.prog.push(i);
        Ok(self.prog.len() - 1)
    }
    fn node(&mut self, n: &Node) -> Result<(), String> {
        match n {
            Node::Empty => {}
            Node::Char(c) => {
                self.emit(Inst::Char(*c))?;
            }
            Node::Any => {
                self.emit(Inst::Any)?;
            }
            Node::Class(c) => {
                self.emit(Inst::Class(Box::new(c.clone())))?;
            }
            Node::Bol => {
                self.emit(Inst::Bol)?;
            }
            Node::Eol => {
                self.emit(Inst::Eol)?;
            }
            Node::WordB(b) => {
                self.emit(Inst::WordB(*b))?;
            }
            Node::Back(g) => {
                self.emit(Inst::Back(*g))?;
            }
            Node::Group(idx, inner) => {
                if let Some(g) = idx {
                    self.emit(Inst::Save(2 * g))?;
                }
                self.node(inner)?;
                if let Some(g) = idx {
                    self.emit(Inst::Save(2 * g + 1))?;
                }
            }
            Node::Look(neg, inner) => {
                let at = self.emit(Inst::Look(*neg, 0, 0))?;
                self.node(inner)?;
                self.emit(Inst::Match)?;
                let end = self.prog.len();
                self.prog[at] = Inst::Look(*neg, at + 1, end);
            }
            Node::Cat(v) => {
                for x in v {
                    self.node(x)?;
                }
            }
            Node::Alt(v) => {
                // Split(a, next) a Jmp(end) Split(b, next) b Jmp(end) … oxirgi
                let mut jumps = Vec::new();
                for (k, x) in v.iter().enumerate() {
                    if k + 1 < v.len() {
                        let sp = self.emit(Inst::Split(0, 0))?;
                        self.node(x)?;
                        jumps.push(self.emit(Inst::Jmp(0))?);
                        let next = self.prog.len();
                        self.prog[sp] = Inst::Split(sp + 1, next);
                    } else {
                        self.node(x)?;
                    }
                }
                let end = self.prog.len();
                for j in jumps {
                    self.prog[j] = Inst::Jmp(end);
                }
            }
            Node::Rep(body, min, max, greedy) => {
                for _ in 0..*min {
                    self.node(body)?;
                }
                match max {
                    None => {
                        // L: Split(B, out)  B: Save(m) body Prog(m) Jmp L
                        let slot = self.slots;
                        self.slots += 1;
                        let l = self.emit(Inst::Split(0, 0))?;
                        self.emit(Inst::Save(slot))?;
                        self.node(body)?;
                        self.emit(Inst::Prog(slot))?;
                        self.emit(Inst::Jmp(l))?;
                        let out = self.prog.len();
                        self.prog[l] = if *greedy { Inst::Split(l + 1, out) } else { Inst::Split(out, l + 1) };
                    }
                    Some(m) => {
                        let mut splits = Vec::new();
                        for _ in *min..*m {
                            splits.push(self.emit(Inst::Split(0, 0))?);
                            self.node(body)?;
                        }
                        let out = self.prog.len();
                        for sp in splits {
                            self.prog[sp] = if *greedy { Inst::Split(sp + 1, out) } else { Inst::Split(out, sp + 1) };
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

enum Bt {
    Br(usize, usize),
    Cap(usize, Option<usize>),
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

impl Cls {
    fn matches(&self, c: char, icase: bool) -> bool {
        let hit = |c: char| {
            self.items.iter().any(|it| match it {
                Item::R(a, b) => *a <= c && c <= *b,
                Item::D(p) => c.is_ascii_digit() == *p,
                Item::W(p) => is_word(c) == *p,
                Item::S(p) => c.is_whitespace() == *p,
            })
        };
        let mut r = hit(c);
        if !r && icase {
            r = hit(fold(c)) || c.to_uppercase().next().is_some_and(&hit);
        }
        r != self.neg
    }
}

impl Regex {
    pub fn new(pat: &str, flags: &str) -> Result<Regex, String> {
        let s: Vec<char> = pat.chars().collect();
        let mut p = P { s: &s, i: 0, groups: 0, names: Vec::new() };
        let ast = p.alt()?;
        if p.i < s.len() {
            return Err(String::from("ortiqça ')'"));
        }
        let mut c = C { prog: Vec::new(), slots: 2 * (p.groups + 1) };
        c.emit(Inst::Save(0))?;
        c.node(&ast)?;
        c.emit(Inst::Save(1))?;
        c.emit(Inst::Match)?;
        for f in flags.chars() {
            if !"gimsuyd".contains(f) {
                return Err(alloc::format!("notanış bayroq '{}'", f));
            }
        }
        Ok(Regex {
            prog: c.prog,
            groups: p.groups,
            names: p.names,
            slots: c.slots,
            icase: flags.contains('i'),
            multi: flags.contains('m'),
            dotall: flags.contains('s'),
        })
    }

    /// `start` dan boşlab birinçi moslik (belgi indekslarida). Natija: har guruh uçun (boşi, oxiri).
    pub fn exec(&self, s: &[char], start: usize) -> Option<Vec<Option<(usize, usize)>>> {
        let mut budget = MAX_STEPS;
        let mut caps = alloc::vec![None; self.slots];
        for pos in start..=s.len() {
            for c in caps.iter_mut() {
                *c = None;
            }
            if self.run(s, 0, pos, &mut caps, &mut budget) {
                return Some((0..=self.groups).map(|g| caps[2 * g].zip(caps[2 * g + 1])).collect());
            }
            if budget == 0 {
                return None;
            }
        }
        None
    }

    /// Faqat aynan `pos` da (sticky / y bayrog'i).
    pub fn exec_at(&self, s: &[char], pos: usize) -> Option<Vec<Option<(usize, usize)>>> {
        let mut budget = MAX_STEPS;
        let mut caps = alloc::vec![None; self.slots];
        if pos <= s.len() && self.run(s, 0, pos, &mut caps, &mut budget) {
            return Some((0..=self.groups).map(|g| caps[2 * g].zip(caps[2 * g + 1])).collect());
        }
        None
    }

    fn run(&self, s: &[char], pc0: usize, pos0: usize, caps: &mut [Option<usize>], budget: &mut u32) -> bool {
        let mut stack: Vec<Bt> = Vec::new();
        let (mut pc, mut pos) = (pc0, pos0);
        let eq = |a: char, b: char| a == b || (self.icase && fold(a) == fold(b));
        loop {
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            let ok = match &self.prog[pc] {
                Inst::Char(c) => {
                    if pos < s.len() && eq(s[pos], *c) {
                        pos += 1;
                        pc += 1;
                        true
                    } else {
                        false
                    }
                }
                Inst::Any => {
                    if pos < s.len() && (self.dotall || !matches!(s[pos], '\n' | '\r' | '\u{2028}' | '\u{2029}')) {
                        pos += 1;
                        pc += 1;
                        true
                    } else {
                        false
                    }
                }
                Inst::Class(c) => {
                    if pos < s.len() && c.matches(s[pos], self.icase) {
                        pos += 1;
                        pc += 1;
                        true
                    } else {
                        false
                    }
                }
                Inst::Split(a, b) => {
                    stack.push(Bt::Br(*b, pos));
                    pc = *a;
                    true
                }
                Inst::Jmp(a) => {
                    pc = *a;
                    true
                }
                Inst::Save(n) => {
                    stack.push(Bt::Cap(*n, caps[*n]));
                    caps[*n] = Some(pos);
                    pc += 1;
                    true
                }
                Inst::Prog(n) => {
                    if caps[*n] == Some(pos) {
                        false
                    } else {
                        pc += 1;
                        true
                    }
                }
                Inst::Bol => {
                    let r = pos == 0 || (self.multi && s[pos - 1] == '\n');
                    pc += 1;
                    r
                }
                Inst::Eol => {
                    let r = pos == s.len() || (self.multi && s[pos] == '\n');
                    pc += 1;
                    r
                }
                Inst::WordB(want) => {
                    let a = pos > 0 && is_word(s[pos - 1]);
                    let b = pos < s.len() && is_word(s[pos]);
                    pc += 1;
                    (a != b) == *want
                }
                Inst::Back(g) => match (caps.get(2 * g).copied().flatten(), caps.get(2 * g + 1).copied().flatten()) {
                    (Some(a), Some(b)) if b >= a => {
                        let n = b - a;
                        if pos + n <= s.len() && (0..n).all(|k| eq(s[pos + k], s[a + k])) {
                            pos += n;
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    _ => {
                        pc += 1;
                        true
                    }
                },
                Inst::Look(neg, st, end) => {
                    let mut c2 = caps.to_vec();
                    let m = self.run(s, *st, pos, &mut c2, budget);
                    if m != *neg {
                        if m {
                            // ijobiy qaraşdagi guruhlar saqlanadi (qaytariş uçun eski qiymatlar stekka)
                            for (k, v) in c2.into_iter().enumerate() {
                                if caps[k] != v {
                                    stack.push(Bt::Cap(k, caps[k]));
                                    caps[k] = v;
                                }
                            }
                        }
                        pc = *end;
                        true
                    } else {
                        false
                    }
                }
                Inst::Match => return true,
            };
            if !ok {
                loop {
                    match stack.pop() {
                        None => return false,
                        Some(Bt::Cap(n, v)) => caps[n] = v,
                        Some(Bt::Br(p, q)) => {
                            pc = p;
                            pos = q;
                            break;
                        }
                    }
                }
            }
        }
    }
}

/// Öz-özini sinaş (yuklanişda).
pub fn self_test() -> Result<usize, String> {
    // (naqş, bayroqlar, matn, kutilgan: butun moslik va guruhlar "|" bilan, yoki "-" — moslik yöq)
    let cases: &[(&str, &str, &str, &str)] = &[
        ("a+b", "", "xxaaab", "aaab"),
        ("(\\d+)-(\\d+)", "", "tel 12-345", "12-345|12|345"),
        ("^\\w+@\\w+\\.uz$", "", "ali@zamin.uz", "ali@zamin.uz"),
        ("colou?r", "", "color", "color"),
        ("a.c", "", "a\nc", "-"),
        ("a.c", "s", "a\nc", "a\nc"),
        ("SALOM", "i", "salom dunyo", "salom"),
        ("[^aeiou\\s]+", "", "aei xyz", "xyz"),
        ("(a|ab)(c|bcd)(d*)", "", "abcd", "abcd|a|bcd|"),
        ("<.+?>", "", "<b>x</b>", "<b>"),
        ("x{2,3}", "", "xxxxx", "xxx"),
        ("(\\w)\\1", "", "abccd", "cc|c"),
        ("\\bdun", "", "ydun dunyo", "dun"),
        ("q(?=u)", "", "qa qu", "q"),
        ("\\d+(?!px)", "", "12px 34em", "1"),
        ("^b", "m", "a\nb", "b"),
        ("(a*)*b", "", "aaac", "-"),
        ("(?<yil>\\d{4})-(?<oy>\\d\\d)", "", "2026-12", "2026-12|2026|12"),
        ("[а-я]+", "i", "Salom МИР", "МИР"),
        ("(?:ab)+", "", "ababx", "abab"),
    ];
    let mut n = 0;
    for &(pat, fl, text, want) in cases {
        let re = Regex::new(pat, fl).map_err(|e| alloc::format!("/{}/: {}", pat, e))?;
        let s: Vec<char> = text.chars().collect();
        let got = match re.exec(&s, 0) {
            None => String::from("-"),
            Some(g) => g
                .iter()
                .map(|x| x.map(|(a, b)| s[a..b].iter().collect::<String>()).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("|"),
        };
        if got != want {
            return Err(alloc::format!("/{}/{} '{}' → '{}' (kutilgan '{}')", pat, fl, text, got, want));
        }
        n += 1;
    }
    // xato naqşlar
    for bad in ["(a", "a)", "[b-a]", "*a", "a{3,1}"] {
        if Regex::new(bad, "").is_ok() {
            return Err(alloc::format!("/{}/ xato deb topilmadi", bad));
        }
        n += 1;
    }
    Ok(n)
}
