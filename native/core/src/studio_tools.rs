//! أدوات الاستوديو: لوحة الألوان المرتبطة، تنظيف الرسومات، ومنظف الرسومات الممسوحة.
use crate::model::*;
use crate::raster::Rgba;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// ───────────── لوحة الألوان المرتبطة ─────────────

/// لون بمعرّف ثابت: كل خط أو تعبئة مربوطة بيه تتغير من يتغير.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Swatch { pub id: u32, pub name: String, pub color: u32 }

const KEY: &str = "linked_palette";

pub fn swatches(doc: &Document) -> Vec<Swatch> { doc.meta.get(KEY).and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default() }
fn store(doc: &mut Document, v: &[Swatch]) { doc.meta.insert(KEY.into(), serde_json::to_string(v).unwrap_or_default()); }

fn strokes(doc: &mut Document) -> impl Iterator<Item = &mut Stroke> { doc.layers.iter_mut().flat_map(|l| l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut())) }

/// يربط كل خط/تعبئة لونها مثل لون العينة (وبعدها ما مربوطة بغيرها).
fn adopt(doc: &mut Document, w: &Swatch) {
    for s in strokes(doc) {
        let (line, fill) = (s.color == w.color, s.fill == Some(w.color));
        if !line && !fill { continue; }
        let p = s.plus.get_or_insert_with(Default::default);
        if line && p.link_line == 0 { p.link_line = w.id; }
        if fill && p.link_fill == 0 { p.link_fill = w.id; }
    }
}

pub fn add(doc: &mut Document, name: &str, color: u32) -> u32 {
    let mut v = swatches(doc);
    let id = v.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let w = Swatch { id, name: if name.trim().is_empty() { format!("لون {id}") } else { name.trim().into() }, color };
    adopt(doc, &w);
    v.push(w);
    store(doc, &v);
    id
}

