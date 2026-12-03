//! Minimal TCP: mijoz (ulaniş) va server (tinglaş / qabul qiliş), maʼlumot jönatiş/oliş, yopiş.
//! Qayta jönatiş (RTO) bor; qabul qilinadigan segment faqat kutilgan tartib raqami bilan
//! (takroriy yoki tartibsiz segment taşlanib, joriy ACK qayta yuboriladi).

use super::{Ip, checksum};
use crate::sync::SpinLock;
use crate::task;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

const EVENT: usize = 0x7463_7000; // "tcp"
const MAX_CONN: usize = 64;
/// Bir vaqtda tinglovçi portlar soni
const MAX_LISTEN: usize = 16;
/// Har tinglovçida qabul qilinişini kutayotgan ulanişlar soni
const BACKLOG: usize = 16;

#[derive(Clone, Copy, PartialEq, Debug)]
enum St {
    SynSent,
    /// Server: SYN keldi, SYN-ACK jönatildi, yakuniy ACK kutilmoqda
    SynRcvd,
    Open,
    Closed,
}

/// Tinglovçi (server) port.
struct Listener {
    owner: usize,
    port: u16,
    /// Qabul qilinişini kutayotgan (uç tomonlama qöl siqişi tugagan) ulanişlar
    ready: VecDeque<usize>,
}

/// Tasdiq kutayotgan jönatilgan segment (qayta jönatiş uçun).
struct Unacked {
    seq: u32,
    flags: u8,
    data: Vec<u8>,
    sent_ms: u64,
    retries: u8,
}

struct Conn {
    /// Egasi (jarayon PID): faqat u bu ulanişni öqiy/yoza oladi
    owner: usize,
    local_port: u16,
    remote: Ip,
    remote_port: u16,
    seq: u32,
    ack: u32,
    state: St,
    inbox: VecDeque<u8>,
    got_synack: bool,
    /// Tasdiq kutayotgan segmentlar (eng eskisidan)
    unacked: VecDeque<Unacked>,
    /// Peer tasdiqlagan eng katta seq
    snd_una: u32,
    /// Peer FIN yubordi (biz hali yopmadik) — yopişda FIN qaytariladi
    fin_rcvd: bool,
    /// Server ulanişi: qaysi tinglovçiga tegişli (SynRcvd → Open bölganda navbatga)
    listener: Option<usize>,
}

const RTO_MS: u64 = 200;
const MAX_RETRIES: u8 = 6;

/// Seq maydonini egallaydigan segment: saqlanadi va kerak bölsa qayta jönatiladi.
fn send_tracked(c: &mut Conn, flags: u8, data: Vec<u8>) {
    send_segment(c, flags, &data);
    let seq = c.seq;
    let consumed = data.len() as u32 + if flags & (SYN | FIN) != 0 { 1 } else { 0 };
    c.seq = c.seq.wrapping_add(consumed);
    if consumed > 0 {
        c.unacked.push_back(Unacked { seq, flags, data, sent_ms: crate::timer::uptime_ms(), retries: 0 });
    }
}

/// Peer `ack` gaça bölgan segmentlarni tasdiqlangan deb olib taşlaydi.
fn acknowledge(c: &mut Conn, ack: u32) {
    c.snd_una = ack;
    while let Some(u) = c.unacked.front() {
        let end = u.seq.wrapping_add(u.data.len() as u32 + if u.flags & (SYN | FIN) != 0 { 1 } else { 0 });
        // end <= ack (wrapping): tasdiqlangan
        if ack.wrapping_sub(end) < 0x8000_0000 {
            c.unacked.pop_front();
        } else {
            break;
        }
    }
}

/// Davriy tekşiruv (tarmoq oqimidan): vaqtida tasdiq kelmagan segmentlarni qayta jönatadi.
pub fn tick() {
    if tick_locked() {
        task::wake_event(EVENT); // qulfdan taşqarida (qarang: handle)
    }
}

fn tick_locked() -> bool {
    let now = crate::timer::uptime_ms();
    let mut wake = false;
    let mut cs = CONNS.lock();
    for slot in cs.iter_mut() {
        let Some(c) = slot.as_mut() else { continue };
        if c.state == St::Closed {
            continue;
        }
        if let Some(u) = c.unacked.front_mut() {
            if now.saturating_sub(u.sent_ms) >= RTO_MS {
                if u.retries >= MAX_RETRIES {
                    if c.state == St::SynRcvd {
                        *slot = None; // hali qabul qilinmagan: joy böşatiladi
                        continue;
                    }
                    c.state = St::Closed;
                    wake = true;
                    continue;
                }
                u.retries += 1;
                u.sent_ms = now;
                let (seq, flags, data) = (u.seq, u.flags, u.data.clone());
                // seq ni vaqtinça örnatib qayta jönatamiz
                let saved = c.seq;
                c.seq = seq;
                send_segment(c, flags, &data);
                c.seq = saved;
            }
        }
    }
    wake
}

