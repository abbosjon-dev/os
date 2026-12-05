//! JavaScript interpretatori — noldan (ES5/ES6 kiçik qismi).
//! Leksik tahlil → AST → daraxt böyiça bajariş. Qöllanadi: let/const/var,
//! funksiyalar (deklaratsiya, ifoda, strelkali), yopilmalar (closures), if/else,
//! for/while/do, for…of/in, break/continue, try/catch/throw, ?:, &&/||/??,
//! satr/son/massiv/obyekt, shablon satrlar `${…}`, Math, Date, JSON.stringify,
//! DOM: document.getElementById/querySelector/write/title, element.textContent/
//! innerHTML/style/onclick/addEventListener, console.log, alert, setTimeout/
//! setInterval. Cheksiz sikldan himoya — qadamlar çeklovi.

use crate::html::Doc;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

// ---------------- Leksik tahlil ----------------

#[derive(Clone, PartialEq, Debug)]
enum Tok {
    Num(f64),
    Big(String), // 123n
    Str(String),
    Tmpl(String),
    Re(String, String), // /naqş/bayroqlar
    Id(String),
    P(&'static str),
    Eof,
}

const PUNCT: [&str; 60] = [
    ">>>=", ">>>", "<<=", ">>=", "<<", ">>", "&=", "|=", "^=", "??=", "||=", "&&=", "===", "!==", "**=", "...", "**", "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "++", "--", "+=", "-=", "*=", "/=", "%=",
    "?.", "{", "}", "(", ")", "[", "]", ";", ",", ".", "<", ">", "+", "-", "*", "/", "%", "=", "!", "?", ":", "&", "|", "^",
    "~", "<<", ">>", "@",
];

/// '/' bu yerda böliş emas, RegExp boşlanişi bölişi mumkinmi (oldingi leksemaga qarab)?
fn regex_allowed(prev: Option<&Tok>) -> bool {
    match prev {
        None => true,
        Some(Tok::Num(_) | Tok::Big(_) | Tok::Str(_) | Tok::Tmpl(_) | Tok::Re(..) | Tok::Eof) => false,
        Some(Tok::Id(k)) => matches!(k.as_str(), "return" | "typeof" | "case" | "in" | "of" | "new" | "delete" | "void" | "throw" | "else" | "do" | "instanceof" | "await" | "yield"),
        Some(Tok::P(p)) => !matches!(*p, ")" | "]" | "}" | "++" | "--"),
    }
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let b: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if c == '/' && regex_allowed(out.last()) {
            // doimiy ifoda literali: /…/bayroqlar
            let mut j = i + 1;
            let mut in_cls = false;
            let mut body = String::new();
            loop {
                let Some(&d) = b.get(j) else { return Err(String::from("RegExp: '/' yopilmagan")) };
                if d == '\n' {
                    return Err(String::from("RegExp: '/' yopilmagan"));
                }
                if d == '\\' {
                    body.push(d);
                    if let Some(&e) = b.get(j + 1) {
                        body.push(e);
                    }
                    j += 2;
                    continue;
                }
                if d == '[' {
                    in_cls = true;
                } else if d == ']' {
                    in_cls = false;
                } else if d == '/' && !in_cls {
                    break;
                }
                body.push(d);
                j += 1;
            }
            j += 1;
            let st = j;
            while j < b.len() && b[j].is_ascii_alphabetic() {
                j += 1;
            }
            out.push(Tok::Re(body, b[st..j].iter().collect()));
            i = j;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            let st = i;
            if c == '0' && i + 1 < b.len() && (b[i + 1] == 'x' || b[i + 1] == 'X') {
                i += 2;
                let h0 = i;
                while i < b.len() && b[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let h: String = b[h0..i].iter().collect();
                if i < b.len() && b[i] == 'n' {
                    i += 1;
                    out.push(Tok::Big(format!("0x{}", h)));
                    continue;
                }
                out.push(Tok::Num(u64::from_str_radix(&h, 16).unwrap_or(0) as f64));
                continue;
            }
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.' || b[i] == '_') {
                i += 1;
            }
            let mut e = 0i32;
            let mut frac: String = b[st..i].iter().filter(|c| **c != '_').collect();
            if i < b.len() && (b[i] == 'e' || b[i] == 'E') {
                i += 1;
                let neg = i < b.len() && b[i] == '-';
                if i < b.len() && (b[i] == '-' || b[i] == '+') {
                    i += 1;
                }
                let e0 = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                let es: String = b[e0..i].iter().collect();
                e = es.parse().unwrap_or(0);
                if neg {
                    e = -e;
                }
            }
            if i < b.len() && b[i] == 'n' && e == 0 && !frac.contains('.') {
                i += 1;
                out.push(Tok::Big(frac));
                continue;
            }
            if frac.ends_with('.') {
                frac.pop();
            }
            let mut v = parse_num(&frac).unwrap_or(f64::NAN);
            if e != 0 {
                v *= powi(10.0, e);
            }
            out.push(Tok::Num(v));
            continue;
        }
        if c == '"' || c == '\'' || c == '`' {
            let q = c;
            i += 1;
            let mut s = String::new();
            while i < b.len() && b[i] != q {
                if b[i] == '\\' && i + 1 < b.len() {
                    i += 1;
                    if q == '`' {
                        // shablonda xom qoldiramiz (keyin yeçiladi)
                        s.push('\\');
                        s.push(b[i]);
                        i += 1;
                        continue;
                    }
                    s.push(match b[i] {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        'u' if i + 4 < b.len() => {
                            let h: String = b[i + 1..i + 5].iter().collect();
                            i += 4;
                            char::from_u32(u32::from_str_radix(&h, 16).unwrap_or(63)).unwrap_or('?')
                        }
                        x => x,
                    });
                    i += 1;
                    continue;
                }
                s.push(b[i]);
                i += 1;
            }
            i += 1;
            out.push(if q == '`' { Tok::Tmpl(s) } else { Tok::Str(s) });
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '$' || (c == '#' && b.get(i + 1).is_some_and(|x| x.is_alphabetic() || *x == '_')) {
            let st = i;
            i += 1;
            while i < b.len() && (b[i].is_alphanumeric() || b[i] == '_' || b[i] == '$') {
                i += 1;
            }
            out.push(Tok::Id(b[st..i].iter().collect()));
            continue;
        }
        let rest: String = b[i..(i + 3).min(b.len())].iter().collect();
        match PUNCT.iter().find(|p| rest.starts_with(**p)) {
            Some(p) => {
                out.push(Tok::P(p));
                i += p.chars().count();
            }
            None => return Err(format!("Notanış belgi: {}", c)),
        }
    }
    out.push(Tok::Eof);
    Ok(out)
}

fn powi(b: f64, e: i32) -> f64 {
    let mut r = 1.0;
    for _ in 0..e.unsigned_abs() {
        r *= b;
    }
    if e < 0 { 1.0 / r } else { r }
}

fn parse_num(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if s == "Infinity" {
        return Some(if neg { f64::NEG_INFINITY } else { f64::INFINITY });
    }
    let (ip, fp) = s.split_once('.').unwrap_or((s, ""));
    if !ip.chars().all(|c| c.is_ascii_digit()) || !fp.chars().all(|c| c.is_ascii_digit()) || (ip.is_empty() && fp.is_empty()) {
        return None;
    }
    let mut v = 0f64;
    for c in ip.bytes() {
        v = v * 10.0 + (c - b'0') as f64;
    }
    let mut sc = 0.1;
    for c in fp.bytes() {
        v += (c - b'0') as f64 * sc;
        sc *= 0.1;
    }
    Some(if neg { -v } else { v })
}

// ---------------- AST ----------------

#[derive(Clone)]
enum TPart {
    S(String),
    E(Expr),
}

/// Obyekt literalidagi maxsus kalitlar: `...o` va `[k]: v`.
const OBJ_SPREAD: &str = "\u{0}...";
const OBJ_COMPUTED: &str = "\u{0}[]";

#[derive(Clone)]
enum Expr {
    Num(f64),
    Big(Rc<crate::bigint::Big>),
    Str(Rc<str>),
    Tmpl(Vec<TPart>),
    Bool(bool),
    Null,
    Undef,
    Id(String),
    Arr(Vec<Expr>),
    Obj(Vec<(String, Expr)>),
    Fun(Rc<FDef>),
    Un(&'static str, Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Assign(&'static str, Box<Expr>, Box<Expr>),
    Upd(bool, bool, Box<Expr>), // (prefiks, oşiriş)
    Call(Box<Expr>, Vec<Expr>),
    Mem(Box<Expr>, String),
    Idx(Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    New(Box<Expr>, Vec<Expr>),
    Spread(Box<Expr>),
    Await(Box<Expr>),
    Yield(Option<Box<Expr>>, bool), // (qiymat, yield* — delegatsiya)
    Class(Rc<ClassDef>),
    Re(Rc<str>, Rc<str>),
}

#[derive(Clone)]
enum Stmt {
    Var(Vec<(Expr, Option<Expr>)>), // nom yoki destrukturlaş namunasi
    Expr(Expr),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    DoWhile(Box<Stmt>, Expr),
    For(Option<Box<Stmt>>, Option<Expr>, Option<Expr>, Box<Stmt>),
    ForOf(Expr, Expr, Box<Stmt>, bool), // true — of, false — in
    ForAwait(Expr, Expr, Box<Stmt>),    // for await (x of …)
    Switch(Expr, Vec<(Option<Expr>, Vec<Stmt>)>),
    Block(Vec<Stmt>),
    Ret(Option<Expr>),
    Break,
    Cont,
    BreakL(Rc<str>),
    ContL(Rc<str>),
    Label(Rc<str>, Box<Stmt>),
    Import(Rc<str>, Vec<(String, String)>),               // manba, (import nomi | "*" | "default", mahalliy nom)
    Export(Box<Stmt>),                                    // export const / function / class …
    ExportNames(Vec<(String, String)>, Option<Rc<str>>),  // export { a, b as c } [from …]; ("*", nom) — export * [as nom]
    ExportDefault(Expr),
    ExportDefaultDecl(Box<Stmt>, String),                 // export default function f / class A
    Fun(String, Rc<FDef>),
    Try(Vec<Stmt>, Option<(String, Vec<Stmt>)>, Vec<Stmt>),
    Throw(Expr),
    Empty,
}

pub struct FDef {
    params: Vec<Expr>, // Id | namuna | Assign("=") — standart | Spread — qolgani
    body: Vec<Stmt>,
    expr: Option<Expr>, // strelkali funksiya: qisqa tana
    is_async: core::cell::Cell<bool>,
    arrow: bool, // strelkali: o'z this/arguments i yöq
    is_gen: core::cell::Cell<bool>, // function* — generator
}

/// class ta'rifi (tahlilçi natijasi).
pub struct ClassDef {
    name: Option<String>,
    parent: Option<Expr>,
    ctor: Option<Rc<FDef>>,
    methods: Vec<(String, u8, bool, Rc<FDef>)>, // (nom, 0 metod/1 get/2 set, static, funksiya)
    init: Option<Rc<FDef>>,                     // nusxa maydonlari: this.x = …
    sinit: Option<Rc<FDef>>,                    // static maydonlar
}

// Obyektdagi yaşirin kalitlar (Object.keys, JSON, for…in da körinmaydi).
const K_PROTO: &str = "\u{0}proto";
const K_CLASS: &str = "\u{0}class";
const K_CTOR: &str = "\u{0}ctor";
const K_INIT: &str = "\u{0}init";
const K_SUPER: &str = "\u{0}super";
const K_CLS_VAR: &str = "\u{0}cls";
const K_RE: &str = "\u{0}re";
const K_MAP: &str = "\u{0}map";
const K_SET: &str = "\u{0}set";
const K_MK: &str = "\u{0}mk";
const K_MV: &str = "\u{0}mv";
const K_PTGT: &str = "\u{0}ptgt"; // Proxy nişoni
const K_PHND: &str = "\u{0}phnd"; // Proxy işlovçisi
const K_WREF: &str = "\u{0}wref";

/// Proxy bölsa: (nişon, işlovçi).
fn proxy_parts(v: &Value) -> Option<(Value, Value)> {
    let Value::Obj(o) = v else { return None };
    Some((own(o, K_PTGT)?, own(o, K_PHND)?))
}

/// Xossa kaliti (satr) → JS qiymati (belgi kalitlari Symbol ga qaytadi).
fn key_val(k: &str) -> Value {
    if let Some(r) = k.strip_prefix("\u{0}@") {
        return Value::Sym(Rc::new((String::from(k), if r.starts_with('#') { String::new() } else { format!("Symbol.{}", r) })));
    }
    Value::str(k)
}

/// createElement bilan yaratilgan va hujjatga qöşilgan obyekt — hujjat elementi.
fn vel_bound(o: &Rc<RefCell<Vec<(String, Value)>>>) -> Option<usize> {
    let b = o.borrow();
    if !b.first().is_some_and(|(k, _)| k == "__tag") {
        return None;
    }
    b.iter().find(|(k, _)| k == "__el").and_then(|(_, v)| if let Value::Num(n) = v { Some(*n as usize) } else { None })
}

/// Qiymat — hujjat elementi (yoki unga bog'langan obyekt).
fn as_el(v: &Value) -> Option<usize> {
    match v {
        Value::Elem(i) => Some(*i),
        Value::Obj(o) => vel_bound(o),
        _ => None,
    }
}

/// dataKalit → data-kalit
fn kebab(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if c.is_ascii_uppercase() {
            o.push('-');
            o.push(c.to_ascii_lowercase());
        } else {
            o.push(c);
        }
    }
    o
}

/// data-kalit-nomi → kalitNomi
fn camel(s: &str) -> String {
    let mut o = String::new();
    let mut up = false;
    for c in s.chars() {
        if c == '-' {
            up = true;
        } else if up {
            o.push(c.to_ascii_uppercase());
            up = false;
        } else {
            o.push(c);
        }
    }
    o
}

/// Eski keyCode qiymati.
fn key_code(key: &str) -> f64 {
    match key {
        "Enter" => 13.0,
        "Backspace" => 8.0,
        "Tab" => 9.0,
        "Escape" => 27.0,
        " " => 32.0,
        "ArrowLeft" => 37.0,
        "ArrowUp" => 38.0,
        "ArrowRight" => 39.0,
        "ArrowDown" => 40.0,
        "Delete" => 46.0,
        "Home" => 36.0,
        "End" => 35.0,
        "PageUp" => 33.0,
        "PageDown" => 34.0,
        k => match k.chars().next() {
            Some(c) if k.chars().count() == 1 && c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u32 as f64,
            _ => 0.0,
        },
    }
}

/// Hodisa obyekti (birinçi kalit — belgi; metodlar get orqali).
fn new_event(props: Vec<(String, Value)>, now: u64) -> Value {
    let mut v: Vec<(String, Value)> = alloc::vec![(String::from("\u{0}ev"), Value::Bool(true))];
    v.extend(props);
    for (k, d) in [("defaultPrevented", Value::Bool(false)), ("eventPhase", Value::Num(0.0)), ("target", Value::Null), ("currentTarget", Value::Null), ("timeStamp", Value::Num(now as f64)), ("composed", Value::Bool(false))] {
        if !v.iter().any(|(x, _)| x == k) {
            v.push((String::from(k), d));
        }
    }
    Value::Obj(Rc::new(RefCell::new(v)))
}

/// Bir xil funksiyami (removeEventListener uçun).
fn same_fn(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Func(x, ex), Value::Func(y, ey)) => Rc::ptr_eq(x, y) && Rc::ptr_eq(ex, ey),
        (Value::Obj(x), Value::Obj(y)) => Rc::ptr_eq(x, y),
        (Value::Native(x, tx), Value::Native(y, ty)) => x == y && same_node(tx, ty),
        _ => false,
    }
}

/// Ikki qiymat — bitta tugunmi (obyekt ko'rsatkiçi yoki element raqami).
fn same_node(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Obj(x), Value::Obj(y)) => Rc::ptr_eq(x, y),
        _ => matches!((as_el(a), as_el(b)), (Some(x), Some(y)) if x == y),
    }
}

/// Klonlangan HTML dan bog'laş belgilarini olib taşlaş.
fn strip_zv(h: &str) -> String {
    let mut out = String::new();
    let mut rest = h;
    while let Some(p) = rest.find(" data-zv=\"") {
        out.push_str(&rest[..p]);
        let after = &rest[p + 10..];
        rest = after.find('"').map(|q| &after[q + 1..]).unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// HTMLMediaElement xossalari / metodlari (<video>).
fn is_media_key(k: &str) -> bool {
    matches!(
        k,
        "play" | "pause" | "load" | "canPlayType" | "fastSeek" | "currentTime" | "duration" | "paused" | "ended" | "muted" | "volume" | "loop" | "autoplay" | "controls" | "videoWidth" | "videoHeight" | "readyState" | "networkState" | "currentSrc" | "src" | "poster" | "playbackRate" | "defaultPlaybackRate" | "error"
    )
}

/// Hujjat elementining öz xossasi (custom element nusxasiga emas, elementga yoziladi).
fn is_dom_key(k: &str) -> bool {
    matches!(
        k,
        "textContent" | "innerText" | "innerHTML" | "outerHTML" | "className" | "id" | "hidden" | "width" | "height" | "value" | "checked" | "src" | "href" | "title" | "alt" | "name" | "type" | "placeholder" | "lang" | "dir" | "role" | "rel" | "target" | "htmlFor" | "style" | "classList" | "dataset" | "children" | "childNodes" | "parentNode" | "parentElement" | "firstChild" | "lastChild" | "firstElementChild" | "lastElementChild" | "nextElementSibling" | "previousElementSibling" | "tagName" | "nodeName" | "nodeType" | "isConnected" | "shadowRoot" | "attributes"
    ) || (k.starts_with("on") && k.len() > 2 && k[2..].chars().all(|c| c.is_ascii_lowercase()))
}

fn text_node(t: &str) -> Value {
    Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("__text"), Value::str(t))])))
}

/// Bog'lanmagan tugunlar daraxtining çuqur nusxasi (tinglovçilarsiz).
fn clone_vel(v: &Value) -> Value {
    let Value::Obj(o) = v else { return v.clone() };
    let mut out: Vec<(String, Value)> = Vec::new();
    for (k, x) in o.borrow().iter() {
        match k.as_str() {
            "__ls" | "__el" => {}
            "__kids" => {
                let kids = match x {
                    Value::Arr(a) => a.borrow().iter().map(clone_vel).collect(),
                    _ => Vec::new(),
                };
                out.push((k.clone(), Value::Arr(Rc::new(RefCell::new(kids)))));
            }
            "style" | "dataset" | "__attrs" => {
                let c = match x {
                    Value::Obj(s) => Value::Obj(Rc::new(RefCell::new(s.borrow().clone()))),
                    v => v.clone(),
                };
                out.push((k.clone(), c));
            }
            _ => out.push((k.clone(), x.clone())),
        }
    }
    Value::Obj(Rc::new(RefCell::new(out)))
}

type KidList = Rc<RefCell<Vec<Value>>>;

/// HTML matnidan bog'lanmagan tugunlar daraxti (template, innerHTML yaratilgan elementda).
fn html_to_vel(src: &str) -> Vec<Value> {
    let b = src.as_bytes();
    let mut root: Vec<Value> = Vec::new();
    let mut stack: Vec<(String, KidList)> = Vec::new();
    let mut i = 0;
    fn push(root: &mut Vec<Value>, stack: &[(String, KidList)], v: Value) {
        match stack.last() {
            Some((_, k)) => k.borrow_mut().push(v),
            None => root.push(v),
        }
    }
    let mut guard = 0;
    while i < b.len() && guard < 200_000 {
        guard += 1;
        if b[i] == b'<' {
            let rest = &src[i..];
            if rest.starts_with("<!--") {
                i = rest.find("-->").map(|x| i + x + 3).unwrap_or(b.len());
                continue;
            }
            if rest.starts_with("</") {
                let end = rest.find('>').map(|x| i + x).unwrap_or(b.len());
                let name = src[i + 2..end].trim().to_ascii_lowercase();
                if let Some(p) = stack.iter().rposition(|(t, _)| *t == name) {
                    stack.truncate(p);
                }
                i = (end + 1).min(b.len());
                continue;
            }
            if rest.starts_with("<!") {
                i = rest.find('>').map(|x| i + x + 1).unwrap_or(b.len());
                continue;
            }
            let mut j = i + 1;
            while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' && b[j] != b'/' {
                j += 1;
            }
            let name = src[i + 1..j].to_ascii_lowercase();
            if name.is_empty() || !name.as_bytes()[0].is_ascii_alphabetic() {
                push(&mut root, &stack, text_node("<"));
                i += 1;
                continue;
            }
            let mut attrs: Vec<(String, String)> = Vec::new();
            let mut self_close = false;
            loop {
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j >= b.len() {
                    break;
                }
                if b[j] == b'>' {
                    j += 1;
                    break;
                }
                if b[j] == b'/' {
                    self_close = true;
                    j += 1;
                    continue;
                }
                let s0 = j;
                while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'=' && b[j] != b'>' && b[j] != b'/' {
                    j += 1;
                }
                let an = src[s0..j].to_ascii_lowercase();
                let mut av = String::new();
                if j < b.len() && b[j] == b'=' {
                    j += 1;
                    if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
                        let q = b[j];
                        let st = j + 1;
                        let en = b[st..].iter().position(|&c| c == q).map(|x| st + x).unwrap_or(b.len());
                        av = crate::html::decode_entities(&src[st..en]);
                        j = (en + 1).min(b.len());
                    } else {
                        let st = j;
                        while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                            j += 1;
                        }
                        av = crate::html::decode_entities(&src[st..j]);
                    }
                }
                if !an.is_empty() {
                    attrs.push((an, av));
                } else if j == s0 {
                    j += 1;
                }
            }
            i = j;
            if matches!(name.as_str(), "li" | "p" | "option" | "td" | "th" | "tr" | "dt" | "dd") && stack.last().is_some_and(|(t, _)| *t == name) {
                stack.pop();
            }
            let kids: KidList = Rc::new(RefCell::new(Vec::new()));
            let mut fields: Vec<(String, Value)> = alloc::vec![(String::from("__tag"), Value::str(&name))];
            let mut other: Vec<(String, Value)> = Vec::new();
            let mut id = String::new();
            let mut cls = String::new();
            for (k, v) in attrs {
                match k.as_str() {
                    "id" => id = v,
                    "class" => cls = v,
                    _ => other.push((k, Value::str(&v))),
                }
            }
            fields.push((String::from("className"), Value::str(&cls)));
            fields.push((String::from("id"), Value::str(&id)));
            if !other.is_empty() {
                fields.push((String::from("__attrs"), Value::Obj(Rc::new(RefCell::new(other)))));
            }
            if matches!(name.as_str(), "script" | "style" | "textarea" | "title") && !self_close {
                let close = alloc::format!("</{}", name);
                let low = src[i..].to_ascii_lowercase();
                let e = low.find(&close).map(|x| i + x).unwrap_or(b.len());
                fields.push((String::from("innerHTML"), Value::str(&src[i..e])));
                fields.push((String::from("__kids"), Value::Arr(kids)));
                push(&mut root, &stack, Value::Obj(Rc::new(RefCell::new(fields))));
                i = src[e..].find('>').map(|x| e + x + 1).unwrap_or(b.len());
                continue;
            }
            fields.push((String::from("__kids"), Value::Arr(kids.clone())));
            push(&mut root, &stack, Value::Obj(Rc::new(RefCell::new(fields))));
            if !self_close && !crate::html::is_void(&name) && stack.len() < 256 {
                stack.push((name, kids));
            }
        } else {
            let e = src[i..].find('<').map(|x| i + x).unwrap_or(b.len());
            let t = crate::html::decode_entities(&src[i..e]);
            if !t.is_empty() {
                push(&mut root, &stack, text_node(&t));
            }
            i = e;
        }
    }
    root
}

/// Shadow uslublarini xost tegiga cheklaş: `.a {}` → `teg .a {}`, `:host` → `teg`.
pub fn scope_css(css: &str, tag: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let sel = rest[..open].trim();
        let mut depth = 0;
        let mut close = rest.len();
        for (k, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + k;
                        break;
                    }
                }
                _ => {}
            }
        }
        let body = &rest[open + 1..close.min(rest.len())];
        if sel.starts_with('@') {
            if sel.starts_with("@media") || sel.starts_with("@supports") {
                out.push_str(&format!("{}{{{}}}", sel, scope_css(body, tag)));
            } else {
                out.push_str(&format!("{}{{{}}}", sel, body));
            }
        } else {
            let parts: Vec<String> = sel
                .split(',')
                .map(|p| {
                    let p = p.trim();
                    if let Some(r) = p.strip_prefix(":host(") {
                        let (inner, after) = r.split_once(')').unwrap_or((r, ""));
                        format!("{}{}{}", tag, inner, after)
                    } else if let Some(r) = p.strip_prefix(":host") {
                        format!("{}{}", tag, r)
                    } else if let Some(r) = p.strip_prefix("::slotted(") {
                        format!("{} {}", tag, r.trim_end_matches(')'))
                    } else {
                        format!("{} {}", tag, p)
                    }
                })
                .collect();
            out.push_str(&format!("{}{{{}}}", parts.join(","), body));
        }
        rest = rest.get(close + 1..).unwrap_or("");
    }
    out
}

/// <slot name=x> → slot="x" li yorug' bolalar; nomsiz <slot> → qolganlari (yoki zaxira tarkib).
fn fill_slots(html: &str, light: &[(String, String)], ltext: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    let mut used = alloc::vec![false; light.len()];
    let mut default_at: Option<usize> = None;
    let mut default_fallback = String::new();
    while let Some(a) = rest.find("<slot") {
        out.push_str(&rest[..a]);
        let after = &rest[a..];
        let te = after.find('>').unwrap_or(after.len());
        let tag = &after[..te];
        let name = tag
            .split("name=")
            .nth(1)
            .map(|v| v.trim_start_matches(['"', '\'']).split(['"', '\'', ' ', '>', '/']).next().unwrap_or("").to_string())
            .unwrap_or_default();
        let (fallback, next) = if tag.ends_with('/') {
            ("", after.get(te + 1..).unwrap_or(""))
        } else {
            let inner = after.get(te + 1..).unwrap_or("");
            match inner.find("</slot>") {
                Some(e) => (&inner[..e], &inner[e + 7..]),
                None => ("", inner),
            }
        };
        if name.is_empty() {
            default_at = Some(out.len());
            default_fallback = String::from(fallback);
        } else {
            let mut got = false;
            for (k, (s, h)) in light.iter().enumerate() {
                if *s == name {
                    out.push_str(h);
                    used[k] = true;
                    got = true;
                }
            }
            if !got {
                out.push_str(fallback);
            }
        }
        rest = next;
    }
    out.push_str(rest);
    if let Some(at) = default_at {
        let mut fill = String::new();
        for (k, (s, h)) in light.iter().enumerate() {
            if !used[k] && s.is_empty() {
                fill.push_str(h);
            }
        }
        if fill.is_empty() {
            // xostning qolgan tarkibi (matn ham): nomli slot ga tegişli bolalarsiz
            let mut t = String::from(ltext);
            for (s, h) in light.iter() {
                if !s.is_empty() {
                    if let Some(p) = t.find(h.as_str()) {
                        t.replace_range(p..p + h.len(), "");
                    }
                }
            }
            fill = if t.trim().is_empty() { default_fallback } else { t };
        }
        out.insert_str(at, &fill);
    }
    out
}

/// Haqiqiy <body> elementi (yaşirin body dan keyin ochilgan teg — bolalar unga tegişli).
fn body_el(doc: &Doc) -> Option<usize> {
    let mut best = None;
    for (k, e) in doc.elems.iter().enumerate() {
        if e.tag == "body" && e.parent != crate::html::DETACHED {
            if doc.elems.iter().any(|x| x.parent as usize == k) || best.is_none() {
                best = Some(k);
            }
        }
    }
    best
}

fn obj_field_v(v: &Value, k: &str) -> Option<Value> {
    match v {
        Value::Obj(o) => obj_field(o, k),
        _ => None,
    }
}

fn obj_field(o: &Rc<RefCell<Vec<(String, Value)>>>, k: &str) -> Option<Value> {
    o.borrow().iter().find(|(x, _)| x == k).map(|(_, v)| v.clone())
}

/// Namunadagi bog'lanadigan nomlar (export const {a, b} = …).
fn pat_names(p: &Expr, out: &mut Vec<String>) {
    match p {
        Expr::Id(n) => out.push(n.clone()),
        Expr::Assign(_, t, _) => pat_names(t, out),
        Expr::Spread(t) => pat_names(t, out),
        Expr::Arr(v) => v.iter().for_each(|x| pat_names(x, out)),
        Expr::Obj(v) => v.iter().for_each(|(_, x)| pat_names(x, out)),
        _ => {}
    }
}

/// Taniqli belgilar (Symbol.iterator …) obyekt kalitlari.
const SYM_ITER: &str = "\u{0}@iterator";
const SYM_AITER: &str = "\u{0}@asyncIterator";

/// class / obyekt hisoblangan kaliti tahlil paytida ma'lum bölsa: 'satr' yoki Symbol.nom.
fn static_key(e: &Expr) -> Option<String> {
    match e {
        Expr::Str(s) => Some(String::from(&**s)),
        Expr::Num(n) => Some(num_str(*n)),
        Expr::Mem(o, n) if matches!(&**o, Expr::Id(x) if x == "Symbol") => Some(format!("\u{0}@{}", n)),
        _ => None,
    }
}

fn hidden(k: &str) -> bool {
    k.starts_with('\u{0}')
}

fn own(o: &Rc<RefCell<Vec<(String, Value)>>>, k: &str) -> Option<Value> {
    o.borrow().iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
}

fn is_class(v: &Value) -> bool {
    matches!(v, Value::Obj(o) if o.borrow().iter().any(|(k, _)| k == K_CLASS))
}

/// RegExp qiymati: yaşirin "\0re" kaliti + ochiq source/flags/global/lastIndex.
fn make_re(src: &str, flags: &str) -> Value {
    Value::Obj(Rc::new(RefCell::new(alloc::vec![
        (String::from(K_RE), Value::str(src)),
        (String::from("source"), Value::str(src)),
        (String::from("flags"), Value::str(flags)),
        (String::from("global"), Value::Bool(flags.contains('g'))),
        (String::from("lastIndex"), Value::Num(0.0)),
    ])))
}

fn is_re(v: &Value) -> bool {
    matches!(v, Value::Obj(o) if o.borrow().iter().any(|(k, _)| k == K_RE))
}

/// RegExp obyektidan: (kompilyatsiya, bayroqlar).
fn re_of(v: &Value) -> Result<(crate::regex::Regex, String), Ctl> {
    let Value::Obj(o) = v else { return Err(err("RegExp emas")) };
    let src = own(o, K_RE).map(|x| x.to_string()).unwrap_or_default();
    let fl = own(o, "flags").map(|x| x.to_string()).unwrap_or_default();
    let re = crate::regex::Regex::new(&src, &fl).map_err(|e| err(&format!("RegExp: {}", e)))?;
    Ok((re, fl))
}

/// Moslik massivi: [butun, guruh1, …] (qatnaşmagan guruh — undefined).
fn match_arr(s: &[char], g: &[Option<(usize, usize)>]) -> Value {
    Value::Arr(Rc::new(RefCell::new(
        g.iter().map(|x| x.map(|(a, b)| Value::str(&s[a..b].iter().collect::<String>())).unwrap_or(Value::Undef)).collect(),
    )))
}

/// Almaştiriş satri: $& $1…$99 $<nom> $$ $` $'
fn re_expand(rep: &str, s: &[char], g: &[Option<(usize, usize)>], names: &[(String, usize)]) -> String {
    let part = |k: usize| g.get(k).copied().flatten().map(|(a, b)| s[a..b].iter().collect::<String>()).unwrap_or_default();
    let r: Vec<char> = rep.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < r.len() {
        if r[i] == '$' && i + 1 < r.len() {
            let c = r[i + 1];
            match c {
                '$' => {
                    out.push('$');
                    i += 2;
                    continue;
                }
                '&' => {
                    out += &part(0);
                    i += 2;
                    continue;
                }
                '`' => {
                    out.extend(s[..g[0].map(|x| x.0).unwrap_or(0)].iter());
                    i += 2;
                    continue;
                }
                '\'' => {
                    out.extend(s[g[0].map(|x| x.1).unwrap_or(0)..].iter());
                    i += 2;
                    continue;
                }
                '<' => {
                    if let Some(e) = r[i + 2..].iter().position(|c| *c == '>') {
                        let name: String = r[i + 2..i + 2 + e].iter().collect();
                        if let Some((_, k)) = names.iter().find(|(n, _)| *n == name) {
                            out += &part(*k);
                        }
                        i += 3 + e;
                        continue;
                    }
                }
                d if d.is_ascii_digit() => {
                    let mut k = d as usize - '0' as usize;
                    let mut len = 2;
                    if let Some(d2) = r.get(i + 2).filter(|c| c.is_ascii_digit()) {
                        let k2 = k * 10 + (*d2 as usize - '0' as usize);
                        if k2 < g.len() {
                            k = k2;
                            len = 3;
                        }
                    }
                    if k >= 1 && k < g.len() {
                        out += &part(k);
                        i += len;
                        continue;
                    }
                }
                _ => {}
            }
        }
        out.push(r[i]);
        i += 1;
    }
    out
}

/// Map/Set: kalitlar va qiymatlar yaşirin massivlarda (kiritiliş tartibi saqlanadi).
fn new_coll(is_map: bool) -> Value {
    Value::Obj(Rc::new(RefCell::new(alloc::vec![
        (String::from(if is_map { K_MAP } else { K_SET }), Value::Bool(true)),
        (String::from(K_MK), Value::Arr(Rc::new(RefCell::new(Vec::new())))),
        (String::from(K_MV), Value::Arr(Rc::new(RefCell::new(Vec::new())))),
    ])))
}

fn coll_parts(v: &Value) -> Option<(bool, Rc<RefCell<Vec<Value>>>, Rc<RefCell<Vec<Value>>>)> {
    let Value::Obj(o) = v else { return None };
    let b = o.borrow();
    let is_map = b.iter().any(|(k, _)| k == K_MAP);
    if !is_map && !b.iter().any(|(k, _)| k == K_SET) {
        return None;
    }
    let arr = |key: &str| match b.iter().find(|(k, _)| k == key) {
        Some((_, Value::Arr(a))) => Some(a.clone()),
        _ => None,
    };
    Some((is_map, arr(K_MK)?, arr(K_MV)?))
}

/// SameValueZero: NaN === NaN
fn same_zero(a: &Value, b: &Value) -> bool {
    matches!((a, b), (Value::Num(x), Value::Num(y)) if x.is_nan() && y.is_nan()) || strict_eq(a, b)
}

/// Takrorlanadigan qiymatlar (for…of, spread, Array.from): Map → [k, v] juftlari, Set → qiymatlar.
fn iter_items(v: &Value) -> Option<Vec<Value>> {
    let (is_map, k, val) = coll_parts(v)?;
    let (k, val) = (k.borrow(), val.borrow());
    Some(if is_map {
        k.iter().zip(val.iter()).map(|(a, b)| Value::Arr(Rc::new(RefCell::new(alloc::vec![a.clone(), b.clone()])))).collect()
    } else {
        k.clone()
    })
}

/// Prototip zanjiridan get/set aksessorini izlaş ("\0get:" yoki "\0set:" + nom).
fn find_acc(v: &Value, prefix: &str, key: &str) -> Option<Value> {
    let mut cur = v.clone();
    for _ in 0..64 {
        let Value::Obj(o) = &cur else { return None };
        let next = {
            let b = o.borrow();
            if let Some((_, f)) = b.iter().find(|(k, _)| k.len() == prefix.len() + key.len() && k.starts_with(prefix) && k.ends_with(key)) {
                return Some(f.clone());
            }
            b.iter().find(|(k, _)| k == K_PROTO).map(|(_, p)| p.clone())
        };
        match next {
            Some(p) => cur = p,
            None => return None,
        }
    }
    None
}

// ---------------- Tahlilçi ----------------

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

type PR<T> = Result<T, String>;

impl Parser {
    fn peek(&self) -> &Tok {
        &self.t[self.i.min(self.t.len() - 1)]
    }
    fn peek2(&self) -> &Tok {
        &self.t[(self.i + 1).min(self.t.len() - 1)]
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.i += 1;
        t
    }
    fn is(&self, p: &str) -> bool {
        matches!(self.peek(), Tok::P(x) if *x == p)
    }
    fn is_id(&self, k: &str) -> bool {
        matches!(self.peek(), Tok::Id(x) if x == k)
    }
    fn eat(&mut self, p: &str) -> bool {
        if self.is(p) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, p: &str) -> PR<()> {
        if self.eat(p) { Ok(()) } else { Err(format!("'{}' kutilgan edi, {:?} keldi", p, self.peek())) }
    }
    fn ident(&mut self) -> PR<String> {
        match self.next() {
            Tok::Id(s) => Ok(s),
            t => Err(format!("nom kutilgan edi, {:?} keldi", t)),
        }
    }
    fn semi(&mut self) {
        self.eat(";");
    }

    fn program(&mut self) -> PR<Vec<Stmt>> {
        let mut v = Vec::new();
        while *self.peek() != Tok::Eof {
            v.push(self.stmt()?);
        }
        Ok(v)
    }
    fn block(&mut self) -> PR<Vec<Stmt>> {
        self.expect("{")?;
        let mut v = Vec::new();
        while !self.is("}") {
            if *self.peek() == Tok::Eof {
                return Err(String::from("'}' yetişmaydi"));
            }
            v.push(self.stmt()?);
        }
        self.i += 1;
        Ok(v)
    }
    fn module_src(&mut self) -> PR<Rc<str>> {
        match self.next() {
            Tok::Str(s) => Ok(Rc::from(s.as_str())),
            t => Err(format!("modul manbasi (satr) kutilgan edi, {:?} keldi", t)),
        }
    }
    /// { a, b as c } — (asl, yangi) juftlari.
    fn name_list(&mut self) -> PR<Vec<(String, String)>> {
        self.expect("{")?;
        let mut v = Vec::new();
        while !self.eat("}") {
            let a = match self.next() {
                Tok::Id(s) | Tok::Str(s) => s,
                t => return Err(format!("import/export nomi: {:?}", t)),
            };
            let b = if self.is_id("as") {
                self.i += 1;
                match self.next() {
                    Tok::Id(s) | Tok::Str(s) => s,
                    t => return Err(format!("as dan keyin nom: {:?}", t)),
                }
            } else {
                a.clone()
            };
            v.push((a, b));
            if !self.eat(",") {
                self.expect("}")?;
                break;
            }
        }
        Ok(v)
    }
    fn import_stmt(&mut self) -> PR<Stmt> {
        // import 'm';
        if let Tok::Str(_) = self.peek() {
            let src = self.module_src()?;
            self.semi();
            return Ok(Stmt::Import(src, Vec::new()));
        }
        let mut names = Vec::new();
        if let Tok::Id(d) = self.peek().clone() {
            if d != "from" {
                self.i += 1;
                names.push((String::from("default"), d));
                self.eat(",");
            }
        }
        if self.eat("*") {
            if !self.is_id("as") {
                return Err(String::from("import * dan keyin 'as' kutilgan"));
            }
            self.i += 1;
            names.push((String::from("*"), self.ident()?));
        } else if self.is("{") {
            names.extend(self.name_list()?);
        }
        if !self.is_id("from") {
            return Err(String::from("import: 'from' kutilgan"));
        }
        self.i += 1;
        let src = self.module_src()?;
        self.semi();
        Ok(Stmt::Import(src, names))
    }
    fn export_stmt(&mut self) -> PR<Stmt> {
        if self.is_id("default") {
            self.i += 1;
            // export default function f() {} / class A {} — nom ham bog'lanadi
            if (self.is_id("function") || self.is_id("class") || self.is_id("async")) && matches!(self.peek2(), Tok::Id(_) | Tok::P("*")) {
                let save = self.i;
                let st = self.stmt()?;
                match &st {
                    Stmt::Fun(n, _) => {
                        let n = n.clone();
                        return Ok(Stmt::ExportDefaultDecl(Box::new(st), n));
                    }
                    Stmt::Var(v) if v.len() == 1 => {
                        if let Expr::Id(n) = &v[0].0 {
                            let n = n.clone();
                            return Ok(Stmt::ExportDefaultDecl(Box::new(st), n));
                        }
                    }
                    _ => {}
                }
                self.i = save;
            }
            let e = self.assign()?;
            self.semi();
            return Ok(Stmt::ExportDefault(e));
        }
        if self.eat("*") {
            let alias = if self.is_id("as") {
                self.i += 1;
                self.ident()?
            } else {
                String::new()
            };
            if !self.is_id("from") {
                return Err(String::from("export *: 'from' kutilgan"));
            }
            self.i += 1;
            let src = self.module_src()?;
            self.semi();
            return Ok(Stmt::ExportNames(alloc::vec![(String::from("*"), alias)], Some(src)));
        }
        if self.is("{") {
            let names = self.name_list()?;
            let from = if self.is_id("from") {
                self.i += 1;
                Some(self.module_src()?)
            } else {
                None
            };
            self.semi();
            return Ok(Stmt::ExportNames(names, from));
        }
        let st = self.stmt()?;
        Ok(Stmt::Export(Box::new(st)))
    }
    fn var_decl(&mut self) -> PR<Stmt> {
        self.i += 1; // let/const/var
        let mut v = Vec::new();
        loop {
            let n = self.pattern()?;
            let init = if self.eat("=") { Some(self.assign()?) } else { None };
            v.push((n, init));
            if !self.eat(",") {
                break;
            }
        }
        Ok(Stmt::Var(v))
    }
    /// Bog'laş namunasi: nom, [a, b] yoki {a, b: c}.
    fn pattern(&mut self) -> PR<Expr> {
        if self.is("[") || self.is("{") {
            self.primary()
        } else {
            Ok(Expr::Id(self.ident()?))
        }
    }
    /// Funksiya parametrlari "(" dan keyin, ")" gaça.
    fn params(&mut self) -> PR<Vec<Expr>> {
        let mut params = Vec::new();
        while !self.is(")") {
            if self.eat("...") {
                params.push(Expr::Spread(Box::new(self.pattern()?)));
            } else {
                let p = self.pattern()?;
                if self.eat("=") {
                    params.push(Expr::Assign("=", Box::new(p), Box::new(self.assign()?)));
                } else {
                    params.push(p);
                }
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(params)
    }
    /// "class" dan keyin: [Nom] [extends Ifoda] { a'zolar }
    fn class_def(&mut self) -> PR<Expr> {
        let name = match self.peek().clone() {
            Tok::Id(n) if n != "extends" => {
                self.i += 1;
                Some(n)
            }
            _ => None,
        };
        let parent = if self.is_id("extends") {
            self.i += 1;
            Some(self.postfix()?)
        } else {
            None
        };
        self.expect("{")?;
        let (mut ctor, mut methods, mut fields, mut sfields) = (None, Vec::new(), Vec::new(), Vec::new());
        while !self.eat("}") {
            if self.eat(";") {
                continue;
            }
            if *self.peek() == Tok::Eof {
                return Err(String::from("class: '}' yetişmaydi"));
            }
            let after_kw = |p: &Parser| matches!(p.peek2(), Tok::Id(_) | Tok::Str(_) | Tok::P("["));
            let mut is_static = false;
            if self.is_id("static") && after_kw(self) {
                self.i += 1;
                is_static = true;
            }
            let mut kind = 0u8;
            if (self.is_id("get") || self.is_id("set")) && after_kw(self) {
                kind = if self.is_id("get") { 1 } else { 2 };
                self.i += 1;
            }
            let mut asy = false;
            if self.is_id("async") && (after_kw(self) || matches!(self.peek2(), Tok::P("*"))) {
                self.i += 1;
                asy = true;
            }
            let isg = self.eat("*");
            let key = match self.next() {
                Tok::Id(s) | Tok::Str(s) => s,
                Tok::Num(n) => num_str(n),
                Tok::P("[") => {
                    let k = self.assign()?;
                    self.expect("]")?;
                    static_key(&k).ok_or_else(|| String::from("class: hisoblangan kalit faqat satr yoki Symbol.* bölişi mumkin"))?
                }
                t => return Err(format!("class a'zosi: {:?}", t)),
            };
            if self.is("(") {
                let f = self.fn_rest()?;
                f.is_async.set(asy);
                f.is_gen.set(isg);
                if key == "constructor" && !is_static {
                    ctor = Some(f);
                } else {
                    methods.push((key, kind, is_static, f));
                }
            } else {
                let init = if self.eat("=") { self.assign()? } else { Expr::Undef };
                self.semi();
                let st = Stmt::Expr(Expr::Assign("=", Box::new(Expr::Mem(Box::new(Expr::Id(String::from("this"))), key)), Box::new(init)));
                if is_static { sfields.push(st) } else { fields.push(st) }
            }
        }
        let mk = |body: Vec<Stmt>| {
            if body.is_empty() {
                None
            } else {
                Some(Rc::new(FDef { params: Vec::new(), body, expr: None, is_async: core::cell::Cell::new(false), arrow: false, is_gen: core::cell::Cell::new(false) }))
            }
        };
        Ok(Expr::Class(Rc::new(ClassDef { name, parent, ctor, methods, init: mk(fields), sinit: mk(sfields) })))
    }
    fn switch_stmt(&mut self) -> PR<Stmt> {
        self.expect("(")?;
        let d = self.expr()?;
        self.expect(")")?;
        self.expect("{")?;
        let mut cases = Vec::new();
        while !self.eat("}") {
            let test = if self.is_id("case") {
                self.i += 1;
                Some(self.expr()?)
            } else if self.is_id("default") {
                self.i += 1;
                None
            } else {
                return Err(format!("switch: case kutilgan edi, {:?} keldi", self.peek()));
            };
            self.expect(":")?;
            let mut body = Vec::new();
            while !self.is("}") && !self.is_id("case") && !self.is_id("default") {
                if *self.peek() == Tok::Eof {
                    return Err(String::from("'}' yetişmaydi"));
                }
                body.push(self.stmt()?);
            }
            cases.push((test, body));
        }
        Ok(Stmt::Switch(d, cases))
    }
    fn stmt(&mut self) -> PR<Stmt> {
        if self.is("{") {
            return Ok(Stmt::Block(self.block()?));
        }
        if self.eat(";") {
            return Ok(Stmt::Empty);
        }
        if let Tok::Id(k) = self.peek().clone() {
            // yorliq: `tashqi: for (…) …`
            if matches!(self.peek2(), Tok::P(":")) && !matches!(k.as_str(), "default" | "case") {
                self.i += 2;
                return Ok(Stmt::Label(Rc::from(k.as_str()), Box::new(self.stmt()?)));
            }
            match k.as_str() {
                "import" if !matches!(self.peek2(), Tok::P("(") | Tok::P(".")) => {
                    self.i += 1;
                    return self.import_stmt();
                }
                "export" => {
                    self.i += 1;
                    return self.export_stmt();
                }
                "let" | "const" | "var" => {
                    let s = self.var_decl()?;
                    self.semi();
                    return Ok(s);
                }
                "function" if matches!(self.peek2(), Tok::Id(_) | Tok::P("*")) => {
                    self.i += 1;
                    let g = self.eat("*");
                    let n = self.ident()?;
                    let f = self.fn_rest()?;
                    f.is_gen.set(g);
                    return Ok(Stmt::Fun(n, f));
                }
                "async" if matches!(self.peek2(), Tok::Id(k) if k == "function") => {
                    self.i += 2;
                    let g = self.eat("*");
                    let n = self.ident()?;
                    let f = self.fn_rest()?;
                    f.is_async.set(true);
                    f.is_gen.set(g);
                    return Ok(Stmt::Fun(n, f));
                }
                "switch" => {
                    self.i += 1;
                    return self.switch_stmt();
                }
                "class" if matches!(self.peek2(), Tok::Id(_)) => {
                    self.i += 1;
                    let c = self.class_def()?;
                    let Expr::Class(d) = &c else { unreachable!() };
                    let n = d.name.clone().unwrap_or_default();
                    return Ok(Stmt::Var(alloc::vec![(Expr::Id(n), Some(c))]));
                }
                "if" => {
                    self.i += 1;
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    let a = self.stmt()?;
                    let b = if self.is_id("else") {
                        self.i += 1;
                        Some(Box::new(self.stmt()?))
                    } else {
                        None
                    };
                    return Ok(Stmt::If(c, Box::new(a), b));
                }
                "while" => {
                    self.i += 1;
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    return Ok(Stmt::While(c, Box::new(self.stmt()?)));
                }
                "do" => {
                    self.i += 1;
                    let body = self.stmt()?;
                    if !self.is_id("while") {
                        return Err(String::from("do…while"));
                    }
                    self.i += 1;
                    self.expect("(")?;
                    let c = self.expr()?;
                    self.expect(")")?;
                    self.semi();
                    return Ok(Stmt::DoWhile(Box::new(body), c));
                }
                "for" => {
                    self.i += 1;
                    let aw = self.is_id("await");
                    if aw {
                        self.i += 1;
                    }
                    self.expect("(")?;
                    // for (let x of / in …)
                    let save = self.i;
                    if self.is_id("let") || self.is_id("const") || self.is_id("var") {
                        self.i += 1;
                    }
                    if let Tok::Id(n) = self.peek().clone() {
                        if matches!(self.peek2(), Tok::Id(k) if k == "of" || k == "in") {
                            let of = matches!(self.peek2(), Tok::Id(k) if k == "of");
                            self.i += 2;
                            let it = self.expr()?;
                            self.expect(")")?;
                            if aw {
                                return Ok(Stmt::ForAwait(Expr::Id(n), it, Box::new(self.stmt()?)));
                            }
                            return Ok(Stmt::ForOf(Expr::Id(n), it, Box::new(self.stmt()?), of));
                        }
                    } else if self.is("[") || self.is("{") {
                        // for (const [k, v] of …)
                        if let Ok(p) = self.pattern() {
                            if self.is_id("of") || self.is_id("in") {
                                let of = self.is_id("of");
                                self.i += 1;
                                let it = self.expr()?;
                                self.expect(")")?;
                                if aw {
                                    return Ok(Stmt::ForAwait(p, it, Box::new(self.stmt()?)));
                                }
                                return Ok(Stmt::ForOf(p, it, Box::new(self.stmt()?), of));
                            }
                        }
                    }
                    self.i = save;
                    let init = if self.is(";") {
                        None
                    } else if self.is_id("let") || self.is_id("const") || self.is_id("var") {
                        Some(Box::new(self.var_decl()?))
                    } else {
                        Some(Box::new(Stmt::Expr(self.expr()?)))
                    };
                    self.expect(";")?;
                    let cond = if self.is(";") { None } else { Some(self.expr()?) };
                    self.expect(";")?;
                    let upd = if self.is(")") { None } else { Some(self.expr()?) };
                    self.expect(")")?;
                    return Ok(Stmt::For(init, cond, upd, Box::new(self.stmt()?)));
                }
                "return" => {
                    self.i += 1;
                    let e = if self.is(";") || self.is("}") || *self.peek() == Tok::Eof { None } else { Some(self.expr()?) };
                    self.semi();
                    return Ok(Stmt::Ret(e));
                }
                "break" | "continue" => {
                    self.i += 1;
                    let lab = match (self.peek().clone(), self.peek2()) {
                        (Tok::Id(l), Tok::P(";") | Tok::P("}") | Tok::Eof) => {
                            self.i += 1;
                            Some(Rc::<str>::from(l.as_str()))
                        }
                        _ => None,
                    };
                    self.semi();
                    return Ok(match (k.as_str(), lab) {
                        ("break", None) => Stmt::Break,
                        ("break", Some(l)) => Stmt::BreakL(l),
                        (_, None) => Stmt::Cont,
                        (_, Some(l)) => Stmt::ContL(l),
                    });
                }
                "throw" => {
                    self.i += 1;
                    let e = self.expr()?;
                    self.semi();
                    return Ok(Stmt::Throw(e));
                }
                "try" => {
                    self.i += 1;
                    let body = self.block()?;
                    let mut catch = None;
                    if self.is_id("catch") {
                        self.i += 1;
                        let n = if self.eat("(") {
                            let n = self.ident()?;
                            self.expect(")")?;
                            n
                        } else {
                            String::from("_")
                        };
                        catch = Some((n, self.block()?));
                    }
                    let fin = if self.is_id("finally") {
                        self.i += 1;
                        self.block()?
                    } else {
                        Vec::new()
                    };
                    return Ok(Stmt::Try(body, catch, fin));
                }
                _ => {}
            }
        }
        let e = self.expr()?;
        self.semi();
        Ok(Stmt::Expr(e))
    }
    fn fn_rest(&mut self) -> PR<Rc<FDef>> {
        self.expect("(")?;
        let params = self.params()?;
        let body = self.block()?;
        Ok(Rc::new(FDef { params, body, expr: None, is_async: core::cell::Cell::new(false), arrow: false, is_gen: core::cell::Cell::new(false) }))
    }
    fn expr(&mut self) -> PR<Expr> {
        let e = self.assign()?;
        if self.is(",") && !matches!(self.peek2(), Tok::Eof) {
            // vergul operatori: oxirgisi qaytadi
            let mut last = e;
            while self.eat(",") {
                last = self.assign()?;
            }
            return Ok(last);
        }
        Ok(e)
    }
    /// Strelkali funksiya boşlanayaptimi?  x => …  yoki  (a, b) => …
    fn arrow_ahead(&self) -> bool {
        if matches!(self.peek(), Tok::Id(_)) && matches!(self.peek2(), Tok::P("=>")) {
            return true;
        }
        if !self.is("(") {
            return false;
        }
        let mut d = 0;
        let mut k = self.i;
        while k < self.t.len() {
            match &self.t[k] {
                Tok::P("(") => d += 1,
                Tok::P(")") => {
                    d -= 1;
                    if d == 0 {
                        return matches!(self.t.get(k + 1), Some(Tok::P("=>")));
                    }
                }
                Tok::Eof => return false,
                _ => {}
            }
            k += 1;
        }
        false
    }
    fn arrow(&mut self) -> PR<Expr> {
        let params = if let Tok::Id(n) = self.peek().clone() {
            self.i += 1;
            alloc::vec![Expr::Id(n)]
        } else {
            self.expect("(")?;
            self.params()?
        };
        self.expect("=>")?;
        if self.is("{") {
            let body = self.block()?;
            Ok(Expr::Fun(Rc::new(FDef { params, body, expr: None, is_async: core::cell::Cell::new(false), arrow: true, is_gen: core::cell::Cell::new(false) })))
        } else {
            let e = self.assign()?;
            Ok(Expr::Fun(Rc::new(FDef { params, body: Vec::new(), expr: Some(e), is_async: core::cell::Cell::new(false), arrow: true, is_gen: core::cell::Cell::new(false) })))
        }
    }
    fn assign(&mut self) -> PR<Expr> {
        if self.is_id("yield") {
            self.i += 1;
            let deleg = self.eat("*");
            let none = matches!(self.peek(), Tok::P(")") | Tok::P("]") | Tok::P("}") | Tok::P(",") | Tok::P(";") | Tok::P(":") | Tok::Eof);
            let v = if none { None } else { Some(Box::new(self.assign()?)) };
            return Ok(Expr::Yield(v, deleg));
        }
        if self.is_id("async") && !matches!(self.peek2(), Tok::Id(k) if k == "function") {
            let save = self.i;
            self.i += 1;
            if self.arrow_ahead() {
                let f = self.arrow()?;
                if let Expr::Fun(d) = &f {
                    d.is_async.set(true);
                }
                return Ok(f);
            }
            self.i = save;
        }
        if self.arrow_ahead() {
            return self.arrow();
        }
        let lhs = self.cond()?;
        for op in ["=", "+=", "-=", "*=", "/=", "%=", "**=", "??=", "||=", "&&=", "<<=", ">>=", ">>>=", "&=", "|=", "^="] {
            if self.is(op) {
                self.i += 1;
                let rhs = self.assign()?;
                let op: &'static str = PUNCT.iter().find(|p| **p == op).unwrap();
                return Ok(Expr::Assign(op, Box::new(lhs), Box::new(rhs)));
            }
        }
        Ok(lhs)
    }
    fn cond(&mut self) -> PR<Expr> {
        let c = self.bin(0)?;
        if self.eat("?") {
            let a = self.assign()?;
            self.expect(":")?;
            let b = self.assign()?;
            return Ok(Expr::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }
    fn bin(&mut self, lvl: usize) -> PR<Expr> {
        const LV: [&[&str]; 11] = [
            &["??"],
            &["||"],
            &["&&"],
            &["|"],
            &["^"],
            &["&"],
            &["===", "!==", "==", "!="],
            &["<", ">", "<=", ">=", "instanceof", "in"],
            &["<<", ">>", ">>>"],
            &["+", "-"],
            &["*", "/", "%"],
        ];
        if lvl >= LV.len() {
            return self.pow();
        }
        let mut l = self.bin(lvl + 1)?;
        loop {
            let op = match self.peek() {
                Tok::P(p) if LV[lvl].contains(p) => *p,
                Tok::Id(k) if (k == "instanceof" || k == "in") && LV[lvl].contains(&k.as_str()) => {
                    if k == "in" { "in" } else { "instanceof" }
                }
                _ => break,
            };
            self.i += 1;
            let r = self.bin(lvl + 1)?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
        Ok(l)
    }
    fn pow(&mut self) -> PR<Expr> {
        let b = self.unary()?;
        if self.eat("**") {
            let e = self.pow()?;
            return Ok(Expr::Bin("**", Box::new(b), Box::new(e)));
        }
        Ok(b)
    }
    fn unary(&mut self) -> PR<Expr> {
        for op in ["!", "-", "+", "~"] {
            if self.is(op) {
                self.i += 1;
                let e = self.unary()?;
                let op: &'static str = PUNCT.iter().find(|p| **p == op).unwrap();
                return Ok(Expr::Un(op, Box::new(e)));
            }
        }
        if self.is("++") || self.is("--") {
            let inc = self.is("++");
            self.i += 1;
            let e = self.unary()?;
            return Ok(Expr::Upd(true, inc, Box::new(e)));
        }
        if let Tok::Id(k) = self.peek().clone() {
            match k.as_str() {
                "typeof" => {
                    self.i += 1;
                    return Ok(Expr::Un("typeof", Box::new(self.unary()?)));
                }
                "await" => {
                    self.i += 1;
                    let e = self.unary()?;
                    return Ok(Expr::Await(Box::new(e)));
                }
                "void" | "delete" => {
                    self.i += 1;
                    let e = self.unary()?;
                    return Ok(Expr::Un(if k == "void" { "void" } else { "delete" }, Box::new(e)));
                }
                _ => {}
            }
        }
        let e = self.postfix()?;
        if self.is("++") || self.is("--") {
            let inc = self.is("++");
            self.i += 1;
            return Ok(Expr::Upd(false, inc, Box::new(e)));
        }
        Ok(e)
    }
    fn args(&mut self) -> PR<Vec<Expr>> {
        let mut a = Vec::new();
        while !self.is(")") {
            if self.eat("...") {
                a.push(Expr::Spread(Box::new(self.assign()?)));
            } else {
                a.push(self.assign()?);
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(a)
    }
    fn postfix(&mut self) -> PR<Expr> {
        let mut e = if self.is_id("new") {
            self.i += 1;
            let mut c = self.primary()?;
            while self.eat(".") {
                c = Expr::Mem(Box::new(c), self.ident()?);
            }
            let a = if self.eat("(") { self.args()? } else { Vec::new() };
            Expr::New(Box::new(c), a)
        } else {
            self.primary()?
        };
        loop {
            if self.eat(".") || self.eat("?.") {
                e = Expr::Mem(Box::new(e), self.ident()?);
            } else if self.eat("[") {
                let i = self.expr()?;
                self.expect("]")?;
                e = Expr::Idx(Box::new(e), Box::new(i));
            } else if self.eat("(") {
                e = Expr::Call(Box::new(e), self.args()?);
            } else if let Tok::Tmpl(_) = self.peek() {
                // teglangan shablon — oddiy chaqiriş sifatida
                let t = self.primary()?;
                e = Expr::Call(Box::new(e), alloc::vec![t]);
            } else {
                break;
            }
        }
        Ok(e)
    }
    fn primary(&mut self) -> PR<Expr> {
        match self.next() {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Big(t) => Ok(Expr::Big(Rc::new(crate::bigint::Big::parse(&t).ok_or("BigInt literal")?))),
            Tok::Str(s) => Ok(Expr::Str(Rc::from(s.as_str()))),
            Tok::Tmpl(raw) => Ok(Expr::Tmpl(parse_tmpl(&raw)?)),
            Tok::Re(p, f) => {
                crate::regex::Regex::new(&p, &f).map_err(|e| format!("RegExp /{}/: {}", p, e))?;
                Ok(Expr::Re(Rc::from(p.as_str()), Rc::from(f.as_str())))
            }
            Tok::P("(") => {
                let e = self.expr()?;
                self.expect(")")?;
                Ok(e)
            }
            Tok::P("[") => {
                let mut v = Vec::new();
                while !self.is("]") {
                    if self.is(",") {
                        // teşik: [, b]
                        self.i += 1;
                        v.push(Expr::Undef);
                        continue;
                    }
                    if self.eat("...") {
                        v.push(Expr::Spread(Box::new(self.assign()?)));
                    } else {
                        v.push(self.assign()?);
                    }
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("]")?;
                Ok(Expr::Arr(v))
            }
            Tok::P("{") => {
                let mut v = Vec::new();
                while !self.is("}") {
                    if self.eat("...") {
                        v.push((String::from(OBJ_SPREAD), self.assign()?));
                        if !self.eat(",") {
                            break;
                        }
                        continue;
                    }
                    if self.eat("[") {
                        // hisoblangan kalit: {[k]: v}
                        let k = self.assign()?;
                        self.expect("]")?;
                        let val = if self.is("(") {
                            Expr::Fun(self.fn_rest()?)
                        } else {
                            self.expect(":")?;
                            self.assign()?
                        };
                        v.push((String::from(OBJ_COMPUTED), Expr::Arr(alloc::vec![k, val])));
                        if !self.eat(",") {
                            break;
                        }
                        continue;
                    }
                    let mut acc = "";
                    if (self.is_id("get") || self.is_id("set")) && matches!(self.peek2(), Tok::Id(_) | Tok::Str(_)) {
                        acc = if self.is_id("get") { "\u{0}get:" } else { "\u{0}set:" };
                        self.i += 1;
                    }
                    let mut asy = false;
                    if self.is_id("async") && matches!(self.peek2(), Tok::Id(_) | Tok::Str(_) | Tok::P("*") | Tok::P("[")) {
                        self.i += 1;
                        asy = true;
                    }
                    let isg = self.eat("*");
                    if self.eat("[") {
                        let k = self.assign()?;
                        self.expect("]")?;
                        let f = self.fn_rest()?;
                        f.is_gen.set(isg);
                        f.is_async.set(asy);
                        v.push((String::from(OBJ_COMPUTED), Expr::Arr(alloc::vec![k, Expr::Fun(f)])));
                        if !self.eat(",") {
                            break;
                        }
                        continue;
                    }
                    let key = match self.next() {
                        Tok::Id(s) | Tok::Str(s) => s,
                        Tok::Num(n) => num_str(n),
                        t => return Err(format!("obyekt kaliti: {:?}", t)),
                    };
                    if self.is("(") {
                        let f = self.fn_rest()?;
                        f.is_gen.set(isg);
                        f.is_async.set(asy);
                        v.push((format!("{}{}", acc, key), Expr::Fun(f)));
                    } else if self.eat(":") {
                        v.push((key, self.assign()?));
                    } else if self.eat("=") {
                        // namunadagi standart: {a = 1} = o
                        let d = self.assign()?;
                        v.push((key.clone(), Expr::Assign("=", Box::new(Expr::Id(key)), Box::new(d))));
                    } else {
                        v.push((key.clone(), Expr::Id(key)));
                    }
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("}")?;
                Ok(Expr::Obj(v))
            }
            Tok::Id(k) => Ok(match k.as_str() {
                "true" => Expr::Bool(true),
                "false" => Expr::Bool(false),
                "null" => Expr::Null,
                "undefined" => Expr::Undef,
                "NaN" => Expr::Num(f64::NAN),
                "Infinity" => Expr::Num(f64::INFINITY),
                "function" => {
                    let g = self.eat("*");
                    if matches!(self.peek(), Tok::Id(_)) {
                        self.i += 1;
                    }
                    let f = self.fn_rest()?;
                    f.is_gen.set(g);
                    Expr::Fun(f)
                }
                "class" => self.class_def()?,
                "async" if self.is_id("function") => {
                    self.i += 1;
                    let g = self.eat("*");
                    if matches!(self.peek(), Tok::Id(_)) {
                        self.i += 1;
                    }
                    let f = self.fn_rest()?;
                    f.is_async.set(true);
                    f.is_gen.set(g);
                    Expr::Fun(f)
                }
                "import" if self.is(".") && matches!(self.peek2(), Tok::Id(m) if m == "meta") => {
                    self.i += 2;
                    Expr::Id(String::from("import.meta"))
                }
                _ => Expr::Id(k),
            }),
            t => Err(format!("kutilmagan: {:?}", t)),
        }
    }
}

fn parse_tmpl(raw: &str) -> PR<Vec<TPart>> {
    let mut parts = Vec::new();
    let mut s = String::new();
    let c: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\' && i + 1 < c.len() {
            s.push(match c[i + 1] {
                'n' => '\n',
                't' => '\t',
                x => x,
            });
            i += 2;
            continue;
        }
        if c[i] == '$' && i + 1 < c.len() && c[i + 1] == '{' {
            let mut d = 1;
            let mut j = i + 2;
            while j < c.len() && d > 0 {
                if c[j] == '{' {
                    d += 1;
                } else if c[j] == '}' {
                    d -= 1;
                }
                j += 1;
            }
            let inner: String = c[i + 2..j - 1].iter().collect();
            if !s.is_empty() {
                parts.push(TPart::S(core::mem::take(&mut s)));
            }
            let mut p = Parser { t: lex(&inner)?, i: 0 };
            parts.push(TPart::E(p.expr()?));
            i = j;
            continue;
        }
        s.push(c[i]);
        i += 1;
    }
    if !s.is_empty() {
        parts.push(TPart::S(s));
    }
    Ok(parts)
}

// ---------------- Qiymatlar ----------------

#[derive(Clone)]
pub enum Value {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    Arr(Rc<RefCell<Vec<Value>>>),
    Obj(Rc<RefCell<Vec<(String, Value)>>>),
    Func(Rc<FDef>, Env),
    Native(&'static str, Box<Value>), // (nomi, this)
    Host(&'static str),               // document, console, Math, …
    Elem(usize),
    Style(usize),
    Date(f64),
    Promise(Rc<RefCell<Prom>>),
    Gen(Rc<GenSt>),
    Sym(Rc<(String, String)>), // (obyekt kaliti, tavsif)
    Big(Rc<crate::bigint::Big>),
    Buf(Rc<RefCell<Vec<u8>>>), // ArrayBuffer
    TArr(Rc<TA>),              // Uint8Array … Float64Array, DataView
}

/// Tiplangan massiv (yoki DataView): umumiy bufer ustidagi körinis.
pub struct TA {
    buf: Rc<RefCell<Vec<u8>>>,
    off: usize,
    len: usize, // elementlar soni (DataView — baytlar)
    kind: u8,
}

const TA_NAMES: [&str; 11] = ["Int8Array", "Uint8Array", "Uint8ClampedArray", "Int16Array", "Uint16Array", "Int32Array", "Uint32Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array"];
const TK_DV: u8 = 255;

fn ta_size(kind: u8) -> usize {
    match kind {
        0..=2 => 1,
        3 | 4 => 2,
        5..=7 => 4,
        8..=10 => 8,
        _ => 1,
    }
}

fn ta_kind(name: &str) -> Option<u8> {
    TA_NAMES.iter().position(|n| *n == name).map(|k| k as u8)
}

/// Baytlardan qiymat (kiçik endian standart).
fn ta_read(b: &[u8], kind: u8, le: bool) -> Value {
    let n = ta_size(kind);
    let mut a = [0u8; 8];
    a[..n].copy_from_slice(&b[..n]);
    if !le {
        a[..n].reverse();
    }
    match kind {
        0 => Value::Num(a[0] as i8 as f64),
        1 | 2 => Value::Num(a[0] as f64),
        3 => Value::Num(i16::from_le_bytes([a[0], a[1]]) as f64),
        4 => Value::Num(u16::from_le_bytes([a[0], a[1]]) as f64),
        5 => Value::Num(i32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64),
        6 => Value::Num(u32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64),
        7 => Value::Num(f32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64),
        8 => Value::Num(f64::from_le_bytes(a)),
        9 => Value::Big(Rc::new(crate::bigint::Big::from_i64(i64::from_le_bytes(a)))),
        _ => {
            let u = u64::from_le_bytes(a);
            Value::Big(Rc::new(crate::bigint::Big::parse(&format!("{}", u)).unwrap_or_else(crate::bigint::Big::zero)))
        }
    }
}

/// Son → baytlar (tur qoidalari: kesiş, Uint8Clamped — 0..255 yaxlitlaş).
fn ta_write(b: &mut [u8], kind: u8, v: &Value, le: bool) {
    let x = v.num();
    let int = |x: f64| -> i64 { if x.is_finite() { x as i64 } else { 0 } };
    let mut a: [u8; 8] = match kind {
        0 | 1 => [int(x) as u8, 0, 0, 0, 0, 0, 0, 0],
        2 => [if x.is_nan() { 0 } else { (x + 0.5).clamp(0.0, 255.0) as u8 }, 0, 0, 0, 0, 0, 0, 0],
        3 | 4 => {
            let t = (int(x) as u16).to_le_bytes();
            [t[0], t[1], 0, 0, 0, 0, 0, 0]
        }
        5 | 6 => {
            let t = (int(x) as u32).to_le_bytes();
            [t[0], t[1], t[2], t[3], 0, 0, 0, 0]
        }
        7 => {
            let t = (x as f32).to_le_bytes();
            [t[0], t[1], t[2], t[3], 0, 0, 0, 0]
        }
        8 => x.to_le_bytes(),
        _ => {
            let i = match v {
                Value::Big(bg) => {
                    let m = bg.mag.first().copied().unwrap_or(0) as u64 | (bg.mag.get(1).copied().unwrap_or(0) as u64) << 32;
                    if bg.neg { (m as i64).wrapping_neg() } else { m as i64 }
                }
                _ => int(x),
            };
            i.to_le_bytes()
        }
    };
    let n = ta_size(kind);
    if !le {
        a[..n].reverse();
    }
    b[..n].copy_from_slice(&a[..n]);
}

impl TA {
    fn get(&self, i: usize) -> Value {
        if i >= self.len {
            return Value::Undef;
        }
        let sz = ta_size(self.kind);
        let b = self.buf.borrow();
        let p = self.off + i * sz;
        if p + sz > b.len() {
            return Value::Undef;
        }
        ta_read(&b[p..p + sz], self.kind, true)
    }
    fn set(&self, i: usize, v: &Value) {
        if i >= self.len {
            return;
        }
        let sz = ta_size(self.kind);
        let mut b = self.buf.borrow_mut();
        let p = self.off + i * sz;
        if p + sz <= b.len() {
            ta_write(&mut b[p..p + sz], self.kind, v, true);
        }
    }
    fn vals(&self) -> Vec<Value> {
        (0..self.len).map(|i| self.get(i)).collect()
    }
}

fn new_ta(kind: u8, n: usize) -> Value {
    Value::TArr(Rc::new(TA { buf: Rc::new(RefCell::new(alloc::vec![0u8; n * ta_size(kind)])), off: 0, len: n, kind }))
}

fn ta_from(kind: u8, vals: &[Value]) -> Value {
    let t = TA { buf: Rc::new(RefCell::new(alloc::vec![0u8; vals.len() * ta_size(kind)])), off: 0, len: vals.len(), kind };
    for (i, v) in vals.iter().enumerate() {
        t.set(i, v);
    }
    Value::TArr(Rc::new(t))
}

/// Generator holati: korutina, kirish / çiqiş qiymatlari.
pub struct GenSt {
    co: core::cell::Cell<*mut crate::coro::Coro>,
    own: RefCell<Option<alloc::boxed::Box<crate::coro::Coro>>>,
    def: Rc<FDef>,
    env: Env,
    eng: core::cell::Cell<*mut Engine>,
    doc: core::cell::Cell<*mut Doc>,
    mode: core::cell::Cell<u8>, // 0 — next, 1 — throw, 2 — return
    sent: RefCell<Value>,
    out: RefCell<GenOut>,
    finished: core::cell::Cell<bool>,
    running: core::cell::Cell<bool>,
    is_async: bool,
}

enum GenOut {
    None,
    Yield(Value),
    Ret(Value),
    Throw(Value),
}

/// Iterator natija obyekti: {value, done}.
fn iter_res(v: Value, done: bool) -> Value {
    Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("value"), v), (String::from("done"), Value::Bool(done))])))
}

static SYM_SEQ: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(1);

/// Yangi noyob belgi (Symbol('tavsif')).
fn new_sym(desc: &str) -> Value {
    let n = SYM_SEQ.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    Value::Sym(Rc::new((format!("\u{0}@#{}", n), String::from(desc))))
}

/// Obyekt xossasi kaliti: belgilar — yaşirin kalit, qolganlar — satr.
fn key_of(v: &Value) -> String {
    match v {
        Value::Sym(s) => s.0.clone(),
        v => v.to_string(),
    }
}

/// Promise holati va kutayotgan davomlar (then).
pub struct Prom {
    state: PState,
    cbs: Vec<(Value, Value, Rc<RefCell<Prom>>)>,
}

#[derive(Clone)]
enum PState {
    Pending,
    Ok(Value),
    Err(Value),
}

fn new_prom() -> Rc<RefCell<Prom>> {
    Rc::new(RefCell::new(Prom { state: PState::Pending, cbs: Vec::new() }))
}

type Env = Rc<RefCell<Scope>>;

pub struct Scope {
    vars: Vec<(String, Value)>,
    parent: Option<Env>,
}

fn new_env(parent: Option<Env>) -> Env {
    Rc::new(RefCell::new(Scope { vars: Vec::new(), parent }))
}

fn num_str(n: f64) -> String {
    if n.is_nan() {
        return String::from("NaN");
    }
    if n.is_infinite() {
        return String::from(if n > 0.0 { "Infinity" } else { "-Infinity" });
    }
    if n == (n as i64) as f64 && n.abs() < 1e21 {
        return format!("{}", n as i64);
    }
    format!("{}", n)
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(Rc::from(s))
    }
    fn truthy(&self) -> bool {
        match self {
            Value::Undef | Value::Null => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0 && !n.is_nan(),
            Value::Str(s) => !s.is_empty(),
            Value::Big(b) => !b.is_zero(),
            _ => true,
        }
    }
    fn num(&self) -> f64 {
        match self {
            Value::Num(n) => *n,
            Value::Bool(b) => *b as u8 as f64,
            Value::Null => 0.0,
            Value::Str(s) => {
                let t = s.trim();
                if t.is_empty() { 0.0 } else { parse_num(t).unwrap_or(f64::NAN) }
            }
            Value::Date(d) => *d,
            Value::Big(b) => b.to_f64(),
            Value::Arr(a) if a.borrow().len() == 1 => a.borrow()[0].num(),
            Value::Arr(a) if a.borrow().is_empty() => 0.0,
            _ => f64::NAN,
        }
    }
    pub fn to_string(&self) -> String {
        match self {
            Value::Undef => String::from("undefined"),
            Value::Null => String::from("null"),
            Value::Bool(b) => String::from(if *b { "true" } else { "false" }),
            Value::Num(n) => num_str(*n),
            Value::Str(s) => String::from(&**s),
            Value::Arr(a) => a.borrow().iter().map(|v| if matches!(v, Value::Undef | Value::Null) { String::new() } else { v.to_string() }).collect::<Vec<_>>().join(","),
            Value::Obj(o) if is_re(self) => format!("/{}/{}", own(o, K_RE).map(|v| v.to_string()).unwrap_or_default(), own(o, "flags").map(|v| v.to_string()).unwrap_or_default()),
            Value::Obj(_) if coll_parts(self).is_some_and(|c| c.0) => String::from("[object Map]"),
            Value::Obj(_) if coll_parts(self).is_some() => String::from("[object Set]"),
            Value::Obj(_) => String::from("[object Object]"),
            Value::Func(..) | Value::Native(..) => String::from("function () { [native code] }"),
            Value::Host(h) => format!("[object {}]", h),
            Value::Elem(_) => String::from("[object HTMLElement]"),
            Value::Style(_) => String::from("[object CSSStyleDeclaration]"),
            Value::Date(d) => date_str(*d, 0),
            Value::Promise(_) => String::from("[object Promise]"),
            Value::Gen(_) => String::from("[object Generator]"),
            Value::Big(b) => b.to_string_radix(10),
            Value::Buf(_) => String::from("[object ArrayBuffer]"),
            Value::TArr(t) if t.kind == TK_DV => String::from("[object DataView]"),
            Value::TArr(t) => t.vals().iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","),
            Value::Sym(s) => format!("Symbol({})", s.1),
        }
    }
    fn type_of(&self) -> &'static str {
        match self {
            Value::Undef => "undefined",
            Value::Null => "object",
            Value::Bool(_) => "boolean",
            Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::Func(..) | Value::Native(..) => "function",
            Value::Obj(_) if is_class(self) => "function",
            Value::Sym(_) => "symbol",
            Value::Big(_) => "bigint",
            _ => "object",
        }
    }
}

fn json(v: &Value, depth: usize) -> String {
    if depth > 8 {
        return String::from("null");
    }
    match v {
        Value::Str(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")),
        Value::Num(n) if n.is_finite() => num_str(*n),
        Value::Big(b) => b.to_string_radix(10),
        Value::Num(_) | Value::Null | Value::Undef => String::from("null"),
        Value::Bool(_) => v.to_string(),
        Value::Arr(a) => format!("[{}]", a.borrow().iter().map(|x| json(x, depth + 1)).collect::<Vec<_>>().join(",")),
        Value::Obj(o) => format!(
            "{{{}}}",
            o.borrow().iter().filter(|(k, x)| !hidden(k) && !matches!(x, Value::Func(..) | Value::Undef)).map(|(k, x)| format!("\"{}\":{}", k, json(x, depth + 1))).collect::<Vec<_>>().join(",")
        ),
        _ => String::from("null"),
    }
}

/// Sana: 0 — toString, 1 — sana, 2 — vaqt.
fn date_str(ms: f64, kind: u8) -> String {
    let t = crate::time::local((ms / 1000.0) as u64);
    match kind {
        1 => format!("{:02}.{:02}.{}", t.day, t.month, t.year),
        2 => format!("{:02}:{:02}:{:02}", t.hour, t.minute, t.second),
        _ => format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second),
    }
}

// ---------------- Bajariş ----------------

enum Ctl {
    Ret(Value),
    Brk,
    Cont,
    BrkL(Rc<str>),
    ContL(Rc<str>),
    Throw(Value),
}

type R = Result<Value, Ctl>;

/// Sikl tanasi natijasi: Ok(true) — sikldan çiqiş, Ok(false) — davom; yorliqli break/continue
/// shu siklga tegişli bölsa (my) — işlanadi, aks holda yuqoriga uzatiladi.
fn loop_ctl(r: Result<Value, Ctl>, my: &Option<Rc<str>>) -> Result<bool, Ctl> {
    match r {
        Ok(_) | Err(Ctl::Cont) => Ok(false),
        Err(Ctl::Brk) => Ok(true),
        Err(Ctl::ContL(l)) if my.as_ref() == Some(&l) => Ok(false),
        Err(Ctl::BrkL(l)) if my.as_ref() == Some(&l) => Ok(true),
        Err(e) => Err(e),
    }
}

fn err(msg: &str) -> Ctl {
    Ctl::Throw(Value::str(msg))
}

pub struct Timer {
    at: u64,
    every: Option<u64>,
    f: Value,
    id: u32,
    args: Vec<Value>,
    raf: bool, // requestAnimationFrame — argument: vaqt belgisi
}

/// Oxirgi çizilgan kadr geometriyasi (CSS px): elementlar qutilari, körinish ölçami, aylantiriş.
pub struct Geom {
    pub items: Vec<(u16, f32, f32, f32, f32)>,
    pub vw: f32,
    pub vh: f32,
    pub scroll: f32,
}
pub static GEOM: crate::sync::SpinLock<Geom> = crate::sync::SpinLock::new(Geom { items: Vec::new(), vw: 0.0, vh: 0.0, scroll: 0.0 });

/// GUI: kadr çizilgandan keyin geometriyani yangilaş.
pub fn set_geom(items: Vec<(u16, f32, f32, f32, f32)>, vw: f32, vh: f32, scroll: f32) {
    let mut g = GEOM.lock();
    g.items = items;
    g.vw = vw;
    g.vh = vh;
    g.scroll = scroll;
}

/// Element qutisi (sahifa koordinatalarida): uning va avlodlarining qatorlari birlaşmasi.
fn el_rect(doc: &Doc, el: usize) -> Option<(f32, f32, f32, f32)> {
    let g = GEOM.lock();
    let mut r: Option<(f32, f32, f32, f32)> = None;
    for &(e, x, y, w, h) in g.items.iter() {
        if e as usize == el || doc.within(e, el as u16) {
            r = Some(match r {
                None => (x, y, x + w, y + h),
                Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x + w), d.max(y + h)),
            });
        }
    }
    r.map(|(a, b, c, d)| (a, b, c - a, d - b))
}

fn rect_obj(x: f32, y: f32, w: f32, h: f32) -> Value {
    let n = |v: f32| Value::Num(v as f64);
    Value::Obj(Rc::new(RefCell::new(alloc::vec![
        (String::from("x"), n(x)),
        (String::from("y"), n(y)),
        (String::from("width"), n(w)),
        (String::from("height"), n(h)),
        (String::from("top"), n(y)),
        (String::from("left"), n(x)),
        (String::from("right"), n(x + w)),
        (String::from("bottom"), n(y + h)),
    ])))
}

/// MutationObserver kuzatuvi: (nişon, childList, attributes, characterData, subtree, attributeFilter, attributeOldValue)
struct MoTarget {
    el: usize,
    child: bool,
    attrs: bool,
    chars: bool,
    subtree: bool,
    filter: Vec<String>,
    old: bool,
}

struct MObs {
    obj: Value,
    cb: Value,
    targets: Vec<MoTarget>,
    records: Vec<Value>,
}

/// ResizeObserver / IntersectionObserver: (obyekt, callback, nişonlar va oxirgi holat)
struct GObs {
    obj: Value,
    cb: Value,
    inter: bool,
    thresholds: Vec<f32>,
    margin: f32,
    targets: Vec<(usize, f32, f32)>, // (element, oxirgi kenglik/nisbat, oxirgi balandlik/bosqiç)
}

/// WebSocket ulanişi (JS obyekti bilan).
struct WsSlot {
    obj: Value,
    url: String,
    protocols: String,
    conn: Option<crate::net::ws::Ws>,
    out: Vec<(bool, Vec<u8>)>, // (matnmi, mazmun)
    state: u8,                 // 0 ulanmoqda, 1 oçiq, 2 yopilmoqda, 3 yopiq
    close_req: Option<(u16, String)>,
}

/// Hodisa nişoni: element raqami, hujjat, oyna yoki EventTarget obyekti (ko'rsatkiç).
pub const TGT_DOC: usize = usize::MAX - 1;
pub const TGT_WIN: usize = usize::MAX;

/// Hodisa tinglovçisi.
struct Lsn {
    tgt: usize,
    ty: String,
    f: Value,
    capture: bool,
    once: bool,
    prop: bool, // el.onclick = … (bitta, almaştiriladi)
}

/// Qalqiydigan hodisa turlari.
fn ev_bubbles(ty: &str) -> bool {
    !matches!(ty, "focus" | "blur" | "mouseenter" | "mouseleave" | "load" | "unload" | "scroll" | "resize" | "pointerenter" | "pointerleave" | "toggle" | "error" | "abort")
}

/// Sahifaning JS muhiti (global ozgaruvçilar, taymerlar, hodisa işlovçilari).
pub struct Engine {
    globals: Env,
    timers: Vec<Timer>,
    /// Hodisa tinglovçilari (element / hujjat / oyna / EventTarget obyektlari)
    listeners: Vec<Lsn>,
    next_id: u32,
    pub log: Vec<String>,
    pub alerts: Vec<String>,
    steps: u32,
    now: u64,
    pub errors: usize,
    /// Mikrovazifalar: (muvaffaqiyat işlovçisi, xato işlovçisi, keyingi promise, qiymat, muvaffaqiyatmi)
    micro: Vec<(Value, Value, Rc<RefCell<Prom>>, Value, bool)>,
    /// fetch() sörovlari: (raqam, usul, manzil, tana) — GUI ularni fonda yuklaydi
    pub fetch_out: Vec<(u32, String, String, Option<String>)>,
    fetch_wait: Vec<(u32, Rc<RefCell<Prom>>)>,
    prevented: bool,
    /// Fokusdagi maydon va uning fokus paytidagi qiymati (change hodisasi uçun)
    focus_snap: Option<(usize, String)>,
    /// Siçqonça ostidagi element (mouseover / mouseout)
    hover_el: usize,
    mobs: Vec<MObs>,
    gobs: Vec<GObs>,
    /// customElements: (teg nomi, sinf)
    ce_defs: Vec<(String, Value)>,
    /// Elementlarning JS obyektlari (expando xossalar, custom element nusxalari)
    expando: alloc::collections::BTreeMap<usize, Value>,
    /// attachShadow: xost → ShadowRoot obyekti
    shadows: alloc::collections::BTreeMap<usize, Value>,
    /// <template>.content keşi
    tmpl_cache: alloc::collections::BTreeMap<usize, Value>,
    /// Qöşilgan shadow uslublari (takrorlanmasin)
    shadow_css: Vec<String>,
    ce_scanned: usize,
    no_redirect: bool,
    ce_waits: Vec<(String, Rc<RefCell<Prom>>)>,
    ws: Vec<WsSlot>,
    /// window.scrollTo / scrollIntoView sörovi (CSS px) — GUI bajaradi
    pub scroll_req: Option<f32>,
    /// Joriy sahifa manzili (location uçun)
    pub url: String,
    /// await uçun: fetch ni joyida (sinxron) bajariş — GUI beradi
    pub fetch_hook: Option<fn(&str, &str, Option<&str>) -> Result<(u16, String, String), String>>,
    /// <canvas> 2D kontekstlari: (canvas raqami, kontekst obyekti)
    ctxs: Vec<(usize, Value)>,
    /// Yorliqli sikl: keyingi boşlanadigan sikl shu yorliqni oladi
    label: Option<Rc<str>>,
    /// Hozir bajarilayotgan generatorlar (ichma-ich next() çaqiruvlari)
    gens: Vec<Rc<GenSt>>,
    /// Oxirgi tugagan iteratorning return qiymati (yield* natijasi)
    last_ret: Option<Value>,
    /// Oldindan yuklangan modul matnlari: (to'liq manzil, kod)
    pub mod_src: Vec<(String, String)>,
    /// Bajarilgan modullar: (manzil, eksport obyekti)
    modules: Vec<(String, Value)>,
    /// Bajarilayotgan modullar: (manzil, eksport obyekti, kutilayotgan eksportlar (mahalliy, nomi))
    mod_stack: Vec<(String, Value, Vec<(String, String)>)>,
    /// Aylanma importlar: tugallanmagan moduldan olingan nomlar — u tugagaç yangilanadi
    /// (muhit, mahalliy nom, modul manzili, eksport nomi)
    mod_fix: Vec<(Env, String, String, String)>,
}

const MAX_STEPS: u32 = 3_000_000;

impl Engine {
    pub fn new() -> Engine {
        let g = new_env(None);
        for h in ["document", "console", "Math", "window", "JSON", "Object", "Array", "Date", "Number", "String", "navigator", "location", "localStorage", "sessionStorage", "Symbol", "BigInt", "Reflect", "Intl", "Int8Array", "Uint8Array", "Uint8ClampedArray", "Int16Array", "Uint16Array", "Int32Array", "Uint32Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array"] {
            g.borrow_mut().vars.push((String::from(h), Value::Host(h)));
        }
        for h in ["Event", "CustomEvent", "KeyboardEvent", "MouseEvent", "PointerEvent", "InputEvent", "FocusEvent", "UIEvent", "WheelEvent", "SubmitEvent", "EventTarget", "Node", "Element", "HTMLElement"] {
            g.borrow_mut().vars.push((String::from(h), Value::Host(h)));
        }
        g.borrow_mut().vars.push((String::from("globalThis"), Value::Host("window")));
        g.borrow_mut().vars.push((String::from("self"), Value::Host("window")));
        g.borrow_mut().vars.push((String::from("Promise"), Value::Host("Promise")));
        g.borrow_mut().vars.push((String::from("URLSearchParams"), Value::Host("URLSearchParams")));
        for f in ["requestAnimationFrame", "cancelAnimationFrame"] {
            g.borrow_mut().vars.push((String::from(f), Value::Native(f, Box::new(Value::Undef))));
        }
        for h in ["performance", "XMLHttpRequest", "WebSocket", "MutationObserver", "ResizeObserver", "IntersectionObserver", "customElements", "ShadowRoot", "DocumentFragment", "HTMLTemplateElement"] {
            g.borrow_mut().vars.push((String::from(h), Value::Host(h)));
        }
        for f in ["fetch", "encodeURIComponent", "decodeURIComponent", "encodeURI", "decodeURI", "__sl", "alert", "setTimeout", "setInterval", "clearTimeout", "clearInterval", "parseInt", "parseFloat", "isNaN", "isFinite", "prompt", "confirm", "structuredClone", "atob", "btoa", "queueMicrotask"] {
            g.borrow_mut().vars.push((String::from(f), Value::Native(f, Box::new(Value::Undef))));
        }
        Engine {
            globals: g,
            timers: Vec::new(),
            listeners: Vec::new(),
            next_id: 1,
            log: Vec::new(),
            alerts: Vec::new(),
            steps: 0,
            now: 0,
            errors: 0,
            micro: Vec::new(),
            fetch_out: Vec::new(),
            fetch_wait: Vec::new(),

            prevented: false,
            focus_snap: None,
            hover_el: usize::MAX,
            mobs: Vec::new(),
            gobs: Vec::new(),
            ce_defs: Vec::new(),
            expando: alloc::collections::BTreeMap::new(),
            shadows: alloc::collections::BTreeMap::new(),
            tmpl_cache: alloc::collections::BTreeMap::new(),
            shadow_css: Vec::new(),
            ce_scanned: 0,
            no_redirect: false,
            ce_waits: Vec::new(),
            ws: Vec::new(),
            scroll_req: None,
            url: String::new(),
            fetch_hook: None,
            ctxs: Vec::new(),
            label: None,
            gens: Vec::new(),
            last_ret: None,
            mod_src: Vec::new(),
            modules: Vec::new(),
            mod_stack: Vec::new(),
            mod_fix: Vec::new(),
        }
    }

    /// Kodni bajaradi. Xato bölsa — matni (konsolga ham yoziladi).
    pub fn run(&mut self, code: &str, doc: &mut Doc, now: u64) -> Result<(), String> {
        self.steps = 0;
        self.now = now;
        let prog = Parser { t: lex(code)?, i: 0 }.program().inspect_err(|e| {
            self.errors += 1;
            self.log.push(format!("Sintaksis xatosi: {}", e));
        })?;
        let g = self.globals.clone();
        let r = self.exec_block(&prog, &g, doc);
        self.drain(doc);
        match r {
            Ok(_) | Err(Ctl::Ret(_)) => Ok(()),
            Err(Ctl::Throw(v)) => {
                self.errors += 1;
                let m = format!("Xato: {}", v.to_string());
                self.log.push(m.clone());
                Err(m)
            }
            Err(_) => Ok(()),
        }
    }

    /// Vaqti kelgan taymerlarni bajaradi. Bajarilgan bölsa — true.
    pub fn tick(&mut self, doc: &mut Doc, now: u64) -> bool {
        let mut ran = false;
        let mut k = 0;
        while k < self.timers.len() {
            if self.timers[k].at <= now {
                let f = self.timers[k].f.clone();
                let args = if self.timers[k].raf { alloc::vec![Value::Num(now as f64)] } else { self.timers[k].args.clone() };
                match self.timers[k].every {
                    Some(iv) => {
                        self.timers[k].at = now + iv.max(16);
                        k += 1;
                    }
                    None => {
                        self.timers.remove(k);
                    }
                }
                self.steps = 0;
                self.now = now;
                self.call_top(&f, args, doc);
                ran = true;
            } else {
                k += 1;
            }
        }
        if ran {
            self.drain(doc);
        }
        ran
    }

    /// await kutayotganda bir qadam: kutilayotgan fetch lar joyida bajariladi, aks holda
    /// eng yaqin taymergaça uxlab, uni işga tuşiradi. Hech narsa bölmasa — false.
    fn pump_sync(&mut self, doc: &mut Doc) -> bool {
        if !self.fetch_out.is_empty() {
            if let Some(hook) = self.fetch_hook {
                for (id, method, url, body) in core::mem::take(&mut self.fetch_out) {
                    let full = crate::net::http::join(&self.url, &url);
                    let r = hook(&method, &full, body.as_deref());
                    self.fetch_done(id, r, doc);
                }
                return true;
            }
        }
        if let Some(at) = self.timers.iter().map(|t| t.at).min() {
            let now = crate::timer::uptime_ms();
            if at > now {
                crate::task::sleep_ms((at - now).min(50));
            }
            let now = crate::timer::uptime_ms();
            self.tick(doc, now);
            return true;
        }
        false
    }

    /// Promise davomlarini (then) bajaradi.
    fn drain(&mut self, doc: &mut Doc) {
        let mut n = 0;
        while !self.micro.is_empty() && n < 10_000 {
            n += 1;
            let (fo, fe, next, v, ok) = self.micro.remove(0);
            let h = if ok { fo } else { fe };
            if matches!(h, Value::Func(..) | Value::Native(..)) {
                self.steps = 0;
                match self.call(&h, alloc::vec![v], Value::Undef, doc) {
                    Ok(r) => self.resolve(&next, r),
                    Err(Ctl::Throw(e)) => self.settle(&next, false, e),
                    Err(_) => self.settle(&next, true, Value::Undef),
                }
            } else {
                self.settle(&next, ok, v);
            }
        }
        if self.mobs.iter().any(|m| !m.records.is_empty()) {
            self.deliver_mutations(doc);
        }
        if !self.ce_defs.is_empty() && doc.elems.len() > self.ce_scanned {
            let _ = self.ce_upgrade_all(doc);
        }
    }

    /// Promise ni qiymat bilan yeçadi (qiymat özi Promise bölsa — unga ulanadi).
    fn resolve(&mut self, p: &Rc<RefCell<Prom>>, v: Value) {
        if let Value::Promise(q) = &v {
            if Rc::ptr_eq(p, q) {
                return;
            }
            let st = q.borrow().state.clone();
            match st {
                PState::Ok(x) => self.settle(p, true, x),
                PState::Err(x) => self.settle(p, false, x),
                PState::Pending => q.borrow_mut().cbs.push((Value::Undef, Value::Undef, p.clone())),
            }
            return;
        }
        self.settle(p, true, v);
    }

    fn settle(&mut self, p: &Rc<RefCell<Prom>>, ok: bool, v: Value) {
        let cbs = {
            let mut b = p.borrow_mut();
            if !matches!(b.state, PState::Pending) {
                return;
            }
            b.state = if ok { PState::Ok(v.clone()) } else { PState::Err(v.clone()) };
            core::mem::take(&mut b.cbs)
        };
        for (fo, fe, next) in cbs {
            self.micro.push((fo, fe, next, v.clone(), ok));
        }
    }

    fn then(&mut self, p: &Rc<RefCell<Prom>>, fo: Value, fe: Value) -> Value {
        let next = new_prom();
        let st = p.borrow().state.clone();
        match st {
            PState::Pending => p.borrow_mut().cbs.push((fo, fe, next.clone())),
            PState::Ok(v) => self.micro.push((fo, fe, next.clone(), v, true)),
            PState::Err(v) => self.micro.push((fo, fe, next.clone(), v, false)),
        }
        Value::Promise(next)
    }

    /// fetch() javobi keldi (GUI çaqiradi): javob obyekti bilan promise yeçiladi.
    pub fn fetch_done(&mut self, id: u32, res: Result<(u16, String, String), String>, doc: &mut Doc) {
        let Some(k) = self.fetch_wait.iter().position(|(i, _)| *i == id) else { return };
        let (_, p) = self.fetch_wait.remove(k);
        match res {
            Ok((status, body, url)) => {
                let b = Value::str(&body);
                let o = alloc::vec![
                    (String::from("status"), Value::Num(status as f64)),
                    (String::from("ok"), Value::Bool((200..300).contains(&status))),
                    (String::from("url"), Value::str(&url)),
                    (String::from("text"), Value::Native("resp.text", Box::new(b.clone()))),
                    (String::from("json"), Value::Native("resp.json", Box::new(b))),
                ];
                self.settle(&p, true, Value::Obj(Rc::new(RefCell::new(o))));
            }
            Err(e) => self.settle(&p, false, Value::str(&format!("TypeError: fetch: {}", e))),
        }
        self.drain(doc);
    }

    /// Forma yuborilyapti: submit işlovçilari. true — preventDefault() çaqirildi.
    pub fn submit(&mut self, el: usize, doc: &mut Doc, now: u64) -> bool {
        self.fire(el, "submit", &[], doc, now).1
    }

    /// Element bosildi: mousedown, mouseup, click (qalqiş bilan). true — biror işlovçi işladi.
    pub fn click(&mut self, el: usize, doc: &mut Doc, now: u64) -> bool {
        self.fire(el, "mousedown", &[("button", Value::Num(0.0))], doc, now);
        self.fire(el, "mouseup", &[("button", Value::Num(0.0))], doc, now);
        self.fire(el, "click", &[("button", Value::Num(0.0)), ("detail", Value::Num(1.0))], doc, now).0
    }

    /// Bosiş: (işlovçi işladimi, preventDefault çaqirildimi).
    pub fn click_ex(&mut self, el: usize, doc: &mut Doc, now: u64) -> (bool, bool) {
        self.fire(el, "mousedown", &[("button", Value::Num(0.0))], doc, now);
        self.fire(el, "mouseup", &[("button", Value::Num(0.0))], doc, now);
        self.fire(el, "click", &[("button", Value::Num(0.0)), ("detail", Value::Num(1.0))], doc, now)
    }

    /// Fokus özgardi (maydon elementlari): change (qiymat özgargan bölsa), blur/focusout, focus/focusin.
    pub fn focus_change(&mut self, new_el: Option<usize>, doc: &mut Doc, now: u64) {
        let old = self.focus_snap.take();
        if let Some((o, v)) = &old {
            if Some(*o) == new_el {
                self.focus_snap = old.clone();
                return;
            }
            let cur = doc.input_of(*o).map(|k| doc.inputs[k].value.clone()).unwrap_or_default();
            if cur != *v {
                self.fire(*o, "change", &[], doc, now);
            }
            self.fire(*o, "blur", &[], doc, now);
            self.fire(*o, "focusout", &[], doc, now);
        }
        match new_el {
            Some(n) => {
                let v = doc.input_of(n).map(|k| doc.inputs[k].value.clone()).unwrap_or_default();
                self.focus_snap = Some((n, v));
                doc.focused = n as u16;
                self.fire(n, "focus", &[], doc, now);
                self.fire(n, "focusin", &[], doc, now);
            }
            None => doc.focused = crate::html::NO_EL,
        }
    }

    /// Siçqonça harakati: mousemove, va element almaşganda mouseout/over, leave/enter.
    pub fn pointer_move(&mut self, el: usize, x: f64, y: f64, doc: &mut Doc, now: u64) {
        let pos = [("clientX", Value::Num(x)), ("clientY", Value::Num(y)), ("pageX", Value::Num(x)), ("pageY", Value::Num(y)), ("offsetX", Value::Num(x)), ("offsetY", Value::Num(y))];
        let old = self.hover_el;
        if el != old {
            self.hover_el = el;
            let rel = |v: usize| if v == usize::MAX { Value::Null } else { Value::Elem(v) };
            if old != usize::MAX && old < doc.elems.len() {
                let mut init: Vec<(&str, Value)> = pos.to_vec();
                init.push(("relatedTarget", rel(el)));
                self.fire(old, "mouseout", &init, doc, now);
                // mouseleave: eski zanjirdagi, yangi elementni öz içiga olmaganlar
                let mut cur = old as u16;
                while cur != crate::html::NO_EL && cur != crate::html::DETACHED {
                    if el != usize::MAX && doc.within(el as u16, cur) {
                        break;
                    }
                    self.fire(cur as usize, "mouseleave", &init, doc, now);
                    cur = doc.elems.get(cur as usize).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
                }
            }
            if el != usize::MAX && el < doc.elems.len() {
                let mut init: Vec<(&str, Value)> = pos.to_vec();
                init.push(("relatedTarget", rel(old)));
                self.fire(el, "mouseover", &init, doc, now);
                let mut chain = Vec::new();
                let mut cur = el as u16;
                while cur != crate::html::NO_EL && cur != crate::html::DETACHED && chain.len() < 64 {
                    if old != usize::MAX && old < doc.elems.len() && doc.within(old as u16, cur) {
                        break;
                    }
                    chain.push(cur as usize);
                    cur = doc.elems.get(cur as usize).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
                }
                for c in chain.into_iter().rev() {
                    self.fire(c, "mouseenter", &init, doc, now);
                }
            }
        }
        if el != usize::MAX && self.wants("mousemove") {
            self.fire(el, "mousemove", &pos, doc, now);
        }
    }

    /// Klaviatura hodisasi (keydown / keyup) — fokusdagi element yoki hujjatga. true — preventDefault.
    pub fn key_event(&mut self, ty: &str, el: Option<usize>, key: &str, code: &str, shift: bool, ctrl: bool, doc: &mut Doc, now: u64) -> bool {
        let t = el.unwrap_or(TGT_DOC);
        let kc = key_code(key);
        let init = [
            ("key", Value::str(key)),
            ("code", Value::str(code)),
            ("keyCode", Value::Num(kc)),
            ("which", Value::Num(kc)),
            ("shiftKey", Value::Bool(shift)),
            ("ctrlKey", Value::Bool(ctrl)),
            ("altKey", Value::Bool(false)),
            ("metaKey", Value::Bool(false)),
            ("repeat", Value::Bool(false)),
        ];
        self.fire(t, ty, &init, doc, now).1
    }

    /// Şu turdagi tinglovçi umuman bormi (GUI: siçqonça harakatini kuzatiş kerakmi).
    pub fn wants(&self, ty: &str) -> bool {
        self.listeners.iter().any(|l| l.ty == ty)
    }

    /// Hodisa yuboriş: nişon `el` (yoki TGT_DOC / TGT_WIN), qöşimça xossalar bilan.
    /// Qaytaradi: (biror işlovçi işladimi, preventDefault çaqirildimi).
    pub fn fire(&mut self, el: usize, ty: &str, init: &[(&str, Value)], doc: &mut Doc, now: u64) -> (bool, bool) {
        self.steps = 0;
        self.now = now;
        let mut props: Vec<(String, Value)> = alloc::vec![
            (String::from("type"), Value::str(ty)),
            (String::from("bubbles"), Value::Bool(ev_bubbles(ty))),
            (String::from("cancelable"), Value::Bool(true)),
            (String::from("isTrusted"), Value::Bool(true)),
        ];
        for (k, v) in init {
            props.push((String::from(*k), v.clone()));
        }
        let cls = match ty {
            "keydown" | "keyup" | "keypress" => "KeyboardEvent",
            "click" | "dblclick" | "mousedown" | "mouseup" | "mousemove" | "mouseover" | "mouseout" | "mouseenter" | "mouseleave" | "contextmenu" => "MouseEvent",
            "input" | "beforeinput" => "InputEvent",
            "focus" | "blur" | "focusin" | "focusout" => "FocusEvent",
            "submit" => "SubmitEvent",
            _ => "Event",
        };
        props.push((String::from("\u{0}cls"), Value::str(cls)));
        let ev = new_event(props, now);
        let tv = self.tgt_val(el);
        let ran = match self.dispatch(el, &tv, &ev, doc) {
            Ok(r) => r,
            Err(Ctl::Throw(v)) => {
                self.errors += 1;
                self.log.push(format!("Xato: {}", v.to_string()));
                true
            }
            Err(_) => true,
        };
        self.drain(doc);
        let prevented = matches!(&ev, Value::Obj(o) if matches!(own(o, "defaultPrevented"), Some(Value::Bool(true))));
        (ran, prevented)
    }

    fn tgt_val(&self, t: usize) -> Value {
        match t {
            TGT_DOC => Value::Host("document"),
            TGT_WIN => Value::Host("window"),
            i => Value::Elem(i),
        }
    }

    /// Hodisa yöli: nişon, ajdodlari, hujjat, oyna (EventTarget obyekti — faqat özi).
    fn ev_path(&self, t: usize, doc: &Doc) -> Vec<usize> {
        let mut p = alloc::vec![t];
        if t == TGT_WIN {
            return p;
        }
        if t == TGT_DOC {
            p.push(TGT_WIN);
            return p;
        }
        if t >= doc.elems.len() {
            return p; // obyekt
        }
        let mut cur = doc.elems.get(t).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
        while cur != crate::html::NO_EL && cur != crate::html::DETACHED && p.len() < 256 {
            p.push(cur as usize);
            cur = doc.elems.get(cur as usize).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
        }
        if doc.connected(t) {
            p.push(TGT_DOC);
            p.push(TGT_WIN);
        }
        p
    }

    /// Ucta faza: capture (yuqoridan), target, bubble (pastdan). true — biror işlovçi işladi.
    fn dispatch(&mut self, t: usize, tv: &Value, ev: &Value, doc: &mut Doc) -> Result<bool, Ctl> {
        let Value::Obj(eo) = ev else { return Ok(false) };
        let ty = own(eo, "type").map(|v| v.to_string()).unwrap_or_default();
        let bubbles = own(eo, "bubbles").is_some_and(|v| v.truthy());
        let path = self.ev_path(t, doc);
        let set = |k: &str, v: Value| {
            let mut b = eo.borrow_mut();
            match b.iter_mut().find(|(x, _)| x == k) {
                Some(s) => s.1 = v,
                None => b.push((String::from(k), v)),
            }
        };
        set("target", tv.clone());
        set("srcElement", tv.clone());
        let pv: Vec<Value> = path.iter().map(|&p| if p == t { tv.clone() } else { self.tgt_val(p) }).collect();
        set("\u{0}path", Value::Arr(Rc::new(RefCell::new(pv.clone()))));
        let stopped = |eo: &Rc<RefCell<Vec<(String, Value)>>>| own(eo, "\u{0}stop").is_some_and(|v| v.truthy());
        let mut ran = false;
        // 1) capture
        for k in (1..path.len()).rev() {
            set("eventPhase", Value::Num(1.0));
            ran |= self.run_listeners(path[k], &pv[k], &ty, Some(true), ev, doc)?;
            if stopped(eo) {
                return Ok(ran);
            }
        }
        // 2) nişon
        set("eventPhase", Value::Num(2.0));
        ran |= self.run_listeners(path[0], &pv[0], &ty, None, ev, doc)?;
        ran |= self.run_inline(path[0], &ty, ev, doc);
        // 3) bubble
        if bubbles {
            for k in 1..path.len() {
                if stopped(eo) {
                    break;
                }
                set("eventPhase", Value::Num(3.0));
                ran |= self.run_listeners(path[k], &pv[k], &ty, Some(false), ev, doc)?;
                ran |= self.run_inline(path[k], &ty, ev, doc);
            }
        }
        set("eventPhase", Value::Num(0.0));
        set("currentTarget", Value::Null);
        Ok(ran)
    }

    fn run_listeners(&mut self, t: usize, tv: &Value, ty: &str, capture: Option<bool>, ev: &Value, doc: &mut Doc) -> Result<bool, Ctl> {
        let fs: Vec<(Value, bool)> = self.listeners.iter().filter(|l| l.tgt == t && l.ty == ty && capture.is_none_or(|c| c == l.capture)).map(|l| (l.f.clone(), l.once)).collect();
        if fs.is_empty() {
            return Ok(false);
        }
        let Value::Obj(eo) = ev else { return Ok(false) };
        {
            let mut b = eo.borrow_mut();
            match b.iter_mut().find(|(x, _)| x == "currentTarget") {
                Some(s) => s.1 = tv.clone(),
                None => b.push((String::from("currentTarget"), tv.clone())),
            }
        }
        for (f, once) in fs {
            if once {
                self.listeners.retain(|l| !(l.tgt == t && l.ty == ty && l.once && same_fn(&l.f, &f)));
            }
            // handleEvent obyektlari ham
            let r = match &f {
                Value::Obj(o) if own(o, "handleEvent").is_some() => {
                    let h = own(o, "handleEvent").unwrap_or(Value::Undef);
                    self.call(&h, alloc::vec![ev.clone()], f.clone(), doc)
                }
                _ => self.call(&f, alloc::vec![ev.clone()], tv.clone(), doc),
            };
            match r {
                Ok(v) => {
                    // onX = function() { return false } — preventDefault
                    if matches!(v, Value::Bool(false)) && self.listeners.iter().any(|l| l.prop && same_fn(&l.f, &f)) {
                        eo.borrow_mut().push((String::from("defaultPrevented"), Value::Bool(true)));
                    }
                }
                Err(Ctl::Throw(v)) => {
                    self.errors += 1;
                    self.log.push(format!("Xato: {}", v.to_string()));
                }
                Err(e) => return Err(e),
            }
            if own(eo, "\u{0}stopi").is_some_and(|v| v.truthy()) {
                break;
            }
        }
        Ok(true)
    }

    /// HTML atributidagi işlovçi (onclick="…", oninput="…"): `event` va `this` bilan.
    fn run_inline(&mut self, t: usize, ty: &str, ev: &Value, doc: &mut Doc) -> bool {
        let Some(info) = doc.elems.get(t) else { return false };
        let name = format!("on{}", ty);
        let code = if ty == "click" { info.onclick.clone() } else { None }.or_else(|| info.attrs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone()));
        let Some(code) = code else { return false };
        // function(event) { code } — this = element
        let Ok(prog) = lex(&code).and_then(|tk| Parser { t: tk, i: 0 }.program()) else { return false };
        let def = Rc::new(FDef { params: alloc::vec![Expr::Id(String::from("event"))], body: prog, expr: None, arrow: false, is_async: core::cell::Cell::new(false), is_gen: core::cell::Cell::new(false) });
        let f = Value::Func(def, self.globals.clone());
        match self.call(&f, alloc::vec![ev.clone()], Value::Elem(t), doc) {
            Ok(Value::Bool(false)) => {
                if let Value::Obj(eo) = ev {
                    eo.borrow_mut().push((String::from("defaultPrevented"), Value::Bool(true)));
                }
            }
            Err(Ctl::Throw(v)) => {
                self.errors += 1;
                self.log.push(format!("Xato: {}", v.to_string()));
            }
            _ => {}
        }
        true
    }

    pub fn has_handler(&self, el: usize, doc: &Doc) -> bool {
        let mut cur = el as u16;
        let mut n = 0;
        while cur != crate::html::NO_EL && cur != crate::html::DETACHED && n < 64 {
            let c = cur as usize;
            if self.listeners.iter().any(|l| l.tgt == c && matches!(l.ty.as_str(), "click" | "mousedown" | "mouseup")) || doc.elems.get(c).is_some_and(|e| e.onclick.is_some()) {
                return true;
            }
            cur = doc.elems.get(c).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
            n += 1;
        }
        self.listeners.iter().any(|l| (l.tgt == TGT_DOC || l.tgt == TGT_WIN) && l.ty == "click")
    }

    fn call_top(&mut self, f: &Value, args: Vec<Value>, doc: &mut Doc) {
        if let Err(Ctl::Throw(v)) = self.call(f, args, Value::Undef, doc) {
            self.errors += 1;
            self.log.push(format!("Xato: {}", v.to_string()));
        }
    }

    fn step(&mut self) -> Result<(), Ctl> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err(err("Skript juda uzoq işladi (to'xtatildi)"));
        }
        Ok(())
    }

    fn lookup(&self, env: &Env, name: &str) -> Option<Value> {
        let mut cur = Some(env.clone());
        while let Some(e) = cur {
            let b = e.borrow();
            if let Some((_, v)) = b.vars.iter().rev().find(|(n, _)| n == name) {
                return Some(v.clone());
            }
            cur = b.parent.clone();
        }
        None
    }

    fn set_var(&self, env: &Env, name: &str, v: Value) {
        let mut cur = Some(env.clone());
        while let Some(e) = cur {
            let mut b = e.borrow_mut();
            if let Some(slot) = b.vars.iter_mut().rev().find(|(n, _)| n == name) {
                slot.1 = v;
                return;
            }
            cur = b.parent.clone();
        }
        self.globals.borrow_mut().vars.push((String::from(name), v));
    }

    fn exec_block(&mut self, stmts: &[Stmt], env: &Env, doc: &mut Doc) -> R {
        // Funksiya deklaratsiyalari oldindan (hoisting)
        for s in stmts {
            let s = match s {
                Stmt::Export(x) | Stmt::ExportDefaultDecl(x, _) => &**x,
                s => s,
            };
            if let Stmt::Fun(n, f) = s {
                env.borrow_mut().vars.push((n.clone(), Value::Func(f.clone(), env.clone())));
            }
        }
        for s in stmts {
            self.exec(s, env, doc)?;
        }
        Ok(Value::Undef)
    }

    fn exec(&mut self, s: &Stmt, env: &Env, doc: &mut Doc) -> R {
        self.step()?;
        match s {
            Stmt::Var(list) => {
                for (n, init) in list {
                    let v = match init {
                        Some(e) => self.eval(e, env, doc)?,
                        None => Value::Undef,
                    };
                    match n {
                        Expr::Id(n) => env.borrow_mut().vars.push((n.clone(), v)),
                        p => self.bind(p, v, env, doc, true)?,
                    }
                }
            }
            Stmt::Expr(e) => {
                self.eval(e, env, doc)?;
            }
            Stmt::If(c, a, b) => {
                if self.eval(c, env, doc)?.truthy() {
                    self.exec(a, env, doc)?;
                } else if let Some(b) = b {
                    self.exec(b, env, doc)?;
                }
            }
            Stmt::While(c, body) => {
                let my = self.label.take();
                while self.eval(c, env, doc)?.truthy() {
                    let r = self.exec(body, env, doc);
                    if loop_ctl(r, &my)? {
                        break;
                    }
                }
            }
            Stmt::DoWhile(body, c) => {
                let my = self.label.take();
                loop {
                    let r = self.exec(body, env, doc);
                    if loop_ctl(r, &my)? {
                        break;
                    }
                    if !self.eval(c, env, doc)?.truthy() {
                        break;
                    }
                }
            }
            Stmt::For(init, cond, upd, body) => self.exec_for(init.as_deref(), cond.as_ref(), upd.as_ref(), body, env, doc)?,
            Stmt::ForOf(n, it, body, of) => self.exec_for_of(n, it, body, *of, env, doc)?,
            Stmt::ForAwait(n, it, body) => self.exec_for_await(n, it, body, env, doc)?,
            Stmt::Block(b) => {
                let e2 = new_env(Some(env.clone()));
                self.exec_block(b, &e2, doc)?;
            }
            Stmt::Ret(e) => {
                let v = match e {
                    Some(e) => self.eval(e, env, doc)?,
                    None => Value::Undef,
                };
                return Err(Ctl::Ret(v));
            }
            Stmt::Break => return Err(Ctl::Brk),
            Stmt::Cont => return Err(Ctl::Cont),
            Stmt::Import(src, names) => self.exec_import(src, names, env, doc)?,
            Stmt::Export(st) => {
                self.exec(st, env, doc)?;
                let mut ns: Vec<String> = Vec::new();
                match &**st {
                    Stmt::Fun(n, _) => ns.push(n.clone()),
                    Stmt::Var(v) => {
                        for (p, _) in v {
                            pat_names(p, &mut ns);
                        }
                    }
                    _ => {}
                }
                if let Some(m) = self.mod_stack.last_mut() {
                    m.2.extend(ns.into_iter().map(|n| (n.clone(), n)));
                }
            }
            Stmt::ExportNames(names, from) => self.exec_export_names(names, from.as_deref(), env, doc)?,
            Stmt::ExportDefaultDecl(st, n) => {
                self.exec(st, env, doc)?;
                if let Some(m) = self.mod_stack.last_mut() {
                    m.2.push((n.clone(), String::from("default")));
                }
            }
            Stmt::ExportDefault(e) => {
                let v = self.eval(e, env, doc)?;
                if let Some(ex) = self.mod_stack.last().map(|m| m.1.clone()) {
                    self.put(&ex, "default", v, doc)?;
                }
            }
            Stmt::BreakL(l) => return Err(Ctl::BrkL(l.clone())),
            Stmt::ContL(l) => return Err(Ctl::ContL(l.clone())),
            Stmt::Label(l, st) => {
                let is_loop = matches!(**st, Stmt::While(..) | Stmt::DoWhile(..) | Stmt::For(..) | Stmt::ForOf(..));
                if is_loop {
                    self.label = Some(l.clone());
                }
                match self.exec(st, env, doc) {
                    Err(Ctl::BrkL(x)) if x == *l => {}
                    Err(e) => return Err(e),
                    Ok(_) => {}
                }
            }
            Stmt::Fun(..) | Stmt::Empty => {}
            Stmt::Throw(e) => {
                let v = self.eval(e, env, doc)?;
                return Err(Ctl::Throw(v));
            }
            Stmt::Try(body, catch, fin) => self.exec_try(body, catch.as_ref(), fin, env, doc)?,
            Stmt::Switch(d, cases) => self.exec_switch(d, cases, env, doc)?,
        }
        Ok(Value::Undef)
    }


    // ---------------- DOM: yaratilgan (hali qöşilmagan) elementlar ----------------

    /// Bog'lanmagan element obyekti xossalari / metodlari (öz kaliti bölmasa).
    fn vel_get(&mut self, obj: &Value, o: &Rc<RefCell<Vec<(String, Value)>>>, key: &str, _doc: &mut Doc) -> Option<Value> {
        let kind = o.borrow().first().map(|(k, _)| k.clone())?;
        if !matches!(kind.as_str(), "__tag" | "__text" | "__frag") {
            return None;
        }
        if o.borrow().iter().any(|(k, _)| k == key) {
            return None;
        }
        let nat = |n: &'static str| Some(Value::Native(n, Box::new(obj.clone())));
        if key == "canPlayType" && kind == "__tag" && obj_field(o, "__tag").is_some_and(|t| matches!(t.to_string().to_ascii_lowercase().as_str(), "video" | "audio")) {
            return nat("media.canPlay");
        }
        let kids = || match obj_field(o, "__kids") {
            Some(Value::Arr(a)) => a.borrow().clone(),
            _ => Vec::new(),
        };
        let lazy = |k: &str| {
            let v = Value::Obj(Rc::new(RefCell::new(Vec::new())));
            o.borrow_mut().push((String::from(k), v.clone()));
            Some(v)
        };
        if kind == "__text" {
            return match key {
                "textContent" | "data" | "nodeValue" | "wholeText" => obj_field(o, "__text"),
                "nodeType" => Some(Value::Num(3.0)),
                "nodeName" => Some(Value::str("#text")),
                "parentNode" | "parentElement" => Some(Value::Null),
                _ => None,
            };
        }
        let tag = match obj_field(o, "__tag") {
            Some(t) => t.to_string(),
            None => String::from("#document-fragment"),
        };
        match key {
            "appendChild" | "append" => nat("vel.append"),
            "prepend" => nat("vel.prepend"),
            "insertBefore" => nat("vel.insertBefore"),
            "removeChild" => nat("vel.removeChild"),
            "replaceChildren" => nat("vel.replaceChildren"),
            "setAttribute" => nat("vel.setAttr"),
            "getAttribute" => nat("vel.getAttr"),
            "hasAttribute" => nat("vel.hasAttr"),
            "removeAttribute" => nat("vel.removeAttr"),
            "toggleAttribute" => nat("vel.toggleAttr"),
            "addEventListener" => nat("vel.listen"),
            "removeEventListener" | "focus" | "blur" | "click" | "scrollIntoView" | "remove" => nat("noop"),
            "cloneNode" => nat("vel.clone"),
            "querySelector" => nat("vel.query"),
            "querySelectorAll" => nat("vel.queryAll"),
            "contains" => nat("vel.contains"),
            "hasChildNodes" => Some(Value::Native("vel.hasKids", Box::new(obj.clone()))),
            "insertAdjacentHTML" => nat("vel.insAdjHTML"),
            "children" | "childNodes" => Some(Value::Arr(Rc::new(RefCell::new(kids())))),
            "childElementCount" => Some(Value::Num(kids().iter().filter(|k| !matches!(k, Value::Obj(x) if x.borrow().first().is_some_and(|(n, _)| n == "__text"))).count() as f64)),
            "firstChild" | "firstElementChild" => Some(kids().first().cloned().unwrap_or(Value::Null)),
            "lastChild" | "lastElementChild" => Some(kids().last().cloned().unwrap_or(Value::Null)),
            "parentNode" | "parentElement" => Some(Value::Null),
            "nextSibling" | "previousSibling" | "nextElementSibling" | "previousElementSibling" => Some(Value::Null),
            "isConnected" => Some(Value::Bool(false)),
            "tagName" | "nodeName" => Some(Value::str(&tag.to_ascii_uppercase())),
            "localName" => Some(Value::str(&tag)),
            "nodeType" => Some(Value::Num(if kind == "__frag" { 11.0 } else { 1.0 })),
            "ownerDocument" => Some(Value::Host("document")),
            "style" | "__attrs" => lazy(key),
            "dataset" => {
                let v = Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("\u{0}dso"), Value::Bool(true))])));
                o.borrow_mut().push((String::from("dataset"), v.clone()));
                Some(v)
            }
            "classList" => Some(Value::Obj(Rc::new(RefCell::new(alloc::vec![
                (String::from("add"), Value::Native("vcl.add", Box::new(obj.clone()))),
                (String::from("remove"), Value::Native("vcl.remove", Box::new(obj.clone()))),
                (String::from("toggle"), Value::Native("vcl.toggle", Box::new(obj.clone()))),
                (String::from("contains"), Value::Native("vcl.contains", Box::new(obj.clone()))),
            ])))),
            "outerHTML" | "innerHTML" if kind == "__tag" => {
                let mut binds = Vec::new();
                let h = self.obj_html(obj, &mut binds, _doc);
                let h = strip_zv(&h);
                if key == "outerHTML" {
                    Some(Value::str(&h))
                } else {
                    let a = h.find('>').map(|k| k + 1).unwrap_or(0);
                    let b = h.rfind("</").unwrap_or(h.len()).max(a);
                    Some(Value::str(&h[a..b]))
                }
            }
            "textContent" | "innerText" => {
                let mut t = String::new();
                for k in kids() {
                    t.push_str(&self.get(&k, "textContent", _doc).map(|v| v.to_string()).unwrap_or_default());
                }
                Some(Value::str(&t))
            }
            _ => None,
        }
    }

    fn vel_kids(o: &Rc<RefCell<Vec<(String, Value)>>>) -> Rc<RefCell<Vec<Value>>> {
        if let Some(Value::Arr(a)) = obj_field(o, "__kids") {
            return a;
        }
        let a = Rc::new(RefCell::new(Vec::new()));
        o.borrow_mut().push((String::from("__kids"), Value::Arr(a.clone())));
        a
    }

    fn vel_native(&mut self, name: &str, this: &Value, a: &[Value], doc: &mut Doc) -> R {
        let arg = |i: usize| a.get(i).cloned().unwrap_or(Value::Undef);
        let Value::Obj(o) = this else { return Ok(Value::Undef) };
        if let Some(i) = vel_bound(o) {
            // allaqaçon qöşilgan — haqiqiy element metodi
            let m = name.trim_start_matches("vel.");
            let real = match m {
                "append" => "appendChild",
                "setAttr" => "setAttribute",
                "getAttr" => "getAttribute",
                "hasAttr" => "hasAttribute",
                "removeAttr" => "removeAttribute",
                "toggleAttr" => "toggleAttribute",
                "listen" => "addEventListener",
                "clone" => "cloneNode",
                "query" => "querySelector",
                "queryAll" => "querySelectorAll",
                "hasKids" => "hasChildNodes",
                "insAdjHTML" => "insertAdjacentHTML",
                x => x,
            };
            let f = self.get(&Value::Elem(i), real, doc)?;
            return self.call(&f, a.to_vec(), Value::Elem(i), doc);
        }
        let attrs = || -> Rc<RefCell<Vec<(String, Value)>>> {
            if let Some(Value::Obj(x)) = obj_field(o, "__attrs") {
                return x;
            }
            let x = Rc::new(RefCell::new(Vec::new()));
            o.borrow_mut().push((String::from("__attrs"), Value::Obj(x.clone())));
            x
        };
        let set_field = |k: &str, v: Value| {
            let mut b = o.borrow_mut();
            match b.iter_mut().find(|(x, _)| x == k) {
                Some(s) => s.1 = v,
                None => b.push((String::from(k), v)),
            }
        };
        Ok(match name {
            "vel.append" | "vel.prepend" | "vel.insertBefore" => {
                let kids = Self::vel_kids(o);
                let items: Vec<Value> = if name == "vel.insertBefore" { alloc::vec![arg(0)] } else { a.to_vec() };
                let mut flat = Vec::new();
                for x in items {
                    match &x {
                        // fragment — uning bolalari köçadi
                        Value::Obj(f) if f.borrow().first().is_some_and(|(k, _)| k == "__frag") => {
                            let fk = Self::vel_kids(f);
                            flat.extend(fk.borrow_mut().drain(..));
                        }
                        Value::Str(_) | Value::Num(_) => flat.push(Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("__text"), Value::str(&x.to_string()))])))),
                        _ => flat.push(x.clone()),
                    }
                }
                let mut k = kids.borrow_mut();
                let at = match name {
                    "vel.prepend" => 0,
                    "vel.insertBefore" => {
                        let r = arg(1);
                        k.iter().position(|v| same_node(v, &r)).unwrap_or(k.len())
                    }
                    _ => k.len(),
                };
                k.splice(at..at, flat);
                arg(0)
            }
            "vel.removeChild" => {
                let kids = Self::vel_kids(o);
                let r = arg(0);
                kids.borrow_mut().retain(|v| !same_node(v, &r));
                r
            }
            "vel.replaceChildren" => {
                Self::vel_kids(o).borrow_mut().clear();
                set_field("innerHTML", Value::str(""));
                set_field("textContent", Value::str(""));
                return self.vel_native("vel.append", this, a, doc);
            }
            "vel.setAttr" | "vel.removeAttr" | "vel.toggleAttr" => {
                let n = arg(0).to_string().to_ascii_lowercase();
                let remove = name == "vel.removeAttr" || (name == "vel.toggleAttr" && (if a.len() > 1 { !arg(1).truthy() } else { obj_field(&attrs(), &n).is_some() || (n == "class" && !obj_field(o, "className").map(|v| v.to_string()).unwrap_or_default().is_empty()) }));
                let val = if name == "vel.setAttr" { arg(1).to_string() } else { String::new() };
                match n.as_str() {
                    "id" => set_field("id", Value::str(if remove { "" } else { &val })),
                    "class" => set_field("className", Value::str(if remove { "" } else { &val })),
                    _ => {
                        let at = attrs();
                        at.borrow_mut().retain(|(k, _)| *k != n);
                        if !remove {
                            at.borrow_mut().push((n, Value::str(&val)));
                        }
                    }
                }
                if name == "vel.toggleAttr" { Value::Bool(!remove) } else { Value::Undef }
            }
            "vel.getAttr" | "vel.hasAttr" => {
                let n = arg(0).to_string().to_ascii_lowercase();
                let v = match n.as_str() {
                    "id" | "class" => obj_field(o, if n == "id" { "id" } else { "className" }).map(|v| v.to_string()).filter(|s| !s.is_empty()),
                    _ => obj_field(&attrs(), &n).map(|v| v.to_string()),
                };
                if name == "vel.hasAttr" {
                    Value::Bool(v.is_some())
                } else {
                    v.map(|s| Value::str(&s)).unwrap_or(Value::Null)
                }
            }
            "vel.listen" => {
                let ls = match obj_field(o, "__ls") {
                    Some(Value::Arr(x)) => x,
                    _ => {
                        let x = Rc::new(RefCell::new(Vec::new()));
                        o.borrow_mut().push((String::from("__ls"), Value::Arr(x.clone())));
                        x
                    }
                };
                ls.borrow_mut().push(Value::Arr(Rc::new(RefCell::new(alloc::vec![arg(0), arg(1), arg(2)]))));
                Value::Undef
            }
            "vel.clone" if obj_field(o, "__html").is_none() && arg(0).truthy() => clone_vel(this),
            "vel.clone" if obj_field(o, "__html").is_none() && obj_field(o, "__tag").is_some() => {
                let c = clone_vel(this);
                if let Value::Obj(x) = &c {
                    x.borrow_mut().retain(|(k, _)| k != "__kids");
                }
                c
            }
            "vel.clone" => {
                let mut binds = Vec::new();
                let h = self.obj_html(this, &mut binds, doc);
                let h = if arg(0).truthy() {
                    h
                } else {
                    let tag = obj_field(o, "__tag").map(|v| v.to_string()).unwrap_or_default();
                    format!("{}</{}>", h.find('>').map(|k| &h[..=k]).unwrap_or(""), tag)
                };
                let h = strip_zv(&h);
                Value::Obj(Rc::new(RefCell::new(alloc::vec![
                    (String::from("__tag"), obj_field(o, "__tag").unwrap_or(Value::str("div"))),
                    (String::from("__html"), Value::str(&h)),
                ])))
            }
            "vel.contains" => {
                let r = arg(0);
                if same_node(this, &r) {
                    return Ok(Value::Bool(true));
                }
                let mut found = false;
                for k in Self::vel_kids(o).borrow().clone() {
                    if same_node(&k, &r) || matches!(&k, Value::Obj(_)) && self.vel_native("vel.contains", &k, a, doc)?.truthy() {
                        found = true;
                        break;
                    }
                }
                Value::Bool(found)
            }
            "vel.hasKids" => Value::Bool(!Self::vel_kids(o).borrow().is_empty() || !obj_field(o, "textContent").map(|v| v.to_string()).unwrap_or_default().is_empty() || !obj_field(o, "innerHTML").map(|v| v.to_string()).unwrap_or_default().is_empty()),
            "vel.query" | "vel.queryAll" => {
                // bolalar orasida oddiy tanlagiç (teg, .klass, #id)
                let sel = arg(0).to_string();
                let mut out = Vec::new();
                self.vel_find(this, &sel, &mut out, name == "vel.query");
                if name == "vel.query" {
                    out.into_iter().next().unwrap_or(Value::Null)
                } else {
                    Value::Arr(Rc::new(RefCell::new(out)))
                }
            }
            "vel.insAdjHTML" => {
                let h = arg(1).to_string();
                let cur = obj_field(o, "innerHTML").map(|v| v.to_string()).unwrap_or_default();
                let pos = arg(0).to_string().to_ascii_lowercase();
                if pos == "afterbegin" {
                    set_field("innerHTML", Value::str(&format!("{}{}", h, cur)));
                } else if pos == "beforeend" {
                    set_field("innerHTML", Value::str(&format!("{}{}", cur, h)));
                }
                Value::Undef
            }
            _ => Value::Undef,
        })
    }

    fn vel_find(&mut self, node: &Value, sel: &str, out: &mut Vec<Value>, one: bool) {
        let Value::Obj(o) = node else { return };
        for k in Self::vel_kids(o).borrow().clone() {
            if one && !out.is_empty() {
                return;
            }
            if let Value::Obj(x) = &k {
                if x.borrow().first().is_some_and(|(n, _)| n == "__tag") {
                    let tag = obj_field(x, "__tag").map(|v| v.to_string()).unwrap_or_default();
                    let id = obj_field(x, "id").map(|v| v.to_string()).unwrap_or_default();
                    let cls = obj_field(x, "className").map(|v| v.to_string()).unwrap_or_default();
                    let ok = sel.split(',').any(|s| {
                        let s = s.trim();
                        if let Some(i) = s.strip_prefix('#') {
                            id == i
                        } else if let Some(c) = s.strip_prefix('.') {
                            cls.split_whitespace().any(|x| x == c)
                        } else if let Some((t, c)) = s.split_once('.') {
                            tag == t && cls.split_whitespace().any(|x| x == c)
                        } else {
                            s == "*" || tag == s.to_ascii_lowercase()
                        }
                    });
                    if ok {
                        out.push(k.clone());
                    }
                    self.vel_find(&k, sel, out, one);
                }
            }
        }
    }

    /// Yaratilgan element obyektini HTML ga aylantiriş. `binds` — (belgi, obyekt) va köçiriladigan hujjat elementlari.
    fn obj_html(&mut self, v: &Value, binds: &mut Vec<(usize, Value)>, doc: &mut Doc) -> String {
        match v {
            Value::Elem(i) => {
                // hujjat elementi — köçiriladi: joyida vaqtinça belgi, keyin attach
                binds.push((usize::MAX - *i, Value::Elem(*i)));
                format!("<span data-zvm=\"{}\"></span>", i)
            }
            Value::Obj(o) => {
                if let Some(i) = vel_bound(o) {
                    return self.obj_html(&Value::Elem(i), binds, doc);
                }
                let first = o.borrow().first().map(|(k, _)| k.clone()).unwrap_or_default();
                let kids_html = |me: &mut Self, binds: &mut Vec<(usize, Value)>, doc: &mut Doc| {
                    let mut h = String::new();
                    if let Some(Value::Arr(k)) = obj_field(o, "__kids") {
                        for x in k.borrow().clone() {
                            h.push_str(&me.obj_html(&x, binds, doc));
                        }
                    }
                    h
                };
                match first.as_str() {
                    "__text" => crate::html::esc_text(&obj_field(o, "__text").map(|v| v.to_string()).unwrap_or_default()),
                    "__frag" => kids_html(self, binds, doc),
                    "__tag" => {
                        let mark = binds.len();
                        binds.push((mark, v.clone()));
                        let kh = kids_html(self, binds, doc);
                        if let Some(h) = obj_field(o, "__html") {
                            // cloneNode natijasi
                            let h = h.to_string();
                            let h = match h.find(['>', ' ']) {
                                Some(p) if p > 0 => format!("{} data-zv=\"{}\"{}", &h[..p], mark, &h[p..]),
                                _ => h,
                            };
                            return match h.rfind("</") {
                                Some(p) => format!("{}{}{}", &h[..p], kh, &h[p..]),
                                None => h + &kh,
                            };
                        }
                        let tag = obj_field(o, "__tag").map(|v| v.to_string()).unwrap_or_else(|| String::from("div"));
                        let tag = if tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !tag.is_empty() { tag } else { String::from("div") };
                        let g = |k: &str| obj_field(o, k).map(|v| v.to_string()).unwrap_or_default();
                        let mut h = format!("<{}", tag);
                        if !g("id").is_empty() {
                            h.push_str(&format!(" id=\"{}\"", crate::html::esc_attr(&g("id"))));
                        }
                        if !g("className").is_empty() {
                            h.push_str(&format!(" class=\"{}\"", crate::html::esc_attr(&g("className"))));
                        }
                        if let Some(Value::Obj(at)) = obj_field(o, "__attrs") {
                            for (k, v) in at.borrow().iter() {
                                h.push_str(&format!(" {}=\"{}\"", k, crate::html::esc_attr(&v.to_string())));
                            }
                        }
                        for (k, attr) in [("title", "title"), ("src", "src"), ("href", "href"), ("type", "type"), ("value", "value"), ("placeholder", "placeholder"), ("alt", "alt"), ("name", "name"), ("htmlFor", "for")] {
                            if !g(k).is_empty() {
                                h.push_str(&format!(" {}=\"{}\"", attr, crate::html::esc_attr(&g(k))));
                            }
                        }
                        if matches!(obj_field(o, "hidden"), Some(Value::Bool(true))) {
                            h.push_str(" hidden");
                        }
                        if matches!(obj_field(o, "checked"), Some(Value::Bool(true))) {
                            h.push_str(" checked");
                        }
                        if let Some(Value::Obj(st)) = obj_field(o, "style") {
                            let mut css = String::new();
                            for (k, v) in st.borrow().iter() {
                                if k == "cssText" {
                                    css.push_str(&v.to_string());
                                    css.push(';');
                                } else if !hidden(k) {
                                    css.push_str(&format!("{}:{};", kebab(k), v.to_string()));
                                }
                            }
                            if !css.is_empty() {
                                h.push_str(&format!(" style=\"{}\"", crate::html::esc_attr(&css)));
                            }
                        }
                        if let Some(Value::Obj(ds)) = obj_field(o, "dataset") {
                            for (k, v) in ds.borrow().iter().filter(|(k, _)| !k.starts_with('\u{0}')) {
                                h.push_str(&format!(" data-{}=\"{}\"", kebab(k), crate::html::esc_attr(&v.to_string())));
                            }
                        }
                        h.push_str(&format!(" data-zv=\"{}\">", mark));
                        if crate::html::is_void(&tag) {
                            return h;
                        }
                        let inner = g("innerHTML");
                        if !inner.is_empty() {
                            h.push_str(&inner);
                        } else {
                            let t = if g("textContent").is_empty() { g("innerText") } else { g("textContent") };
                            h.push_str(&crate::html::esc_text(&t));
                        }
                        h.push_str(&kh);
                        h.push_str(&format!("</{}>", tag));
                        h
                    }
                    _ => crate::html::esc_text(&v.to_string()),
                }
            }
            Value::Undef | Value::Null => String::new(),
            v => crate::html::esc_text(&v.to_string()),
        }
    }

    /// Tugunni hujjat elementi `parent` ga (before oldidan) qöşiş.
    fn dom_insert(&mut self, parent: usize, before: Option<usize>, node: &Value, doc: &mut Doc) -> Result<(), Ctl> {
        if let Some(i) = as_el(node) {
            if !doc.attach(i, parent, before) {
                return Err(Ctl::Throw(Value::str("HierarchyRequestError: tugunni bu yerga qöşib bölmaydi")));
            }
            self.mutated("childList", parent, &[Value::Elem(i)], &[], None, None, doc);
            if !self.expando.is_empty() && doc.connected(i) {
                let ks: Vec<usize> = self.expando.keys().copied().filter(|&k| k == i || doc.within(k as u16, i as u16)).collect();
                for k in ks {
                    self.ce_callback(k, "connectedCallback", Vec::new(), doc);
                }
            }
            return Ok(());
        }
        self.mutated("childList", parent, &[node.clone()], &[], None, None, doc);
        let mut binds = Vec::new();
        let html = self.obj_html(node, &mut binds, doc);
        if html.is_empty() {
            return Ok(());
        }
        let range = doc.insert_html(parent, before, &html);
        // yaratilgan obyektlarni yangi elementlarga bog'laş
        let mut moves: Vec<(usize, usize)> = Vec::new(); // (köçiriladigan, belgi elementi)
        let mut ce_new: Vec<usize> = Vec::new();
        for k in range {
            let Some(e) = doc.elems.get_mut(k) else { continue };
            if let Some(p) = e.attrs.iter().position(|(n, _)| n == "data-zv") {
                let mark: usize = e.attrs[p].1.parse().unwrap_or(usize::MAX);
                e.attrs.remove(p);
                if let Some((_, Value::Obj(o))) = binds.iter().find(|(m, _)| *m == mark) {
                    let o = o.clone();
                    let is_ce = own(&o, "\u{0}ce").is_some();
                    // xossalar endi hujjat elementida yaşaydi (custom element nusxasida — sinf maydonlari qoladi)
                    if is_ce {
                        o.borrow_mut().retain(|(n, _)| !is_dom_key(n) && !matches!(n.as_str(), "__kids" | "__attrs"));
                    } else {
                        o.borrow_mut().retain(|(n, _)| matches!(n.as_str(), "__tag" | "__ls" | "onclick" | "onsubmit" | "oninput" | "onchange" | "onkeydown" | "onkeyup"));
                    }
                    o.borrow_mut().push((String::from("__el"), Value::Num(k as f64)));
                    if is_ce {
                        self.expando.insert(k, Value::Obj(o.clone()));
                        ce_new.push(k);
                    }
                    let ls = obj_field(&o, "__ls");
                    if let Some(Value::Arr(ls)) = ls {
                        for item in ls.borrow().iter() {
                            if let Value::Arr(t) = item {
                                let t = t.borrow().clone();
                                self.add_listener(k, &t.first().map(|v| v.to_string()).unwrap_or_default(), t.get(1).cloned().unwrap_or(Value::Undef), t.get(2).cloned().unwrap_or(Value::Undef));
                            }
                        }
                    }
                    for ev in ["onclick", "onsubmit", "oninput", "onchange", "onkeydown", "onkeyup"] {
                        if let Some(f) = obj_field(&o, ev) {
                            self.add_listener(k, &ev[2..], f, Value::Undef);
                        }
                    }
                }
            } else if let Some(p) = e.attrs.iter().position(|(n, _)| n == "data-zvm") {
                let src: usize = e.attrs[p].1.parse().unwrap_or(usize::MAX);
                moves.push((src, k));
            }
        }
        for (src, mark) in moves {
            let par = doc.elems.get(mark).map(|e| e.parent as usize).unwrap_or(parent);
            doc.attach(src, par, Some(mark));
            doc.detach(mark);
        }
        for k in ce_new {
            let Some(Value::Obj(o)) = self.expando.get(&k).cloned() else { continue };
            let cls = own(&o, "\u{0}cls");
            if let Some(cls) = cls {
                o.borrow_mut().retain(|(n, _)| n != "\u{0}cls");
                self.ce_construct(k, &cls, &Value::Obj(o.clone()), doc);
            }
            if doc.connected(k) {
                self.ce_callback(k, "connectedCallback", Vec::new(), doc);
            }
        }
        Ok(())
    }

    /// Atributni özgartiriş + MutationObserver yozuvi.
    fn set_attr_obs(&mut self, doc: &mut Doc, el: usize, name: &str, val: Option<&str>) {
        let ce = self.expando.contains_key(&el);
        let old = if self.mobs.is_empty() && !ce { None } else { doc.get_attr(el, name) };
        doc.set_attr(el, name, val);
        self.mutated("attributes", el, &[], &[], Some(&name.to_ascii_lowercase()), old.clone(), doc);
        if ce {
            self.ce_attr_changed(el, &name.to_ascii_lowercase(), old, val.map(String::from), doc);
        }
    }

    /// Elementni uziş + otasi uçun childList yozuvi.
    fn detach_obs(&mut self, doc: &mut Doc, el: usize) {
        let p = doc.elems.get(el).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
        let was = doc.connected(el);
        let ks: Vec<usize> = if was { self.expando.keys().copied().filter(|&k| k == el || doc.within(k as u16, el as u16)).collect() } else { Vec::new() };
        doc.detach(el);
        for k in ks {
            self.ce_callback(k, "disconnectedCallback", Vec::new(), doc);
        }
        if p != crate::html::NO_EL && p != crate::html::DETACHED {
            self.mutated("childList", p as usize, &[], &[Value::Elem(el)], None, None, doc);
        }
    }

    /// Hodisa tinglovçisi (element, tur, funksiya, parametrlar).
    fn add_listener(&mut self, i: usize, ty: &str, f: Value, opts: Value) {
        if matches!(f, Value::Undef | Value::Null) {
            return;
        }
        let (capture, once) = match &opts {
            Value::Obj(o) => (own(o, "capture").is_some_and(|v| v.truthy()), own(o, "once").is_some_and(|v| v.truthy())),
            v => (v.truthy(), false),
        };
        // bir xil (nişon, tur, funksiya, capture) — takrorlanmaydi
        if self.listeners.iter().any(|l| l.tgt == i && l.ty == ty && l.capture == capture && !l.prop && same_fn(&l.f, &f)) {
            return;
        }
        if self.listeners.len() < 20_000 {
            self.listeners.push(Lsn { tgt: i, ty: String::from(ty), f, capture, once, prop: false });
        }
    }

    fn remove_listener(&mut self, i: usize, ty: &str, f: &Value, opts: &Value) {
        let capture = match opts {
            Value::Obj(o) => own(o, "capture").is_some_and(|v| v.truthy()),
            v => v.truthy(),
        };
        self.listeners.retain(|l| !(l.tgt == i && l.ty == ty && l.capture == capture && !l.prop && same_fn(&l.f, f)));
    }

    /// el.onclick = f (null — olib taşlaş)
    fn set_prop_handler(&mut self, i: usize, ty: &str, f: Value) {
        self.listeners.retain(|l| !(l.tgt == i && l.ty == ty && l.prop));
        if matches!(f, Value::Func(..) | Value::Native(..)) {
            self.listeners.push(Lsn { tgt: i, ty: String::from(ty), f, capture: false, once: false, prop: true });
        }
    }

    fn get_prop_handler(&self, i: usize, ty: &str) -> Value {
        self.listeners.iter().find(|l| l.tgt == i && l.ty == ty && l.prop).map(|l| l.f.clone()).unwrap_or(Value::Null)
    }

    /// Qiymatdan hodisa nişoni.
    fn tgt_of(v: &Value) -> Option<usize> {
        match v {
            Value::Host("document") | Value::Host("body") => Some(TGT_DOC),
            Value::Host("window") => Some(TGT_WIN),
            Value::Obj(o) => vel_bound(o).or_else(|| if o.borrow().first().is_some_and(|(k, _)| k == "\u{0}et") { Some(Rc::as_ptr(o) as *const u8 as usize) } else { None }),
            v => as_el(v),
        }
    }

    // ---------------- Custom elements, shadow DOM, template ----------------

    /// get + getter (get X()) qöllab.
    fn get_acc(&mut self, obj: &Value, key: &str, doc: &mut Doc) -> R {
        let v = self.get(obj, key, doc)?;
        if matches!(v, Value::Undef) {
            if let Some(g) = find_acc(obj, "\u{0}get:", key) {
                return self.call(&g, Vec::new(), obj.clone(), doc);
            }
        }
        Ok(v)
    }

    /// Aniqlangan teglarga ega yangi (hali yangilanmagan) elementlar → sinf nusxasi.
    fn ce_upgrade_all(&mut self, doc: &mut Doc) -> Result<(), Ctl> {
        let start = self.ce_scanned;
        self.ce_scanned = doc.elems.len();
        for k in start..doc.elems.len() {
            let tag = doc.elems[k].tag.clone();
            if !tag.contains('-') || !doc.connected(k) {
                continue;
            }
            if self.expando.get(&k).is_some_and(|x| matches!(x, Value::Obj(o) if own(o, "\u{0}ce").is_some())) {
                continue;
            }
            let Some((_, cls)) = self.ce_defs.iter().find(|(n, _)| *n == tag).cloned() else { continue };
            self.ce_upgrade(k, &cls, doc)?;
        }
        Ok(())
    }

    fn ce_upgrade(&mut self, k: usize, cls: &Value, doc: &mut Doc) -> Result<(), Ctl> {
        let proto = self.get(cls, "prototype", doc)?;
        let tag = doc.elems.get(k).map(|e| e.tag.clone()).unwrap_or_default();
        let o = Value::Obj(Rc::new(RefCell::new(alloc::vec![
            (String::from("__tag"), Value::str(&tag)),
            (String::from("\u{0}ce"), Value::Bool(true)),
            (String::from("__el"), Value::Num(k as f64)),
            (String::from(K_PROTO), proto),
        ])));
        // oldingi expando xossalari saqlanadi
        if let Some(Value::Obj(old)) = self.expando.get(&k).cloned() {
            if let Value::Obj(n) = &o {
                for (a, b) in old.borrow().iter() {
                    n.borrow_mut().push((a.clone(), b.clone()));
                }
            }
        }
        self.expando.insert(k, o.clone());
        self.ce_construct(k, cls, &o, doc);
        self.ce_callback(k, "connectedCallback", Vec::new(), doc);
        Ok(())
    }

    /// Konstruktor + boşlang'iç kuzatiladigan atributlar.
    fn ce_construct(&mut self, k: usize, cls: &Value, o: &Value, doc: &mut Doc) {
        if let Err(Ctl::Throw(v)) = self.construct(cls, Vec::new(), o, doc) {
            self.errors += 1;
            self.log.push(format!("Xato: <{}>: {}", doc.elems.get(k).map(|e| e.tag.clone()).unwrap_or_default(), v.to_string()));
        }
        let observed = self.get_acc(cls, "observedAttributes", doc).unwrap_or(Value::Undef);
        if let Value::Arr(names) = observed {
            for n in names.borrow().clone() {
                let n = n.to_string().to_ascii_lowercase();
                if let Some(v) = doc.get_attr(k, &n) {
                    self.ce_callback(k, "attributeChangedCallback", alloc::vec![Value::str(&n), Value::Null, Value::str(&v)], doc);
                }
            }
        }
    }

    /// Custom element hayot sikli çaqiruvi (bölsa).
    fn ce_callback(&mut self, k: usize, name: &str, args: Vec<Value>, doc: &mut Doc) {
        let Some(inst) = self.expando.get(&k).cloned() else { return };
        if !matches!(&inst, Value::Obj(o) if own(o, "\u{0}ce").is_some()) {
            return;
        }
        self.no_redirect = true;
        let f = self.get(&inst, name, doc).unwrap_or(Value::Undef);
        self.no_redirect = false;
        if matches!(f, Value::Func(..) | Value::Native(..)) {
            if let Err(Ctl::Throw(v)) = self.call(&f, args, inst, doc) {
                self.errors += 1;
                self.log.push(format!("Xato: {}: {}", name, v.to_string()));
            }
        }
    }

    /// Atribut özgardi: attributeChangedCallback (observedAttributes da bölsa).
    fn ce_attr_changed(&mut self, k: usize, name: &str, old: Option<String>, new: Option<String>, doc: &mut Doc) {
        let tag = doc.elems.get(k).map(|e| e.tag.clone()).unwrap_or_default();
        let Some((_, cls)) = self.ce_defs.iter().find(|(n, _)| *n == tag).cloned() else { return };
        let observed = self.get_acc(&cls, "observedAttributes", doc).unwrap_or(Value::Undef);
        let Value::Arr(names) = observed else { return };
        if !names.borrow().iter().any(|n| n.to_string().eq_ignore_ascii_case(name)) {
            return;
        }
        let v = |x: Option<String>| x.map(|s| Value::str(&s)).unwrap_or(Value::Null);
        self.ce_callback(k, "attributeChangedCallback", alloc::vec![Value::str(name), v(old), v(new)], doc);
    }

    fn vel_or_clone(&mut self, v: &Value, doc: &mut Doc) -> Value {
        match as_el(v) {
            Some(i) => html_to_vel(&doc.html_of(i, true)).into_iter().next().unwrap_or(Value::Null),
            None => v.clone(),
        }
    }

    /// shadowRoot.innerHTML = … — uslublar xostga cheklanadi, <slot> lar yorug' DOM bilan to'ldiriladi.
    fn shadow_set(&mut self, h: usize, html: &str, doc: &mut Doc) -> Result<(), Ctl> {
        let tag = doc.elems.get(h).map(|e| e.tag.clone()).unwrap_or_default();
        let Some(Value::Obj(sr)) = self.shadows.get(&h).cloned() else { return Ok(()) };
        let had = own(&sr, "\u{0}html").is_some();
        {
            let mut b = sr.borrow_mut();
            b.retain(|(k, _)| k != "\u{0}html");
            b.push((String::from("\u{0}html"), Value::str(html)));
        }
        let mut rest = String::new();
        let mut css = String::new();
        let mut src = html;
        while let Some(a) = src.find("<style") {
            rest.push_str(&src[..a]);
            let after = &src[a..];
            let body_start = after.find('>').map(|x| x + 1).unwrap_or(after.len());
            let end = after.find("</style>").unwrap_or(after.len());
            css.push_str(&after[body_start.min(end)..end]);
            css.push('\n');
            src = after.get(end + 8..).unwrap_or("");
        }
        rest.push_str(src);
        if !css.trim().is_empty() {
            let scoped = scope_css(&css, &tag);
            if !self.shadow_css.contains(&scoped) {
                self.shadow_css.push(scoped.clone());
                doc.rules.extend(crate::css::parse_sheet(&scoped));
            }
        }
        let light: Vec<(String, String)> = match own(&sr, "\u{0}light") {
            Some(Value::Arr(a)) => a
                .borrow()
                .iter()
                .filter_map(|x| if let Value::Arr(p) = x { let p = p.borrow(); Some((p.first()?.to_string(), p.get(1)?.to_string())) } else { None })
                .collect(),
            _ => Vec::new(),
        };
        let ltext = own(&sr, "\u{0}ltext").map(|v| v.to_string()).unwrap_or_default();
        let composed = fill_slots(&rest, &light, &ltext);
        // satr içidagi (inline) maxsus element xosti öz blokiga ega bölsin — aks holda uning
        // tarkibini almaştiriş qöşni elementlar bilan umumiy qatorni ham tozalab yuboradi
        if tag.contains('-') && own(&sr, "\u{0}blk").is_none() {
            sr.borrow_mut().push((String::from("\u{0}blk"), Value::Bool(true)));
            doc.set_style(h, "display", "block");
        }
        if had {
            // oldingi shadow tarkibi (xost matni allaqaçon almaştirilgan) — bolalarni uzamiz
            for k in doc.kids(h) {
                doc.detach(k);
            }
        }
        let has_text = doc.blocks.iter().any(|b| !b.hidden && doc.within(b.el, h as u16) && b.spans.iter().any(|sp| !sp.text.trim().is_empty()));
        if has_text {
            doc.set_content(h, &composed, true);
        } else {
            for k in doc.kids(h) {
                doc.detach(k);
            }
            doc.insert_html(h, None, &composed);
        }
        self.mutated("childList", h, &[], &[], None, None, doc);
        Ok(())
    }

    // ---------------- Web API: XHR, WebSocket, kuzatuvçilar ----------------

    /// Obyekt hodisasi: onX xossasi va addEventListener tinglovçilari.
    fn xhr_event(&mut self, obj: &Value, ty: &str, doc: &mut Doc) -> Result<(), Ctl> {
        self.obj_event(obj, ty, Vec::new(), doc)
    }

    fn obj_event(&mut self, obj: &Value, ty: &str, extra: Vec<(String, Value)>, doc: &mut Doc) -> Result<(), Ctl> {
        let Value::Obj(o) = obj else { return Ok(()) };
        let mut props = alloc::vec![(String::from("type"), Value::str(ty)), (String::from("bubbles"), Value::Bool(false)), (String::from("cancelable"), Value::Bool(false))];
        props.extend(extra);
        let ev = new_event(props, self.now);
        if let Value::Obj(eo) = &ev {
            eo.borrow_mut().push((String::from("target"), obj.clone()));
            eo.borrow_mut().push((String::from("currentTarget"), obj.clone()));
        }
        if let Some(f) = own(o, &format!("on{}", ty)) {
            if matches!(f, Value::Func(..) | Value::Native(..)) {
                if let Err(Ctl::Throw(v)) = self.call(&f, alloc::vec![ev.clone()], obj.clone(), doc) {
                    self.errors += 1;
                    self.log.push(format!("Xato: {}", v.to_string()));
                }
            }
        }
        let t = Rc::as_ptr(o) as *const u8 as usize;
        self.run_listeners(t, obj, ty, None, &ev, doc)?;
        Ok(())
    }

    /// GUI taymeri: WebSocket ulanişlari (ulaniş, yuboriş, qabul, yopiş). true — nimadir böldi.
    pub fn net_poll(&mut self, doc: &mut Doc, now: u64) -> bool {
        if self.ws.is_empty() {
            return false;
        }
        self.now = now;
        self.steps = 0;
        let mut any = false;
        for k in 0..self.ws.len() {
            let obj = self.ws[k].obj.clone();
            match self.ws[k].state {
                0 => {
                    any = true;
                    let r = crate::net::ws::connect(&self.ws[k].url, &self.ws[k].protocols);
                    match r {
                        Ok(c) => {
                            let proto = c.protocol.clone();
                            self.ws[k].conn = Some(c);
                            self.ws[k].state = 1;
                            let _ = self.put(&obj, "readyState", Value::Num(1.0), doc);
                            let _ = self.put(&obj, "protocol", Value::str(&proto), doc);
                            let _ = self.obj_event(&obj, "open", Vec::new(), doc);
                        }
                        Err(e) => {
                            self.log.push(format!("WebSocket: {}: {}", self.ws[k].url, e));
                            self.ws[k].state = 3;
                            let _ = self.put(&obj, "readyState", Value::Num(3.0), doc);
                            let _ = self.obj_event(&obj, "error", Vec::new(), doc);
                            let _ = self.obj_event(&obj, "close", alloc::vec![(String::from("code"), Value::Num(1006.0)), (String::from("reason"), Value::str("")), (String::from("wasClean"), Value::Bool(false))], doc);
                        }
                    }
                }
                1 | 2 => {
                    let out = core::mem::take(&mut self.ws[k].out);
                    let close_req = self.ws[k].close_req.take();
                    let mut msgs = Vec::new();
                    if let Some(c) = self.ws[k].conn.as_mut() {
                        for (text, d) in out {
                            if text {
                                c.send_text(&String::from_utf8_lossy(&d));
                            } else {
                                c.send_bin(&d);
                            }
                        }
                        if let Some((code, reason)) = &close_req {
                            c.close(*code, reason);
                            msgs.push(crate::net::ws::Msg::Close(*code, reason.clone()));
                        } else {
                            msgs = c.poll();
                        }
                    }
                    let bin_ab = obj_field_v(&obj, "binaryType").is_some_and(|v| v.to_string() == "arraybuffer");
                    for m in msgs {
                        any = true;
                        match m {
                            crate::net::ws::Msg::Text(t) => {
                                let _ = self.obj_event(&obj, "message", alloc::vec![(String::from("data"), Value::str(&t)), (String::from("origin"), Value::str(&self.ws[k].url))], doc);
                            }
                            crate::net::ws::Msg::Bin(d) => {
                                let data = if bin_ab { Value::Buf(Rc::new(RefCell::new(d))) } else { Value::Buf(Rc::new(RefCell::new(d))) };
                                let _ = self.obj_event(&obj, "message", alloc::vec![(String::from("data"), data)], doc);
                            }
                            crate::net::ws::Msg::Close(code, reason) => {
                                self.ws[k].state = 3;
                                self.ws[k].conn = None;
                                let _ = self.put(&obj, "readyState", Value::Num(3.0), doc);
                                let _ = self.obj_event(&obj, "close", alloc::vec![(String::from("code"), Value::Num(code as f64)), (String::from("reason"), Value::str(&reason)), (String::from("wasClean"), Value::Bool(code != 1006))], doc);
                                break;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if any {
            self.drain(doc);
        }
        any
    }

    /// DOM özgarişi — tegişli MutationObserver larga yozuv.
    fn mutated(&mut self, kind: &str, target: usize, added: &[Value], removed: &[Value], attr: Option<&str>, old: Option<String>, doc: &Doc) {
        if self.mobs.is_empty() {
            return;
        }
        for m in self.mobs.iter_mut() {
            let hit = m.targets.iter().find(|t| {
                (t.el == target || (t.subtree && doc.within(target as u16, t.el as u16)))
                    && match kind {
                        "childList" => t.child,
                        "attributes" => t.attrs && (t.filter.is_empty() || attr.is_some_and(|a| t.filter.iter().any(|f| f == a))),
                        _ => t.chars,
                    }
            });
            let Some(t) = hit else { continue };
            let keep_old = t.old;
            if m.records.len() > 1000 {
                continue;
            }
            let arr = |v: &[Value]| Value::Arr(Rc::new(RefCell::new(v.to_vec())));
            m.records.push(Value::Obj(Rc::new(RefCell::new(alloc::vec![
                (String::from("type"), Value::str(kind)),
                (String::from("target"), Value::Elem(target)),
                (String::from("addedNodes"), arr(added)),
                (String::from("removedNodes"), arr(removed)),
                (String::from("attributeName"), attr.map(Value::str).unwrap_or(Value::Null)),
                (String::from("oldValue"), if keep_old { old.as_deref().map(Value::str).unwrap_or(Value::Null) } else { Value::Null }),
                (String::from("previousSibling"), Value::Null),
                (String::from("nextSibling"), Value::Null),
            ]))));
        }
    }

    /// Yig'ilgan MutationObserver yozuvlarini yetkaziş (mikrovazifalardan keyin).
    fn deliver_mutations(&mut self, doc: &mut Doc) {
        for _ in 0..8 {
            let mut batch = Vec::new();
            for m in self.mobs.iter_mut() {
                if !m.records.is_empty() {
                    batch.push((m.cb.clone(), m.obj.clone(), core::mem::take(&mut m.records)));
                }
            }
            if batch.is_empty() {
                return;
            }
            for (cb, obj, recs) in batch {
                if let Err(Ctl::Throw(v)) = self.call(&cb, alloc::vec![Value::Arr(Rc::new(RefCell::new(recs))), obj.clone()], obj, doc) {
                    self.errors += 1;
                    self.log.push(format!("Xato: {}", v.to_string()));
                }
            }
        }
    }

    /// GUI kadridan keyin: ResizeObserver (ölçam özgarişi), IntersectionObserver (körinişga kiriş/çiqiş).
    pub fn geom_tick(&mut self, doc: &mut Doc, now: u64) -> bool {
        if self.gobs.iter().all(|g| g.targets.is_empty()) {
            return false;
        }
        self.now = now;
        self.steps = 0;
        let (vh, sc) = {
            let g = GEOM.lock();
            (g.vh, g.scroll)
        };
        let mut calls = Vec::new();
        for g in self.gobs.iter_mut() {
            let mut entries = Vec::new();
            for t in g.targets.iter_mut() {
                let r = if doc.connected(t.0) { el_rect(doc, t.0) } else { None };
                let (x, y, w, h) = r.unwrap_or((0.0, 0.0, 0.0, 0.0));
                if g.inter {
                    let top = sc - g.margin;
                    let bot = sc + vh + g.margin;
                    let vis = if r.is_some() { ((y + h).min(bot) - y.max(top)).max(0.0) } else { 0.0 };
                    let ratio = if h > 0.0 { (vis / h).min(1.0) } else if r.is_some() && y >= top && y <= bot { 1.0 } else { 0.0 };
                    let inter = r.is_some() && (vis > 0.0 || (h == 0.0 && ratio > 0.0));
                    let step = g.thresholds.iter().filter(|&&th| if th == 0.0 { inter } else { ratio >= th }).count() as f32;
                    if t.2 != step || t.1 < 0.0 {
                        t.1 = ratio;
                        t.2 = step;
                        entries.push(Value::Obj(Rc::new(RefCell::new(alloc::vec![
                            (String::from("target"), Value::Elem(t.0)),
                            (String::from("isIntersecting"), Value::Bool(inter)),
                            (String::from("intersectionRatio"), Value::Num(ratio as f64)),
                            (String::from("boundingClientRect"), rect_obj(x, y - sc, w, h)),
                            (String::from("intersectionRect"), rect_obj(x, y.max(sc) - sc, w, if inter { (y + h).min(sc + vh) - y.max(sc) } else { 0.0 })),
                            (String::from("rootBounds"), rect_obj(0.0, 0.0, 0.0, vh)),
                            (String::from("time"), Value::Num(now as f64)),
                        ]))));
                    }
                } else if t.1 != w || t.2 != h {
                    t.1 = w;
                    t.2 = h;
                    let size = Value::Arr(Rc::new(RefCell::new(alloc::vec![Value::Obj(Rc::new(RefCell::new(alloc::vec![
                        (String::from("inlineSize"), Value::Num(w as f64)),
                        (String::from("blockSize"), Value::Num(h as f64)),
                    ])))])));
                    entries.push(Value::Obj(Rc::new(RefCell::new(alloc::vec![
                        (String::from("target"), Value::Elem(t.0)),
                        (String::from("contentRect"), rect_obj(0.0, 0.0, w, h)),
                        (String::from("borderBoxSize"), size.clone()),
                        (String::from("contentBoxSize"), size),
                    ]))));
                }
            }
            if !entries.is_empty() {
                calls.push((g.cb.clone(), g.obj.clone(), entries));
            }
        }
        let any = !calls.is_empty();
        for (cb, obj, entries) in calls {
            if let Err(Ctl::Throw(v)) = self.call(&cb, alloc::vec![Value::Arr(Rc::new(RefCell::new(entries))), obj.clone()], obj, doc) {
                self.errors += 1;
                self.log.push(format!("Xato: {}", v.to_string()));
            }
        }
        if any {
            self.drain(doc);
        }
        any
    }

    // ---------------- Modullar ----------------

    /// Modul manzili: nisbiy yöl joriy modul (yoki sahifa) manziliga nisbatan.
    fn mod_url(&self, spec: &str) -> String {
        if spec.starts_with("data:") || spec.contains("://") {
            return String::from(spec);
        }
        let base = self.mod_stack.last().map(|m| m.0.clone()).unwrap_or_else(|| self.url.clone());
        crate::net::http::join(&base, spec)
    }

    /// Modulni yuklab bajarish (keşlanadi); natija — eksport obyekti (nomlar maydoni).
    fn load_module(&mut self, url: &str, doc: &mut Doc) -> R {
        if let Some((_, ex)) = self.modules.iter().find(|(u, _)| u == url) {
            return Ok(ex.clone());
        }
        let code = if let Some((_, c)) = self.mod_src.iter().find(|(u, _)| u == url) {
            c.clone()
        } else if let Some(rest) = url.strip_prefix("data:") {
            let (meta, data) = rest.split_once(',').unwrap_or((rest, ""));
            if meta.ends_with(";base64") {
                String::from_utf8_lossy(&crate::jsx::b64_decode(data).unwrap_or_default()).into_owned()
            } else {
                url_decode(data)
            }
        } else if let Some(h) = self.fetch_hook {
            match h("GET", url, None) {
                Ok((st, _, body)) if st < 400 => body,
                Ok((st, _, _)) => return Err(err(&format!("Modul yuklanmadi: {} (HTTP {})", url, st))),
                Err(e) => return Err(err(&format!("Modul yuklanmadi: {} ({})", url, e))),
            }
        } else {
            return Err(err(&format!("Modul topilmadi: {}", url)));
        };
        self.exec_module(&code, url, doc)
    }

    /// Modul matnini alohida muhitda bajarish.
    fn exec_module(&mut self, code: &str, url: &str, doc: &mut Doc) -> R {
        if self.mod_stack.len() > 32 {
            return Err(err("Modullar juda çuqur ichma-ich"));
        }
        let prog = lex(code).and_then(|t| Parser { t, i: 0 }.program()).map_err(|e| err(&format!("Modul {}: sintaksis xatosi: {}", url, e)))?;
        let ex = Value::Obj(Rc::new(RefCell::new(Vec::new())));
        // aylanma importlar uçun: bajarilişdan oldin keşga
        self.modules.push((String::from(url), ex.clone()));
        let env = new_env(Some(self.globals.clone()));
        self.mod_stack.push((String::from(url), ex.clone(), Vec::new()));
        let r = self.exec_block(&prog, &env, doc);
        let pend = self.mod_stack.pop().map(|m| m.2).unwrap_or_default();
        match r {
            Ok(_) | Err(Ctl::Ret(_)) => {}
            Err(e) => return Err(e),
        }
        for (local, name) in pend {
            let v = self.lookup(&env, &local).unwrap_or(Value::Undef);
            self.put(&ex, &name, v, doc)?;
        }
        // shu modulni tugallanmasdan import qilganlarni yangilaş (jonli bog'lanişlar ö'rniga)
        let fixes: Vec<(Env, String, String)> = {
            let mut out = Vec::new();
            self.mod_fix.retain(|(e, l, u, n)| {
                if u == url {
                    out.push((e.clone(), l.clone(), n.clone()));
                    false
                } else {
                    true
                }
            });
            out
        };
        for (e, local, name) in fixes {
            let v = if name == "*" { ex.clone() } else { self.get(&ex, &name, doc)? };
            if let Some(slot) = e.borrow_mut().vars.iter_mut().rev().find(|(k, _)| *k == local) {
                slot.1 = v;
            }
        }
        Ok(ex)
    }

    fn exec_import(&mut self, src: &str, names: &[(String, String)], env: &Env, doc: &mut Doc) -> Result<(), Ctl> {
        let url = self.mod_url(src);
        let ex = self.load_module(&url, doc)?;
        let pending = self.mod_stack.iter().any(|m| m.0 == url);
        for (imp, local) in names {
            let v = if imp == "*" { ex.clone() } else { self.get(&ex, imp, doc)? };
            env.borrow_mut().vars.push((local.clone(), v));
            if pending && imp != "*" {
                self.mod_fix.push((env.clone(), local.clone(), url.clone(), imp.clone()));
            }
        }
        Ok(())
    }

    fn exec_export_names(&mut self, names: &[(String, String)], from: Option<&str>, env: &Env, doc: &mut Doc) -> Result<(), Ctl> {
        let Some(ex) = self.mod_stack.last().map(|m| m.1.clone()) else { return Ok(()) };
        match from {
            Some(src) => {
                let url = self.mod_url(src);
                let other = self.load_module(&url, doc)?;
                for (a, b) in names {
                    if a == "*" {
                        if b.is_empty() {
                            if let Value::Obj(o) = &other {
                                let items: Vec<(String, Value)> = o.borrow().iter().filter(|(k, _)| k != "default" && !hidden(k)).cloned().collect();
                                for (k, v) in items {
                                    self.put(&ex, &k, v, doc)?;
                                }
                            }
                        } else {
                            self.put(&ex, b, other.clone(), doc)?;
                        }
                    } else {
                        let v = self.get(&other, a, doc)?;
                        self.put(&ex, b, v, doc)?;
                    }
                }
            }
            None => {
                let _ = env;
                if let Some(m) = self.mod_stack.last_mut() {
                    m.2.extend(names.iter().cloned());
                }
            }
        }
        Ok(())
    }

    /// <script type="module"> ni bajarish (manzil — sahifa manzili yoki src).
    pub fn run_module(&mut self, code: &str, url: &str, doc: &mut Doc, now: u64) -> Result<(), String> {
        self.steps = 0;
        self.now = now;
        let r = self.exec_module(code, url, doc);
        self.drain(doc);
        match r {
            Ok(_) => Ok(()),
            Err(Ctl::Throw(v)) => {
                self.errors += 1;
                let m = format!("Xato: {}", v.to_string());
                self.log.push(m.clone());
                Err(m)
            }
            Err(_) => Ok(()),
        }
    }

    // ---------------- Generatorlar va iteratorlar ----------------

    /// Generatorni davom ettiriş: mode 0 — next(v), 1 — throw(v), 2 — return(v).
    /// Natija: (qiymat, tugadimi).
    fn gen_resume(&mut self, g: &Rc<GenSt>, mode: u8, val: Value, doc: &mut Doc) -> Result<(Value, bool), Ctl> {
        if g.running.get() {
            return Err(err("Generator allaqaçon bajarilmoqda"));
        }
        if g.finished.get() {
            return match mode {
                1 => Err(Ctl::Throw(val)),
                2 => Ok((val, true)),
                _ => Ok((Value::Undef, true)),
            };
        }
        let me: *mut Engine = self;
        let dp: *mut Doc = doc;
        if g.co.get().is_null() {
            // hali boşlanmagan: return / throw — darhol tugaydi
            if mode != 0 {
                g.finished.set(true);
                return if mode == 1 { Err(Ctl::Throw(val)) } else { Ok((val, true)) };
            }
            let gp: *const GenSt = &**g;
            let co = crate::coro::Coro::new(alloc::boxed::Box::new(move || unsafe {
                let g = &*gp;
                let eng = &mut *g.eng.get();
                let doc = &mut *g.doc.get();
                let r = eng.exec_block(&g.def.body, &g.env, doc);
                *g.out.borrow_mut() = match r {
                    Ok(_) => GenOut::Ret(Value::Undef),
                    Err(Ctl::Ret(v)) => GenOut::Ret(v),
                    Err(Ctl::Throw(x)) => GenOut::Throw(x),
                    Err(_) => GenOut::Ret(Value::Undef),
                };
            }))
            .ok_or_else(|| err("Generator: xotira yetmadi"))?;
            let mut co = co;
            g.co.set(&mut *co);
            *g.own.borrow_mut() = Some(co);
            g.eng.set(me);
            g.doc.set(dp);
        } else if g.eng.get() != me || g.doc.get() != dp {
            // to'xtagan generator kadrlari eski muhit manzillariga bog'langan
            g.finished.set(true);
            return Err(err("Generator boşqa muhitda davom ettirilmaydi"));
        }
        g.mode.set(mode);
        *g.sent.borrow_mut() = val;
        g.running.set(true);
        self.gens.push(g.clone());
        unsafe { (*g.co.get()).resume() };
        self.gens.pop();
        g.running.set(false);
        let out = core::mem::replace(&mut *g.out.borrow_mut(), GenOut::None);
        match out {
            GenOut::Yield(v) => Ok((v, false)),
            GenOut::Ret(v) => {
                g.finished.set(true);
                *g.own.borrow_mut() = None;
                g.co.set(core::ptr::null_mut());
                Ok((v, true))
            }
            GenOut::Throw(x) => {
                g.finished.set(true);
                *g.own.borrow_mut() = None;
                g.co.set(core::ptr::null_mut());
                Err(Ctl::Throw(x))
            }
            GenOut::None => {
                g.finished.set(true);
                Ok((Value::Undef, true))
            }
        }
    }

    /// Generator içida to'xtaş: qiymatni çaqiruvçiga berib, keyingi next() ni kutiş.
    fn gen_suspend(&mut self, v: Value) -> R {
        let Some(g) = self.gens.last().cloned() else { return Err(err("yield faqat generator içida")) };
        *g.out.borrow_mut() = GenOut::Yield(v);
        let co = g.co.get();
        unsafe { (*co).suspend() };
        let sent = core::mem::replace(&mut *g.sent.borrow_mut(), Value::Undef);
        match g.mode.get() {
            0 => Ok(sent),
            1 => Err(Ctl::Throw(sent)),
            _ => Err(Ctl::Ret(sent)),
        }
    }

    #[inline(never)]
    fn eval_yield(&mut self, v: Option<&Expr>, deleg: bool, env: &Env, doc: &mut Doc) -> R {
        let val = match v {
            Some(e) => self.eval(e, env, doc)?,
            None => Value::Undef,
        };
        let is_async = self.gens.last().map(|g| g.is_async).unwrap_or(false);
        if !deleg {
            let val = if is_async { self.await_val(val, doc)? } else { val };
            return self.gen_suspend(val);
        }
        // yield* — ichki iteratorni oxirigaça uzatiş
        let it = self.get_iter(&val, doc)?;
        let mut sent = Value::Undef;
        loop {
            let r = self.iter_step(&it, sent, doc)?;
            match r {
                None => return Ok(self.last_ret.take().unwrap_or(Value::Undef)),
                Some(x) => {
                    sent = self.gen_suspend(x)?;
                }
            }
        }
    }

    /// Iterator oliş: generator — özi; [Symbol.iterator]() bor obyekt — uning natijasi;
    /// massiv / satr / Map / Set — tayyor elementlar ustida iterator.
    fn get_iter(&mut self, v: &Value, doc: &mut Doc) -> R {
        if let Value::Gen(_) = v {
            return Ok(v.clone());
        }
        if let Value::Obj(_) = v {
            if coll_parts(v).is_none() {
                let f = self.get(v, SYM_ITER, doc)?;
                if !matches!(f, Value::Undef) {
                    return self.call(&f, Vec::new(), v.clone(), doc);
                }
                let f = self.get(v, SYM_AITER, doc)?;
                if !matches!(f, Value::Undef) {
                    return self.call(&f, Vec::new(), v.clone(), doc);
                }
                // allaqaçon iterator (next metodi bor)
                if !matches!(self.get(v, "next", doc)?, Value::Undef) {
                    return Ok(v.clone());
                }
            }
        }
        let items = self.iter_vals(v, doc)?.ok_or_else(|| err(&format!("{} — iteratsiya qilinmaydi", v.to_string())))?;
        let arr = Value::Arr(Rc::new(RefCell::new(items)));
        self.native("arr.iter", arr, Vec::new(), doc)
    }

    /// Iteratordan keyingi qiymat (None — tugadi; return qiymati last_ret da).
    fn iter_step(&mut self, it: &Value, sent: Value, doc: &mut Doc) -> Result<Option<Value>, Ctl> {
        if let Value::Gen(g) = it {
            if !g.is_async {
                let (v, done) = self.gen_resume(g, 0, sent, doc)?;
                if done {
                    self.last_ret = Some(v);
                    return Ok(None);
                }
                return Ok(Some(v));
            }
        }
        let f = self.get(it, "next", doc)?;
        let r = self.call(&f, alloc::vec![sent], it.clone(), doc)?;
        let r = self.await_val(r, doc)?;
        let done = self.get(&r, "done", doc)?.truthy();
        let v = self.get(&r, "value", doc)?;
        if done {
            self.last_ret = Some(v);
            return Ok(None);
        }
        Ok(Some(v))
    }

    /// Iteratorni erta yopiş (break / xato): return() bölsa çaqiriladi.
    fn iter_close(&mut self, it: &Value, doc: &mut Doc) {
        if let Value::Gen(g) = it {
            let _ = self.gen_resume(g, 2, Value::Undef, doc);
            return;
        }
        if let Ok(f) = self.get(it, "return", doc) {
            if !matches!(f, Value::Undef) {
                let _ = self.call(&f, Vec::new(), it.clone(), doc);
            }
        }
    }

    /// Iteratsiya qilinadigan qiymatning barça elementlari (spread, Array.from, destrukturlaş).
    fn iter_vals(&mut self, v: &Value, doc: &mut Doc) -> Result<Option<Vec<Value>>, Ctl> {
        match v {
            Value::Arr(a) => return Ok(Some(a.borrow().clone())),
            Value::TArr(t) if t.kind != TK_DV => return Ok(Some(t.vals())),
            Value::Str(s) => return Ok(Some(s.chars().map(|c| Value::str(&c.to_string())).collect())),
            Value::Obj(_) if coll_parts(v).is_some() => return Ok(iter_items(v)),
            Value::Gen(_) => {}
            Value::Obj(_) => {
                let f = self.get(v, SYM_ITER, doc)?;
                if matches!(f, Value::Undef) {
                    return Ok(None);
                }
            }
            _ => return Ok(None),
        }
        let it = self.get_iter(v, doc)?;
        let mut out = Vec::new();
        while let Some(x) = self.iter_step(&it, Value::Undef, doc)? {
            out.push(x);
            if out.len() > 1_000_000 {
                return Err(err("Iterator juda uzun (1 000 000 dan ortiq)"));
            }
        }
        Ok(Some(out))
    }

    // --- exec yordamçilari: sikllar va try alohida, `exec` ramkasi kiçik qolsin (rekursiya).
    #[inline(never)]
    fn exec_for(&mut self, init: Option<&Stmt>, cond: Option<&Expr>, upd: Option<&Expr>, body: &Stmt, env: &Env, doc: &mut Doc) -> Result<(), Ctl> {
            let my = self.label.take();
            let fe = new_env(Some(env.clone()));
            if let Some(i) = init {
                self.exec(i, &fe, doc)?;
            }
            loop {
                if let Some(c) = cond {
                    if !self.eval(c, &fe, doc)?.truthy() {
                        break;
                    }
                }
                // har aylanişda yangi muhit (yopilmalar uçun let semantikasi)
                let it = new_env(Some(fe.clone()));
                let r = self.exec(body, &it, doc);
                if loop_ctl(r, &my)? {
                    break;
                }
                if let Some(u) = upd {
                    self.eval(u, &fe, doc)?;
                }
            }
        Ok(())
    }

    #[inline(never)]
    fn exec_for_of(&mut self, n: &Expr, it: &Expr, body: &Stmt, of: bool, env: &Env, doc: &mut Doc) -> Result<(), Ctl> {
            let my = self.label.take();
            let coll = self.eval(it, env, doc)?;
            let lazy = of && (matches!(coll, Value::Gen(_)) || (matches!(coll, Value::Obj(_)) && coll_parts(&coll).is_none() && !matches!(self.get(&coll, SYM_ITER, doc)?, Value::Undef)));
            if lazy {
                let iter = self.get_iter(&coll, doc)?;
                loop {
                    let v = match self.iter_step(&iter, Value::Undef, doc)? {
                        Some(v) => v,
                        None => break,
                    };
                    let e2 = new_env(Some(env.clone()));
                    self.bind(n, v, &e2, doc, true)?;
                    let r = self.exec(body, &e2, doc);
                    match loop_ctl(r, &my) {
                        Ok(false) => {}
                        Ok(true) => {
                            self.iter_close(&iter, doc);
                            break;
                        }
                        Err(e) => {
                            self.iter_close(&iter, doc);
                            return Err(e);
                        }
                    }
                }
                return Ok(());
            }
            let items: Vec<Value> = match (&coll, of) {
                (Value::Obj(_), true) if coll_parts(&coll).is_some() => iter_items(&coll).unwrap_or_default(),
                (Value::Arr(a), true) => a.borrow().clone(),
                (Value::Arr(a), false) => (0..a.borrow().len()).map(|i| Value::str(&num_str(i as f64))).collect(),
                (Value::Str(s), true) => s.chars().map(|c| Value::str(&c.to_string())).collect(),
                (Value::Obj(o), false) => o.borrow().iter().filter(|(k, _)| !hidden(k)).map(|(k, _)| Value::str(k)).collect(),
                (Value::Obj(o), true) => o.borrow().iter().filter(|(k, _)| !hidden(k)).map(|(_, v)| v.clone()).collect(),
                _ => Vec::new(),
            };
            for v in items {
                let e2 = new_env(Some(env.clone()));
                self.bind(n, v, &e2, doc, true)?;
                let r = self.exec(body, &e2, doc);
                if loop_ctl(r, &my)? {
                    break;
                }
            }
        Ok(())
    }

    #[inline(never)]
    fn exec_for_await(&mut self, n: &Expr, it: &Expr, body: &Stmt, env: &Env, doc: &mut Doc) -> Result<(), Ctl> {
        let my = self.label.take();
        let coll = self.eval(it, env, doc)?;
        let iter = self.get_iter(&coll, doc)?;
        loop {
            // async generator next() — Promise; iter_step uni kutadi
            let v = match &iter {
                Value::Gen(g) if g.is_async => {
                    let (v, d) = self.gen_resume(g, 0, Value::Undef, doc)?;
                    if d {
                        break;
                    }
                    v
                }
                _ => match self.iter_step(&iter, Value::Undef, doc)? {
                    Some(v) => v,
                    None => break,
                },
            };
            let v = self.await_val(v, doc)?;
            let e2 = new_env(Some(env.clone()));
            self.bind(n, v, &e2, doc, true)?;
            let r = self.exec(body, &e2, doc);
            match loop_ctl(r, &my) {
                Ok(false) => {}
                Ok(true) => {
                    self.iter_close(&iter, doc);
                    break;
                }
                Err(e) => {
                    self.iter_close(&iter, doc);
                    return Err(e);
                }
            }
        }
        Ok(())
    }

    #[inline(never)]
    fn exec_switch(&mut self, d: &Expr, cases: &[(Option<Expr>, Vec<Stmt>)], env: &Env, doc: &mut Doc) -> Result<(), Ctl> {
        let v = self.eval(d, env, doc)?;
        let mut start = None;
        for (k, (t, _)) in cases.iter().enumerate() {
            if let Some(t) = t {
                if strict_eq(&v, &self.eval(t, env, doc)?) {
                    start = Some(k);
                    break;
                }
            }
        }
        let start = match start.or_else(|| cases.iter().position(|(t, _)| t.is_none())) {
            Some(k) => k,
            None => return Ok(()),
        };
        let e2 = new_env(Some(env.clone()));
        for (_, body) in &cases[start..] {
            match self.exec_block(body, &e2, doc) {
                Err(Ctl::Brk) => break,
                Err(e) => return Err(e),
                Ok(_) => {}
            }
        }
        Ok(())
    }

    /// Namunaga qiymatni bog'laş (destrukturlaş). decl — yangi özgaruvçi e'lon qilinadi.
    #[inline(never)]
    fn bind(&mut self, p: &Expr, v: Value, env: &Env, doc: &mut Doc, decl: bool) -> Result<(), Ctl> {
        match p {
            Expr::Id(n) => {
                if decl {
                    env.borrow_mut().vars.push((n.clone(), v));
                } else {
                    self.set_var(env, n, v);
                }
                Ok(())
            }
            Expr::Undef => Ok(()), // [, b] dagi teşik
            Expr::Assign("=", t, def) => {
                let v = if matches!(v, Value::Undef) { self.eval(def, env, doc)? } else { v };
                self.bind(t, v, env, doc, decl)
            }
            Expr::Arr(items) => {
                let list: Vec<Value> = match &v {
                    Value::Arr(a) => a.borrow().clone(),
                    Value::Str(s) => s.chars().map(|c| Value::str(&c.to_string())).collect(),
                    Value::Undef | Value::Null => return Err(err("Destrukturlaş: qiymat yöq (undefined)")),
                    o => self.iter_vals(o, doc)?.unwrap_or_default(),
                };
                for (k, item) in items.iter().enumerate() {
                    if let Expr::Spread(rest) = item {
                        let r = list.get(k..).map(|x| x.to_vec()).unwrap_or_default();
                        return self.bind(rest, Value::Arr(Rc::new(RefCell::new(r))), env, doc, decl);
                    }
                    self.bind(item, list.get(k).cloned().unwrap_or(Value::Undef), env, doc, decl)?;
                }
                Ok(())
            }
            Expr::Obj(props) => {
                if matches!(v, Value::Undef | Value::Null) {
                    return Err(err("Destrukturlaş: qiymat yöq (undefined)"));
                }
                let mut used: Vec<String> = Vec::new();
                for (k, pat) in props {
                    if k == OBJ_SPREAD {
                        let mut rest = Vec::new();
                        if let Value::Obj(o) = &v {
                            for (kk, vv) in o.borrow().iter() {
                                if !hidden(kk) && !used.iter().any(|u| u == kk) {
                                    rest.push((kk.clone(), vv.clone()));
                                }
                            }
                        }
                        self.bind(pat, Value::Obj(Rc::new(RefCell::new(rest))), env, doc, decl)?;
                        continue;
                    }
                    let (key, pat) = if k == OBJ_COMPUTED {
                        match pat {
                            Expr::Arr(kv) if kv.len() == 2 => (key_of(&self.eval(&kv[0], env, doc)?), &kv[1]),
                            _ => return Err(err("notöğri namuna")),
                        }
                    } else {
                        (k.clone(), pat)
                    };
                    let val = self.get(&v, &key, doc)?;
                    used.push(key);
                    self.bind(pat, val, env, doc, decl)?;
                }
                Ok(())
            }
            Expr::Mem(..) | Expr::Idx(..) if !decl => self.assign_to(p, v, env, doc),
            _ => Err(err("notöğri namuna")),
        }
    }

    #[inline(never)]
    fn exec_try(&mut self, body: &[Stmt], catch: Option<&(String, Vec<Stmt>)>, fin: &[Stmt], env: &Env, doc: &mut Doc) -> Result<(), Ctl> {
            let e2 = new_env(Some(env.clone()));
            let r = self.exec_block(body, &e2, doc);
            let r = match (r, catch) {
                (Err(Ctl::Throw(v)), Some((n, cb))) => {
                    let e3 = new_env(Some(env.clone()));
                    e3.borrow_mut().vars.push((n.clone(), v));
                    self.exec_block(cb, &e3, doc)
                }
                (r, _) => r,
            };
            if !fin.is_empty() {
                let e4 = new_env(Some(env.clone()));
                self.exec_block(fin, &e4, doc)?;
            }
            r?;
        Ok(())
    }

    fn call(&mut self, f: &Value, args: Vec<Value>, this: Value, doc: &mut Doc) -> R {
        self.step()?;
        if stack_left() < 10 * 1024 {
            return Err(err("Rekursiya juda çuqur (stek tugadi)"));
        }
        match f {
            Value::Func(def, cenv) => {
                let e = new_env(Some(cenv.clone()));
                if !def.arrow {
                    // strelkali funksiya this ni taşqi muhitdan oladi
                    let mut b = e.borrow_mut();
                    b.vars.push((String::from("this"), this));
                    b.vars.push((String::from("arguments"), Value::Arr(Rc::new(RefCell::new(args.clone())))));
                }
                for (k, p) in def.params.iter().enumerate() {
                    match p {
                        Expr::Id(n) => e.borrow_mut().vars.push((n.clone(), args.get(k).cloned().unwrap_or(Value::Undef))),
                        Expr::Spread(rest) => {
                            let r = args.get(k..).map(|x| x.to_vec()).unwrap_or_default();
                            self.bind(rest, Value::Arr(Rc::new(RefCell::new(r))), &e, doc, true)?;
                        }
                        p => self.bind(p, args.get(k).cloned().unwrap_or(Value::Undef), &e, doc, true)?,
                    }
                }
                if def.is_gen.get() {
                    return Ok(Value::Gen(Rc::new(GenSt {
                        co: core::cell::Cell::new(core::ptr::null_mut()),
                        own: RefCell::new(None),
                        def: def.clone(),
                        env: e,
                        eng: core::cell::Cell::new(core::ptr::null_mut()),
                        doc: core::cell::Cell::new(core::ptr::null_mut()),
                        mode: core::cell::Cell::new(0),
                        sent: RefCell::new(Value::Undef),
                        out: RefCell::new(GenOut::None),
                        finished: core::cell::Cell::new(false),
                        running: core::cell::Cell::new(false),
                        is_async: def.is_async.get(),
                    })));
                }
                let r = if let Some(x) = &def.expr {
                    self.eval(x, &e, doc)
                } else {
                    match self.exec_block(&def.body, &e, doc) {
                        Ok(_) => Ok(Value::Undef),
                        Err(Ctl::Ret(v)) => Ok(v),
                        Err(Ctl::Brk) | Err(Ctl::Cont) | Err(Ctl::BrkL(_)) | Err(Ctl::ContL(_)) => Ok(Value::Undef),
                        Err(e) => Err(e),
                    }
                };
                if def.is_async.get() {
                    // async funksiya doim Promise qaytaradi
                    let p = new_prom();
                    match r {
                        Ok(v) => self.resolve(&p, v),
                        Err(Ctl::Throw(x)) => self.settle(&p, false, x),
                        Err(e) => return Err(e),
                    }
                    return Ok(Value::Promise(p));
                }
                r
            }
            Value::Native(name, recv) => self.native(name, (**recv).clone(), args, doc),
            Value::Host(h) => {
                let a0 = args.first().cloned().unwrap_or(Value::Undef);
                Ok(match *h {
                    "String" => Value::str(&if args.is_empty() { String::new() } else { a0.to_string() }),
                    "Number" => Value::Num(if args.is_empty() { 0.0 } else { a0.num() }),
                    "Boolean" => Value::Bool(a0.truthy()),
                    "Array" => Value::Arr(Rc::new(RefCell::new(args))),
                    "Object" => Value::Obj(Rc::new(RefCell::new(Vec::new()))),
                    "Date" => Value::str(&date_str(self.now_unix_ms(), 0)),
                    "Symbol" => new_sym(&if args.is_empty() { String::new() } else { a0.to_string() }),
                    "BigInt" => match &a0 {
                        Value::Big(_) => a0.clone(),
                        Value::Num(n) => Value::Big(Rc::new(crate::bigint::Big::from_f64(*n).ok_or_else(|| err("RangeError: butun son emas"))?)),
                        Value::Bool(b) => Value::Big(Rc::new(crate::bigint::Big::from_i64(*b as i64))),
                        v => Value::Big(Rc::new(crate::bigint::Big::parse(&v.to_string()).ok_or_else(|| err("SyntaxError: BigInt ga aylanmaydi"))?)),
                    },
                    _ => return Err(err(&format!("{} — funksiya emas", h))),
                })
            }
            _ => Err(err(&format!("{} — funksiya emas", f.to_string()))),
        }
    }

    fn get(&mut self, obj: &Value, key: &str, doc: &mut Doc) -> R {
        let nat = |n: &'static str, v: &Value| Value::Native(n, Box::new(v.clone()));
        if let Some((t, h)) = proxy_parts(obj) {
            let trap = self.get(&h, "get", doc)?;
            if matches!(trap, Value::Undef) {
                return self.get(&t, key, doc);
            }
            return self.call(&trap, alloc::vec![t, key_val(key), obj.clone()], h, doc);
        }
        if let Value::Obj(o) = obj {
            if let Some(i) = vel_bound(o).filter(|_| !self.no_redirect) {
                // custom element nusxasi: avval sinf metodlari / öz xossalari
                if own(o, "\u{0}ce").is_some() && key != "__el" && !is_dom_key(key) {
                    self.no_redirect = true;
                    let r = self.get(obj, key, doc);
                    self.no_redirect = false;
                    let r = r?;
                    if !matches!(r, Value::Undef) {
                        return Ok(r);
                    }
                }
                return self.get(&Value::Elem(i), key, doc);
            }
            let sh = o.borrow().first().filter(|(k, _)| k == "\u{0}shadow").map(|(_, v)| v.num() as usize);
            if let Some(h) = sh {
                return Ok(match key {
                    "host" => Value::Elem(h),
                    "mode" => own(o, "mode").unwrap_or(Value::str("open")),
                    "nodeType" => Value::Num(11.0),
                    "nodeName" => Value::str("#document-fragment"),
                    "getElementById" => Value::Native("shadow.byId", Box::new(obj.clone())),
                    "appendChild" | "append" => Value::Native("shadow.append", Box::new(obj.clone())),
                    "innerHTML" => own(o, "\u{0}html").unwrap_or(Value::str("")),
                    "adoptedStyleSheets" => Value::Arr(Rc::new(RefCell::new(Vec::new()))),
                    "activeElement" => Value::Null,
                    _ => self.get(&Value::Elem(h), key, doc)?,
                });
            }
            let skip_vel = self.no_redirect && own(o, "\u{0}ce").is_some();
            if let Some(v) = if skip_vel { None } else { self.vel_get(obj, o, key, doc) } {
                return Ok(v);
            }
            let first = o.borrow().first().map(|(k, _)| k.clone());
            match (first.as_deref(), key) {
                (Some("\u{0}et"), "open" | "send" | "setRequestHeader" | "abort" | "getResponseHeader" | "getAllResponseHeaders" | "overrideMimeType") if own(o, "\u{0}xhr").is_some() => {
                    return Ok(nat(match key {
                        "open" => "xhr.open",
                        "send" => "xhr.send",
                        "abort" => "xhr.abort",
                        "getResponseHeader" => "xhr.header",
                        "getAllResponseHeaders" => "xhr.headers",
                        _ => "noop",
                    }, obj))
                }
                (Some("\u{0}et"), "send" | "close") if own(o, "\u{0}ws").is_some() => return Ok(nat(if key == "send" { "ws.send" } else { "ws.close" }, obj)),
                (Some("\u{0}obs"), "observe" | "unobserve" | "disconnect" | "takeRecords") => {
                    return Ok(nat(match key {
                        "observe" => "obs.observe",
                        "unobserve" => "obs.unobserve",
                        "disconnect" => "obs.disconnect",
                        _ => "obs.take",
                    }, obj))
                }
                (Some("\u{0}et"), "addEventListener") => return Ok(nat("et.listen", obj)),
                (Some("\u{0}et"), "removeEventListener") => return Ok(nat("et.unlisten", obj)),
                (Some("\u{0}et"), "dispatchEvent") => return Ok(nat("et.dispatch", obj)),
                (Some("\u{0}ev"), "preventDefault") => return Ok(nat("ev.prevent", obj)),
                (Some("\u{0}ev"), "stopPropagation") => return Ok(nat("ev.stop", obj)),
                (Some("\u{0}ev"), "stopImmediatePropagation") => return Ok(nat("ev.stopImm", obj)),
                (Some("\u{0}ev"), "composedPath") => return Ok(nat("ev.path", obj)),
                (Some("\u{0}ev"), "cancelBubble") => return Ok(Value::Bool(own(o, "\u{0}stop").is_some_and(|v| v.truthy()))),
                (Some("\u{0}ev"), "returnValue") => return Ok(Value::Bool(!own(o, "defaultPrevented").is_some_and(|v| v.truthy()))),
                _ => {}
            }
        }
        match (obj, key) {
            (Value::Gen(_), "next") => return Ok(nat("gen.next", obj)),
            (Value::Host("Reflect"), k) => {
                return Ok(match k {
                    "get" => nat("refl.get", obj),
                    "set" => nat("refl.set", obj),
                    "has" => nat("refl.has", obj),
                    "ownKeys" => nat("refl.ownKeys", obj),
                    "deleteProperty" => nat("refl.delete", obj),
                    "defineProperty" => nat("obj.defineProperty", obj),
                    "getPrototypeOf" => nat("obj.getPrototypeOf", obj),
                    "apply" => nat("refl.apply", obj),
                    _ => Value::Undef,
                })
            }
            (Value::Gen(_), "return") => return Ok(nat("gen.return", obj)),
            (Value::Gen(_), "throw") => return Ok(nat("gen.throw", obj)),
            (Value::Gen(_), SYM_ITER | SYM_AITER) => return Ok(nat("gen.self", obj)),
            (Value::Gen(_), "toString") => return Ok(nat("any.toString", obj)),
            (Value::Gen(_), _) => return Ok(Value::Undef),
            (Value::Sym(s), "description") => return Ok(Value::str(&s.1)),
            (Value::Sym(_), "toString") => return Ok(nat("any.toString", obj)),
            (Value::Sym(_), _) => return Ok(Value::Undef),
            (Value::Big(_), "toString" | "toLocaleString") => return Ok(nat("big.toString", obj)),
            (Value::Big(_), "valueOf") => return Ok(nat("gen.self", obj)),
            (Value::Big(_), _) => return Ok(Value::Undef),
            (Value::Host("BigInt"), "asIntN") => return Ok(nat("big.asIntN", obj)),
            (Value::Host("BigInt"), "asUintN") => return Ok(nat("big.asUintN", obj)),
            (Value::Host("Symbol"), "for") => return Ok(nat("sym.for", obj)),
            (Value::Host("Symbol"), "keyFor") => return Ok(nat("sym.keyFor", obj)),
            (Value::Host("Symbol"), k) => return Ok(Value::Sym(Rc::new((format!("\u{0}@{}", k), format!("Symbol.{}", k))))),
            (Value::Arr(_) | Value::Str(_) | Value::TArr(_), SYM_ITER) => return Ok(nat("arr.iter", obj)),
            (Value::TArr(t), k) => {
                if let Some(i) = parse_num(k).filter(|n| *n >= 0.0 && *n == (*n as usize) as f64) {
                    return Ok(t.get(i as usize));
                }
                let pair = |k: &str| Value::Arr(Rc::new(RefCell::new(alloc::vec![obj.clone(), Value::str(k)])));
                return Ok(match k {
                    "length" if t.kind != TK_DV => Value::Num(t.len as f64),
                    "byteLength" => Value::Num((t.len * if t.kind == TK_DV { 1 } else { ta_size(t.kind) }) as f64),
                    "byteOffset" => Value::Num(t.off as f64),
                    "buffer" => Value::Buf(t.buf.clone()),
                    "BYTES_PER_ELEMENT" => Value::Num(ta_size(t.kind) as f64),
                    k if t.kind == TK_DV && (k.starts_with("get") || k.starts_with("set")) => Value::Native("dv.m", Box::new(pair(k))),
                    "toString" => nat("any.toString", obj),
                    _ if t.kind == TK_DV => Value::Undef,
                    _ => Value::Native("ta.m", Box::new(pair(k))),
                });
            }
            (Value::Buf(b), "byteLength") => return Ok(Value::Num(b.borrow().len() as f64)),
            (Value::Buf(_), "slice") => return Ok(nat("buf.slice", obj)),
            (Value::Buf(_), _) => return Ok(Value::Undef),
            (Value::Host("Intl"), k) => {
                return Ok(match k {
                    "NumberFormat" | "DateTimeFormat" | "Collator" | "PluralRules" | "RelativeTimeFormat" | "ListFormat" => Value::Host(match k {
                        "NumberFormat" => "Intl.NumberFormat",
                        "DateTimeFormat" => "Intl.DateTimeFormat",
                        "Collator" => "Intl.Collator",
                        "PluralRules" => "Intl.PluralRules",
                        "RelativeTimeFormat" => "Intl.RelativeTimeFormat",
                        _ => "Intl.ListFormat",
                    }),
                    _ => Value::Undef,
                })
            }
            (Value::Host(h), "from") if ta_kind(h).is_some() => return Ok(Value::Native("ta.from", Box::new(obj.clone()))),
            (Value::Host(h), "BYTES_PER_ELEMENT") if ta_kind(h).is_some() => return Ok(Value::Num(ta_size(ta_kind(h).unwrap_or(0)) as f64)),
            _ => {}
        }
        Ok(match obj {
            Value::Obj(o) => {
                if let Some(v) = o.borrow().iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()) {
                    return Ok(v);
                }
                // prototip zanjiri (class)
                let mut cur = own(o, K_PROTO);
                for _ in 0..64 {
                    let Some(Value::Obj(p)) = cur else { break };
                    if let Some(v) = own(&p, key) {
                        return Ok(v);
                    }
                    cur = own(&p, K_PROTO);
                }
                if is_re(obj) {
                    return Ok(match key {
                        "test" => nat("re.test", obj),
                        "exec" => nat("re.exec", obj),
                        "toString" => nat("any.toString", obj),
                        _ => Value::Undef,
                    });
                }
                if let Some((is_map, k, _)) = coll_parts(obj) {
                    return Ok(match key {
                        "size" => Value::Num(k.borrow().len() as f64),
                        "get" if is_map => nat("map.get", obj),
                        "set" if is_map => nat("map.set", obj),
                        "add" if !is_map => nat("map.add", obj),
                        "has" => nat("map.has", obj),
                        "delete" => nat("map.delete", obj),
                        "clear" => nat("map.clear", obj),
                        "forEach" => nat("map.forEach", obj),
                        "keys" => nat("map.keys", obj),
                        "values" => nat("map.values", obj),
                        "entries" => nat("map.entries", obj),
                        _ => Value::Undef,
                    });
                }
                if o.borrow().iter().any(|(k, _)| k == "__cv") {
                    let m = cv_method(key);
                    if m != "noop" || key == "save" || key == "restore" {
                        return Ok(nat(m, obj));
                    }
                }
                match key {
                    "hasOwnProperty" => nat("obj.has", obj),
                    _ => Value::Undef,
                }
            }
            Value::Arr(a) => {
                if let Some(i) = parse_num(key).filter(|n| *n >= 0.0 && *n == (*n as usize) as f64) {
                    return Ok(a.borrow().get(i as usize).cloned().unwrap_or(Value::Undef));
                }
                match key {
                    "length" => Value::Num(a.borrow().len() as f64),
                    "push" => nat("arr.push", obj),
                    "pop" => nat("arr.pop", obj),
                    "shift" => nat("arr.shift", obj),
                    "unshift" => nat("arr.unshift", obj),
                    "join" => nat("arr.join", obj),
                    "indexOf" => nat("arr.indexOf", obj),
                    "includes" => nat("arr.includes", obj),
                    "slice" => nat("arr.slice", obj),
                    "splice" => nat("arr.splice", obj),
                    "map" => nat("arr.map", obj),
                    "filter" => nat("arr.filter", obj),
                    "forEach" => nat("arr.forEach", obj),
                    "reduce" => nat("arr.reduce", obj),
                    "find" => nat("arr.find", obj),
                    "findIndex" => nat("arr.findIndex", obj),
                    "some" => nat("arr.some", obj),
                    "every" => nat("arr.every", obj),
                    "reverse" => nat("arr.reverse", obj),
                    "sort" => nat("arr.sort", obj),
                    "concat" => nat("arr.concat", obj),
                    "toString" => nat("any.toString", obj),
                    _ => Value::Undef,
                }
            }
            Value::Str(s) => {
                if let Some(i) = parse_num(key).filter(|n| *n >= 0.0) {
                    return Ok(s.chars().nth(i as usize).map(|c| Value::str(&c.to_string())).unwrap_or(Value::Undef));
                }
                match key {
                    "length" => Value::Num(s.chars().count() as f64),
                    "toUpperCase" | "toLowerCase" | "indexOf" | "lastIndexOf" | "includes" | "startsWith" | "endsWith" | "slice" | "substring" | "substr" | "split" | "trim" | "replace" | "replaceAll" | "repeat" | "charAt" | "charCodeAt" | "padStart" | "padEnd" | "concat" | "toString" | "trimStart" | "trimEnd" | "match" | "matchAll" | "search" | "at" | "codePointAt" | "localeCompare" => {
                        Value::Native(str_method(key), Box::new(obj.clone()))
                    }
                    _ => Value::Undef,
                }
            }
            Value::Num(_) => match key {
                "toFixed" => nat("num.toFixed", obj),
                "toLocaleString" => nat("num.toLocale", obj),
                "toPrecision" => nat("num.toPrecision", obj),
                "toString" => nat("any.toString", obj),
                _ => Value::Undef,
            },
            Value::Promise(_) => match key {
                "then" => nat("prom.then", obj),
                "catch" => nat("prom.catch", obj),
                "finally" => nat("prom.finally", obj),
                _ => Value::Undef,
            },
            Value::Date(_) => match key {
                "toLocaleString" => nat("date.toLocale", obj),
                "toLocaleDateString" => nat("date.toLocaleDate", obj),
                "toLocaleTimeString" => nat("date.toLocaleTime", obj),
                "getFullYear" | "getMonth" | "getDate" | "getDay" | "getHours" | "getMinutes" | "getSeconds" | "getTime" | "toString" | "toISOString" | "getMilliseconds" => {
                    Value::Native(date_method(key), Box::new(obj.clone()))
                }
                _ => Value::Undef,
            },
            Value::Func(..) | Value::Native(..) => match key {
                "call" => nat("fn.call", obj),
                "apply" => nat("fn.apply", obj),
                "bind" => nat("fn.bind", obj),
                _ => Value::Undef,
            },
            Value::Host(h) => match (*h, key) {
                ("Math", "PI") => Value::Num(core::f64::consts::PI),
                ("Math", "E") => Value::Num(core::f64::consts::E),
                ("Math", k) => Value::Native(math_name(k), Box::new(Value::Undef)),
                ("console", _) => Value::Native("console.log", Box::new(Value::Undef)),
                ("document", "getElementById") => Value::Native("doc.byId", Box::new(Value::Undef)),
                ("document", "querySelector") => Value::Native("doc.query", Box::new(Value::Undef)),
                ("document", "querySelectorAll") => Value::Native("doc.queryAll", Box::new(Value::Undef)),
                ("document", "getElementsByClassName") => Value::Native("doc.byClass", Box::new(Value::Undef)),
                ("document", "getElementsByTagName") => Value::Native("doc.byTag", Box::new(Value::Undef)),
                ("document", "createElement") | ("document", "createElementNS") => Value::Native(if key == "createElementNS" { "doc.createNS" } else { "doc.create" }, Box::new(Value::Undef)),
                ("customElements", "define") => Value::Native("ce.define", Box::new(Value::Undef)),
                ("customElements", "get") => Value::Native("ce.get", Box::new(Value::Undef)),
                ("customElements", "whenDefined") => Value::Native("ce.whenDefined", Box::new(Value::Undef)),
                ("customElements", "upgrade") => Value::Native("ce.upgrade", Box::new(Value::Undef)),
                ("document", "importNode") => Value::Native("doc.importNode", Box::new(Value::Undef)),
                ("document", "createTextNode") => Value::Native("doc.createText", Box::new(Value::Undef)),
                ("document", "createDocumentFragment") => Value::Native("doc.createFrag", Box::new(Value::Undef)),
                ("document", "head") => doc.elems.iter().position(|e| e.tag == "head").map(Value::Elem).unwrap_or(Value::Null),
                ("document", "body") if doc.elems.iter().any(|e| e.tag == "body") => Value::Elem(body_el(doc).unwrap_or(0)),
                ("document", "documentElement") if doc.elems.iter().any(|e| e.tag == "html") => Value::Elem(doc.elems.iter().rposition(|e| e.tag == "html" && e.parent != crate::html::DETACHED).unwrap_or(0)),
                ("document", "cookie") => Value::str(&crate::net::http::cookies_for(&self.url)),
                ("localStorage", k) | ("sessionStorage", k) => match k {
                    "getItem" => Value::Native("ls.get", Box::new(Value::Undef)),
                    "setItem" => Value::Native("ls.set", Box::new(Value::Undef)),
                    "removeItem" => Value::Native("ls.remove", Box::new(Value::Undef)),
                    "clear" => Value::Native("ls.clear", Box::new(Value::Undef)),
                    "length" => Value::Num(ls().iter().filter(|(o, _, _)| *o == origin(&self.url)).count() as f64),
                    key => ls().iter().find(|(o, kk, _)| *o == origin(&self.url) && kk == key).map(|(_, _, v)| Value::str(v)).unwrap_or(Value::Undef),
                },
                ("document", "write") | ("document", "writeln") => Value::Native("doc.write", Box::new(Value::Undef)),
                ("document", "addEventListener") | ("window", "addEventListener") => Value::Native("et.listen", Box::new(obj.clone())),
                ("document", "removeEventListener") | ("window", "removeEventListener") => Value::Native("et.unlisten", Box::new(obj.clone())),
                ("document", "dispatchEvent") | ("window", "dispatchEvent") => Value::Native("et.dispatch", Box::new(obj.clone())),
                ("document", "readyState") => Value::str("complete"),
                ("document", "activeElement") => if doc.focused != crate::html::NO_EL { Value::Elem(doc.focused as usize) } else { doc.elems.iter().position(|e| e.tag == "body").map(Value::Elem).unwrap_or(Value::Null) },
                ("document", k) | ("window", k) if k.starts_with("on") && k.len() > 2 && k[2..].chars().all(|c| c.is_ascii_lowercase()) => self.get_prop_handler(if *h == "window" { TGT_WIN } else { TGT_DOC }, &k[2..]),
                ("document", "title") => Value::str(&doc.title),
                ("document", "body") | ("document", "documentElement") => Value::Host("body"),
                ("window", "document") => Value::Host("document"),
                ("performance", "now") => Value::Native("perf.now", Box::new(Value::Undef)),
                ("performance", "timeOrigin") => Value::Num(self.now_unix_ms() - crate::timer::uptime_ms() as f64),
                ("performance", "mark") | ("performance", "measure") | ("performance", "clearMarks") => Value::Native("noop", Box::new(Value::Undef)),
                ("performance", "getEntriesByName") | ("performance", "getEntries") | ("performance", "getEntriesByType") => Value::Native("arr.empty", Box::new(Value::Undef)),
                ("window", "scrollY") | ("window", "pageYOffset") => Value::Num(GEOM.lock().scroll as f64),
                ("window", "scrollX") | ("window", "pageXOffset") => Value::Num(0.0),
                ("window", "scrollTo") | ("window", "scroll") | ("window", "scrollBy") => Value::Native(if key == "scrollBy" { "win.scrollBy" } else { "win.scrollTo" }, Box::new(Value::Undef)),
                ("window", "requestAnimationFrame") | ("window", "cancelAnimationFrame") | ("window", "performance") => self.lookup(&self.globals.clone(), key).unwrap_or(Value::Undef),
                ("window", "devicePixelRatio") => Value::Num(1.0),
                ("window", "innerWidth") => Value::Num(gfx_w() as f64),
                ("window", "innerHeight") => Value::Num(gfx_h() as f64),
                ("window", k) => self.lookup(&self.globals.clone(), k).unwrap_or(Value::Undef),
                ("JSON", "stringify") => Value::Native("json.stringify", Box::new(Value::Undef)),
                ("JSON", "parse") => Value::Native("json.parse", Box::new(Value::Undef)),
                ("Promise", "resolve") => Value::Native("Promise.resolve", Box::new(Value::Undef)),
                ("Promise", "reject") => Value::Native("Promise.reject", Box::new(Value::Undef)),
                ("Promise", "all") => Value::Native("Promise.all", Box::new(Value::Undef)),
                ("Object", "keys") => Value::Native("obj.keys", Box::new(Value::Undef)),
                ("Object", "defineProperty") => Value::Native("obj.defineProperty", Box::new(Value::Undef)),
                ("Object", "defineProperties") => Value::Native("obj.defineProperties", Box::new(Value::Undef)),
                ("Object", "getOwnPropertyDescriptor") => Value::Native("obj.getOwnPropertyDescriptor", Box::new(Value::Undef)),
                ("Object", "getPrototypeOf") => Value::Native("obj.getPrototypeOf", Box::new(Value::Undef)),
                ("Object", "freeze") => Value::Native("obj.freeze", Box::new(Value::Undef)),
                ("Object", "seal") => Value::Native("obj.seal", Box::new(Value::Undef)),
                ("Object", "isFrozen") => Value::Native("obj.isFrozen", Box::new(Value::Undef)),
                ("Object", "values") => Value::Native("obj.values", Box::new(Value::Undef)),
                ("Object", "entries") => Value::Native("obj.entries", Box::new(Value::Undef)),
                ("Array", "isArray") => Value::Native("arr.isArray", Box::new(Value::Undef)),
                ("Array", "from") => Value::Native("arr.from", Box::new(Value::Undef)),
                ("Date", "now") => Value::Native("date.now", Box::new(Value::Undef)),
                ("Number", "isInteger") => Value::Native("num.isInteger", Box::new(Value::Undef)),
                ("Number", "parseFloat") => Value::Native("parseFloat", Box::new(Value::Undef)),
                ("Number", "parseInt") => Value::Native("parseInt", Box::new(Value::Undef)),
                ("navigator", "userAgent") => Value::str(concat!("ZaminBrauzer/", env!("CARGO_PKG_VERSION"), " (Zamin OS; ARM64)")),
                ("navigator", "language") => Value::str("uz"),
                ("location", "href") | ("document", "URL") => Value::str(&self.url),
                ("location", "search") => Value::str(self.url.find('?').map(|i| &self.url[i..]).unwrap_or("").split('#').next().unwrap_or("")),
                ("location", "hash") => Value::str(self.url.find('#').map(|i| &self.url[i..]).unwrap_or("")),
                ("location", "host") | ("location", "hostname") => Value::str(self.url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("")),
                ("location", "pathname") => Value::str(&format!("/{}", self.url.split("://").nth(1).and_then(|r| r.split_once('/')).map(|(_, p)| p.split('?').next().unwrap_or("")).unwrap_or(""))),
                ("location", "protocol") => Value::str(&format!("{}:", self.url.split("://").next().unwrap_or(""))),
                ("body", "style") => Value::Style(usize::MAX),
                ("body", "appendChild") | ("body", "append") | ("body", "insertAdjacentHTML") => {
                    let b = doc.elems.iter().position(|e| e.tag == "body").unwrap_or(0);
                    Value::Native(if key == "insertAdjacentHTML" { "el.insertHTML" } else { "el.append" }, Box::new(Value::Elem(b)))
                }
                _ => Value::Undef,
            },
            Value::Elem(i) if doc.videos.iter().any(|v| v.el as usize == *i) && is_media_key(key) => {
                let k = doc.videos.iter().position(|v| v.el as usize == *i).unwrap_or(0);
                let v = &doc.videos[k];
                let secs = |ms: u64| Value::Num(ms as f64 / 1000.0);
                match key {
                    "play" => Value::Native("media.play", Box::new(obj.clone())),
                    "pause" => Value::Native("media.pause", Box::new(obj.clone())),
                    "load" => Value::Native("media.load", Box::new(obj.clone())),
                    "canPlayType" => Value::Native("media.canPlay", Box::new(obj.clone())),
                    "fastSeek" => Value::Native("media.seek", Box::new(obj.clone())),
                    "currentTime" => secs(v.seek.unwrap_or(v.cur_ms)),
                    "duration" => if v.state == 1 { secs(v.dur_ms) } else { Value::Num(f64::NAN) },
                    "paused" => Value::Bool(!v.playing),
                    "ended" => Value::Bool(v.ended),
                    "muted" => Value::Bool(v.muted),
                    "volume" => Value::Num(v.volume as f64),
                    "loop" => Value::Bool(v.looping),
                    "autoplay" => Value::Bool(v.autoplay),
                    "controls" => Value::Bool(v.controls),
                    "videoWidth" => Value::Num(v.vw as f64),
                    "videoHeight" => Value::Num(v.vh as f64),
                    "readyState" => Value::Num(if v.state == 1 { 4.0 } else { 0.0 }),
                    "networkState" => Value::Num(if v.state == 0 { 2.0 } else { 1.0 }),
                    "currentSrc" | "src" => Value::str(&v.src),
                    "poster" => Value::str(&v.poster),
                    "playbackRate" | "defaultPlaybackRate" => Value::Num(1.0),
                    "error" => if v.state == 2 { Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("code"), Value::Num(4.0)), (String::from("message"), Value::str("MEDIA_ERR_SRC_NOT_SUPPORTED"))]))) } else { Value::Null },
                    _ => Value::Undef,
                }
            }
            Value::Elem(i) => match key {
                "textContent" | "innerText" => Value::str(&doc.text_of(*i)),
                "innerHTML" => Value::str(&doc.html_of(*i, false)),
                "outerHTML" => Value::str(&doc.html_of(*i, true)),
                "nodeType" => Value::Num(1.0),
                "nodeName" | "tagName" => Value::str(&doc.elems.get(*i).map(|e| e.tag.to_ascii_uppercase()).unwrap_or_default()),
                "localName" => Value::str(&doc.elems.get(*i).map(|e| e.tag.clone()).unwrap_or_default()),
                "ownerDocument" => Value::Host("document"),
                "isConnected" => Value::Bool(doc.connected(*i)),
                "childNodes" | "children" => Value::Arr(Rc::new(RefCell::new(doc.kids(*i).into_iter().map(Value::Elem).collect()))),
                "childElementCount" => Value::Num(doc.kids(*i).len() as f64),
                "firstElementChild" | "firstChild" => doc.kids(*i).first().map(|&k| Value::Elem(k)).unwrap_or(Value::Null),
                "lastElementChild" | "lastChild" => doc.kids(*i).last().map(|&k| Value::Elem(k)).unwrap_or(Value::Null),
                "nextElementSibling" | "nextSibling" | "previousElementSibling" | "previousSibling" => {
                    let p = doc.elems.get(*i).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
                    if p == crate::html::NO_EL || p == crate::html::DETACHED {
                        Value::Null
                    } else {
                        let ks = doc.kids(p as usize);
                        let pos = ks.iter().position(|k| k == i);
                        let next = key.starts_with("next");
                        match pos {
                            Some(x) if next => ks.get(x + 1).map(|&k| Value::Elem(k)).unwrap_or(Value::Null),
                            Some(x) if x > 0 => Value::Elem(ks[x - 1]),
                            _ => Value::Null,
                        }
                    }
                }
                "attributes" => Value::Arr(Rc::new(RefCell::new(
                    doc.attr_list(*i)
                        .into_iter()
                        .map(|(n, v)| Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("name"), Value::str(&n)), (String::from("value"), Value::str(&v))]))))
                        .collect(),
                ))),
                "dataset" => {
                    let mut v: Vec<(String, Value)> = alloc::vec![(String::from("\u{0}ds"), Value::Num(*i as f64))];
                    for (n, val) in doc.attr_list(*i) {
                        if let Some(d) = n.strip_prefix("data-") {
                            v.push((camel(d), Value::str(&val)));
                        }
                    }
                    Value::Obj(Rc::new(RefCell::new(v)))
                }
                k if k.starts_with("on") && k.len() > 2 && k[2..].chars().all(|c| c.is_ascii_lowercase()) => self.get_prop_handler(*i, &k[2..]),
                "removeEventListener" => nat("et.unlisten", obj),
                "dispatchEvent" => nat("et.dispatch", obj),
                "getBoundingClientRect" => nat("el.rect", obj),
                "getClientRects" => nat("el.rects", obj),
                "offsetWidth" | "clientWidth" | "scrollWidth" | "offsetHeight" | "clientHeight" | "scrollHeight" | "offsetTop" | "offsetLeft" => {
                    let r = el_rect(doc, *i).unwrap_or((0.0, 0.0, 0.0, 0.0));
                    Value::Num(match key {
                        "offsetWidth" | "clientWidth" | "scrollWidth" => r.2,
                        "offsetHeight" | "clientHeight" | "scrollHeight" => r.3,
                        "offsetTop" => r.1,
                        _ => r.0,
                    } as f64)
                }
                "scrollTop" | "scrollLeft" => Value::Num(0.0),
                "offsetParent" => match doc.elems.get(*i).map(|e| e.parent) {
                    Some(p) if p != crate::html::NO_EL && p != crate::html::DETACHED => Value::Elem(p as usize),
                    _ => Value::Null,
                },
                "removeChild" => nat("el.removeChild", obj),
                "insertBefore" => nat("el.insertBefore", obj),
                "replaceChild" => nat("el.replaceChild", obj),
                "replaceWith" => nat("el.replaceWith", obj),
                "replaceChildren" => nat("el.replaceChildren", obj),
                "before" => nat("el.before", obj),
                "after" => nat("el.after", obj),
                "prepend" => nat("el.prepend", obj),
                "cloneNode" => nat("el.cloneNode", obj),
                "contains" => nat("el.contains", obj),
                "hasChildNodes" => nat("el.hasKids", obj),
                "getAttribute" => nat("el.getAttr", obj),
                "hasAttribute" => nat("el.hasAttr", obj),
                "removeAttribute" => nat("el.removeAttr", obj),
                "toggleAttribute" => nat("el.toggleAttr", obj),
                "getAttributeNames" => nat("el.attrNames", obj),
                "hasAttributes" => Value::Bool(!doc.attr_list(*i).is_empty()),
                "closest" => nat("el.closest", obj),
                "matches" | "webkitMatchesSelector" => nat("el.matches", obj),
                "insertAdjacentElement" => nat("el.insAdjEl", obj),
                "insertAdjacentText" => nat("el.insAdjText", obj),
                "getElementsByClassName" => nat("doc.byClass", obj),
                "getElementsByTagName" => nat("doc.byTag", obj),
                "className" => Value::str(&doc.elems.get(*i).map(|e| e.classes.join(" ")).unwrap_or_default()),
                "classList" => Value::Obj(Rc::new(RefCell::new(alloc::vec![
                    (String::from("add"), nat("cl.add", obj)),
                    (String::from("remove"), nat("cl.remove", obj)),
                    (String::from("toggle"), nat("cl.toggle", obj)),
                    (String::from("contains"), nat("cl.contains", obj)),
                    (String::from("replace"), nat("cl.replace", obj)),
                    (String::from("item"), nat("cl.item", obj)),
                    (String::from("forEach"), nat("cl.forEach", obj)),
                    (String::from("length"), Value::Num(doc.elems.get(*i).map(|e| e.classes.len()).unwrap_or(0) as f64)),
                    (String::from("value"), Value::str(&doc.elems.get(*i).map(|e| e.classes.join(" ")).unwrap_or_default())),
                ]))),
                "parentElement" | "parentNode" => match doc.elems.get(*i).map(|e| e.parent) {
                    Some(p) if p != crate::html::NO_EL && p != crate::html::DETACHED => Value::Elem(p as usize),
                    _ => Value::Null,
                },
                "appendChild" | "append" => nat("el.append", obj),
                "insertAdjacentHTML" => nat("el.insertHTML", obj),
                "remove" => nat("el.remove", obj),
                "hidden" => Value::Bool(doc.get_attr(*i, "hidden").is_some()),
                "src" | "href" | "title" | "alt" | "name" | "type" | "placeholder" | "lang" | "dir" | "role" | "rel" | "target" | "action" | "method" | "for" | "htmlFor" => {
                    let a = if key == "htmlFor" { "for" } else { key };
                    match doc.get_attr(*i, a) {
                        Some(v) if key == "src" || key == "href" => Value::str(&crate::net::http::join(&self.url, &v)),
                        Some(v) => Value::str(&v),
                        None => Value::str(""),
                    }
                }
                "querySelector" => nat("doc.query", obj),
                "querySelectorAll" => nat("doc.queryAll", obj),
                "setAttribute" => nat("el.setAttr", obj),
                "scrollIntoView" => nat("el.scrollIntoView", obj),
                "click" => nat("el.click", obj),
                "focus" | "blur" => nat(if key == "focus" { "el.focus" } else { "el.blur" }, obj),
                "id" => Value::str(&doc.elems.get(*i).map(|e| e.id.clone()).unwrap_or_default()),
                "style" => Value::Style(*i),
                "addEventListener" => nat("el.listen", obj),
                "getContext" => nat("el.getContext", obj),
                "width" | "height" if doc.canvases.iter().any(|c| c.el as usize == *i) => {
                    let c = doc.canvases.iter().find(|c| c.el as usize == *i).unwrap();
                    Value::Num(if key == "width" { c.w } else { c.h } as f64)
                }
                "value" => Value::str(&doc.input_of(*i).map(|k| doc.inputs[k].value.clone()).unwrap_or_default()),
                "checked" => Value::Bool(doc.input_of(*i).is_some_and(|k| doc.inputs[k].checked)),
                "content" if doc.elems.get(*i).is_some_and(|e| e.tag == "template") => {
                    if let Some(c) = self.tmpl_cache.get(i) {
                        return Ok(c.clone());
                    }
                    let html = doc.tmpl.iter().find(|(e, _)| *e as usize == *i).map(|(_, h)| h.clone()).unwrap_or_default();
                    let f = Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("__frag"), Value::Bool(true)), (String::from("__kids"), Value::Arr(Rc::new(RefCell::new(html_to_vel(&html)))))])));
                    self.tmpl_cache.insert(*i, f.clone());
                    f
                }
                "shadowRoot" => match self.shadows.get(i) {
                    Some(Value::Obj(o)) if own(o, "mode").is_none_or(|m| m.to_string() != "closed") => Value::Obj(o.clone()),
                    _ => Value::Null,
                },
                "attachShadow" => Value::Native("el.attachShadow", Box::new(obj.clone())),
                "assignedSlot" => Value::Null,
                _ => match self.expando.get(i).cloned() {
                    Some(x) => {
                        self.no_redirect = true;
                        let r = self.get_acc(&x, key, doc);
                        self.no_redirect = false;
                        r?
                    }
                    None => Value::Undef,
                },
            },
            _ => Value::Undef,
        })
    }

    fn put(&mut self, obj: &Value, key: &str, v: Value, doc: &mut Doc) -> Result<(), Ctl> {
        if let Value::TArr(t) = obj {
            if let Some(i) = parse_num(key).filter(|n| *n >= 0.0) {
                t.set(i as usize, &v);
            }
            return Ok(());
        }
        if let Value::Obj(o) = obj {
            if let Some(i) = vel_bound(o).filter(|_| !self.no_redirect) {
                if own(o, "\u{0}ce").is_some() && !is_dom_key(key) {
                    self.no_redirect = true;
                    let r = self.put(obj, key, v, doc);
                    self.no_redirect = false;
                    return r;
                }
                return self.put(&Value::Elem(i), key, v, doc);
            }
            let sh = o.borrow().first().filter(|(k, _)| k == "\u{0}shadow").map(|(_, v)| v.num() as usize);
            if let Some(h) = sh {
                if key == "innerHTML" {
                    return self.shadow_set(h, &v.to_string(), doc);
                }
                return self.put(&Value::Elem(h), key, v, doc);
            }
            // bog'lanmagan element: innerHTML / textContent — bolalar daraxti
            let kind = o.borrow().first().map(|(k, _)| k.clone()).unwrap_or_default();
            let tag = obj_field(o, "__tag").map(|t| t.to_string()).unwrap_or_default();
            if (kind == "__tag" || kind == "__frag") && matches!(key, "innerHTML" | "textContent" | "innerText") && !self.no_redirect && !matches!(tag.as_str(), "script" | "style" | "textarea" | "title") {
                let t = v.to_string();
                let kids = if key == "innerHTML" { html_to_vel(&t) } else if t.is_empty() { Vec::new() } else { alloc::vec![text_node(&t)] };
                o.borrow_mut().retain(|(n, _)| !matches!(n.as_str(), "innerHTML" | "textContent" | "innerText" | "__kids"));
                o.borrow_mut().push((String::from("__kids"), Value::Arr(Rc::new(RefCell::new(kids)))));
                return Ok(());
            }
            let first = o.borrow().first().map(|(k, v)| (k.clone(), v.clone()));
            match first {
                // element.dataset.x = … → data-x atributi
                Some((k, Value::Num(i))) if k == "\u{0}ds" => self.set_attr_obs(doc, i as usize, &format!("data-{}", kebab(key)), Some(&v.to_string())),
                // bog'lanmagan element.dataset
                Some((k, Value::Obj(_))) if k == "\u{0}dso" => {}
                Some((k, _)) if k == "__text" && matches!(key, "textContent" | "data" | "nodeValue") => {
                    o.borrow_mut()[0].1 = Value::str(&v.to_string());
                    return Ok(());
                }
                _ => {}
            }
        }
        match obj {
            Value::Obj(o) => {
                let mut b = o.borrow_mut();
                match b.iter_mut().find(|(k, _)| k == key) {
                    Some(slot) => slot.1 = v,
                    None => b.push((String::from(key), v)),
                }
            }
            Value::Arr(a) => {
                if key == "length" {
                    a.borrow_mut().truncate(v.num() as usize);
                } else if let Some(i) = parse_num(key) {
                    let i = i as usize;
                    let mut b = a.borrow_mut();
                    if i > 100_000 {
                        return Err(err("massiv juda katta"));
                    }
                    while b.len() <= i {
                        b.push(Value::Undef);
                    }
                    b[i] = v;
                }
            }
            Value::Elem(i) if doc.videos.iter().any(|x| x.el as usize == *i) && matches!(key, "currentTime" | "muted" | "volume" | "loop" | "autoplay" | "controls" | "src" | "poster" | "playbackRate") => {
                let k = doc.videos.iter().position(|x| x.el as usize == *i).unwrap_or(0);
                let m = &mut doc.videos[k];
                match key {
                    "currentTime" => {
                        let t = v.num();
                        if t.is_finite() && t >= 0.0 {
                            m.seek = Some((t * 1000.0) as u64);
                            m.dirty = true;
                        }
                    }
                    "muted" => {
                        m.muted = v.truthy();
                        m.dirty = true;
                    }
                    "volume" => m.volume = (v.num() as f32).clamp(0.0, 1.0),
                    "loop" => m.looping = v.truthy(),
                    "autoplay" => m.autoplay = v.truthy(),
                    "controls" => m.controls = v.truthy(),
                    "src" => {
                        m.src = v.to_string();
                        m.state = 0;
                        m.playing = false;
                        m.dirty = true;
                    }
                    "poster" => m.poster = v.to_string(),
                    _ => {}
                }
            }
            Value::Elem(i) => match key {
                "textContent" | "innerText" | "innerHTML" => {
                    doc.set_content(*i, &v.to_string(), key == "innerHTML");
                    self.mutated("childList", *i, &[], &[], None, None, doc);
                    if key == "innerHTML" && !self.ce_defs.is_empty() {
                        self.ce_upgrade_all(doc)?;
                    }
                }
                "className" => {
                    let old = doc.get_attr(*i, "class");
                    self.mutated("attributes", *i, &[], &[], Some("class"), old, doc);
                    if let Some(e) = doc.elems.get_mut(*i) {
                        e.classes = v.to_string().split_whitespace().map(String::from).collect();
                    }
                    doc.restyle(*i);
                }
                "hidden" => doc.set_style(*i, "display", if v.truthy() { "none" } else { "block" }),
                "width" | "height" => {
                    let n = v.num();
                    let n = if n.is_finite() && n >= 0.0 { n as usize } else { 0 };
                    if let Some(k) = doc.canvases.iter().position(|c| c.el as usize == *i) {
                        let (w, h) = if key == "width" { (n, doc.canvases[k].h) } else { (doc.canvases[k].w, n) };
                        doc.canvases[k].resize(w, h);
                        let (w, h) = (doc.canvases[k].w as u16, doc.canvases[k].h as u16);
                        let src = format!("canvas:{}", k);
                        for b in doc.blocks.iter_mut().filter(|b| b.src == src) {
                            b.iw = w;
                            b.ih = h;
                        }
                    }
                }
                "value" => {
                    if let Some(k) = doc.input_of(*i) {
                        doc.inputs[k].value = v.to_string();
                    }
                }
                "checked" => {
                    if let Some(k) = doc.input_of(*i) {
                        doc.inputs[k].checked = v.truthy();
                    }
                }
                k if k.starts_with("on") && k.len() > 2 => self.set_prop_handler(*i, &k[2..], v),
                "id" | "src" | "href" | "title" | "alt" | "name" | "type" | "placeholder" | "lang" | "dir" | "role" | "rel" | "target" => self.set_attr_obs(doc, *i, key, Some(&v.to_string())),
                "htmlFor" => self.set_attr_obs(doc, *i, "for", Some(&v.to_string())),
                "outerHTML" => {
                    let p = doc.elems.get(*i).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
                    if p != crate::html::NO_EL && p != crate::html::DETACHED {
                        doc.insert_html(p as usize, Some(*i), &v.to_string());
                        self.detach_obs(doc, *i);
                    }
                }
                k if !is_dom_key(k) => {
                    let x = self.expando.entry(*i).or_insert_with(|| Value::Obj(Rc::new(RefCell::new(Vec::new())))).clone();
                    self.no_redirect = true;
                    let r = self.put(&x, k, v, doc);
                    self.no_redirect = false;
                    r?;
                }
                _ => {}
            },
            Value::Style(i) => {
                let s = v.to_string();
                if *i == usize::MAX {
                    if key == "background" || key == "backgroundColor" {
                        doc.bg = crate::css::parse_color(&s);
                    } else if key == "color" {
                        doc.color = crate::css::parse_color(&s);
                    }
                } else {
                    doc.set_style(*i, key, &s);
                }
            }
            Value::Host("document") if key == "title" => doc.title = v.to_string(),
            Value::Host("document") if key == "cookie" => crate::net::http::set_cookie(&self.url, &v.to_string()),
            Value::Host("localStorage") | Value::Host("sessionStorage") => ls_set(&self.url, key, &v.to_string()),
            Value::Host("window") | Value::Host("document") if key.starts_with("on") && key.len() > 2 => {
                let t = if matches!(obj, Value::Host("window")) { TGT_WIN } else { TGT_DOC };
                self.set_prop_handler(t, &key[2..], v);
            }
            Value::Host("window") => self.set_var(&self.globals.clone(), key, v),
            _ => {}
        }
        Ok(())
    }

    #[inline(never)]
    fn eval(&mut self, e: &Expr, env: &Env, doc: &mut Doc) -> R {
        self.step()?;
        Ok(match e {
            Expr::Num(n) => Value::Num(*n),
            Expr::Big(b) => Value::Big(b.clone()),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Null => Value::Null,
            Expr::Undef => Value::Undef,
            Expr::Tmpl(parts) => return self.eval_tmpl(parts, env, doc),
            Expr::Id(n) => match self.lookup(env, n) {
                Some(v) => v,
                None if n == "this" || n == "arguments" => Value::Undef,
                None if matches!(n.as_str(), "scrollY" | "scrollX" | "pageYOffset" | "pageXOffset" | "innerWidth" | "innerHeight" | "devicePixelRatio" | "scrollTo" | "scrollBy" | "onload" | "onresize") => self.get(&Value::Host("window"), n, doc)?,
                None if n == "import.meta" => {
                    let u = self.mod_stack.last().map(|m| m.0.clone()).unwrap_or_else(|| self.url.clone());
                    let o = Value::Obj(Rc::new(RefCell::new(Vec::new())));
                    self.put(&o, "url", Value::str(&u), doc)?;
                    o
                }
                None => return Err(undefined_err(n)),
            },
            Expr::Arr(items) => Value::Arr(Rc::new(RefCell::new(self.eval_list(items, env, doc)?))),
            Expr::Spread(x) => self.eval(x, env, doc)?,
            Expr::Await(x) => return self.eval_await(x, env, doc),
            Expr::Yield(v, deleg) => return self.eval_yield(v.as_deref(), *deleg, env, doc),
            Expr::Obj(props) => return self.eval_obj(props, env, doc),
            Expr::Fun(f) => Value::Func(f.clone(), env.clone()),
            Expr::Un(op, x) => return self.eval_un(op, x, env, doc),
            Expr::Bin(op, a, b) => return self.eval_bin(op, a, b, env, doc),
            Expr::Cond(c, a, b) => {
                if self.eval(c, env, doc)?.truthy() {
                    self.eval(a, env, doc)?
                } else {
                    self.eval(b, env, doc)?
                }
            }
            Expr::Assign(op, target, rhs) => return self.eval_assign(op, target, rhs, env, doc),
            Expr::Upd(prefix, inc, target) => return self.eval_upd(*prefix, *inc, target, env, doc),
            Expr::Mem(o, k) => return self.eval_mem(o, k, env, doc),
            Expr::Idx(o, k) => return self.eval_idx(o, k, env, doc),
            Expr::Call(callee, args) => return self.eval_call(callee, args, env, doc),
            Expr::New(c, args) => return self.eval_new(c, args, env, doc),
            Expr::Class(d) => return self.eval_class(d, env, doc),
            Expr::Re(p, f) => make_re(p, f),
        })
    }


    #[inline(never)]
    fn eval_bin(&mut self, op: &str, a: &Expr, b: &Expr, env: &Env, doc: &mut Doc) -> R {
        Ok({
                match op {
                    "&&" => {
                        let l = self.eval(a, env, doc)?;
                        return if l.truthy() { self.eval(b, env, doc) } else { Ok(l) };
                    }
                    "||" => {
                        let l = self.eval(a, env, doc)?;
                        return if l.truthy() { Ok(l) } else { self.eval(b, env, doc) };
                    }
                    "??" => {
                        let l = self.eval(a, env, doc)?;
                        return if matches!(l, Value::Undef | Value::Null) { self.eval(b, env, doc) } else { Ok(l) };
                    }
                    _ => {}
                }
                let l = self.eval(a, env, doc)?;
                let r = self.eval(b, env, doc)?;
                if op == "in" && matches!(r, Value::Obj(_)) {
                    return Ok(Value::Bool(self.has_key(&r, &key_of(&l), doc)?));
                }
                binop_r(op, &l, &r)?
        })
    }

    #[inline(never)]
    fn eval_mem(&mut self, o: &Expr, k: &str, env: &Env, doc: &mut Doc) -> R {
        Ok({
                let ov = self.eval(o, env, doc)?;
                if matches!(ov, Value::Undef | Value::Null) {
                    return Err(member_err(&ov, k));
                }
                let v = self.get(&ov, k, doc)?;
                if matches!(v, Value::Undef) {
                    if let Some(g) = find_acc(&ov, "\u{0}get:", k) {
                        return self.call(&g, Vec::new(), ov, doc);
                    }
                }
                v
        })
    }

    #[inline(never)]
    fn eval_idx(&mut self, o: &Expr, k: &Expr, env: &Env, doc: &mut Doc) -> R {
        Ok({
                let ov = self.eval(o, env, doc)?;
                let kv = key_of(&self.eval(k, env, doc)?);
                let v = self.get(&ov, &kv, doc)?;
                if matches!(v, Value::Undef) {
                    if let Some(g) = find_acc(&ov, "\u{0}get:", &kv) {
                        return self.call(&g, Vec::new(), ov, doc);
                    }
                }
                v
        })
    }

    #[inline(never)]
    fn eval_call(&mut self, callee: &Expr, args: &[Expr], env: &Env, doc: &mut Doc) -> R {
        Ok({
                let (f, this) = match callee {
                    Expr::Id(n) if n == "super" => return self.super_call(args, env, doc),
                    Expr::Id(n) if n == "import" && self.lookup(env, "import").is_none() => {
                        // dinamik import(): yeçilgan/rad etilgan Promise
                        let spec = match args.first() {
                            Some(a) => self.eval(a, env, doc)?.to_string(),
                            None => String::new(),
                        };
                        let url = self.mod_url(&spec);
                        let p = new_prom();
                        match self.load_module(&url, doc) {
                            Ok(ns) => self.resolve(&p, ns),
                            Err(Ctl::Throw(v)) => self.settle(&p, false, v),
                            Err(c) => return Err(c),
                        }
                        return Ok(Value::Promise(p));
                    }
                    Expr::Mem(o, k) if matches!(&**o, Expr::Id(n) if n == "super") => self.super_method(k, env, doc)?,
                    Expr::Mem(o, k) => {
                        let ov = self.eval(o, env, doc)?;
                        let f = self.get(&ov, k, doc)?;
                        (f, ov)
                    }
                    Expr::Idx(o, k) => {
                        let ov = self.eval(o, env, doc)?;
                        let kv = key_of(&self.eval(k, env, doc)?);
                        (self.get(&ov, &kv, doc)?, ov)
                    }
                    c => (self.eval(c, env, doc)?, Value::Undef),
                };
                let av = self.eval_list(args, env, doc)?;
                if matches!(f, Value::Undef) {
                    return Err(err("funksiya emas (aniqlanmagan)"));
                }
                self.call(&f, av, this, doc)?
        })
    }

    // --- eval yordamçilari. Ataylab alohida (inline emas): kam işlatiladigan, lekin katta
    // vaqtinçalik qiymatli tarmoqlar `eval` stek ramkasini kattalaştirmasin — `eval` har bir
    // JS çaqiruvida bir necha marta ichma-ich çaqiriladi (rekursiya çuqurligi şunga bog'liq).
    #[inline(never)]
    fn eval_tmpl(&mut self, parts: &[TPart], env: &Env, doc: &mut Doc) -> R {
        Ok({
                let mut s = String::new();
                for p in parts {
                    match p {
                        TPart::S(t) => s.push_str(t),
                        TPart::E(x) => s.push_str(&self.eval(x, env, doc)?.to_string()),
                    }
                }
                Value::str(&s)
        })
    }

    #[inline(never)]
    fn eval_await(&mut self, x: &Expr, env: &Env, doc: &mut Doc) -> R {
        let v = self.eval(x, env, doc)?;
        self.await_val(v, doc)
    }

    /// Qiymatni kutiş: Promise bölsa — yeçilgunça (mikrovazifalar, fetch, taymerlar joyida).
    fn await_val(&mut self, v: Value, doc: &mut Doc) -> R {
        Ok({
                let Value::Promise(p) = &v else { return Ok(v) };
                // Kutiş: fetch so'rovlarini va taymerlarni joyida bajarib, promise yeçilgunça
                let deadline = crate::timer::uptime_ms() + 20_000;
                loop {
                    self.drain(doc);
                    let st = p.borrow().state.clone();
                    match st {
                        PState::Ok(v) => break v,
                        PState::Err(e) => return Err(Ctl::Throw(e)),
                        PState::Pending => {}
                    }
                    if crate::timer::uptime_ms() > deadline || !self.pump_sync(doc) {
                        return Err(err("await: Promise yeçilmadi (vaqt tugadi yoki kutiladigan hodisa yöq)"));
                    }
                }
        })
    }

    #[inline(never)]
    fn eval_obj(&mut self, props: &[(String, Expr)], env: &Env, doc: &mut Doc) -> R {
        Ok({
                let mut v: Vec<(String, Value)> = Vec::new();
                fn put_kv(v: &mut Vec<(String, Value)>, k: String, x: Value) {
                    match v.iter_mut().find(|(n, _)| *n == k) {
                        Some(slot) => slot.1 = x,
                        None => v.push((k, x)),
                    }
                }
                for (k, x) in props {
                    if k == OBJ_SPREAD {
                        match self.eval(x, env, doc)? {
                            Value::Obj(o) => {
                                let src = o.borrow().clone();
                                for (kk, vv) in src.into_iter().filter(|(k, _)| !hidden(k)) {
                                    put_kv(&mut v, kk, vv);
                                }
                            }
                            Value::Arr(a) => {
                                let src = a.borrow().clone();
                                for (i, vv) in src.into_iter().enumerate() {
                                    put_kv(&mut v, num_str(i as f64), vv);
                                }
                            }
                            _ => {}
                        }
                    } else if k == OBJ_COMPUTED {
                        if let Expr::Arr(kv) = x {
                            let key = key_of(&self.eval(&kv[0], env, doc)?);
                            let val = self.eval(&kv[1], env, doc)?;
                            put_kv(&mut v, key, val);
                        }
                    } else {
                        let val = self.eval(x, env, doc)?;
                        put_kv(&mut v, k.clone(), val);
                    }
                }
                Value::Obj(Rc::new(RefCell::new(v)))
        })
    }

    #[inline(never)]
    fn eval_un(&mut self, op: &str, x: &Expr, env: &Env, doc: &mut Doc) -> R {
        if op == "delete" {
            let (ov, k) = match x {
                Expr::Mem(o, k) => (self.eval(o, env, doc)?, k.clone()),
                Expr::Idx(o, k) => {
                    let ov = self.eval(o, env, doc)?;
                    (ov, key_of(&self.eval(k, env, doc)?))
                }
                _ => return Ok(Value::Bool(true)),
            };
            return self.delete_key(&ov, &k, doc);
        }
        Ok({
                if op == "typeof" {
                    if let Expr::Id(n) = x {
                        return Ok(Value::str(self.lookup(env, n).map(|v| v.type_of()).unwrap_or("undefined")));
                    }
                }
                let v = self.eval(x, env, doc)?;
                match op {
                    "!" => Value::Bool(!v.truthy()),
                    "-" => match &v {
                        Value::Big(b) => Value::Big(Rc::new(b.neg())),
                        _ => Value::Num(-v.num()),
                    },
                    "+" if matches!(v, Value::Big(_)) => return Err(err("TypeError: BigInt ni + bilan songa aylantirib bölmaydi")),
                    "+" => Value::Num(v.num()),
                    "~" => Value::Num(!(v.num() as i32) as f64),
                    "typeof" => Value::str(v.type_of()),
                    _ => Value::Undef,
                }
        })
    }

    #[inline(never)]
    fn eval_assign(&mut self, op: &str, target: &Expr, rhs: &Expr, env: &Env, doc: &mut Doc) -> R {
        Ok({
                if op == "??=" || op == "||=" || op == "&&=" {
                    let old = self.eval(target, env, doc)?;
                    let keep = match op {
                        "??=" => !matches!(old, Value::Undef | Value::Null),
                        "||=" => old.truthy(),
                        _ => !old.truthy(),
                    };
                    if keep {
                        return Ok(old);
                    }
                    let v = self.eval(rhs, env, doc)?;
                    self.assign_to(target, v.clone(), env, doc)?;
                    return Ok(v);
                }
                let mut v = self.eval(rhs, env, doc)?;
                if op != "=" {
                    let old = self.eval(target, env, doc)?;
                    v = binop_r(&op[..op.len() - 1], &old, &v)?;
                }
                self.assign_to(target, v.clone(), env, doc)?;
                v
        })
    }

    #[inline(never)]
    fn eval_upd(&mut self, prefix: bool, inc: bool, target: &Expr, env: &Env, doc: &mut Doc) -> R {
        Ok({
                let old = self.eval(target, env, doc)?.num();
                let new = if inc { old + 1.0 } else { old - 1.0 };
                self.assign_to(target, Value::Num(new), env, doc)?;
                Value::Num(if prefix { new } else { old })
        })
    }

    #[inline(never)]
    fn eval_new(&mut self, c: &Expr, args: &[Expr], env: &Env, doc: &mut Doc) -> R {
        Ok({
                let av = self.eval_list(args, env, doc)?;
                match c {
                    Expr::Id(n) if n == "Date" => Value::Date(match av.first() {
                        Some(v) => v.num(),
                        None => self.now_unix_ms(),
                    }),
                    Expr::Id(n) if n == "ArrayBuffer" => {
                        let len = av.first().map(|v| v.num()).unwrap_or(0.0);
                        if !(0.0..=64.0 * 1024.0 * 1024.0).contains(&len) {
                            return Err(err("RangeError: ArrayBuffer ölçami"));
                        }
                        Value::Buf(Rc::new(RefCell::new(alloc::vec![0u8; len as usize])))
                    }
                    Expr::Id(n) if ta_kind(n).is_some() || n == "DataView" => {
                        let kind = ta_kind(n).unwrap_or(TK_DV);
                        let sz = if kind == TK_DV { 1 } else { ta_size(kind) };
                        match av.first().cloned().unwrap_or(Value::Num(0.0)) {
                            Value::Buf(b) => {
                                let blen = b.borrow().len();
                                let off = av.get(1).map(|v| v.num() as usize).unwrap_or(0);
                                if off > blen || off % sz != 0 {
                                    return Err(err("RangeError: bayt siljişi"));
                                }
                                let len = match av.get(2) {
                                    Some(v) if !matches!(v, Value::Undef) => v.num() as usize,
                                    _ => (blen - off) / sz,
                                };
                                if off + len * sz > blen {
                                    return Err(err("RangeError: uzunlik bufer çegarasidan çiqdi"));
                                }
                                Value::TArr(Rc::new(TA { buf: b, off, len, kind }))
                            }
                            _ if kind == TK_DV => return Err(err("TypeError: DataView ArrayBuffer kutadi")),
                            Value::Num(x) => {
                                if !(0.0..=16.0 * 1024.0 * 1024.0).contains(&x) {
                                    return Err(err("RangeError: massiv ölçami"));
                                }
                                new_ta(kind, x as usize)
                            }
                            v => {
                                let vals = self.iter_vals(&v, doc)?.unwrap_or_default();
                                ta_from(kind, &vals)
                            }
                        }
                    }
                    Expr::Id(n) if matches!(n.as_str(), "Event" | "CustomEvent" | "KeyboardEvent" | "MouseEvent" | "PointerEvent" | "InputEvent" | "FocusEvent" | "UIEvent" | "WheelEvent" | "SubmitEvent" | "ErrorEvent" | "MessageEvent" | "ProgressEvent") => {
                        let mut props: Vec<(String, Value)> = alloc::vec![
                            (String::from("type"), Value::str(&av.first().map(|v| v.to_string()).unwrap_or_default())),
                            (String::from("bubbles"), Value::Bool(false)),
                            (String::from("cancelable"), Value::Bool(false)),
                            (String::from("isTrusted"), Value::Bool(false)),
                            (String::from("\u{0}cls"), Value::str(n)),
                        ];
                        if n == "CustomEvent" {
                            props.push((String::from("detail"), Value::Null));
                        }
                        if let Some(Value::Obj(init)) = av.get(1) {
                            for (k, v) in init.borrow().iter() {
                                match props.iter_mut().find(|(x, _)| x == k) {
                                    Some(s) => s.1 = v.clone(),
                                    None => props.push((k.clone(), v.clone())),
                                }
                            }
                        }
                        new_event(props, self.now)
                    }
                    Expr::Id(n) if n == "XMLHttpRequest" => {
                        let mk = |k: &str, v: Value| (String::from(k), v);
                        Value::Obj(Rc::new(RefCell::new(alloc::vec![
                            mk("\u{0}et", Value::Bool(true)),
                            mk("\u{0}xhr", Value::Bool(true)),
                            mk("readyState", Value::Num(0.0)),
                            mk("status", Value::Num(0.0)),
                            mk("statusText", Value::str("")),
                            mk("responseText", Value::str("")),
                            mk("response", Value::str("")),
                            mk("responseType", Value::str("")),
                            mk("responseURL", Value::str("")),
                            mk("timeout", Value::Num(0.0)),
                            mk("withCredentials", Value::Bool(false)),
                            mk("UNSENT", Value::Num(0.0)),
                            mk("OPENED", Value::Num(1.0)),
                            mk("HEADERS_RECEIVED", Value::Num(2.0)),
                            mk("LOADING", Value::Num(3.0)),
                            mk("DONE", Value::Num(4.0)),
                            mk("upload", Value::Obj(Rc::new(RefCell::new(alloc::vec![mk("\u{0}et", Value::Bool(true))])))),
                        ])))
                    }
                    Expr::Id(n) if n == "WebSocket" => {
                        let url = av.first().map(|v| v.to_string()).unwrap_or_default();
                        let url = if url.starts_with("ws://") || url.starts_with("wss://") {
                            url
                        } else {
                            let j = crate::net::http::join(&self.url, &url);
                            j.replacen("https://", "wss://", 1).replacen("http://", "ws://", 1)
                        };
                        if !(url.starts_with("ws://") || url.starts_with("wss://")) {
                            return Err(err("SyntaxError: WebSocket manzili ws:// yoki wss:// bölişi kerak"));
                        }
                        let protocols = match av.get(1) {
                            Some(Value::Arr(a)) => a.borrow().iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "),
                            Some(Value::Str(s)) => String::from(&**s),
                            _ => String::new(),
                        };
                        let mk = |k: &str, v: Value| (String::from(k), v);
                        let id = self.ws.len();
                        let o = Value::Obj(Rc::new(RefCell::new(alloc::vec![
                            mk("\u{0}et", Value::Bool(true)),
                            mk("\u{0}ws", Value::Num(id as f64)),
                            mk("url", Value::str(&url)),
                            mk("readyState", Value::Num(0.0)),
                            mk("protocol", Value::str("")),
                            mk("extensions", Value::str("")),
                            mk("bufferedAmount", Value::Num(0.0)),
                            mk("binaryType", Value::str("blob")),
                            mk("CONNECTING", Value::Num(0.0)),
                            mk("OPEN", Value::Num(1.0)),
                            mk("CLOSING", Value::Num(2.0)),
                            mk("CLOSED", Value::Num(3.0)),
                        ])));
                        if self.ws.len() < 16 {
                            self.ws.push(WsSlot { obj: o.clone(), url, protocols, conn: None, out: Vec::new(), state: 0, close_req: None });
                        }
                        o
                    }
                    Expr::Id(n) if matches!(n.as_str(), "MutationObserver" | "ResizeObserver" | "IntersectionObserver") => {
                        let cb = av.first().cloned().unwrap_or(Value::Undef);
                        if !matches!(cb, Value::Func(..) | Value::Native(..)) {
                            return Err(err(&format!("TypeError: {} funksiya kutadi", n)));
                        }
                        let o = Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("\u{0}obs"), Value::str(n))])));
                        if n == "MutationObserver" {
                            self.mobs.push(MObs { obj: o.clone(), cb, targets: Vec::new(), records: Vec::new() });
                        } else {
                            let opts = av.get(1).cloned().unwrap_or(Value::Undef);
                            let mut thresholds = alloc::vec![0.0f32];
                            let mut margin = 0.0;
                            if let Value::Obj(op) = &opts {
                                match own(op, "threshold") {
                                    Some(Value::Arr(a)) => thresholds = a.borrow().iter().map(|v| v.num() as f32).collect(),
                                    Some(v) => thresholds = alloc::vec![v.num() as f32],
                                    None => {}
                                }
                                if let Some(m) = own(op, "rootMargin") {
                                    margin = m.to_string().trim().trim_end_matches("px").split_whitespace().next().and_then(|x| x.trim_end_matches("px").parse().ok()).unwrap_or(0.0);
                                }
                            }
                            self.gobs.push(GObs { obj: o.clone(), cb, inter: n == "IntersectionObserver", thresholds, margin, targets: Vec::new() });
                        }
                        o
                    }
                    Expr::Id(n) if n == "EventTarget" => Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("\u{0}et"), Value::Bool(true))]))),
                    Expr::Id(n) if n == "TextEncoder" => Value::Obj(Rc::new(RefCell::new(alloc::vec![
                        (String::from("encoding"), Value::str("utf-8")),
                        (String::from("encode"), Value::Native("te.encode", Box::new(Value::Undef))),
                    ]))),
                    Expr::Id(n) if n == "TextDecoder" => Value::Obj(Rc::new(RefCell::new(alloc::vec![
                        (String::from("encoding"), Value::str("utf-8")),
                        (String::from("decode"), Value::Native("td.decode", Box::new(Value::Undef))),
                    ]))),
                    Expr::Mem(o, k) if matches!(&**o, Expr::Id(i) if i == "Intl") => {
                        let loc = match av.first() {
                            Some(Value::Arr(a)) => a.borrow().first().map(|v| v.to_string()).unwrap_or_default(),
                            Some(Value::Str(s)) => String::from(&**s),
                            _ => String::new(),
                        };
                        let loc = if loc.is_empty() { String::from("uz") } else { loc };
                        let opts = av.get(1).cloned().unwrap_or(Value::Undef);
                        let me = Rc::new(RefCell::new(alloc::vec![(String::from("\u{0}loc"), Value::str(&loc)), (String::from("\u{0}opts"), opts)]));
                        let mv = Value::Obj(me.clone());
                        let (m, nat_name) = match k.as_str() {
                            "NumberFormat" => ("format", "intl.nf"),
                            "DateTimeFormat" => ("format", "intl.dtf"),
                            "Collator" => ("compare", "intl.coll"),
                            "PluralRules" => ("select", "intl.pr"),
                            "RelativeTimeFormat" => ("format", "intl.rtf"),
                            "ListFormat" => ("format", "intl.lf"),
                            _ => return Err(err(&format!("Intl.{} qöllanmaydi", k))),
                        };
                        me.borrow_mut().push((String::from(m), Value::Native(nat_name, Box::new(mv.clone()))));
                        me.borrow_mut().push((String::from("resolvedOptions"), Value::Native("intl.ro", Box::new(mv.clone()))));
                        mv
                    }
                    Expr::Id(n) if n == "Proxy" => {
                        let t = av.first().cloned().unwrap_or(Value::Undef);
                        let h = av.get(1).cloned().unwrap_or(Value::Undef);
                        if !matches!(t, Value::Obj(_) | Value::Arr(_) | Value::Func(..)) || !matches!(h, Value::Obj(_)) {
                            return Err(err("TypeError: Proxy(nişon, işlovçi) — obyektlar kerak"));
                        }
                        Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from(K_PTGT), t), (String::from(K_PHND), h)])))
                    }
                    Expr::Id(n) if n == "WeakRef" => {
                        let t = av.first().cloned().unwrap_or(Value::Undef);
                        let o = Rc::new(RefCell::new(alloc::vec![(String::from(K_WREF), t)]));
                        let ov = Value::Obj(o.clone());
                        o.borrow_mut().push((String::from("deref"), Value::Native("wref.deref", Box::new(ov.clone()))));
                        ov
                    }
                    Expr::Id(n) if n == "FinalizationRegistry" => Value::Obj(Rc::new(RefCell::new(alloc::vec![
                        (String::from("register"), Value::Native("noop", Box::new(Value::Undef))),
                        (String::from("unregister"), Value::Native("noop", Box::new(Value::Undef))),
                    ]))),
                    Expr::Id(n) if n == "Promise" => {
                        let p = new_prom();
                        let res = Value::Native("prom.res", Box::new(Value::Promise(p.clone())));
                        let rej = Value::Native("prom.rej", Box::new(Value::Promise(p.clone())));
                        if let Some(f) = av.first() {
                            if let Err(Ctl::Throw(e)) = self.call(f, alloc::vec![res, rej], Value::Undef, doc) {
                                self.settle(&p, false, e);
                            }
                        }
                        Value::Promise(p)
                    }
                    Expr::Id(n) if n == "URLSearchParams" => {
                        let q = av.first().map(|v| v.to_string()).unwrap_or_default();
                        let mut o = Vec::new();
                        for pair in q.trim_start_matches('?').split('&').filter(|x| !x.is_empty()) {
                            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                            o.push((url_decode(k), Value::str(&url_decode(v))));
                        }
                        let obj = Value::Obj(Rc::new(RefCell::new(o)));
                        Value::Obj(Rc::new(RefCell::new(alloc::vec![
                            (String::from("get"), Value::Native("usp.get", Box::new(obj.clone()))),
                            (String::from("has"), Value::Native("usp.has", Box::new(obj))),
                        ])))
                    }
                    Expr::Id(n) if n == "RegExp" => {
                        let (src, fl) = match av.first() {
                            Some(r) if is_re(r) => {
                                let Value::Obj(o) = r else { unreachable!() };
                                (own(o, K_RE).map(|v| v.to_string()).unwrap_or_default(), av.get(1).map(|v| v.to_string()).unwrap_or_else(|| own(o, "flags").map(|v| v.to_string()).unwrap_or_default()))
                            }
                            Some(v) => (v.to_string(), av.get(1).map(|v| v.to_string()).unwrap_or_default()),
                            None => (String::from("(?:)"), String::new()),
                        };
                        if let Err(e) = crate::regex::Regex::new(&src, &fl) {
                            return Err(err(&format!("RegExp /{}/: {}", src, e)));
                        }
                        make_re(&src, &fl)
                    }
                    Expr::Id(n) if n == "Map" || n == "Set" || n == "WeakMap" || n == "WeakSet" => {
                        let is_map = n.ends_with("Map");
                        let c = new_coll(is_map);
                        let init = match av.first() {
                            Some(Value::Arr(a)) => a.borrow().clone(),
                            Some(v) => {
                                let v = v.clone();
                                self.iter_vals(&v, doc)?.unwrap_or_default()
                            }
                            None => Vec::new(),
                        };
                        for x in init {
                            if is_map {
                                let (k, v) = match &x {
                                    Value::Arr(p) => (p.borrow().first().cloned().unwrap_or(Value::Undef), p.borrow().get(1).cloned().unwrap_or(Value::Undef)),
                                    _ => return Err(err("Map: [kalit, qiymat] juftlari kerak")),
                                };
                                self.re_map_native("map.set", &c, &[k, v], doc)?;
                            } else {
                                self.re_map_native("map.add", &c, &[x], doc)?;
                            }
                        }
                        c
                    }
                    Expr::Id(n) if n == "Array" => Value::Arr(Rc::new(RefCell::new(alloc::vec![Value::Undef; av.first().map(|v| v.num() as usize).unwrap_or(0).min(10000)]))),
                    Expr::Id(n) if n == "Object" => Value::Obj(Rc::new(RefCell::new(Vec::new()))),
                    Expr::Id(n) if n == "Error" => {
                        let msg = av.first().map(|v| v.to_string()).unwrap_or_default();
                        Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("message"), Value::str(&msg))])))
                    }
                    _ => {
                        // Oddiy konstruktor funksiya: this — yangi obyekt
                        let f = self.eval(c, env, doc)?;
                        if is_class(&f) {
                            let proto = self.get(&f, "prototype", doc)?;
                            let o = Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from(K_PROTO), proto)])));
                            self.construct(&f, av, &o, doc)?;
                            return Ok(o);
                        }
                        let o = Value::Obj(Rc::new(RefCell::new(Vec::new())));
                        let r = self.call(&f, av, o.clone(), doc)?;
                        if matches!(r, Value::Obj(_)) { r } else { o }
                    }
                }
        })
    }

    /// Ifodalar ro'yxati (...spread yoyiladi).
    fn eval_list(&mut self, xs: &[Expr], env: &Env, doc: &mut Doc) -> Result<Vec<Value>, Ctl> {
        let mut v = Vec::new();
        for x in xs {
            match x {
                Expr::Spread(inner) => match self.eval(inner, env, doc)? {
                    Value::Arr(a) => v.extend(a.borrow().iter().cloned()),
                    Value::Str(s) => v.extend(s.chars().map(|c| Value::str(&c.to_string()))),
                    o => match self.iter_vals(&o, doc)? {
                        Some(items) => v.extend(items),
                        None => v.push(o),
                    },
                },
                x => v.push(self.eval(x, env, doc)?),
            }
        }
        Ok(v)
    }

    fn now_unix_ms(&self) -> f64 {
        crate::timer::unix_time() as f64 * 1000.0 + (crate::timer::uptime_ms() % 1000) as f64
    }

    /// RegExp (test/exec) va Map/Set usullari.
    #[inline(never)]
    fn re_map_native(&mut self, name: &str, this: &Value, a: &[Value], doc: &mut Doc) -> R {
        let arg = |k: usize| a.get(k).cloned().unwrap_or(Value::Undef);
        if name == "re.test" || name == "re.exec" {
            let (re, fl) = re_of(this)?;
            let s: Vec<char> = arg(0).to_string().chars().collect();
            let sticky = fl.contains('y');
            let lastidx = fl.contains('g') || sticky;
            let start = if lastidx { self.get(this, "lastIndex", doc)?.num().max(0.0) as usize } else { 0 };
            let m = if start > s.len() {
                None
            } else if sticky {
                re.exec_at(&s, start)
            } else {
                re.exec(&s, start)
            };
            if lastidx {
                let li = m.as_ref().and_then(|g| g[0]).map(|x| x.1 as f64).unwrap_or(0.0);
                self.put(this, "lastIndex", Value::Num(li), doc)?;
            }
            return Ok(match (name, m) {
                ("re.test", m) => Value::Bool(m.is_some()),
                (_, Some(g)) => match_arr(&s, &g),
                (_, None) => Value::Null,
            });
        }
        let Some((is_map, keys, vals)) = coll_parts(this) else { return Ok(Value::Undef) };
        let pos = |k: &Value| keys.borrow().iter().position(|x| same_zero(x, k));
        Ok(match name {
            "map.get" => pos(&arg(0)).and_then(|i| vals.borrow().get(i).cloned()).unwrap_or(Value::Undef),
            "map.set" | "map.add" => {
                let (k, v) = if name == "map.add" { (arg(0), arg(0)) } else { (arg(0), arg(1)) };
                match pos(&k) {
                    Some(i) => vals.borrow_mut()[i] = v,
                    None => {
                        keys.borrow_mut().push(k);
                        vals.borrow_mut().push(v);
                    }
                }
                this.clone()
            }
            "map.has" => Value::Bool(pos(&arg(0)).is_some()),
            "map.delete" => match pos(&arg(0)) {
                Some(i) => {
                    keys.borrow_mut().remove(i);
                    vals.borrow_mut().remove(i);
                    Value::Bool(true)
                }
                None => Value::Bool(false),
            },
            "map.clear" => {
                keys.borrow_mut().clear();
                vals.borrow_mut().clear();
                Value::Undef
            }
            "map.forEach" => {
                let f = arg(0);
                let (ks, vs) = (keys.borrow().clone(), vals.borrow().clone());
                for (k, v) in ks.into_iter().zip(vs) {
                    self.call(&f, alloc::vec![v, if is_map { k } else { Value::Undef }, this.clone()], Value::Undef, doc)?;
                }
                Value::Undef
            }
            "map.keys" => Value::Arr(Rc::new(RefCell::new(keys.borrow().clone()))),
            "map.values" => Value::Arr(Rc::new(RefCell::new(vals.borrow().clone()))),
            "map.entries" => Value::Arr(Rc::new(RefCell::new(
                keys.borrow().iter().zip(vals.borrow().iter()).map(|(k, v)| Value::Arr(Rc::new(RefCell::new(alloc::vec![k.clone(), v.clone()])))).collect(),
            ))),
            _ => Value::Undef,
        })
    }

    /// Satr usullari RegExp yoki almaştiruvçi funksiya bilan.
    #[inline(never)]
    fn str_re(&mut self, name: &str, this: &Value, a: &[Value], doc: &mut Doc) -> R {
        let arg = |k: usize| a.get(k).cloned().unwrap_or(Value::Undef);
        let text = this.to_string();
        let s: Vec<char> = text.chars().collect();
        let pat = arg(0);
        // satr naqşi: match/search uçun RegExp ga aylanadi, replace uçun — aynan satr
        let (re, fl) = if is_re(&pat) {
            re_of(&pat)?
        } else if name == "str.match" || name == "str.matchAll" || name == "str.search" {
            let src = if matches!(pat, Value::Undef) { String::from("(?:)") } else { pat.to_string() };
            (crate::regex::Regex::new(&src, "").map_err(|e| err(&format!("RegExp: {}", e)))?, String::new())
        } else {
            let mut esc = String::new();
            for c in pat.to_string().chars() {
                if "\\^$.|?*+()[]{}/".contains(c) {
                    esc.push('\\');
                }
                esc.push(c);
            }
            let all = if name == "str.replaceAll" { "g" } else { "" };
            (crate::regex::Regex::new(&esc, all).map_err(|e| err(&format!("RegExp: {}", e)))?, String::from(all))
        };
        let global = fl.contains('g');
        // barça mosliklar (global) yoki birinçisi
        let mut all = Vec::new();
        let mut at = 0;
        while at <= s.len() {
            let Some(g) = re.exec(&s, at) else { break };
            let (st, en) = g[0].unwrap_or((at, at));
            at = if en == st { en + 1 } else { en };
            all.push(g);
            if !(global || name == "str.matchAll" || name == "str.split") || all.len() >= 100_000 {
                break;
            }
            let _ = st;
        }
        let arr = |v: Vec<Value>| Value::Arr(Rc::new(RefCell::new(v)));
        Ok(match name {
            "str.search" => Value::Num(all.first().and_then(|g| g[0]).map(|x| x.0 as f64).unwrap_or(-1.0)),
            "str.match" if !global => all.first().map(|g| match_arr(&s, g)).unwrap_or(Value::Null),
            "str.match" => {
                if all.is_empty() {
                    Value::Null
                } else {
                    arr(all.iter().map(|g| match_arr(&s, &g[..1])).filter_map(|m| if let Value::Arr(x) = m { x.borrow().first().cloned() } else { None }).collect())
                }
            }
            "str.matchAll" => arr(all.iter().map(|g| match_arr(&s, g)).collect()),
            "str.split" => {
                let limit = if matches!(arg(1), Value::Undef) { usize::MAX } else { arg(1).num().max(0.0) as usize };
                let mut out = Vec::new();
                let mut last = 0;
                for g in &all {
                    let (st, en) = g[0].unwrap_or((0, 0));
                    if en == st && (st == 0 || st >= s.len()) {
                        continue; // boşida/oxirida böş moslik bölmaydi
                    }
                    out.push(Value::str(&s[last..st].iter().collect::<String>()));
                    for x in &g[1..] {
                        out.push(x.map(|(a, b)| Value::str(&s[a..b].iter().collect::<String>())).unwrap_or(Value::Undef));
                    }
                    last = en;
                }
                out.push(Value::str(&s[last.min(s.len())..].iter().collect::<String>()));
                out.truncate(limit);
                arr(out)
            }
            _ => {
                // replace / replaceAll
                let rep = arg(1);
                let mut out = String::new();
                let mut last = 0;
                for g in &all {
                    let (st, en) = g[0].unwrap_or((0, 0));
                    out.extend(s[last..st].iter());
                    match &rep {
                        Value::Func(..) | Value::Native(..) => {
                            let mut args: Vec<Value> = match match_arr(&s, g) {
                                Value::Arr(x) => x.borrow().clone(),
                                _ => Vec::new(),
                            };
                            args.push(Value::Num(st as f64));
                            args.push(Value::str(&text));
                            out += &self.call(&rep, args, Value::Undef, doc)?.to_string();
                        }
                        r => out += &re_expand(&r.to_string(), &s, g, &re.names),
                    }
                    last = en;
                }
                out.extend(s[last.min(s.len())..].iter());
                Value::str(&out)
            }
        })
    }

    /// put + setter (o.x = v, agar x uçun "set x()" bölsa).
    /// Intl.* usullari: format / compare / select.
    fn intl_call(&mut self, name: &str, loc: &str, opts: &Value, a: &[Value], doc: &mut Doc) -> R {
        let arg = |k: usize| a.get(k).cloned().unwrap_or(Value::Undef);
        let mut ov: Vec<(&str, String)> = Vec::new();
        if matches!(opts, Value::Obj(_)) {
            for k in ["style", "currency", "unit", "minimumFractionDigits", "maximumFractionDigits", "useGrouping", "notation", "year", "month", "day", "weekday", "hour", "minute", "second", "hour12", "dateStyle", "timeStyle", "timeZone", "numeric", "sensitivity", "type"] {
                let v = self.get(opts, k, doc)?;
                if !matches!(v, Value::Undef) {
                    ov.push((k, v.to_string()));
                }
            }
        }
        let opt = |k: &str| -> Result<Option<String>, Ctl> { Ok(ov.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone())) };
        Ok(match name {
            "intl.nf" => {
                let mut o = crate::jsx::NumOpts { grouping: true, ..Default::default() };
                o.style = match opt("style")?.as_deref() {
                    Some("currency") => 1,
                    Some("percent") => 2,
                    Some("unit") => 3,
                    _ => 0,
                };
                o.currency = opt("currency")?.unwrap_or_default().to_ascii_uppercase();
                o.unit = opt("unit")?.unwrap_or_default();
                o.min_fd = opt("minimumFractionDigits")?.and_then(|v| v.parse().ok());
                o.max_fd = opt("maximumFractionDigits")?.and_then(|v| v.parse().ok());
                if let (Some(mn), None) = (o.min_fd, o.max_fd) {
                    o.max_fd = Some(mn.max(if o.style == 1 { 2 } else { 3 }));
                }
                o.grouping = opt("useGrouping")?.map_or(true, |v| v != "false");
                o.compact = opt("notation")?.as_deref() == Some("compact");
                let x = arg(0);
                let n = match &x {
                    Value::Big(b) => b.to_f64(),
                    v => v.num(),
                };
                Value::str(&crate::jsx::format_num(n, loc, &o))
            }
            "intl.dtf" => {
                let lvl = |v: Option<String>| -> u8 {
                    match v.as_deref() {
                        Some("numeric") => 1,
                        Some("2-digit") => 2,
                        Some("long") => 3,
                        Some("short") | Some("narrow") => 4,
                        _ => 0,
                    }
                };
                let mut o = crate::jsx::DateOpts::default();
                o.year = lvl(opt("year")?);
                o.month = lvl(opt("month")?);
                o.day = lvl(opt("day")?);
                o.weekday = lvl(opt("weekday")?);
                o.hour = lvl(opt("hour")?);
                o.minute = lvl(opt("minute")?);
                o.second = lvl(opt("second")?);
                o.h12 = opt("hour12")?.map(|v| v == "true");
                match opt("dateStyle")?.as_deref() {
                    Some("full") => (o.weekday, o.year, o.month, o.day) = (3, 1, 3, 1),
                    Some("long") => (o.year, o.month, o.day) = (1, 3, 1),
                    Some("medium") => (o.year, o.month, o.day) = (1, 4, 1),
                    Some("short") => (o.year, o.month, o.day) = (2, 1, 1),
                    _ => {}
                }
                match opt("timeStyle")?.as_deref() {
                    Some("short") => (o.hour, o.minute) = (1, 2),
                    Some(_) => (o.hour, o.minute, o.second) = (1, 2, 2),
                    None => {}
                }
                let ms = match arg(0) {
                    Value::Undef => self.now_unix_ms(),
                    v => v.num(),
                };
                let secs = { let q = ms / 1000.0; let t = q as i64; if (t as f64) > q { t - 1 } else { t } };
                let utc = opt("timeZone")?.as_deref() == Some("UTC");
                let t = if utc { crate::time::utc(secs.max(0) as u64) } else { crate::time::local(secs.max(0) as u64) };
                let days = (secs + if utc { 0 } else { crate::time::tz_minutes() as i64 * 60 }).div_euclid(86400);
                let wd = (days + 4).rem_euclid(7) as u32;
                Value::str(&crate::jsx::format_date((t.year as i64, t.month as u32, t.day as u32, wd, t.hour as u32, t.minute as u32, t.second as u32), loc, &o))
            }
            "intl.coll" => {
                let numeric = opt("numeric")?.as_deref() == Some("true");
                let base = matches!(opt("sensitivity")?.as_deref(), Some("base") | Some("accent"));
                Value::Num(crate::jsx::collate(&arg(0).to_string(), &arg(1).to_string(), numeric, base) as f64)
            }
            "intl.pr" => Value::str(crate::jsx::plural(arg(0).num(), loc, opt("type")?.as_deref() == Some("ordinal"))),
            "intl.rtf" => {
                let v = arg(0).num();
                let unit = arg(1).to_string();
                let u = unit.trim_end_matches('s');
                let n = if v < 0.0 { -v } else { v };
                let ns = num_str(n);
                let l = loc.split('-').next().unwrap_or("uz");
                let word = match (l, u) {
                    ("en", u) => format!("{}{}", u, if n == 1.0 { "" } else { "s" }),
                    ("ru", "day") => String::from("дн."),
                    ("ru", "hour") => String::from("ч"),
                    ("ru", "minute") => String::from("мин."),
                    ("ru", "second") => String::from("сек."),
                    ("ru", "month") => String::from("мес."),
                    ("ru", "year") => String::from("г."),
                    ("ru", "week") => String::from("нед."),
                    (_, "day") => String::from("kun"),
                    (_, "hour") => String::from("soat"),
                    (_, "minute") => String::from("daqiqa"),
                    (_, "second") => String::from("soniya"),
                    (_, "month") => String::from("oy"),
                    (_, "year") => String::from("yil"),
                    (_, "week") => String::from("hafta"),
                    (_, u) => String::from(u),
                };
                Value::str(&match (l, v < 0.0) {
                    ("en", false) => format!("in {} {}", ns, word),
                    ("en", true) => format!("{} {} ago", ns, word),
                    ("ru", false) => format!("через {} {}", ns, word),
                    ("ru", true) => format!("{} {} назад", ns, word),
                    (_, false) => format!("{} {}dan keyin", ns, word),
                    (_, true) => format!("{} {} oldin", ns, word),
                })
            }
            "intl.lf" => {
                let items: Vec<String> = self.iter_vals(&arg(0), doc)?.unwrap_or_default().iter().map(|v| v.to_string()).collect();
                let l = loc.split('-').next().unwrap_or("uz");
                let disj = opt("type")?.as_deref() == Some("disjunction");
                let conj = match (l, disj) {
                    ("en", false) => " and ",
                    ("en", true) => " or ",
                    ("ru", false) => " и ",
                    ("ru", true) => " или ",
                    (_, false) => " va ",
                    (_, true) => " yoki ",
                };
                Value::str(&match items.len() {
                    0 => String::new(),
                    1 => items[0].clone(),
                    n => format!("{}{}{}{}", items[..n - 1].join(", "), if l == "en" && n > 2 { "," } else { "" }, conj, items[n - 1]),
                })
            }
            _ => Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("locale"), Value::str(loc))]))),
        })
    }

    /// delete o.k — Proxy deleteProperty, obyekt kaliti, massiv elementi (teşik).
    fn delete_key(&mut self, ov: &Value, k: &str, doc: &mut Doc) -> R {
        if let Some((t, h)) = proxy_parts(ov) {
            let trap = self.get(&h, "deleteProperty", doc)?;
            if matches!(trap, Value::Undef) {
                return self.delete_key(&t, k, doc);
            }
            let r = self.call(&trap, alloc::vec![t, key_val(k)], h, doc)?;
            return Ok(Value::Bool(r.truthy()));
        }
        match ov {
            Value::Obj(o) => {
                let mut b = o.borrow_mut();
                b.retain(|(n, _)| n != k);
                let (g, s) = (format!("\u{0}get:{}", k), format!("\u{0}set:{}", k));
                b.retain(|(n, _)| *n != g && *n != s);
            }
            Value::Arr(a) => {
                if let Ok(i) = k.parse::<usize>() {
                    if let Some(x) = a.borrow_mut().get_mut(i) {
                        *x = Value::Undef;
                    }
                }
            }
            _ => {}
        }
        Ok(Value::Bool(true))
    }

    /// Proxy / obyekt kalitlari (ownKeys tuzog'i bilan).
    fn own_keys(&mut self, v: &Value, doc: &mut Doc) -> Result<Vec<String>, Ctl> {
        if let Some((t, h)) = proxy_parts(v) {
            let trap = self.get(&h, "ownKeys", doc)?;
            if matches!(trap, Value::Undef) {
                return self.own_keys(&t, doc);
            }
            let r = self.call(&trap, alloc::vec![t], h, doc)?;
            return Ok(self.iter_vals(&r, doc)?.unwrap_or_default().iter().map(key_of).collect());
        }
        Ok(match v {
            Value::Obj(o) => o.borrow().iter().filter(|(k, _)| !hidden(k)).map(|(k, _)| k.clone()).collect(),
            Value::Arr(a) => (0..a.borrow().len()).map(|i| num_str(i as f64)).collect(),
            Value::Str(s) => (0..s.chars().count()).map(|i| num_str(i as f64)).collect(),
            _ => Vec::new(),
        })
    }

    /// "k" in o — Proxy has tuzog'i bilan.
    fn has_key(&mut self, o: &Value, k: &str, doc: &mut Doc) -> Result<bool, Ctl> {
        if let Some((t, h)) = proxy_parts(o) {
            let trap = self.get(&h, "has", doc)?;
            if matches!(trap, Value::Undef) {
                return self.has_key(&t, k, doc);
            }
            return Ok(self.call(&trap, alloc::vec![t, key_val(k)], h, doc)?.truthy());
        }
        Ok(match o {
            Value::Obj(ob) => {
                ob.borrow().iter().any(|(n, _)| n == k) || {
                    let mut cur = own(ob, K_PROTO);
                    let mut f = false;
                    for _ in 0..64 {
                        let Some(Value::Obj(p)) = cur else { break };
                        if own(&p, k).is_some() || own(&p, &format!("\u{0}get:{}", k)).is_some() {
                            f = true;
                            break;
                        }
                        cur = own(&p, K_PROTO);
                    }
                    f || own(ob, &format!("\u{0}get:{}", k)).is_some()
                }
            }
            Value::Arr(a) => k.parse::<usize>().is_ok_and(|i| i < a.borrow().len()) || k == "length",
            _ => false,
        })
    }

    /// Strukturali nusxa: massiv, obyekt, Map/Set, Date — ichma-ich (halqalar saqlanadi).
    fn clone_deep(&mut self, v: &Value, memo: &mut Vec<(usize, Value)>, depth: usize) -> R {
        if depth > 200 {
            return Err(err("structuredClone: juda çuqur"));
        }
        let id = match v {
            Value::Arr(a) => Rc::as_ptr(a) as *const u8 as usize,
            Value::Obj(o) => Rc::as_ptr(o) as *const u8 as usize,
            Value::Func(..) | Value::Native(..) | Value::Sym(_) | Value::Gen(_) | Value::Elem(_) => return Err(err("DataCloneError: bu qiymat nusxalanmaydi")),
            v => return Ok(v.clone()),
        };
        if let Some((_, c)) = memo.iter().find(|(p, _)| *p == id) {
            return Ok(c.clone());
        }
        match v {
            Value::Arr(a) => {
                let out = Rc::new(RefCell::new(Vec::new()));
                memo.push((id, Value::Arr(out.clone())));
                let items = a.borrow().clone();
                for x in items {
                    let c = self.clone_deep(&x, memo, depth + 1)?;
                    out.borrow_mut().push(c);
                }
                Ok(Value::Arr(out))
            }
            Value::Obj(o) => {
                if is_class(v) {
                    return Err(err("DataCloneError: class nusxalanmaydi"));
                }
                let out = Rc::new(RefCell::new(Vec::new()));
                memo.push((id, Value::Obj(out.clone())));
                let items = o.borrow().clone();
                for (k, x) in items {
                    // prototip va metodlar (funksiyalar) ötkazilmaydi; Map/Set/RegExp içki kalitlari saqlanadi
                    if k == K_PROTO || matches!(x, Value::Func(..)) {
                        continue;
                    }
                    let c = if let Value::Native(n, _) = &x {
                        // Map/Set usullari yangi obyektga bog'lanadi
                        Value::Native(n, Box::new(Value::Obj(out.clone())))
                    } else {
                        self.clone_deep(&x, memo, depth + 1)?
                    };
                    out.borrow_mut().push((k, c));
                }
                Ok(Value::Obj(out))
            }
            _ => Ok(v.clone()),
        }
    }

    fn put_acc(&mut self, ov: &Value, k: &str, v: Value, doc: &mut Doc) -> Result<(), Ctl> {
        if let Some((t, h)) = proxy_parts(ov) {
            let trap = self.get(&h, "set", doc)?;
            if matches!(trap, Value::Undef) {
                return self.put_acc(&t, k, v, doc);
            }
            let ok = self.call(&trap, alloc::vec![t, key_val(k), v, ov.clone()], h, doc)?;
            if !ok.truthy() {
                return Err(err(&format!("TypeError: Proxy set '{}' rad etdi", k)));
            }
            return Ok(());
        }
        if let Value::Obj(o) = ov {
            if own(o, k).is_none() {
                if let Some(s) = find_acc(ov, "\u{0}set:", k) {
                    self.call(&s, alloc::vec![v], ov.clone(), doc)?;
                    return Ok(());
                }
            }
        }
        self.put(ov, k, v, doc)
    }

    #[inline(never)]
    fn eval_class(&mut self, d: &ClassDef, env: &Env, doc: &mut Doc) -> R {
        let parent = match &d.parent {
            Some(p) => Some(self.eval(p, env, doc)?),
            None => None,
        };
        let proto = Rc::new(RefCell::new(Vec::new()));
        let cls = Rc::new(RefCell::new(Vec::new()));
        let clsv = Value::Obj(cls.clone());
        let ce = new_env(Some(env.clone()));
        ce.borrow_mut().vars.push((String::from(K_CLS_VAR), clsv.clone()));
        if let Some(n) = &d.name {
            ce.borrow_mut().vars.push((n.clone(), clsv.clone()));
        }
        {
            let mut c = cls.borrow_mut();
            c.push((String::from(K_CLASS), Value::Bool(true)));
            if let Some(p) = parent {
                match &p {
                    Value::Obj(_) if is_class(&p) => {
                        let pp = self.get(&p, "prototype", doc)?;
                        proto.borrow_mut().push((String::from(K_PROTO), pp));
                        c.push((String::from(K_PROTO), p.clone()));
                    }
                    Value::Func(..) | Value::Native(..) | Value::Null | Value::Host(_) => {}
                    _ => return Err(err("extends: sinf (class) emas")),
                }
                c.push((String::from(K_SUPER), p));
            }
            c.push((String::from("prototype"), Value::Obj(proto.clone())));
            if let Some(n) = &d.name {
                c.push((String::from("name"), Value::str(n)));
            }
            if let Some(f) = &d.ctor {
                c.push((String::from(K_CTOR), Value::Func(f.clone(), ce.clone())));
            }
            if let Some(f) = &d.init {
                c.push((String::from(K_INIT), Value::Func(f.clone(), ce.clone())));
            }
        }
        for (k, kind, st, f) in &d.methods {
            let key = match kind {
                1 => format!("\u{0}get:{}", k),
                2 => format!("\u{0}set:{}", k),
                _ => k.clone(),
            };
            let target = if *st { &cls } else { &proto };
            let mut t = target.borrow_mut();
            let fv = Value::Func(f.clone(), ce.clone());
            match t.iter_mut().find(|(n, _)| *n == key) {
                Some(slot) => slot.1 = fv,
                None => t.push((key, fv)),
            }
        }
        if let Some(f) = &d.sinit {
            self.call(&Value::Func(f.clone(), ce.clone()), Vec::new(), clsv.clone(), doc)?;
        }
        Ok(clsv)
    }

    /// new Sinf(…) — maydonlar, konstruktor, meros (super).
    #[inline(never)]
    fn construct(&mut self, cls: &Value, args: Vec<Value>, o: &Value, doc: &mut Doc) -> Result<(), Ctl> {
        match cls {
            Value::Obj(c) if is_class(cls) => {
                let (ctor, sup, init) = (own(c, K_CTOR), own(c, K_SUPER), own(c, K_INIT));
                match ctor {
                    Some(f) => {
                        if sup.is_none() {
                            if let Some(i) = &init {
                                self.call(i, Vec::new(), o.clone(), doc)?;
                            }
                        }
                        self.call(&f, args, o.clone(), doc)?;
                    }
                    None => {
                        if let Some(s) = &sup {
                            self.construct(s, args, o, doc)?;
                        }
                        if let Some(i) = &init {
                            self.call(i, Vec::new(), o.clone(), doc)?;
                        }
                    }
                }
                Ok(())
            }
            Value::Func(..) | Value::Native(..) => {
                self.call(cls, args, o.clone(), doc)?;
                Ok(())
            }
            Value::Null => Ok(()),
            Value::Host(_) => Ok(()),
            _ => Err(err("new: sinf yoki funksiya emas")),
        }
    }

    /// super.metod — ota sinf prototipidan (static ichida — ota sinfning özidan).
    #[inline(never)]
    fn super_method(&mut self, k: &str, env: &Env, doc: &mut Doc) -> Result<(Value, Value), Ctl> {
        let cls = self.lookup(env, K_CLS_VAR).unwrap_or(Value::Undef);
        let this = self.lookup(env, "this").unwrap_or(Value::Undef);
        let sup = match &cls {
            Value::Obj(c) => own(c, K_SUPER).unwrap_or(Value::Undef),
            _ => Value::Undef,
        };
        let target = if is_class(&this) { sup } else { self.get(&sup, "prototype", doc)? };
        Ok((self.get(&target, k, doc)?, this))
    }

    /// super(…) — ota sinf konstruktori, keyin joriy sinf maydonlari.
    #[inline(never)]
    fn super_call(&mut self, args: &[Expr], env: &Env, doc: &mut Doc) -> R {
        let av = self.eval_list(args, env, doc)?;
        let cls = self.lookup(env, K_CLS_VAR).unwrap_or(Value::Undef);
        let this = self.lookup(env, "this").unwrap_or(Value::Undef);
        let Value::Obj(c) = &cls else { return Err(err("super: class tashqarisida")) };
        if let Some(s) = own(c, K_SUPER) {
            self.construct(&s, av, &this, doc)?;
        }
        if let Some(i) = own(c, K_INIT) {
            self.call(&i, Vec::new(), this, doc)?;
        }
        Ok(Value::Undef)
    }

    fn assign_to(&mut self, target: &Expr, v: Value, env: &Env, doc: &mut Doc) -> Result<(), Ctl> {
        match target {
            Expr::Id(n) => {
                self.set_var(env, n, v);
                Ok(())
            }
            Expr::Mem(o, k) => {
                let ov = self.eval(o, env, doc)?;
                self.put_acc(&ov, k, v, doc)
            }
            Expr::Idx(o, k) => {
                let ov = self.eval(o, env, doc)?;
                let kv = key_of(&self.eval(k, env, doc)?);
                self.put_acc(&ov, &kv, v, doc)
            }
            Expr::Arr(_) | Expr::Obj(_) => self.bind(target, v, env, doc, false),
            _ => Err(err("notöğri tayinlaş")),
        }
    }

    fn native(&mut self, name: &str, this: Value, a: Vec<Value>, doc: &mut Doc) -> R {
        let arg = |k: usize| a.get(k).cloned().unwrap_or(Value::Undef);
        let arr_of = |v: &Value| match v {
            Value::Arr(x) => x.clone(),
            _ => Rc::new(RefCell::new(Vec::new())),
        };
        let new_arr = |v: Vec<Value>| Value::Arr(Rc::new(RefCell::new(v)));
        Ok(match name {
            "noop" => Value::Undef,
            "ta.from" => {
                let Value::Host(h) = &this else { return Ok(Value::Undef) };
                let kind = ta_kind(h).unwrap_or(1);
                let vals = self.iter_vals(&arg(0), doc)?.unwrap_or_default();
                let f = arg(1);
                let vals = if matches!(f, Value::Undef) {
                    vals
                } else {
                    let mut o = Vec::new();
                    for (i, x) in vals.into_iter().enumerate() {
                        o.push(self.call(&f, alloc::vec![x, Value::Num(i as f64)], Value::Undef, doc)?);
                    }
                    o
                };
                ta_from(kind, &vals)
            }
            "buf.slice" => {
                let Value::Buf(b) = &this else { return Ok(Value::Undef) };
                let len = b.borrow().len();
                let (a0, a1) = slice_range(len, &arg(0), &arg(1));
                Value::Buf(Rc::new(RefCell::new(b.borrow()[a0..a1.max(a0)].to_vec())))
            }
            "dv.m" => {
                let Value::Arr(p) = &this else { return Ok(Value::Undef) };
                let (Some(Value::TArr(t)), Some(m)) = (p.borrow().first().cloned(), p.borrow().get(1).map(|v| v.to_string())) else { return Ok(Value::Undef) };
                let tname = &m[3..];
                let kind = match tname {
                    "Int8" => 0,
                    "Uint8" => 1,
                    "Int16" => 3,
                    "Uint16" => 4,
                    "Int32" => 5,
                    "Uint32" => 6,
                    "Float32" => 7,
                    "Float64" => 8,
                    "BigInt64" => 9,
                    "BigUint64" => 10,
                    _ => return Err(err(&format!("DataView.{} yöq", m))),
                };
                let sz = ta_size(kind);
                let pos = arg(0).num() as usize;
                if pos + sz > t.len {
                    return Err(err("RangeError: DataView çegarasidan taşqari"));
                }
                let at = t.off + pos;
                if m.starts_with("get") {
                    let le = arg(1).truthy();
                    let b = t.buf.borrow();
                    ta_read(&b[at..at + sz], kind, le)
                } else {
                    let le = arg(2).truthy();
                    let mut b = t.buf.borrow_mut();
                    ta_write(&mut b[at..at + sz], kind, &arg(1), le);
                    Value::Undef
                }
            }
            "ta.m" => {
                let Value::Arr(p) = &this else { return Ok(Value::Undef) };
                let (Some(tv @ Value::TArr(_)), Some(m)) = (p.borrow().first().cloned(), p.borrow().get(1).map(|v| v.to_string())) else { return Ok(Value::Undef) };
                let Value::TArr(t) = &tv else { return Ok(Value::Undef) };
                match m.as_str() {
                    "set" => {
                        let src = self.iter_vals(&arg(0), doc)?.unwrap_or_default();
                        let off = arg(1).num().max(0.0) as usize;
                        if off + src.len() > t.len {
                            return Err(err("RangeError: set — sig'maydi"));
                        }
                        for (i, v) in src.iter().enumerate() {
                            t.set(off + i, v);
                        }
                        Value::Undef
                    }
                    "subarray" => {
                        let (a0, a1) = slice_range(t.len, &arg(0), &arg(1));
                        let sz = ta_size(t.kind);
                        Value::TArr(Rc::new(TA { buf: t.buf.clone(), off: t.off + a0 * sz, len: a1.saturating_sub(a0), kind: t.kind }))
                    }
                    "slice" => {
                        let (a0, a1) = slice_range(t.len, &arg(0), &arg(1));
                        let v: Vec<Value> = (a0..a1.max(a0)).map(|i| t.get(i)).collect();
                        ta_from(t.kind, &v)
                    }
                    "fill" => {
                        let (a0, a1) = slice_range(t.len, &arg(1), &arg(2));
                        for i in a0..a1 {
                            t.set(i, &arg(0));
                        }
                        tv.clone()
                    }
                    "sort" | "reverse" => {
                        let mut v = t.vals();
                        if m == "reverse" {
                            v.reverse();
                        } else if matches!(arg(0), Value::Undef) {
                            v.sort_by(|a, b| a.num().partial_cmp(&b.num()).unwrap_or(core::cmp::Ordering::Equal));
                        } else {
                            let tmp = Value::Arr(Rc::new(RefCell::new(v)));
                            let f = self.get(&tmp, "sort", doc)?;
                            self.call(&f, alloc::vec![arg(0)], tmp.clone(), doc)?;
                            let Value::Arr(a) = tmp else { unreachable!() };
                            v = a.borrow().clone();
                        }
                        for (i, x) in v.iter().enumerate() {
                            t.set(i, x);
                        }
                        tv.clone()
                    }
                    _ => {
                        // qolgan usullar oddiy massiv nusxasida; map/filter — shu turdagi massiv
                        let tmp = Value::Arr(Rc::new(RefCell::new(t.vals())));
                        let f = self.get(&tmp, &m, doc)?;
                        if matches!(f, Value::Undef) {
                            return Err(err(&format!("{}.{} — funksiya emas", TA_NAMES.get(t.kind as usize).unwrap_or(&"TypedArray"), m)));
                        }
                        let r = self.call(&f, a.clone(), tmp, doc)?;
                        match (&r, m.as_str()) {
                            (Value::Arr(x), "map" | "filter") => ta_from(t.kind, &x.borrow()),
                            _ => r,
                        }
                    }
                }
            }
            "te.encode" => {
                let s = if matches!(arg(0), Value::Undef) { String::new() } else { arg(0).to_string() };
                let b = s.into_bytes();
                let n = b.len();
                Value::TArr(Rc::new(TA { buf: Rc::new(RefCell::new(b)), off: 0, len: n, kind: 1 }))
            }
            "td.decode" => {
                let bytes: Vec<u8> = match arg(0) {
                    Value::Buf(b) => b.borrow().clone(),
                    Value::TArr(t) => {
                        let sz = if t.kind == TK_DV { 1 } else { ta_size(t.kind) };
                        t.buf.borrow()[t.off..(t.off + t.len * sz).min(t.buf.borrow().len())].to_vec()
                    }
                    Value::Arr(a) => a.borrow().iter().map(|v| v.num() as u8).collect(),
                    _ => Vec::new(),
                };
                Value::str(&String::from_utf8_lossy(&bytes))
            }
            "btoa" => {
                let s = arg(0).to_string();
                if s.chars().any(|c| c as u32 > 255) {
                    return Err(err("InvalidCharacterError: btoa faqat Latin-1 belgilarni qabul qiladi"));
                }
                let bytes: Vec<u8> = s.chars().map(|c| c as u32 as u8).collect();
                Value::str(&crate::jsx::b64_encode(&bytes))
            }
            "atob" => {
                let b = crate::jsx::b64_decode(&arg(0).to_string()).ok_or_else(|| err("InvalidCharacterError: base64 emas"))?;
                Value::str(&b.iter().map(|&c| c as char).collect::<String>())
            }
            "queueMicrotask" => {
                let p = new_prom();
                self.resolve(&p, Value::Undef);
                let f = arg(0);
                let pv = Value::Promise(p);
                let then = self.get(&pv, "then", doc)?;
                self.call(&then, alloc::vec![f], pv, doc)?;
                Value::Undef
            }
            "num.toLocale" | "date.toLocale" | "date.toLocaleDate" | "date.toLocaleTime" => {
                let loc = match arg(0) {
                    Value::Undef => String::from("uz"),
                    Value::Arr(x) => x.borrow().first().map(|v| v.to_string()).unwrap_or_else(|| String::from("uz")),
                    v => v.to_string(),
                };
                let mut opts = arg(1);
                if name != "num.toLocale" && matches!(opts, Value::Undef) {
                    // standart: sana / vaqt / ikkalasi
                    let o: Vec<(String, Value)> = match name {
                        "date.toLocaleDate" => alloc::vec![(String::from("year"), Value::str("numeric")), (String::from("month"), Value::str("numeric")), (String::from("day"), Value::str("numeric"))],
                        "date.toLocaleTime" => alloc::vec![(String::from("hour"), Value::str("numeric")), (String::from("minute"), Value::str("2-digit")), (String::from("second"), Value::str("2-digit"))],
                        _ => alloc::vec![(String::from("year"), Value::str("numeric")), (String::from("month"), Value::str("numeric")), (String::from("day"), Value::str("numeric")), (String::from("hour"), Value::str("numeric")), (String::from("minute"), Value::str("2-digit")), (String::from("second"), Value::str("2-digit"))],
                    };
                    opts = Value::Obj(Rc::new(RefCell::new(o)));
                }
                self.intl_call(if name == "num.toLocale" { "intl.nf" } else { "intl.dtf" }, &loc, &opts, &alloc::vec![this.clone()], doc)?
            }
            "num.toPrecision" => {
                let p = arg(0).num().clamp(1.0, 21.0) as i32;
                let x = this.num();
                if x == 0.0 || !x.is_finite() {
                    Value::str(&num_str(x))
                } else {
                    let mut e = 0i32;
                    let mut a = x.abs();
                    while a >= 10.0 {
                        a /= 10.0;
                        e += 1;
                    }
                    while a < 1.0 {
                        a *= 10.0;
                        e -= 1;
                    }
                    let d = (p - 1 - e).max(0) as usize;
                    Value::str(&format!("{:.*}", d, x))
                }
            }
            "intl.nf" | "intl.dtf" | "intl.coll" | "intl.pr" | "intl.rtf" | "intl.lf" | "intl.ro" => {
                let Value::Obj(o) = &this else { return Ok(Value::Undef) };
                let loc = own(o, "\u{0}loc").map(|v| v.to_string()).unwrap_or_else(|| String::from("uz"));
                let opts = own(o, "\u{0}opts").unwrap_or(Value::Undef);
                self.intl_call(name, &loc, &opts, &a, doc)?
            }
            "ev.prevent" | "ev.stop" | "ev.stopImm" => {
                self.prevented = true;
                if let Value::Obj(o) = &this {
                    let cancel = own(o, "cancelable").is_none_or(|v| v.truthy());
                    let mut b = o.borrow_mut();
                    let mut setk = |k: &str| match b.iter_mut().find(|(x, _)| x == k) {
                        Some(s) => s.1 = Value::Bool(true),
                        None => b.push((String::from(k), Value::Bool(true))),
                    };
                    match name {
                        "ev.prevent" if cancel => setk("defaultPrevented"),
                        "ev.stop" => setk("\u{0}stop"),
                        "ev.stopImm" => {
                            setk("\u{0}stop");
                            setk("\u{0}stopi");
                        }
                        _ => {}
                    }
                }
                Value::Undef
            }
            "ev.path" => match &this {
                Value::Obj(o) => own(o, "\u{0}path").unwrap_or_else(|| Value::Arr(Rc::new(RefCell::new(Vec::new())))),
                _ => Value::Undef,
            },
            "et.listen" | "et.unlisten" => {
                if let Some(t) = Self::tgt_of(&this) {
                    if name == "et.listen" {
                        self.add_listener(t, &arg(0).to_string(), arg(1), arg(2));
                    } else {
                        self.remove_listener(t, &arg(0).to_string(), &arg(1), &arg(2));
                    }
                }
                Value::Undef
            }
            "et.dispatch" => {
                let Some(t) = Self::tgt_of(&this) else { return Ok(Value::Bool(true)) };
                let ev = arg(0);
                let Value::Obj(eo) = &ev else { return Err(err("TypeError: dispatchEvent Event obyektini kutadi")) };
                if let Some(s) = eo.borrow_mut().iter_mut().find(|(k, _)| k == "isTrusted") {
                    s.1 = Value::Bool(false);
                }
                let tv = match &this {
                    Value::Obj(o) if vel_bound(o).is_some() => Value::Elem(vel_bound(o).unwrap_or(0)),
                    v => v.clone(),
                };
                self.dispatch(t, &tv, &ev, doc)?;
                Value::Bool(!own(eo, "defaultPrevented").is_some_and(|v| v.truthy()))
            }
            "fetch" => {
                let id = self.next_id;
                self.next_id += 1;
                let p = new_prom();
                let url = arg(0).to_string();
                let (mut method, mut body) = (String::from("GET"), None);
                if let Value::Obj(o) = arg(1) {
                    for (k, v) in o.borrow().iter() {
                        match k.as_str() {
                            "method" => method = v.to_string().to_ascii_uppercase(),
                            "body" => body = Some(v.to_string()),
                            _ => {}
                        }
                    }
                }
                if self.fetch_out.len() + self.fetch_wait.len() < 16 {
                    self.fetch_out.push((id, method, url, body));
                    self.fetch_wait.push((id, p.clone()));
                } else {
                    self.settle(&p, false, Value::str("TypeError: fetch: juda köp sörov"));
                }
                Value::Promise(p)
            }
            "resp.text" => {
                let p = new_prom();
                self.settle(&p, true, this.clone());
                Value::Promise(p)
            }
            "resp.json" => {
                let p = new_prom();
                match json_parse(&this.to_string()) {
                    Some(v) => self.settle(&p, true, v),
                    None => self.settle(&p, false, Value::str("SyntaxError: JSON xato")),
                }
                Value::Promise(p)
            }
            "json.parse" => match json_parse(&arg(0).to_string()) {
                Some(v) => v,
                None => return Err(err("SyntaxError: JSON.parse: notöğri JSON")),
            },
            "prom.then" | "prom.catch" | "prom.finally" => {
                let Value::Promise(p) = &this else { return Ok(Value::Undef) };
                let (fo, fe) = match name {
                    "prom.then" => (arg(0), arg(1)),
                    "prom.catch" => (Value::Undef, arg(0)),
                    _ => (arg(0), arg(0)),
                };
                self.then(p, fo, fe)
            }
            "prom.res" | "prom.rej" => {
                if let Value::Promise(p) = &this {
                    if name == "prom.res" {
                        self.resolve(p, arg(0));
                    } else {
                        self.settle(p, false, arg(0));
                    }
                }
                Value::Undef
            }
            "Promise.resolve" | "Promise.reject" => {
                let p = new_prom();
                if name == "Promise.resolve" {
                    self.resolve(&p, arg(0));
                } else {
                    self.settle(&p, false, arg(0));
                }
                Value::Promise(p)
            }
            "Promise.all" => {
                // Faqat allaqaçon yeçilganlar uçun sodda variant
                let items = match arg(0) {
                    Value::Arr(x) => x.borrow().clone(),
                    _ => Vec::new(),
                };
                let p = new_prom();
                let mut out = Vec::new();
                let mut bad = None;
                for it in items {
                    match &it {
                        Value::Promise(q) => match q.borrow().state.clone() {
                            PState::Ok(v) => out.push(v),
                            PState::Err(e) => bad = Some(e),
                            PState::Pending => out.push(Value::Undef),
                        },
                        v => out.push(v.clone()),
                    }
                }
                match bad {
                    Some(e) => self.settle(&p, false, e),
                    None => self.settle(&p, true, Value::Arr(Rc::new(RefCell::new(out)))),
                }
                Value::Promise(p)
            }
            "encodeURIComponent" | "encodeURI" => Value::str(&url_encode(&arg(0).to_string(), name == "encodeURI")),
            "decodeURIComponent" | "decodeURI" => Value::str(&url_decode(&arg(0).to_string())),
            "usp.get" | "usp.has" => {
                let key = arg(0).to_string();
                let v = match &this {
                    Value::Obj(o) => o.borrow().iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()),
                    _ => None,
                };
                if name == "usp.has" { Value::Bool(v.is_some()) } else { v.unwrap_or(Value::Null) }
            }
            "__sl" => Value::Num(stack_left() as f64),
            "console.log" => {
                let s = a.iter().map(|v| match v {
                    Value::Arr(_) | Value::Obj(_) => json(v, 0),
                    _ => v.to_string(),
                }).collect::<Vec<_>>().join(" ");
                crate::println!("[js] {}", s);
                self.log.push(s);
                if self.log.len() > 200 {
                    self.log.remove(0);
                }
                Value::Undef
            }
            "alert" => {
                self.alerts.push(arg(0).to_string());
                Value::Undef
            }
            "confirm" => Value::Bool(true),
            "prompt" => arg(1),
            "setTimeout" | "setInterval" => {
                let ms = arg(1).num();
                let ms = if ms.is_nan() { 0 } else { ms.max(0.0) as u64 };
                let id = self.next_id;
                self.next_id += 1;
                if self.timers.len() < 64 {
                    self.timers.push(Timer { at: self.now + ms, every: if name == "setInterval" { Some(ms) } else { None }, f: arg(0), id, args: a.iter().skip(2).cloned().collect(), raf: false });
                }
                Value::Num(id as f64)
            }
            "requestAnimationFrame" => {
                let id = self.next_id;
                self.next_id += 1;
                if self.timers.len() < 128 {
                    self.timers.push(Timer { at: self.now + 16, every: None, f: arg(0), id, args: Vec::new(), raf: true });
                }
                Value::Num(id as f64)
            }
            "perf.now" => Value::Num(crate::timer::uptime_ms() as f64),
            "arr.empty" => Value::Arr(Rc::new(RefCell::new(Vec::new()))),
            "win.scrollTo" | "win.scrollBy" => {
                let y = match arg(0) {
                    Value::Obj(o) => own(&o, "top").map(|v| v.num()).unwrap_or(0.0),
                    _ => arg(1).num(),
                };
                let y = if y.is_finite() { y as f32 } else { 0.0 };
                let base = if name == "win.scrollBy" { self.scroll_req.unwrap_or(GEOM.lock().scroll) } else { 0.0 };
                self.scroll_req = Some((base + y).max(0.0));
                Value::Undef
            }
            "el.rect" | "el.rects" => {
                let (x, y, w, h) = as_el(&this).and_then(|i| el_rect(doc, i)).unwrap_or((0.0, 0.0, 0.0, 0.0));
                let sc = GEOM.lock().scroll;
                let r = rect_obj(x, y - sc, w, h);
                if name == "el.rects" { Value::Arr(Rc::new(RefCell::new(alloc::vec![r]))) } else { r }
            }
            "el.scrollIntoView" => {
                if let Some((_, y, _, _)) = as_el(&this).and_then(|i| el_rect(doc, i)) {
                    self.scroll_req = Some(y.max(0.0));
                }
                Value::Undef
            }
            "el.click" => {
                if let Some(i) = as_el(&this) {
                    let tv = Value::Elem(i);
                    let ev = new_event(alloc::vec![(String::from("type"), Value::str("click")), (String::from("bubbles"), Value::Bool(true)), (String::from("cancelable"), Value::Bool(true)), (String::from("isTrusted"), Value::Bool(false)), (String::from("\u{0}cls"), Value::str("MouseEvent"))], self.now);
                    self.dispatch(i, &tv, &ev, doc)?;
                }
                Value::Undef
            }
            "el.focus" | "el.blur" => {
                if let Some(i) = as_el(&this) {
                    let now = self.now;
                    if name == "el.focus" {
                        if doc.focused as usize != i {
                            self.focus_change(Some(i), doc, now);
                        }
                    } else if doc.focused as usize == i {
                        self.focus_change(None, doc, now);
                    }
                }
                Value::Undef
            }
            "xhr.open" => {
                if let Value::Obj(o) = &this {
                    let mut b = o.borrow_mut();
                    let mut set = |k: &str, v: Value| match b.iter_mut().find(|(x, _)| x == k) {
                        Some(s) => s.1 = v,
                        None => b.push((String::from(k), v)),
                    };
                    set("\u{0}method", Value::str(&arg(0).to_string().to_ascii_uppercase()));
                    set("\u{0}url", Value::str(&crate::net::http::join(&self.url, &arg(1).to_string())));
                    set("\u{0}async", Value::Bool(a.len() < 3 || arg(2).truthy()));
                    set("readyState", Value::Num(1.0));
                    set("status", Value::Num(0.0));
                    set("responseText", Value::str(""));
                }
                self.xhr_event(&this, "readystatechange", doc)?;
                Value::Undef
            }
            "xhr.send" => {
                let Value::Obj(o) = &this else { return Ok(Value::Undef) };
                if own(o, "readyState").map(|v| v.num()) != Some(1.0) {
                    return Err(err("InvalidStateError: avval open() çaqiring"));
                }
                let method = own(o, "\u{0}method").map(|v| v.to_string()).unwrap_or_else(|| String::from("GET"));
                let url = own(o, "\u{0}url").map(|v| v.to_string()).unwrap_or_default();
                let body = match arg(0) {
                    Value::Undef | Value::Null => None,
                    v => Some(v.to_string()),
                };
                let result = match self.fetch_hook {
                    Some(h) => h(&method, &url, body.as_deref()),
                    None => Err(String::from("tarmoq yöq")),
                };
                let mut b = o.borrow_mut();
                b.push((String::from("\u{0}result"), Value::Bool(true)));
                let mut set = |k: &str, v: Value| match b.iter_mut().find(|(x, _)| x == k) {
                    Some(s) => s.1 = v,
                    None => b.push((String::from(k), v)),
                };
                match result {
                    Ok((st, text, final_url)) => {
                        set("\u{0}ok", Value::Bool(true));
                        set("\u{0}st", Value::Num(st as f64));
                        set("\u{0}text", Value::str(&text));
                        set("responseURL", Value::str(&final_url));
                    }
                    Err(e) => {
                        set("\u{0}ok", Value::Bool(false));
                        set("\u{0}err", Value::str(&e));
                    }
                }
                drop(b);
                let is_async = own(o, "\u{0}async").is_none_or(|v| v.truthy());
                if is_async {
                    let id = self.next_id;
                    self.next_id += 1;
                    self.timers.push(Timer { at: self.now, every: None, f: Value::Native("xhr.finish", Box::new(this.clone())), id, args: Vec::new(), raf: false });
                } else {
                    self.native("xhr.finish", this.clone(), Vec::new(), doc)?;
                }
                Value::Undef
            }
            "xhr.finish" => {
                let Value::Obj(o) = &this else { return Ok(Value::Undef) };
                if own(o, "\u{0}aborted").is_some() {
                    return Ok(Value::Undef);
                }
                let ok = own(o, "\u{0}ok").is_some_and(|v| v.truthy());
                if ok {
                    let st = own(o, "\u{0}st").map(|v| v.num()).unwrap_or(200.0);
                    let text = own(o, "\u{0}text").map(|v| v.to_string()).unwrap_or_default();
                    let rt = own(o, "responseType").map(|v| v.to_string()).unwrap_or_default();
                    let resp = match rt.as_str() {
                        "json" => self.native("json.parse", Value::Undef, alloc::vec![Value::str(&text)], doc).unwrap_or(Value::Null),
                        "arraybuffer" => Value::Buf(Rc::new(RefCell::new(text.as_bytes().to_vec()))),
                        _ => Value::str(&text),
                    };
                    let stext = match st as u32 {
                        200 => "OK",
                        201 => "Created",
                        204 => "No Content",
                        301 => "Moved Permanently",
                        302 => "Found",
                        304 => "Not Modified",
                        400 => "Bad Request",
                        401 => "Unauthorized",
                        403 => "Forbidden",
                        404 => "Not Found",
                        500 => "Internal Server Error",
                        _ => "",
                    };
                    for (k, v) in [("status", Value::Num(st)), ("statusText", Value::str(stext)), ("readyState", Value::Num(4.0)), ("responseText", Value::str(if rt.is_empty() || rt == "text" { &text } else { "" })), ("response", resp)] {
                        self.put(&this, k, v, doc)?;
                    }
                    self.xhr_event(&this, "readystatechange", doc)?;
                    self.xhr_event(&this, "load", doc)?;
                } else {
                    self.put(&this, "readyState", Value::Num(4.0), doc)?;
                    self.xhr_event(&this, "readystatechange", doc)?;
                    self.xhr_event(&this, "error", doc)?;
                }
                self.xhr_event(&this, "loadend", doc)?;
                Value::Undef
            }
            "xhr.abort" => {
                if let Value::Obj(o) = &this {
                    o.borrow_mut().push((String::from("\u{0}aborted"), Value::Bool(true)));
                }
                self.put(&this, "readyState", Value::Num(0.0), doc)?;
                self.xhr_event(&this, "abort", doc)?;
                Value::Undef
            }
            "xhr.header" | "xhr.headers" => {
                let Value::Obj(o) = &this else { return Ok(Value::Null) };
                if own(o, "readyState").map(|v| v.num()) != Some(4.0) {
                    return Ok(if name == "xhr.header" { Value::Null } else { Value::str("") });
                }
                let text = own(o, "\u{0}text").map(|v| v.to_string()).unwrap_or_default();
                let t = text.trim_start();
                let ct = if t.starts_with('{') || t.starts_with('[') { "application/json" } else if t.starts_with('<') { "text/html; charset=utf-8" } else { "text/plain; charset=utf-8" };
                if name == "xhr.headers" {
                    Value::str(&format!("content-type: {}\r\ncontent-length: {}\r\n", ct, text.len()))
                } else {
                    match arg(0).to_string().to_ascii_lowercase().as_str() {
                        "content-type" => Value::str(ct),
                        "content-length" => Value::str(&format!("{}", text.len())),
                        _ => Value::Null,
                    }
                }
            }
            "ws.send" | "ws.close" => {
                let Value::Obj(o) = &this else { return Ok(Value::Undef) };
                let id = own(o, "\u{0}ws").map(|v| v.num() as usize).unwrap_or(usize::MAX);
                let Some(slot) = self.ws.get_mut(id) else { return Ok(Value::Undef) };
                if name == "ws.send" {
                    if slot.state == 0 {
                        return Err(err("InvalidStateError: WebSocket hali ulanmagan"));
                    }
                    if slot.state == 1 {
                        let (text, data) = match arg(0) {
                            Value::Buf(b) => (false, b.borrow().clone()),
                            Value::TArr(t) => (false, (0..t.len * if t.kind == TK_DV { 1 } else { ta_size(t.kind) }).map(|k| t.buf.borrow().get(t.off + k).copied().unwrap_or(0)).collect()),
                            v => (true, v.to_string().into_bytes()),
                        };
                        slot.out.push((text, data));
                    }
                } else if slot.state < 2 {
                    let code = if matches!(arg(0), Value::Undef) { 1000 } else { arg(0).num() as u16 };
                    slot.close_req = Some((code, arg(1).to_string().replace("undefined", "")));
                    slot.state = 2;
                    let o2 = slot.obj.clone();
                    self.put(&o2, "readyState", Value::Num(2.0), doc)?;
                }
                Value::Undef
            }
            "obs.observe" | "obs.unobserve" | "obs.disconnect" | "obs.take" => {
                let Value::Obj(o) = &this else { return Ok(Value::Undef) };
                let kind = own(o, "\u{0}obs").map(|v| v.to_string()).unwrap_or_default();
                let el = as_el(&arg(0));
                if kind == "MutationObserver" {
                    let Some(m) = self.mobs.iter_mut().find(|m| same_node(&m.obj, &this)) else { return Ok(Value::Undef) };
                    match name {
                        "obs.observe" => {
                            let Some(el) = el else { return Err(err("TypeError: observe() element kutadi")) };
                            let opt = |k: &str| matches!(&arg(1), Value::Obj(op) if own(op, k).is_some_and(|v| v.truthy()));
                            let filter: Vec<String> = match &arg(1) {
                                Value::Obj(op) => match own(op, "attributeFilter") {
                                    Some(Value::Arr(a)) => a.borrow().iter().map(|v| v.to_string().to_ascii_lowercase()).collect(),
                                    _ => Vec::new(),
                                },
                                _ => Vec::new(),
                            };
                            let attrs = opt("attributes") || opt("attributeOldValue") || !filter.is_empty();
                            m.targets.retain(|t| t.el != el);
                            m.targets.push(MoTarget { el, child: opt("childList"), attrs, chars: opt("characterData"), subtree: opt("subtree"), filter, old: opt("attributeOldValue") });
                        }
                        "obs.disconnect" => {
                            m.targets.clear();
                            m.records.clear();
                        }
                        "obs.take" => return Ok(Value::Arr(Rc::new(RefCell::new(core::mem::take(&mut m.records))))),
                        _ => {}
                    }
                } else {
                    let Some(g) = self.gobs.iter_mut().find(|g| same_node(&g.obj, &this)) else { return Ok(Value::Undef) };
                    match name {
                        "obs.observe" => {
                            if let Some(el) = el {
                                if !g.targets.iter().any(|t| t.0 == el) {
                                    g.targets.push((el, -1.0, -1.0));
                                }
                            }
                        }
                        "obs.unobserve" => g.targets.retain(|t| Some(t.0) != el),
                        "obs.disconnect" => g.targets.clear(),
                        _ => return Ok(Value::Arr(Rc::new(RefCell::new(Vec::new())))),
                    }
                }
                Value::Undef
            }
            "clearTimeout" | "clearInterval" | "cancelAnimationFrame" => {
                let id = arg(0).num() as u32;
                self.timers.retain(|t| t.id != id);
                Value::Undef
            }
            "parseInt" => {
                let s = arg(0).to_string();
                let t = s.trim();
                let radix = if matches!(arg(1), Value::Undef) { 10 } else { arg(1).num() as u32 };
                let (neg, t) = match t.strip_prefix('-') { Some(r) => (true, r), None => (false, t) };
                let t = if radix == 16 { t.trim_start_matches("0x") } else { t };
                let digits: String = t.chars().take_while(|c| c.is_digit(radix.clamp(2, 36))).collect();
                match u64::from_str_radix(&digits, radix.clamp(2, 36)) {
                    Ok(v) => Value::Num(if neg { -(v as f64) } else { v as f64 }),
                    Err(_) => Value::Num(f64::NAN),
                }
            }
            "parseFloat" => {
                let s = arg(0).to_string();
                let t = s.trim();
                let end = t.char_indices().find(|(k, c)| !(c.is_ascii_digit() || *c == '.' || (*k == 0 && (*c == '-' || *c == '+')))).map(|(k, _)| k).unwrap_or(t.len());
                Value::Num(parse_num(&t[..end]).unwrap_or(f64::NAN))
            }
            "isNaN" => Value::Bool(arg(0).num().is_nan()),
            "isFinite" => Value::Bool(arg(0).num().is_finite()),
            "num.isInteger" => Value::Bool({
                let n = arg(0).num();
                n.is_finite() && n == (n as i64) as f64
            }),
            "num.toFixed" => {
                let d = arg(0).num().clamp(0.0, 20.0) as usize;
                Value::str(&format!("{:.*}", d, this.num()))
            }
            "any.toString" => Value::str(&this.to_string()),
            "gen.next" | "gen.return" | "gen.throw" => {
                let Value::Gen(g) = &this else { return Ok(Value::Undef) };
                let mode = match name {
                    "gen.next" => 0,
                    "gen.throw" => 1,
                    _ => 2,
                };
                let is_async = g.is_async;
                let r = self.gen_resume(g, mode, arg(0), doc);
                if is_async {
                    let p = new_prom();
                    match r {
                        Ok((v, d)) => self.resolve(&p, iter_res(v, d)),
                        Err(Ctl::Throw(x)) => self.settle(&p, false, x),
                        Err(e) => return Err(e),
                    }
                    return Ok(Value::Promise(p));
                }
                let (v, d) = r?;
                iter_res(v, d)
            }
            "gen.self" => this.clone(),
            "big.toString" => match &this {
                Value::Big(b) => Value::str(&b.to_string_radix(if matches!(arg(0), Value::Undef) { 10 } else { arg(0).num() as u32 })),
                v => Value::str(&v.to_string()),
            },
            "big.asIntN" | "big.asUintN" => {
                // x mod 2^bits; asIntN — yuqori bit ishora sifatida
                use crate::bigint::Big;
                let bitsn = arg(0).num().clamp(0.0, 4096.0) as i64;
                let Value::Big(x) = arg(1) else { return Err(err("TypeError: BigInt kutilgan")) };
                let m = Big::from_i64(1).shl(bitsn);
                let (_, mut r) = x.divrem(&m).ok_or_else(|| err("asN"))?;
                if r.neg {
                    r = r.add(&m);
                }
                if name == "big.asIntN" && bitsn > 0 && r.cmp(&Big::from_i64(1).shl(bitsn - 1)).is_ge() {
                    r = r.sub(&m);
                }
                Value::Big(Rc::new(r))
            }
            "arr.iter" => {
                // massiv / satr iteratori: elementlar oldindan olinadi
                let items = self.iter_vals(&this, doc)?.unwrap_or_default();
                let o = Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("\u{0}items"), new_arr(items)), (String::from("\u{0}pos"), Value::Num(0.0))])));
                if let Value::Obj(oo) = &o {
                    oo.borrow_mut().push((String::from("next"), Value::Native("arr.iter.next", Box::new(o.clone()))));
                }
                o
            }
            "arr.iter.next" => {
                let Value::Obj(o) = &this else { return Ok(Value::Undef) };
                let pos = own(o, "\u{0}pos").map(|v| v.num() as usize).unwrap_or(0);
                let it = match own(o, "\u{0}items") {
                    Some(Value::Arr(a)) => a.borrow().get(pos).cloned(),
                    _ => None,
                };
                match it {
                    Some(v) => {
                        if let Some(slot) = o.borrow_mut().iter_mut().find(|(k, _)| k == "\u{0}pos") {
                            slot.1 = Value::Num((pos + 1) as f64);
                        }
                        iter_res(v, false)
                    }
                    None => iter_res(Value::Undef, true),
                }
            }
            "sym.for" => {
                let d = arg(0).to_string();
                Value::Sym(Rc::new((format!("\u{0}@for:{}", d), d)))
            }
            "sym.keyFor" => match arg(0) {
                Value::Sym(s) if s.0.starts_with("\u{0}@for:") => Value::str(&s.1),
                _ => Value::Undef,
            },
            "json.stringify" => Value::str(&json(&arg(0), 0)),
            "obj.keys" | "obj.values" | "obj.entries" if proxy_parts(&arg(0)).is_some() => {
                let o = arg(0);
                let ks = self.own_keys(&o, doc)?;
                let mut out = Vec::new();
                for k in ks {
                    out.push(match name {
                        "obj.keys" => Value::str(&k),
                        "obj.values" => self.get(&o, &k, doc)?,
                        _ => {
                            let v = self.get(&o, &k, doc)?;
                            new_arr(alloc::vec![Value::str(&k), v])
                        }
                    });
                }
                new_arr(out)
            }
            "refl.get" => {
                let k = key_of(&arg(1));
                self.get(&arg(0), &k, doc)?
            }
            "refl.set" => {
                let k = key_of(&arg(1));
                self.put_acc(&arg(0), &k, arg(2), doc)?;
                Value::Bool(true)
            }
            "refl.has" => {
                let k = key_of(&arg(1));
                Value::Bool(self.has_key(&arg(0), &k, doc)?)
            }
            "refl.ownKeys" => {
                let ks = self.own_keys(&arg(0), doc)?;
                new_arr(ks.iter().map(|k| key_val(k)).collect())
            }
            "refl.delete" => {
                let k = key_of(&arg(1));
                self.delete_key(&arg(0), &k, doc)?
            }
            "refl.apply" => {
                let args = self.iter_vals(&arg(2), doc)?.unwrap_or_default();
                self.call(&arg(0), args, arg(1), doc)?
            }
            "obj.defineProperty" => {
                // Object.defineProperty(o, k, {value | get | set})
                let (o, k, d) = (arg(0), key_of(&arg(1)), arg(2));
                let g = self.get(&d, "get", doc)?;
                let st = self.get(&d, "set", doc)?;
                if let Value::Obj(ob) = &o {
                    if !matches!(g, Value::Undef) || !matches!(st, Value::Undef) {
                        let mut b = ob.borrow_mut();
                        b.retain(|(n, _)| *n != k);
                        if !matches!(g, Value::Undef) {
                            b.push((format!("\u{0}get:{}", k), g));
                        }
                        if !matches!(st, Value::Undef) {
                            b.push((format!("\u{0}set:{}", k), st));
                        }
                    } else {
                        let v = self.get(&d, "value", doc)?;
                        self.put(&o, &k, v, doc)?;
                    }
                }
                o
            }
            "obj.defineProperties" => {
                let (o, ds) = (arg(0), arg(1));
                if let Value::Obj(dd) = &ds {
                    let items: Vec<(String, Value)> = dd.borrow().iter().filter(|(k, _)| !hidden(k)).cloned().collect();
                    for (k, d) in items {
                        self.native("obj.defineProperty", Value::Undef, alloc::vec![o.clone(), Value::str(&k), d], doc)?;
                    }
                }
                o
            }
            "obj.getOwnPropertyDescriptor" => {
                let (o, k) = (arg(0), key_of(&arg(1)));
                match &o {
                    Value::Obj(ob) => {
                        let g = own(ob, &format!("\u{0}get:{}", k));
                        let st = own(ob, &format!("\u{0}set:{}", k));
                        match (own(ob, &k), g, st) {
                            (Some(v), _, _) => Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("value"), v), (String::from("writable"), Value::Bool(true)), (String::from("enumerable"), Value::Bool(true)), (String::from("configurable"), Value::Bool(true))]))),
                            (None, g, s) if g.is_some() || s.is_some() => Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("get"), g.unwrap_or(Value::Undef)), (String::from("set"), s.unwrap_or(Value::Undef)), (String::from("enumerable"), Value::Bool(false)), (String::from("configurable"), Value::Bool(true))]))),
                            _ => Value::Undef,
                        }
                    }
                    _ => Value::Undef,
                }
            }
            "obj.getPrototypeOf" => match arg(0) {
                Value::Obj(o) => own(&o, K_PROTO).unwrap_or(Value::Null),
                _ => Value::Null,
            },
            "obj.freeze" | "obj.seal" => arg(0),
            "obj.isFrozen" => Value::Bool(false),
            "wref.deref" => match &this {
                Value::Obj(o) => own(o, K_WREF).unwrap_or(Value::Undef),
                _ => Value::Undef,
            },
            "structuredClone" => {
                let mut memo = Vec::new();
                self.clone_deep(&arg(0), &mut memo, 0)?
            }
            "obj.keys" | "obj.values" | "obj.entries" => match arg(0) {
                Value::Obj(o) => new_arr(o.borrow().iter().filter(|(k, _)| !hidden(k)).map(|(k, v)| match name {
                    "obj.keys" => Value::str(k),
                    "obj.values" => v.clone(),
                    _ => new_arr(alloc::vec![Value::str(k), v.clone()]),
                }).collect()),
                Value::Arr(x) => new_arr((0..x.borrow().len()).map(|i| Value::str(&num_str(i as f64))).collect()),
                _ => new_arr(Vec::new()),
            },
            "obj.has" => Value::Bool(matches!(&this, Value::Obj(o) if o.borrow().iter().any(|(k, _)| *k == arg(0).to_string()))),
            "arr.isArray" => Value::Bool(matches!(arg(0), Value::Arr(_))),
            "arr.from" => match arg(0) {
                c @ (Value::Gen(_) | Value::TArr(_)) => {
                    let items = self.iter_vals(&c, doc)?.unwrap_or_default();
                    let f = arg(1);
                    if matches!(f, Value::Undef) {
                        new_arr(items)
                    } else {
                        let mut v = Vec::new();
                        for (i, x) in items.into_iter().enumerate() {
                            v.push(self.call(&f, alloc::vec![x, Value::Num(i as f64)], Value::Undef, doc)?);
                        }
                        new_arr(v)
                    }
                }
                c @ Value::Obj(_) if coll_parts(&c).is_none() && !matches!(self.get(&c, SYM_ITER, doc)?, Value::Undef) => new_arr(self.iter_vals(&c, doc)?.unwrap_or_default()),
                Value::Arr(x) => new_arr(x.borrow().clone()),
                c if coll_parts(&c).is_some() => new_arr(iter_items(&c).unwrap_or_default()),
                Value::Str(s) => new_arr(s.chars().map(|c| Value::str(&c.to_string())).collect()),
                Value::Obj(o) => {
                    let n = o.borrow().iter().find(|(k, _)| k == "length").map(|(_, v)| v.num() as usize).unwrap_or(0).min(10000);
                    let f = arg(1);
                    let mut v = Vec::new();
                    for i in 0..n {
                        v.push(if matches!(f, Value::Undef) { Value::Undef } else { self.call(&f, alloc::vec![Value::Undef, Value::Num(i as f64)], Value::Undef, doc)? });
                    }
                    new_arr(v)
                }
                _ => new_arr(Vec::new()),
            },
            "date.now" => Value::Num(self.now_unix_ms()),
            "fn.call" => {
                let mut rest = a.clone();
                let t = if rest.is_empty() { Value::Undef } else { rest.remove(0) };
                self.call(&this, rest, t, doc)?
            }
            "fn.apply" => {
                let args = match arg(1) {
                    Value::Arr(x) => x.borrow().clone(),
                    _ => Vec::new(),
                };
                self.call(&this, args, arg(0), doc)?
            }
            "fn.bind" => this.clone(),
            "doc.byId" => match doc.find_id(&arg(0).to_string()) {
                Some(i) => Value::Elem(i),
                None => Value::Null,
            },
            "doc.query" | "doc.queryAll" | "doc.byClass" | "doc.byTag" => {
                let s = arg(0).to_string();
                let sel = match name {
                    "doc.byClass" => format!(".{}", s),
                    _ => s.clone(),
                };
                let mut found: Vec<usize> = match sel.strip_prefix('#').and_then(|id| doc.find_id(id)) {
                    Some(i) if !sel.contains(['.', ' ']) => alloc::vec![i],
                    _ => doc.query_all(&sel),
                };
                // element.querySelector — faqat uning avlodlari
                if let Value::Elem(root) = this {
                    found.retain(|&k| k != root && doc.within(k as u16, root as u16));
                }
                if name == "doc.query" {
                    found.first().map(|&i| Value::Elem(i)).unwrap_or(Value::Null)
                } else {
                    Value::Arr(Rc::new(RefCell::new(found.into_iter().map(Value::Elem).collect())))
                }
            }
            "doc.createText" => Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("__text"), Value::str(&arg(0).to_string()))]))),
            "doc.createFrag" => Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("__frag"), Value::Bool(true)), (String::from("__kids"), Value::Arr(Rc::new(RefCell::new(Vec::new()))))]))),
            "doc.createNS" => return self.native("doc.create", Value::Undef, alloc::vec![arg(1)], doc),
            "el.removeChild" => {
                if let Some(c) = as_el(&arg(0)) {
                    self.detach_obs(doc, c);
                }
                arg(0)
            }
            "el.insertBefore" | "el.replaceChild" | "el.prepend" | "el.before" | "el.after" | "el.replaceWith" | "el.replaceChildren" | "el.insAdjEl" | "el.insAdjText" => {
                let Some(me) = as_el(&this) else { return Ok(Value::Undef) };
                let parent_of = |doc: &Doc, k: usize| doc.elems.get(k).map(|e| e.parent).filter(|p| *p != crate::html::NO_EL && *p != crate::html::DETACHED).map(|p| p as usize);
                let next_of = |doc: &Doc, k: usize| parent_of(doc, k).and_then(|p| {
                    let ks = doc.kids(p);
                    ks.iter().position(|x| *x == k).and_then(|x| ks.get(x + 1).copied())
                });
                match name {
                    "el.insertBefore" => {
                        let before = as_el(&arg(1));
                        self.dom_insert(me, before, &arg(0), doc)?;
                        arg(0)
                    }
                    "el.replaceChild" => {
                        let old = as_el(&arg(1));
                        self.dom_insert(me, old, &arg(0), doc)?;
                        if let Some(o) = old {
                            self.detach_obs(doc, o);
                        }
                        arg(1)
                    }
                    "el.prepend" => {
                        let first = doc.kids(me).first().copied();
                        for x in a.iter() {
                            self.dom_insert(me, first, x, doc)?;
                        }
                        Value::Undef
                    }
                    "el.replaceChildren" => {
                        for k in doc.kids(me) {
                            self.detach_obs(doc, k);
                        }
                        if doc.kids(me).is_empty() {
                            doc.set_content(me, "", false);
                        }
                        for x in a.iter() {
                            self.dom_insert(me, None, x, doc)?;
                        }
                        Value::Undef
                    }
                    "el.insAdjEl" | "el.insAdjText" => {
                        let node = if name == "el.insAdjText" { Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("__text"), Value::str(&arg(1).to_string()))]))) } else { arg(1) };
                        match arg(0).to_string().to_ascii_lowercase().as_str() {
                            "beforebegin" => {
                                if let Some(p) = parent_of(doc, me) {
                                    self.dom_insert(p, Some(me), &node, doc)?;
                                }
                            }
                            "afterbegin" => {
                                let first = doc.kids(me).first().copied();
                                self.dom_insert(me, first, &node, doc)?;
                            }
                            "afterend" => {
                                if let Some(p) = parent_of(doc, me) {
                                    let nx = next_of(doc, me);
                                    self.dom_insert(p, nx, &node, doc)?;
                                }
                            }
                            _ => self.dom_insert(me, None, &node, doc)?,
                        }
                        arg(1)
                    }
                    _ => {
                        // before / after / replaceWith — ota içida
                        let Some(p) = parent_of(doc, me) else { return Ok(Value::Undef) };
                        let at = if name == "el.after" { next_of(doc, me) } else { Some(me) };
                        for x in a.iter() {
                            self.dom_insert(p, at, x, doc)?;
                        }
                        if name == "el.replaceWith" {
                            self.detach_obs(doc, me);
                        }
                        Value::Undef
                    }
                }
            }
            "el.cloneNode" => {
                let Some(me) = as_el(&this) else { return Ok(Value::Null) };
                let tag = doc.elems.get(me).map(|e| e.tag.clone()).unwrap_or_default();
                let html = if arg(0).truthy() {
                    doc.html_of(me, true)
                } else {
                    let full = doc.html_of(me, true);
                    let open = full.find('>').map(|k| &full[..=k]).unwrap_or("");
                    format!("{}</{}>", open, tag)
                };
                Value::Obj(Rc::new(RefCell::new(alloc::vec![
                    (String::from("__tag"), Value::str(&tag)),
                    (String::from("__html"), Value::str(&html)),
                ])))
            }
            "el.contains" => match (as_el(&this), as_el(&arg(0))) {
                (Some(me), Some(x)) => Value::Bool(doc.within(x as u16, me as u16)),
                _ => Value::Bool(false),
            },
            "el.hasKids" => Value::Bool(as_el(&this).is_some_and(|me| !doc.kids(me).is_empty() || !doc.text_of(me).is_empty())),
            "el.getAttr" => match as_el(&this).and_then(|me| doc.get_attr(me, &arg(0).to_string())) {
                Some(v) => Value::str(&v),
                None => Value::Null,
            },
            "el.hasAttr" => Value::Bool(as_el(&this).is_some_and(|me| doc.get_attr(me, &arg(0).to_string()).is_some())),
            "el.removeAttr" => {
                if let Some(me) = as_el(&this) {
                    self.set_attr_obs(doc, me, &arg(0).to_string(), None);
                }
                Value::Undef
            }
            "el.toggleAttr" => {
                let Some(me) = as_el(&this) else { return Ok(Value::Bool(false)) };
                let n = arg(0).to_string();
                let has = doc.get_attr(me, &n).is_some();
                let want = if a.len() > 1 { arg(1).truthy() } else { !has };
                self.set_attr_obs(doc, me, &n, if want { Some("") } else { None });
                Value::Bool(want)
            }
            "el.attrNames" => Value::Arr(Rc::new(RefCell::new(as_el(&this).map(|me| doc.attr_list(me).into_iter().map(|(n, _)| Value::str(&n)).collect()).unwrap_or_default()))),
            "el.closest" | "el.matches" => {
                let Some(me) = as_el(&this) else { return Ok(Value::Null) };
                let list = crate::css::parse_selector_list(&arg(0).to_string());
                if name == "el.matches" {
                    return Ok(Value::Bool(doc.el_matches(me, &list)));
                }
                let mut cur = me as u16;
                let mut n = 0;
                while cur != crate::html::NO_EL && cur != crate::html::DETACHED && n < 512 {
                    if doc.el_matches(cur as usize, &list) {
                        return Ok(Value::Elem(cur as usize));
                    }
                    cur = doc.elems.get(cur as usize).map(|e| e.parent).unwrap_or(crate::html::NO_EL);
                    n += 1;
                }
                Value::Null
            }
            "cl.replace" | "cl.item" | "cl.forEach" => {
                let Some(me) = as_el(&this) else { return Ok(Value::Undef) };
                let cls = doc.elems.get(me).map(|e| e.classes.clone()).unwrap_or_default();
                match name {
                    "cl.item" => cls.get(arg(0).num() as usize).map(|c| Value::str(c)).unwrap_or(Value::Null),
                    "cl.forEach" => {
                        let f = arg(0);
                        for (k, c) in cls.iter().enumerate() {
                            self.call(&f, alloc::vec![Value::str(c), Value::Num(k as f64)], Value::Undef, doc)?;
                        }
                        Value::Undef
                    }
                    _ => {
                        let (old, new) = (arg(0).to_string(), arg(1).to_string());
                        if !cls.contains(&old) {
                            return Ok(Value::Bool(false));
                        }
                        if let Some(e) = doc.elems.get_mut(me) {
                            for c in e.classes.iter_mut() {
                                if *c == old {
                                    *c = new.clone();
                                }
                            }
                            e.classes.dedup();
                        }
                        doc.restyle(me);
                        Value::Bool(true)
                    }
                }
            }
            n if n.starts_with("vel.") => return self.vel_native(n, &this, &a, doc),
            "doc.create" => {
                let tag = arg(0).to_string().to_ascii_lowercase();
                let o = Value::Obj(Rc::new(RefCell::new(alloc::vec![
                    (String::from("__tag"), Value::str(&tag)),
                    (String::from("className"), Value::str("")),
                    (String::from("id"), Value::str("")),
                ])));
                // custom element: prototip hozir, konstruktor — hujjatga qöşilganda
                if let Some((_, cls)) = self.ce_defs.iter().find(|(n, _)| *n == tag).cloned() {
                    let proto = self.get(&cls, "prototype", doc)?;
                    if let Value::Obj(x) = &o {
                        x.borrow_mut().push((String::from("\u{0}ce"), Value::Bool(true)));
                        x.borrow_mut().push((String::from("\u{0}cls"), cls));
                        x.borrow_mut().push((String::from(K_PROTO), proto));
                    }
                }
                o
            }
            "doc.importNode" => {
                let v = self.vel_or_clone(&arg(0), doc);
                clone_vel(&v)
            }
            "ce.upgrade" => {
                self.ce_scanned = 0;
                self.ce_upgrade_all(doc)?;
                Value::Undef
            }
            "ce.define" => {
                let name = arg(0).to_string().to_ascii_lowercase();
                if !name.contains('-') {
                    return Err(err("SyntaxError: custom element nomida '-' bölişi kerak"));
                }
                if self.ce_defs.iter().any(|(n, _)| *n == name) {
                    return Err(err(&format!("NotSupportedError: '{}' allaqaçon aniqlangan", name)));
                }
                self.ce_defs.push((name.clone(), arg(1)));
                self.ce_scanned = 0;
                self.ce_upgrade_all(doc)?;
                // kutayotgan whenDefined lar
                let w = core::mem::take(&mut self.ce_waits);
                for (n, p) in w {
                    if n == name {
                        self.resolve(&p, arg(1));
                    } else {
                        self.ce_waits.push((n, p));
                    }
                }
                Value::Undef
            }
            "ce.get" => {
                let name = arg(0).to_string().to_ascii_lowercase();
                self.ce_defs.iter().find(|(n, _)| *n == name).map(|(_, c)| c.clone()).unwrap_or(Value::Undef)
            }
            "ce.whenDefined" => {
                let name = arg(0).to_string().to_ascii_lowercase();
                let p = new_prom();
                match self.ce_defs.iter().find(|(n, _)| *n == name).cloned() {
                    Some((_, c)) => self.resolve(&p, c),
                    None => self.ce_waits.push((name, p.clone())),
                }
                Value::Promise(p)
            }
            "media.play" | "media.pause" | "media.load" | "media.seek" => {
                let i = as_el(&this).unwrap_or(usize::MAX);
                let p = new_prom();
                if let Some(m) = doc.videos.iter_mut().find(|v| v.el as usize == i) {
                    match name {
                        "media.play" => {
                            if m.ended {
                                m.seek = Some(0);
                                m.ended = false;
                            }
                            m.playing = true;
                        }
                        "media.pause" => m.playing = false,
                        "media.seek" => m.seek = Some((arg(0).num().max(0.0) * 1000.0) as u64),
                        _ => {
                            m.state = 0;
                            m.playing = false;
                            m.cur_ms = 0;
                        }
                    }
                    m.dirty = true;
                    let failed = m.state == 2 && name == "media.play";
                    if failed {
                        self.settle(&p, false, Value::str("NotSupportedError: video formati qöllanmaydi"));
                        return Ok(Value::Promise(p));
                    }
                }
                self.resolve(&p, Value::Undef);
                if name == "media.play" || name == "media.pause" {
                    Value::Promise(p)
                } else {
                    Value::Undef
                }
            }
            "media.canPlay" => {
                let t = arg(0).to_string().to_ascii_lowercase();
                Value::str(if t.contains("webm") && !t.contains("vp9") && !t.contains("av01") || t.contains("x-msvideo") || t.contains("avi") { "probably" } else if t.contains("ogg") { "maybe" } else { "" })
            }
            "el.attachShadow" => {
                let Some(h) = as_el(&this) else { return Ok(Value::Null) };
                if self.shadows.contains_key(&h) {
                    return Err(err("NotSupportedError: shadow root allaqaçon bor"));
                }
                let mode = match arg(0) {
                    Value::Obj(o) => own(&o, "mode").map(|v| v.to_string()).unwrap_or_else(|| String::from("open")),
                    _ => String::from("open"),
                };
                // yorug' DOM (slot lar uçun): bolalar (slot nomi, outerHTML) va matn
                let mut light: Vec<Value> = Vec::new();
                for k in doc.kids(h) {
                    let slot = doc.get_attr(k, "slot").unwrap_or_default();
                    light.push(Value::Arr(Rc::new(RefCell::new(alloc::vec![Value::str(&slot), Value::str(&doc.html_of(k, true))]))));
                }
                let text = doc.html_of(h, false);
                let sr = Value::Obj(Rc::new(RefCell::new(alloc::vec![
                    (String::from("\u{0}shadow"), Value::Num(h as f64)),
                    (String::from("mode"), Value::str(&mode)),
                    (String::from("\u{0}light"), Value::Arr(Rc::new(RefCell::new(light)))),
                    (String::from("\u{0}ltext"), Value::str(&text)),
                ])));
                self.shadows.insert(h, sr.clone());
                sr
            }
            "shadow.append" => {
                let Value::Obj(o) = &this else { return Ok(Value::Undef) };
                let h = own(o, "\u{0}shadow").map(|v| v.num() as usize).unwrap_or(0);
                let mut html = own(o, "\u{0}html").map(|v| v.to_string()).unwrap_or_default();
                for x in a.iter() {
                    match x {
                        Value::Elem(i) => html.push_str(&doc.html_of(*i, true)),
                        Value::Obj(vo) => {
                            let kind = vo.borrow().first().map(|(k, _)| k.clone()).unwrap_or_default();
                            if kind == "__frag" {
                                let kids = match obj_field(vo, "__kids") { Some(Value::Arr(k)) => k.borrow().clone(), _ => Vec::new() };
                                for k in kids.iter() {
                                    let mut binds = Vec::new();
                                    html.push_str(&strip_zv(&self.obj_html(k, &mut binds, doc)));
                                }
                            } else {
                                let mut binds = Vec::new();
                                html.push_str(&strip_zv(&self.obj_html(x, &mut binds, doc)));
                            }
                        }
                        v => html.push_str(&v.to_string().replace('&', "&amp;").replace('<', "&lt;")),
                    }
                }
                // bog'lanmagan bo'sh (void) elementlar "<hr></hr>" bölib çiqadi — yopuvçi teg kerak emas
                for t in ["hr", "br", "img", "input", "wbr", "source", "track", "col", "area", "embed", "meta", "link"] {
                    html = html.replace(&format!("</{}>", t), "");
                }
                self.shadow_set(h, &html, doc)?;
                arg(0)
            }
            "shadow.byId" => {
                let Value::Obj(o) = &this else { return Ok(Value::Null) };
                let h = own(o, "\u{0}shadow").map(|v| v.num() as usize).unwrap_or(0);
                let id = arg(0).to_string();
                (0..doc.elems.len()).find(|&k| k != h && doc.elems[k].id == id && doc.within(k as u16, h as u16)).map(Value::Elem).unwrap_or(Value::Null)
            }
            "el.append" => {
                let Some(target) = as_el(&this) else { return Ok(Value::Undef) };
                for x in a.iter() {
                    self.dom_insert(target, None, x, doc)?;
                }
                arg(0)
            }
            "el.insertHTML" => {
                let Some(me) = as_el(&this) else { return Ok(Value::Undef) };
                let html = arg(1).to_string();
                let p = doc.elems.get(me).map(|e| e.parent).filter(|p| *p != crate::html::NO_EL && *p != crate::html::DETACHED).map(|p| p as usize);
                match arg(0).to_string().to_ascii_lowercase().as_str() {
                    "beforebegin" => {
                        if let Some(p) = p {
                            doc.insert_html(p, Some(me), &html);
                        }
                    }
                    "afterbegin" => {
                        let first = doc.kids(me).first().copied();
                        if first.is_some() {
                            doc.insert_html(me, first, &html);
                        } else {
                            doc.append_into(me, &html);
                        }
                    }
                    "afterend" => {
                        if let Some(p) = p {
                            let ks = doc.kids(p);
                            let nx = ks.iter().position(|x| *x == me).and_then(|x| ks.get(x + 1).copied());
                            doc.insert_html(p, nx, &html);
                        }
                    }
                    _ => doc.append_into(me, &html),
                }
                if !self.ce_defs.is_empty() {
                    self.ce_upgrade_all(doc)?;
                }
                Value::Undef
            }
            "el.remove" => {
                if let Some(i) = as_el(&this) {
                    self.detach_obs(doc, i);
                }
                Value::Undef
            }
            "el.getContext" => {
                let Value::Elem(i) = this else { return Ok(Value::Null) };
                let kind = arg(0).to_string();
                if kind != "2d" {
                    return Ok(Value::Null);
                }
                let Some(n) = doc.canvases.iter().position(|c| c.el as usize == i) else { return Ok(Value::Null) };
                if let Some((_, v)) = self.ctxs.iter().find(|(k, _)| *k == n) {
                    return Ok(v.clone());
                }
                let st = |v: &str| Value::str(v);
                let ctx = Value::Obj(Rc::new(RefCell::new(alloc::vec![
                    (String::from("__cv"), Value::Num(n as f64)),
                    (String::from("canvas"), Value::Elem(i)),
                    (String::from("fillStyle"), st("#000000")),
                    (String::from("strokeStyle"), st("#000000")),
                    (String::from("lineWidth"), Value::Num(1.0)),
                    (String::from("font"), st("10px sans-serif")),
                    (String::from("textAlign"), st("start")),
                    (String::from("textBaseline"), st("alphabetic")),
                    (String::from("globalAlpha"), Value::Num(1.0)),
                ])));
                self.ctxs.push((n, ctx.clone()));
                ctx
            }
            n if n.starts_with("cv.") => return Ok(canvas_call(n, &this, &a, doc)),
            "el.setAttr" => {
                if let Some(i) = as_el(&this) {
                    self.set_attr_obs(doc, i, &arg(0).to_string(), Some(&arg(1).to_string()));
                }
                Value::Undef
            }
            "cl.add" | "cl.remove" | "cl.toggle" | "cl.contains" => {
                let Value::Elem(i) = this else { return Ok(Value::Undef) };
                if name != "cl.contains" && !self.mobs.is_empty() {
                    let old = doc.get_attr(i, "class");
                    self.mutated("attributes", i, &[], &[], Some("class"), old, doc);
                }
                let c = arg(0).to_string();
                let Some(e) = doc.elems.get_mut(i) else { return Ok(Value::Undef) };
                let has = e.classes.contains(&c);
                let r = match name {
                    "cl.contains" => return Ok(Value::Bool(has)),
                    "cl.add" => {
                        if !has {
                            e.classes.push(c);
                        }
                        true
                    }
                    "cl.remove" => {
                        e.classes.retain(|x| *x != c);
                        false
                    }
                    _ => {
                        if has {
                            e.classes.retain(|x| *x != c);
                        } else {
                            e.classes.push(c);
                        }
                        !has
                    }
                };
                doc.restyle(i);
                Value::Bool(r)
            }
            "ls.get" => ls().iter().find(|(o, k, _)| *o == origin(&self.url) && *k == arg(0).to_string()).map(|(_, _, v)| Value::str(v)).unwrap_or(Value::Null),
            "ls.set" => {
                ls_set(&self.url, &arg(0).to_string(), &arg(1).to_string());
                Value::Undef
            }
            "ls.remove" => {
                let (o, k) = (origin(&self.url), arg(0).to_string());
                ls().retain(|(oo, kk, _)| !(*oo == o && *kk == k));
                ls_save();
                Value::Undef
            }
            "ls.clear" => {
                let o = origin(&self.url);
                ls().retain(|(oo, _, _)| *oo != o);
                ls_save();
                Value::Undef
            }
            "doc.write" => {
                let s: String = a.iter().map(|v| v.to_string()).collect();
                doc.append_html(&s);
                Value::Undef
            }
            "el.listen" => {
                if let Some(i) = as_el(&this) {
                    self.add_listener(i, &arg(0).to_string(), arg(1), arg(2));
                }
                Value::Undef
            }
            n if n.starts_with("Math.") => math(n, &a),
            "str.match" | "str.matchAll" | "str.search" => return self.str_re(name, &this, &a, doc),
            "str.replace" | "str.replaceAll" | "str.split" if is_re(&arg(0)) || matches!(arg(1), Value::Func(..) | Value::Native(..)) => return self.str_re(name, &this, &a, doc),
            n if n.starts_with("re.") || n.starts_with("map.") => return self.re_map_native(n, &this, &a, doc),
            n if n.starts_with("str.") => str_call(n, &this, &a),
            n if n.starts_with("date.") => date_call(n, &this),
            n if n.starts_with("arr.") => {
                let x = arr_of(&this);
                match n {
                    "arr.push" => {
                        x.borrow_mut().extend(a.iter().cloned());
                        Value::Num(x.borrow().len() as f64)
                    }
                    "arr.pop" => x.borrow_mut().pop().unwrap_or(Value::Undef),
                    "arr.shift" => {
                        let mut b = x.borrow_mut();
                        if b.is_empty() { Value::Undef } else { b.remove(0) }
                    }
                    "arr.unshift" => {
                        let mut b = x.borrow_mut();
                        for (k, v) in a.iter().enumerate() {
                            b.insert(k, v.clone());
                        }
                        Value::Num(b.len() as f64)
                    }
                    "arr.join" => {
                        let sep = if matches!(arg(0), Value::Undef) { String::from(",") } else { arg(0).to_string() };
                        Value::str(&x.borrow().iter().map(|v| if matches!(v, Value::Undef | Value::Null) { String::new() } else { v.to_string() }).collect::<Vec<_>>().join(&sep))
                    }
                    "arr.indexOf" | "arr.includes" => {
                        let t = arg(0);
                        let p = x.borrow().iter().position(|v| strict_eq(v, &t));
                        if n == "arr.includes" { Value::Bool(p.is_some()) } else { Value::Num(p.map(|p| p as f64).unwrap_or(-1.0)) }
                    }
                    "arr.slice" => {
                        let b = x.borrow();
                        let (s, e) = slice_range(b.len(), &arg(0), &arg(1));
                        new_arr(b[s..e].to_vec())
                    }
                    "arr.splice" => {
                        let mut b = x.borrow_mut();
                        let len = b.len();
                        let (s, _) = slice_range(len, &arg(0), &Value::Undef);
                        let cnt = if matches!(arg(1), Value::Undef) { len - s } else { (arg(1).num().max(0.0) as usize).min(len - s) };
                        let removed: Vec<Value> = b.drain(s..s + cnt).collect();
                        for (k, v) in a.iter().skip(2).enumerate() {
                            b.insert(s + k, v.clone());
                        }
                        new_arr(removed)
                    }
                    "arr.reverse" => {
                        x.borrow_mut().reverse();
                        this.clone()
                    }
                    "arr.concat" => {
                        let mut v = x.borrow().clone();
                        for o in &a {
                            match o {
                                Value::Arr(y) => v.extend(y.borrow().iter().cloned()),
                                o => v.push(o.clone()),
                            }
                        }
                        new_arr(v)
                    }
                    "arr.sort" => {
                        let mut v = x.borrow().clone();
                        let f = arg(0);
                        // qöşib saralaş (barqaror), solişturgiç bilan yoki satr sifatida
                        for i in 1..v.len() {
                            let mut j = i;
                            while j > 0 {
                                let gt = if matches!(f, Value::Undef) {
                                    v[j - 1].to_string() > v[j].to_string()
                                } else {
                                    self.call(&f, alloc::vec![v[j - 1].clone(), v[j].clone()], Value::Undef, doc)?.num() > 0.0
                                };
                                if !gt {
                                    break;
                                }
                                v.swap(j - 1, j);
                                j -= 1;
                            }
                        }
                        *x.borrow_mut() = v;
                        this.clone()
                    }
                    _ => {
                        // Funksiya qabul qiluvçilar
                        let f = arg(0);
                        let items = x.borrow().clone();
                        let mut acc = if n == "arr.reduce" {
                            if a.len() > 1 { Some(arg(1)) } else { None }
                        } else {
                            None
                        };
                        let mut out = Vec::new();
                        for (i, v) in items.iter().enumerate() {
                            if n == "arr.reduce" {
                                acc = Some(match acc {
                                    None => v.clone(),
                                    Some(p) => self.call(&f, alloc::vec![p, v.clone(), Value::Num(i as f64)], Value::Undef, doc)?,
                                });
                                continue;
                            }
                            let r = self.call(&f, alloc::vec![v.clone(), Value::Num(i as f64), this.clone()], Value::Undef, doc)?;
                            match n {
                                "arr.map" => out.push(r),
                                "arr.filter" => {
                                    if r.truthy() {
                                        out.push(v.clone());
                                    }
                                }
                                "arr.find" if r.truthy() => return Ok(v.clone()),
                                "arr.findIndex" if r.truthy() => return Ok(Value::Num(i as f64)),
                                "arr.some" if r.truthy() => return Ok(Value::Bool(true)),
                                "arr.every" if !r.truthy() => return Ok(Value::Bool(false)),
                                _ => {}
                            }
                        }
                        match n {
                            "arr.map" | "arr.filter" => new_arr(out),
                            "arr.reduce" => acc.unwrap_or(Value::Undef),
                            "arr.findIndex" => Value::Num(-1.0),
                            "arr.some" => Value::Bool(false),
                            "arr.every" => Value::Bool(true),
                            _ => Value::Undef,
                        }
                    }
                }
            }
            _ => Value::Undef,
        })
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

#[cold]
#[inline(never)]
fn undefined_err(n: &str) -> Ctl {
    err(&format!("{} aniqlanmagan", n))
}

#[cold]
#[inline(never)]
fn member_err(ov: &Value, k: &str) -> Ctl {
    err(&format!("{} ning '{}' xossasini öqib bölmaydi", ov.to_string(), k))
}

/// Joriy yadro stekida qolgan joy (bayt). Steklar 64 KiB oynalarda, pastki 4 KiB — qörğon.
#[cfg(target_arch = "aarch64")]
fn stack_left() -> usize {
    let sp: usize;
    unsafe { core::arch::asm!("mov {}, sp", out(reg) sp) };
    // generator korutinasi: stek pastki çegarasi aniq ma'lum
    let lo = crate::coro::STACK_LO.load(core::sync::atomic::Ordering::Relaxed);
    if lo != 0 && sp > lo && sp <= lo + crate::coro::STACK {
        return (sp - lo).saturating_sub(0x1000);
    }
    (sp & 0xffff).saturating_sub(0x1000)
}

#[cfg(not(target_arch = "aarch64"))]
fn stack_left() -> usize {
    usize::MAX
}

/// Rekursiya çuqurligi sinovi: bitta JS çaqiruvi qança stek oladi (bayt).
pub fn stack_per_call() -> usize {
    let before = stack_left();
    let mut e = Engine::new();
    let mut doc = Doc::empty();
    let _ = e.run("function d(n) { if (n > 0) { d(n - 1); } else { __m = __sl(); } } d(8);", &mut doc, 0);
    let after = e.lookup(&e.globals.clone(), "__m").map(|v| v.num() as usize).unwrap_or(before);
    before.saturating_sub(after) / 8
}

fn gfx_w() -> usize {
    crate::gfx::size().0
}
fn gfx_h() -> usize {
    crate::gfx::size().1
}

/// localStorage: (manba, kalit, qiymat). `~/.zamin/localstorage` ga saqlanadi —
/// qayta yuklanişdan keyin ham qoladi.
static LS: crate::sync::SpinLock<Vec<(String, String, String)>> = crate::sync::SpinLock::new(Vec::new());
static LS_DISK: crate::net::webstore::Persist = crate::net::webstore::Persist::new("localstorage");

/// Omborga kiriş (joriy foydalanuvçining fayli bilan moslangan holda).
fn ls() -> crate::sync::SpinLockGuard<'static, Vec<(String, String, String)>> {
    LS_DISK.sync(&LS);
    LS.lock()
}

fn ls_save() {
    LS_DISK.save(&LS);
}

/// Manba (origin): "sxema://host" yoki ichki/mahalliy sahifalar uçun "zamin".
fn origin(url: &str) -> String {
    match url.split_once("://") {
        Some((sc, rest)) if sc != "zamin" => format!("{}://{}", sc, rest.split('/').next().unwrap_or("")),
        _ => String::from("zamin"),
    }
}

fn ls_set(url: &str, k: &str, v: &str) {
    let o = origin(url);
    {
        let mut ls = ls();
        match ls.iter().position(|(oo, kk, _)| *oo == o && kk == k) {
            Some(i) if ls[i].2 == v => return,
            Some(i) => ls[i].2 = String::from(v),
            None if ls.len() < 2000 => ls.push((o, String::from(k), String::from(v))),
            None => return,
        }
    }
    ls_save();
}

/// URL kodlaş (UTF-8 baytlar %XX).
pub fn url_encode(s: &str, keep_reserved: bool) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        let c = b as char;
        if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) || (keep_reserved && ";,/?:@&=+$#".contains(c)) {
            out.push(c);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// URL dan yeçiş (%XX va + → bo'şliq).
pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(core::str::from_utf8(&b[i + 1..(i + 3).min(b.len())]).unwrap_or("zz"), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// JSON tahlilçisi → JS qiymatlari.
pub fn json_parse(src: &str) -> Option<Value> {
    fn ws(b: &[u8], i: &mut usize) {
        while *i < b.len() && b[*i].is_ascii_whitespace() {
            *i += 1;
        }
    }
    fn string(b: &[u8], i: &mut usize) -> Option<String> {
        if b.get(*i) != Some(&b'"') {
            return None;
        }
        *i += 1;
        let mut out: Vec<u8> = Vec::new();
        while *i < b.len() && b[*i] != b'"' {
            if b[*i] == b'\\' && *i + 1 < b.len() {
                *i += 1;
                match b[*i] {
                    b'n' => out.push(b'\n'),
                    b't' => out.push(b'\t'),
                    b'r' => out.push(b'\r'),
                    b'b' | b'f' => {}
                    b'u' if *i + 4 < b.len() => {
                        let h = core::str::from_utf8(&b[*i + 1..*i + 5]).ok()?;
                        let c = char::from_u32(u32::from_str_radix(h, 16).ok()?).unwrap_or('?');
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                        *i += 4;
                    }
                    x => out.push(x),
                }
                *i += 1;
                continue;
            }
            out.push(b[*i]);
            *i += 1;
        }
        *i += 1;
        Some(String::from_utf8_lossy(&out).into_owned())
    }
    fn val(b: &[u8], i: &mut usize, depth: usize) -> Option<Value> {
        if depth > 64 {
            return None;
        }
        ws(b, i);
        match *b.get(*i)? {
            b'{' => {
                *i += 1;
                let mut o = Vec::new();
                ws(b, i);
                if b.get(*i) == Some(&b'}') {
                    *i += 1;
                    return Some(Value::Obj(Rc::new(RefCell::new(o))));
                }
                loop {
                    ws(b, i);
                    let k = string(b, i)?;
                    ws(b, i);
                    if b.get(*i) != Some(&b':') {
                        return None;
                    }
                    *i += 1;
                    let v = val(b, i, depth + 1)?;
                    o.push((k, v));
                    ws(b, i);
                    match b.get(*i)? {
                        b',' => *i += 1,
                        b'}' => {
                            *i += 1;
                            return Some(Value::Obj(Rc::new(RefCell::new(o))));
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                *i += 1;
                let mut a = Vec::new();
                ws(b, i);
                if b.get(*i) == Some(&b']') {
                    *i += 1;
                    return Some(Value::Arr(Rc::new(RefCell::new(a))));
                }
                loop {
                    a.push(val(b, i, depth + 1)?);
                    ws(b, i);
                    match b.get(*i)? {
                        b',' => *i += 1,
                        b']' => {
                            *i += 1;
                            return Some(Value::Arr(Rc::new(RefCell::new(a))));
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => string(b, i).map(|s| Value::str(&s)),
            b't' if b[*i..].starts_with(b"true") => {
                *i += 4;
                Some(Value::Bool(true))
            }
            b'f' if b[*i..].starts_with(b"false") => {
                *i += 5;
                Some(Value::Bool(false))
            }
            b'n' if b[*i..].starts_with(b"null") => {
                *i += 4;
                Some(Value::Null)
            }
            _ => {
                let st = *i;
                while *i < b.len() && (b[*i].is_ascii_digit() || b"+-.eE".contains(&b[*i])) {
                    *i += 1;
                }
                let t = core::str::from_utf8(&b[st..*i]).ok()?;
                if t.is_empty() {
                    return None;
                }
                let toks = lex(t).ok()?;
                match toks.as_slice() {
                    [Tok::Num(n), Tok::Eof] => Some(Value::Num(*n)),
                    [Tok::P("-"), Tok::Num(n), Tok::Eof] => Some(Value::Num(-*n)),
                    _ => None,
                }
            }
        }
    }
    let b = src.as_bytes();
    let mut i = 0;
    let v = val(b, &mut i, 0)?;
    ws(b, &mut i);
    if i == b.len() { Some(v) } else { None }
}


fn slice_range(len: usize, a: &Value, b: &Value) -> (usize, usize) {
    let norm = |v: &Value, d: usize| -> usize {
        if matches!(v, Value::Undef) {
            return d;
        }
        let n = v.num();
        let n = if n.is_nan() { 0.0 } else { n };
        if n < 0.0 { (len as f64 + n).max(0.0) as usize } else { (n as usize).min(len) }
    };
    let s = norm(a, 0);
    let e = norm(b, len);
    (s, e.max(s))
}

fn strict_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Undef, Value::Undef) | (Value::Null, Value::Null) => true,
        (Value::Arr(x), Value::Arr(y)) => Rc::ptr_eq(x, y),
        (Value::Obj(x), Value::Obj(y)) => Rc::ptr_eq(x, y),
        (Value::Elem(x), Value::Elem(y)) => x == y,
        (Value::Host(x), Value::Host(y)) => x == y,
        (Value::Sym(x), Value::Sym(y)) => x.0 == y.0,
        (Value::Big(x), Value::Big(y)) => x == y,
        (Value::TArr(x), Value::TArr(y)) => Rc::ptr_eq(x, y),
        (Value::Buf(x), Value::Buf(y)) => Rc::ptr_eq(x, y),
        (Value::Gen(x), Value::Gen(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

fn loose_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Undef | Value::Null, Value::Undef | Value::Null) => true,
        (Value::Undef | Value::Null, _) | (_, Value::Undef | Value::Null) => false,
        (Value::Str(_), Value::Num(_)) | (Value::Num(_), Value::Str(_)) | (Value::Bool(_), _) | (_, Value::Bool(_)) => a.num() == b.num(),
        (Value::Big(x), Value::Num(n)) | (Value::Num(n), Value::Big(x)) => x.to_f64() == *n,
        (Value::Big(x), Value::Str(t)) | (Value::Str(t), Value::Big(x)) => crate::bigint::Big::parse(t).is_some_and(|y| **x == y),
        _ => strict_eq(a, b),
    }
}

/// BigInt amallari: ikkala qiymat ham BigInt (taqqoslaş — son bilan ham).
fn big_binop(op: &str, l: &Value, r: &Value) -> Option<Result<Value, Ctl>> {
    use crate::bigint::Big;
    let (a, b) = match (l, r) {
        (Value::Big(a), Value::Big(b)) => ((**a).clone(), (**b).clone()),
        (Value::Big(a), o) | (o, Value::Big(a)) if matches!(op, "<" | ">" | "<=" | ">=") => {
            let (x, y) = if matches!(l, Value::Big(_)) { (a.to_f64(), o.num()) } else { (o.num(), a.to_f64()) };
            return Some(Ok(Value::Bool(match op {
                "<" => x < y,
                ">" => x > y,
                "<=" => x <= y,
                _ => x >= y,
            })));
        }
        (Value::Big(_), Value::Str(_)) | (Value::Str(_), Value::Big(_)) if op == "+" => return None,
        (Value::Big(_), _) | (_, Value::Big(_)) if matches!(op, "+" | "-" | "*" | "/" | "%" | "**" | "&" | "|" | "^" | "<<" | ">>") => {
            return Some(Err(err("TypeError: BigInt va boşqa tur aralaşmaydi")));
        }
        _ => return None,
    };
    let big = |x: Big| Value::Big(Rc::new(x));
    Some(Ok(match op {
        "+" => big(a.add(&b)),
        "-" => big(a.sub(&b)),
        "*" => big(a.mul(&b)),
        "/" => match a.divrem(&b) {
            Some((q, _)) => big(q),
            None => return Some(Err(err("RangeError: BigInt nolga böliş"))),
        },
        "%" => match a.divrem(&b) {
            Some((_, r)) => big(r),
            None => return Some(Err(err("RangeError: BigInt nolga böliş"))),
        },
        "**" => match a.pow(&b) {
            Some(x) => big(x),
            None => return Some(Err(err("RangeError: BigInt darajasi"))),
        },
        "&" => big(a.bitop(&b, b'&')),
        "|" => big(a.bitop(&b, b'|')),
        "^" => big(a.bitop(&b, b'^')),
        "<<" => big(a.shl(b.to_f64() as i64)),
        ">>" => big(a.shr(b.to_f64() as i64)),
        "<" => Value::Bool(a.cmp(&b).is_lt()),
        ">" => Value::Bool(a.cmp(&b).is_gt()),
        "<=" => Value::Bool(a.cmp(&b).is_le()),
        ">=" => Value::Bool(a.cmp(&b).is_ge()),
        _ => return None,
    }))
}

/// Ikkilik amal (BigInt aralaşuvi xatosi bilan).
fn binop_r(op: &str, l: &Value, r: &Value) -> R {
    if matches!(l, Value::Big(_)) || matches!(r, Value::Big(_)) {
        if let Some(v) = big_binop(op, l, r) {
            return v;
        }
    }
    Ok(binop(op, l, r))
}

fn binop(op: &str, l: &Value, r: &Value) -> Value {
    match op {
        "+" => {
            if matches!(l, Value::Str(_) | Value::Arr(_) | Value::Obj(_) | Value::Date(_)) || matches!(r, Value::Str(_) | Value::Arr(_) | Value::Obj(_) | Value::Date(_)) {
                let mut s = l.to_string();
                s.push_str(&r.to_string());
                Value::str(&s)
            } else {
                Value::Num(l.num() + r.num())
            }
        }
        "-" => Value::Num(l.num() - r.num()),
        "*" => Value::Num(l.num() * r.num()),
        "/" => Value::Num(l.num() / r.num()),
        "%" => {
            let (a, b) = (l.num(), r.num());
            Value::Num(if b == 0.0 { f64::NAN } else { a - b * ((a / b) as i64) as f64 })
        }
        "**" => Value::Num(math_pow(l.num(), r.num())),
        "==" => Value::Bool(loose_eq(l, r)),
        "!=" => Value::Bool(!loose_eq(l, r)),
        "===" => Value::Bool(strict_eq(l, r)),
        "!==" => Value::Bool(!strict_eq(l, r)),
        "<" | ">" | "<=" | ">=" => {
            let res = if let (Value::Str(a), Value::Str(b)) = (l, r) {
                match op {
                    "<" => a < b,
                    ">" => a > b,
                    "<=" => a <= b,
                    _ => a >= b,
                }
            } else {
                let (a, b) = (l.num(), r.num());
                match op {
                    "<" => a < b,
                    ">" => a > b,
                    "<=" => a <= b,
                    _ => a >= b,
                }
            };
            Value::Bool(res)
        }
        "&" => Value::Num(((l.num() as i64 as i32) & (r.num() as i64 as i32)) as f64),
        "<<" => Value::Num((l.num() as i64 as i32).wrapping_shl(r.num() as i64 as u32 & 31) as f64),
        ">>" => Value::Num((l.num() as i64 as i32).wrapping_shr(r.num() as i64 as u32 & 31) as f64),
        ">>>" => Value::Num((l.num() as i64 as u32).wrapping_shr(r.num() as i64 as u32 & 31) as f64),
        "|" => Value::Num(((l.num() as i64 as i32) | (r.num() as i64 as i32)) as f64),
        "^" => Value::Num(((l.num() as i64 as i32) ^ (r.num() as i64 as i32)) as f64),
        "in" => Value::Bool(match r {
            Value::Obj(o) => o.borrow().iter().any(|(k, _)| *k == l.to_string()),
            Value::Arr(a) => (l.num() as usize) < a.borrow().len(),
            _ => false,
        }),
        "instanceof" if matches!(r, Value::Host(_)) => Value::Bool(match (l, r) {
            (Value::Undef | Value::Null | Value::Num(_) | Value::Str(_) | Value::Bool(_) | Value::Sym(_) | Value::Big(_), _) => false,
            (_, Value::Host("Object")) => true,
            (Value::Arr(_), Value::Host("Array")) => true,
            (Value::Date(_), Value::Host("Date")) => true,
            (Value::Promise(_), Value::Host("Promise")) => true,
            (Value::Buf(_), Value::Host("ArrayBuffer")) => true,
            (Value::TArr(t), Value::Host(h)) => ta_kind(h) == Some(t.kind) || (*h == "DataView" && t.kind == TK_DV),
            (Value::Obj(_), Value::Host("RegExp")) => is_re(l),
            (Value::Obj(_), Value::Host("Map")) => coll_parts(l).is_some_and(|c| c.0),
            (Value::Obj(_), Value::Host("Set")) => coll_parts(l).is_some_and(|c| !c.0),
            (Value::Func(..) | Value::Native(..), Value::Host("Function")) => true,
            (Value::Elem(_), Value::Host("Node" | "Element" | "HTMLElement" | "EventTarget")) => true,
            (Value::Obj(o), Value::Host(h)) if o.borrow().first().is_some_and(|(k, _)| k == "__tag") => matches!(*h, "Node" | "Element" | "HTMLElement" | "EventTarget"),
            (Value::Obj(o), Value::Host("EventTarget")) if o.borrow().first().is_some_and(|(k, _)| k == "\u{0}et") => true,
            (Value::Obj(o), Value::Host(h)) if o.borrow().first().is_some_and(|(k, _)| k == "\u{0}ev") => {
                let cls = own(o, "\u{0}cls").map(|v| v.to_string()).unwrap_or_else(|| String::from("Event"));
                *h == "Event" || cls == *h || (*h == "UIEvent" && matches!(cls.as_str(), "KeyboardEvent" | "MouseEvent" | "PointerEvent" | "InputEvent" | "FocusEvent" | "WheelEvent")) || (*h == "MouseEvent" && matches!(cls.as_str(), "PointerEvent" | "WheelEvent"))
            }
            _ => false,
        }),
        "instanceof" => Value::Bool({
            let target = match r {
                Value::Obj(c) if is_class(r) => own(c, "prototype"),
                _ => None,
            };
            let mut res = false;
            if let (Some(Value::Obj(t)), Value::Obj(o)) = (&target, l) {
                let mut cur = own(o, K_PROTO);
                for _ in 0..64 {
                    let Some(Value::Obj(p)) = cur else { break };
                    if Rc::ptr_eq(&p, t) {
                        res = true;
                        break;
                    }
                    cur = own(&p, K_PROTO);
                }
            }
            res
        }),
        _ => Value::Undef,
    }
}

fn math_pow(b: f64, e: f64) -> f64 {
    if e == (e as i32) as f64 {
        return powi(b, e as i32);
    }
    exp(e * ln(b))
}

/// Natural logarifm (qatorga yoyiş: 2·atanh).
fn ln(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    let (mut m, mut k) = (x, 0i32);
    while m >= 2.0 {
        m /= 2.0;
        k += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        k -= 1;
    }
    let z = (m - 1.0) / (m + 1.0);
    let (mut term, mut sum) = (z, 0.0);
    let z2 = z * z;
    let mut n = 1.0;
    while n < 60.0 {
        sum += term / n;
        term *= z2;
        n += 2.0;
    }
    2.0 * sum + k as f64 * core::f64::consts::LN_2
}

fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k = (x / core::f64::consts::LN_2) as i32;
    let r = x - k as f64 * core::f64::consts::LN_2;
    let (mut term, mut sum) = (1.0, 1.0);
    for i in 1..30 {
        term *= r / i as f64;
        sum += term;
    }
    sum * powi(2.0, k)
}

fn math_name(k: &str) -> &'static str {
    match k {
        "floor" => "Math.floor",
        "ceil" => "Math.ceil",
        "round" => "Math.round",
        "abs" => "Math.abs",
        "max" => "Math.max",
        "min" => "Math.min",
        "random" => "Math.random",
        "sqrt" => "Math.sqrt",
        "pow" => "Math.pow",
        "sin" => "Math.sin",
        "cos" => "Math.cos",
        "trunc" => "Math.trunc",
        "sign" => "Math.sign",
        _ => "noop",
    }
}

fn math(n: &str, a: &[Value]) -> Value {
    let x = a.first().map(|v| v.num()).unwrap_or(f64::NAN);
    let floor = |v: f64| {
        let t = v as i64 as f64;
        if t > v { t - 1.0 } else { t }
    };
    Value::Num(match n {
        "Math.floor" => floor(x),
        "Math.ceil" => -floor(-x),
        "Math.round" => floor(x + 0.5),
        "Math.trunc" => x as i64 as f64,
        "Math.abs" => x.abs(),
        "Math.sign" => if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 },
        "Math.max" => a.iter().map(|v| v.num()).fold(f64::NEG_INFINITY, |m, v| if v > m { v } else { m }),
        "Math.min" => a.iter().map(|v| v.num()).fold(f64::INFINITY, |m, v| if v < m { v } else { m }),
        "Math.random" => (crate::random::u64() >> 11) as f64 / (1u64 << 53) as f64,
        "Math.sqrt" => crate::image::vector::fsqrt(x as f32) as f64,
        "Math.pow" => math_pow(x, a.get(1).map(|v| v.num()).unwrap_or(f64::NAN)),
        "Math.sin" => crate::image::vector::sin(x as f32) as f64,
        "Math.cos" => crate::image::vector::cos(x as f32) as f64,
        _ => f64::NAN,
    })
}

fn str_method(k: &str) -> &'static str {
    match k {
        "toUpperCase" => "str.upper",
        "toLowerCase" => "str.lower",
        "indexOf" => "str.indexOf",
        "lastIndexOf" => "str.lastIndexOf",
        "includes" => "str.includes",
        "startsWith" => "str.startsWith",
        "endsWith" => "str.endsWith",
        "slice" => "str.slice",
        "substring" => "str.substring",
        "substr" => "str.substr",
        "split" => "str.split",
        "trim" => "str.trim",
        "trimStart" => "str.trimStart",
        "trimEnd" => "str.trimEnd",
        "replace" => "str.replace",
        "replaceAll" => "str.replaceAll",
        "repeat" => "str.repeat",
        "charAt" => "str.charAt",
        "charCodeAt" => "str.charCodeAt",
        "padStart" => "str.padStart",
        "padEnd" => "str.padEnd",
        "concat" => "str.concat",
        "match" => "str.match",
        "matchAll" => "str.matchAll",
        "search" => "str.search",
        "at" => "str.at",
        "codePointAt" => "str.charCodeAt",
        "localeCompare" => "str.localeCompare",
        _ => "any.toString",
    }
}

fn str_call(n: &str, this: &Value, a: &[Value]) -> Value {
    let s = this.to_string();
    let chars: Vec<char> = s.chars().collect();
    let sa = |k: usize| a.get(k).map(|v| v.to_string()).unwrap_or_default();
    let na = |k: usize| a.get(k).map(|v| v.num()).unwrap_or(f64::NAN);
    let cidx = |byte: usize| s[..byte].chars().count() as f64;
    match n {
        "str.upper" => Value::str(&s.to_uppercase()),
        "str.lower" => Value::str(&s.to_lowercase()),
        "str.indexOf" => Value::Num(s.find(&sa(0)).map(cidx).unwrap_or(-1.0)),
        "str.lastIndexOf" => Value::Num(s.rfind(&sa(0)).map(cidx).unwrap_or(-1.0)),
        "str.includes" => Value::Bool(s.contains(&sa(0))),
        "str.startsWith" => Value::Bool(s.starts_with(&sa(0))),
        "str.endsWith" => Value::Bool(s.ends_with(&sa(0))),
        "str.slice" | "str.substring" => {
            let (mut st, mut en) = slice_range(chars.len(), a.first().unwrap_or(&Value::Undef), a.get(1).unwrap_or(&Value::Undef));
            if n == "str.substring" && st > en {
                core::mem::swap(&mut st, &mut en);
            }
            Value::str(&chars[st..en.max(st)].iter().collect::<String>())
        }
        "str.substr" => {
            let (st, _) = slice_range(chars.len(), a.first().unwrap_or(&Value::Undef), &Value::Undef);
            let len = if a.len() > 1 { (na(1).max(0.0) as usize).min(chars.len() - st) } else { chars.len() - st };
            Value::str(&chars[st..st + len].iter().collect::<String>())
        }
        "str.split" => {
            let parts: Vec<Value> = if a.is_empty() {
                alloc::vec![Value::str(&s)]
            } else if sa(0).is_empty() {
                chars.iter().map(|c| Value::str(&c.to_string())).collect()
            } else {
                s.split(sa(0).as_str()).map(Value::str).collect()
            };
            Value::Arr(Rc::new(RefCell::new(parts)))
        }
        "str.trim" => Value::str(s.trim()),
        "str.trimStart" => Value::str(s.trim_start()),
        "str.trimEnd" => Value::str(s.trim_end()),
        "str.replace" => Value::str(&s.replacen(sa(0).as_str(), &sa(1), 1)),
        "str.replaceAll" => Value::str(&s.replace(sa(0).as_str(), &sa(1))),
        "str.repeat" => Value::str(&s.repeat(na(0).clamp(0.0, 10000.0) as usize)),
        "str.charAt" => Value::str(&chars.get(na(0).max(0.0) as usize).map(|c| c.to_string()).unwrap_or_default()),
        "str.charCodeAt" => Value::Num(chars.get(na(0).max(0.0) as usize).map(|c| *c as u32 as f64).unwrap_or(f64::NAN)),
        "str.padStart" | "str.padEnd" => {
            let w = na(0).max(0.0) as usize;
            let pad = if a.len() > 1 { sa(1) } else { String::from(" ") };
            let mut fill = String::new();
            while chars.len() + fill.chars().count() < w && !pad.is_empty() {
                fill.push_str(&pad);
            }
            let fill: String = fill.chars().take(w.saturating_sub(chars.len())).collect();
            Value::str(&if n == "str.padStart" { fill + &s } else { s + &fill })
        }
        "str.concat" => Value::str(&(s + &a.iter().map(|v| v.to_string()).collect::<String>())),
        "str.at" => {
            let k = na(0);
            let k = if k < 0.0 { chars.len() as f64 + k } else { k };
            if k < 0.0 { Value::Undef } else { chars.get(k as usize).map(|c| Value::str(&c.to_string())).unwrap_or(Value::Undef) }
        }
        "str.localeCompare" => Value::Num(match s.as_str().cmp(sa(0).as_str()) {
            core::cmp::Ordering::Less => -1.0,
            core::cmp::Ordering::Equal => 0.0,
            core::cmp::Ordering::Greater => 1.0,
        }),
        _ => Value::str(&s),
    }
}

fn date_method(k: &str) -> &'static str {
    match k {
        "getFullYear" => "date.year",
        "getMonth" => "date.month",
        "getDate" => "date.day",
        "getDay" => "date.wday",
        "getHours" => "date.hour",
        "getMinutes" => "date.min",
        "getSeconds" => "date.sec",
        "getMilliseconds" => "date.ms",
        "getTime" => "date.time",
        "toLocaleTimeString" => "date.ltime",
        "toLocaleDateString" => "date.ldate",
        _ => "date.str",
    }
}

fn date_call(n: &str, this: &Value) -> Value {
    let ms = this.num();
    let t = crate::time::local((ms / 1000.0) as u64);
    match n {
        "date.year" => Value::Num(t.year as f64),
        "date.month" => Value::Num(t.month as f64 - 1.0),
        "date.day" => Value::Num(t.day as f64),
        "date.wday" => {
            // 1970-01-01 — payşanba (4)
            let days = (ms / 86_400_000.0) as i64;
            Value::Num(((days + 4) % 7) as f64)
        }
        "date.hour" => Value::Num(t.hour as f64),
        "date.min" => Value::Num(t.minute as f64),
        "date.sec" => Value::Num(t.second as f64),
        "date.ms" => Value::Num((ms as u64 % 1000) as f64),
        "date.time" => Value::Num(ms),
        "date.ltime" => Value::str(&date_str(ms, 2)),
        "date.ldate" => Value::str(&date_str(ms, 1)),
        _ => Value::str(&date_str(ms, 0)),
    }
}

/// O'z-o'zini sinaş (yuklanişda): asosiy til imkoniyatlari.
fn cv_method(k: &str) -> &'static str {
    match k {
        "fillRect" => "cv.fillRect",
        "strokeRect" => "cv.strokeRect",
        "clearRect" => "cv.clearRect",
        "fillText" => "cv.fillText",
        "strokeText" => "cv.strokeText",
        "measureText" => "cv.measureText",
        "beginPath" => "cv.beginPath",
        "moveTo" => "cv.moveTo",
        "lineTo" => "cv.lineTo",
        "closePath" => "cv.closePath",
        "rect" => "cv.rect",
        "arc" => "cv.arc",
        "fill" => "cv.fill",
        "stroke" => "cv.stroke",
        _ => "noop", // save/restore/setTransform … — hozirça e'tiborsiz
    }
}

/// CanvasRenderingContext2D usullari. `this` — kontekst obyekti (holat: fillStyle, …).
fn canvas_call(name: &str, this: &Value, a: &[Value], doc: &mut Doc) -> Value {
    let Value::Obj(o) = this else { return Value::Undef };
    let prop = |k: &str| o.borrow().iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone()).unwrap_or(Value::Undef);
    let n = prop("__cv").num();
    let Some(cv) = (n >= 0.0).then(|| n as usize).and_then(|n| doc.canvases.get_mut(n)) else { return Value::Undef };
    let f = |k: usize| a.get(k).map(|v| v.num() as f32).unwrap_or(f32::NAN);
    let ga = {
        let g = prop("globalAlpha").num();
        if g.is_finite() { g.clamp(0.0, 1.0) as f32 } else { 1.0 }
    };
    let style = |k: &str| -> Option<(u32, u32)> {
        crate::canvas::parse_style(&prop(k).to_string()).map(|(c, al)| (c, (al as f32 * ga + 0.5) as u32))
    };
    let lw = {
        let w = prop("lineWidth").num() as f32;
        if w > 0.0 && w.is_finite() { w.min(500.0) } else { 1.0 }
    };
    match name {
        "cv.fillRect" => {
            if let Some((c, al)) = style("fillStyle") {
                cv.fill_rect(f(0), f(1), f(2), f(3), c, al);
            }
        }
        "cv.strokeRect" => {
            if let Some((c, al)) = style("strokeStyle") {
                cv.stroke_rect(f(0), f(1), f(2), f(3), lw, c, al);
            }
        }
        "cv.clearRect" => cv.clear_rect(f(0), f(1), f(2), f(3)),
        "cv.fillText" | "cv.strokeText" => {
            let k = if name == "cv.fillText" { "fillStyle" } else { "strokeStyle" };
            if let Some((c, al)) = style(k) {
                let txt = a.first().map(|v| v.to_string()).unwrap_or_default();
                let align = match prop("textAlign").to_string().as_str() {
                    "center" => 1,
                    "right" | "end" => 2,
                    _ => 0,
                };
                let base = match prop("textBaseline").to_string().as_str() {
                    "top" | "hanging" => 1,
                    "middle" => 2,
                    "bottom" | "ideographic" => 3,
                    _ => 0,
                };
                cv.fill_text(&txt, f(1), f(2), crate::canvas::font_px(&prop("font").to_string()), align, base, c, al);
            }
        }
        "cv.measureText" => {
            let txt = a.first().map(|v| v.to_string()).unwrap_or_default();
            let px = crate::canvas::font_px(&prop("font").to_string()).clamp(4, 200);
            return Value::Obj(Rc::new(RefCell::new(alloc::vec![(String::from("width"), Value::Num(crate::gfx::text_width(&txt, px) as f64))])));
        }
        "cv.beginPath" => cv.begin_path(),
        "cv.moveTo" => cv.move_to(f(0), f(1)),
        "cv.lineTo" => cv.line_to(f(0), f(1)),
        "cv.closePath" => cv.close_path(),
        "cv.rect" => cv.rect(f(0), f(1), f(2), f(3)),
        "cv.arc" => cv.arc(f(0), f(1), f(2), f(3), f(4), a.get(5).is_some_and(|v| v.truthy())),
        "cv.fill" => {
            if let Some((c, al)) = style("fillStyle") {
                cv.fill_path(c, al);
            }
        }
        "cv.stroke" => {
            if let Some((c, al)) = style("strokeStyle") {
                cv.stroke_path(lw, c, al);
            }
        }
        _ => {}
    }
    Value::Undef
}

/// <canvas> 2D: JS dan çizib, buferdagi piksellarni tekşiradi.
pub fn self_test_canvas() -> Result<usize, String> {
    let mut doc = crate::html::parse("<canvas id=c width=40 height=30></canvas>");
    let mut e = Engine::new();
    e.run(
        "const c = document.getElementById('c'); const x = c.getContext('2d');\
         x.fillStyle = '#ff0000'; x.fillRect(0, 0, 10, 10);\
         x.strokeStyle = 'rgb(0, 0, 255)'; x.lineWidth = 2; x.strokeRect(20, 2, 10, 10);\
         x.beginPath(); x.moveTo(0, 20); x.lineTo(39, 20); x.strokeStyle = '#00ff00'; x.stroke();\
         x.fillStyle = 'rgba(0,0,0,0.5)'; x.beginPath(); x.arc(30, 25, 4, 0, Math.PI * 2); x.fill();\
         x.fillStyle = '#000'; x.font = '12px sans-serif'; x.fillText('Hi', 2, 28);\
         window.__w = c.width + x.measureText('Hi').width;",
        &mut doc,
        0,
    )?;
    let cv = doc.canvases.first().ok_or("canvas buferi yaratilmadi")?;
    let at = |x: usize, y: usize| cv.px[y * cv.w + x];
    let mut n = 0;
    let mut chk = |ok: bool, what: &str| -> Result<(), String> {
        if !ok {
            return Err(format!("canvas: {}", what));
        }
        n += 1;
        Ok(())
    };
    chk(cv.w == 40 && cv.h == 30, "ölçam")?;
    chk(at(5, 5) == 0xffff0000, "fillRect")?;
    chk(at(15, 5) == 0, "şaffof fon")?;
    chk(at(20, 7) & 0xffffff == 0x0000ff && at(25, 7) == 0, "strokeRect")?;
    chk(at(10, 20) & 0x00ff00 == 0x00ff00 && at(10, 20) >> 24 > 100, "lineTo/stroke")?;
    let m = at(30, 25) >> 24;
    chk((110..=145).contains(&m), "arc/fill (rgba alfa)")?;
    chk((0..cv.w * cv.h).any(|k| k / cv.w >= 18 && k % cv.w < 16 && cv.px[k] >> 24 > 200 && cv.px[k] & 0xffffff == 0), "fillText")?;
    Ok(n)
}

/// Sinovlar uçun: kodni bajarib, oxirgi ifoda qiymatini satr qilib qaytaradi.
pub fn test_eval(code: &str) -> Result<String, String> {
    test_eval_doc(code, &mut Doc::empty())
}

/// Hujjat ustida bajariş (DOM sinovlari): oxirgi ifoda qiymati.
pub fn test_eval_doc(code: &str, doc: &mut Doc) -> Result<String, String> {
    let mut e = Engine::new();
    e.url = String::from("http://t.uz/");
    // oxirgi ifoda qiymatini oliş uçun: __r = (…)
    let prog = lex(code).and_then(|t| Parser { t, i: 0 }.program())?;
    let g = e.globals.clone();
    let mut last = Value::Undef;
    for f in &prog {
        if let Stmt::Fun(nm, d) = f {
            g.borrow_mut().vars.push((nm.clone(), Value::Func(d.clone(), g.clone())));
        }
    }
    for s in &prog {
        match s {
            Stmt::Expr(x) => {
                last = e.eval(x, &g, doc).map_err(|c| match c {
                    Ctl::Throw(v) => format!("bajarilmadi: {} ({})", code, v.to_string()),
                    _ => format!("bajarilmadi: {}", code),
                })?
            }
            Stmt::Try(..) => {
                // try ichidagi oxirgi ifoda: catch blokidagini olamiz
                if let Stmt::Try(_, Some((nm, cb)), _) = s {
                    let env = new_env(Some(g.clone()));
                    env.borrow_mut().vars.push((nm.clone(), Value::str("xato")));
                    if let Some(Stmt::Expr(x)) = cb.last() {
                        last = e.eval(x, &env, doc).map_err(|_| format!("bajarilmadi: {}", code))?;
                    }
                }
            }
            s => {
                e.exec(s, &g, doc).map_err(|_| format!("bajarilmadi: {}", code))?;
            }
        }
    }
    let mut e = e;
    e.drain(doc);
    Ok(last.to_string())
}

/// Hodisa sinovi: `setup` bajariladi, keyin GUI harakatlari (click #sel, key x, hover #sel,
/// focus #sel, blur, type #sel matn), oxirida `result` ifodasi qiymati.
pub fn test_events(html: &str, setup: &str, acts: &[(&str, &str)], result: &str) -> Result<String, String> {
    let mut doc = crate::html::parse(html);
    let mut e = Engine::new();
    e.url = String::from("http://t.uz/");
    e.run(setup, &mut doc, 0)?;
    let q = |doc: &Doc, sel: &str| doc.query_all(sel).first().copied();
    for (a, arg) in acts {
        match *a {
            "click" => {
                if let Some(el) = q(&doc, arg) {
                    e.click(el, &mut doc, 1);
                }
            }
            "hover" => {
                let el = if arg.is_empty() { usize::MAX } else { q(&doc, arg).unwrap_or(usize::MAX) };
                e.pointer_move(el, 5.0, 5.0, &mut doc, 1);
            }
            "key" => {
                let el = if doc.focused != crate::html::NO_EL { Some(doc.focused as usize) } else { None };
                let pd = e.key_event("keydown", el, arg, arg, false, false, &mut doc, 1);
                if pd {
                    e.log.push(String::from("prevented"));
                }
                e.key_event("keyup", el, arg, arg, false, false, &mut doc, 1);
            }
            "focus" => {
                let el = q(&doc, arg);
                e.focus_change(el, &mut doc, 1);
            }
            "blur" => e.focus_change(None, &mut doc, 1),
            "type" => {
                let (sel, txt) = arg.split_once(' ').unwrap_or((arg, ""));
                if let Some(el) = q(&doc, sel) {
                    if let Some(k) = doc.input_of(el) {
                        for ch in txt.chars() {
                            doc.inputs[k].value.push(ch);
                            e.fire(el, "input", &[], &mut doc, 1);
                        }
                    }
                }
            }
            "submit" => {
                if let Some(el) = q(&doc, arg) {
                    if e.submit(el, &mut doc, 1) {
                        e.log.push(String::from("submit-prevented"));
                    }
                }
            }
            _ => {}
        }
    }
    let prog = lex(result).and_then(|t| Parser { t, i: 0 }.program())?;
    let g = e.globals.clone();
    match prog.first() {
        Some(Stmt::Expr(x)) => e.eval(x, &g, &mut doc).map(|v| v.to_string()).map_err(|c| match c {
            Ctl::Throw(v) => v.to_string(),
            _ => String::from("?"),
        }),
        _ => Err(String::from("natija ifodasi yöq")),
    }
}

fn fake_fetch(method: &str, url: &str, body: Option<&str>) -> Result<(u16, String, String), String> {
    if url.contains("yoq") {
        return Ok((404, String::from("topilmadi"), String::from(url)));
    }
    if url.contains("xato") {
        return Err(String::from("ulanib bölmadi"));
    }
    if url.ends_with(".json") {
        return Ok((200, String::from("{\"a\":5,\"b\":[1,2]}"), String::from(url)));
    }
    Ok((200, format!("{} {}", method, body.unwrap_or("-")), String::from(url)))
}

/// Web API sinovi: soxta tarmoq, berilgan geometriya, bir necha taymer qadami.
pub fn test_webapi(html: &str, code: &str, geom: &[(&str, f32, f32, f32, f32)], scroll: f32, result: &str) -> Result<String, String> {
    let mut doc = crate::html::parse(html);
    let items: Vec<(u16, f32, f32, f32, f32)> = geom.iter().filter_map(|&(sel, x, y, w, h)| doc.query_all(sel).first().map(|&e| (e as u16, x, y, w, h))).collect();
    set_geom(items, 800.0, 600.0, scroll);
    let mut e = Engine::new();
    e.url = String::from("http://t.uz/app/");
    e.fetch_hook = Some(fake_fetch);
    e.run(code, &mut doc, 1000)?;
    let mut now = 1000;
    for _ in 0..6 {
        now += 20;
        e.tick(&mut doc, now);
        e.geom_tick(&mut doc, now);
    }
    let prog = lex(result).and_then(|t| Parser { t, i: 0 }.program())?;
    let g = e.globals.clone();
    let r = match prog.first() {
        Some(Stmt::Expr(x)) => e.eval(x, &g, &mut doc).map(|v| v.to_string()).map_err(|c| match c {
            Ctl::Throw(v) => v.to_string(),
            _ => String::from("?"),
        }),
        _ => Err(String::from("natija ifodasi yöq")),
    };
    set_geom(Vec::new(), 0.0, 0.0, 0.0);
    r
}

/// Modul testi: `mods` — (manzil, kod) oldindan yuklangan; `main` modul sifatida
/// bajariladi, natija — global `__r` qiymati.
pub fn test_modules(mods: &[(&str, &str)], main: &str) -> Result<String, String> {
    let mut e = Engine::new();
    e.url = String::from("http://t.uz/app/index.html");
    let mut doc = Doc::empty();
    for (u, c) in mods {
        e.mod_src.push((String::from(*u), String::from(*c)));
    }
    e.run_module(main, "http://t.uz/app/index.html", &mut doc, 0)?;
    Ok(e.lookup(&e.globals.clone(), "__r").unwrap_or(Value::Undef).to_string())
}

pub fn self_test() -> Result<usize, String> {
    let cases: &[(&str, &str)] = &[
        ("let [a, b = 5, ...r] = [1, undefined, 3, 4]; a + b + r.length", "8"),
        ("let {x, y: z, w = 9, ...o} = {x: 1, y: 2, p: 3, q: 4}; x + z + w + Object.keys(o).join('')", "12pq"),
        ("let a = 1, b = 2; [a, b] = [b, a]; '' + a + b", "21"),
        ("function f(a, b = a * 2, ...c) { return a + b + c.length; } f(3) + f(1, 1, 7, 7)", "13"),
        ("const g = ({n, m = 1}, [p]) => n * m + p; g({n: 4}, [6])", "10"),
        ("let s = ''; for (const [k, v] of [['a', 1], ['b', 2]]) s += k + v; s", "a1b2"),
        ("function t(x) { switch (x) { case 1: return 'bir'; case 2: case 3: return 'ikki'; default: return 'boşqa'; } } t(1) + t(3) + t(9)", "birikkiboşqa"),
        ("let n = 0; switch ('b') { case 'a': n += 1; case 'b': n += 2; case 'c': n += 4; break; case 'd': n += 8; } n", "6"),
        ("const k = 'nom'; const o = {[k + '1']: 5, ...{a: 1, nom1: 7}}; o.nom1 + o.a", "8"),
        ("let a = null; a ??= 4; let b = 0; b ||= 6; let c = 1; c &&= 3; a + b + c", "13"),
        ("let [, q] = 'xy'; const {length} = [1, 2, 3]; q + length", "y3"),
        ("class A { constructor(x) { this.x = x; } get dbl() { return this.x * 2; } inc() { this.x++; return this; } static of(v) { return new A(v); } } const a = A.of(4).inc(); a.x + a.dbl + (a instanceof A ? 'h' : 'y')", "15h"),
        ("class H { #n = 1; nom = 'hayvon'; ovoz() { return '...'; } tanit() { return this.nom + ':' + this.ovoz() + this.#n; } } class It extends H { constructor() { super(); this.nom = 'it'; } ovoz() { return 'vov+' + super.ovoz(); } } new It().tanit()", "it:vov+...1"),
        ("class P { static k = 3; set v(x) { this._v = x * 10; } get v() { return this._v; } } class Q extends P {} const q = new Q(); q.v = 2; q.v + Q.k + (q instanceof P) + typeof Q + Object.keys(q).length", "24function1"),
        ("class S { constructor() { this.t = 0; } yig(xs) { xs.forEach(x => { this.t += x; }); return this.t; } } new S().yig([1, 2, 3])", "6"),
        ("const o = { _a: 1, get a() { return this._a + 1; }, set a(v) { this._a = v; } }; o.a = 5; o.a + JSON.stringify({...new (class { x = 1; })()})", "6{\"x\":1}"),
        ("/^\\d{3}-\\d{2}$/.test('998-90') + ':' + 'a1b22c333'.match(/\\d+/g).join(',') + ':' + 'Ali Vali'.replace(/(\\w+) (\\w+)/, '$2 $1')", "true:1,22,333:Vali Ali"),
        ("'2026-12-04'.split(/-/).map(Number).reduce((a, b) => a + b, 0) + 'x'.repeat(2) + 'a, b,c'.split(/\\s*,\\s*/).length", "2042xx3"),
        ("'salom dunyo'.replace(/\\b\\w/g, c => c.toUpperCase()) + '|' + 'aXbX'.replaceAll('X', (m, i) => i)", "Salom Dunyo|a1b3"),
        ("const re = /o/g; let n = 0; while (re.exec('foo boo')) n++; n + '' + 'Zamin'.search(/m/) + [...'a1b2'.matchAll(/[a-z](\\d)/g)].map(m => m[1]).join('') + new RegExp('z+', 'i').test('ZZ')", "4212true"),
        ("const m = new Map([['a', 1]]); m.set('b', 2).set('a', 3); const st = new Set([1, 2, 2, 3]); st.add(1); let s = ''; for (const [k, v] of m) s += k + v; s + m.size + st.size + st.has(2) + [...st].join('') + m.get('zz')", "a3b223true123undefined"),
        ("async function f(x) { return x * 2; } let r = 0; f(21).then(v => { r = v; }); r", "0"),
        ("async function g() { const a = await Promise.resolve(5); const b = await new Promise(r => r(7)); return a + b; } let z = 0; g().then(v => { z = v; }); z", "0"),
        ("JSON.parse('{\"a\": [1, 2, {\"b\": \"x\"}], \"n\": -3.5}').a[2].b + JSON.parse('[1,2]').length", "x2"),
        ("JSON.stringify(JSON.parse('{\"k\":[true,null,\"s\"]}'))", "{\"k\":[true,null,\"s\"]}"),
        ("decodeURIComponent(encodeURIComponent('Salom dunyo & ş'))", "Salom dunyo & ş"),
        ("Math.max(...[3, 9, 4]) + String(1).padStart(3, '0')", "9001"),
        ("const p = x => String(x).padStart(2, '0'); p(7) + ':' + p(12)", "07:12"),
        ("1 + 2 * 3", "7"),
        ("'a' + 1 + 2", "a12"),
        ("let s = 0; for (let i = 1; i <= 10; i++) s += i; s", "55"),
        ("function f(n) { return n < 2 ? n : f(n - 1) + f(n - 2); } f(15)", "610"),
        ("[1,2,3].map(x => x * x).join('-')", "1-4-9"),
        ("let o = {a: 1, b: 'x'}; o.c = 3; Object.keys(o).length", "3"),
        ("`${2 + 3} ta`", "5 ta"),
        ("let a = []; a.push(3, 1, 2); a.sort((x, y) => x - y); a.join()", "1,2,3"),
        ("function mk() { let c = 0; return () => ++c; } let g = mk(); g(); g(); g()", "3"),
        ("'Salom Dunyo'.toUpperCase().split(' ')[1]", "DUNYO"),
        ("try { throw 'xato'; } catch (e) { 'ushlandi: ' + e }", "ushlandi: xato"),
        ("[1, 2, 3, 4].filter(x => x % 2 == 0).reduce((s, x) => s + x, 0)", "6"),
    ];
    let mut n = 0;
    for &(code, want) in cases {
        let got = test_eval(code)?;
        if got != want {
            return Err(format!("{} → {} (kutilgan {})", code, got, want));
        }
        n += 1;
    }
    Ok(n)
}
