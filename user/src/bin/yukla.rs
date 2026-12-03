//! yukla — HTTP orqali sahifani yuklab, ekranga (yoki faylga) çiqaradi.
//!   yukla example.com [/yöl]        — ekranga
//!   yukla example.com /yöl > fayl   — faylga (terminal yönaltirişi)
#![no_std]
#![no_main]

use zamin::net::{self, Tcp};
use zamin::{String, format, println, tr};

zamin::entry!(main);

fn main() -> i64 {
    let mut it = zamin::args().trim().split_whitespace();
    let mut first = it.next().unwrap_or("");
    let mut https = first == "-s";
    if https {
        first = it.next().unwrap_or("");
    }
    if first.is_empty() {
        println!("{}", tr(["Foydalaniş: yukla [-s] <host[:port]> [/yöl] yoki yukla http://host:port/yöl  (-s: HTTPS)", "Использование: yukla [-s] <хост[:порт]> [/путь] или yukla http://хост:порт/путь", "Usage: yukla [-s] <host[:port]> [/path] or yukla http://host:port/path"]));
        return 2;
    }
    // URL ham qabul qilinadi: http://host:port/yöl, https://host/yöl, host:port
    let mut rest = first;
    if let Some(r) = rest.strip_prefix("http://") {
        rest = r;
    } else if let Some(r) = rest.strip_prefix("https://") {
        rest = r;
        https = true;
    }
    let (hostport, url_path) = match rest.find('/') {
        Some(i) => (&rest[..i], Some(&rest[i..])),
        None => (rest, None),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => match p.parse::<u16>() {
            Ok(p) if p > 0 => (h, p),
            _ => {
                zamin::eprintln!("{}: {}", tr(["notöğri port", "неверный порт", "bad port"]), p);
                return 2;
            }
        },
        None => (hostport, if https { 443 } else { 80 }),
    };
    let path = url_path.unwrap_or_else(|| it.next().unwrap_or("/"));
    let local = host.eq_ignore_ascii_case("localhost") || host.starts_with("127.");
    if !local && !net::info().configured {
        println!("{}", tr(["Tarmoq sozlanmagan.", "Сеть не настроена.", "Network is not configured."]));
        return 1;
    }
    let ip = match net::resolve(host) {
        Ok(ip) => ip,
        Err(e) => {
            zamin::eprintln!("{}: {}", host, e);
            return 1;
        }
    };
    let host_hdr = if port == 80 || port == 443 { String::from(host) } else { format!("{}:{}", host, port) };
    let req = format!("GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nUser-Agent: ZaminOS\r\n\r\n", path, host_hdr);
    let mut body = zamin::Vec::new();
    if https {
        let Ok(conn) = zamin::net::Tls::connect(ip, port, host) else {
            zamin::eprintln!("{}", tr(["TLS ulanib bölmadi", "не удалось установить TLS", "TLS connect failed"]));
            return 1;
        };
        if conn.send(req.as_bytes()).is_err() {
            return 1;
        }
        loop {
            let chunk = conn.recv(8192);
            if chunk.is_empty() {
                break;
            }
            body.extend_from_slice(&chunk);
        }
    } else {
        let Ok(conn) = Tcp::connect(ip, port) else {
            zamin::eprintln!("{}", tr(["ulanib bölmadi", "не удалось подключиться", "could not connect"]));
            return 1;
        };
        if conn.send(req.as_bytes()).is_err() {
            return 1;
        }
        loop {
            let chunk = conn.recv(4096, 5000);
            if chunk.is_empty() {
                break;
            }
            body.extend_from_slice(&chunk);
        }
    }
    // Sarlavhalardan keyin (bos qator) — faqat tanani çiqaramiz
    let text = String::from_utf8_lossy(&body);
    let out = text.split_once("\r\n\r\n").map_or(text.as_ref(), |(_, b)| b);
    zamin::write(out.as_bytes());
    0
}
