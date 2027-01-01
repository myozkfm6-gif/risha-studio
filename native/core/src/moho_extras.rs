//! ميزات من قائمة موهو: إخفاء حافة، وصل خطوط، زخرفة على مسار، خطوط سكتش، تبسيط، تأثير كرتون،
//! أعلام الطبقة (تأخير توقيت، ثبات ضد الكاميرا)، لقطات الطبقات، أعلام العظمة (خجولة، يتجاهلها الـIK).
//! الأعلام محفوظة بـ meta فالمشاريع القديمة ما تتأثر.
use crate::model::*;
use crate::raster::Rgba;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// ───────────── أعلام ولقطات ─────────────

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LayerFlag {
    /// حركة الطبقة تتأخر هالعدد من الإطارات.
    #[serde(default)] pub offset: f32,
    /// ما تتأثر بالكاميرا (عنوان، ترجمة، شعار).
    #[serde(default)] pub no_camera: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct BoneFlags {
    #[serde(default)] pub shy: BTreeSet<Id>,
    #[serde(default)] pub no_ik: BTreeSet<Id>,
}

fn read<T: for<'a> Deserialize<'a> + Default>(doc: &Document, key: &str) -> T { doc.meta.get(key).and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default() }
fn write<T: Serialize>(doc: &mut Document, key: &str, v: &T) { doc.meta.insert(key.into(), serde_json::to_string(v).unwrap_or_default()); }

pub fn layer_flags(doc: &Document) -> BTreeMap<Id, LayerFlag> { read(doc, "layer_flags") }
pub fn set_layer_flag(doc: &mut Document, id: Id, flag: LayerFlag) {
    let mut m = layer_flags(doc);
    if flag == LayerFlag::default() { m.remove(&id); } else { m.insert(id, flag); }
    write(doc, "layer_flags", &m);
}
pub fn bone_flags(doc: &Document) -> BoneFlags { read(doc, "bone_flags") }
pub fn set_bone_flags(doc: &mut Document, f: &BoneFlags) { write(doc, "bone_flags", f); }

/// لقطة ظهور: أي طبقات ظاهرة (بدلات، ليل ونهار).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Comp { pub name: String, pub shown: Vec<Id> }

pub fn comps(doc: &Document) -> Vec<Comp> { read(doc, "layer_comps") }
pub fn comp_save(doc: &mut Document, name: &str) {
    let mut v = comps(doc);
    let name = if name.trim().is_empty() { format!("لقطة {}", v.len() + 1) } else { name.trim().to_string() };
    let shown = doc.layers.iter().filter(|l| l.visible).map(|l| l.id).collect();
    v.retain(|c| c.name != name);
    v.push(Comp { name, shown });
    write(doc, "layer_comps", &v);
}
pub fn comp_apply(doc: &mut Document, index: usize) -> Result<(), String> {
    let c = comps(doc).get(index).cloned().ok_or("اللقطة مو موجودة")?;
    for l in &mut doc.layers { l.visible = c.shown.contains(&l.id); }
    Ok(())
}
pub fn comp_delete(doc: &mut Document, index: usize) {
    let mut v = comps(doc);
    if index < v.len() { v.remove(index); }
    write(doc, "layer_comps", &v);
}

// ───────────── تحريك ─────────────

fn put_track(doc: &mut Document, bone: Id, channel: Channel, keys: Vec<Key>) {
    let target = Target::Bone(bone);
    doc.tracks.retain(|t| !(t.target == target && t.channel == channel));
    doc.tracks.push(Track { target, channel, keys });
}

