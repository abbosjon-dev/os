//! "Veb to'liq" (0.0.44) bosqiçi self-testlari: CSS qoldiqlari, JS tili va
//! kutubxonasi, DOM / hodisalar / Web API, HTML (template, shadow DOM).

use alloc::string::String;
use alloc::vec::Vec;

fn col(src: &str, t: &str) -> Option<u32> {
    let d = crate::html::parse(src);
    d.blocks.iter().flat_map(|b| b.spans.iter()).find(|s| s.text.contains(t)).and_then(|s| s.color)
}

/// CSS qoldiqlari: @layer tartibi, ::first-line, perspective.
pub fn self_test_css() -> Result<usize, String> {
    let mut n = 0;
    let mut ok = |c: bool, m: &str| -> Result<(), String> {
        n += 1;
        if c { Ok(()) } else { Err(String::from(m)) }
    };
    // @layer: keyinroq e'lon qilingan qatlam kuçli, qatlamsiz qoida hammasidan kuçli
    let s = "<style>@layer asos, mavzu; @layer mavzu { p { color:#00ff00 } } @layer asos { p#x { color:#ff0000 } } </style><p id=x>L1</p>";
    ok(col(s, "L1") == Some(0x00ff00), "@layer: keyingi qatlam specificity dan ustun")?;
    let s = "<style>@layer q1 { #y { color:#ff0000 } } p { color:#0000ff }</style><p id=y>L2</p>";
    ok(col(s, "L2") == Some(0x0000ff), "@layer: qatlamsiz qoida kuçli")?;
    let s = "<style>@layer { p { color:#ff0000 } } @layer w { p { color:#00ff00 } }</style><p>L3</p>";
    ok(col(s, "L3") == Some(0x00ff00), "@layer: nomsiz + nomli tartib")?;
    // ::first-line — faqat birinçi qator
    let txt = "Birinçi qator sözlari uzun matn bilan davom etadi va albatta keyingi qatorga ötadi, çunki kenglik tor ekan bu yerda";
    let its = crate::gui::layout_probe_text(crate::html::parse(&alloc::format!("<style>p::first-line{{color:#ff0000;font-weight:bold}} p{{color:#000010}}</style><p>{}</p>", txt)), 300);
    let ws: Vec<&(String, usize, usize, u32, bool)> = its.iter().filter(|i| !i.0.trim().is_empty()).collect();
    let y0 = ws.first().map(|i| i.2).unwrap_or(0);
    let first_red = ws.iter().filter(|i| i.2 == y0).all(|i| i.3 == 0xff0000 && i.4);
    let rest_plain = ws.iter().filter(|i| i.2 > y0).all(|i| i.3 != 0xff0000);
    ok(first_red && rest_plain && ws.iter().any(|i| i.2 > y0), "::first-line")?;
    // perspective: transform funksiyasi va ota xossasi
    let t = crate::css::parse_transform("perspective(400px) rotateX(40deg)", 16.0).ok_or("tf")?;
    ok(t.pd == 400.0 && t.rx == 40.0 && t.sy < 0.8, "perspective() + rotateX")?;
    let d = crate::html::parse("<div style=\"perspective:600px\"><div id=k style=\"transform:rotateY(30deg);background:#ff0000\">Q</div></div>");
    let pd = d.fx.iter().map(|f| f.to.tf).find(|t| t.ry == 30.0).map(|t| t.pd);
    ok(pd == Some(600.0), "perspective xossasi bolaga")?;
    // line-clamp: oxirgi qator '…'
    let txt = "Bu uzun matn ikki qatorda körsatiladi qolgani qirqiladi va oxirida uç nuqta paydo böladi albatta keyingi qatorlar ham bor";
    let its = crate::gui::layout_probe_text(crate::html::parse(&alloc::format!("<p style=\"display:-webkit-box;-webkit-line-clamp:2;overflow:hidden\">{}</p>", txt)), 300);
    ok(its.iter().any(|i| i.0.ends_with('…')), "line-clamp uç nuqta")?;
    Ok(n)
}

