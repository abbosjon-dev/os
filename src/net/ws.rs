//! WebSocket mijozi (RFC 6455): ws:// va wss:// (TLS 1.3 ustida), qöl berişiş (HTTP/1.1
//! Upgrade), niqoblangan kadrlar, matn/ikkilik xabarlar, bölaklangan kadrlar, ping → pong,
//! yopiş kodi. Öqiş kutmasdan (poll) — brauzer taymerida çaqiriladi.

use alloc::string::String;
use alloc::vec::Vec;
use alloc::format;

use super::{dns, http, tcp, tls};

pub enum Msg {
    Text(String),
    Bin(Vec<u8>),
    Close(u16, String),
}

pub struct Ws {
    id: usize,
    secure: bool,
    buf: Vec<u8>,
    frag: Vec<u8>,
    frag_op: u8,
    pub closed: bool,
    pub protocol: String,
}

/// Kadr tuziş (mijoz → server: doim niqoblangan).
pub fn frame(op: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut f = Vec::with_capacity(payload.len() + 14);
    f.push(0x80 | (op & 0x0f));
    let n = payload.len();
    if n < 126 {
        f.push(0x80 | n as u8);
    } else if n < 65536 {
        f.push(0x80 | 126);
        f.extend_from_slice(&(n as u16).to_be_bytes());
    } else {
        f.push(0x80 | 127);
        f.extend_from_slice(&(n as u64).to_be_bytes());
    }
    f.extend_from_slice(&mask);
    for (i, b) in payload.iter().enumerate() {
        f.push(b ^ mask[i & 3]);
    }
    f
}

/// Buferdan bitta kadrni ajratiş: (fin, op, mazmun, işlatilgan baytlar). To'liq bölmasa — None.
pub fn parse_frame(b: &[u8]) -> Option<(bool, u8, Vec<u8>, usize)> {
    if b.len() < 2 {
        return None;
    }
    let fin = b[0] & 0x80 != 0;
    let op = b[0] & 0x0f;
    let masked = b[1] & 0x80 != 0;
    let mut len = (b[1] & 0x7f) as usize;
    let mut p = 2;
    if len == 126 {
        if b.len() < 4 {
            return None;
        }
        len = u16::from_be_bytes([b[2], b[3]]) as usize;
        p = 4;
    } else if len == 127 {
        if b.len() < 10 {
            return None;
        }
        let mut a = [0u8; 8];
        a.copy_from_slice(&b[2..10]);
        len = u64::from_be_bytes(a) as usize;
        p = 10;
    }
    if len > 16 * 1024 * 1024 {
        return Some((true, 8, Vec::new(), b.len())); // juda katta — yopamiz
    }
    let mask = if masked {
        if b.len() < p + 4 {
            return None;
        }
        let m = [b[p], b[p + 1], b[p + 2], b[p + 3]];
        p += 4;
        Some(m)
    } else {
        None
    };
    if b.len() < p + len {
        return None;
    }
    let mut data = b[p..p + len].to_vec();
    if let Some(m) = mask {
        for (i, x) in data.iter_mut().enumerate() {
            *x ^= m[i & 3];
        }
    }
    Some((fin, op, data, p + len))
}

/// ws(s)://xost/yöl ga ulaniş va qöl berişiş.
pub fn connect(url: &str, protocols: &str) -> Result<Ws, String> {
    let (secure, http_url) = if let Some(r) = url.strip_prefix("wss://") {
        (true, format!("https://{}", r))
    } else if let Some(r) = url.strip_prefix("ws://") {
        (false, format!("http://{}", r))
    } else if url.starts_with("https://") || url.starts_with("http://") {
        (url.starts_with("https://"), String::from(url))
    } else {
        return Err(String::from("SyntaxError: ws:// yoki wss:// manzil kerak"));
    };
    let u = http::parse_url(&http_url).ok_or_else(|| String::from("manzil noto'g'ri"))?;
    let ip = dns::resolve(&u.host).ok_or_else(|| format!("{} — DNS topilmadi", u.host))?;
    let id = if secure { tls::connect(ip, u.port, &u.host) } else { tcp::connect(ip, u.port) }.ok_or_else(|| String::from("ulanib bölmadi"))?;
    let key = crate::jsx::b64_encode(&crate::random::bytes::<16>());
    let host = if (secure && u.port == 443) || (!secure && u.port == 80) { u.host.clone() } else { format!("{}:{}", u.host, u.port) };
    let mut req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\nUser-Agent: ZaminBrauzer\r\n",
        u.path, host, key
    );
    if !protocols.is_empty() {
        req.push_str(&format!("Sec-WebSocket-Protocol: {}\r\n", protocols));
    }
    req.push_str("\r\n");
    let mut ws = Ws { id, secure, buf: Vec::new(), frag: Vec::new(), frag_op: 0, closed: false, protocol: String::new() };
    if !ws.raw_send(req.as_bytes()) {
        ws.shutdown();
        return Err(String::from("so'rov yuborilmadi"));
    }
    // javob sarlavhasi
    let start = crate::timer::uptime_ms();
    let end = loop {
        if let Some(p) = ws.buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p;
        }
        if crate::timer::uptime_ms() - start > 8000 || ws.buf.len() > 16384 {
            ws.shutdown();
            return Err(String::from("qöl berişiş javobi kelmadi"));
        }
        let chunk = if secure { tls::recv(id, 4096) } else { tcp::recv(id, 4096, 2000) };
        if chunk.is_empty() && secure {
            ws.shutdown();
            return Err(String::from("ulaniş yopildi"));
        }
        ws.buf.extend_from_slice(&chunk);
    };
    let head = String::from_utf8_lossy(&ws.buf[..end]).into_owned();
    ws.buf.drain(..end + 4);
    let status = head.split_whitespace().nth(1).unwrap_or("");
    if status != "101" {
        ws.shutdown();
        return Err(format!("server {} javobini berdi (101 kutilgan edi)", status));
    }
    for line in head.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("sec-websocket-protocol") {
                ws.protocol = String::from(v.trim());
            }
        }
    }
    Ok(ws)
}

