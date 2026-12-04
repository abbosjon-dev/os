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