/// JS tili: yorliqlar, Symbol, iterator protokoli, generatorlar.
pub fn self_test_js() -> Result<usize, String> {
    let cases: &[(&str, &str)] = &[
        // yorliqli break / continue
        ("let s = ''; tashqi: for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) { if (j == 1) continue tashqi; if (i == 2) break tashqi; s += i + '' + j; } } s", "0010"),
        ("let n = 0; a: while (true) { do { n++; if (n > 4) break a; } while (true); } n", "5"),
        ("let r = ''; blok: { r += 'a'; if (r) break blok; r += 'b'; } r", "a"),
        // Symbol
        ("const s = Symbol('id'); const o = {[s]: 7, x: 1}; typeof s + o[s] + Object.keys(o).length + s.description + String(s)", "symbol71idSymbol(id)"),
        ("Symbol('a') === Symbol('a') ? 'h' : 'y'", "y"),
        ("Symbol.for('k') === Symbol.for('k') ? Symbol.keyFor(Symbol.for('k')) : 'y'", "k"),
        // iterator protokoli
        ("const it = { [Symbol.iterator]() { let i = 0; return { next: () => i < 3 ? {value: i++, done: false} : {value: undefined, done: true} }; } }; [...it].join('') + Array.from(it).length", "0123"),
        ("class Oraliq { constructor(a, b) { this.a = a; this.b = b; } *[Symbol.iterator]() { for (let i = this.a; i <= this.b; i++) yield i; } } let s = 0; for (const x of new Oraliq(1, 4)) s += x; s + ':' + [...new Oraliq(5, 7)]", "10:5,6,7"),
        ("const [a, b, ...c] = new Set([1, 2, 3, 4]); a + b + c.length", "5"),
        // generatorlar
        ("function* g() { yield 1; yield 2; return 3; } const it = g(); const a = it.next(); const b = it.next(); const c = it.next(); const d = it.next(); '' + a.value + a.done + b.value + c.value + c.done + d.value + d.done", "1false23trueundefinedtrue"),
        ("function* fib() { let [a, b] = [0, 1]; while (true) { yield a; [a, b] = [b, a + b]; } } const r = []; for (const x of fib()) { if (x > 50) break; r.push(x); } r.join(',')", "0,1,1,2,3,5,8,13,21,34"),
        ("function* hisob() { let jami = 0; while (true) { const x = yield jami; jami += x; } } const h = hisob(); h.next(); h.next(5); h.next(10); h.next(1).value", "16"),
        ("function* ichki() { yield 'a'; yield 'b'; return 'R'; } function* tashqi() { const r = yield* ichki(); yield r; yield* [1, 2]; } [...tashqi()].join('')", "abR12"),
        ("function* g() { try { yield 1; yield 2; } finally { log.push('yopildi'); } } var log = []; for (const x of g()) { break; } log.join()", "yopildi"),
        ("function* g() { try { yield 1; } catch (e) { yield 'ushlandi:' + e; } } const it = g(); it.next(); it.throw('X').value", "ushlandi:X"),
        ("function* g() { yield 1; yield 2; } const it = g(); it.next(); const r = it.return(9); r.value + '' + r.done + it.next().done", "9truetrue"),
        ("const o = { *qadam(n) { for (let i = 0; i < n; i++) yield i * i; } }; [...o.qadam(4)].join(' ')", "0 1 4 9"),
        ("function* ids() { let i = 0; while (true) yield ++i; } const g = ids(); g.next().value + g.next().value + g.next().value + ':' + (g[Symbol.iterator]() === g)", "6:true"),
        ("function* rek(n) { if (n > 0) { yield n; yield* rek(n - 1); } } [...rek(5)].join('')", "54321"),
        ("const g = (function* () { yield* 'ab'; })(); Array.from(g, x => x.toUpperCase()).join('')", "AB"),
        // async generator va for await
        ("async function* ag() { yield 1; yield await Promise.resolve(2); yield 3; } let s = 0; async function f() { for await (const x of ag()) s += x; return s; } let r = 0; f().then(v => { r = v; }); s", "6"),
        ("async function f() { let t = ''; for await (const x of [Promise.resolve('a'), 'b']) t += x; return t; } let o = ''; f().then(v => { o = v; }); typeof f", "function"),
    ];
    let mut n = 0;
    for &(code, want) in cases {
        let got = crate::js::test_eval(code)?;
        if got != want {
            return Err(alloc::format!("{} → {} (kutilgan {})", code, got, want));
        }
        n += 1;
    }
    Ok(n)
}