impl Ws {
    fn raw_send(&self, data: &[u8]) -> bool {
        if self.secure {
            tls::send(self.id, data)
        } else {
            tcp::send(self.id, data)
        }
    }

    fn shutdown(&mut self) {
        if self.secure {
            tls::close(self.id);
        } else {
            tcp::close(self.id);
        }
        self.closed = true;
    }

    pub fn send_text(&mut self, s: &str) -> bool {
        !self.closed && self.raw_send(&frame(1, s.as_bytes(), crate::random::bytes::<4>()))
    }

    pub fn send_bin(&mut self, d: &[u8]) -> bool {
        !self.closed && self.raw_send(&frame(2, d, crate::random::bytes::<4>()))
    }

    pub fn close(&mut self, code: u16, reason: &str) {
        if self.closed {
            return;
        }
        let mut p = code.to_be_bytes().to_vec();
        p.extend_from_slice(&reason.as_bytes()[..reason.len().min(123)]);
        self.raw_send(&frame(8, &p, crate::random::bytes::<4>()));
        self.shutdown();
    }

    /// Kelgan xabarlar (kutmasdan).
    pub fn poll(&mut self) -> Vec<Msg> {
        let mut out = Vec::new();
        if self.closed && self.buf.is_empty() {
            return out;
        }
        if !self.closed {
            if self.secure {
                let (d, closed) = tls::try_recv(self.id, 1 << 20);
                self.buf.extend_from_slice(&d);
                if closed && d.is_empty() {
                    self.closed = true;
                    out.push(Msg::Close(1006, String::new()));
                }
            } else {
                let d = tcp::recv(self.id, 1 << 20, 0);
                self.buf.extend_from_slice(&d);
            }
        }
        while let Some((fin, op, data, used)) = parse_frame(&self.buf) {
            self.buf.drain(..used);
            match op {
                0 | 1 | 2 => {
                    if op != 0 {
                        self.frag_op = op;
                        self.frag.clear();
                    }
                    self.frag.extend_from_slice(&data);
                    if fin {
                        let d = core::mem::take(&mut self.frag);
                        out.push(if self.frag_op == 1 { Msg::Text(String::from_utf8_lossy(&d).into_owned()) } else { Msg::Bin(d) });
                    }
                }
                8 => {
                    let code = if data.len() >= 2 { u16::from_be_bytes([data[0], data[1]]) } else { 1005 };
                    let reason = if data.len() > 2 { String::from_utf8_lossy(&data[2..]).into_owned() } else { String::new() };
                    if !self.closed {
                        self.raw_send(&frame(8, &data[..data.len().min(2)], crate::random::bytes::<4>()));
                        self.shutdown();
                    }
                    out.push(Msg::Close(code, reason));
                    self.buf.clear();
                    break;
                }
                9 => {
                    self.raw_send(&frame(10, &data, crate::random::bytes::<4>()));
                }
                _ => {}
            }
        }
        out
    }
}

/// Öz-özini tekşiriş: kadr tuziş / ajratiş, niqob, uzun uzunliklar, bölaklar.
pub fn self_test() -> Result<usize, String> {
    let mut n = 0;
    let f = frame(1, b"Salom", [1, 2, 3, 4]);
    if f[0] != 0x81 || f[1] != 0x85 || f.len() != 11 {
        return Err(String::from("kadr sarlavhasi"));
    }
    let (fin, op, d, used) = parse_frame(&f).ok_or("ajratilmadi")?;
    if !fin || op != 1 || d != b"Salom" || used != 11 {
        return Err(String::from("niqob oçilmadi"));
    }
    n += 1;
    let big = alloc::vec![7u8; 70000];
    let f = frame(2, &big, [9, 8, 7, 6]);
    let (_, op, d, _) = parse_frame(&f).ok_or("katta kadr")?;
    if op != 2 || d.len() != 70000 || d[69999] != 7 || f[1] != 0xff {
        return Err(String::from("64 bitli uzunlik"));
    }
    n += 1;
    let mid = alloc::vec![1u8; 300];
    let f = frame(2, &mid, [0; 4]);
    if f[1] != 0x80 | 126 || parse_frame(&f[..100]).is_some() {
        return Err(String::from("16 bitli uzunlik / to'liq bölmagan kadr"));
    }
    n += 1;
    // serverdan niqobsiz bölaklangan xabar: "ab" + "c"
    let mut b = alloc::vec![0x01, 2, b'a', b'b', 0x80, 1, b'c'];
    let (fin1, op1, _, u1) = parse_frame(&b).ok_or("1-bölak")?;
    b.drain(..u1);
    let (fin2, op2, d2, _) = parse_frame(&b).ok_or("2-bölak")?;
    if fin1 || op1 != 1 || !fin2 || op2 != 0 || d2 != b"c" {
        return Err(String::from("bölaklangan kadrlar"));
    }
    n += 1;
    Ok(n)
}
