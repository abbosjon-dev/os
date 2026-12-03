//! veb — oddiy statik HTTP/1.1 fayl serveri.
//!
//! Foydalaniş: `veb [port] [papka]` (standart: 8080 va joriy papka).
//! GET va HEAD, index.html, MIME turlari, papka röyxati, 404/403/405,
//! `..` orqali papkadan çiqişga yöl qöyilmaydi. 1024 dan kiçik port — faqat administrator.
//! Har ulaniş alohida oqimda (bir vaqtda eng köpi 8 ta), HTTP/1.1 keep-alive (bitta ulanişda
//! ketma-ket sörovlar, 5 s böş turiş, 100 sörovgaça).
#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};
use zamin::fs;
use zamin::net::{self, Listener, Tcp};
use zamin::{eprintln, println, tr};

zamin::entry!(main);

/// Sörov sarlavhasining eng katta hajmi
const MAX_HEAD: usize = 8192;
/// Bir vaqtda xizmat qilinadigan ulanişlar (oqimlar)
const MAX_WORKERS: usize = 8;
/// Bitta ulanişdagi sörovlar çegarasi
const MAX_REQUESTS: usize = 100;
/// Keep-alive: keyingi sörovni kutiş
const IDLE_MS: u64 = 5000;

fn main() -> i64 {
    let mut port: u16 = 8080;
    let mut root = String::new();
    for a in zamin::args().split_whitespace() {
        if a == "--sinov" {
            return self_test();
        }
        match a.parse::<u16>() {
            Ok(p) if p > 0 => port = p,
            _ => root = String::from(a),
        }
    }
    if root.is_empty() {
        root = String::from("."); // joriy papka
    }
    let root = String::from(root.trim_end_matches('/'));
    let lst = match Listener::bind(port) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("veb: {} {}: {}", tr(["portni tinglab bölmadi", "не удалось слушать порт", "cannot listen on port"]), port, e);
            return 1;
        }
    };
    println!(
        "veb: http://{}:{}/ → {} ({})",
        net::ip_string(net::info().ip),
        port,
        if root.is_empty() { "/" } else { &root },
        tr(["töxtatiş: Ctrl+C", "остановка: Ctrl+C", "stop: Ctrl+C"])
    );
    let root = Arc::new(root);
    let mut workers: Vec<(zamin::thread::JoinHandle, Arc<AtomicBool>)> = Vec::new();
    loop {
        // tugagan oqimlarni yiğiştiramiz (steklari böşatiladi)
        let mut i = 0;
        while i < workers.len() {
            if workers[i].1.load(Ordering::Acquire) {
                workers.swap_remove(i).0.join();
            } else {
                i += 1;
            }
        }
        if workers.len() >= MAX_WORKERS {
            zamin::sleep_ms(5);
            continue;
        }
        match lst.accept(1000) {
            Ok(Some((conn, ip, pport))) => {
                let done = Arc::new(AtomicBool::new(false));
                let (d2, r2) = (done.clone(), root.clone());
                let h = zamin::thread::spawn(move || {
                    serve(&conn, &r2, ip, pport);
                    drop(conn); // ulaniş yopiladi
                    d2.store(true, Ordering::Release);
                    0
                });
                workers.push((h, done));
            }
            Ok(None) => {}
            Err(e) => {
                eprintln!("veb: {}", e);
                return 1;
            }
        }
    }
}

/// Javob konteksti: ulaniş, HEAD sörovimi (tana jönatilmaydi), ulaniş oçiq qoladimi.
struct Out<'a> {
    conn: &'a Tcp,
    head: bool,
    keep: bool,
}

/// Sarlavhalarda nom böyiça qiymat (katta-kiçik harf farqsiz).
fn header<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

/// Keep-alive qoidasi: HTTP/1.1 — "Connection: close" bölmasa oçiq; HTTP/1.0 — faqat
/// "Connection: keep-alive" bölsa.
fn keep_alive(version: &str, connection: Option<&str>) -> bool {
    let c = connection.map(|c| c.to_ascii_lowercase());
    match version {
        "HTTP/1.1" => !c.as_deref().is_some_and(|c| c.contains("close")),
        "HTTP/1.0" => c.as_deref().is_some_and(|c| c.contains("keep-alive")),
        _ => false,
    }
}