/// يسجل كل ألوان المشروع باللوحة (الأكثر استعمالاً أول). يرجع كم لون انضاف.
pub fn auto(doc: &mut Document, limit: usize) -> usize {
    let have: BTreeSet<u32> = swatches(doc).iter().map(|s| s.color).collect();
    let mut count: BTreeMap<u32, usize> = BTreeMap::new();
    for s in strokes(doc) {
        if s.color >> 24 > 0 { *count.entry(s.color).or_default() += 1; }
        if let Some(f) = s.fill.filter(|f| f >> 24 > 0) { *count.entry(f).or_default() += 1; }
    }
    let mut v: Vec<(u32, usize)> = count.into_iter().filter(|(c, _)| !have.contains(c)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(limit);
    for (c, _) in &v { add(doc, "", *c); }
    v.len()
}

/// يغير لون العينة بكل الطبقات وكل الإطارات. الرسم الجديد المرسوم بنفس اللون القديم يتغير وينربط هم.
pub fn set(doc: &mut Document, id: u32, color: u32) -> Result<usize, String> {
    let mut v = swatches(doc);
    let w = v.iter_mut().find(|s| s.id == id).ok_or("اللون مو موجود باللوحة")?;
    adopt(doc, &w.clone());
    w.color = color;
    let mut n = 0;
    for s in strokes(doc) {
        let Some(p) = s.plus.as_ref() else { continue };
        let (line, fill) = (p.link_line == id, p.link_fill == id);
        let mut hit = false;
        if line && s.color != color { s.color = color; hit = true; }
        if fill && s.fill.is_some_and(|f| f != color) { s.fill = Some(color); hit = true; }
        n += hit as usize;
    }
    store(doc, &v);
    Ok(n)
}

pub fn rename(doc: &mut Document, id: u32, name: &str) -> Result<(), String> {
    let mut v = swatches(doc);
    v.iter_mut().find(|s| s.id == id).ok_or("اللون مو موجود باللوحة")?.name = name.trim().into();
    store(doc, &v);
    Ok(())
}

/// يشيل العينة ويفك ربطها (الألوان تبقى مثل ما هي).
pub fn remove(doc: &mut Document, id: u32) {
    let v: Vec<Swatch> = swatches(doc).into_iter().filter(|s| s.id != id).collect();
    for s in strokes(doc) {
        if let Some(p) = s.plus.as_mut() { if p.link_line == id { p.link_line = 0; } if p.link_fill == id { p.link_fill = 0; } }
    }
    store(doc, &v);
}

/// يلون خطوط محددة بعينة ويربطها. target: line أو fill.
pub fn apply(doc: &mut Document, id: u32, ids: &BTreeSet<Id>, fill: bool) -> Result<usize, String> {
    let color = swatches(doc).iter().find(|s| s.id == id).ok_or("اللون مو موجود باللوحة")?.color;
    let mut n = 0;
    for s in strokes(doc).filter(|s| ids.contains(&s.id)) {
        if fill { s.fill = Some(color); s.plus.get_or_insert_with(Default::default).link_fill = id; }
        else { s.color = color; s.plus.get_or_insert_with(Default::default).link_line = id; }
        n += 1;
    }
    Ok(n)
}

// ───────────── تنظيف الرسومات ─────────────

#[derive(Clone, Copy, Debug)]
pub struct Clean {
    /// خط مفتوح أقصر من هذا = غبار.
    pub dust: f32,
    /// ذيل زايد بعد تقاطع، أو شعيرة طالعة من خط، أقصر من هذا تنشال.
    pub hair: f32,
    /// فتحة أصغر من هذا تنسد.
    pub gap: f32,
}

#[derive(Default, Debug, Serialize)]
pub struct Cleaned { pub dust: usize, pub hairs: usize, pub trimmed: usize, pub closed: usize }

fn len(p: &[Pt]) -> f32 { p.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum() }

/// تقاطع قطعتين: موضعه على الأولى 0..1.
fn cross(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<f32> {
    let (r, s) = ((b.x - a.x, b.y - a.y), (d.x - c.x, d.y - c.y));
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-6 { return None; }
    let q = (c.x - a.x, c.y - a.y);
    let (t, u) = ((q.0 * s.1 - q.1 * s.0) / den, (q.0 * r.1 - q.1 * r.0) / den);
    (t >= 0.0 && t <= 1.0 && u >= 0.0 && u <= 1.0).then_some(t)
}

/// أقرب نقطة من p على الخط: (المسافة، النقطة).
fn near(p: Pt, line: &[Pt]) -> (f32, Pt) {
    let mut best = (f32::MAX, p);
    for w in line.windows(2) {
        let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
        let t = (((p.x - w[0].x) * dx + (p.y - w[0].y) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
        let q = Pt { x: w[0].x + dx * t, y: w[0].y + dy * t, p: p.p };
        let d = (p.x - q.x).hypot(p.y - q.y);
        if d < best.0 { best = (d, q); }
    }
    best
}

/// خط نگدر نعدل نقاطه: بلا تصحيح مفاصل ولا حركة شكل مربوطة بعدد النقاط.
fn editable(s: &Stroke, locked: &BTreeSet<Id>) -> bool { s.joints.is_none() && !s.closed && s.points.len() >= 2 && !locked.contains(&s.id) }

/// يقص طرف الخط من آخره إذا يتجاوز تقاطع بأقل من `hair`.
fn trim_tail(s: &mut Stroke, others: &[Vec<Pt>], hair: f32) -> bool {
    let n = s.points.len();
    let mut run = 0.0;
    for i in (0..n - 1).rev() {
        let (a, b) = (s.points[i], s.points[i + 1]);
        let seg = (b.x - a.x).hypot(b.y - a.y);
        let hit = others.iter().flat_map(|o| o.windows(2)).filter_map(|w| cross(a, b, w[0], w[1])).fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.max(t))));
        if let Some(t) = hit {
            let tail = run + seg * (1.0 - t);
            // الباقي لازم يكون أطول من الذيل، وإلا هي شعيرة كاملة (تنشال بالخطوة الجاية)
            if tail > 0.3 && tail <= hair && len(&s.points[..=i]) + seg * t > tail {
                s.points[i + 1] = Pt { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, p: b.p };
                s.points.truncate(i + 2);
                if let Some(k) = s.skin.as_mut() { k.truncate(i + 2); }
                return true;
            }
            return false;
        }
        run += seg;
        if run > hair { return false; }
    }
    false
}

fn flip(s: &mut Stroke) { s.points.reverse(); if let Some(k) = s.skin.as_mut() { k.reverse(); } }

/// ينظف خلية رسم وحدة.
pub fn clean_strokes(v: &mut Vec<Stroke>, k: Clean, locked: &BTreeSet<Id>, out: &mut Cleaned) {
    // 1) الغبار: نقاط وشخطات زغيرة مفتوحة بلا تعبئة
    let before = v.len();
    v.retain(|s| locked.contains(&s.id) || s.fill.is_some() || s.closed || len(&s.points) >= k.dust);
    out.dust += before - v.len();
    // 2) ذيول زايدة بعد التقاطع (من الطرفين)
    if k.hair > 0.0 {
        for i in 0..v.len() {
            if !editable(&v[i], locked) { continue; }
            let others: Vec<Vec<Pt>> = v.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, s)| s.points.clone()).collect();
            let mut s = v[i].clone();
            let mut hit = trim_tail(&mut s, &others, k.hair);
            flip(&mut s);
            hit |= trim_tail(&mut s, &others, k.hair);
            flip(&mut s);
            if hit { out.trimmed += 1; v[i] = s; }
        }
        // 3) شعيرات: خط قصير طرف منه لاصق بخط والطرف الثاني سايب
        let mut gone = BTreeSet::new();
        for (i, s) in v.iter().enumerate() {
            if !editable(s, locked) || s.fill.is_some() || len(&s.points) >= k.hair { continue; }
            let touch = |p: Pt| v.iter().enumerate().any(|(j, o)| j != i && len(&o.points) >= k.hair && near(p, &o.points).0 <= o.width.max(2.0));
            if touch(s.points[0]) != touch(*s.points.last().unwrap()) { gone.insert(i); }
        }
        out.hairs += gone.len();
        let mut i = 0;
        v.retain(|_| { i += 1; !gone.contains(&(i - 1)) });
    }
    // 4) سد الفتحات: طرف سايب يمتد لأقرب خط، أو يلتقي بطرفه الثاني
    if k.gap > 0.0 {
        for i in 0..v.len() {
            if !editable(&v[i], locked) { continue; }
            for _end in 0..2 {
                flip(&mut v[i]);
                let tip = *v[i].points.last().unwrap();
                let mut best: Option<(f32, Pt)> = None;
                for (j, o) in v.iter().enumerate() {
                    let (d, q) = if j == i {
                        let first = o.points[0];
                        if len(&o.points) <= k.gap * 4.0 { continue; }
                        ((tip.x - first.x).hypot(tip.y - first.y), first)
                    } else { near(tip, &o.points) };
                    if best.map_or(true, |b| d < b.0) { best = Some((d, q)); }
                }
                // d صغيرة جداً = هو أصلاً لاصق
                if let Some((d, q)) = best.filter(|b| b.0 > 0.6 && b.0 <= k.gap) {
                    let _ = d;
                    let s = &mut v[i];
                    s.points.push(Pt { x: q.x, y: q.y, p: tip.p });
                    if let Some(w) = s.skin.as_mut() { if let Some(l) = w.last().cloned() { w.push(l); } }
                    out.closed += 1;
                }
            }
        }
    }
}

