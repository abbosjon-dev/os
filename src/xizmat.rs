//! Xizmatlar: yuklanişda avtomatik işga tuşadigan va kuzatiladigan fon dasturlari
//! (masalan, `veb` HTTP serveri).
//!
//! Röyxat diskdagi sozlamalarda saqlanadi (`xizmat=nom uid dastur argumentlar`). Kuzatuvçi
//! yadro oqimi ("xizmatlar") har 500 ms da:
//!   * yoqilgan, lekin işlamayotgan xizmatni işga tuşiradi (stdin — böş, stdout/stderr —
//!     quvur orqali xizmat jurnaliga, oxirgi 8 KB);
//!   * tugagan xizmatni qayta tuşiradi (60 soniyada 5 martadan köp yiqilsa — "xato" holati,
//!     qayta urinilmaydi, `xizmat boşla` bilan qölda tiklanadi);
//!   * töxtatilgan xizmatga teğmaydi.
//! Xizmat uni qöşgan administrator nomidan (uid) işlaydi.

use crate::sync::SpinLock;
use crate::task::{self, Pid};
use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const LOG_MAX: usize = 8 * 1024;
const MAX_SERVICES: usize = 16;
/// Qisqa vaqtda köp yiqiliş çegarasi
const CRASH_WINDOW_MS: u64 = 60_000;
const CRASH_LIMIT: usize = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// Yoqilgan, navbatdagi tekşiruvda işga tuşadi
    Starting,
    Running,
    /// Qölda töxtatilgan
    Stopped,
    /// Köp yiqildi yoki dastur topilmadi
    Failed,
}

impl State {
    fn text(self) -> &'static str {
        match self {
            State::Starting => "boşlanmoqda",
            State::Running => "işlayapti",
            State::Stopped => "töxtatilgan",
            State::Failed => "xato",
        }
    }
}

struct Service {
    name: String,
    uid: u32,
    prog: String,
    args: String,
    state: State,
    pid: Option<Pid>,
    out: Option<usize>,
    log: VecDeque<u8>,
    crashes: VecDeque<u64>,
    restarts: u32,
    last_exit: Option<i64>,
    /// `qayta`: jarayon tugagaç yana işga tuşiriladi
    want_restart: bool,
}

static SERVICES: SpinLock<Vec<Service>> = SpinLock::new(Vec::new());

/// Xizmat nomi: 1–24 belgi, harf/raqam/`-`/`_`.
pub fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.chars().count() <= 24 && n.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

/// Sozlama qatori ("nom uid dastur argumentlar") tahlili.
pub fn parse_line(v: &str) -> Option<(String, u32, String, String)> {
    let mut it = v.trim().splitn(4, ' ');
    let name = it.next()?;
    let uid = it.next()?.parse::<u32>().ok()?;
    let prog = it.next()?;
    let args = it.next().unwrap_or("").trim();
    if !valid_name(name) || prog.is_empty() || prog.contains(char::is_whitespace) {
        return None;
    }
    Some((String::from(name), uid, String::from(prog), String::from(args)))
}

fn new_service(name: String, uid: u32, prog: String, args: String) -> Service {
    Service {
        name,
        uid,
        prog,
        args,
        state: State::Starting,
        pid: None,
        out: None,
        log: VecDeque::new(),
        crashes: VecDeque::new(),
        restarts: 0,
        last_exit: None,
        want_restart: false,
    }
}

/// Sozlamalar matnidan ("xizmat=" qatorlari) röyxatni tiklaydi (yuklanişda).
pub fn from_text(text: &str) {
    let mut s = SERVICES.lock();
    for line in text.lines() {
        if let Some((name, uid, prog, args)) = line.strip_prefix("xizmat=").and_then(parse_line) {
            if s.len() < MAX_SERVICES && !s.iter().any(|x| x.name == name) {
                s.push(new_service(name, uid, prog, args));
            }
        }
    }
}

/// Sozlamalar matni uçun.
pub fn to_text() -> String {
    let s = SERVICES.lock();
    let mut t = String::new();
    for x in s.iter() {
        t += &format!("xizmat={} {} {}", x.name, x.uid, x.prog);
        if !x.args.is_empty() {
            t.push(' ');
            t += &x.args;
        }
        t.push('\n');
    }
    t
}

/// Kuzatuvçi oqimni işga tuşiradi (yuklaniş oxirida).
pub fn start_supervisor() {
    let _ = task::spawn_kernel("xizmatlar", supervisor, 0);
}

extern "C" fn supervisor(_: usize) {
    task::sleep_ms(500);
    loop {
        tick();
        task::sleep_ms(500);
    }
}

