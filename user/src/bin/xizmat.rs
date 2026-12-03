//! xizmat — fon xizmatlarini boşqariş (yuklanişda avtomatik işga tuşadigan dasturlar).
//!
//!   xizmat                          — röyxat va holat
//!   xizmat qöş NOM DASTUR [ARG...]  — qöşiş (diskka saqlanadi, darhol işga tuşadi)
//!   xizmat öçir NOM                 — töxtatiş va röyxatdan olib taşlaş
//!   xizmat boşla | töxtat | qayta NOM
//!   xizmat jurnal NOM               — xizmat çiqişi (oxirgi 8 KB)
#![no_std]
#![no_main]

extern crate alloc;

use alloc::string::String;
use zamin::abi::*;
use zamin::{eprintln, println, tr};

zamin::entry!(main);

fn call(op: u64, text: &str, out: &mut [u8]) -> i64 {
    zamin::service(op, text, out)
}

fn usage() -> i64 {
    println!(
        "{}",
        tr([
            "Foydalaniş: xizmat [qöş NOM DASTUR [ARG...] | öçir NOM | boşla NOM | töxtat NOM | qayta NOM | jurnal NOM]",
            "Использование: xizmat [qöş ИМЯ ПРОГРАММА [АРГ...] | öçir ИМЯ | boşla | töxtat | qayta | jurnal ИМЯ]",
            "Usage: xizmat [add NAME PROGRAM [ARG...] | remove NAME | start | stop | restart | log NAME]",
        ])
    );
    2
}

fn main() -> i64 {
    let args = zamin::args().trim();
    let (sub, rest) = args.split_once(' ').map_or((args, ""), |(a, b)| (a, b.trim()));
    let op = match sub {
        "" | "röyxat" | "royxat" | "list" => return list(),
        "qöş" | "qosh" | "add" => SVC_ADD,
        "öçir" | "ochir" | "ocir" | "remove" | "del" => SVC_REMOVE,
        "boşla" | "boshla" | "bosla" | "start" => SVC_START,
        "töxtat" | "toxtat" | "stop" => SVC_STOP,
        "qayta" | "restart" => SVC_RESTART,
        "jurnal" | "log" => SVC_LOG,
        _ => return usage(),
    };
    if rest.is_empty() {
        return usage();
    }
    if op == SVC_LOG {
        let mut buf = alloc::vec![0u8; 9000];
        let n = call(op, rest, &mut buf);
        if n < 0 {
            eprintln!("  xizmat {}: {}", rest, zamin::Error(n));
            return 1;
        }
        zamin::write(&buf[..n as usize]);
        return 0;
    }
    let r = call(op, rest, &mut []);
    if r < 0 {
        eprintln!("  xizmat: {}", zamin::Error(r));
        return 1;
    }
    let name = rest.split(' ').next().unwrap_or("");
    let done = match op {
        SVC_ADD => tr(["qöşildi va işga tuşirilmoqda", "добавлена и запускается", "added and starting"]),
        SVC_REMOVE => tr(["öçirildi", "удалена", "removed"]),
        SVC_START => tr(["işga tuşirilmoqda", "запускается", "starting"]),
        SVC_STOP => tr(["töxtatildi", "остановлена", "stopped"]),
        _ => tr(["qayta işga tuşirilmoqda", "перезапускается", "restarting"]),
    };
    println!("  {}: {}", name, done);
    0
}

fn list() -> i64 {
    let mut buf = alloc::vec![0u8; 8192];
    let n = call(SVC_LIST, "", &mut buf);
    if n < 0 {
        eprintln!("  xizmat: {}", zamin::Error(n));
        return 1;
    }
    let text = String::from_utf8_lossy(&buf[..n as usize]);
    if text.trim().is_empty() {
        println!("  {}", tr(["Xizmatlar yöq. Qöşiş: xizmat qöş veb veb 8080 /tmp", "Служб нет. Добавить: xizmat qöş veb veb 8080 /tmp", "No services. Add: xizmat add veb veb 8080 /tmp"]));
        return 0;
    }
    println!(
        "  {:<12} {:<13} {:>5} {:>6}  {:<10} {}",
        tr(["NOM", "ИМЯ", "NAME"]),
        tr(["HOLAT", "СОСТОЯНИЕ", "STATE"]),
        "PID",
        tr(["QAYTA", "ПОВТ.", "RESTRT"]),
        tr(["EGASI", "ВЛАДЕЛЕЦ", "OWNER"]),
        tr(["BUYRUQ", "КОМАНДА", "COMMAND"])
    );
    for line in text.lines() {
        let f: alloc::vec::Vec<&str> = line.split('\t').collect();
        if f.len() < 6 {
            continue;
        }
        println!("  {:<12} {:<13} {:>5} {:>6}  {:<10} {}", f[0], f[1], f[2], f[3], f[4], f[5]);
    }
    0
}