/// محرك: العظمة تدور باستمرار `turns` دورة على طول المشهد (دولاب، مروحة). دورات صحيحة فاللوب نظيف.
pub fn motor(doc: &mut Document, bone: Id, turns: f32) -> Result<(), String> {
    let rest = doc.bone(bone).ok_or("العظمة غير موجودة")?.rot;
    let n = doc.frames.max(2);
    // مفتاح كل ربع دورة حتى الزاوية ما تنختصر بالاتجاه المعاكس
    let steps = ((turns.abs() * 4.0).ceil() as u32).clamp(1, n - 1);
    let keys = (0..=steps).map(|i| { let t = i as f32 / steps as f32; Key { frame: (t * n as f32).round(), value: rest + t * turns * std::f32::consts::TAU, interp: Interp::Linear } }).collect();
    put_track(doc, bone, Channel::Rot, keys);
    Ok(())
}

/// الصوت يحرك عظمة: علو كل إطار (0..1) يضاف على الزاوية أو الطول أو المكان.
pub fn drive(doc: &mut Document, bone: Id, channel: Channel, amps: &[f32], start: f32, amount: f32) -> Result<usize, String> {
    let b = doc.bone(bone).ok_or("العظمة غير موجودة")?;
    let rest = match channel { Channel::Rot => b.rot, Channel::Sx => b.sx, Channel::Sy => b.sy, Channel::X => b.x, Channel::Y => b.y, _ => return Err("قناة ما تنفع".into()) };
    if amps.is_empty() { return Err("الصوت فاضي".into()); }
    let mut last = 0.0f32;
    let keys: Vec<Key> = amps.iter().enumerate().map(|(i, &a)| {
        last = last * 0.4 + a.clamp(0.0, 1.0) * 0.6;
        Key { frame: (start + i as f32).round(), value: rest + last * amount, interp: Interp::Ease }
    }).collect();
    let n = keys.len();
    put_track(doc, bone, channel, keys);
    Ok(n)
}

/// التكرار النسبي: كل دورة تكمل من وين خلصت الي قبلها (مشي يتقدم).
pub fn relative_cycles(doc: &Document) -> Vec<Target> { read(doc, "cycle_relative") }
pub fn set_relative(doc: &mut Document, target: Target, on: bool) {
    let mut v = relative_cycles(doc);
    v.retain(|t| *t != target);
    if on { v.push(target); }
    write(doc, "cycle_relative", &v);
}

// ───────────── أدوات الخطوط ─────────────

fn piece(s: &Stroke, range: &[usize]) -> Stroke {
    let mut t = s.clone();
    t.id = 0;
    t.points = range.iter().map(|&i| s.points[i]).collect();
    t.skin = s.skin.as_ref().map(|k| range.iter().filter_map(|&i| k.get(i).cloned()).collect());
    t.joints = None;
    t.fill = None;
    t.gradient = None;
    t.shade = None;
    t.closed = false;
    t
}

/// يخفي حدود الأشكال والخطوط داخل دائرة (التعبئة تبقى مثل ما هي). `hit` يكول إذا النقطة رقم i داخل الدائرة.
pub fn hide_edge(v: &mut Vec<Stroke>, alloc: &mut impl FnMut() -> Id, hit: impl Fn(&Stroke, usize) -> bool) -> usize {
    let mut out: Vec<Stroke> = vec![];
    let mut changed = 0;
    for s in v.iter() {
        if s.width <= 0.0 || s.points.len() < 2 || !(0..s.points.len()).any(|i| hit(s, i)) { out.push(s.clone()); continue; }
        changed += 1;
        // التعبئة تبقى بنفس الشكل بلا خط
        if s.fill.is_some() { let mut f = s.clone(); f.width = 0.0; out.push(f); }
        let n = s.points.len();
        let mut order: Vec<usize> = (0..n).collect();
        if s.closed {
            // نبدي من نقطة مخفية حتى القوس الظاهر ما ينقطع عند البداية
            let start = (0..n).find(|&i| hit(s, i)).unwrap_or(0);
            order = (0..=n).map(|i| (start + i) % n).collect();
        }
        let mut run: Vec<usize> = vec![];
        for &i in &order {
            if hit(s, i) {
                if run.len() >= 2 { let mut p = piece(s, &run); p.id = alloc(); out.push(p); }
                run.clear();
            } else { run.push(i); }
        }
        if run.len() >= 2 { let mut p = piece(s, &run); p.id = alloc(); out.push(p); }
    }
    *v = out;
    changed
}