fn program_path(prog: &str) -> String {
    if prog.starts_with('/') { String::from(prog) } else { format!("/dasturlar/{}", prog) }
}

/// Bitta kuzatuv qadami.
fn tick() {
    let now = crate::timer::uptime_ms();
    let mut to_start: Vec<(usize, String, u32, String, String)> = Vec::new();
    {
        let mut s = SERVICES.lock();
        for (i, x) in s.iter_mut().enumerate() {
            drain(x);
            if let Some(pid) = x.pid {
                match task::try_wait(pid) {
                    Some(None) => continue, // işlayapti
                    Some(Some(code)) => x.last_exit = Some(code),
                    None => {}
                }
                x.pid = None;
                drain(x);
                if let Some(o) = x.out.take() {
                    crate::pipe::release(o, false);
                }
                if x.state == State::Stopped && x.want_restart {
                    x.want_restart = false;
                    x.state = State::Starting;
                } else if x.state == State::Running {
                    // kutilmaganda tugadi — qayta tuşiriladi (çeklov bilan)
                    x.crashes.push_back(now);
                    while x.crashes.front().is_some_and(|&t| now - t > CRASH_WINDOW_MS) {
                        x.crashes.pop_front();
                    }
                    if x.crashes.len() >= CRASH_LIMIT {
                        x.state = State::Failed;
                        log_line(x, "60 s da 5 marta tugadi — töxtatildi");
                    } else {
                        x.state = State::Starting;
                        x.restarts += 1;
                    }
                }
            }
            if x.state == State::Starting && x.pid.is_none() {
                to_start.push((i, x.name.clone(), x.uid, x.prog.clone(), x.args.clone()));
            }
        }
    }
    for (i, name, uid, prog, args) in to_start {
        let result = spawn(&name, uid, &prog, &args);
        let mut s = SERVICES.lock();
        let Some(x) = s.get_mut(i).filter(|x| x.name == name) else {
            // röyxat özgarib ulgurdi — jarayonni töxtatamiz
            if let Ok((pid, out)) = result {
                task::kill(pid);
                crate::pipe::release(out, false);
            }
            continue;
        };
        match result {
            Ok((pid, out)) => {
                x.pid = Some(pid);
                x.out = Some(out);
                x.state = State::Running;
                crate::println!("[xizm] {}: işga tuşdi (PID {})", name, pid);
            }
            Err(e) => {
                x.state = State::Failed;
                log_line(x, e);
            }
        }
    }
}

fn spawn(name: &str, uid: u32, prog: &str, args: &str) -> Result<(Pid, usize), &'static str> {
    let image = crate::fs::read_program(&program_path(prog)).map_err(|_| "dastur topilmadi")?;
    let inp = crate::pipe::create_raw(); // yozuvçisi yöq: stdin darhol EOF
    let out = crate::pipe::create_raw();
    crate::pipe::add_ref(out, false); // öquvçi — kuzatuvçi
    let opts = task::SpawnOptions {
        detached: false,
        parent: 0,
        stdio: [task::Handle::PipeRead(inp), task::Handle::PipeWrite(out), task::Handle::PipeWrite(out)],
        env: alloc::vec![
            (String::from("PATH"), String::from("/dasturlar")),
            (String::from("XIZMAT"), String::from(name)),
        ],
        trusted: false,
        cwd: String::from("/"),
        uid,
        jail: None,
        extra: None,
    };
    let pname = prog.rsplit('/').next().unwrap_or(prog);
    match task::spawn_user(pname, &image, args, opts) {
        Ok(pid) => Ok((pid, out)),
        Err(_) => {
            crate::pipe::add_ref(inp, false);
            crate::pipe::release(inp, false);
            crate::pipe::release(out, false);
            Err("işga tuşirib bölmadi")
        }
    }
}

fn drain(x: &mut Service) {
    let Some(o) = x.out else { return };
    while let Some(data) = crate::pipe::try_read(o, 4096) {
        if data.is_empty() {
            break;
        }
        x.log.extend(data);
        while x.log.len() > LOG_MAX {
            x.log.pop_front();
        }
    }
}

fn log_line(x: &mut Service, msg: &str) {
    x.log.extend(format!("[xizmat] {}\n", msg).bytes());
    while x.log.len() > LOG_MAX {
        x.log.pop_front();
    }
}

/// Röyxat matni: har qatorda "nom\tholat\tpid\tqayta\tuid\tdastur argumentlar".
pub fn list() -> String {
    let s = SERVICES.lock();
    let mut t = String::new();
    for x in s.iter() {
        t += &format!(
            "{}\t{}\t{}\t{}\t{}\t{}{}{}\n",
            x.name,
            x.state.text(),
            x.pid.map_or(String::from("-"), |p| format!("{}", p)),
            x.restarts,
            crate::accounts::username_of(x.uid),
            x.prog,
            if x.args.is_empty() { "" } else { " " },
            x.args
        );
    }
    t
}