static CONNS: SpinLock<Vec<Option<Conn>>> = SpinLock::new(Vec::new());
/// Tinglovçilar. Qulf tartibi: doim CONNS → LISTENERS (teskari emas).
static LISTENERS: SpinLock<Vec<Option<Listener>>> = SpinLock::new(Vec::new());
static NEXT_PORT: core::sync::atomic::AtomicU16 = core::sync::atomic::AtomicU16::new(49152);

const FIN: u8 = 1;
const SYN: u8 = 2;
const RST: u8 = 4;
const PSH: u8 = 8;
const ACK: u8 = 16;

fn send_segment(c: &Conn, flags: u8, payload: &[u8]) {
    let src = super::source_for(c.remote);
    let mut seg = Vec::with_capacity(20 + payload.len());
    seg.extend_from_slice(&c.local_port.to_be_bytes());
    seg.extend_from_slice(&c.remote_port.to_be_bytes());
    seg.extend_from_slice(&c.seq.to_be_bytes());
    seg.extend_from_slice(&c.ack.to_be_bytes());
    seg.extend_from_slice(&[0x50, flags]); // data offset 5, bayroqlar
    seg.extend_from_slice(&[0xff, 0xff]); // oyna
    seg.extend_from_slice(&[0, 0, 0, 0]); // checksum + urgent
    seg.extend_from_slice(payload);
    let len = seg.len();
    let pseudo = [src[0], src[1], src[2], src[3], c.remote[0], c.remote[1], c.remote[2], c.remote[3], 0, super::IP_TCP, (len >> 8) as u8, len as u8];
    let ck = checksum(&[&pseudo, &seg]);
    seg[16..18].copy_from_slice(&ck.to_be_bytes());
    super::send_ipv4(c.remote, super::IP_TCP, &seg);
}

/// Ulaniş. Natija: ulaniş raqami (handle) yoki None.
pub fn connect(remote: Ip, remote_port: u16) -> Option<usize> {
    // ARP ni qulfdan TAŞQARIDA hal qilamiz: aks holda CONNS qulfi uşlangan holda
    // kutib qolinadi va tarmoq oqimi (tcp::tick) shu qulfda tiqilib qoladi.
    super::resolve(remote)?;
    let local_port = NEXT_PORT.fetch_add(1, core::sync::atomic::Ordering::Relaxed).max(49152);
    let seq = (crate::timer::uptime_ms() as u32).wrapping_mul(2654435761);
    let conn = Conn {
        owner: task::current_pid(),
        local_port,
        remote,
        remote_port,
        seq,
        ack: 0,
        state: St::SynSent,
        inbox: VecDeque::new(),
        got_synack: false,
        unacked: VecDeque::new(),
        snd_una: seq,
        fin_rcvd: false,
        listener: None,
    };
    let id = {
        let mut cs = CONNS.lock();
        let id = match cs.iter().position(|c| c.is_none()) {
            Some(i) => {
                cs[i] = Some(conn);
                i
            }
            None if cs.len() < MAX_CONN => {
                cs.push(Some(conn));
                cs.len() - 1
            }
            None => return None,
        };
        send_tracked(cs[id].as_mut().unwrap(), SYN, Vec::new());
        id
    };
    // SYN-ACK kutamiz
    let start = crate::timer::uptime_ms();
    while crate::timer::uptime_ms() - start < 3000 {
        {
            let mut cs = CONNS.lock();
            if let Some(c) = cs[id].as_mut() {
                if c.got_synack {
                    c.got_synack = false;
                    c.state = St::Open;
                    send_segment(c, ACK, &[]); // toza ACK (seq maydonini egallamaydi)
                    return Some(id);
                }
                if c.state == St::Closed {
                    break;
                }
            }
        }
        task::sleep_ms(10);
    }
    CONNS.lock()[id] = None;
    None
}

/// Bir vaqtda tasdiqlanmagan (yöldagi) baytlar çegarasi — oddiy oqim nazorati.
const MAX_INFLIGHT: usize = 48 * 1024;

