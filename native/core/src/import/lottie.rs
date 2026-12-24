//! Lottie / Bodymovin (After Effects، Animate، Figma، Rive وغيرها تصدّره):
//! كل طبقة تصير عظمة بحركتها (موضع، دوران، حجم، شفافية) مع تبعية الأب، وأشكالها خطوط وتعبئات متجهية.
//! الأشكال الي يتغير رسمها مع الوقت تنحفظ إطاراً بإطار (خلايا) حتى تبقى الحركة مطابقة.
use super::{argb, cubic, key, stroke, Imported};
use crate::model::*;
use crate::geom::Affine;
use serde_json::Value;
use std::collections::HashMap;

fn pad(mut v: Vec<f32>) -> Vec<f32> { while v.len() < 2 { v.push(0.0); } v }
fn pad4(mut v: Vec<f32>) -> Vec<f32> { while v.len() < 3 { v.push(0.0); } v }
fn num(v: &Value) -> f32 { v.as_f64().unwrap_or(0.0) as f32 }
fn arr(v: &Value) -> Vec<f32> {
    match v { Value::Array(a) => a.iter().map(num).collect(), Value::Number(_) => vec![num(v)], _ => vec![] }
}

/// تقييم خاصية متحركة عند الزمن t (بالإطارات) مع منحنيات التسهيل.
fn prop(p: &Value, t: f32) -> Vec<f32> {
    let Some(k) = p.get("k") else { return vec![] };
    let animated = p.get("a").and_then(|a| a.as_i64()).unwrap_or(0) == 1
        || matches!(k, Value::Array(a) if a.first().map(|f| f.get("t").is_some()).unwrap_or(false));
    if !animated { return arr(k); }
    let keys = k.as_array().unwrap();
    if keys.is_empty() { return vec![]; }
    let kt = |i: usize| num(&keys[i]["t"]);
    let start = |i: usize| arr(&keys[i]["s"]);
    let end = |i: usize| -> Vec<f32> {
        if let Some(e) = keys[i].get("e") { return arr(e); }
        if i + 1 < keys.len() { let s = start(i + 1); if !s.is_empty() { return s; } }
        start(i)
    };
    if t <= kt(0) { return start(0); }
    for i in 0..keys.len() {
        let t0 = kt(i);
        let t1 = if i + 1 < keys.len() { kt(i + 1) } else { f32::INFINITY };
        if t < t1 {
            if !t1.is_finite() || keys[i].get("h").and_then(|h| h.as_i64()) == Some(1) {
                let v = start(i);
                return if v.is_empty() && i > 0 { end(i - 1) } else { v };
            }
            let s = start(i); let e = end(i);
            let mut u = (t - t0) / (t1 - t0).max(1e-6);
            if let (Some(o), Some(ii)) = (keys[i].get("o"), keys[i].get("i")) {
                let f = |v: &Value, c: &str| { let a = arr(&v[c]); a.first().copied().unwrap_or(0.0) };
                u = bezier_ease(f(o, "x"), f(o, "y"), f(ii, "x"), f(ii, "y"), u);
            }
            return s.iter().zip(e.iter().chain(std::iter::repeat(&0.0))).map(|(a, b)| a + (b - a) * u).collect();
        }
    }
    let last = keys.len() - 1;
    let s = start(last); if s.is_empty() { end(last.saturating_sub(1)) } else { s }
}

fn bezier_ease(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let bz = |a: f32, b: f32, t: f32| 3.0 * (1.0 - t) * (1.0 - t) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..30 { let m = (lo + hi) / 2.0; if bz(x1, x2, m) < x { lo = m } else { hi = m } }
    bz(y1, y2, (lo + hi) / 2.0)
}

fn is_animated(v: &Value) -> bool {
    match v {
        Value::Object(o) => {
            if o.get("a").and_then(|a| a.as_i64()) == Some(1) { return true; }
            if let Some(Value::Array(k)) = o.get("k") { if k.first().map(|f| f.get("t").is_some()).unwrap_or(false) { return true; } }
            o.values().any(is_animated)
        }
        Value::Array(a) => a.iter().any(is_animated),
        _ => false,
    }
}

