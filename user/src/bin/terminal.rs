//! terminal — Zamin terminali (foydalanuvçi rejimida işlaydi).
//!
//!   dastur arg1 arg2          — dasturni işga tuşiriş (PATH böyiça qidiriladi)
//!   a | b | c                 — quvur: çiqiş keyingisining kirişiga
//!   dastur > fayl / >> fayl   — çiqişni faylga yoziş / qöşiş
//!   dastur &                  — fonda işlatiş
//!   a; b   a && b   a || b    — zanjir (ketma-ket / muvaffaqiyatda / xatoda)
//!   aks $?                    — oxirgi çiqiş kodi
//!   öqi *.txt  fayllar a?c    — glob: `*`, `?` (saralangan; mos kelmasa — özgarmaydi)
//!   Ctrl+C                    — oldingi plandagi dasturni töxtatiş
//!
//! Tizim buyruqlari (parol, tiklaş, öçir, jarayonlar...) yadroga uzatiladi:
//! terminal — yadro işga tuşirgan "işonçli" jarayon, uning dasturlari esa emas.
#![no_std]
#![no_main]

use zamin::abi::{INHERIT, OPEN_APPEND, OPEN_CREATE, OPEN_TRUNCATE};
use zamin::fs::{self, File};
use zamin::{String, Vec, format, matn, print, println, tr};

zamin::entry!(main);