fn inflight(c: &Conn) -> usize {
    c.unacked.iter().map(|u| u.data.len()).sum()
}

/// Maʼlumot jönatadi. Yöldagi baytlar çegaraga yetsa, tasdiq kelişini kutadi
/// (kattaroq fayllar ham peer buferini toşirmasdan uzatiladi).
pub fn send(id: usize, data: &[u8]) -> bool {
    let me = task::current_pid();
    {
        // böş jönatiş — holat tekşiruvi (ulaniş oçiqmi)
        let cs = CONNS.lock();
        let Some(c) = cs.get(id).and_then(|c| c.as_ref()) else { return false };
        if c.owner != me || c.state != St::Open {
            return false;
        }
    }
    let mut chunks = data.chunks(1400).peekable();
    let mut waited = 0u64;
    while chunks.peek().is_some() {
        {
            let mut cs = CONNS.lock();
            let Some(c) = cs.get_mut(id).and_then(|c| c.as_mut()) else { return false };
            if c.owner != me || c.state != St::Open {
                return false;
            }
            while inflight(c) < MAX_INFLIGHT {
                let Some(chunk) = chunks.next() else { break };
                send_tracked(c, PSH | ACK, chunk.to_vec());
                waited = 0;
            }
        }
        if chunks.peek().is_some() {
            if waited > 10_000 {
                return false;
            }
            task::sleep_ms(2);
            waited += 2;
        }
    }
    true
}

/// Maʼlumot öqiydi (eng köpi `timeout_ms` kutadi). Böş — ulaniş yopildi.
pub fn recv(id: usize, max: usize, timeout_ms: u64) -> Vec<u8> {
    let me = task::current_pid();
    let start = crate::timer::uptime_ms();
    loop {
        {
            let mut cs = CONNS.lock();
            if let Some(c) = cs.get_mut(id).and_then(|c| c.as_mut()).filter(|c| c.owner == me) {
                if !c.inbox.is_empty() {
                    let n = max.min(c.inbox.len());
                    return c.inbox.drain(..n).collect();
                }
                if c.state == St::Closed {
                    return Vec::new();
                }
            } else {
                return Vec::new();
            }
        }
        if crate::timer::uptime_ms() - start >= timeout_ms {
            return Vec::new();
        }
        // wait_event da vaqt çeklovi yöq: paket kelmasa, hech kim uyğotmaydi va
        // `timeout_ms` tekşirilmay qoladi. Şuning uçun qisqa uyqu bilan kutamiz.
        task::sleep_ms(3);
    }
}

pub fn close(id: usize) {
    let me = task::current_pid();
    let mut cs = CONNS.lock();
    if let Some(c) = cs.get_mut(id).and_then(|c| c.as_mut()) {
        if c.owner != me {
            return; // boşqaning ulanişini yopa olmaymiz
        }
    } else {
        return;
    }
    drop(cs);
    // Jönatilgan maʼlumot tasdiqlanişini qisqa kutamiz (aks holda yöqolgan segment
    // ulaniş öçirilgandan keyin qayta jönatilmaydi)
    let start = crate::timer::uptime_ms();
    loop {
        {
            let cs = CONNS.lock();
            match cs.get(id).and_then(|c| c.as_ref()) {
                Some(c) if c.state == St::Open && !c.unacked.is_empty() => {}
                _ => break,
            }
        }
        if crate::timer::uptime_ms() - start >= 2000 {
            break;
        }
        task::sleep_ms(2);
    }
    let mut cs = CONNS.lock();
    if let Some(c) = cs.get_mut(id).and_then(|c| c.as_mut()).filter(|c| c.owner == me) {
        if c.state == St::Open || c.fin_rcvd {
            send_segment(c, FIN | ACK, &[]);
        }
        cs[id] = None;
    }
}

/// Jarayon tugaganda uning barça ulanişlarini yopadi.
pub fn close_owned(pid: usize) {
    let mut cs = CONNS.lock();
    for slot in cs.iter_mut() {
        if let Some(c) = slot.as_mut().filter(|c| c.owner == pid) {
            if c.state == St::Open || c.fin_rcvd {
                send_segment(c, FIN | ACK, &[]);
            }
            *slot = None;
        }
    }
    let mut ls = LISTENERS.lock();
    for slot in ls.iter_mut() {
        if slot.as_ref().is_some_and(|l| l.owner == pid) {
            *slot = None;
        }
    }
}