/// مصفوفة تحويل (موضع/دوران/حجم/مرساة) عند الزمن t.
fn transform(ks: &Value, t: f32) -> (f32, f32, f32, f32, f32, f32, f32, f32) {
    let (px, py) = if ks["p"].get("s").and_then(|s| s.as_bool()) == Some(true) {
        (prop(&ks["p"]["x"], t).first().copied().unwrap_or(0.0), prop(&ks["p"]["y"], t).first().copied().unwrap_or(0.0))
    } else { let p = prop(&ks["p"], t); (p.first().copied().unwrap_or(0.0), p.get(1).copied().unwrap_or(0.0)) };
    let a = prop(&ks["a"], t);
    let s = prop(&ks["s"], t);
    let r = if ks.get("r").is_some() { prop(&ks["r"], t) } else { prop(&ks["rz"], t) };
    let o = prop(&ks["o"], t);
    (px, py, r.first().copied().unwrap_or(0.0).to_radians(), s.first().copied().unwrap_or(100.0) / 100.0, s.get(1).copied().unwrap_or(100.0) / 100.0,
     a.first().copied().unwrap_or(0.0), a.get(1).copied().unwrap_or(0.0), o.first().copied().unwrap_or(100.0) / 100.0)
}

struct Style { fill: Option<u32>, stroke: Option<(u32, f32)>, grad: Option<Gradient> }