/// Rangli çiqiş (ANSI SGR) yoqilganmi: grafik terminal `TERM=zamin-rang` beradi;
/// seriya konsolda oddiy matn qoladi.
static RANG: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// SGR ketma-ketligi — faqat rangli rejimda (aks holda böş satr).
fn sgr(code: &'static str) -> &'static str {
    if RANG.load(core::sync::atomic::Ordering::Relaxed) { code } else { "" }
}

/// Joriy buyruq xato çiqardimi (içki buyruqlarning çiqiş kodi uçun: 1 / 0).
static XATO: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Xato xabari — qizil rangda; buyruq çiqiş kodi 1 böladi.
macro_rules! xato {
    ($($arg:tt)*) => {{
        XATO.store(true, core::sync::atomic::Ordering::Relaxed);
        println!("{}{}{}", sgr("\x1b[31m"), format_args!($($arg)*), sgr("\x1b[0m"))
    }};
}

/// [uz, ru, en], qöşimça nomlar, yordam [uz, ru, en]
type Cmd = ([&'static str; 3], &'static [&'static str], [&'static str; 3]);

const BUILTINS: &[Cmd] = &[
    (["yordam", "помощь", "help"], &[], ["şu röyxat", "этот список", "this list"]),
    (["aks", "эхо", "echo"], &[], ["matnni çiqaradi", "выводит текст", "prints text"]),
    (["tozala", "очистить", "clear"], &[], ["ekranni tozalaş", "очистить экран", "clear the screen"]),
    (["fayllar", "файлы", "ls"], &[], ["papka tarkibi", "содержимое папки", "list a directory"]),
    (["öqi", "читать", "cat"], &["oqi"], ["faylni körsatiş", "показать файл", "show a file"]),
    (["yoz", "записать", "write"], &[], ["faylga yoziş: yoz fayl matn", "записать: записать файл текст", "write: write file text"]),
    (["papka", "папка", "mkdir"], &[], ["papka yaratiş", "создать папку", "create a directory"]),
    (["taşla", "удалить", "rm"], &["tashla"], ["fayl yoki böş papkani öçiriş", "удалить файл или пустую папку", "remove a file or empty directory"]),
    (["kir", "перейти", "cd"], &[], ["papkaga kiriş: kir Hujjatlar, kir ..", "перейти в папку: перейти ..", "change directory: cd .."]),
    (["joy", "где", "pwd"], &[], ["joriy papka", "текущая папка", "current directory"]),
    (["muhit", "окружение", "env"], &[], ["muhit özgaruvçisi: muhit NOM yoki muhit NOM=qiymat", "переменная: окружение ИМЯ=значение", "variable: env NAME or env NAME=value"]),
    (["örnat", "установить", "install"], &["ornat"], ["dasturni örnatiş: örnat fayl [nom]", "установить программу: установить файл [имя]", "install a program: install file [name]"]),
    (["işlat", "запуск", "run"], &["ishlat", "islat"], ["dasturni işga tuşiriş", "запустить программу", "run a program"]),
    (["ruxsat", "права", "chmod"], &[], ["ruxsatlar: ruxsat 600 fayl", "права: права 600 файл", "permissions: chmod 600 file"]),
    (["çeklangan", "песочница", "sandbox"], &["cheklangan"], ["dasturni qafasda (faqat joriy papka) işlatiş", "запустить в песочнице (только текущая папка)", "run sandboxed (current folder only)"]),
    (["signal", "сигнал", "signal"], &[], ["signal yuboriş: signal PID [raqam]", "послать сигнал: сигнал PID [номер]", "send a signal: signal PID [num]"]),
    (["nusxa", "копировать", "cp"], &["nusxala"], ["faylni nusxalaş: nusxa manba manzil", "копировать файл: копировать откуда куда", "copy a file: cp from to"]),
    (["köçir", "переместить", "mv"], &["kochir", "kocir"], ["köçiriş / nomini özgartiriş: köçir manba manzil", "переместить / переименовать: переместить откуда куда", "move / rename: mv from to"]),
    (["qidir", "искать", "grep"], &[], ["qatorlarda qidiriş: qidir [-i] [-n] naqsh fayl", "поиск в строках: искать [-i] [-n] образец файл", "search lines: grep [-i] [-n] pattern file"]),
    (["bosh", "начало", "head"], &[], ["birinçi qatorlar: bosh [-n N] fayl", "первые строки: начало [-n N] файл", "first lines: head [-n N] file"]),
    (["oxir", "конец", "tail"], &[], ["oxirgi qatorlar: oxir [-n N] fayl", "последние строки: конец [-n N] файл", "last lines: tail [-n N] file"]),
    (["hajm", "счёт", "wc"], &["счет"], ["qator, söz va baytlar soni: hajm fayl", "число строк, слов и байт: счёт файл", "line, word and byte count: wc file"]),
    (["çiqiş", "выход", "exit"], &["chiqish", "chiqiş", "ciqis"], ["çiqiş [kod] (qayta kiriş söraladi)", "выйти [код] (снова запросит вход)", "log out [code]"]),
    (["rang", "цвета", "colors"], &["ranglar"], ["16 rangli jadval (ANSI)", "таблица 16 цветов (ANSI)", "16-color table (ANSI)"]),
    (["rost", "истина", "true"], &[], ["heç narsa qilmaydi, kod 0", "ничего не делает, код 0", "do nothing, exit code 0"]),
    (["yolğon", "ложь", "false"], &["yolgon", "yolg'on"], ["heç narsa qilmaydi, kod 1", "ничего не делает, код 1", "do nothing, exit code 1"]),
    (["tarix", "история", "history"], &[], ["buyruqlar tarixi: tarix [N]; !! — oxirgisi, !N, !söz", "история команд: история [N]; !! — последняя, !N, !слово", "command history: history [N]; !! — last, !N, !word"]),
];

/// Yadroga uzatiladigan tizim buyruqlari
const ADMIN: &[Cmd] = &[
    (["haqida", "инфо", "about"], &[], ["tizim haqida", "о системе", "about the system"]),
    (["vaqt", "время", "uptime"], &[], ["işga tuşganidan beri", "время работы", "time since boot"]),
    (["xotira", "память", "mem"], &[], ["xotira holati", "состояние памяти", "memory status"]),
    (["dasturlar", "программы", "programs"], &[], ["örnatilgan dasturlar", "установленные программы", "installed programs"]),
    (["jarayonlar", "процессы", "ps"], &[], ["işlayotgan jarayonlar", "запущенные процессы", "running processes"]),
    (["tugat", "завершить", "kill"], &[], ["jarayonni tugatiş: tugat PID", "завершить процесс: завершить PID", "terminate: kill PID"]),
    (["kanallar", "каналы", "channels"], &[], ["Zamin kanallari", "каналы Zamin", "Zamin channels"]),
    (["til", "язык", "lang"], &[], ["tilni almaştiriş: uz, ru, en", "сменить язык: uz, ru, en", "change language: uz, ru, en"]),
    (["kimman", "кто", "whoami"], &[], ["joriy foydalanuvçi", "текущий пользователь", "current user"]),
    (["parol", "пароль", "passwd"], &[], ["parolni özgartiriş", "сменить пароль", "change password"]),
    (["saqla", "сохранить", "sync"], &[], ["fayllarni hozir saqlaş", "сохранить файлы сейчас", "save files now"]),
    (["xavfsizlik", "безопасность", "security"], &[], ["himoya holati", "состояние защиты", "protection status"]),
    (["mintaqa", "пояс", "tz"], &[], ["vaqt mintaqasi: mintaqa +5", "часовой пояс: пояс +5", "time zone: tz +5"]),
    (["jurnal", "журнал", "log"], &[], ["yadro jurnali: jurnal [qatorlar]", "журнал ядра: журнал [строк]", "kernel log: log [lines]"]),
    (["tiklaş", "сброс", "reset"], &["tiklash"], ["sozlamalarni öçiriş", "стереть настройки", "erase settings"]),
    (["hisoblar", "пользователи", "users"], &[], ["foydalanuvçilar: hisoblar [qöş | öçir] login", "пользователи: [добавить | удалить] логин", "users: [add | del] login"]),
    (["qayta", "перезагрузка", "reboot"], &[], ["qayta yuklaş", "перезагрузить", "restart"]),
    (["öçir", "выкл", "shutdown"], &["ochir", "ocir"], ["tizimni öçiriş", "выключить систему", "power off"]),
];

fn find(table: &[Cmd], name: &str) -> Option<usize> {
    table.iter().position(|(names, aliases, _)| names.contains(&name) || aliases.contains(&name))
}

// --- Buyruqlar tarixi va Tab bilan töldiriş (sof funksiyalar, --self-test tekşiradi) ---

const HISTORY_MAX: usize = 100;
const HISTORY_DIR: &str = "~/.zamin";
const HISTORY_PATH: &str = "~/.zamin/terminal_tarix";

/// Buyruqlar tarixi: ↑ — oldingisi, ↓ — keyingisi (oxirida — terilayotgan qoralama).
struct History {
    items: Vec<String>,
    /// Joriy körsatilayotgan element; `items.len()` — qoralama
    pos: usize,
    draft: String,
}

impl History {
    fn new() -> History {
        History { items: Vec::new(), pos: 0, draft: String::new() }
    }

    /// Fayl mazmunidan (har qatorda bitta buyruq).
    fn from_text(text: &str) -> History {
        let mut h = History::new();
        for line in text.lines() {
            h.push(line);
        }
        h
    }

    fn to_text(&self) -> String {
        let mut s = self.items.join("\n");
        if !s.is_empty() {
            s.push('\n');
        }
        s
    }

    /// Qöşadi (böş va oldingisi bilan bir xil qator qöşilmaydi). Natija: qöşildimi.
    fn push(&mut self, line: &str) -> bool {
        let line = line.trim();
        let added = !line.is_empty() && self.items.last().map(|l| l.as_str()) != Some(line);
        if added {
            self.items.push(String::from(line));
            if self.items.len() > HISTORY_MAX {
                self.items.remove(0);
            }
        }
        self.pos = self.items.len();
        self.draft.clear();
        added
    }

    /// ↑: oldingi buyruq. `current` — hozir terilgan matn (qoralama sifatida eslab qolinadi).
    fn prev(&mut self, current: &str) -> Option<&str> {
        if self.pos >= self.items.len() {
            self.pos = self.items.len();
            self.draft = String::from(current);
        }
        if self.pos == 0 {
            return None;
        }
        self.pos -= 1;
        Some(&self.items[self.pos])
    }

    /// ↓: keyingi buyruq yoki oxirida qoralama.
    fn next(&mut self) -> Option<&str> {
        if self.pos >= self.items.len() {
            return None;
        }
        self.pos += 1;
        Some(if self.pos == self.items.len() { &self.draft } else { &self.items[self.pos] })
    }
}

/// Tab: `prefix` bilan boşlanadigan nomzodlar. Natija: (umumiy prefiksgaça töldirilgan
/// matn, saralangan moslar). Moslik yöq bölsa — (prefix, böş röyxat).
fn complete(prefix: &str, candidates: &[String]) -> (String, Vec<String>) {
    let mut matches: Vec<String> = candidates.iter().filter(|c| c.starts_with(prefix)).cloned().collect();
    matches.sort();
    matches.dedup();
    let Some(first) = matches.first() else {
        return (String::from(prefix), matches);
    };
    // Umumiy prefiks (belgi çegarasida)
    let mut common = first.as_str();
    for m in &matches[1..] {
        let end = common.char_indices().zip(m.char_indices()).find(|((_, a), (_, b))| a != b).map_or(common.len().min(m.len()), |((i, _), _)| i);
        common = &common[..end];
    }
    (String::from(common), matches)
}

/// Qatorni Tab bilan töldiriş natijasi.
enum Tab {
    /// Yangi qator
    Replace(String),
    /// Variantlar röyxatini körsatiş
    List(Vec<String>),
    None,
}

/// Qatorning oxirgi sözini töldiradi. `cmds` — birinçi söz uçun nomzodlar,
/// `files(papka)` — papkadagi nomlar (papkalar '/' bilan). `second` — ketma-ket ikkinçi Tab.
fn tab_line(line: &str, second: bool, cmds: &[String], files: &dyn Fn(&str) -> Vec<String>) -> Tab {
    let start = line.rfind(' ').map_or(0, |i| i + 1);
    let before = line[..start].trim_end();
    let word = &line[start..];
    let is_cmd = before.is_empty() || before.ends_with('|');
    let (dir, cands) = if is_cmd && !word.contains('/') {
        ("", cmds.to_vec())
    } else {
        let dir = word.rfind('/').map_or("", |i| &word[..=i]);
        let rest = &word[dir.len()..];
        let names = files(dir).into_iter().filter(|n| rest.starts_with('.') || !n.starts_with('.'));
        (dir, names.map(|n| format!("{}{}", dir, n)).collect())
    };
    let (done, variants) = complete(word, &cands);
    let head = &line[..start];
    match variants.len() {
        0 => Tab::None,
        1 => {
            let sep = if done.ends_with('/') { "" } else { " " };
            Tab::Replace(format!("{}{}{}", head, done, sep))
        }
        _ if done.len() > word.len() => Tab::Replace(format!("{}{}", head, done)),
        _ if second => Tab::List(variants.iter().map(|v| String::from(&v[dir.len()..])).collect()),
        _ => Tab::None,
    }
}

// --- Buyruqlar zanjiri (`;`, `&&`, `||`), `$?` va glob (`*`, `?`) — sof funksiyalar ---

/// Zanjir bölagi oldidagi bog'lovçi.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Join {
    /// Birinçi bölak yoki `;` dan keyin — doim işlaydi
    Seq,
    /// `&&` — oldingisi muvaffaqiyatli (0) bölsa
    And,
    /// `||` — oldingisi xato bilan tugasa
    Or,
}

/// Qatorni qöştirnoqlarni ('…', "…") hisobga olib `;`, `&&`, `||` böyiça böladi.
/// Yakka `&` (fon) va `|` (quvur) bölakning özida qoladi. Böş bölaklar taşlanadi.
fn split_chain(line: &str) -> Vec<(Join, String)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut join = Join::Seq;
    let mut quote: Option<char> = None;
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        let next = match (quote, c) {
            (Some(q), _) => {
                if c == q {
                    quote = None;
                }
                None
            }
            (None, '\'' | '"') => {
                quote = Some(c);
                None
            }
            (None, ';') => Some(Join::Seq),
            (None, '&') if it.peek() == Some(&'&') => {
                it.next();
                Some(Join::And)
            }
            (None, '|') if it.peek() == Some(&'|') => {
                it.next();
                Some(Join::Or)
            }
            _ => None,
        };
        match next {
            Some(j) => {
                let part = cur.trim();
                if !part.is_empty() {
                    out.push((join, String::from(part)));
                }
                cur.clear();
                join = j;
            }
            None => cur.push(c),
        }
    }
    let part = cur.trim();
    if !part.is_empty() {
        out.push((join, String::from(part)));
    }
    out
}

