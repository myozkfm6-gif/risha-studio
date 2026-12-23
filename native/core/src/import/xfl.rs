//! Adobe Animate / Flash بصيغته المفتوحة (‎.fla‎ الحديث = zip بداخله XFL، أو مجلد ‎.xfl‎ مضغوط).
//! نقرا الخط الزمني الرئيسي والرموز (Symbols) المتداخلة، الأشكال بحوافها ومنحنياتها وتعبئاتها وخطوطها،
//! الحركة الكلاسيكية (Classic tween) مع التسارع والدوران، الأقنعة، الطبقات المخفية، الشفافية، وتوقيت
//! الرموز الرسومية (Loop / Play once / Single frame).
//!
//! كل نسخة رمز تتحرك تصير عقدة بعظمتين (دوران·تحجيم·دوران) حتى نمثّل أي مصفوفة، حتى الميلان، بدون خسارة.
//! النسخ الثابتة تندمج بأبوها حتى ما تكثر العظام. الرسم يبقى بإحداثياته، والحركة مسارات.

use super::{key, stroke, Imported};
use crate::geom::Affine;
use crate::model::*;
use roxmltree::Node;
use std::collections::HashMap;

// ---------------------------------------------------------------- قراءة zip حتى لو فهرسه تالف

/// بعض نسخ Animate تحفظ فهرس zip مزاح، فنقرا الملفات من رؤوسها المحلية مباشرة.
pub fn scan_zip(b: &[u8]) -> HashMap<String, Vec<u8>> {
    use std::io::Read;
    let mut out = HashMap::new();
    let u16le = |i: usize| b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize).unwrap_or(0);
    let u32le = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize).unwrap_or(0);
    let mut i = 0usize;
    while i + 30 <= b.len() {
        let Some(off) = b[i..].windows(4).position(|w| w == b"PK\x03\x04") else { break };
        i += off;
        let (flag, meth, cs, nl, el) = (u16le(i + 6), u16le(i + 8), u32le(i + 18), u16le(i + 26), u16le(i + 28));
        let name = String::from_utf8_lossy(b.get(i + 30..i + 30 + nl).unwrap_or(&[])).to_string();
        let s = i + 30 + nl + el;
        if s > b.len() { break; }
        let mut used = cs;
        let data: Option<Vec<u8>> = if meth == 8 && flag & 8 != 0 && cs == 0 {
            let mut d = flate2::Decompress::new(false);
            let mut v = Vec::with_capacity(1 << 16);
            loop {
                if v.len() == v.capacity() { v.reserve(v.len().max(1 << 16)); }
                let before = d.total_in() as usize;
                match d.decompress_vec(&b[s + before..], &mut v, flate2::FlushDecompress::None) {
                    Ok(flate2::Status::StreamEnd) => break,
                    Ok(_) if d.total_in() as usize == before && v.len() < v.capacity() => break,
                    Ok(_) => {}
                    Err(_) => break,
                }
                if v.len() > 256 << 20 { break; }
            }
            used = d.total_in() as usize;
            Some(v)
        } else if meth == 0 {
            b.get(s..s + cs).map(|x| x.to_vec())
        } else if meth == 8 {
            let mut v = Vec::new();
            b.get(s..s + cs).and_then(|x| flate2::read::DeflateDecoder::new(x).read_to_end(&mut v).ok()).map(|_| v)
        } else {
            None
        };
        if let Some(d) = data {
            if !name.ends_with('/') { out.insert(name, d); }
        }
        i = if s + used > i { s + used } else { i + 4 };
    }
    out
}

/// هل هذي ملفات مشروع Animate؟ يرجع البادئة (المجلد) الي بيها DOMDocument.xml.
pub fn find_root(files: &HashMap<String, Vec<u8>>) -> Option<String> {
    files.keys().filter(|k| k.ends_with("DOMDocument.xml")).min_by_key(|k| k.len()).map(|k| k.trim_end_matches("DOMDocument.xml").to_string())
}

// ---------------------------------------------------------------- البيانات

#[derive(Clone, Copy, PartialEq)]
enum LoopMode { Loop, Once, Single, RevLoop, RevOnce }

#[derive(Clone)]
struct Inst {
    sym: String,
    m: Affine,
    tp: (f32, f32),
    first: u32,
    lp: LoopMode,
    graphic: bool,
    alpha: f32,
    /// فلاتر النسخة (ضبابية، ظل، توهج، تعديل ألوان) كمؤثرات طبقات ريشة
    fx: Vec<crate::model::LayerFx>,
}

#[derive(Clone)]
enum El { Shape(usize), Inst(Inst) }

struct Fr { index: u32, dur: u32, tween: bool, ease: f32, rot_mode: u8, rot_times: f32, els: Vec<El>,
    /// تحويل الأشكال (Shape tween): الأشكال الوسيطة لكل إطار بعد المفتاح (الإطار index+1+k)
    shape_tween: bool, morph: Vec<Vec<usize>> }

/// 0 عادي، 1 دليل، 2 مجلد، 3 قناع، 4 كاميرا
struct Ly { name: String, kind: u8, parent: Option<usize>, visible: bool, frames: Vec<Fr> }

struct Tl { layers: Vec<Ly>, len: u32 }

struct Piece { pts: Vec<(f32, f32)>, f0: u32, f1: u32, s: u32 }

/// شكل جاهز: (نقاط، لون الخط، عرضه، التعبئة، مغلق، تدرج)
type Geo = Vec<(Vec<(f32, f32)>, u32, f32, Option<u32>, bool, Option<Gradient>)>;

struct Lib {
    syms: HashMap<String, Tl>,
    shapes: Vec<Geo>,
    notes: Vec<String>,
    unsupported: HashMap<&'static str, usize>,
}

// ---------------------------------------------------------------- تحليل XML