/// الخطوط الي حركتها مربوطة بعدد نقاطها (العظام الذكية) ما تنعدل.
pub fn frozen(doc: &Document) -> BTreeSet<Id> {
    doc.smart_bones.iter().flat_map(|b| b.samples.iter().flat_map(|s| s.points.iter().map(|p| p.0))).collect()
}

// ───────────── منظف الرسومات الممسوحة ─────────────

/// صورة رسم على ورق → قلم فقط على خلفية شفافة.
/// `level` 0..1: قليل = يحتفظ حتى بالخطوط الخفيفة، عالي = بس الغامقة. `dark` يغمق الخطوط الباقية.
pub fn clean_scan(img: &Rgba, level: f32, dark: bool, speck: usize) -> Rgba {
    let (w, h) = (img.w as usize, img.h as usize);
    let lum: Vec<f32> = img.px.chunks_exact(4).map(|p| {
        let a = p[3] as f32 / 255.0;
        (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) * a + 255.0 * (1.0 - a)
    }).collect();
    // بياض الورقة محلياً (يشيل الظل والرمادي غير المتساوي): أفتح قيمة بكل مربع، منعمة
    let cell = (w.max(h) / 60).max(12);
    let (gw, gh) = (w.div_ceil(cell), h.div_ceil(cell));
    let mut paper = vec![0f32; gw * gh];
    for gy in 0..gh { for gx in 0..gw {
        let mut hist = [0u32; 256];
        let mut n = 0;
        for y in gy * cell..((gy + 1) * cell).min(h) { for x in gx * cell..((gx + 1) * cell).min(w) { hist[lum[y * w + x].round().clamp(0.0, 255.0) as usize] += 1; n += 1; } }
        let mut acc = 0;
        let mut v = 255;
        for t in (0..256).rev() { acc += hist[t]; if acc * 10 >= n * 3 { v = t; break; } }
        paper[gy * gw + gx] = v as f32;
    } }
    let at = |gx: usize, gy: usize| paper[gy.min(gh - 1) * gw + gx.min(gw - 1)];
    let lo = 10.0 + level.clamp(0.0, 1.0) * 70.0;
    let hi = lo + 45.0;
    let mut alpha = vec![0f32; w * h];
    for y in 0..h { for x in 0..w {
        let (fx, fy) = ((x as f32 / cell as f32 - 0.5).max(0.0), (y as f32 / cell as f32 - 0.5).max(0.0));
        let (ix, iy) = (fx as usize, fy as usize);
        let (tx, ty) = (fx - ix as f32, fy - iy as f32);
        let bg = (at(ix, iy) * (1.0 - tx) + at(ix + 1, iy) * tx) * (1.0 - ty) + (at(ix, iy + 1) * (1.0 - tx) + at(ix + 1, iy + 1) * tx) * ty;
        alpha[y * w + x] = ((bg - lum[y * w + x] - lo) / (hi - lo)).clamp(0.0, 1.0);
    } }
    // غبار: بقع متصلة أصغر من speck بكسل
    if speck > 0 {
        let mut seen = vec![false; w * h];
        let mut stack = vec![];
        let mut blob = vec![];
        for start in 0..w * h {
            if seen[start] || alpha[start] <= 0.0 { continue; }
            seen[start] = true;
            stack.push(start);
            blob.clear();
            while let Some(i) = stack.pop() {
                blob.push(i);
                let (x, y) = (i % w, i / w);
                for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) { for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let j = ny * w + nx;
                    if !seen[j] && alpha[j] > 0.0 { seen[j] = true; stack.push(j); }
                } }
            }
            if blob.len() < speck { for &i in &blob { alpha[i] = 0.0; } }
        }
    }
    let mut px = vec![0u8; w * h * 4];
    for i in 0..w * h {
        if alpha[i] <= 0.0 { continue; }
        let g = if dark { 24 } else { lum[i].min(150.0) as u8 };
        let a = if dark { (alpha[i] * 1.6).min(1.0) } else { alpha[i] };
        px[i * 4..i * 4 + 4].copy_from_slice(&[g, g, g, (a * 255.0).round() as u8]);
    }
    Rgba { w: img.w, h: img.h, px }
}