/// Bölakni oldingi holat kodiga qarab işlatiş kerakmi.
fn should_run(join: Join, status: i64) -> bool {
    match join {
        Join::Seq => true,
        Join::And => status == 0,
        Join::Or => status != 0,
    }
}

/// `$?` ni oxirgi çiqiş kodi bilan almaştiradi (bittalik qöştirnoq içida emas).
fn expand_status(s: &str, status: i64) -> String {
    expand_vars(s, status, &|_| None)
}

fn is_var_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_var_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Özgaruvçilarni kengaytiradi: `$?` — oxirgi çiqiş kodi, `$NOM` va `${NOM}` — muhit
/// özgaruvçisi (`get`; yöq bölsa — böş satr). Bittalik qöştirnoq içida kengaytirilmaydi.
/// Yakka `$`, `$` dan keyin raqam/belgi yoki yopilmagan `${` — özgarmaydi.
fn expand_vars(s: &str, status: i64, get: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut single = false;
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '\'' {
            single = !single;
        }
        if c != '$' || single || i + 1 >= cs.len() {
            out.push(c);
            i += 1;
            continue;
        }
        let n = cs[i + 1];
        if n == '?' {
            out += &format!("{}", status);
            i += 2;
        } else if n == '{' {
            let end = cs[i + 2..].iter().position(|&c| c == '}').map(|p| p + i + 2);
            match end {
                Some(e) if e > i + 2 && is_var_start(cs[i + 2]) && cs[i + 2..e].iter().all(|&c| is_var_char(c)) => {
                    let name: String = cs[i + 2..e].iter().collect();
                    out += &get(&name).unwrap_or_default();
                    i = e + 1;
                }
                _ => {
                    out.push(c);
                    i += 1;
                }
            }
        } else if is_var_start(n) {
            let mut e = i + 1;
            while e < cs.len() && is_var_char(cs[e]) {
                e += 1;
            }
            let name: String = cs[i + 1..e].iter().collect();
            out += &get(&name).unwrap_or_default();
            i = e;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Tarixni kengaytiradi: `!!` — oxirgi buyruq, `!N` — tarixdagi N-buyruq (1 dan),
/// `!söz` — şu söz bilan boşlanadigan oxirgi buyruq. Bittalik qöştirnoq içida, `!` dan
/// keyin böşliq/`=`/oxir bölsa — özgarmaydi.
/// Natija: `Ok(Some(qator))` — kengaytirildi, `Ok(None)` — özgarmadi, `Err(naqsh)` — topilmadi.
fn expand_history(line: &str, items: &[String]) -> Result<Option<String>, String> {
    let cs: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut single = false;
    let mut changed = false;
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '\'' {
            single = !single;
        }
        let next = cs.get(i + 1).copied();
        if c != '!' || single || next.is_none_or(|n| n.is_whitespace() || n == '=' || n == '(') {
            out.push(c);
            i += 1;
            continue;
        }
        let (found, len, pat) = if next == Some('!') {
            (items.last(), 2, String::from("!!"))
        } else {
            let mut e = i + 1;
            while e < cs.len() && !cs[e].is_whitespace() && !";|&>'\"!".contains(cs[e]) {
                e += 1;
            }
            let word: String = cs[i + 1..e].iter().collect();
            let pat = format!("!{}", word);
            if word.is_empty() {
                out.push(c);
                i += 1;
                continue;
            }
            let f = match word.parse::<usize>() {
                Ok(n) => n.checked_sub(1).and_then(|k| items.get(k)),
                Err(_) => items.iter().rev().find(|l| l.starts_with(word.as_str())),
            };
            (f, e - i, pat)
        };
        match found {
            Some(l) => {
                out += l;
                changed = true;
                i += len;
            }
            None => return Err(pat),
        }
    }
    Ok(changed.then_some(out))
}

/// Glob moslig'i: `*` — istalgan (böş ham) ketma-ketlik, `?` — bitta belgi.
/// Nuqta bilan boşlanadigan (yaşirin) nomlar faqat naqsh ham nuqtadan boşlansa mos keladi.
fn glob_match(pat: &str, name: &str) -> bool {
    if name.starts_with('.') && !pat.starts_with('.') {
        return false;
    }
    let p: Vec<char> = pat.chars().collect();
    let n: Vec<char> = name.chars().collect();
    // Klassik ikki körsatkiçli algoritm (oxirgi `*` ga qaytiş)
    let (mut i, mut j) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while j < n.len() {
        if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some((i, j));
            i += 1;
        } else if let Some((si, sj)) = star {
            i = si + 1;
            j = sj + 1;
            star = Some((si, sj + 1));
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == '*' {
        i += 1;
    }
    i == p.len()
}

/// Bölakdagi argumentlarda `*`/`?` ni kengaytiradi. `list(papka)` — papkadagi nomlar
/// ("" — joriy papka). Faqat oxirgi yöl qismi naqsh böla oladi; natija saralangan;
/// mos kelmasa söz özgarmaydi (bash kabi). Qöştirnoq içidagi belgilar, buyruq nomi
/// (birinçi söz va `|` dan keyingisi) kengaytirilmaydi. Boşqa matn aynan saqlanadi.
fn expand_globs(seg: &str, list: &dyn Fn(&str) -> Vec<String>) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let mut wild = false;
    let mut quote: Option<char> = None;
    let mut is_cmd = true;
    let flush = |word: &mut String, wild: &mut bool, is_cmd: &mut bool, out: &mut String| {
        if word.is_empty() {
            return;
        }
        let mut done = false;
        if *wild && !*is_cmd {
            let (dir, pat) = match word.rfind('/') {
                Some(i) => (&word[..=i], &word[i + 1..]),
                None => ("", word.as_str()),
            };
            if !pat.is_empty() && !dir.contains('*') && !dir.contains('?') {
                let mut hits: Vec<String> = list(dir).into_iter().filter(|n| glob_match(pat, n)).map(|n| format!("{}{}", dir, n)).collect();
                if !hits.is_empty() {
                    hits.sort();
                    out.push_str(&hits.join(" "));
                    done = true;
                }
            }
        }
        if !done {
            out.push_str(word);
        }
        *is_cmd = word == "|";
        word.clear();
        *wild = false;
    };
    for c in seg.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
                word.push(c);
            }
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                word.push(c);
            }
            None if c.is_whitespace() => {
                flush(&mut word, &mut wild, &mut is_cmd, &mut out);
                out.push(c);
            }
            None => {
                if c == '*' || c == '?' {
                    wild = true;
                }
                word.push(c);
            }
        }
    }
    flush(&mut word, &mut wild, &mut is_cmd, &mut out);
    out
}

/// Zanjirni işlatadi: `exec(bölak)` — Some(kod) yoki None (`çiqiş` — töxtaş).
/// Natija: (oxirgi holat kodi, davom etişmi).
fn run_chain(line: &str, mut status: i64, exec: &mut dyn FnMut(&str, i64) -> Option<i64>) -> (i64, bool) {
    for (join, part) in split_chain(line) {
        if !should_run(join, status) {
            continue;
        }
        match exec(&part, status) {
            Some(code) => status = code,
            None => return (status, false),
        }
    }
    (status, true)
}

