//! SNTPv4 mijozi (RFC 4330): UDP/123 orqali aniq vaqt.
//!
//! VPS larda PL031 yöq, UEFI `GetTime` esa xost soatiga bog'liq va noaniq bölişi mumkin.
//! Sörov — 48 baytlik paket (LI=0, VN=4, Mode=3 mijoz). Javobdagi *transmit timestamp*
//! (1900 epoxasidan soniyalar, 32.32 kasr) Unix vaqtga aylantiriladi.
//!
//! Server: DHCP option 42 bölsa — öşa, bölmasa — sozlamadagi nom (standart
//! `pool.ntp.org`, mavjud DNS orqali). Internet yöq muhitda sörov vaqt çegarasi bilan
//! jim tugaydi (osilib qolmaydi).

use super::{Ip, dns, udp};
use crate::sync::SpinLock;
use alloc::string::String;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// 1900-01-01 dan 1970-01-01 gaça soniyalar.
pub const NTP_UNIX_DELTA: u64 = 2_208_988_800;
const PORT: u16 = 123;
const PKT: usize = 48;

pub const DEFAULT_SERVER: &str = "pool.ntp.org";

/// Avtomatik sinxronlaş yoqilganmi (Sozlamalar → Sana va vaqt).
static AUTO: AtomicBool = AtomicBool::new(true);
/// Sozlamadagi server nomi (böş — standart).
static SERVER: SpinLock<String> = SpinLock::new(String::new());
/// DHCP option 42 dan kelgan NTP server (0.0.0.0 — yöq).
static DHCP_NTP: AtomicU32 = AtomicU32::new(0);
/// Oxirgi muvaffaqiyatli sinxronlaş: uptime (ms) va server stratum.
static LAST_OK_MS: AtomicU64 = AtomicU64::new(0);
static LAST_STRATUM: AtomicU32 = AtomicU32::new(0);

pub fn auto() -> bool {
    AUTO.load(Ordering::Relaxed)
}

pub fn set_auto(on: bool) {
    AUTO.store(on, Ordering::Relaxed);
}

/// Sozlamadagi server (böş bölsa — standart nom).
pub fn server() -> String {
    let s = SERVER.lock();
    if s.is_empty() { String::from(DEFAULT_SERVER) } else { s.clone() }
}

/// Sozlamadagi xom qiymat (diskka saqlaş uçun; böş — standart).
pub fn server_raw() -> String {
    SERVER.lock().clone()
}

pub fn set_server(name: &str) {
    let n = name.trim();
    *SERVER.lock() = if n == DEFAULT_SERVER { String::new() } else { String::from(n) };
}

pub fn set_dhcp_server(ip: Ip) {
    DHCP_NTP.store(u32::from_be_bytes(ip), Ordering::Relaxed);
}

pub fn dhcp_server() -> Option<Ip> {
    let v = DHCP_NTP.load(Ordering::Relaxed);
    (v != 0).then(|| v.to_be_bytes())
}

/// Oxirgi sinxronlaş: (necha soniya oldin, stratum). Hali bölmagan — None.
pub fn last_sync() -> Option<(u64, u32)> {
    let t = LAST_OK_MS.load(Ordering::Relaxed);
    (t != 0).then(|| (crate::timer::uptime_ms().saturating_sub(t) / 1000, LAST_STRATUM.load(Ordering::Relaxed)))
}

/// Mijoz sörovi: LI=0 (ogohlantiriş yöq), VN=4, Mode=3 (mijoz). Qolgan maydonlar nol —
/// RFC 4330 böyiça mijoz transmit timestamp ni ham nol qoldirişi mumkin.
pub fn request() -> [u8; PKT] {
    let mut p = [0u8; PKT];
    p[0] = (4 << 3) | 3;
    p
}

/// Javobni tahlil qiladi: (Unix soniyalar, millisekund, stratum).
pub fn parse(p: &[u8]) -> Result<(u64, u32, u8), &'static str> {
    if p.len() < PKT {
        return Err("paket qisqa (48 baytdan kam)");
    }
    let li = p[0] >> 6;
    let vn = (p[0] >> 3) & 7;
    let mode = p[0] & 7;
    let stratum = p[1];
    if !(3..=4).contains(&vn) {
        return Err("NTP versiyasi notöğri");
    }
    if mode != 4 && mode != 5 {
        return Err("server javobi emas (mode)");
    }
    if stratum == 0 {
        // Kiss-o'-Death: refid da sabab (RATE, DENY, RSTR) — server sörovni rad etdi
        return Err("server rad etdi (stratum 0, Kiss-o'-Death)");
    }
    if stratum > 15 {
        return Err("stratum notöğri (>15)");
    }
    if li == 3 {
        return Err("server soati sinxronlanmagan (LI=3)");
    }
    let secs = u32::from_be_bytes([p[40], p[41], p[42], p[43]]);
    let frac = u32::from_be_bytes([p[44], p[45], p[46], p[47]]);
    if secs == 0 && frac == 0 {
        return Err("transmit timestamp nol");
    }
    Ok((ntp_to_unix(secs), ((frac as u64 * 1000) >> 32) as u32, stratum))
}