/// أشكال مجموعة عند الزمن t → خطوط بإحداثيات الطبقة (بعد طرح المرساة)، من الأسفل للأعلى.
fn shapes(items: &[Value], t: f32, m: Affine, inherited: &[Style], out: &mut Vec<(Vec<(f32, f32)>, bool, Option<u32>, Option<(u32, f32)>, Option<Gradient>)>, notes: &mut Vec<String>) {
    let mut styles: Vec<Style> = vec![];
    for it in items {
        match it["ty"].as_str().unwrap_or("") {
            "fl" => { let c = pad4(prop(&it["c"], t)); let o = prop(&it["o"], t).first().copied().unwrap_or(100.0) / 100.0;
                styles.push(Style { fill: Some(argb(c[0], c[1], c[2], o * c.get(3).copied().unwrap_or(1.0))), stroke: None, grad: None }); }
            "st" => { let c = pad4(prop(&it["c"], t)); let o = prop(&it["o"], t).first().copied().unwrap_or(100.0) / 100.0; let w = prop(&it["w"], t).first().copied().unwrap_or(1.0);
                styles.push(Style { fill: None, stroke: Some((argb(c[0], c[1], c[2], o), w)), grad: None }); }
            "gf" | "gs" => {
                // تدرج حقيقي بكل ألوانه (لحد 8) للتعبئة؛ الخط المتدرج ياخذ اللون المتوسط الموزون.
                let n = it["g"]["p"].as_u64().unwrap_or(0) as usize;
                let v = prop(&it["g"]["k"], t);
                let o = prop(&it["o"], t).first().copied().unwrap_or(100.0) / 100.0;
                // شفافية النقاط (إن وجدت) بعد ألوانها: [موضع، شفافية]…
                let alpha_at = |pos: f32| -> f32 {
                    let a = &v[(n * 4).min(v.len())..];
                    if a.len() < 4 { return 1.0; }
                    let m = a.len() / 2;
                    for k in 0..m - 1 { if pos <= a[(k + 1) * 2] { let (p0, p1) = (a[k * 2], a[(k + 1) * 2]); let u = ((pos - p0) / (p1 - p0).max(1e-6)).clamp(0.0, 1.0); return a[k * 2 + 1] + (a[(k + 1) * 2 + 1] - a[k * 2 + 1]) * u; } }
                    a[(m - 1) * 2 + 1]
                };
                let stops: Vec<(f32, u32)> = if n > 0 && v.len() >= n * 4 {
                    (0..n).map(|i| (v[i * 4], argb(v[i * 4 + 1], v[i * 4 + 2], v[i * 4 + 3], o * alpha_at(v[i * 4])))).collect()
                } else { vec![] };
                let avg = if stops.is_empty() { 0xFF888888 } else {
                    let (mut r, mut g, mut b, mut wsum) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    for i in 0..n {
                        let lo = if i == 0 { 0.0 } else { (v[i * 4] + v[(i - 1) * 4]) / 2.0 };
                        let hi = if i + 1 == n { 1.0 } else { (v[i * 4] + v[(i + 1) * 4]) / 2.0 };
                        let w = (hi - lo).max(0.02);
                        r += v[i * 4 + 1] * w; g += v[i * 4 + 2] * w; b += v[i * 4 + 3] * w; wsum += w;
                    }
                    argb(r / wsum, g / wsum, b / wsum, o)
                };
                if it["ty"] == "gf" && stops.len() >= 2 {
                    let (sp, ep) = (prop(&it["s"], t), prop(&it["e"], t));
                    let ang = if sp.len() >= 2 && ep.len() >= 2 { (ep[1] - sp[1]).atan2(ep[0] - sp[0]).to_degrees() } else { 0.0 };
                    let (c0, g) = Gradient::from_stops(it["t"].as_u64() == Some(2), ang, &stops);
                    styles.push(Style { fill: Some(c0), stroke: None, grad: Some(g) });
                } else if it["ty"] == "gf" { styles.push(Style { fill: Some(avg), stroke: None, grad: None }); }
                else {
                    let s2 = "خط متدرج اللون تحول للونه المتوسط".to_string();
                    if !notes.contains(&s2) { notes.push(s2); }
                    let w = prop(&it["w"], t).first().copied().unwrap_or(1.0); styles.push(Style { fill: None, stroke: Some((avg, w)), grad: None });
                }
            }
            "tm" | "rp" | "rd" | "mm" | "pb" | "zz" | "op" | "tw" => { let s = format!("مؤثر شكل «{}» بـLottie ما مدعوم وانهمل", it["ty"].as_str().unwrap_or("")); if !notes.contains(&s) { notes.push(s); } }
            _ => {}
        }
    }
    if styles.is_empty() { styles = inherited.iter().map(|s| Style { fill: s.fill, stroke: s.stroke, grad: s.grad }).collect(); }
    // تحويل المجموعة (tr)
    let mut gm = m;
    if let Some(tr) = items.iter().find(|i| i["ty"] == "tr") {
        let (px, py, r, sx, sy, ax, ay, _) = transform(tr, t);
        gm = m.mul(&Affine::trs(px, py, r, sx, sy)).mul(&Affine::translate(-ax, -ay));
    }
    // من آخر عنصر (الأسفل) لأول عنصر (الأعلى)
    for it in items.iter().rev() {
        let geo: Option<(Vec<(f32, f32)>, bool)> = match it["ty"].as_str().unwrap_or("") {
            "gr" => { if let Some(sub) = it["it"].as_array() { shapes(sub, t, gm, &styles, out, notes); } None }
            "sh" => {
                let k = &it["ks"];
                let shape = if k.get("a").and_then(|a| a.as_i64()) == Some(1) || matches!(&k["k"], Value::Array(_)) {
                    // مسار متحرك: نختار أقرب إطار مفتاحي (المسار يتغير شكله)
                    let keys = k["k"].as_array().cloned().unwrap_or_default();
                    let mut cur = keys.first().and_then(|f| f["s"].as_array().and_then(|s| s.first()).cloned()).unwrap_or(Value::Null);
                    for f in &keys { if num(&f["t"]) <= t { if let Some(s) = f["s"].as_array().and_then(|s| s.first()) { cur = s.clone(); } } }
                    cur
                } else { k["k"].clone() };
                bez(&shape, gm)
            }
            "rc" => {
                let p = pad(prop(&it["p"], t)); let s = pad(prop(&it["s"], t)); let (cx, cy, w, h) = (p[0], p[1], s[0] / 2.0, s[1] / 2.0);
                Some((vec![gm.apply(cx - w, cy - h), gm.apply(cx + w, cy - h), gm.apply(cx + w, cy + h), gm.apply(cx - w, cy + h)], true))
            }
            "el" => {
                let p = pad(prop(&it["p"], t)); let s = pad(prop(&it["s"], t));
                Some(((0..40).map(|i| { let a = i as f32 / 40.0 * std::f32::consts::TAU; gm.apply(p[0] + a.cos() * s[0] / 2.0, p[1] + a.sin() * s[1] / 2.0) }).collect(), true))
            }
            "sr" => {
                let p = pad(prop(&it["p"], t)); let n = pad(prop(&it["pt"], t))[0].max(3.0) as usize; let or_ = pad(prop(&it["or"], t))[0];
                let ir = if it.get("ir").is_some() { pad(prop(&it["ir"], t))[0] } else { or_ };
                let star = it["sy"].as_i64() == Some(1); let rot = prop(&it["r"], t).first().copied().unwrap_or(0.0).to_radians();
                let cnt = if star { n * 2 } else { n };
                Some(((0..cnt).map(|i| { let a = rot - std::f32::consts::FRAC_PI_2 + i as f32 / cnt as f32 * std::f32::consts::TAU;
                    let r = if star && i % 2 == 1 { ir } else { or_ }; gm.apply(p[0] + a.cos() * r, p[1] + a.sin() * r) }).collect(), true))
            }
            _ => None,
        };
        if let Some((pts, closed)) = geo {
            for s in styles.iter().rev() {
                out.push((pts.clone(), closed, s.fill, s.stroke.map(|(c, w)| (c, w * { let (a, b) = gm.scale_xy(); (a.abs() + b.abs()) * 0.5 })), s.grad));
            }
        }
    }
}