/// `terminal --self-test`: tarix va Tab mantiqini tekşiradi.
fn self_test() -> i64 {
    let s = |v: &[&str]| v.iter().map(|x| String::from(*x)).collect::<Vec<String>>();
    // Tarix
    let mut h = History::new();
    if !h.push("salom") || h.push("salom") || h.push("   ") || !h.push("fayllar") {
        return 1;
    }
    if h.prev("qoralama") != Some("fayllar") || h.prev("") != Some("salom") || h.prev("").is_some() {
        return 2;
    }
    if h.next() != Some("fayllar") || h.next() != Some("qoralama") || h.next().is_some() {
        return 3;
    }
    for i in 0..150 {
        h.push(&format!("b{}", i));
    }
    if h.items.len() != HISTORY_MAX || h.items[0] != "b50" {
        return 4;
    }
    let h2 = History::from_text(&h.to_text());
    if h2.items != h.items {
        return 5;
    }
    // Tab
    let cmds = s(&["kir", "kimman", "katta", "fayllar"]);
    if complete("ki", &cmds) != (String::from("ki"), s(&["kimman", "kir"])) {
        return 6;
    }
    if complete("fa", &cmds) != (String::from("fayllar"), s(&["fayllar"])) || complete("x", &cmds).1.len() != 0 {
        return 7;
    }
    if complete("ö", &s(&["öqi", "öçir"])).0 != "ö" || complete("öq", &s(&["öqi", "öçir"])).0 != "öqi" {
        return 8;
    }
    let files = |d: &str| if d.is_empty() { s(&["Hujjatlar/", "Hisob.txt", ".yashirin"]) } else { s(&["xat.txt"]) };
    let ok = |t: Tab, want: &str| matches!(t, Tab::Replace(ref r) if r == want);
    if !ok(tab_line("kir", false, &cmds, &files), "kir ") || !matches!(tab_line("ki", false, &cmds, &files), Tab::None) {
        return 9;
    }
    if !matches!(tab_line("ki", true, &cmds, &files), Tab::List(ref v) if *v == s(&["kimman", "kir"])) {
        return 10;
    }
    if !ok(tab_line("kir Hu", false, &cmds, &files), "kir Hujjatlar/") || !ok(tab_line("öqi Hujjatlar/x", false, &cmds, &files), "öqi Hujjatlar/xat.txt ") {
        return 11;
    }
    if !matches!(tab_line("öqi H", false, &cmds, &files), Tab::None) {
        return 12;
    }
    if !ok(tab_line("aks 1 | fa", false, &cmds, &files), "aks 1 | fayllar ") {
        return 13;
    }
    // Fayl buyruqlari: matn mantiqi va Tab yangi buyruqlarni taniydi
    if zamin::matn::self_test() != 0 {
        return 14;
    }
    let all: Vec<String> = BUILTINS.iter().flat_map(|(n, _, _)| n.iter().map(|x| String::from(*x))).collect();
    if !ok(tab_line("nus", false, &all, &files), "nusxa ") || !ok(tab_line("qid", false, &all, &files), "qidir ") || !ok(tab_line("hajm Hi", false, &all, &files), "hajm Hisob.txt ") {
        return 15;
    }
    if find(BUILTINS, "kochir") != find(BUILTINS, "mv") || find(BUILTINS, "çiqiş") != Some(22) || find(BUILTINS, "wc") != Some(21) {
        return 16;
    }
    // Glob
    let gm = [
        ("*.txt", "xat.txt", true), ("*.txt", "xat.txt.bak", false), ("*.txt", ".yaşirin.txt", false), (".*", ".yaşirin.txt", true),
        ("a?c", "abc", true), ("a?c", "ac", false), ("a?c", "aöc", true), ("*", "", true), ("?", "", false), ("*", "fayl", true),
        ("*", ".zamin", false), ("a*b*c", "aXbYbZc", true), ("a*b*c", "aXbYc_", false), ("", "", true), ("", "a", false),
    ];
    for (k, (p, n, want)) in gm.iter().enumerate() {
        if glob_match(p, n) != *want {
            println!("glob_match({:?}, {:?}) xato", p, n);
            return 30 + k as i64;
        }
    }
    let lst = |d: &str| if d.is_empty() { s(&["b.txt", "a.txt", ".c.txt", "rasm.png"]) } else if d == "Hujjatlar/" { s(&["x.txt"]) } else { Vec::new() };
    let eg = [
        ("öqi *.txt", "öqi a.txt b.txt"), ("fayllar Hujjatlar/*.txt  *.png", "fayllar Hujjatlar/x.txt  rasm.png"),
        ("aks '*.txt' \"*.txt\"", "aks '*.txt' \"*.txt\""), ("öqi *.yöq", "öqi *.yöq"), ("*.txt a", "*.txt a"),
        ("aks 1 | qidir *.png", "aks 1 | qidir rasm.png"), ("hisobla 2*3", "hisobla 2*3"), ("öqi Yöq/*.txt", "öqi Yöq/*.txt"),
    ];
    for (k, (inp, want)) in eg.iter().enumerate() {
        let got = expand_globs(inp, &lst);
        if got != *want {
            println!("expand_globs({:?}) = {:?}", inp, got);
            return 50 + k as i64;
        }
    }
    // Zanjir
    let sc = |l: &str| split_chain(l).into_iter().map(|(j, p)| format!("{:?}:{}", j, p)).collect::<Vec<String>>();
    if sc("a; b") != s(&["Seq:a", "Seq:b"]) || sc("aks 'x;y' && b || c") != s(&["Seq:aks 'x;y'", "And:b", "Or:c"]) {
        return 60;
    }
    if sc("salom & ; ;; aks \"a && b\" | qidir a") != s(&["Seq:salom &", "Seq:aks \"a && b\" | qidir a"]) || !sc("  ; ").is_empty() {
        return 61;
    }
    let run = |line: &str, st: i64| {
        let mut ran: Vec<String> = Vec::new();
        let (code, go) = run_chain(line, st, &mut |p, st| {
            ran.push(expand_status(p, st));
            match p.split(' ').next() {
                Some("yolğon") | Some("x") => Some(1),
                Some("çiqiş") => None,
                _ => Some(0),
            }
        });
        (ran, code, go)
    };
    if run("yolğon && x || aks ok", 0) != (s(&["yolğon", "aks ok"]), 0, true) {
        return 62;
    }
    if run("yolğon; aks $? '$?'", 0) != (s(&["yolğon", "aks 1 '$?'"]), 0, true) || run("aks $?", 7).0 != s(&["aks 7"]) {
        return 63;
    }
    if run("rost || x && aks a", 0) != (s(&["rost", "aks a"]), 0, true) || run("x && aks a", 0) != (s(&["x"]), 1, true) {
        return 64;
    }
    if run("aks 1; çiqiş; aks 2", 0) != (s(&["aks 1", "çiqiş"]), 0, false) {
        return 65;
    }
    if find(BUILTINS, "true") != Some(24) || find(BUILTINS, "yolgon") != Some(25) || find(BUILTINS, "history") != Some(26) {
        return 66;
    }
    // $NOM, ${NOM}
    let get = |n: &str| match n {
        "UY" => Some(String::from("/uy/ali")),
        "A_1" => Some(String::from("bir")),
        _ => None,
    };
    let ev: &[(&str, &str)] = &[
        ("aks $UY", "aks /uy/ali"),
        ("aks ${UY}/x", "aks /uy/ali/x"),
        ("aks $A_1-$A_1", "aks bir-bir"),
        ("aks $YOQ.", "aks ."),
        ("aks '$UY' \"$UY\"", "aks '$UY' \"/uy/ali\""),
        ("aks $ $1 $- narx$", "aks $ $1 $- narx$"),
        ("aks ${UY ${} ${1a}", "aks ${UY ${} ${1a}"),
        ("aks $?$UY", "aks 3/uy/ali"),
    ];
    for (k, (a, b)) in ev.iter().enumerate() {
        if expand_vars(a, 3, &get) != *b {
            println!("expand_vars({:?}) = {:?}", a, expand_vars(a, 3, &get));
            return 70 + k as i64;
        }
    }
    // !!, !N, !söz
    let hist = s(&["fayllar /tmp", "aks salom", "fayllar ~"]);
    let eh: &[(&str, Result<Option<&str>, &str>)] = &[
        ("!!", Ok(Some("fayllar ~"))),
        ("!! | qidir a", Ok(Some("fayllar ~ | qidir a"))),
        ("!1", Ok(Some("fayllar /tmp"))),
        ("!aks; !fay", Ok(Some("aks salom; fayllar ~"))),
        ("aks 'a!!b' x != y !", Ok(None)),
        ("!9", Err("!9")),
        ("!yöq", Err("!yöq")),
    ];
    for (k, (a, want)) in eh.iter().enumerate() {
        let got = expand_history(a, &hist);
        let want = want.map(|o| o.map(String::from)).map_err(String::from);
        if got != want {
            println!("expand_history({:?}) = {:?}", a, got);
            return 80 + k as i64;
        }
    }
    println!("[ok] terminal tarix/tab: History push/prev/next, {} ta çeklov, complete() va tab_line(); nusxa/köçir/qidir/bosh/oxir/hajm; glob_match {} + expand_globs {}, zanjir ; && || va $?; $NOM/${{NOM}} {}, !!/!N/!söz {}", HISTORY_MAX, gm.len(), eg.len(), ev.len(), eh.len());
    0
}