fn attr<'a>(n: &Node<'a, '_>, k: &str) -> Option<&'a str> { n.attribute(k) }
fn fattr(n: &Node, k: &str, d: f32) -> f32 { n.attribute(k).and_then(|v| v.trim().parse().ok()).unwrap_or(d) }
fn kids<'a, 'i>(n: Node<'a, 'i>, tag: &'a str) -> impl Iterator<Item = Node<'a, 'i>> { n.children().filter(move |c| c.has_tag_name(tag)) }
fn kid<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> { n.children().find(|c| c.has_tag_name(tag)) }

fn matrix_of(n: Node) -> Affine {
    match kid(n, "matrix").and_then(|m| kid(m, "Matrix")) {
        Some(m) => Affine { a: fattr(&m, "a", 1.0), b: fattr(&m, "b", 0.0), c: fattr(&m, "c", 0.0), d: fattr(&m, "d", 1.0), tx: fattr(&m, "tx", 0.0), ty: fattr(&m, "ty", 0.0) },
        None => Affine::IDENTITY,
    }
}

fn color_of(n: &Node, ck: &str, ak: &str) -> u32 {
    let c = attr(n, ck).unwrap_or("#000000").trim_start_matches('#');
    let v = u32::from_str_radix(&c[..c.len().min(6)], 16).unwrap_or(0);
    let a = fattr(n, ak, 1.0);
    ((((a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24) | v) & 0xFFFF_FFFF
}

/// رقم حافة: عشري أو ‎#hex.hex‎ (وحدات twip = 1/20 بكسل).
fn num(s: &str) -> f32 {
    if let Some(h) = s.strip_prefix('#') {
        let (ip, fp) = h.split_once('.').unwrap_or((h, ""));
        // عدد صحيح بإشارة: ستة أو ثمانية أرقام = متمم ثنائي بعرضها (‎#FFFFC4‎ = ‎-60‎)
        let ip = &ip[ip.len().saturating_sub(8)..];
        let raw = u64::from_str_radix(if ip.is_empty() { "0" } else { ip }, 16).unwrap_or(0) as i64;
        let bits = (ip.len() * 4) as u32;
        let v = if ip.len() >= 6 && raw >> (bits - 1) & 1 == 1 { (raw - (1i64 << bits)) as f32 } else { raw as f32 };
        let f = if fp.is_empty() { 0.0 } else { u32::from_str_radix(&fp[..fp.len().min(2)], 16).unwrap_or(0) as f32 / 256.0 };
        (v + f) / 20.0
    } else {
        s.parse::<f32>().unwrap_or(0.0) / 20.0
    }
}

/// يحلل نص الحواف إلى قطع (كل قطعة تبدأ بـ ! وتمشي بخطوط ومنحنيات تربيعية).
fn parse_edges(s: &str) -> Vec<Vec<(f32, f32)>> {
    let mut out: Vec<Vec<(f32, f32)>> = vec![];
    let b = s.as_bytes();
    let mut i = 0;
    let mut cmd = b'!';
    let mut nums: Vec<f32> = vec![];
    let mut cur: Vec<(f32, f32)> = vec![];
    let need = |c: u8| match c { b'!' | b'|' | b'/' => 2, b'[' | b']' => 4, _ => 0 };
    let flush_cmd = |cmd: u8, nums: &mut Vec<f32>, cur: &mut Vec<(f32, f32)>, out: &mut Vec<Vec<(f32, f32)>>| {
        match cmd {
            b'!' if nums.len() >= 2 => {
                if cur.len() >= 2 { out.push(std::mem::take(cur)); } else { cur.clear(); }
                cur.push((nums[0], nums[1]));
            }
            b'|' | b'/' if nums.len() >= 2 => { if !cur.is_empty() { cur.push((nums[0], nums[1])); } }
            b'[' | b']' if nums.len() >= 4 => {
                if let Some(&p0) = cur.last() {
                    let (c, p2) = ((nums[0], nums[1]), (nums[2], nums[3]));
                    let len = (c.0 - p0.0).hypot(c.1 - p0.1) + (p2.0 - c.0).hypot(p2.1 - c.1);
                    let n = ((len / 4.0) as usize).clamp(2, 24);
                    for k in 1..=n {
                        let t = k as f32 / n as f32;
                        let u = 1.0 - t;
                        cur.push((u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p2.0, u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p2.1));
                    }
                }
            }
            _ => {}
        }
        nums.clear();
    };
    while i < b.len() {
        let c = b[i];
        match c {
            b'!' | b'|' | b'/' | b'[' | b']' => {
                cmd = c;
                nums.clear();
                i += 1;
            }
            b'S' => {
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() { i += 1; }
            }
            b' ' | b'\n' | b'\r' | b'\t' => i += 1,
            _ => {
                let st = i;
                while i < b.len() && !matches!(b[i], b' ' | b'\n' | b'\r' | b'\t' | b'!' | b'|' | b'/' | b'[' | b']' | b'S') { i += 1; }
                nums.push(num(&s[st..i]));
                if nums.len() == need(cmd) {
                    flush_cmd(cmd, &mut nums, &mut cur, &mut out);
                    // نفس الأمر يتكرر بدون رمز جديد
                    if cmd == b'!' { cmd = b'|'; }
                }
            }
        }
    }
    if cur.len() >= 2 { out.push(cur); }
    out
}

fn area(p: &[(f32, f32)]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (x0, y0) = p[i];
        let (x1, y1) = p[(i + 1) % p.len()];
        a += x0 * y1 - x1 * y0;
    }
    a * 0.5
}

fn inside(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let mut c = false;
    let n = poly.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi + 1e-12) + xi { c = !c; }
        j = i;
    }
    c
}

fn kq(p: (f32, f32)) -> (i64, i64) { ((p.0 * 40.0).round() as i64, (p.1 * 40.0).round() as i64) }

/// يربط القطع الموجهة بحلقات مغلقة.
fn chain(pieces: Vec<Vec<(f32, f32)>>) -> Vec<Vec<(f32, f32)>> {
    let mut by_start: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, p) in pieces.iter().enumerate() { by_start.entry(kq(p[0])).or_default().push(i); }
    let mut used = vec![false; pieces.len()];
    let mut loops = vec![];
    for s in 0..pieces.len() {
        if used[s] { continue; }
        used[s] = true;
        let start = kq(pieces[s][0]);
        let mut pts = pieces[s].clone();
        let mut guard = 0;
        loop {
            let end = kq(*pts.last().unwrap());
            if end == start { break; }
            guard += 1;
            if guard > 100_000 { break; }
            let next = by_start.get(&end).and_then(|v| v.iter().copied().find(|&j| !used[j]));
            match next {
                Some(j) => { used[j] = true; pts.extend_from_slice(&pieces[j][1..]); }
                None => break,
            }
        }
        if pts.len() >= 3 {
            if kq(pts[0]) == kq(*pts.last().unwrap()) { pts.pop(); }
            loops.push(pts);
        }
    }
    loops
}

/// يدمج الثقوب بحلقتها الخارجية بجسر (حتى يصير مضلع واحد يحترم الثقب).
pub(crate) fn with_holes(loops: Vec<Vec<(f32, f32)>>) -> Vec<Vec<(f32, f32)>> {
    if loops.len() <= 1 { return loops; }
    let areas: Vec<f32> = loops.iter().map(|l| area(l)).collect();
    let big = (0..loops.len()).max_by(|&a, &b| areas[a].abs().partial_cmp(&areas[b].abs()).unwrap()).unwrap();
    let sign = areas[big].signum();
    let mut outers: Vec<Vec<(f32, f32)>> = vec![];
    let mut oa: Vec<f32> = vec![];
    let mut holes = vec![];
    for (l, a) in loops.into_iter().zip(areas) {
        if a.signum() == sign || a.abs() < 1e-6 { oa.push(a.abs()); outers.push(l); } else { holes.push(l); }
    }
    for h in holes {
        let probe = h[0];
        let host = (0..outers.len()).filter(|&o| inside(probe, &outers[o])).min_by(|&a, &b| oa[a].partial_cmp(&oa[b]).unwrap());
        match host {
            Some(o) => {
                let out = &mut outers[o];
                let (mut bi, mut hi, mut bd) = (0, 0, f32::MAX);
                for (i, p) in out.iter().enumerate() {
                    for (j, q) in h.iter().enumerate().step_by((h.len() / 64).max(1)) {
                        let d = (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2);
                        if d < bd { bd = d; bi = i; hi = j; }
                    }
                }
                let mut ins: Vec<(f32, f32)> = (0..=h.len()).map(|k| h[(hi + k) % h.len()]).collect();
                ins.push(out[bi]);
                out.splice(bi + 1..bi + 1, ins);
            }
            None => { oa.push(area(&h).abs()); outers.push(h); }
        }
    }
    outers
}

#[derive(Clone)]
struct FillStyle { color: u32, grad: Option<Gradient> }

fn fill_style(n: Node, lib: &mut Lib) -> FillStyle {
    for c in n.children().filter(|c| c.is_element()) {
        match c.tag_name().name() {
            "SolidColor" => return FillStyle { color: color_of(&c, "color", "alpha"), grad: None },
            "LinearGradient" | "RadialGradient" => {
                let es: Vec<Node> = kids(c, "GradientEntry").collect();
                let stops: Vec<(f32, u32)> = es.iter().map(|e| (fattr(e, "ratio", 0.0), color_of(e, "color", "alpha"))).collect();
                let m = matrix_of(c);
                let angle = m.b.atan2(m.a).to_degrees();
                if es.len() > 8 { *lib.unsupported.entry("تدرج بأكثر من 8 ألوان (أخذنا عينات منها)").or_default() += 1; }
                let (c1, g) = Gradient::from_stops(c.tag_name().name() == "RadialGradient", angle, &stops);
                return FillStyle { color: c1, grad: Some(g) };
            }
            "BitmapFill" => {
                *lib.unsupported.entry("تعبئة بصورة (صارت رمادي)").or_default() += 1;
                return FillStyle { color: 0xFF888888, grad: None };
            }
            _ => {}
        }
    }
    FillStyle { color: 0xFF000000, grad: None }
}