/// NTP soniyalari (32 bit) → Unix. RFC 4330 §3: eng katta bit 0 bölsa — 1-era (2036-02-07
/// 06:28:16 UTC dan keyin), shunda vaqt 1968..2104 oralığida bir qiymatli.
pub fn ntp_to_unix(secs: u32) -> u64 {
    let full = if secs & 0x8000_0000 != 0 { secs as u64 } else { secs as u64 + (1u64 << 32) };
    full - NTP_UNIX_DELTA
}

/// Bir marta sinxronlaş. Muvaffaqiyatda — Unix vaqt (soat ham yangilanadi).
/// Har bir urinişga 1.5 s, eng köpi 2 urinish: tarmoq yöq bölsa ~3 s da jim tugaydi.
pub fn sync() -> Option<u64> {
    if !super::is_configured() {
        return None;
    }
    let target = match dhcp_server() {
        Some(ip) => ip,
        None => dns::resolve(&server())?,
    };
    let port = 41000 + (crate::timer::uptime_ms() as u16 % 8000);
    udp::bind(port);
    let mut out = None;
    for _ in 0..2 {
        let sent_ms = crate::timer::uptime_ms();
        if !udp::send(target, port, PORT, &request()) {
            continue;
        }
        let Some((src, sport, data)) = udp::recv_wait(port, 1500) else { continue };
        if src != target || sport != PORT {
            continue;
        }
        if let Ok((unix, ms, stratum)) = parse(&data) {
            // Yarim aylanma vaqtni qöşamiz (taxminiy tarmoq keçikişi)
            let rtt = crate::timer::uptime_ms().saturating_sub(sent_ms);
            let t = unix + (ms as u64 + rtt / 2) / 1000;
            crate::timer::set_ntp_time(t);
            LAST_OK_MS.store(crate::timer::uptime_ms().max(1), Ordering::Relaxed);
            LAST_STRATUM.store(stratum as u32, Ordering::Relaxed);
            out = Some(t);
            break;
        }
    }
    udp::unbind(port);
    out
}

/// Fon oqimi: tarmoq sozlangandan keyin sinxronlaydi, keyin har soatda yangilaydi.
pub extern "C" fn worker(_: usize) {
    // Tarmoq (DHCP yoki statik) tayyor bölişini kutamiz. Tarmoqsiz (masalan, NIC yöq) — jim
    // kutadi: urinişning maʼnosi yöq, konsolga (seriya qobiq içiga) keraksiz xabar çiqmaydi.
    while !super::is_configured() {
        crate::task::sleep_ms(500);
    }
    // Xato xabari faqat birinçi marta (yoki muvaffaqiyatdan keyin) — har 5 daqiqada takrorlanmaydi
    let mut failed_before = false;
    loop {
        if auto() && super::is_configured() {
            match sync() {
                Some(t) => {
                    failed_before = false;
                    let d = crate::time::utc(t);
                    crate::println!(
                        "[ntp ] vaqt sinxronlandi: {}-{:02}-{:02} {:02}:{:02}:{:02} UTC (stratum {})",
                        d.year, d.month, d.day, d.hour, d.minute, d.second, LAST_STRATUM.load(Ordering::Relaxed)
                    );
                }
                None if !failed_before => {
                    failed_before = true;
                    crate::println!("[ntp ] NTP server javob bermadi ({}) — joriy soat qoladi", server_label());
                }
                None => {}
            }
        }
        // Keyingi urinish: muvaffaqiyatda 1 soat, aks holda 5 daqiqa
        let wait = if last_sync().is_some_and(|(ago, _)| ago < 10) { 3_600_000 } else { 300_000 };
        let start = crate::timer::uptime_ms();
        while crate::timer::uptime_ms() - start < wait {
            crate::task::sleep_ms(1000);
            if SYNC_NOW.swap(false, Ordering::Relaxed) {
                break;
            }
        }
    }
}