struct Shell {
    cwd: String,
    /// Fondagi jarayonlar: (PID, nomi)
    background: Vec<(u64, String)>,
    history: History,
    /// Standart kirişdan kelgan, hali işlanmagan baytlar
    inbuf: Vec<u8>,
    /// Oxirgi buyruqning çiqiş kodi (`$?`)
    status: i64,
}

impl Shell {
    /// Yölni joriy papkaga nisbatan töliq yölga aylantiradi.
    fn resolve(&self, p: &str) -> String {
        if p.starts_with('/') || p.starts_with('~') {
            String::from(p)
        } else if p.is_empty() {
            self.cwd.clone()
        } else {
            format!("{}/{}", self.cwd.trim_end_matches('/'), p)
        }
    }

    fn prompt_str(&self) -> String {
        let user = zamin::env("FOYDALANUVCHI").unwrap_or_default();
        format!("{}@zamin:{}> ", user, self.cwd)
    }

    fn prompt(&self) {
        print!("{}", self.prompt_str());
    }

    /// Joriy qatorni qayta çizadi: \r + taklif + matn + ESC[K.
    fn redraw(&self, edit: &str) {
        print!("\r{}{}\x1b[K", self.prompt_str(), edit);
    }

    /// Navbatdagi bayt (kerak bölsa stdin dan öqiydi). `None` — kiriş tugadi.
    fn next_byte(&mut self) -> Option<u8> {
        if self.inbuf.is_empty() {
            let mut chunk = [0u8; 512];
            match zamin::read(zamin::abi::STDIN, &mut chunk) {
                Ok(n) if n > 0 => self.inbuf.extend_from_slice(&chunk[..n]),
                _ => return None,
            }
        }
        Some(self.inbuf.remove(0))
    }

    /// Qator öqiş: oddiy matn + boşqaruv baytlari (grafik terminal yuboradi):
    /// ESC[A / ESC[B — tarix, \t — töldiriş, 0x7f / 0x08 — oxirgi belgini öçiriş.
    fn read_line(&mut self) -> Option<String> {
        let mut edit: Vec<u8> = Vec::new();
        let mut last_tab = false;
        loop {
            let Some(b) = self.next_byte() else {
                return (!edit.is_empty()).then(|| String::from_utf8_lossy(&edit).into_owned());
            };
            let mut is_tab = false;
            match b {
                b'\n' => return Some(String::from_utf8_lossy(&edit).into_owned()),
                b'\r' => {}
                b'\t' => {
                    let cur = String::from_utf8_lossy(&edit).into_owned();
                    match tab_line(&cur, last_tab, &self.command_names(), &|d| self.dir_names(d)) {
                        Tab::Replace(new) => {
                            edit = new.into_bytes();
                            self.redraw(&String::from_utf8_lossy(&edit));
                        }
                        Tab::List(variants) => {
                            print!("\r{}{}\n  {}\n", self.prompt_str(), cur, variants.join("  "));
                            self.redraw(&cur);
                        }
                        Tab::None => self.redraw(&cur),
                    }
                    is_tab = true;
                }
                0x1b => {
                    // ESC [ A / ESC [ B
                    let (Some(b'['), Some(k)) = (self.next_byte(), self.next_byte()) else { continue };
                    let cur = String::from_utf8_lossy(&edit).into_owned();
                    let new = match k {
                        b'A' => self.history.prev(&cur).map(String::from),
                        b'B' => self.history.next().map(String::from),
                        _ => None,
                    };
                    if let Some(n) = new {
                        edit = n.into_bytes();
                    }
                    self.redraw(&String::from_utf8_lossy(&edit));
                }
                0x7f | 0x08 => {
                    let mut cur = String::from_utf8_lossy(&edit).into_owned();
                    cur.pop();
                    edit = cur.into_bytes();
                    self.redraw(&String::from_utf8_lossy(&edit));
                }
                // Ctrl+C (grafik terminal `^C` ni özi çiqaradi): qator bekor, yangi taklif
                0x03 => {
                    edit.clear();
                    self.prompt();
                }
                0..=0x1f => {}
                _ => edit.push(b),
            }
            last_tab = is_tab;
        }
    }

    /// Birinçi söz uçun nomzodlar: içki buyruqlar (uç tilda) va PATH dagi dasturlar.
    fn command_names(&self) -> Vec<String> {
        let mut out: Vec<String> = BUILTINS.iter().chain(ADMIN.iter()).flat_map(|(names, _, _)| names.iter().map(|n| String::from(*n))).collect();
        let path = zamin::env("PATH").unwrap_or_else(|| String::from("/dasturlar"));
        for dir in path.split(':') {
            if let Ok(list) = fs::entries(dir) {
                out.extend(list.into_iter().filter(|e| !e.is_dir).map(|e| e.name));
            }
        }
        out
    }

    /// Papkadagi nomlar (joriy papkaga nisbatan); papkalarga '/' qöşiladi.
    fn dir_names(&self, dir: &str) -> Vec<String> {
        fs::entries(&self.resolve(dir))
            .map(|list| list.into_iter().map(|e| if e.is_dir { format!("{}/", e.name) } else { e.name }).collect())
            .unwrap_or_default()
    }

    /// Qatorni tarixga qöşadi va ~/.zamin/terminal_tarix ga saqlaydi.
    fn remember(&mut self, line: &str) {
        if self.history.push(line) {
            let _ = fs::mkdir(HISTORY_DIR);
            let _ = fs::write(HISTORY_PATH, self.history.to_text().as_bytes());
        }
    }

    /// Dastur faylini topadi: yöl bölsa — özi, aks holda PATH böyiça.
    fn find_program(&self, name: &str) -> Option<String> {
        if name.contains('/') || name.starts_with('~') {
            let p = self.resolve(name);
            return fs::entries(&p).is_err().then_some(p); // papka emas
        }
        let path = zamin::env("PATH").unwrap_or_else(|| String::from("/dasturlar"));
        for dir in path.split(':') {
            let candidate = format!("{}/{}", dir.trim_end_matches('/'), name);
            if File::open(&candidate, 0).is_ok() {
                return Some(candidate);
            }
        }
        None
    }