fn parse_shape(n: Node, lib: &mut Lib) -> usize {
    let m = matrix_of(n);
    let mut fills: HashMap<u32, FillStyle> = HashMap::new();
    let mut strokes: HashMap<u32, (u32, f32)> = HashMap::new();
    if let Some(fs) = kid(n, "fills") {
        for f in kids(fs, "FillStyle") {
            let st = fill_style(f, lib);
            fills.insert(fattr(&f, "index", 0.0) as u32, st);
        }
    }
    if let Some(ss) = kid(n, "strokes") {
        for s in kids(ss, "StrokeStyle") {
            let idx = fattr(&s, "index", 0.0) as u32;
            if let Some(st) = s.children().find(|c| c.is_element()) {
                let w = fattr(&st, "weight", 1.0);
                let col = kid(st, "fill").map(|f| fill_style(f, lib).color).unwrap_or(0xFF000000);
                if st.tag_name().name() != "SolidStroke" { *lib.unsupported.entry("خطوط منقطة/خشنة (صارت خط عادي)").or_default() += 1; }
                strokes.insert(idx, (col, w.max(0.4)));
            }
        }
    }
    let mut pieces: Vec<Piece> = vec![];
    if let Some(es) = kid(n, "edges") {
        for e in kids(es, "Edge") {
            let Some(s) = attr(&e, "edges") else { continue };
            let (f0, f1, st) = (fattr(&e, "fillStyle0", 0.0) as u32, fattr(&e, "fillStyle1", 0.0) as u32, fattr(&e, "strokeStyle", 0.0) as u32);
            for p in parse_edges(s) {
                let pts: Vec<(f32, f32)> = p.iter().map(|&(x, y)| m.apply(x, y)).collect();
                pieces.push(Piece { pts, f0, f1, s: st });
            }
        }
    }
    let mut geo: Geo = vec![];
    let mut fidx: Vec<u32> = fills.keys().copied().collect();
    fidx.sort();
    for f in fidx {
        let mut ps = vec![];
        for p in &pieces {
            if p.f0 == f && p.f1 == f { continue; }
            if p.f1 == f { ps.push(p.pts.clone()); }
            if p.f0 == f { let mut r = p.pts.clone(); r.reverse(); ps.push(r); }
        }
        if ps.is_empty() { continue; }
        let st = &fills[&f];
        for poly in with_holes(chain(ps)) {
            geo.push((poly, st.color, 0.0, Some(st.color), true, st.grad));
        }
    }
    let mut sidx: Vec<u32> = strokes.keys().copied().collect();
    sidx.sort();
    for s in sidx {
        let (col, w) = strokes[&s];
        // نربط القطع المتتالية بخط واحد حتى الزوايا تطلع نظيفة
        let mut runs: Vec<Vec<(f32, f32)>> = vec![];
        for p in pieces.iter().filter(|p| p.s == s) {
            match runs.last_mut() {
                Some(r) if kq(*r.last().unwrap()) == kq(p.pts[0]) => r.extend_from_slice(&p.pts[1..]),
                _ => runs.push(p.pts.clone()),
            }
        }
        for r in runs {
            let closed = r.len() > 2 && kq(r[0]) == kq(*r.last().unwrap());
            geo.push((r, col, w, None, closed, None));
        }
    }
    lib.shapes.push(geo);
    lib.shapes.len() - 1
}

/// فلاتر Animate → مؤثرات ريشة. الألوان بصيغة #RRGGBB مع alpha منفصل.
fn filters_of(fl: Node, lib: &mut Lib) -> Vec<LayerFx> {
    let mut out = vec![];
    for f in fl.children().filter(|c| c.is_element()) {
        if f.attribute("enabled") == Some("false") { continue; }
        let blur = (fattr(&f, "blurX", 4.0) + fattr(&f, "blurY", 4.0)) * 0.5;
        let col = color_of(&f, "color", "alpha");
        let strength = fattr(&f, "strength", 1.0);
        match f.tag_name().name() {
            "BlurFilter" => out.push(LayerFx::Blur { radius: blur * 0.5 }),
            "DropShadowFilter" => {
                let (d, a) = (fattr(&f, "distance", 4.0), fattr(&f, "angle", 45.0).to_radians());
                if f.attribute("inner") == Some("true") || f.attribute("knockout") == Some("true") { *lib.unsupported.entry("ظل داخلي/مقطوع — صار ظل عادي").or_default() += 1; }
                out.push(LayerFx::Shadow { dx: d * a.cos(), dy: d * a.sin(), blur: blur * 0.5, color: col });
            }
            "GlowFilter" | "GradientGlowFilter" => {
                if f.attribute("inner") == Some("true") { *lib.unsupported.entry("توهج داخلي — صار توهج خارجي").or_default() += 1; }
                out.push(LayerFx::Glow { radius: blur * 0.5, color: col, strength: strength.clamp(0.1, 4.0) });
            }
            "AdjustColorFilter" => out.push(LayerFx::Adjust {
                brightness: fattr(&f, "brightness", 0.0) / 100.0, contrast: fattr(&f, "contrast", 0.0) / 100.0,
                saturation: fattr(&f, "saturation", 0.0) / 100.0, hue: fattr(&f, "hue", 0.0) }),
            "BevelFilter" | "GradientBevelFilter" => { *lib.unsupported.entry("فلتر الحواف المجسمة (Bevel)").or_default() += 1; continue; }
            _ => continue,
        }
        *lib.unsupported.entry("__filters").or_default() += 1;
    }
    out
}

/// نص Animate → أشكال مملوءة بخط Cairo (التشكيل العربي، المحاذاة، لف الأسطر، لون وحجم كل قطعة).
fn parse_text(n: Node, lib: &mut Lib) -> usize {
    use crate::text::{layout, Align, Run};
    let m = matrix_of(n);
    let mut runs = vec![];
    let mut align = Align::Left;
    let mut spacing = 0.0;
    if let Some(trs) = kid(n, "textRuns") {
        for r in kids(trs, "DOMTextRun") {
            let text = kid(r, "characters").and_then(|c| c.text()).unwrap_or("").replace("\r", "\n");
            let at = kid(r, "textAttrs").and_then(|t| kid(t, "DOMTextAttrs"));
            let size = at.map(|a| fattr(&a, "size", 12.0)).unwrap_or(12.0);
            let color = at.map(|a| color_of(&a, "fillColor", "alpha")).unwrap_or(0xFF000000);
            if let Some(a) = at {
                if runs.is_empty() {
                    align = match attr(&a, "alignment") { Some("center") => Align::Center, Some("right") => Align::Right, _ => Align::Left };
                    spacing = fattr(&a, "lineSpacing", 2.0);
                }
            }
            runs.push(Run { text, size, color });
        }
    }
    let (left, width) = (fattr(&n, "left", 0.0), fattr(&n, "width", 0.0));
    let mut geo: Geo = vec![];
    for (contours, col) in layout(&runs, left + 2.0, 2.0, (width - 4.0).max(0.0), align, spacing, None) {
        for poly in with_holes(contours) {
            let pts: Vec<(f32, f32)> = poly.iter().map(|&(x, y)| m.apply(x, y)).collect();
            geo.push((pts, col, 0.0, Some(col), true, None));
        }
    }
    if !geo.is_empty() { *lib.unsupported.entry("__texts").or_default() += 1; }
    lib.shapes.push(geo);
    lib.shapes.len() - 1
}

fn parse_elements(n: Node, lib: &mut Lib, out: &mut Vec<El>) {
    for c in n.children().filter(|c| c.is_element()) {
        match c.tag_name().name() {
            "DOMShape" => { let i = parse_shape(c, lib); out.push(El::Shape(i)); }
            "DOMGroup" => { if let Some(m) = kid(c, "members") { parse_elements(m, lib, out); } }
            "DOMSymbolInstance" => {
                let sym = attr(&c, "libraryItemName").unwrap_or("").to_string();
                if attr(&c, "isVisible") == Some("false") { continue; }
                let tp = kid(c, "transformationPoint").and_then(|t| kid(t, "Point")).map(|p| (fattr(&p, "x", 0.0), fattr(&p, "y", 0.0))).unwrap_or((0.0, 0.0));
                let lp = match attr(&c, "loop").unwrap_or("loop") {
                    "play once" => LoopMode::Once,
                    "single frame" => LoopMode::Single,
                    "loop reverse" => LoopMode::RevLoop,
                    "play once reverse" => LoopMode::RevOnce,
                    _ => LoopMode::Loop,
                };
                let st = attr(&c, "symbolType").unwrap_or("movie clip");
                let mut alpha = 1.0;
                let mut fx = vec![];
                if let Some(col) = kid(c, "color").and_then(|x| kid(x, "Color")) {
                    alpha = fattr(&col, "alphaMultiplier", 1.0) + fattr(&col, "alphaOffset", 0.0) / 255.0;
                    if col.attribute("brightness").is_some() {
                        fx.push(LayerFx::Adjust { brightness: fattr(&col, "brightness", 0.0).clamp(-1.0, 1.0), contrast: 0.0, saturation: 0.0, hue: 0.0 });
                    }
                    if col.attribute("tintMultiplier").is_some() || col.attribute("redMultiplier").is_some() {
                        *lib.unsupported.entry("تلوين نسخ الرموز (Tint) — بقى اللون الأصلي").or_default() += 1;
                    }
                }
                if let Some(fl) = kid(c, "filters") { fx.extend(filters_of(fl, lib)); }
                out.push(El::Inst(Inst { sym, m: matrix_of(c), tp, first: fattr(&c, "firstFrame", 0.0) as u32, lp, graphic: st == "graphic", alpha, fx }));
            }
            "DOMBitmapInstance" => { *lib.unsupported.entry("صور نقطية داخل المشهد").or_default() += 1; }
            "DOMStaticText" | "DOMDynamicText" | "DOMInputText" => {
                let i = parse_text(c, lib);
                if !lib.shapes[i].is_empty() { out.push(El::Shape(i)); }
            }
            _ => {}
        }
    }
}