/// Portni tinglaş (server). Natija: tinglovçi raqami yoki xato matni.
/// Port band (boşqa tinglovçi) bölsa yoki tinglovçilar çegarasi tugasa — xato.
pub fn listen(port: u16) -> Result<usize, &'static str> {
    if port == 0 {
        return Err("port 0");
    }
    let me = task::current_pid();
    let _cs = CONNS.lock();
    let mut ls = LISTENERS.lock();
    if ls.iter().flatten().any(|l| l.port == port) {
        return Err("port band");
    }
    let l = Listener { owner: me, port, ready: VecDeque::new() };
    match ls.iter().position(|l| l.is_none()) {
        Some(i) => {
            ls[i] = Some(l);
            Ok(i)
        }
        None if ls.len() < MAX_LISTEN => {
            ls.push(Some(l));
            Ok(ls.len() - 1)
        }
        None => Err("tinglovçilar çegarasi"),
    }
}

/// Tinglovçining tayyor ulanişini oladi (eng köpi `timeout_ms` kutadi).
/// Natija: (ulaniş raqami, peer IP, peer port) yoki None (vaqt tugadi / tinglovçi yöq).
pub fn accept(lid: usize, timeout_ms: u64) -> Option<(usize, Ip, u16)> {
    let me = task::current_pid();
    let start = crate::timer::uptime_ms();
    loop {
        {
            let cs = CONNS.lock();
            let mut ls = LISTENERS.lock();
            let l = ls.get_mut(lid).and_then(|l| l.as_mut()).filter(|l| l.owner == me)?;
            while let Some(id) = l.ready.pop_front() {
                if let Some(c) = cs.get(id).and_then(|c| c.as_ref()).filter(|c| c.owner == me) {
                    return Some((id, c.remote, c.remote_port));
                }
            }
        }
        if crate::timer::uptime_ms() - start >= timeout_ms {
            return None;
        }
        task::sleep_ms(3);
    }
}

/// Joriy jarayonning tinglovçisimi
pub fn is_listener(lid: usize) -> bool {
    let me = task::current_pid();
    let _cs = CONNS.lock();
    LISTENERS.lock().get(lid).and_then(|l| l.as_ref()).is_some_and(|l| l.owner == me)
}

/// Tinglaşni töxtatadi (qabul qilinmagan ulanişlar yopiladi).
pub fn unlisten(lid: usize) {
    let me = task::current_pid();
    let mut cs = CONNS.lock();
    let mut ls = LISTENERS.lock();
    let Some(l) = ls.get_mut(lid).and_then(|l| l.take_if(|l| l.owner == me)) else { return };
    for id in l.ready {
        if let Some(c) = cs.get_mut(id).and_then(|c| c.as_mut()) {
            send_segment(c, RST | ACK, &[]);
        }
        if let Some(slot) = cs.get_mut(id) {
            *slot = None;
        }
    }
    // hali qöl siqişayotganlar
    for slot in cs.iter_mut() {
        if slot.as_ref().is_some_and(|c| c.listener == Some(lid) && c.state == St::SynRcvd) {
            *slot = None;
        }
    }
}

/// Yopiq portga kelgan SYN ga RST (mijoz darhol "rad etildi" ni oladi).
fn send_rst(src: Ip, src_port: u16, dst_port: u16, seg_seq: u32, plen: usize, flags: u8) {
    let c = Conn {
        owner: 0,
        local_port: dst_port,
        remote: src,
        remote_port: src_port,
        seq: 0,
        ack: seg_seq.wrapping_add(plen as u32 + if flags & (SYN | FIN) != 0 { 1 } else { 0 }),
        state: St::Closed,
        inbox: VecDeque::new(),
        got_synack: false,
        unacked: VecDeque::new(),
        snd_una: 0,
        fin_rcvd: false,
        listener: None,
    };
    send_segment(&c, RST | ACK, &[]);
}

/// Kelgan TCP segmenti. Uyğotiş (wake_event) CONNS qulfi böşatilgandan KEYIN:
/// rejalaştiruvçi qulfi (SCHED) → CONNS tartibi bilan to'qnaşib, ABBA tiqilishi bölmasin.
pub fn handle(src: Ip, p: &[u8]) {
    if handle_locked(src, p) {
        task::wake_event(EVENT);
    }
}