fn bez(v: &Value, m: Affine) -> Option<(Vec<(f32, f32)>, bool)> {
    let vs = v["v"].as_array()?; let is = v["i"].as_array()?; let os = v["o"].as_array()?;
    let closed = v["c"].as_bool().unwrap_or(false);
    if vs.is_empty() { return None; }
    let p = |a: &Vec<Value>, i: usize| { let x = arr(&a[i]); (x[0], x[1]) };
    let mut out = vec![m.apply(p(vs, 0).0, p(vs, 0).1)];
    let n = vs.len();
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let j = (i + 1) % n;
        let (a, b) = (p(vs, i), p(vs, j));
        let (o, ii) = (p(os, i), p(is, j));
        let c1 = m.apply(a.0 + o.0, a.1 + o.1); let c2 = m.apply(b.0 + ii.0, b.1 + ii.1);
        let last = *out.last().unwrap();
        cubic(&mut out, last, c1, c2, m.apply(b.0, b.1));
    }
    Some((out, closed))
}

fn b64(s: &str) -> Vec<u8> {
    let mut out = vec![]; let mut buf = 0u32; let mut bits = 0;
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue } as u32;
        buf = (buf << 6) | v; bits += 6;
        if bits >= 8 { bits -= 8; out.push((buf >> bits) as u8); }
    }
    out
}

pub fn import(title: &str, v: &Value) -> Result<Imported, String> {
    let w = num(&v["w"]).max(16.0) as u32; let h = num(&v["h"]).max(16.0) as u32;
    let fr = num(&v["fr"]).max(1.0);
    let (ip, op) = (num(&v["ip"]), num(&v["op"]));
    // فوق 30 إطار/ثانية نعيد أخذ العينات على 30 (نفس المدة، ملف أخف بكثير).
    let step = if fr > 30.5 { fr / 30.0 } else { 1.0 };
    let frames = (((op - ip).max(1.0)) / step).ceil() as u32;
    let mut im = Imported::new("Lottie", if let Some(n) = v["nm"].as_str() { if n.is_empty() { title } else { n } } else { title }, w, h, (fr / step).round() as u32, frames);
    im.step = step;
    if step > 1.0 { im.notes.push(format!("السرعة الأصلية {} إطار/ثانية انحفظت على 30 بنفس المدة", fr.round())); }
    let assets: HashMap<String, Value> = v["assets"].as_array().map(|a| a.iter().filter_map(|x| x["id"].as_str().map(|id| (id.to_string(), x.clone()))).collect()).unwrap_or_default();
    let layers = v["layers"].as_array().ok_or("Lottie بدون طبقات")?.clone();
    let mut count = 0usize;
    let (tm0, g0): (TimeMap, Gate) = (std::rc::Rc::new(|t| t), std::rc::Rc::new(|_| true));
    add_layers(&mut im, &layers, &assets, None, &tm0, &g0, ip, op, frames, &mut count, 0)?;
    // الخطوط محفوظة بإحداثيات الطبقة: نحولها لإحداثيات المشهد بوضع الراحة (هيج ريشة تحرّكها بالعظمة)
    let rest = crate::rig::world(&im.doc, &crate::rig::rest_locals(&im.doc));
    let idx: HashMap<Id, usize> = im.doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    for l in im.doc.layers.iter_mut().filter(|l| l.kind == LayerKind::Draw) {
        if let Some(m) = l.bone.and_then(|b| idx.get(&b)).map(|&i| rest[i]) {
            for c in l.cells.iter_mut() { for s in c.strokes.iter_mut() {
                for p in s.points.iter_mut() { let (x, y) = m.apply(p.x, p.y); p.x = x; p.y = y; }
                let (a, b) = m.scale_xy(); s.width *= (a.abs() + b.abs()) * 0.5;
            } }
        }
    }
    im.doc.meta.insert("anim.Lottie".into(), format!("0-{}", frames.saturating_sub(1)));
    im.notes.insert(0, format!("{count} طبقة Lottie بحركتها"));
    Ok(im)
}