/// "Hozir sinxronlaş" tugmasi: fon oqimini darhol uyğotadi.
static SYNC_NOW: AtomicBool = AtomicBool::new(false);

pub fn request_sync() {
    SYNC_NOW.store(true, Ordering::Relaxed);
}

/// Jurnal va Sozlamalar uçun: qaysi server işlatiladi.
pub fn server_label() -> String {
    match dhcp_server() {
        Some(ip) => alloc::format!("{}.{}.{}.{} (DHCP)", ip[0], ip[1], ip[2], ip[3]),
        None => server(),
    }
}

/// Self-test: tayyor javob paketlari (epoxa, 2036 era çegarasi, Kiss-o'-Death, uzunlik).
pub fn self_test() -> Result<usize, &'static str> {
    let mut n = 0;
    let pkt = |b0: u8, stratum: u8, secs: u32, frac: u32| {
        let mut p = [0u8; PKT];
        p[0] = b0;
        p[1] = stratum;
        p[40..44].copy_from_slice(&secs.to_be_bytes());
        p[44..48].copy_from_slice(&frac.to_be_bytes());
        p
    };
    let srv = (4 << 3) | 4; // LI=0, VN=4, Mode=4
    // Sörov formati
    let q = request();
    if q.len() != 48 || q[0] != 0x23 {
        return Err("SNTP sörovi notöğri (0x23 kutilgan)");
    }
    n += 1;
    // Unix epoxasi: 1970-01-01 = NTP 2208988800
    if parse(&pkt(srv, 2, 2_208_988_800, 0)) != Ok((0, 0, 2)) {
        return Err("1970 epoxasi notöğri");
    }
    n += 1;
    // 2026-11-24 00:00:00 UTC = 1795478400; kasr 0.5 → 500 ms
    if parse(&pkt(srv, 1, (1_795_478_400 + NTP_UNIX_DELTA) as u32, 0x8000_0000)) != Ok((1_795_478_400, 500, 1)) {
        return Err("2026 vaqti yoki kasr qismi notöğri");
    }
    n += 1;
    // Era çegarasi: 0xFFFFFFFF — 2036-02-07 06:28:15, keyingi soniya — 1-era, 0
    if ntp_to_unix(0xffff_ffff) != 2_085_978_495 || ntp_to_unix(0) != 2_085_978_496 || ntp_to_unix(1) != 2_085_978_497 {
        return Err("2036 era çegarasi notöğri");
    }
    n += 1;
    // Rad etiladigan paketlar
    let bad: [(&[u8], &str); 6] = [
        (&pkt(srv, 2, 1, 0)[..47], "qisqa paket"),
        (&pkt(srv, 0, 3_000_000_000, 0), "Kiss-o'-Death (stratum 0)"),
        (&pkt(srv, 16, 3_000_000_000, 0), "stratum 16"),
        (&pkt((3 << 6) | (4 << 3) | 4, 2, 3_000_000_000, 0), "LI=3"),
        (&pkt((4 << 3) | 3, 2, 3_000_000_000, 0), "mijoz paketi (mode 3)"),
        (&pkt(srv, 2, 0, 0), "nol timestamp"),
    ];
    for (p, what) in bad {
        if parse(p).is_ok() {
            let _ = what;
            return Err("notöğri SNTP paketi qabul qilindi");
        }
        n += 1;
    }
    // NTPv3 javobi ham qabul qilinadi
    if parse(&pkt((3 << 3) | 4, 3, 3_000_000_000, 0)).is_err() {
        return Err("NTPv3 javobi rad etildi");
    }
    n += 1;
    // Mintaqa: bir xil NTP vaqti (2026-11-24 00:00 UTC) — Toşkent 05:00, UTC-3 da 23-noyabr 21:00,
    // UTC+5:30 da 05:30, UTC+14 da 14:00
    let t = 1_795_478_400;
    let cases: [(i32, u64, u64, u64); 4] = [(5 * 60, 24, 5, 0), (-3 * 60, 23, 21, 0), (5 * 60 + 30, 24, 5, 30), (14 * 60, 24, 14, 0)];
    for (tz, day, hour, minute) in cases {
        let d = crate::time::local_in(t, tz);
        if (d.day, d.hour, d.minute) != (day, hour, minute) {
            return Err("vaqt mintaqasi siljişi notöğri");
        }
        n += 1;
    }
    Ok(n)
}