/// Bitta ulanişga xizmat: keep-alive bilan ketma-ket sörovlar.
fn serve(conn: &Tcp, root: &str, ip: net::Ip, pport: u16) {
    let mut buf: Vec<u8> = Vec::new();
    for _ in 0..MAX_REQUESTS {
        let start = zamin::uptime_ms();
        let end = loop {
            if let Some(e) = find(&buf, b"\r\n\r\n") {
                break e + 4;
            }
            if buf.len() > MAX_HEAD || zamin::uptime_ms() - start > IDLE_MS {
                if !buf.is_empty() {
                    let o = Out { conn, head: false, keep: false };
                    respond(&o, 400, "text/plain; charset=utf-8", b"400 Bad Request\n", &[]);
                }
                return;
            }
            let part = conn.recv(4096, 500);
            if part.is_empty() && conn.closed() {
                return; // mijoz ulanişni yopdi
            }
            buf.extend_from_slice(&part);
        };
        let head: Vec<u8> = buf.drain(..end).collect();
        let text = core::str::from_utf8(&head).unwrap_or("");
        let line = text.lines().next().unwrap_or("");
        let mut parts = line.split(' ');
        let (method, target, version) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        // Tanali sörovlarni (POST va h.k.) qabul qilmaymiz — ulaniş yopiladi
        let has_body = header(text, "Content-Length").is_some_and(|v| v != "0") || header(text, "Transfer-Encoding").is_some();
        let keep = keep_alive(version, header(text, "Connection")) && !has_body;
        let o = Out { conn, head: method == "HEAD", keep };
        let status = if method != "GET" && method != "HEAD" {
            let o = Out { conn, head: false, keep: false };
            respond(&o, 405, "text/plain; charset=utf-8", b"405 Method Not Allowed\n", &[("Allow", "GET, HEAD")]);
            405
        } else {
            handle(&o, root, target)
        };
        println!("{} {}:{} {} {} {}", clock(), net::ip_string(ip), pport, method, target, status);
        if !keep || status == 405 {
            return;
        }
    }
}

/// GET/HEAD: natija — HTTP holat kodi.
fn handle(o: &Out, root: &str, target: &str) -> u16 {
    let Some(path) = clean_path(target) else {
        respond(o, 403, "text/plain; charset=utf-8", b"403 Forbidden\n", &[]);
        return 403;
    };
    let full = format!("{}{}", root, path);
    // papkami?
    if let Ok(list) = fs::entries(&full) {
        if !path.ends_with('/') {
            let loc = format!("{}/", path);
            respond(o, 301, "text/plain; charset=utf-8", b"301 Moved Permanently\n", &[("Location", &loc)]);
            return 301;
        }
        let index = format!("{}/index.html", full.trim_end_matches('/'));
        if let Ok(data) = fs::read(&index) {
            respond(o, 200, "text/html; charset=utf-8", &data, &[]);
            return 200;
        }
        let page = listing(&path, &list);
        respond(o, 200, "text/html; charset=utf-8", page.as_bytes(), &[]);
        return 200;
    }
    match fs::read(&full) {
        Ok(data) => {
            respond(o, 200, mime(&path), &data, &[]);
            200
        }
        Err(e) if e.0 == zamin::abi::ERR_DENIED => {
            respond(o, 403, "text/plain; charset=utf-8", b"403 Forbidden\n", &[]);
            403
        }
        Err(_) => {
            let body = format!(
                "<!doctype html><meta charset=utf-8><title>404</title><h1>404</h1><p>{}: <code>{}</code></p><hr><small>Zamin OS veb</small>\n",
                tr(["Topilmadi", "Не найдено", "Not found"]),
                escape(&path)
            );
            respond(o, 404, "text/html; charset=utf-8", body.as_bytes(), &[]);
            404
        }
    }
}

fn respond(o: &Out, code: u16, ctype: &str, body: &[u8], extra: &[(&str, &str)]) {
    let (conn, is_head) = (o.conn, o.head);
    let mut h = format!(
        "HTTP/1.1 {} {}\r\nServer: Zamin-veb\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: {}\r\n",
        code,
        reason(code),
        ctype,
        body.len(),
        if o.keep { "keep-alive" } else { "close" }
    );
    for (k, v) in extra {
        h += &format!("{}: {}\r\n", k, v);
    }
    h += "\r\n";
    if is_head || body.len() < 16 * 1024 {
        let mut all = h.into_bytes();
        if !is_head {
            all.extend_from_slice(body);
        }
        let _ = conn.send(&all);
    } else {
        let _ = conn.send(h.as_bytes());
        for chunk in body.chunks(32 * 1024) {
            if conn.send(chunk).is_err() {
                break;
            }
        }
    }
}

fn reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        301 => "Moved Permanently",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    }
}