/// يوصل خطوط مفتوحة محددة بخط واحد (الأقرب طرفاً أول). إذا التقى الطرفين ينسد.
pub fn join(v: &mut Vec<Stroke>, ids: &BTreeSet<Id>, weld: f32) -> Result<usize, String> {
    let mut mine: Vec<Stroke> = v.iter().filter(|s| ids.contains(&s.id) && !s.closed && s.points.len() >= 2).cloned().collect();
    if mine.is_empty() { return Err("حدد خطوط مفتوحة".into()); }
    let first = mine.remove(0);
    let keep = first.id;
    let mut acc = first;
    let mut n = 1;
    let d = |a: Pt, b: Pt| (a.x - b.x).hypot(a.y - b.y);
    while !mine.is_empty() {
        let (head, tail) = (acc.points[0], *acc.points.last().unwrap());
        // (المسافة، رقم الخط، نلصق بالذيل؟، نقلبه؟)
        let mut best = (f32::MAX, 0, true, false);
        for (i, s) in mine.iter().enumerate() {
            let (a, b) = (s.points[0], *s.points.last().unwrap());
            for c in [(d(tail, a), i, true, false), (d(tail, b), i, true, true), (d(head, b), i, false, false), (d(head, a), i, false, true)] { if c.0 < best.0 { best = c; } }
        }
        let mut s = mine.remove(best.1);
        if best.3 { s.points.reverse(); if let Some(k) = s.skin.as_mut() { k.reverse(); } }
        let (mut a, mut b) = if best.2 { (acc.clone(), s) } else { (s, acc.clone()) };
        a.points.append(&mut b.points);
        let (ak, bk) = (a.skin.take(), b.skin.take());
        acc.points = a.points;
        acc.skin = match (ak, bk) { (Some(mut x), Some(y)) => { x.extend(y); Some(x) } _ => None };
        n += 1;
    }
    if acc.points.len() > 3 && d(acc.points[0], *acc.points.last().unwrap()) <= weld { acc.closed = true; }
    acc.joints = None;
    v.retain(|s| !ids.contains(&s.id) || s.closed);
    acc.id = keep;
    v.push(acc);
    Ok(n)
}

/// ينسخ أشكال على طول مسار (سلسلة، حبل، كشكشة، شعر): كل نسخة تنلف ويا اتجاه المسار.
pub fn along(shapes: &[Stroke], path: &[Pt], count: usize, taper: f32) -> Vec<Stroke> {
    let (mut cx, mut cy, mut n) = (0.0, 0.0, 0.0f32);
    for p in shapes.iter().flat_map(|s| s.points.iter()) { cx += p.x; cy += p.y; n += 1.0; }
    if n == 0.0 || path.len() < 2 || count == 0 { return vec![]; }
    (cx, cy) = (cx / n, cy / n);
    let mut at = vec![0.0f32];
    for w in path.windows(2) { at.push(at.last().unwrap() + (w[1].x - w[0].x).hypot(w[1].y - w[0].y)); }
    let total = *at.last().unwrap();
    let mut out = vec![];
    for k in 0..count {
        let d = total * if count == 1 { 0.5 } else { k as f32 / (count - 1) as f32 };
        let i = at.partition_point(|&a| a < d).clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let t = ((d - at[i - 1]) / (at[i] - at[i - 1]).max(1e-6)).clamp(0.0, 1.0);
        let (x, y) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        let (s, c) = (b.y - a.y).atan2(b.x - a.x).sin_cos();
        let size = 1.0 + (taper - 1.0) * if count == 1 { 0.0 } else { k as f32 / (count - 1) as f32 };
        for sh in shapes {
            let mut q = sh.clone();
            q.id = 0;
            q.skin = None;
            q.joints = None;
            q.width *= size;
            for p in &mut q.points {
                let (lx, ly) = ((p.x - cx) * size, (p.y - cy) * size);
                p.x = x + lx * c - ly * s;
                p.y = y + lx * s + ly * c;
            }
            out.push(q);
        }
    }
    out
}