fn handle_locked(src: Ip, p: &[u8]) -> bool {
    if p.len() < 20 {
        return false;
    }
    let src_port = u16::from_be_bytes([p[0], p[1]]);
    let dst_port = u16::from_be_bytes([p[2], p[3]]);
    let seg_seq = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
    let flags = p[13];
    let data_off = (p[12] >> 4) as usize * 4;
    let payload = if data_off <= p.len() { &p[data_off..] } else { &[] };

    let mut cs = CONNS.lock();
    let found = cs.iter().position(|c| c.as_ref().is_some_and(|c| c.local_port == dst_port && c.remote == src && c.remote_port == src_port));
    let Some(idx) = found else {
        // Yangi kiruvçi ulaniş: tinglovçi port bölsa — SYN-ACK, aks holda RST
        if flags & SYN != 0 && flags & (ACK | RST) == 0 {
            let mut ls = LISTENERS.lock();
            let Some((lid, l)) = ls.iter_mut().enumerate().find_map(|(i, l)| l.as_mut().filter(|l| l.port == dst_port).map(|l| (i, l))) else {
                drop(ls);
                send_rst(src, src_port, dst_port, seg_seq, payload.len(), flags);
                return false;
            };
            let pending = cs.iter().flatten().filter(|c| c.listener == Some(lid) && c.state == St::SynRcvd).count();
            if l.ready.len() + pending >= BACKLOG {
                return false; // navbat töla — SYN taşlanadi (mijoz qayta uriniadi)
            }
            let owner = l.owner;
            drop(ls);
            let iss = (crate::timer::uptime_ms() as u32 ^ ((src_port as u32) << 16)).wrapping_mul(2654435761);
            let conn = Conn {
                owner,
                local_port: dst_port,
                remote: src,
                remote_port: src_port,
                seq: iss,
                ack: seg_seq.wrapping_add(1),
                state: St::SynRcvd,
                inbox: VecDeque::new(),
                got_synack: false,
                unacked: VecDeque::new(),
                snd_una: iss,
                fin_rcvd: false,
                listener: Some(lid),
            };
            let id = match cs.iter().position(|c| c.is_none()) {
                Some(i) => i,
                None if cs.len() < MAX_CONN => {
                    cs.push(None);
                    cs.len() - 1
                }
                None => return false,
            };
            cs[id] = Some(conn);
            send_tracked(cs[id].as_mut().unwrap(), SYN | ACK, Vec::new());
        }
        return false;
    };
    let c = cs[idx].as_mut().unwrap();
    if flags & RST != 0 {
        c.state = St::Closed;
        return true;
    }
    let seg_ack = u32::from_be_bytes([p[8], p[9], p[10], p[11]]);
    if flags & ACK != 0 {
        acknowledge(c, seg_ack);
    }
    // Server: yakuniy ACK — ulaniş ochiq, tinglovçi navbatiga
    if c.state == St::SynRcvd {
        if flags & SYN != 0 && flags & ACK == 0 {
            // takroriy SYN (bizning SYN-ACK yöqoldi) — qayta jönatiş RTO bilan bajariladi
            return false;
        }
        if flags & ACK == 0 || seg_ack != c.seq {
            return false;
        }
        c.state = St::Open;
        let lid = c.listener;
        let mut ls = LISTENERS.lock();
        match lid.and_then(|l| ls.get_mut(l)).and_then(|l| l.as_mut()) {
            Some(l) => l.ready.push_back(idx),
            None => {
                drop(ls);
                cs[idx] = None; // tinglovçi yopilgan
                return false;
            }
        }
        drop(ls);
        // ACK bilan birga kelgan maʼlumot quyida qabul qilinadi
    }
    let c = cs[idx].as_mut().unwrap();
    if c.state == St::SynSent && flags & SYN != 0 && flags & ACK != 0 {
        c.ack = seg_seq.wrapping_add(1);
        c.got_synack = true;
        return true;
    }
    if c.state == St::Open {
        if (!payload.is_empty() || flags & FIN != 0) && seg_seq != c.ack {
            // takroriy yoki tartibsiz segment: taşlanadi, joriy holat qayta tasdiqlanadi
            send_segment(c, ACK, &[]);
            return false;
        }
        if !payload.is_empty() {
            if c.inbox.len() + payload.len() > 256 * 1024 {
                // bufer töla: qabul qilinmaydi (peer qayta jönatadi)
                send_segment(c, ACK, &[]);
                return false;
            }
            c.ack = c.ack.wrapping_add(payload.len() as u32);
            c.inbox.extend(payload.iter().copied());
            send_segment(c, ACK, &[]); // tasdiq
        }
        if flags & FIN != 0 {
            c.ack = c.ack.wrapping_add(1);
            send_segment(c, ACK, &[]);
            c.state = St::Closed;
            c.fin_rcvd = true;
        }
        return true;
    }
    false
}