    /// Fondagi tugagan jarayonlar haqida xabar beradi.
    fn reap_background(&mut self) {
        self.background.retain(|(pid, name)| match zamin::try_wait(*pid) {
            Ok(Some(code)) => {
                println!("  [{} {} {}: {}]", pid, name, tr(["tugadi, kod", "завершён, код", "exited, code"]), code);
                false
            }
            Ok(None) => true,
            Err(_) => false,
        });
    }

    /// Qatorni işlatadi (`;`, `&&`, `||` zanjiri). Natija: davom etişmi (`çiqiş` — yöq).
    fn run_line(&mut self, line: &str) -> bool {
        let (status, go) = run_chain(line, self.status, &mut |part, st| {
            let part = expand_vars(part, st, &|n| zamin::env(n));
            let part = expand_globs(&part, &|d| fs::entries(&self.resolve(d)).map(|l| l.into_iter().map(|e| e.name).collect()).unwrap_or_default());
            self.run_one(&part)
        });
        self.status = status;
        go
    }

    /// Bitta bölak (quvur, yönaltiriş, fon bilan). Natija: çiqiş kodi yoki None (`çiqiş`).
    fn run_one(&mut self, line: &str) -> Option<i64> {
        XATO.store(false, core::sync::atomic::Ordering::Relaxed);
        let failed = || i64::from(XATO.load(core::sync::atomic::Ordering::Relaxed));
        let line = line.trim();
        if line.is_empty() {
            return Some(0);
        }
        let (line, background) = match line.strip_suffix('&') {
            Some(l) => (l.trim(), true),
            None => (line, false),
        };
        // Yönaltiriş: oxirgi buyruqdan keyin "> fayl" yoki ">> fayl"
        let (line, redirect) = if let Some((l, f)) = line.split_once(">>") {
            (l.trim(), Some((f.trim(), true)))
        } else if let Some((l, f)) = line.split_once('>') {
            (l.trim(), Some((f.trim(), false)))
        } else {
            (line, None)
        };
        let stages: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
        // `aks matn > fayl` — içki buyruq, lekin yönaltiriş bilan
        if stages.len() == 1 && !background {
            if let (Some((f, append)), Some(text)) = (redirect, stages[0].strip_prefix("aks ").or_else(|| stages[0].strip_prefix("echo "))) {
                let flags = OPEN_CREATE | if append { OPEN_APPEND } else { OPEN_TRUNCATE };
                match File::open(&self.resolve(f), flags) {
                    Ok(mut file) => {
                        let _ = file.write(format!("{}\n", text.trim()).as_bytes());
                    }
                    Err(e) => xato!("  {}: {}", f, e),
                }
                return Some(failed());
            }
        }
        if stages.len() == 1 && redirect.is_none() && !background {
            let (name, args) = stages[0].split_once(' ').map_or((stages[0], ""), |(n, a)| (n, a.trim()));
            if let Some(i) = find(BUILTINS, name) {
                return match i {
                    22 => {
                        // çiqiş [kod]
                        self.status = args.parse::<i64>().unwrap_or(self.status);
                        None
                    }
                    24 => Some(0),
                    25 => Some(1),
                    26 => {
                        let items = &self.history.items;
                        let n = args.parse::<usize>().unwrap_or(items.len()).min(items.len());
                        for (k, l) in items.iter().enumerate().skip(items.len() - n) {
                            println!("  {:>4}  {}", k + 1, l);
                        }
                        Some(if args.is_empty() || args.parse::<usize>().is_ok() { 0 } else { 1 })
                    }
                    _ => {
                        self.builtin(i, args);
                        Some(failed())
                    }
                };
            }
            if find(ADMIN, name).is_some() {
                if zamin::admin(stages[0]).is_err() {
                    xato!("  {}", tr(["ruxsat yöq", "доступ запрещён", "permission denied"]));
                }
                return Some(failed());
            }
        }
        Some(self.run_pipeline(&stages, redirect, background))
    }

    /// Natija: oxirgi dasturning çiqiş kodi (topilmasa — 127, fonda — 0).
    fn run_pipeline(&mut self, stages: &[&str], redirect: Option<(&str, bool)>, background: bool) -> i64 {
        // Har bir bosqiç uçun dasturni topamiz
        let mut programs = Vec::new();
        for st in stages {
            let st = st.strip_prefix("işlat ").or_else(|| st.strip_prefix("ishlat ")).unwrap_or(st).trim();
            let (name, args) = st.split_once(' ').map_or((st, ""), |(n, a)| (n, a.trim()));
            if name.is_empty() {
                xato!("  {}", tr(["böş buyruq", "пустая команда", "empty command"]));
                return 1;
            }
            match self.find_program(name) {
                Some(path) => programs.push((path, String::from(name), String::from(args))),
                None => {
                    xato!("  {}: {}", tr(["nomaʼlum buyruq yoki dastur", "неизвестная команда или программа", "unknown command or program"]), name);
                    return 127;
                }
            }
        }
        let out_file = match redirect {
            Some((f, append)) => {
                let flags = OPEN_CREATE | if append { OPEN_APPEND } else { OPEN_TRUNCATE };
                match File::open(&self.resolve(f), flags) {
                    Ok(file) => Some(file),
                    Err(e) => {
                        xato!("  {}: {}", f, e);
                        return 1;
                    }
                }
            }
            None => None,
        };

        let mut pids = Vec::new();
        // Fondagi dastur klaviaturani terminaldan "öğirlamasin": uning kirişi — böş quvur (darhol EOF)
        let mut prev_read: Option<u64> = None;
        if background {
            if let Ok((r, w)) = zamin::pipe() {
                zamin::close(w);
                prev_read = Some(r);
            }
        }
        let n = programs.len();
        for (k, (path, name, args)) in programs.iter().enumerate() {
            let (next_read, write_end) = if k + 1 < n {
                match zamin::pipe() {
                    Ok((r, w)) => (Some(r), Some(w)),
                    Err(e) => {
                        xato!("  {}", e);
                        break;
                    }
                }
            } else {
                (None, None)
            };
            let stdin = prev_read.unwrap_or(INHERIT);
            let stdout = match (write_end, &out_file) {
                (Some(w), _) => w,
                (None, Some(f)) => f.handle(),
                (None, None) => INHERIT,
            };
            match zamin::spawn_with(path, args, [stdin, stdout, INHERIT]) {
                Ok(pid) => pids.push((pid, name.clone())),
                Err(e) => xato!("  {}: {}", name, e),
            }
            // Bizdagi nusxalarni yopamiz — aks holda öquvçi heç qaçon "oxiri" ni körmaydi
            if let Some(r) = prev_read {
                zamin::close(r);
            }
            if let Some(w) = write_end {
                zamin::close(w);
            }
            prev_read = next_read;
        }
        drop(out_file);

        if background {
            for (pid, name) in pids {
                println!("  [{} {} {}]", pid, name, tr(["fonda", "в фоне", "in background"]));
                self.background.push((pid, name));
            }
            return 0;
        }
        let last = pids.last().map(|(p, _)| *p).unwrap_or(0);
        zamin::set_foreground(last);
        // Hamma bosqiçlar işga tuşmagan bölsa — xato
        let mut code = if pids.len() == n { 0 } else { 1 };
        for (pid, name) in &pids {
            let got = zamin::wait(*pid);
            if *pid == last && pids.len() == n {
                code = got.unwrap_or(1);
            }
            match got {
                Ok(0) => {}
                Ok(-9) => println!("  [{} {}]", name, tr(["töxtatildi", "остановлен", "stopped"])),
                Ok(code) => println!("  [{} {}: {}]", name, tr(["çiqiş kodi", "код выхода", "exit code"]), code),
                Err(_) => {}
            }
        }
        zamin::set_foreground(0);
        code
    }

