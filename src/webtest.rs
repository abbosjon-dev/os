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
        // BigInt
        ("const a = 2n ** 64n; a + '' + typeof a", "18446744073709551616bigint"),
        ("(123456789012345678901234567890n * 3n).toString() + ':' + (10n / 3n) + ':' + (-7n % 2n)", "370370367037037036703703703670:3:-1"),
        ("BigInt(2 ** 53) + 1n === 9007199254740993n ? 'aniq' : 'yöq'", "aniq"),
        ("(0xffn).toString(2) + ':' + (1n << 70n) + ':' + BigInt('12345678901234567890') % 97n", "11111111:1180591620717411303424:3"),
        ("let x; try { 1n + 1; } catch (e) { x = 'xato'; } x + (5n > 3) + (2n == 2) + BigInt.asIntN(8, 255n) + BigInt.asUintN(8, -1n)", "xatotruetrue-1255"),
        // Proxy / Reflect / defineProperty / delete
        ("const p = new Proxy({a: 1}, { get: (t, k) => k in t ? t[k] : 'yöq:' + k }); p.a + p.b", "1yöq:b"),
        ("const log = []; const p = new Proxy({}, { set(t, k, v) { log.push(k + '=' + v); t[k] = v * 2; return true; } }); p.x = 5; log.join() + p.x", "x=510"),
        ("const p = new Proxy({a: 1, b: 2}, { has: (t, k) => k !== 'b', ownKeys: () => ['a', 'z'], deleteProperty(t, k) { return k == 'a'; } }); ('a' in p) + ':' + ('b' in p) + ':' + Object.keys(p).join('') + ':' + (delete p.a)", "true:false:az:true"),
        ("const o = {x: 1, y: 2}; delete o.x; Object.keys(o).join() + Reflect.has(o, 'y') + Reflect.get(o, 'y') + Reflect.ownKeys({q: 1, r: 2}).length", "ytrue22"),
        ("const o = {}; Object.defineProperty(o, 'k', { get() { return 42; } }); Object.defineProperty(o, 'v', { value: 7 }); o.k + o.v + Object.getOwnPropertyDescriptor(o, 'v').value", "56"),
        ("let t = 0; const o = {}; Object.defineProperty(o, 'w', { set(x) { t = x * 3; } }); o.w = 4; t + Reflect.apply(Math.max, null, [1, 9, 3])", "21"),
        ("class A { get g() { return 1; } } ('g' in new A()) + ':' + ('x' in {x: undefined})", "true:true"),
        // WeakRef / structuredClone
        ("const o = {n: 3}; const w = new WeakRef(o); w.deref().n + (typeof new FinalizationRegistry(() => 0).register)", "3function"),
        ("const a = {x: [1, {y: 2}], m: new Map([['k', 5]]), d: new Date(1000)}; a.self = a; const b = structuredClone(a); b.x[1].y = 9; '' + a.x[1].y + b.x[1].y + (b.self === b) + (b.self !== a) + b.m.get('k') + b.d.getTime()", "29truetrue51000"),
        // ArrayBuffer / typed arrays / DataView
        ("const u = new Uint8Array([1, 2, 300, -1]); u.join(',') + ':' + u.length + ':' + u.byteLength", "1,2,44,255:4:4"),
        ("const b = new ArrayBuffer(8); const dv = new DataView(b); dv.setUint16(0, 0x1234); dv.setFloat32(4, 1.5, true); dv.getUint8(0) + ',' + dv.getUint16(0, true) + ',' + dv.getFloat32(4, true) + ',' + new Uint8Array(b)[1]", "18,13330,1.5,52"),
        ("const f = new Float64Array(3); f[0] = 1.5; f[2] = -2; const i = new Int16Array(f.buffer, 8, 4); f.join(' ') + ':' + i.length + ':' + Array.from(f).length", "1.5 0 -2:4:3"),
        ("const c = new Uint8ClampedArray([300, -5, 1.6]); [...c].join() + ':' + new Int8Array([200])[0]", "255,0,2:-56"),
        ("const a = Uint8Array.from([3, 1, 2]); a.sort(); const m = a.map(x => x * 10); const s = a.subarray(1); s[0] = 99; a.join() + '|' + m.join() + '|' + (m instanceof Object) + '|' + a.reduce((p, x) => p + x, 0) + '|' + a.slice(1, 2).join()", "1,99,3|10,20,30|true|103|99"),
        ("const t = new Uint16Array(4); t.fill(7, 1, 3); t.set([5, 6], 2); t.join() + ':' + t.indexOf(6) + ':' + t.includes(7)", "0,7,5,6:3:true"),
        // TextEncoder / TextDecoder / atob / btoa
        ("const e = new TextEncoder().encode('Oʻzbek ş'); e.length + ':' + new TextDecoder().decode(e)", "10:Oʻzbek ş"),
        ("btoa('Zamin OS') + ':' + atob('WmFtaW4gT1M=') + ':' + atob(btoa('ab\\u00ff')).length", "WmFtaW4gT1M=:Zamin OS:3"),
        // Intl
        ("new Intl.NumberFormat('en-US').format(1234567.891) + '|' + new Intl.NumberFormat('uz').format(1234567.5) + '|' + new Intl.NumberFormat('ru').format(1234)", "1,234,567.891|1\u{a0}234\u{a0}567,5|1234"),
        ("new Intl.NumberFormat('en-US', {style: 'currency', currency: 'USD'}).format(1234.5) + '|' + new Intl.NumberFormat('uz', {style: 'currency', currency: 'UZS'}).format(50000) + '|' + new Intl.NumberFormat('en', {style: 'percent'}).format(0.256)", "$1,234.50|50\u{a0}000,00\u{a0}soʻm|26%"),
        ("(12345.678).toLocaleString('en-US', {maximumFractionDigits: 1}) + '|' + new Intl.NumberFormat('en', {notation: 'compact'}).format(1500000)", "12,345.7|1.5M"),
        ("const d = new Date(Date.UTC ? 0 : 0); const f = new Intl.DateTimeFormat('en-US', {timeZone: 'UTC', year: 'numeric', month: 'long', day: 'numeric'}); f.format(new Date(1733356800000))", "December 5, 2024"),
        ("new Intl.DateTimeFormat('uz', {timeZone: 'UTC', year: 'numeric', month: 'long', day: 'numeric', weekday: 'long'}).format(new Date(1733356800000)) + '|' + new Intl.DateTimeFormat('ru', {timeZone: 'UTC'}).format(new Date(1733356800000))", "payşanba, 5-dekabr, 2024|05.12.2024"),
        ("['şaftoli', 'olma', 'Banan', 'çiya', 'anor'].sort(new Intl.Collator('uz').compare).join() + '|' + ['a10', 'a9', 'a100'].sort(new Intl.Collator('en', {numeric: true}).compare).join()", "anor,Banan,çiya,olma,şaftoli|a9,a10,a100"),
        ("const p = new Intl.PluralRules('ru'); [1, 3, 5, 21].map(n => p.select(n)).join() + '|' + new Intl.PluralRules('en', {type: 'ordinal'}).select(22)", "one,few,many,one|two"),
        ("new Intl.RelativeTimeFormat('uz').format(-3, 'day') + '|' + new Intl.RelativeTimeFormat('en').format(2, 'hours') + '|' + new Intl.ListFormat('uz').format(['olma', 'nok', 'uzum'])", "3 kun oldin|in 2 hours|olma, nok va uzum"),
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