#[allow(clippy::too_many_arguments)]
/// زمن الجذر ← زمن التركيبة الحالية (يدعم st وsr وإعادة التوقيت tm).
type TimeMap = std::rc::Rc<dyn Fn(f32) -> f32>;
/// هل التركيبة الحالية ظاهرة بهذا الزمن (طبقة التركيب الأب ضمن مدتها).
type Gate = std::rc::Rc<dyn Fn(f32) -> bool>;

fn add_layers(im: &mut Imported, layers: &[Value], assets: &HashMap<String, Value>, parent_bone: Option<Id>, tmap: &TimeMap, gate: &Gate, ip: f32, op: f32, frames: u32, count: &mut usize, depth: u32) -> Result<(), String> {
    if depth > 8 { return Ok(()); }
    let mut bone_of: HashMap<i64, Id> = HashMap::new();
    let mut made: Vec<(Value, Id)> = vec![];
    // العظام أولاً (حتى تتوفر للأبناء)
    for l in layers {
        let id = im.doc.alloc();
        if let Some(ind) = l["ind"].as_i64() { bone_of.insert(ind, id); }
        made.push((l.clone(), id));
    }
    let rest_t = ip;
    let anchor_of: HashMap<i64, Value> = made.iter().filter_map(|(l, _)| l["ind"].as_i64().map(|i| (i, l.clone()))).collect();
    for (l, bid) in &made {
        // مفاتيح Lottie مقاسة بزمن التركيبة نفسها، و«st» يزيح محتوى التركيبة الفرعية فقط
        let lt = |f: f32| tmap(f);
        let parent = l["parent"].as_i64().and_then(|p| bone_of.get(&p).copied()).or(parent_bone);
        let ks = &l["ks"];
        // مرساة الأب: الابن يعيش داخل إطار الأب بعد طرح مرساته
        let pl = l["parent"].as_i64().and_then(|p| anchor_of.get(&p)).cloned();
        let pa = |f: f32| -> (f32, f32) { match &pl { Some(p) => { let t = transform(&p["ks"], tmap(f)); (t.5, t.6) } None => (0.0, 0.0) } };
        let (px, py, r, sx, sy, ax, ay, _) = transform(ks, lt(rest_t));
        let (pax, pay) = pa(rest_t);
        let (px, py) = (px - pax, py - pay);
        let mut b = Bone::new(*bid, l["nm"].as_str().unwrap_or("طبقة"), parent, px, py, r, 30.0);
        b.sx = sx; b.sy = sy;
        im.doc.bones.push(b);
        // مسارات الحركة: نأخذ عينة كل إطار ونحذف المكرر
        if is_animated(ks) || pl.as_ref().map(|p| is_animated(&p["ks"]["a"])).unwrap_or(false) {
            let mut ch: [Vec<Key>; 5] = Default::default();
            let mut prev: [Option<f32>; 5] = [None; 5];
            for f in 0..frames {
                let (px, py, r, sx, sy, _, _, _) = transform(ks, lt(ip + f as f32 * im.step));
                let (pax, pay) = pa(ip + f as f32 * im.step);
                let (px, py) = (px - pax, py - pay);
                for (i, v) in [px, py, r, sx, sy].into_iter().enumerate() {
                    if prev[i].map(|p| (p - v).abs() > 1e-4).unwrap_or(true) || f + 1 == frames {
                        ch[i].push(key(f as f32, v, Interp::Linear));
                    }
                    prev[i] = Some(v);
                }
            }
            for (i, c) in [Channel::X, Channel::Y, Channel::Rot, Channel::Sx, Channel::Sy].into_iter().enumerate() {
                if ch[i].len() > 1 { im.doc.tracks.push(Track { target: Target::Bone(*bid), channel: c, keys: std::mem::take(&mut ch[i]) }); }
            }
        }
        let _ = (ax, ay);
    }
    // الطبقات المرسومة من الأسفل للأعلى
    // رقم الطبقة بملف Lottie ← طبقة ريشة (للأقنعة والـmatte)
    let mut lid_at: Vec<Option<Id>> = vec![None; made.len()];
    for (ai, (l, bid)) in made.iter().enumerate().rev() {
        let st = num(&l["st"]);
        let lip = num(&l["ip"]); let lop = num(&l["op"]);
        let ty = l["ty"].as_i64().unwrap_or(-1);
        let name = l["nm"].as_str().unwrap_or("طبقة").to_string();
        if l["hd"].as_bool() == Some(true) { continue; }
        let lid_opt: Option<Id> = match ty {
            4 => {
                let items = l["shapes"].as_array().cloned().unwrap_or_default();
                let anim = is_animated(&Value::Array(items.clone()));
                let id = im.doc.alloc();
                let mut layer = Layer::new_draw(id, &name);
                layer.bone = Some(*bid);
                layer.cells.clear();
                let ks = &l["ks"];
                let (_, _, _, _, _, ax, ay, _) = transform(ks, tmap(ip));
                let times: Vec<u32> = if anim { (0..frames.min(600)).collect() } else { vec![0] };
                for f in times {
                    let mut out = vec![];
                    shapes(&items, tmap(ip + f as f32 * im.step), Affine::translate(-ax, -ay), &[], &mut out, &mut im.notes);
                    let mut strokes = vec![];
                    for (pts, closed, fill, stc, grad) in out {
                        if pts.len() < 2 { continue; }
                        let sid = im.doc.alloc();
                        let mut st = stroke(sid, &pts, stc.map(|s| s.0).or(fill).unwrap_or(0xFF000000), stc.map(|s| s.1).unwrap_or(0.0), if pts.len() >= 3 { fill } else { None }, closed, 1.0);
                        if st.fill.is_some() { st.gradient = grad; }
                        strokes.push(st);
                    }
                    layer.cells.push(Cell { frame: f, strokes });
                }
                if anim { im.notes.push(format!("«{name}»: شكل متغير، انحفظ إطاراً بإطار")); }
                im.doc.layers.push(layer);
                Some(id)
            }
            1 => {
                let c = l["sc"].as_str().unwrap_or("#000000").trim_start_matches('#');
                let col = 0xFF000000 | u32::from_str_radix(&c[..6.min(c.len())], 16).unwrap_or(0);
                let (sw, sh) = (num(&l["sw"]), num(&l["sh"]));
                let (_, _, _, _, _, ax, ay, _) = transform(&l["ks"], tmap(ip));
                let id = im.doc.alloc();
                let mut layer = Layer::new_draw(id, &name);
                layer.bone = Some(*bid);
                let sid = im.doc.alloc();
                layer.cells[0].strokes.push(stroke(sid, &[(-ax, -ay), (sw - ax, -ay), (sw - ax, sh - ay), (-ax, sh - ay)], col, 0.0, Some(col), true, 1.0));
                im.doc.layers.push(layer);
                Some(id)
            }
            2 => {
                let a = l["refId"].as_str().and_then(|r| assets.get(r));
                let data = a.and_then(|a| a["p"].as_str()).filter(|p| p.starts_with("data:image/png;base64,")).map(|p| b64(&p[22..]));
                match data.and_then(|d| crate::raster::decode_png(&d).map(|img| (d, img))) {
                    Some((d, img)) => {
                        let (_, _, _, _, _, ax, ay, _) = transform(&l["ks"], tmap(ip));
                        let asset = im.add_png(&name, img.w, img.h, d);
                        let id = im.doc.alloc();
                        let mut layer = Layer::new_draw(id, &name);
                        layer.kind = LayerKind::Image; layer.cells.clear(); layer.bone = Some(*bid);
                        layer.image = Some(ImagePart { asset, regions: vec![[0.0, 0.0, img.w as f32, img.h as f32]], region: 0, x: img.w as f32 / 2.0 - ax, y: img.h as f32 / 2.0 - ay, rot: 0.0, sx: 1.0, sy: 1.0, mesh: None });
                        im.doc.layers.push(layer);
                        Some(id)
                    }
                    None => { im.notes.push(format!("«{name}»: صورة خارجية مو مضمّنة بالملف، ما انستوردت")); None }
                }
            }
            0 => {
                if let Some(sub) = l["refId"].as_str().and_then(|r| assets.get(r)).and_then(|a| a["layers"].as_array()) {
                    let (_, _, _, _, _, ax, ay, _) = transform(&l["ks"], tmap(ip));
                    // مرساة التركيب الداخلي: عظمة وسيطة
                    let mid = im.doc.alloc();
                    im.doc.bones.push(Bone::new(mid, &format!("{name}·داخل"), Some(*bid), -ax, -ay, 0.0, 10.0));
                    // زمن التركيب الداخلي: إعادة توقيت (ثواني) أو إزاحة st مع تمطيط sr
                    let fr = im.doc.fps as f32 * im.step;
                    let sr = { let v = num(&l["sr"]); if v.abs() > 1e-4 { v } else { 1.0 } };
                    let outer = tmap.clone();
                    let inner: TimeMap = if l["tm"].is_object() {
                        let tmv = l["tm"].clone();
                        if !im.notes.iter().any(|n| n.contains("إعادة توقيت")) { im.notes.push("إعادة توقيت التراكيب (tm) انحسبت إطاراً إطاراً".into()); }
                        std::rc::Rc::new(move |t| prop(&tmv, outer(t)).first().copied().unwrap_or(0.0) * fr)
                    } else { std::rc::Rc::new(move |t| (outer(t) - st) / sr) };
                    let (og, om) = (gate.clone(), tmap.clone());
                    let g: Gate = std::rc::Rc::new(move |t| { let c = om(t); og(t) && c >= lip && c < lop });
                    add_layers(im, sub, assets, Some(mid), &inner, &g, ip, op, frames, count, depth + 1)?;
                }
                None
            }
            _ => None,
        };
        if let Some(lid) = lid_opt {
            lid_at[ai] = Some(lid);
            *count += 1;
            // أقنعة الطبقة (masksProperties): طبقة شكل مخفية تنقص الطبقة
            if let Some(masks) = l["masksProperties"].as_array().filter(|m| !m.is_empty()) {
                let (_, _, _, _, _, ax, ay, _) = transform(&l["ks"], tmap(ip));
                let m0 = Affine::translate(-ax, -ay);
                let add: Vec<&Value> = masks.iter().filter(|m| matches!(m["mode"].as_str(), Some("a") | Some("i") | None)).collect();
                let sub: Vec<&Value> = masks.iter().filter(|m| m["mode"].as_str() == Some("s")).collect();
                let (use_m, invert) = if !add.is_empty() { (add, false) } else { (sub, true) };
                let invert = invert ^ use_m.first().map(|m| m["inv"].as_bool() == Some(true)).unwrap_or(false);
                if !use_m.is_empty() {
                    let anim = use_m.iter().any(|m| is_animated(&m["pt"]));
                    let mid = im.doc.alloc();
                    let mut ml = Layer::new_draw(mid, &format!("قناع: {name}"));
                    ml.bone = Some(*bid);
                    ml.visible = false;
                    ml.cells.clear();
                    let times: Vec<u32> = if anim { (0..frames.min(600)).collect() } else { vec![0] };
                    let mut last: Option<String> = None;
                    for f in times {
                        let t = tmap(ip + f as f32 * im.step);
                        let mut strokes = vec![];
                        for m in &use_m {
                            if let Some((pts, _)) = bez(&path_at(&m["pt"], t), m0) {
                                if pts.len() >= 3 {
                                    let sid = im.doc.alloc();
                                    strokes.push(stroke(sid, &pts, 0xFF000000, 0.0, Some(0xFF000000), true, 1.0));
                                }
                            }
                        }
                        // خلية جديدة فقط إذا تغيّر الشكل
                        let sig = format!("{:?}", strokes.iter().map(|s: &crate::model::Stroke| s.points.iter().map(|p| ((p.x * 2.0) as i32, (p.y * 2.0) as i32)).collect::<Vec<_>>()).collect::<Vec<_>>());
                        if last.as_ref() != Some(&sig) { ml.cells.push(Cell { frame: f, strokes }); last = Some(sig); }
                    }
                    if ml.cells.is_empty() { ml.cells.push(Cell { frame: 0, strokes: vec![] }); }
                    im.doc.layers.push(ml);
                    if let Some(cl) = im.doc.layer_mut(lid) { cl.clip = Some(mid); cl.clip_invert = invert; }
                }
            }
            // ظهور الطبقة بمدتها + شفافيتها
            let mut keys = vec![];
            let mut prev: Option<f32> = None;
            for f in 0..frames {
                let t = ip + f as f32 * im.step;
                let ct = tmap(t);
                let o = if !gate(t) || ct < lip || ct >= lop { 0.0 } else { transform(&l["ks"], ct).7 };
                // الظهور والاختفاء فوري (قفزة)، والشفافية العادية تنساب: المفتاح الي يسبق قفزة لصفر أو من صفر يكون ثابت
                if prev.map(|p| (p - o).abs() > 1e-3).unwrap_or(true) {
                    if let (Some(p), Some(last)) = (prev, keys.last_mut()) {
                        let last: &mut Key = last;
                        if p < 1e-3 || o < 1e-3 { last.interp = Interp::Step; }
                    }
                    keys.push(key(f as f32, o, Interp::Linear));
                }
                prev = Some(o);
            }
            if keys.len() > 1 || keys.first().map(|k| k.value < 0.999).unwrap_or(false) {
                im.doc.tracks.push(Track { target: Target::Layer(lid), channel: Channel::Opacity, keys });
            }
        }
    }
    // track matte: طبقة td=1 هي قناع الطبقة الي بعدها (أو الي تشير إلها بـ tp)
    for (ai, (l, _)) in made.iter().enumerate() {
        let tt = l["tt"].as_i64().unwrap_or(0);
        if tt == 0 { continue; }
        let src = match l["tp"].as_i64() {
            Some(tp) => made.iter().position(|(x, _)| x["ind"].as_i64() == Some(tp)),
            None => if ai > 0 && made[ai - 1].0["td"].as_i64().unwrap_or(0) != 0 { Some(ai - 1) } else { None },
        };
        let (Some(src), Some(lid)) = (src, lid_at[ai]) else { continue };
        let Some(mid) = lid_at[src] else { continue };
        if let Some(cl) = im.doc.layer_mut(lid) {
            // مو مقنوعة بقناع طبقتها: الـmatte أولى
            cl.clip = Some(mid);
            cl.clip_invert = tt == 2 || tt == 4;
        }
        if let Some(ml) = im.doc.layer_mut(mid) { ml.visible = false; }
        if tt >= 3 && !im.notes.iter().any(|n| n.contains("luma")) { im.notes.push("قناع الإضاءة (luma) انحسب كقناع شكل".into()); }
    }
    // طبقات td الي محد يستعملها تبقى مخفية مثل Lottie
    for (ai, (l, _)) in made.iter().enumerate() {
        if l["td"].as_i64().unwrap_or(0) != 0 { if let Some(m) = lid_at[ai].and_then(|id| im.doc.layer_mut(id)) { m.visible = false; } }
    }
    Ok(())
}

/// شكل مسار (ثابت أو متحرك) بزمن معيّن: أقرب إطار مفتاحي سابق.
fn path_at(k: &Value, t: f32) -> Value {
    if k.get("a").and_then(|a| a.as_i64()) == Some(1) || matches!(&k["k"], Value::Array(_)) {
        let keys = k["k"].as_array().cloned().unwrap_or_default();
        let mut cur = keys.first().and_then(|f| f["s"].as_array().and_then(|s| s.first()).cloned()).unwrap_or(Value::Null);
        for f in &keys { if num(&f["t"]) <= t { if let Some(s) = f["s"].as_array().and_then(|s| s.first()) { cur = s.clone(); } } }
        cur
    } else { k["k"].clone() }
}