/// خطوط سكتش: نسخ رفيعة مرتجفة فوق الخط (ثابتة لنفس الرسم).
pub fn sketch(s: &Stroke, copies: usize, jitter: f32) -> Vec<Stroke> {
    (0..copies.min(6)).map(|k| {
        let mut q = s.clone();
        q.id = 0;
        q.fill = None;
        q.gradient = None;
        q.shade = None;
        q.width = (s.width * 0.45).max(0.6);
        q.opacity = s.opacity * 0.7;
        q.joints = None;
        let phase = s.id as f32 * 1.7 + k as f32 * 2.9;
        let mut run = 0.0f32;
        for i in 0..q.points.len() {
            if i > 0 { run += (s.points[i].x - s.points[i - 1].x).hypot(s.points[i].y - s.points[i - 1].y); }
            q.points[i].x += jitter * (run * 0.07 + phase).sin() * 0.8 + jitter * 0.35 * (run * 0.23 + phase * 2.0).sin();
            q.points[i].y += jitter * (run * 0.09 + phase * 1.3).cos() * 0.8;
        }
        q
    }).collect()
}

// ───────────── تأثير كرتون على الصورة ─────────────

/// صورة حقيقية ← كرتون: تنعيم يحافظ على الحواف، درجات لون قليلة، وخطوط حدود غامقة.
pub fn toon(img: &Rgba, levels: u32, edge: f32) -> Rgba {
    let (w, h) = (img.w as usize, img.h as usize);
    let mut smooth = img.px.clone();
    for _ in 0..2 {
        let src = smooth.clone();
        for y in 0..h { for x in 0..w {
            let o = (y * w + x) * 4;
            let mut sum = [0f32; 3];
            let mut wsum = 0.0;
            for ny in y.saturating_sub(2)..=(y + 2).min(h - 1) { for nx in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                let q = (ny * w + nx) * 4;
                let diff: f32 = (0..3).map(|c| (src[q + c] as f32 - src[o + c] as f32).abs()).sum();
                let k = 1.0 / (1.0 + (diff / 36.0).powi(4));
                for c in 0..3 { sum[c] += src[q + c] as f32 * k; }
                wsum += k;
            } }
            for c in 0..3 { smooth[o + c] = (sum[c] / wsum).round() as u8; }
        } }
    }
    let lum: Vec<f32> = smooth.chunks_exact(4).map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect();
    let l = levels.clamp(2, 16) as f32 - 1.0;
    let mut px = img.px.clone();
    let at = |x: usize, y: usize| lum[y.min(h - 1) * w + x.min(w - 1)];
    for y in 0..h { for x in 0..w {
        let o = (y * w + x) * 4;
        // نقسم السطوع لدرجات ونحافظ على الصبغة
        let v = lum[y * w + x].max(1.0);
        let q = ((v / 255.0 * l).round() / l * 255.0).max(12.0);
        let (xm, ym) = (x.saturating_sub(1), y.saturating_sub(1));
        let gx = at(x + 1, ym) + 2.0 * at(x + 1, y) + at(x + 1, y + 1) - at(xm, ym) - 2.0 * at(xm, y) - at(xm, y + 1);
        let gy = at(xm, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1) - at(xm, ym) - 2.0 * at(x, ym) - at(x + 1, ym);
        let ink = ((gx.hypot(gy) - (260.0 - edge.clamp(0.0, 1.0) * 210.0)) / 60.0).clamp(0.0, 1.0);
        for c in 0..3 { px[o + c] = ((smooth[o + c] as f32 * q / v).min(255.0) * (1.0 - ink) + 22.0 * ink).round() as u8; }
    } }
    Rgba { w: img.w, h: img.h, px }
}