fn parse_timeline(t: Node, lib: &mut Lib) -> Tl {
    let mut layers = vec![];
    let mut len = 1;
    if let Some(ls) = kid(t, "layers") {
        for l in kids(ls, "DOMLayer") {
            let kind = match attr(&l, "layerType").unwrap_or("normal") {
                "guide" => 1,
                "folder" => 2,
                "mask" => 3,
                "camera" => 4,
                _ => 0,
            };
            let mut frames = vec![];
            if let Some(fs) = kid(l, "frames") {
                for f in kids(fs, "DOMFrame") {
                    let index = fattr(&f, "index", 0.0) as u32;
                    let dur = (fattr(&f, "duration", 1.0) as u32).max(1);
                    len = len.max(index + dur);
                    let mut els = vec![];
                    if kind != 1 && kind != 2 && kind != 4 {
                        if let Some(e) = kid(f, "elements") { parse_elements(e, lib, &mut els); }
                    }
                    let tw = attr(&f, "tweenType");
                    if tw == Some("motion object") || kid(f, "motionObjectXML").is_some() { *lib.unsupported.entry("Motion tween الحديث").or_default() += 1; }
                    let rot_mode = match attr(&f, "motionTweenRotate").unwrap_or("auto") { "none" => 0, "clockwise" => 2, "counter-clockwise" => 3, _ => 1 };
                    frames.push(Fr { index, dur, tween: tw == Some("motion"), ease: fattr(&f, "acceleration", 0.0) / 100.0, rot_mode, rot_times: fattr(&f, "motionTweenRotateTimes", 0.0), els, shape_tween: tw == Some("shape"), morph: vec![] });
                }
            }
            frames.sort_by_key(|f| f.index);
            // تحويل الأشكال: نحسب كل الأشكال الوسيطة بين المفتاح والمفتاح الجاي
            for i in 0..frames.len().saturating_sub(1) {
                let (a, b) = (&frames[i], &frames[i + 1]);
                if !a.shape_tween || b.index != a.index + a.dur || a.dur < 2 { continue; }
                let ga: Geo = a.els.iter().filter_map(|e| if let El::Shape(s) = e { Some(lib.shapes[*s].clone()) } else { None }).flatten().collect();
                let gb: Geo = b.els.iter().filter_map(|e| if let El::Shape(s) = e { Some(lib.shapes[*s].clone()) } else { None }).flatten().collect();
                if ga.is_empty() || gb.is_empty() { continue; }
                let mut morph = vec![];
                for k in 1..a.dur {
                    let t = ease(k as f32 / a.dur as f32, a.ease);
                    lib.shapes.push(morph_geo(&ga, &gb, t));
                    morph.push(vec![lib.shapes.len() - 1]);
                }
                frames[i].morph = morph;
                *lib.unsupported.entry("__shape_tweens").or_default() += 1;
            }
            layers.push(Ly {
                name: attr(&l, "name").unwrap_or("طبقة").to_string(),
                kind,
                parent: attr(&l, "parentLayerIndex").and_then(|v| v.parse().ok()),
                visible: attr(&l, "visible") != Some("false"),
                frames,
            });
        }
    }
    Tl { layers, len }
}

// ---------------------------------------------------------------- التحريك

fn decompose(m: &Affine) -> (f32, f32, f32, f32) {
    let sx = (m.a * m.a + m.b * m.b).sqrt();
    let sy = (m.c * m.c + m.d * m.d).sqrt() * if m.det() < 0.0 { -1.0 } else { 1.0 };
    let r1 = m.b.atan2(m.a);
    let r2 = if m.det() < 0.0 { (m.c).atan2(-m.d) } else { (-m.c).atan2(m.d) };
    (sx, sy, r1, r2)
}

fn compose(sx: f32, sy: f32, r1: f32, r2: f32) -> Affine {
    let flip = if sy < 0.0 { -1.0 } else { 1.0 };
    let say = sy.abs();
    Affine { a: r1.cos() * sx, b: r1.sin() * sx, c: -r2.sin() * say * flip, d: r2.cos() * say * flip, tx: 0.0, ty: 0.0 }
}

fn ease(t: f32, e: f32) -> f32 {
    if e > 0.0 { t * (1.0 - e) + (1.0 - (1.0 - t) * (1.0 - t)) * e } else if e < 0.0 { t * (1.0 + e) - t * t * e } else { t }
}

/// نقاط على مسافات متساوية على طول الخط (مغلق أو مفتوح).
fn resample(p: &[(f32, f32)], n: usize, closed: bool) -> Vec<(f32, f32)> {
    if p.is_empty() { return vec![(0.0, 0.0); n]; }
    let mut pts = p.to_vec();
    if closed && pts.len() > 1 && pts[0] != *pts.last().unwrap() { pts.push(pts[0]); }
    let mut acc = vec![0.0f32];
    for w in pts.windows(2) { let l = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt(); acc.push(acc.last().unwrap() + l); }
    let total = *acc.last().unwrap();
    if total <= 1e-6 { return vec![pts[0]; n]; }
    let steps = if closed { n } else { n.max(2) - 1 };
    let mut out = Vec::with_capacity(n);
    let mut j = 0;
    for i in 0..n {
        let d = total * i as f32 / steps as f32;
        while j + 1 < acc.len() - 1 && acc[j + 1] < d { j += 1; }
        let seg = (acc[j + 1] - acc[j]).max(1e-6);
        let t = ((d - acc[j]) / seg).clamp(0.0, 1.0);
        out.push((pts[j].0 + (pts[j + 1].0 - pts[j].0) * t, pts[j].1 + (pts[j + 1].1 - pts[j].1) * t));
    }
    out
}

fn lerp_col(a: u32, b: u32, t: f32) -> u32 {
    let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as f32;
    let mut out = 0u32;
    for s in [24, 16, 8, 0] { out |= ((ch(a, s) + (ch(b, s) - ch(a, s)) * t).round().clamp(0.0, 255.0) as u32) << s; }
    out
}
fn fade(c: u32, k: f32) -> u32 { (c & 0x00FF_FFFF) | ((((c >> 24) as f32 * k).round() as u32) << 24) }