fn find(h: &[u8], needle: &[u8]) -> Option<usize> {
    h.windows(needle.len()).position(|w| w == needle)
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Sörov manzilini tozalaydi: so'rov qatori (?…) va #… olib taşlanadi, %XX dekodlanadi,
/// "." va böş qismlar taşlanadi. ".." yoki boşqarish belgisi bölsa — None (taqiqlangan).
/// Natija doim "/" bilan boşlanadi; oxiridagi "/" saqlanadi.
fn clean_path(target: &str) -> Option<String> {
    let t = target.split(['?', '#']).next().unwrap_or("");
    if !t.starts_with('/') {
        return None;
    }
    let b = t.as_bytes();
    let mut raw = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            raw.push(hex(b[i + 1])? * 16 + hex(b[i + 2])?);
            i += 3;
        } else if b[i] == b'%' {
            return None;
        } else {
            raw.push(b[i]);
            i += 1;
        }
    }
    let s = String::from_utf8(raw).ok()?;
    if s.chars().any(|c| c.is_control() || c == '\\') {
        return None;
    }
    let mut out = String::new();
    for seg in s.split('/') {
        match seg {
            "" | "." => {}
            ".." => return None,
            _ => {
                out.push('/');
                out += seg;
            }
        }
    }
    if out.is_empty() || s.ends_with('/') {
        out.push('/');
    }
    Some(out)
}

fn mime(path: &str) -> &'static str {
    let ext = path.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "txt" | "md" | "rs" | "toml" | "sh" | "log" => "text/plain; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "wasm" => "application/wasm",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "xml" => "application/xml",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '<' => o += "&lt;",
            '>' => o += "&gt;",
            '&' => o += "&amp;",
            '"' => o += "&quot;",
            _ => o.push(c),
        }
    }
    o
}

/// Manzil qismini %XX bilan kodlaydi (havola uçun).
fn url_enc(s: &str) -> String {
    let mut o = String::new();
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            o.push(b as char);
        } else {
            o += &format!("%{:02X}", b);
        }
    }
    o
}

fn listing(path: &str, list: &[fs::Entry]) -> String {
    let mut items: Vec<&fs::Entry> = list.iter().collect();
    items.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
    let mut h = format!(
        "<!doctype html><meta charset=utf-8><title>{1} {0} — Zamin veb</title>\
         <style>body{{font-family:sans-serif;margin:2em}}td{{padding:2px 12px}}</style>\
         <h1>{1} {0}</h1><table>",
        escape(path),
        tr(["Papka", "Папка", "Index of"])
    );
    if path != "/" {
        h += "<tr><td><a href=\"../\">../</a></td><td></td></tr>";
    }
    for e in items {
        let name = if e.is_dir { format!("{}/", e.name) } else { e.name.clone() };
        let size = if e.is_dir { String::from("-") } else { format!("{}", e.size) };
        h += &format!("<tr><td><a href=\"{}\">{}</a></td><td align=right>{}</td></tr>", url_enc(&name), escape(&name), size);
    }
    h += "</table><hr><small>Zamin OS veb</small>\n";
    h
}

fn clock() -> String {
    let s = zamin::uptime_ms() / 1000;
    format!("[{:>5}s]", s)
}

/// Ichki sinov: manzil tozalaş va MIME.
fn self_test() -> i64 {
    let cases: &[(&str, Option<&str>)] = &[
        ("/", Some("/")),
        ("/a/b.txt", Some("/a/b.txt")),
        ("/a//b/./c", Some("/a/b/c")),
        ("/papka/", Some("/papka/")),
        ("/x?y=1#z", Some("/x")),
        ("/%C3%B6q%20i", Some("/öq i")),
        ("/../etc", None),
        ("/a/../../b", None),
        ("/%2e%2e/x", None),
        ("/a%2F..%2Fb", None),
        ("noslash", None),
        ("/%zz", None),
        ("/%4", None),
        ("/a%00b", None),
    ];
    let mut ok = 0;
    for (inp, want) in cases {
        let got = clean_path(inp);
        if got.as_deref() == *want {
            ok += 1;
        } else {
            println!("XATO: clean_path({:?}) = {:?}, kutilgan {:?}", inp, got, want);
        }
    }
    let mimes = [("a.html", "text/html"), ("x.PNG", "image/png"), ("y", "application/octet-stream"), ("z.css", "text/css")];
    for (p, m) in mimes {
        if mime(p).starts_with(m) {
            ok += 1;
        } else {
            println!("XATO: mime({})", p);
        }
    }
    let ka = [
        ("HTTP/1.1", None, true),
        ("HTTP/1.1", Some("close"), false),
        ("HTTP/1.1", Some("Keep-Alive"), true),
        ("HTTP/1.0", None, false),
        ("HTTP/1.0", Some("keep-alive"), true),
        ("HTTP/2", None, false),
    ];
    for (v, c, want) in ka {
        if keep_alive(v, c) == want {
            ok += 1;
        } else {
            println!("XATO: keep_alive({}, {:?})", v, c);
        }
    }
    let hd = "GET / HTTP/1.1\r\nHost: x\r\nconnection:  Close \r\n\r\n";
    if header(hd, "Connection") == Some("Close") && header(hd, "HOST") == Some("x") && header(hd, "Yoq").is_none() {
        ok += 1;
    } else {
        println!("XATO: header()");
    }
    let total = cases.len() + mimes.len() + ka.len() + 1;
    println!("veb sinov: {}/{}", ok, total);
    if ok == total { 0 } else { 1 }
}