/// JS modullari: import / export, qayta eksport, dinamik import(), import.meta.
pub fn self_test_modules() -> Result<usize, String> {
    let mods: &[(&str, &str)] = &[
        ("http://t.uz/app/math.js", "export const PI = 3; export function kv(x) { return x * x; } export default function qoş(a, b) { return a + b; } let ichki = 7; export { ichki as yaşirin };"),
        ("http://t.uz/app/lib/util.js", "import { kv } from '../math.js'; export class Nuqta { constructor(x) { this.x = x; } uzun() { return kv(this.x); } } export let hisob = 0; export const { a, b: [c] } = { a: 1, b: [2] };"),
        ("http://t.uz/app/hammasi.js", "export * from './math.js'; export * as u from './lib/util.js'; export { default as qoşiş } from './math.js';"),
        ("http://t.uz/app/a.js", "import { b } from './b.js'; export const a = 'A'; export function ab() { return a + b(); }"),
        ("http://t.uz/app/b.js", "import { a } from './a.js'; export function b() { return 'B' + a; }"),
        ("http://t.uz/app/meta.js", "export const u = import.meta.url;"),
        ("http://t.uz/app/side.js", "globalThis.__yon = (globalThis.__yon || 0) + 1; export default 42;"),
    ];
    let cases: &[(&str, &str)] = &[
        ("import qoş, { PI, kv } from './math.js'; __r = qoş(PI, kv(2));", "7"),
        ("import * as m from './math.js'; __r = m.PI + m.yaşirin + m.default(1, 1) + typeof m.ichki;", "12undefined"),
        ("import { Nuqta, a, c } from './lib/util.js'; __r = new Nuqta(5).uzun() + a + c;", "28"),
        ("import { kv, u, qoşiş } from './hammasi.js'; __r = kv(3) + u.a + qoşiş(1, 2);", "13"),
        ("import { ab } from './a.js'; __r = ab();", "ABA"),
        ("import { u } from './meta.js'; __r = u;", "http://t.uz/app/meta.js"),
        ("import './side.js'; import x from './side.js'; __r = __yon + ':' + x;", "1:42"),
        ("__r = 0; import('./math.js').then(m => { __r = m.kv(9); });", "81"),
        ("__r = ''; import('./yöq.js').catch(e => { __r = 'xato'; });", "xato"),
        ("import { kv as kvadrat } from './math.js'; export const z = kvadrat(4); __r = z;", "16"),
        ("import d from 'data:text/javascript,export default 5*5'; __r = d;", "25"),
        ("__r = import.meta.url;", "http://t.uz/app/index.html"),
    ];
    let mut n = 0;
    for &(code, want) in cases {
        let got = crate::js::test_modules(mods, code).map_err(|e| alloc::format!("{} → {}", code, e))?;
        if got != want {
            return Err(alloc::format!("{} → {} (kutilgan {})", code, got, want));
        }
        n += 1;
    }
    Ok(n)
}