/// شكل وسيط بين شكلين (Shape tween): كل خط يقابل الخط بنفس الترتيب، ونقاطه تنعاد بالتساوي
/// والمغلق يندار حتى يبدي من أقرب نقطة، والخطوط الزايدة تختفي/تظهر تدريجياً.
fn morph_geo(a: &Geo, b: &Geo, t: f32) -> Geo {
    let mut out: Geo = vec![];
    let n = a.len().max(b.len());
    for i in 0..n {
        match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => {
                let closed = x.4 && y.4;
                let m = x.0.len().max(y.0.len()).clamp(8, 400);
                let pa = resample(&x.0, m, closed);
                let mut pb = resample(&y.0, m, closed);
                if closed {
                    // أحسن بداية واتجاه للمطابقة
                    let cost = |q: &[(f32, f32)], off: usize| -> f32 { (0..m).step_by((m / 48).max(1)).map(|k| { let r = q[(k + off) % m]; (pa[k].0 - r.0).powi(2) + (pa[k].1 - r.1).powi(2) }).sum() };
                    let mut rev = pb.clone(); rev.reverse();
                    let mut best = (f32::MAX, 0usize, false);
                    for off in 0..m { for (q, r) in [(&pb, false), (&rev, true)] { let c = cost(q, off); if c < best.0 { best = (c, off, r); } } }
                    let src = if best.2 { rev } else { pb.clone() };
                    pb = (0..m).map(|k| src[(k + best.1) % m]).collect();
                }
                let pts = pa.iter().zip(&pb).map(|(p, q)| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)).collect();
                let fill = match (x.3, y.3) { (Some(f), Some(g)) => Some(lerp_col(f, g, t)), (Some(f), None) => Some(fade(f, 1.0 - t)), (None, Some(g)) => Some(fade(g, t)), _ => None };
                let grad = if t < 0.5 { x.5 } else { y.5 };
                out.push((pts, lerp_col(x.1, y.1, t), x.2 + (y.2 - x.2) * t, fill, closed, grad));
            }
            (Some(x), None) => { let mut e = x.clone(); e.1 = fade(e.1, 1.0 - t); e.3 = e.3.map(|f| fade(f, 1.0 - t)); out.push(e); }
            (None, Some(y)) => { let mut e = y.clone(); e.1 = fade(e.1, t); e.3 = e.3.map(|f| fade(f, t)); out.push(e); }
            _ => {}
        }
    }
    out
}

fn wrap(a: f32) -> f32 {
    let mut a = a;
    while a > std::f32::consts::PI { a -= std::f32::consts::TAU; }
    while a < -std::f32::consts::PI { a += std::f32::consts::TAU; }
    a
}

fn tween_matrix(a: &Inst, b: &Inst, t: f32, fr: &Fr) -> (Affine, f32) {
    let te = ease(t, fr.ease);
    let (sx0, sy0, r10, r20) = decompose(&a.m);
    let (sx1, sy1, r11, r21) = decompose(&b.m);
    let mut d1 = wrap(r11 - r10);
    let mut d2 = wrap(r21 - r20);
    let turns = fr.rot_times * std::f32::consts::TAU;
    match fr.rot_mode {
        2 => { if d1 < 0.0 { d1 += std::f32::consts::TAU; } if d2 < 0.0 { d2 += std::f32::consts::TAU; } d1 += turns; d2 += turns; }
        3 => { if d1 > 0.0 { d1 -= std::f32::consts::TAU; } if d2 > 0.0 { d2 -= std::f32::consts::TAU; } d1 -= turns; d2 -= turns; }
        _ => {}
    }
    let lerp = |x: f32, y: f32| x + (y - x) * te;
    let mut m = compose(lerp(sx0, sx1), lerp(sy0, sy1), r10 + d1 * te, r20 + d2 * te);
    // نقطة التحويل تمشي بخط مستقيم بالمشهد
    let pa = a.m.apply(a.tp.0, a.tp.1);
    let pb = b.m.apply(b.tp.0, b.tp.1);
    let p = (lerp(pa.0, pb.0), lerp(pa.1, pb.1));
    let tp = (lerp(a.tp.0, b.tp.0), lerp(a.tp.1, b.tp.1));
    let q = m.apply(tp.0, tp.1);
    m.tx = p.0 - q.0;
    m.ty = p.1 - q.1;
    (m, lerp(a.alpha, b.alpha))
}

/// SVD لمصفوفة 2×2: M = R(α)·S(sx,sy)·R(β)
fn svd(m: &Affine) -> (f32, f32, f32, f32) {
    let e = (m.a + m.d) * 0.5;
    let f = (m.a - m.d) * 0.5;
    let g = (m.b + m.c) * 0.5;
    let h = (m.b - m.c) * 0.5;
    let q = (e * e + h * h).sqrt();
    let r = (f * f + g * g).sqrt();
    let a1 = g.atan2(f);
    let a2 = h.atan2(e);
    let beta = (a2 - a1) * 0.5;
    let alpha = (a2 + a1) * 0.5;
    (alpha, q + r, q - r, beta)
}

struct NodeX {
    parent: Option<usize>,
    fx: Vec<LayerFx>,
    name: String,
    mats: Vec<Option<Affine>>,
    alpha: Vec<f32>,
    first: Option<u32>,
}

struct LeafX {
    node: Option<usize>,
    name: String,
    group: String,
    z: Vec<(u32, u32)>,
    content: Vec<Option<Vec<usize>>>,
    alpha: Vec<f32>,
    visible: bool,
    mask: bool,
    clip: Option<usize>,
}

struct Eval<'a> {
    lib: &'a Lib,
    frames: u32,
    nodes: Vec<NodeX>,
    node_key: HashMap<(usize, usize, usize, String), usize>,
    leaves: Vec<LeafX>,
    leaf_key: HashMap<(usize, usize, usize), usize>,
    mask_leaf: HashMap<(usize, usize), usize>,
    visits: usize,
}

const ROOT: usize = usize::MAX;

fn find_frame(ly: &Ly, f: u32) -> Option<usize> {
    let k = ly.frames.partition_point(|x| x.index <= f);
    if k == 0 { return None; }
    let fr = &ly.frames[k - 1];
    if f < fr.index + fr.dur { Some(k - 1) } else { None }
}