    fn builtin(&mut self, i: usize, args: &str) -> bool {
        let lang = zamin::lang();
        match i {
            0 => {
                println!("  {}", tr(["Terminal buyruqlari:", "Команды терминала:", "Terminal commands:"]));
                for (names, _, help) in BUILTINS.iter().chain(ADMIN.iter()) {
                    let pad = 14usize.saturating_sub(names[lang].chars().count());
                    println!("    {}{:pad$}— {}", names[lang], "", help[lang], pad = pad);
                }
                println!("  {}", tr([
                    "Dasturlar: nomi bilan (salom, hisobla 100000); a | b — quvur; > fayl — yönaltiriş; & — fonda",
                    "Программы: по имени; a | b — конвейер; > файл — перенаправление; & — в фоне",
                    "Programs: by name; a | b — pipe; > file — redirect; & — background",
                ]));
                println!("  {}", tr([
                    "Zanjir: a; b — ketma-ket, a && b — muvaffaqiyatda, a || b — xatoda; $? — oxirgi kod; *.txt, a?c — fayl naqşlari",
                    "Цепочки: a; b, a && b, a || b; $? — код последней команды; *.txt, a?c — шаблоны файлов",
                    "Chains: a; b, a && b, a || b; $? — last exit code; *.txt, a?c — file patterns",
                ]));
            }
            1 => println!("{}", args),
            2 => print!("\x1b[2J\x1b[H"),
            3 => {
                // Bitta papka (böşliqli nom ham) yoki bir neçta yöl (`fayllar *.txt`)
                let single = args.is_empty() || fs::entries(&self.resolve(args)).is_ok() || !args.contains(' ');
                let items: Vec<&str> = if single { [args].to_vec() } else { args.split_whitespace().collect() };
                for a in items {
                    let path = self.resolve(a);
                    match fs::entries(&path) {
                        Ok(list) if list.is_empty() => println!("  {}", tr(["(böş papka)", "(пустая папка)", "(empty directory)"])),
                        Ok(list) => {
                            for e in list {
                                print_entry(&e, &e.name);
                            }
                        }
                        Err(err) => {
                            // Fayl: ota papkadan uning yozuvini topamiz
                            let (dir, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
                            match fs::entries(if dir.is_empty() { "/" } else { dir }).ok().and_then(|l| l.into_iter().find(|e| e.name == name)) {
                                Some(e) => print_entry(&e, a),
                                None => xato!("  {}: {}", path, err),
                            }
                        }
                    }
                }
            }
            4 if !args.contains(' ') || fs::read(&self.resolve(args)).is_ok() => self.cat(args),
            4 => {
                for a in args.split_whitespace() {
                    self.cat(a);
                }
            }
            5 => match args.split_once(' ') {
                Some((f, text)) => {
                    let path = self.resolve(f);
                    match fs::write(&path, format!("{}\n", text).as_bytes()) {
                        Ok(()) => println!("  {}: {}", tr(["yozildi", "записано", "written"]), path),
                        Err(e) => xato!("  {}: {}", path, e),
                    }
                }
                None => println!("  {}", BUILTINS[5].2[lang]),
            },
            6 => {
                let path = self.resolve(args);
                if let Err(e) = fs::mkdir(&path) {
                    xato!("  {}: {}", path, e);
                }
            }
            7 => {
                let path = self.resolve(args);
                if let Err(e) = fs::remove(&path) {
                    xato!("  {}: {}", path, e);
                }
            }
            8 => {
                let target = if args.is_empty() { String::from("~") } else { self.resolve(args) };
                match zamin::chdir(&target) {
                    Ok(()) => {
                        self.cwd = normalize(&target);
                        let _ = zamin::chdir(&self.cwd); // yadroga ham soddalaştirilgan yöl
                    }
                    Err(e) => xato!("  {}: {}", target, e),
                }
            }
            9 => println!("  {}", self.cwd),
            10 => match args.split_once('=') {
                Some((k, v)) => {
                    if let Err(e) = zamin::set_env(k.trim(), v.trim()) {
                        xato!("  {}", e);
                    }
                }
                None if !args.is_empty() => println!("  {}={}", args, zamin::env(args).unwrap_or_default()),
                None => {
                    for k in ["PATH", "FOYDALANUVCHI", "UY"] {
                        println!("  {}={}", k, zamin::env(k).unwrap_or_default());
                    }
                }
            },
            11 => self.install(args),
            12 => {
                let code = self.run_pipeline(&[args], None, false);
                if code != 0 {
                    XATO.store(true, core::sync::atomic::Ordering::Relaxed);
                }
            }
            23 => color_table(),
            16..=21 => self.file_cmd(i, args),
            15 => {
                let mut it = args.split_whitespace();
                let (Some(pid), sig) = (it.next().and_then(|v| v.parse::<u64>().ok()), it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(zamin::abi::SIG_TERM)) else {
                    println!("  {}", BUILTINS[15].2[lang]);
                    return true;
                };
                match zamin::signal(pid, sig) {
                    Ok(()) => println!("  {} {} -> {}", tr(["signal yuborildi:", "сигнал отправлен:", "signal sent:"]), sig, pid),
                    Err(e) => xato!("  {}: {}", pid, e),
                }
            }
            13 => {
                let Some((mode, file)) = args.split_once(' ') else {
                    println!("  {}", BUILTINS[13].2[lang]);
                    return true;
                };
                match u16::from_str_radix(mode.trim(), 8) {
                    Ok(m) => {
                        if let Err(e) = zamin::chmod(&self.resolve(file.trim()), m) {
                            xato!("  {}: {}", file, e);
                        }
                    }
                    Err(_) => xato!("  {}", BUILTINS[13].2[lang]),
                }
            }
            14 => {
                // Qafas: faqat joriy papka; dastur işga tuşira olmaydi, nomli kanallar yöq
                let (name, rest) = args.split_once(' ').map_or((args, ""), |(n, a)| (n, a.trim()));
                let Some(path) = self.find_program(name) else {
                    xato!("  {}: {}", tr(["nomaʼlum dastur", "неизвестная программа", "unknown program"]), name);
                    return true;
                };
                match zamin::spawn_full(&path, rest, [INHERIT; 3], zamin::SpawnExtra { handle: None, sandbox: true }) {
                    Ok(pid) => {
                        zamin::set_foreground(pid);
                        let code = zamin::wait(pid).unwrap_or(-1);
                        zamin::set_foreground(0);
                        println!("  [{} {}: {}]", name, tr(["qafasda tugadi, kod", "завершён в песочнице, код", "finished in sandbox, code"]), code);
                    }
                    Err(e) => xato!("  {}: {}", name, e),
                }
            }
            _ => {}
        }
        true
    }

    /// `öqi fayl`: matnni çiqaradi (ikkilik fayl — faqat hajmi).
    fn cat(&self, name: &str) {
        let path = self.resolve(name);
        match fs::read(&path) {
            Ok(data) => match core::str::from_utf8(&data) {
                Ok(t) => {
                    print!("{}", t);
                    if !t.is_empty() && !t.ends_with('\n') {
                        println!();
                    }
                }
                Err(_) => println!("  ({} B)", data.len()),
            },
            Err(e) => xato!("  {}: {}", path, e),
        }
    }

    /// Fayl buyruqlari: nusxa (16), köçir (17), qidir (18), bosh (19), oxir (20), hajm (21).
    /// Ruxsatlarni yadro tekşiradi (öqiş/yoziş/köçiriş syscall'lari foydalanuvçi nomidan).
    fn file_cmd(&self, i: usize, args: &str) {
        let usage = || println!("  {}", BUILTINS[i].2[zamin::lang()]);
        match i {
            16 | 17 => {
                let parts: Vec<&str> = args.split_whitespace().collect();
                let [src, dst] = parts.as_slice() else { return usage() };
                let src = self.resolve(src);
                let dst = self.resolve(dst);
                let dst = matn::dest_path(&src, &dst, fs::entries(&dst).is_ok());
                if normalize(&src) == normalize(&dst) {
                    xato!("  {}: {}", dst, tr(["manba va manzil bir xil", "источник и цель совпадают", "source and destination are the same"]));
                    return;
                }
                if i == 17 {
                    match fs::rename(&src, &dst) {
                        Ok(()) => println!("  {}: {} → {}", tr(["köçirildi", "перемещено", "moved"]), src, dst),
                        Err(e) => xato!("  {}: {}", src, e),
                    }
                    return;
                }
                let data = match fs::read(&src) {
                    Ok(d) => d,
                    Err(e) => return xato!("  {}: {}", src, e),
                };
                match fs::write(&dst, &data) {
                    Ok(()) => println!("  {}: {} → {} ({} B)", tr(["nusxalandi", "скопировано", "copied"]), src, dst, data.len()),
                    Err(e) => xato!("  {}: {}", dst, e),
                }
            }
            18 => {
                let Some(o) = matn::parse_grep(args) else { return usage() };
                let path = self.resolve(o.file);
                match fs::read(&path) {
                    Ok(d) => {
                        for l in matn::grep(&String::from_utf8_lossy(&d), &o) {
                            println!("{}", l);
                        }
                    }
                    Err(e) => xato!("  {}: {}", path, e),
                }
            }
            _ => {
                let (n, file) = if i == 21 { (0, args.trim()) } else { matn::parse_count(args).unwrap_or((0, "")) };
                if file.is_empty() {
                    return usage();
                }
                let path = self.resolve(file);
                let data = match fs::read(&path) {
                    Ok(d) => d,
                    Err(e) => return xato!("  {}: {}", path, e),
                };
                if i == 21 {
                    let (l, w, b) = matn::wc(&data);
                    println!("  {} {}, {} {}, {} {}  {}", l, tr(["qator", "строк", "lines"]), w, tr(["söz", "слов", "words"]), b, tr(["bayt", "байт", "bytes"]), file);
                    return;
                }
                let text = String::from_utf8_lossy(&data);
                let lines = if i == 19 { matn::head(&text, n) } else { matn::tail(&text, n) };
                for l in lines {
                    println!("{}", l);
                }
            }
        }
    }

    /// Dasturni ~/dasturlar ga nusxalaydi (ELF ekanligi tekşiriladi).
    fn install(&self, args: &str) {
        let mut it = args.split_whitespace();
        let Some(src) = it.next() else {
            println!("  {}", BUILTINS[11].2[zamin::lang()]);
            return;
        };
        let src_path = self.resolve(src);
        let data = match fs::read(&src_path) {
            Ok(d) => d,
            Err(e) => {
                xato!("  {}: {}", src_path, e);
                return;
            }
        };
        if data.get(..4) != Some(b"\x7fELF") || data.get(18) != Some(&183) {
            xato!("  {}", tr(["bu Zamin dasturi emas (AArch64 ELF kerak)", "это не программа Zamin (нужен AArch64 ELF)", "not a Zamin program (AArch64 ELF required)"]));
            return;
        }
        let name = it.next().unwrap_or_else(|| src.rsplit('/').next().unwrap_or(src));
        let _ = fs::mkdir("~/dasturlar");
        let dst = format!("~/dasturlar/{}", name);
        let result = fs::write(&dst, &data).and_then(|_| zamin::chmod(&dst, 0o755));
        match result {
            Ok(()) => println!("  {} {} ({} B)", tr(["Örnatildi:", "Установлено:", "Installed:"]), name, data.len()),
            Err(e) => xato!("  {}: {}", dst, e),
        }
    }
}

/// `fayllar` qatori: ruxsatlar, egasi, hajmi, vaqti va (rangli) nom.
fn print_entry(e: &fs::Entry, shown_name: &str) {
    let shown = if e.is_dir {
        format!("{}{}/{}", sgr("\x1b[1;34m"), shown_name, sgr("\x1b[0m"))
    } else if e.mode & 0o111 != 0 {
        format!("{}{}{}", sgr("\x1b[32m"), shown_name, sgr("\x1b[0m"))
    } else {
        String::from(shown_name)
    };
    let size = if e.is_dir { format!("{} {}", e.size, tr(["ta", "шт.", "items"])) } else { format!("{} B", e.size) };
    let po = 10usize.saturating_sub(e.owner.chars().count());
    let when = if e.mtime > 0 { zamin::time::short(&zamin::time::local(e.mtime)) } else { String::from("-") };
    println!("  {} {}{:po$} {:>10}  {}  {}", fs::mode_string(e.mode, e.is_dir), e.owner, "", size, when, shown, po = po);
}

/// `rang`: 16 rangli jadval — oddiy (30–37) va yorqin (90–97) old fon, 40–47 / 100–107 fon.
fn color_table() {
    const NAMES: [[&str; 3]; 8] = [
        ["qora", "чёрный", "black"],
        ["qizil", "красный", "red"],
        ["yaşil", "зелёный", "green"],
        ["sariq", "жёлтый", "yellow"],
        ["kök", "синий", "blue"],
        ["binafşa", "пурпурный", "magenta"],
        ["moviy", "голубой", "cyan"],
        ["oq", "белый", "white"],
    ];
    let e = "\x1b"; // jadval doim rangli (namoyiş buyrug'i)
    let bold = tr(["qalin", "жирный", "bold"]);
    println!("  {:<10}{:<10}{:<8} {:<6}{}", "30–37", "90–97", "1;3x", "40–47", "100–107");
    for (k, name) in NAMES.iter().enumerate() {
        let name = tr(*name);
        // qora fonda oq, qolganlarida qora matn
        let ink = if k == 0 { 97 } else { 30 };
        println!(
            "  {e}[{}m{:<10}{e}[0m{e}[{}m{:<10}{e}[0m{e}[1;{}m{:<8}{e}[0m {e}[{};{}m {:>3} {e}[0m {e}[{};30m {:>3} {e}[0m",
            30 + k, name, 90 + k, name, 30 + k, bold, 40 + k, ink, 40 + k, 100 + k, 100 + k, e = e
        );
    }
}

/// "a/b/../c" → "a/c" (körinadigan yöl uçun).
fn normalize(path: &str) -> String {
    let (root, rest) = if let Some(r) = path.strip_prefix('~') { ("~", r) } else { ("", path) };
    let mut parts: Vec<&str> = Vec::new();
    for p in rest.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    if parts.is_empty() {
        return if root.is_empty() { String::from("/") } else { String::from(root) };
    }
    format!("{}/{}", root, parts.join("/"))
}

fn main() -> i64 {
    if zamin::args() == "--self-test" {
        return self_test();
    }
    RANG.store(zamin::env("TERM").as_deref() == Some("zamin-rang"), core::sync::atomic::Ordering::Relaxed);
    let history = fs::read(HISTORY_PATH).map(|d| History::from_text(&String::from_utf8_lossy(&d))).unwrap_or_else(|_| History::new());
    let mut sh = Shell { cwd: String::from("~"), background: Vec::new(), history, inbuf: Vec::new(), status: 0 };
    println!("{}", tr([
        "Zamin terminali. Buyruqlar röyxati uçun: yordam",
        "Терминал Zamin. Список команд: помощь",
        "Zamin terminal. For a list of commands: help",
    ]));
    loop {
        sh.reap_background();
        sh.prompt();
        let Some(line) = sh.read_line() else { return sh.status }; // Ctrl+D — çiqiş
        let line = match expand_history(&line, &sh.history.items) {
            Ok(Some(l)) => {
                println!("{}", l); // kengaytirilgan qator körsatiladi
                l
            }
            Ok(None) => line,
            Err(pat) => {
                zamin::eprintln!("  {}: {}", pat, tr(["tarixda topilmadi", "не найдено в истории", "event not found"]));
                sh.status = 1;
                continue;
            }
        };
        sh.remember(&line);
        if !sh.run_line(&line) {
            return sh.status;
        }
    }
}