pub fn log(name: &str) -> Option<String> {
    let mut s = SERVICES.lock();
    let x = s.iter_mut().find(|x| x.name == name)?;
    drain(x);
    let (a, b) = x.log.as_slices();
    let mut v = Vec::with_capacity(a.len() + b.len());
    v.extend_from_slice(a);
    v.extend_from_slice(b);
    Some(String::from_utf8_lossy(&v).into_owned())
}

#[derive(Debug, PartialEq)]
pub enum Error {
    NotFound,
    Exists,
    Invalid,
    Full,
}

/// Xizmatni yoqadi (töxtatilgan yoki xato holatidan).
pub fn start(name: &str) -> Result<(), Error> {
    let mut s = SERVICES.lock();
    let x = s.iter_mut().find(|x| x.name == name).ok_or(Error::NotFound)?;
    if x.pid.is_none() {
        x.state = State::Starting;
        x.crashes.clear();
    }
    Ok(())
}

/// Xizmatni töxtatadi (jarayon tugatiladi, qayta tuşirilmaydi).
pub fn stop(name: &str) -> Result<(), Error> {
    let pid = {
        let mut s = SERVICES.lock();
        let x = s.iter_mut().find(|x| x.name == name).ok_or(Error::NotFound)?;
        x.state = State::Stopped;
        log_line(x, "töxtatildi");
        x.pid
    };
    if let Some(p) = pid {
        task::kill(p);
    }
    Ok(())
}

/// Qayta işga tuşiradi: töxtatadi va yana yoqadi (jarayon tugagaç kuzatuvçi tuşiradi).
pub fn restart(name: &str) -> Result<(), Error> {
    stop(name)?;
    let mut s = SERVICES.lock();
    if let Some(x) = s.iter_mut().find(|x| x.name == name) {
        x.crashes.clear();
        if x.pid.is_some() {
            x.want_restart = true; // tugagaç kuzatuvçi qayta tuşiradi
        } else {
            x.state = State::Starting;
        }
    }
    Ok(())
}

/// Yangi xizmat qöşadi va sozlamalarga yozadi.
pub fn add(name: &str, uid: u32, prog: &str, args: &str) -> Result<(), Error> {
    let line = format!("{} {} {} {}", name, uid, prog, args);
    let (name, uid, prog, args) = parse_line(&line).ok_or(Error::Invalid)?;
    if crate::fs::read_program(&program_path(&prog)).is_err() {
        return Err(Error::NotFound);
    }
    {
        let mut s = SERVICES.lock();
        if s.iter().any(|x| x.name == name) {
            return Err(Error::Exists);
        }
        if s.len() >= MAX_SERVICES {
            return Err(Error::Full);
        }
        s.push(new_service(name, uid, prog, args));
    }
    crate::config::save_current();
    Ok(())
}

/// Xizmatni öçiradi (töxtatadi va röyxatdan olib taşlaydi).
pub fn remove(name: &str) -> Result<(), Error> {
    stop(name)?;
    {
        let mut s = SERVICES.lock();
        if let Some(i) = s.iter().position(|x| x.name == name) {
            let x = s.remove(i);
            if let Some(o) = x.out {
                crate::pipe::release(o, false);
            }
        }
    }
    crate::config::save_current();
    Ok(())
}

/// Sof mantiq sinovi: sozlama qatori tahlili va nomlar.
pub fn self_test() -> usize {
    let ok = [
        (parse_line("veb 1000 veb 80 /veb"), Some(("veb", 1000, "veb", "80 /veb"))),
        (parse_line("soat-1 0 /dasturlar/soat"), Some(("soat-1", 0, "/dasturlar/soat", ""))),
        (parse_line("  a_b 5 x   y  z "), Some(("a_b", 5, "x", "y  z"))),
        (parse_line("veb abc veb"), None),
        (parse_line("veb 1"), None),
        (parse_line("a/b 1 veb"), None),
        (parse_line(""), None),
    ];
    for (k, (got, want)) in ok.iter().enumerate() {
        let got = got.as_ref().map(|(n, u, p, a)| (n.as_str(), *u, p.as_str(), a.as_str()));
        assert_eq!(got, *want, "xizmat qatori {}", k);
    }
    assert!(valid_name("öqi_1") && !valid_name("") && !valid_name("a b") && !valid_name(&"x".repeat(25)));
    ok.len() + 4
}