impl<'a> Eval<'a> {
    #[allow(clippy::too_many_arguments)]
    fn timeline(&mut self, tl: &Tl, f: u32, node: usize, zp: &[(u32, u32)], path: &str, clip: Option<usize>, vis: bool, mask: bool, alpha: f32, g: u32, depth: u32) {
        if depth > 32 { return; }
        let n = tl.layers.len();
        // الأقنعة أول حتى نعرف طبقتها
        let mut order: Vec<usize> = (0..n).filter(|&i| tl.layers[i].kind == 3).collect();
        order.extend((0..n).filter(|&i| tl.layers[i].kind != 3));
        for li in order {
            let ly = &tl.layers[li];
            if matches!(ly.kind, 1 | 2 | 4) { continue; }
            let mut lvis = vis && ly.visible;
            let mut lclip = clip;
            let mut p = ly.parent;
            let mut guard = 0;
            while let Some(pi) = p {
                guard += 1;
                if guard > 64 || pi >= n { break; }
                let pl = &tl.layers[pi];
                if pl.kind == 2 && !pl.visible { lvis = false; }
                if pl.kind == 1 { lvis = false; }
                if pl.kind == 3 && ly.kind != 3 {
                    if let Some(&m) = self.mask_leaf.get(&(node, pi)) { lclip = Some(m); }
                }
                p = pl.parent;
            }
            let is_mask = mask || ly.kind == 3;
            let Some(fi) = find_frame(ly, f) else { continue };
            let fr = &ly.frames[fi];
            let next = ly.frames.get(fi + 1).filter(|nx| nx.index == fr.index + fr.dur);
            let zl = (n - 1 - li) as u32;
            let lpath = format!("{path}/{}", ly.name);
            let mut run: Vec<usize> = vec![];
            let mut run_pos = 0u32;
            let (mut slot, mut islot) = (0usize, 0usize);
            let before = self.leaves.len();
            let els = &fr.els;
            // إطار وسط تحويل الأشكال: الشكل المحسوب يحل محل أشكال المفتاح
            let morph = if f > fr.index { fr.morph.get((f - fr.index - 1) as usize) } else { None };
            let mut morph_done = false;
            for (ei, el) in els.iter().enumerate() {
                match el {
                    El::Shape(s) => {
                        if run.is_empty() { run_pos = ei as u32; }
                        match morph {
                            Some(m) => if !morph_done { run.extend_from_slice(m); morph_done = true; },
                            None => run.push(*s),
                        }
                    }
                    El::Inst(inst) => {
                        if !run.is_empty() {
                            let mut z = zp.to_vec();
                            z.push((zl, run_pos));
                            self.put_leaf(node, li, slot, std::mem::take(&mut run), z, &lpath, lclip, lvis, is_mask, alpha, g);
                            slot += 1;
                        }
                        let Some(sub) = self.lib.syms.get(&inst.sym) else { islot += 1; continue };
                        // الحركة الكلاسيكية: نفس الرمز بنفس الترتيب بالمفتاح الجاي
                        let (m, a) = match next {
                            Some(nx) if fr.tween => {
                                let other = nx.els.iter().filter_map(|e| if let El::Inst(i) = e { Some(i) } else { None }).nth(islot);
                                match other {
                                    Some(b) if b.sym == inst.sym => tween_matrix(inst, b, (f - fr.index) as f32 / fr.dur as f32, fr),
                                    _ => (inst.m, inst.alpha),
                                }
                            }
                            _ => (inst.m, inst.alpha),
                        };
                        let key = (node, li, islot, inst.sym.clone());
                        let ni = match self.node_key.get(&key) {
                            Some(&i) => i,
                            None => {
                                let short = inst.sym.rsplit('/').next().unwrap_or(&inst.sym).to_string();
                                self.nodes.push(NodeX { parent: if node == ROOT { None } else { Some(node) }, fx: inst.fx.clone(), name: short, mats: vec![None; self.frames as usize], alpha: vec![1.0; self.frames as usize], first: None });
                                self.node_key.insert(key, self.nodes.len() - 1);
                                self.nodes.len() - 1
                            }
                        };
                        self.visits += 1;
                        let nd = &mut self.nodes[ni];
                        if nd.mats[g as usize].is_none() {
                            nd.mats[g as usize] = Some(m);
                            nd.alpha[g as usize] = a;
                        }
                        if nd.first.is_none() { nd.first = Some(g); }
                        let first_seen = nd.first.unwrap_or(g);
                        let len = sub.len.max(1);
                        let rel = if inst.graphic { f - fr.index } else { g - first_seen };
                        let inner = match (inst.graphic, inst.lp) {
                            (false, _) => rel % len,
                            (true, LoopMode::Loop) => (inst.first + rel) % len,
                            (true, LoopMode::Once) => (inst.first + rel).min(len - 1),
                            (true, LoopMode::Single) => inst.first.min(len - 1),
                            (true, LoopMode::RevLoop) => (len - 1) - ((len - 1 - inst.first.min(len - 1) + rel) % len),
                            (true, LoopMode::RevOnce) => inst.first.min(len - 1).saturating_sub(rel),
                        };
                        let mut z = zp.to_vec();
                        z.push((zl, ei as u32));
                        let sub_path = format!("{lpath}/{}", self.nodes[ni].name);
                        if self.visits < 20_000_000 {
                            self.timeline(sub, inner, ni, &z, &sub_path, lclip, lvis, is_mask, alpha * a, g, depth + 1);
                        }
                        islot += 1;
                    }
                }
            }
            if !run.is_empty() {
                let mut z = zp.to_vec();
                z.push((zl, run_pos));
                self.put_leaf(node, li, slot, run, z, &lpath, lclip, lvis, is_mask, alpha, g);
            }
            if ly.kind == 3 && !self.mask_leaf.contains_key(&(node, li)) && self.leaves.len() > before {
                self.mask_leaf.insert((node, li), before);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn put_leaf(&mut self, node: usize, li: usize, slot: usize, run: Vec<usize>, z: Vec<(u32, u32)>, path: &str, clip: Option<usize>, vis: bool, mask: bool, alpha: f32, g: u32) {
        let key = (node, li, slot);
        let i = match self.leaf_key.get(&key) {
            Some(&i) => i,
            None => {
                let name = path.rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" / ");
                self.leaves.push(LeafX {
                    node: if node == ROOT { None } else { Some(node) },
                    name: if slot > 0 { format!("{name} ({})", slot + 1) } else { name },
                    group: path.trim_start_matches('/').rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default(),
                    z,
                    content: vec![None; self.frames as usize],
                    alpha: vec![1.0; self.frames as usize],
                    visible: vis,
                    mask,
                    clip,
                });
                self.leaf_key.insert(key, self.leaves.len() - 1);
                self.leaves.len() - 1
            }
        };
        let lf = &mut self.leaves[i];
        if lf.content[g as usize].is_none() {
            lf.content[g as usize] = Some(run);
            lf.alpha[g as usize] = alpha;
        }
    }
}

fn same(a: &Affine, b: &Affine) -> bool {
    (a.a - b.a).abs() < 1e-4 && (a.b - b.b).abs() < 1e-4 && (a.c - b.c).abs() < 1e-4 && (a.d - b.d).abs() < 1e-4 && (a.tx - b.tx).abs() < 1e-3 && (a.ty - b.ty).abs() < 1e-3
}

// ---------------------------------------------------------------- الاستيراد

pub fn import(title: &str, files: &HashMap<String, Vec<u8>>) -> Result<Imported, String> {
    let root = find_root(files).ok_or("ملف Animate بدون DOMDocument.xml")?;
    let text = String::from_utf8_lossy(&files[&format!("{root}DOMDocument.xml")]).to_string();
    let doc = roxmltree::Document::parse_with_options(&text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| format!("DOMDocument.xml تالف: {e}"))?;
    let d = doc.root_element();
    let (w, h) = (fattr(&d, "width", 550.0), fattr(&d, "height", 400.0));
    let fps = fattr(&d, "frameRate", 24.0).round().clamp(1.0, 120.0) as u32;
    let mut lib = Lib { syms: HashMap::new(), shapes: vec![], notes: vec![], unsupported: HashMap::new() };
    // الرموز: كل ملف بمكتبة LIBRARY، أو مدمجة بالمستند (الصيغ القديمة)
    let mut sym_files: Vec<&String> = files.keys().filter(|k| k.starts_with(&format!("{root}LIBRARY/")) && k.ends_with(".xml")).collect();
    sym_files.sort();
    for k in sym_files {
        let t = String::from_utf8_lossy(&files[k]).to_string();
        let Ok(sd) = roxmltree::Document::parse_with_options(&t, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }) else { lib.notes.push(format!("رمز تالف: {k}")); continue };
        let s = sd.root_element();
        if !s.has_tag_name("DOMSymbolItem") { continue; }
        let name = attr(&s, "name").unwrap_or("").to_string();
        if let Some(tl) = kid(s, "timeline").and_then(|t| kid(t, "DOMTimeline")) {
            let tl = parse_timeline(tl, &mut lib);
            lib.syms.insert(name, tl);
        }
    }
    let main_tl = kid(d, "timelines").and_then(|t| kid(t, "DOMTimeline")).ok_or("ما بيه خط زمني")?;
    let main = parse_timeline(main_tl, &mut lib);
    let frames = main.len.clamp(1, 6000);
    let mut ev = Eval { lib: &lib, frames, nodes: vec![], node_key: HashMap::new(), leaves: vec![], leaf_key: HashMap::new(), mask_leaf: HashMap::new(), visits: 0 };
    for g in 0..frames {
        ev.timeline(&main, g, ROOT, &[], "", None, true, false, 1.0, g, 0);
    }
    let Eval { nodes, leaves, .. } = ev;

    let mut im = Imported::new("Adobe Animate (XFL)", title, w.round() as u32, h.round() as u32, fps, frames);
    // ---------------- العقد → عظام (الثابتة تندمج بأبوها)
    // anchor: (عظمة، مصفوفة ثابتة من فضاء العظمة إلى فضاء العقدة، مصفوفة الراحة العالمية للعظمة)
    let mut anchor: Vec<(Option<Id>, Affine, Affine)> = Vec::with_capacity(nodes.len());
    let mut bone_count = 0;
    let mut moving = 0;
    for (ni, nd) in nodes.iter().enumerate() {
        let (pb, ppre, pw) = match nd.parent { Some(p) => anchor[p], None => (None, Affine::IDENTITY, Affine::IDENTITY) };
        let present: Vec<(usize, Affine)> = nd.mats.iter().enumerate().filter_map(|(g, m)| m.map(|m| (g, m))).collect();
        let Some(&(_, m0)) = present.first() else { anchor.push((pb, ppre, pw)); continue };
        let is_static = present.iter().all(|(_, m)| same(m, &m0));
        if is_static {
            anchor.push((pb, ppre.mul(&m0), pw));
            continue;
        }
        moving += 1;
        let (a_id, b_id) = (im.doc.alloc(), im.doc.alloc());
        let local0 = ppre.mul(&m0);
        let (al, sx, sy, be) = svd(&local0);
        let mut ba = Bone::new(a_id, &nd.name, pb, local0.tx, local0.ty, al, 20.0);
        ba.sx = if sx.abs() < 1e-4 { 1e-4 } else { sx };
        ba.sy = if sy.abs() < 1e-4 { 1e-4 } else { sy };
        ba.hidden = true;
        let mut bb = Bone::new(b_id, &format!("{}·ميلان", nd.name), Some(a_id), 0.0, 0.0, be, 10.0);
        bb.hidden = true;
        let wa = pw.mul(&Affine::trs(ba.x, ba.y, ba.rot, ba.sx, ba.sy));
        let wb = wa.mul(&Affine::trs(0.0, 0.0, be, 1.0, 1.0));
        im.doc.bones.push(ba);
        im.doc.bones.push(bb);
        bone_count += 2;
        // مسارات الحركة: مفتاح عند كل تغيير، ومفتاح ثبات قبله
        let mut vals: Vec<(usize, [f32; 6])> = vec![];
        let mut prev: Option<[f32; 6]> = None;
        for &(g, m) in &present {
            let l = ppre.mul(&m);
            let (mut a, sx, sy, mut b) = svd(&l);
            if let Some(p) = prev {
                while a - p[2] > std::f32::consts::PI { a -= std::f32::consts::TAU; }
                while a - p[2] < -std::f32::consts::PI { a += std::f32::consts::TAU; }
                while b - p[5] > std::f32::consts::PI { b -= std::f32::consts::TAU; }
                while b - p[5] < -std::f32::consts::PI { b += std::f32::consts::TAU; }
            }
            let v = [l.tx, l.ty, a, sx, sy, b];
            prev = Some(v);
            vals.push((g, v));
        }
        let chans = [(a_id, Channel::X, 0), (a_id, Channel::Y, 1), (a_id, Channel::Rot, 2), (a_id, Channel::Sx, 3), (a_id, Channel::Sy, 4), (b_id, Channel::Rot, 5)];
        for (bid, ch, k) in chans {
            let mut keys = vec![];
            for (i, (g, v)) in vals.iter().enumerate() {
                let differs = |j: usize| vals.get(j).map(|(_, w)| (w[k] - v[k]).abs() > 1e-4).unwrap_or(false);
                let gap = |j: usize| vals.get(j).map(|(gg, _)| (*gg as i64 - *g as i64).abs() > 1).unwrap_or(false);
                if i == 0 || i + 1 == vals.len() || differs(i + 1) || (i > 0 && differs(i - 1)) || gap(i + 1) || (i > 0 && gap(i - 1)) {
                    keys.push(key(*g as f32, v[k], Interp::Linear));
                }
            }
            if keys.len() > 1 && keys.iter().any(|kk| (kk.value - keys[0].value).abs() > 1e-4) {
                im.doc.tracks.push(Track { target: Target::Bone(bid), channel: ch, keys });
            }
        }
        anchor.push((Some(b_id), Affine::IDENTITY, wb));
        let _ = ni;
    }

    // ---------------- الأوراق → طبقات رسم بترتيب العمق
    let mut order: Vec<usize> = (0..leaves.len()).collect();
    order.sort_by(|&a, &b| leaves[a].z.cmp(&leaves[b].z));
    let mut layer_id: Vec<Id> = vec![0; leaves.len()];
    for &li in &order { layer_id[li] = im.doc.alloc(); }
    let mut strokes_n = 0usize;
    for &li in &order {
        let lf = &leaves[li];
        let (bone, pre, wrest) = match lf.node { Some(n) => anchor[n], None => (None, Affine::IDENTITY, Affine::IDENTITY) };
        let to_doc = wrest.mul(&pre);
        let mut layer = Layer::new_draw(layer_id[li], &lf.name);
        layer.cells.clear();
        layer.bone = bone;
        layer.visible = lf.visible && !lf.mask;
        if !lf.group.is_empty() { layer.group = Some(lf.group.clone()); }
        layer.clip = lf.clip.map(|c| layer_id[c]);
        // فلاتر كل الرموز الي فوق هذي القطعة
        let mut nd = lf.node;
        let mut guard = 0;
        while let Some(ni) = nd {
            guard += 1; if guard > 64 { break; }
            layer.effects.extend(nodes[ni].fx.iter().cloned());
            nd = nodes[ni].parent;
        }
        let mut last: Option<&Option<Vec<usize>>> = None;
        let mut cache: HashMap<Vec<usize>, Vec<Stroke>> = HashMap::new();
        for (g, c) in lf.content.iter().enumerate() {
            if last == Some(c) { continue; }
            last = Some(c);
            let strokes = match c {
                None => vec![],
                Some(run) => {
                    if let Some(s) = cache.get(run) {
                        s.iter().map(|s| { let mut s = s.clone(); s.id = im.doc.alloc(); s }).collect()
                    } else {
                        let mut v = vec![];
                        for &si in run {
                            for (pts, col, wd, fill, closed, grad) in &lib.shapes[si] {
                                let p: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| to_doc.apply(x, y)).collect();
                                let sc = (to_doc.det().abs()).sqrt().max(1e-3);
                                let mut s = stroke(im.doc.alloc(), &p, *col, wd * sc, *fill, *closed, 1.0);
                                s.gradient = *grad;
                                v.push(s);
                            }
                        }
                        cache.insert(run.clone(), v.clone());
                        v
                    }
                }
            };
            strokes_n += strokes.len();
            layer.cells.push(Cell { frame: g as u32, strokes });
        }
        if layer.cells.is_empty() { layer.cells.push(Cell { frame: 0, strokes: vec![] }); }
        // الشفافية
        let alphas: Vec<(usize, f32)> = lf.alpha.iter().copied().enumerate().filter(|(g, _)| lf.content[*g].is_some()).collect();
        if alphas.iter().any(|(_, a)| (*a - 1.0).abs() > 1e-3) {
            if alphas.iter().all(|(_, a)| (*a - alphas[0].1).abs() < 1e-3) {
                layer.opacity = alphas[0].1.clamp(0.0, 1.0);
            } else {
                let mut keys = vec![];
                let mut pv: Option<f32> = None;
                for (i, (g, a)) in alphas.iter().enumerate() {
                    let nx = alphas.get(i + 1).map(|x| x.1);
                    if pv.map(|p| (p - a).abs() > 1e-3).unwrap_or(true) || nx.map(|n| (n - a).abs() > 1e-3).unwrap_or(true) {
                        keys.push(key(*g as f32, a.clamp(0.0, 1.0), Interp::Linear));
                    }
                    pv = Some(*a);
                }
                im.doc.tracks.push(Track { target: Target::Layer(layer.id), channel: Channel::Opacity, keys });
            }
        }
        im.doc.layers.push(layer);
    }