/// DOM daraxti: removeChild, insertBefore, replaceChild, köçiriş, atributlar, dataset,
/// closest / matches, murakkab tanlagiçlar, innerHTML / outerHTML, cloneNode, fragmentlar.
pub fn self_test_dom() -> Result<usize, String> {
    const HTML: &str = "<body><div id=\"app\"><ul id=\"l\"><li class=\"a\">Bir</li><li class=\"b\" data-user-id=\"7\">Ikki</li><li class=\"c\">Uç</li></ul><p id=\"p\">Salom <b id=\"q\">dunyo</b>!</p></div></body>";
    let cases: &[(&str, &str)] = &[
        ("$('#l').children.length", "3"),
        ("const l = $('#l'); l.removeChild(l.children[1]); l.children.length + ':' + l.textContent", "2:BirUç"),
        ("const l = $('#l'); const li = document.createElement('li'); li.textContent = 'Nol'; l.insertBefore(li, l.firstElementChild); l.firstElementChild.textContent + l.children.length", "Nol4"),
        ("const l = $('#l'); l.appendChild(l.firstElementChild); [...l.children].map(e => e.textContent).join()", "Ikki,Uç,Bir"),
        ("const l = $('#l'); const n = document.createElement('li'); n.textContent = 'Yangi'; l.replaceChild(n, l.children[0]); l.textContent", "YangiIkkiUç"),
        ("const x = $('.b'); x.remove(); x.isConnected + ':' + document.querySelectorAll('li').length", "false:2"),
        ("const b = $('.b'); b.parentNode.id + b.nextElementSibling.className + b.previousElementSibling.className", "lca"),
        ("const b = $('.b'); b.setAttribute('title', 'x'); b.getAttribute('title') + b.hasAttribute('data-user-id') + b.dataset.userId + b.getAttribute('yöq')", "xtrue7null"),
        ("const b = $('.b'); b.dataset.fooBar = 'z'; b.getAttribute('data-foo-bar')", "z"),
        ("$('#q').closest('div').id + $('.b').matches('ul > li.b') + $('#q').matches('p b') + $('#q').closest('ul')", "apptruetruenull"),
        ("document.querySelectorAll('#l li:not(.a)').length + document.querySelector('li[data-user-id=\"7\"]').textContent + document.querySelector('ul li:last-child').className", "2Ikkic"),
        ("const a = $('.a'); a.classList.add('x'); a.classList.replace('a', 'y'); a.className + a.classList.length", "y x2"),
        ("$('.a').outerHTML", "<li class=\"a\">Bir</li>"),
        ("$('#l').innerHTML", "<li class=\"a\">Bir</li><li class=\"b\" data-user-id=\"7\">Ikki</li><li class=\"c\">Uç</li>"),
        ("const c = $('#l').cloneNode(true); $('#app').appendChild(c); document.querySelectorAll('li').length", "6"),
        ("const ul = document.createElement('ul'); for (const t of ['x', 'y']) { const li = document.createElement('li'); li.textContent = t; li.className = 'n'; ul.appendChild(li); } $('#app').append(ul); document.querySelectorAll('li.n').length + '' + ul.children.length + ul.isConnected", "22true"),
        ("const f = document.createDocumentFragment(); f.appendChild(document.createElement('span')); f.append('matn'); $('#p').appendChild(f); $('#p').textContent", "Salom dunyo!matn"),
        ("const n = document.createElement('li'); n.textContent = 'A'; $('.c').after(n); $('#l').lastElementChild.textContent", "A"),
        ("$('#app').contains($('#q')) + ':' + $('#l').contains($('#q'))", "true:false"),
        ("const a = $('.a'); a.toggleAttribute('hidden'); a.hasAttribute('hidden') + ':' + a.getAttributeNames().join()", "true:class,hidden"),
        ("$('#l').insertAdjacentHTML('beforebegin', '<h2 id=\"h\">Sar</h2>'); $('#h').nextElementSibling.id + $('#app').firstElementChild.id", "lh"),
        ("$('#q').replaceWith('X'); $('#p').textContent", "Salom X!"),
        ("const d = document.createElement('div'); d.setAttribute('id', 'yangi'); d.dataset.k = '1'; d.style.color = 'red'; d.innerHTML = '<i>i</i>'; d.outerHTML", "<div id=\"yangi\" style=\"color:red;\" data-k=\"1\"><i>i</i></div>"),
        ("const d = document.createElement('div'); d.className = 'q'; $('#app').prepend(d); d.classList.add('w'); $('#app').firstElementChild.className", "q w"),
        ("const l = $('#l'); const s = l.lastElementChild; l.replaceChildren(s); l.children.length + s.textContent", "1Uç"),
        ("let n = 0; const b = document.createElement('button'); b.textContent = 'B'; b.addEventListener('click', () => n++); $('#app').append(b); b.isConnected", "true"),
    ];
    let mut n = 0;
    let mut errs = String::new();
    for &(code, want) in cases {
        let mut doc = crate::html::parse(HTML);
        let full = alloc::format!("const $ = s => document.querySelector(s); {}", code);
        match crate::js::test_eval_doc(&full, &mut doc) {
            Ok(got) if got == want => n += 1,
            Ok(got) => errs.push_str(&alloc::format!("\n    {} → {} (kutilgan {})", code, got, want)),
            Err(e) => errs.push_str(&alloc::format!("\n    {} → {}", code, e)),
        }
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    Ok(n)
}

/// Hodisalar: qalqiş, capture, stopPropagation, once, removeEventListener, preventDefault,
/// klaviatura, siçqonça (over/out/enter/leave), fokus, input/change, CustomEvent, dispatchEvent.
pub fn self_test_events() -> Result<usize, String> {
    const HTML: &str = "<body><div id=\"o\"><p id=\"m\"><button id=\"b\">B</button></p></div><form id=\"f\"><input id=\"i\" value=\"a\"></form><a id=\"a\" href=\"/x\">L</a><div id=\"z\" onclick=\"window.__in = (window.__in || '') + event.type + this.id\">Z</div></body>";
    let cases: &[(&str, &[(&str, &str)], &str, &str)] = &[
        // qalqiş tartibi va capture
        ("var s = ''; const $ = x => document.getElementById(x); $('o').addEventListener('click', () => s += 'o'); $('m').addEventListener('click', () => s += 'm'); $('b').addEventListener('click', () => s += 'b'); $('o').addEventListener('click', () => s += 'C', true); document.addEventListener('click', () => s += 'd'); window.addEventListener('click', () => s += 'w');",
            &[("click", "#b")], "s", "Cbmodw"),
        // stopPropagation, target / currentTarget, eventPhase
        ("var s = ''; const $ = x => document.getElementById(x); $('m').addEventListener('click', e => { s += e.target.id + e.currentTarget.id + e.eventPhase; e.stopPropagation(); }); $('o').addEventListener('click', () => s += 'X');",
            &[("click", "#b")], "s", "bm3"),
        // once va removeEventListener
        ("var n = 0; const f = () => n += 10; const b = document.getElementById('b'); b.addEventListener('click', () => n++, { once: true }); b.addEventListener('click', f); b.removeEventListener('click', f);",
            &[("click", "#b"), ("click", "#b")], "n", "1"),
        // stopImmediatePropagation
        ("var s = ''; const b = document.getElementById('b'); b.addEventListener('click', e => { s += 1; e.stopImmediatePropagation(); }); b.addEventListener('click', () => s += 2);",
            &[("click", "#b")], "s", "1"),
        // onclick xossasi va atributi
        ("var s = ''; document.getElementById('b').onclick = e => { s += e.type; };",
            &[("click", "#b"), ("click", "#z")], "s + window.__in", "clickclickz"),
        // klaviatura: key, code, keyCode; preventDefault
        ("var s = ''; document.addEventListener('keydown', e => { s += e.key + e.keyCode + (e instanceof KeyboardEvent); if (e.key === 'q') e.preventDefault(); }); document.addEventListener('keyup', e => s += 'u');",
            &[("key", "a"), ("key", "Enter")], "s", "a65trueuEnter13trueu"),
        // siçqonça: over / out / enter / leave
        ("var s = ''; const $ = x => document.getElementById(x); $('o').addEventListener('mouseenter', () => s += 'E'); $('o').addEventListener('mouseleave', () => s += 'L'); $('b').addEventListener('mouseover', e => s += 'v' + e.target.id); $('o').addEventListener('mouseout', () => s += 'x');",
            &[("hover", "#b"), ("hover", "#m"), ("hover", "")], "s", "vbExxL"),
        // fokus: focus, input, change, blur
        ("var s = ''; const i = document.getElementById('i'); i.addEventListener('focus', () => s += 'F'); i.addEventListener('input', () => s += 'I'); i.addEventListener('change', e => s += 'C' + e.target.value); i.addEventListener('blur', () => s += 'B'); document.getElementById('f').addEventListener('focusin', () => s += 'n');",
            &[("focus", "#i"), ("type", "#i bc"), ("blur", "")], "s", "FnIICabcB"),
        // submit: preventDefault
        ("document.getElementById('f').addEventListener('submit', e => e.preventDefault());",
            &[("submit", "#f")], "1", "1"),
        // CustomEvent va dispatchEvent (bubbles), detail, isTrusted
        ("var s = ''; document.getElementById('o').addEventListener('salom', e => s += '' + e.detail.x + e.isTrusted + (e instanceof CustomEvent)); const r = document.getElementById('b').dispatchEvent(new CustomEvent('salom', { bubbles: true, detail: { x: 7 } })); s += r;",
            &[], "s", "7falsetruetrue"),
        // bubbles: false — ota eşitmaydi; cancelable preventDefault → dispatchEvent false
        ("var s = ''; document.getElementById('o').addEventListener('x', () => s += 'o'); document.getElementById('b').addEventListener('x', e => e.preventDefault()); s += document.getElementById('b').dispatchEvent(new Event('x', { cancelable: true }));",
            &[], "s", "false"),
        // EventTarget obyekti va handleEvent
        ("var s = ''; const t = new EventTarget(); t.addEventListener('p', { handleEvent(e) { s += 'h' + e.type; } }); t.addEventListener('p', e => s += e.target === t); t.dispatchEvent(new Event('p'));",
            &[], "s", "hptrue"),
        // DOMContentLoaded tinglovçisi qöşiladi; yaratilgan element tinglovçisi qöşilgandan keyin işlaydi
        ("var n = 0; const btn = document.createElement('button'); btn.id = 'yb'; btn.addEventListener('click', () => n += 5); document.body.appendChild(btn);",
            &[("click", "#yb")], "n", "5"),
        // composedPath
        ("var p = ''; document.getElementById('b').addEventListener('click', e => p = e.composedPath().map(x => x.id || x.nodeName || 'w').length);",
            &[("click", "#b")], "p > 4", "true"),
    ];
    let mut n = 0;
    let mut errs = String::new();
    for &(setup, acts, res, want) in cases {
        match crate::js::test_events(HTML, setup, acts, res) {
            Ok(got) if got == want => n += 1,
            Ok(got) => errs.push_str(&alloc::format!("\n    {} → {} (kutilgan {})", setup, got, want)),
            Err(e) => errs.push_str(&alloc::format!("\n    {} → {}", setup, e)),
        }
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    Ok(n)
}

/// Web API: requestAnimationFrame, performance, XMLHttpRequest, MutationObserver,
/// ResizeObserver, IntersectionObserver, getBoundingClientRect, WebSocket (holat), WS kadrlari.
pub fn self_test_webapi() -> Result<usize, String> {
    const HTML: &str = "<body><div id=\"a\" class=\"k\">A</div><div id=\"b\">B</div><ul id=\"l\"><li>1</li></ul></body>";
    let g: &[(&str, f32, f32, f32, f32)] = &[("#a", 10.0, 20.0, 300.0, 40.0), ("#b", 10.0, 900.0, 200.0, 50.0)];
    let cases: &[(&str, f32, &str, &str)] = &[
        ("var t = 0, n = 0; function f(ts) { t = ts; if (++n < 3) requestAnimationFrame(f); } requestAnimationFrame(f);", 0.0, "n + ':' + (t > 1000)", "3:true"),
        ("var c = 0; const id = requestAnimationFrame(() => c++); cancelAnimationFrame(id);", 0.0, "c", "0"),
        ("var p = performance.now(); var q = typeof performance.timeOrigin;", 0.0, "(p >= 0) + q", "truenumber"),
        ("var s = ''; setTimeout((a, b) => s = a + b, 5, 'x', 'y');", 0.0, "s", "xy"),
        // XHR: asinxron, onload, JSON
        ("var r = ''; const x = new XMLHttpRequest(); x.open('GET', 'm.json'); x.responseType = 'json'; x.onload = () => r = x.status + ':' + x.response.a + ':' + x.readyState + ':' + x.responseURL; x.send(); r += 'avval';", 0.0, "r", "200:5:4:http://t.uz/app/m.json"),
        ("var st = []; const x = new XMLHttpRequest(); x.onreadystatechange = () => st.push(x.readyState); x.addEventListener('loadend', () => st.push('e')); x.open('POST', '/api'); x.setRequestHeader('Content-Type', 'text/plain'); x.send('salom');", 0.0, "st.join() + '|' + 1", "1,4,e|1"),
        ("var r; const x = new XMLHttpRequest(); x.open('POST', '/api', false); x.send('abc'); r = x.responseText + ':' + x.getResponseHeader('Content-Type');", 0.0, "r", "POST abc:text/plain; charset=utf-8"),
        ("var r = ''; const x = new XMLHttpRequest(); x.open('GET', '/yoq'); x.onload = () => r = x.status + x.statusText; x.send();", 0.0, "r", "404Not Found"),
        ("var r = ''; const x = new XMLHttpRequest(); x.open('GET', '/xato'); x.onerror = () => r = 'err' + x.status; x.send();", 0.0, "r", "err0"),
        // MutationObserver
        ("var log = []; const mo = new MutationObserver((recs, o) => { for (const r of recs) log.push(r.type + ':' + (r.attributeName || r.addedNodes.length + '/' + r.removedNodes.length) + (r.oldValue ? '=' + r.oldValue : '')); }); mo.observe(document.body, { childList: true, subtree: true, attributes: true, attributeOldValue: true }); const a = document.getElementById('a'); a.setAttribute('title', 'x'); a.classList.add('m'); document.getElementById('l').appendChild(document.createElement('li')); document.getElementById('b').remove();", 0.0, "log.join()", "attributes:title,attributes:class=k,childList:1/0,childList:0/1"),
        ("var n = 0; const mo = new MutationObserver(r => n += r.length); mo.observe(document.getElementById('a'), { attributeFilter: ['data-x'] }); const a = document.getElementById('a'); a.setAttribute('title', 'y'); a.dataset.x = '1'; var t = mo.takeRecords().length; mo.disconnect(); a.dataset.x = '2';", 0.0, "n + ':' + t", "0:1"),
        // geometriya
        ("var r = document.getElementById('a').getBoundingClientRect();", 0.0, "r.width + ',' + r.height + ',' + r.top + ',' + document.getElementById('a').offsetWidth", "300,40,20,300"),
        ("var r = document.getElementById('a').getBoundingClientRect();", 15.0, "r.top + ',' + scrollY", "5,15"),
        // ResizeObserver: boşlang'iç hisobot
        ("var w = 0; new ResizeObserver(es => { for (const e of es) w = e.contentRect.width + 'x' + e.borderBoxSize[0].blockSize; }).observe(document.getElementById('a'));", 0.0, "w", "300x40"),
        // IntersectionObserver: a körinadi, b körinmaydi
        ("var s = ''; const io = new IntersectionObserver(es => { for (const e of es) s += e.target.id + (e.isIntersecting ? '+' : '-') + e.intersectionRatio; }); io.observe(document.getElementById('a')); io.observe(document.getElementById('b'));", 0.0, "s", "a+1b-0"),
        ("var s = ''; new IntersectionObserver(es => es.forEach(e => s += e.isIntersecting), { threshold: [0, 0.5] }).observe(document.getElementById('b'));", 600.0, "s", "true"),
        // WebSocket: holat va xatolar (tarmoqsiz)
        ("var ws = new WebSocket('wss://echo.t.uz/s', ['chat']); var e = ''; try { ws.send('x'); } catch (er) { e = 'ise'; }", 0.0, "ws.readyState + ws.url + e + ws.CLOSED", "0wss://echo.t.uz/sise3"),
        ("var e = ''; try { new WebSocket('ftp://x'); } catch (er) { e = String(er).slice(0, 11); }", 0.0, "e", "SyntaxError"),
        ("var w = new WebSocket('/jonli');", 0.0, "w.url", "ws://t.uz/jonli"),
        // element.click() va focus()
        ("var n = 0; const a = document.getElementById('a'); a.addEventListener('click', e => n += e.isTrusted ? 10 : 1); a.click();", 0.0, "n", "1"),
    ];
    let mut n = 0;
    let mut errs = String::new();
    for &(code, scroll, res, want) in cases {
        match crate::js::test_webapi(HTML, code, g, scroll, res) {
            Ok(got) if got == want => n += 1,
            Ok(got) => errs.push_str(&alloc::format!("\n    {} → {} (kutilgan {})", code, got, want)),
            Err(e) => errs.push_str(&alloc::format!("\n    {} → {}", code, e)),
        }
    }
    match crate::net::ws::self_test() {
        Ok(k) => n += k,
        Err(e) => errs.push_str(&alloc::format!("\n    WebSocket kadrlari: {}", e)),
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    Ok(n)
}

/// T102: <template>, custom elements, shadow DOM va slot lar.
pub fn self_test_components() -> Result<usize, String> {
    const HTML: &str = "<body><template id=\"t\"><li class=\"it\"><b>X</b></li></template><ul id=\"l\"></ul><my-box id=\"mb\" title=\"z\"><span slot=\"h\">Sarlavha</span>Matn</my-box><div id=\"host\"><span>light</span></div><marquee id=\"mq\">Yugur</marquee><template id=\"ks\"><style>.k{color:red}</style><div class=\"k\"><b><slot name=\"s\">S</slot></b><div><slot>matn</slot></div></div></template><style>k-a,k-h{display:block}</style><p id=\"pp\">A: <span id=\"es\"></span></p><p id=\"pq\">Z</p><div class=\"qa\"><k-a><span slot=\"s\">SA</span>ua</k-a><k-a><span slot=\"s\">SB</span>ub</k-a><k-h boshi=\"5\"></k-h></div></body>";
    let cases: &[(&str, &str, &str)] = &[
        // template: ko'rinmaydi, content — DocumentFragment
        ("", "document.querySelectorAll('.it').length + document.getElementById('t').tagName", "0TEMPLATE"),
        ("const t = document.getElementById('t'); const c = t.content.cloneNode(true); c.querySelector('b').textContent = 'Y'; const l = document.getElementById('l'); l.appendChild(c); l.appendChild(document.importNode(t.content, true));",
            "document.querySelectorAll('#l li').length + document.querySelector('#l b').textContent + document.getElementById('t').content.childNodes.length + document.querySelectorAll('#l b')[1].textContent", "2Y1X"),
        // custom element: mavjud elementni yangilaş, kuzatiladigan atributlar, hayot sikli
        ("var log = []; class MyBox extends HTMLElement { static get observedAttributes() { return ['title']; } constructor() { super(); this.n = 1; log.push('c'); } connectedCallback() { log.push('con' + this.id); } attributeChangedCallback(a, o, v) { log.push(a + '=' + v); } hi() { return 'hi' + this.n; } } customElements.define('my-box', MyBox); document.getElementById('mb').setAttribute('title', 'q'); document.getElementById('mb').setAttribute('lang', 'uz');",
            "log.join() + '|' + document.getElementById('mb').hi() + (customElements.get('my-box') === MyBox)", "c,title=z,conmb,title=q|hi1true"),
        // createElement → qöşilganda konstruktor + connected, remove → disconnected
        ("var s = ''; class XB extends HTMLElement { constructor() { super(); s += 'k'; } connectedCallback() { s += 'c'; this.textContent = 'ok'; } disconnectedCallback() { s += 'd'; } get dbl() { return 2 * this.v; } } customElements.define('x-b', XB); const e = document.createElement('x-b'); e.v = 21; s += '|'; document.body.appendChild(e); s += document.querySelector('x-b').textContent + e.dbl; e.remove();",
            "s + document.querySelectorAll('x-b').length", "|kcok42d0"),
        ("var r = ''; customElements.whenDefined('z-z').then(c => r = typeof c); customElements.define('z-z', class extends HTMLElement {});", "r", "function"),
        ("var r = ''; try { customElements.define('nodash', class extends HTMLElement {}); } catch (e) { r = 'err'; }", "r", "err"),
        // shadow DOM: open root, slot, scoped style
        ("const h = document.getElementById('host'); var sr = h.attachShadow({ mode: 'open' }); sr.innerHTML = '<style>p { color: red } :host { display: block }</style><p class=\"in\" id=\"in2\">ichki <slot></slot></p>';",
            "(document.getElementById('host').shadowRoot === sr) + ':' + sr.querySelector('.in').textContent + ':' + sr.getElementById('in2').id + ':' + (sr.host === document.getElementById('host')) + sr.mode", "true:ichki light:in2:trueopen"),
        // nomli slot lar, zaxira tarkib, closed rejim
        ("const sr = document.getElementById('mb').attachShadow({ mode: 'closed' }); sr.innerHTML = '<h3><slot name=\"h\">yoq</slot></h3><div><slot>zaxira</slot></div><i><slot name=\"f\">F</slot></i>';",
            "(document.getElementById('mb').shadowRoot === null) + document.querySelector('#mb h3').textContent + '/' + document.querySelector('#mb div').textContent.trim() + '/' + document.querySelector('#mb i').textContent", "trueSarlavha/Matn/F"),
        // bog'lanmagan elementda innerHTML → daraxt
        ("const d = document.createElement('div'); d.innerHTML = '<p class=\"a\">x<b id=\"q\">y</b></p>'; var r = d.querySelector('#q').textContent + d.children.length + d.textContent;", "r", "y1xy"),
        // expando xossalar
        ("const a = document.getElementById('l'); a.foo = 5; a.bar = { x: 1 };", "'' + document.getElementById('l').foo + document.getElementById('l').bar.x", "51"),
        // custom element ichida shadow root
        ("class UC extends HTMLElement { connectedCallback() { const r = this.attachShadow({ mode: 'open' }); r.innerHTML = '<b>' + this.getAttribute('ism') + '</b>'; } } customElements.define('u-c', UC); document.body.insertAdjacentHTML('beforeend', '<u-c ism=\"Ali\"></u-c>');",
            "document.querySelector('u-c b').textContent + !!document.querySelector('u-c').shadowRoot", "Alitrue"),
        // shadow root ga template nusxasini appendChild (slot bilan)
        ("const t = document.getElementById('t'); class TC extends HTMLElement { constructor() { super(); this.attachShadow({ mode: 'open' }).appendChild(t.content.cloneNode(true)); this.shadowRoot.append(document.createElement('hr')); } } customElements.define('t-c', TC); document.body.insertAdjacentHTML('beforeend', '<t-c>q</t-c>');",
            "document.querySelector('t-c b').textContent + document.querySelector('t-c').innerHTML.includes('<hr') + document.querySelector('t-c').shadowRoot.innerHTML.includes('<hr') + document.querySelectorAll('t-c hr').length", "Xtruetrue1"),
        // bo'ş (void) elementlar ham DOM elementi: hr, br, img
        ("document.body.insertAdjacentHTML('beforeend', '<div id=\"z\"><hr><p>x</p><br><img src=\"a.png\"></div>');", "document.querySelectorAll('#z hr').length + ':' + document.querySelectorAll('hr').length + ':' + document.querySelectorAll('#z img').length + ':' + document.querySelectorAll('#z p').length + ':' + document.getElementById('z').children.length + ':' + document.getElementById('z').innerHTML", "1:1:1:1:4:<hr><p>x</p><img src=\"a.png\">"),
        // tahlilda böş qolgan element: textContent satr içida, töğri joyda paydo bölsin
        ("const es = document.getElementById('es'); es.textContent = 'x'; es.textContent += 'y';", "document.getElementById('pp').textContent + '|' + document.getElementById('pq').textContent + '|' + es.textContent", "A: xy|Z|xy"),
        // bir qatordagi bir neçta xost (template + slot) va böş elementga innerHTML
        ("const ks = document.getElementById('ks'); class KA extends HTMLElement { constructor() { super(); this.attachShadow({ mode: 'open' }).appendChild(ks.content.cloneNode(true)); } } customElements.define('k-a', KA); class KH extends HTMLElement { connectedCallback() { this.innerHTML = '<b>H:</b> ' + this.getAttribute('boshi'); } } customElements.define('k-h', KH);", "document.querySelectorAll('k-a').length + document.querySelector('k-h').textContent + [...document.querySelectorAll('k-a b')].map(b => b.textContent).join('') + document.querySelectorAll('k-a slot').length", "2H: 5SASB0"),
    ];
    let mut n = 0;
    let mut errs = String::new();
    for &(code, res, want) in cases {
        match crate::js::test_webapi(HTML, code, &[], 0.0, res) {
            Ok(got) if got == want => n += 1,
            Ok(got) => errs.push_str(&alloc::format!("\n    {} → {} (kutilgan {})", code, got, want)),
            Err(e) => errs.push_str(&alloc::format!("\n    {} → {}", code, e)),
        }
    }
    let sc = crate::js::scope_css(":host { a: 1 } .x, p { b: 2 } :host(.on) i { c: 3 }", "my-el");
    if sc.replace(' ', "") == "my-el{a:1}my-el.x,my-elp{b:2}my-el.oni{c:3}" || sc == "my-el{ a: 1 }my-el .x,my-el p{ b: 2 }my-el.on i{ c: 3 }" {
        n += 1;
    } else {
        errs.push_str(&alloc::format!("\n    scope_css → {}", sc));
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    Ok(n)
}