    im.notes.push(format!("{} رمز، {} طبقة رسم، {} شكل، {} عقدة متحركة ({} عظمة)، {} إطار بـ{} إطار/ثانية",
        lib.syms.len(), im.doc.layers.len(), strokes_n, moving, bone_count, frames, fps));
    let masks = leaves.iter().filter(|l| l.mask).count();
    if masks > 0 { im.notes.push(format!("{masks} طبقة قناع اشتغلت كأقنعة")); }
    if let Some(n) = lib.unsupported.remove("__shape_tweens") { im.notes.push(format!("{n} تحويل أشكال (Shape tween) انحسب إطار بإطار")); }
    if let Some(n) = lib.unsupported.remove("__filters") { im.notes.push(format!("{n} فلتر (ضبابية/ظل/توهج/تلوين) صار مؤثر طبقة بريشة")); }
    if let Some(n) = lib.unsupported.remove("__texts") { im.notes.push(format!("{n} نص صار أشكال بخط Cairo (عربي وإنجليزي)")); }
    let mut un: Vec<(&&str, &usize)> = lib.unsupported.iter().collect();
    un.sort();
    for (k, v) in un { im.notes.push(format!("تقريب: {k} ×{v}")); }
    im.notes.extend(lib.notes.iter().cloned());
    Ok(im)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_parse_lines_and_curves() {
        let p = parse_edges("!0 0|200 0[200 200 0 200|0 0");
        assert_eq!(p.len(), 1);
        assert_eq!(p[0][0], (0.0, 0.0));
        assert_eq!(p[0][1], (10.0, 0.0));
        assert_eq!(*p[0].last().unwrap(), (0.0, 0.0));
        // أرقام سداسية: ‎#14‎ = 20 twip = بكسل واحد
        assert!((num("#14") - 1.0).abs() < 1e-6);
        assert!((num("#14.80") - 1.025).abs() < 1e-4);
        assert!((num("#FFFFFFEC") + 1.0).abs() < 1e-6);
        assert!((num("#FFFFC4") + 3.0).abs() < 1e-6);
    }

    #[test]
    fn svd_rebuilds_any_matrix() {
        for m in [Affine { a: 1.2, b: 0.3, c: -0.7, d: 0.9, tx: 5.0, ty: 6.0 }, Affine { a: -1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 }, Affine { a: 0.5, b: 0.5, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 }] {
            let (al, sx, sy, be) = svd(&m);
            let r = Affine::trs(m.tx, m.ty, al, sx, sy).mul(&Affine::trs(0.0, 0.0, be, 1.0, 1.0));
            assert!(same(&r, &m), "{m:?} -> {r:?}");
        }
    }

    #[test]
    fn ring_fill_keeps_hole() {
        // مربع خارجي وثقب داخلي بنفس التعبئة (حافة الثقب تعبئتها على الجهة الثانية)
        let outer = vec![vec![(0.0, 0.0), (10.0, 0.0)], vec![(10.0, 0.0), (10.0, 10.0)], vec![(10.0, 10.0), (0.0, 10.0)], vec![(0.0, 10.0), (0.0, 0.0)]];
        let mut hole = vec![vec![(3.0, 3.0), (7.0, 3.0)], vec![(7.0, 3.0), (7.0, 7.0)], vec![(7.0, 7.0), (3.0, 7.0)], vec![(3.0, 7.0), (3.0, 3.0)]];
        for h in hole.iter_mut() { h.reverse(); }
        let mut all = outer;
        all.extend(hole);
        let polys = with_holes(chain(all));
        assert_eq!(polys.len(), 1);
        assert!(!inside((5.0, 5.0), &polys[0]));
        assert!(inside((1.0, 1.0), &polys[0]));
    }
    fn doc_xml(layers: &str) -> HashMap<String, Vec<u8>> {
        let x = format!(r#"<DOMDocument width="200" height="200" frameRate="24"><timelines><DOMTimeline name="S"><layers>{layers}</layers></DOMTimeline></timelines></DOMDocument>"#);
        [("p/DOMDocument.xml".to_string(), x.into_bytes())].into_iter().collect()
    }
    fn sq(x0: i32, y0: i32, w: i32, h: i32, col: &str) -> String {
        let t = |v: i32| v * 20;
        format!(r##"<DOMShape><fills><FillStyle index="1"><SolidColor color="{col}"/></FillStyle></fills><edges><Edge fillStyle1="1" edges="!{} {}|{} {}|{} {}|{} {}|{} {}"/></edges></DOMShape>"##,
            t(x0), t(y0), t(x0 + w), t(y0), t(x0 + w), t(y0 + h), t(x0), t(y0 + h), t(x0), t(y0))
    }

    #[test]
    fn shape_tween_morphs_geometry_and_color() {
        let l = format!(r#"<DOMLayer name="L"><frames>
            <DOMFrame index="0" duration="10" tweenType="shape"><elements>{}</elements></DOMFrame>
            <DOMFrame index="10" duration="1"><elements>{}</elements></DOMFrame></frames></DOMLayer>"#,
            sq(0, 0, 20, 20, "#FF0000"), sq(100, 100, 80, 40, "#0000FF"));
        let im = import("t", &doc_xml(&l)).unwrap();
        assert!(im.notes.iter().any(|n| n.contains("تحويل أشكال")), "{:?}", im.notes);
        // نص الطريق: المربع صار بنص المكان واللون خليط
        let d = &im.doc;
        let mid: Vec<_> = d.layers.iter().flat_map(|l| l.cells.iter()).filter(|c| c.frame == 5).flat_map(|c| c.strokes.iter()).collect();
        assert!(!mid.is_empty(), "إطار وسطي مرسوم");
        let st = mid[0];
        let xs: Vec<f32> = st.points.iter().map(|p| p.x).collect();
        let minx = xs.iter().cloned().fold(f32::MAX, f32::min);
        let maxx = xs.iter().cloned().fold(f32::MIN, f32::max);
        assert!(minx > 30.0 && minx < 70.0, "يسار الشكل بالنص: {minx}");
        assert!((maxx - minx) > 30.0 && (maxx - minx) < 70.0, "عرض بين 20 و80: {}", maxx - minx);
        let f = st.fill.unwrap();
        assert!((f >> 16) & 0xFF > 60 && f & 0xFF > 60, "لون بين الأحمر والأزرق {f:08x}");
    }

    #[test]
    fn instance_filters_become_layer_effects() {
        let l = r##"<DOMLayer name="L"><frames><DOMFrame index="0" duration="3"><elements>
            <DOMSymbolInstance libraryItemName="Ball"><filters>
              <DropShadowFilter distance="10" angle="90" blurX="8" blurY="8" color="#000000" alpha="0.5"/>
              <GlowFilter blurX="6" blurY="6" color="#FFCC00" strength="2"/>
              <AdjustColorFilter brightness="20" saturation="-50"/>
              <BevelFilter/></filters></DOMSymbolInstance></elements></DOMFrame></frames></DOMLayer>"##;
        let mut files = doc_xml(l);
        let sym = format!(r#"<DOMSymbolItem name="Ball"><timeline><DOMTimeline name="Ball"><layers><DOMLayer name="s"><frames><DOMFrame index="0"><elements>{}</elements></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timeline></DOMSymbolItem>"#, sq(0, 0, 40, 40, "#FF0000"));
        files.insert("p/LIBRARY/Ball.xml".into(), sym.into_bytes());
        let im = import("t", &files).unwrap();
        let fx: Vec<&LayerFx> = im.doc.layers.iter().flat_map(|l| l.effects.iter()).collect();
        assert!(fx.iter().any(|f| matches!(f, LayerFx::Shadow { dy, .. } if (*dy - 10.0).abs() < 0.01)), "{fx:?}");
        assert!(fx.iter().any(|f| matches!(f, LayerFx::Glow { .. })));
        assert!(fx.iter().any(|f| matches!(f, LayerFx::Adjust { brightness, saturation, .. } if (*brightness - 0.2).abs() < 1e-3 && (*saturation + 0.5).abs() < 1e-3)));
        assert!(im.notes.iter().any(|n| n.contains("3 فلتر")), "{:?}", im.notes);
        assert!(im.notes.iter().any(|n| n.contains("Bevel")));
    }

    #[test]
    fn static_text_becomes_filled_shapes() {
        let l = r##"<DOMLayer name="T"><frames><DOMFrame index="0"><elements>
            <DOMStaticText left="0" width="300"><matrix><Matrix tx="20" ty="30"/></matrix><textRuns>
              <DOMTextRun><characters>مرحبا Risha</characters><textAttrs><DOMTextAttrs size="32" fillColor="#3366FF" alignment="center"/></textAttrs></DOMTextRun>
            </textRuns></DOMStaticText></elements></DOMFrame></frames></DOMLayer>"##;
        let im = import("t", &doc_xml(l)).unwrap();
        let st: Vec<_> = im.doc.layers.iter().flat_map(|l| l.cells.iter()).flat_map(|c| c.strokes.iter()).collect();
        assert!(st.len() >= 8, "حروف مرسومة: {}", st.len());
        assert!(st.iter().all(|s| s.fill == Some(0xFF3366FF)));
        let xs: Vec<f32> = st.iter().flat_map(|s| s.points.iter().map(|p| p.x)).collect();
        let (a, b) = (xs.iter().cloned().fold(f32::MAX, f32::min), xs.iter().cloned().fold(f32::MIN, f32::max));
        assert!(a > 20.0 && b < 322.0 && ((a + b) / 2.0 - 170.0).abs() < 25.0, "بالنص: {a}..{b}");
        assert!(im.notes.iter().any(|n| n.contains("نص صار أشكال")));
    }

}
