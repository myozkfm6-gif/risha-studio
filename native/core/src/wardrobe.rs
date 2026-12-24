//! خزانة الشخصية: ألوانها وملابسها. تبديل لون يبدل كل درجاته (الظل والإضاءة)، والطقم ينحفظ وينلبس بضغطة.
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

type Hsv = (f32, f32, f32);
fn hsv(c: u32) -> Hsv {
    let (r, g, b) = ((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b)); let d = mx - mn;
    let h = if d < 1e-5 { 0.0 } else if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h * 60.0, if mx > 0.0 { d / mx } else { 0.0 }, mx)
}
fn rgb(a: u32, (h, s, v): Hsv) -> u32 {
    let h = h.rem_euclid(360.0) / 60.0; let c = v * s; let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs()); let m = v - c;
    let (r, g, b) = match h as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let q = |t: f32| ((t + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    a & 0xFF000000 | q(r) << 16 | q(g) << 8 | q(b)
}
fn gray(c: Hsv) -> bool { c.1 < 0.12 || c.2 < 0.12 }
/// نفس القماش بدرجة ثانية؟
fn kin(a: Hsv, b: Hsv) -> bool {
    if gray(a) != gray(b) { return false; }
    if gray(a) { return (a.2 - b.2).abs() < 0.16; }
    let d = (a.0 - b.0).abs(); d.min(360.0 - d) < 14.0 && (a.1 - b.1).abs() < 0.3 && (a.2 - b.2).abs() < 0.32
}
/// لون القماش الجديد لنفس الدرجة: الظل يبقى ظل والمضوي مضوي.
fn dye(c: u32, from: Hsv, to: Hsv) -> u32 {
    let x = hsv(c);
    let v = if from.2 > 0.02 { to.2 * (x.2 / from.2) } else { to.2 + x.2 - from.2 };
    let s = if from.1 > 0.12 { to.1 * (x.1 / from.1).clamp(0.4, 1.8) } else { to.1 };
    rgb(c, (to.0 + if gray(from) { 0.0 } else { let d = x.0 - from.0; d - 360.0 * (d / 360.0).round() }, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0)))
}

/// طبقات شخصية (كل المشهد إذا وحدة بس).
fn layers(doc: &Document, who: Option<&str>) -> Result<BTreeSet<Id>, String> {
    let bones = crate::cast::bones_of(doc, who)?;
    Ok(doc.layers.iter().filter(|l| { let i = crate::intel::layer_influence(l).0; match &bones { Some(b) => i.iter().any(|x| b.contains(x)), None => !i.is_empty() || doc.bones.is_empty() } }).map(|l| l.id).collect())
}

#[derive(Clone, Debug, Serialize)]
pub struct Cloth { pub color: u32, pub share: f32, pub shades: usize }

/// ألوان التعبئة الرئيسية مجمعة (كل لون وياه درجاته)، الأوسع أولاً.
pub fn palette(doc: &Document, who: Option<&str>) -> Result<Vec<Cloth>, String> {
    let mine = layers(doc, who)?;
    let pose = crate::anim::evaluate(doc, 0.0);
    let mut area: HashMap<u32, f32> = HashMap::new();
    for (i, l) in doc.layers.iter().enumerate() {
        if !mine.contains(&l.id) || !l.visible || pose.layer_opacity[i] <= 0.0 { continue; }
        for s in l.cells.first().into_iter().flat_map(|c| c.strokes.iter()) {
            let Some(f) = s.fill.filter(|f| f >> 24 > 40) else { continue };
            let p = &s.points; let mut a = 0.0; for k in 0..p.len() { let q = &p[(k + 1) % p.len()]; a += p[k].x * q.y - q.x * p[k].y; }
            *area.entry(f | 0xFF000000).or_default() += (a * 0.5).abs();
        }
    }
    let total: f32 = area.values().sum::<f32>().max(1.0);
    let mut v: Vec<(u32, f32)> = area.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut out: Vec<Cloth> = vec![];
    for (c, a) in v { match out.iter_mut().find(|o| kin(hsv(o.color), hsv(c))) { Some(o) => { o.share += a / total; o.shades += 1; } None => out.push(Cloth { color: c, share: a / total, shades: 1 }) } }
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    out.truncate(16);
    Ok(out)
}

/// يبدل لون (وكل درجاته) على الشخصية، حتى الألوان الي تتغير بالعظام الذكية. يرجع عدد الأشكال.
pub fn swap(doc: &mut Document, who: Option<&str>, from: u32, to: u32) -> Result<usize, String> {
    let mine = layers(doc, who)?;
    let (a, b) = (hsv(from), hsv(to));
    let f = |c: u32| if c >> 24 > 0 && kin(a, hsv(c)) { dye(c, a, b) } else { c };
    // أبيض أو أسود أو رمادي: الوجه (أسنان، عيون، حواجب) يبقى مثل ما هو
    let face: BTreeSet<Id> = if !gray(a) { Default::default() } else {
        let h = crate::cast::with(doc, who, |d| crate::perform::Puppet::build(d, 0.0, true).head).ok().flatten();
        let mut head: BTreeSet<Id> = h.into_iter().collect();
        loop { let k = head.len(); for b in &doc.bones { if b.parent.is_some_and(|p| head.contains(&p)) { head.insert(b.id); } } if head.len() == k { break; } }
        doc.layers.iter().filter(|l| { let i = crate::intel::layer_influence(l).0; !i.is_empty() && i.iter().all(|b| head.contains(b)) }).map(|l| l.id).collect()
    };
    let ink = gray(a) && a.2 < 0.16;
    let mut n = 0; let mut ids: BTreeSet<Id> = BTreeSet::new();
    for l in doc.layers.iter_mut().filter(|l| mine.contains(&l.id) && !face.contains(&l.id)) {
        for s in l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()) {
            ids.insert(s.id);
            let old = s.paint(); let new: Vec<u32> = old.iter().enumerate().map(|(i, c)| if i == 1 && s.fill.is_none() || i == 0 && ink && s.fill.is_some() { *c } else { f(*c) }).collect();
            if new != old { s.set_paint(&new); n += 1; }
        }
    }
    for p in doc.smart_bones.iter_mut().flat_map(|s| s.paint.iter_mut()).filter(|p| ids.contains(&p.0)) { for (_, v) in p.1.iter_mut() { for c in v.iter_mut() { *c = f(*c); } } }
    if n == 0 { return Err("هاللون مو موجود على الشخصية".into()); }
    Ok(n)
}

/// طقم محفوظ: ألوان كل شكل، والطبقات الظاهرة (قميص ثاني، نظارة...).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outfit { pub name: String, pub paint: BTreeMap<Id, Vec<u32>>, pub show: BTreeMap<Id, bool>, #[serde(default)] pub colors: Vec<u32> }

pub fn save(doc: &Document, who: Option<&str>, name: &str) -> Result<Outfit, String> {
    let mine = layers(doc, who)?;
    if mine.is_empty() { return Err("ماكو شخصية بالمشهد".into()); }
    let ls: Vec<&Layer> = doc.layers.iter().filter(|l| mine.contains(&l.id)).collect();
    Ok(Outfit { name: name.into(), paint: ls.iter().flat_map(|l| l.cells.iter()).flat_map(|c| c.strokes.iter()).map(|s| (s.id, s.paint())).collect(), show: ls.iter().map(|l| (l.id, l.visible)).collect(),
        colors: palette(doc, who)?.into_iter().take(5).map(|c| c.color).collect() })
}
pub fn wear(doc: &mut Document, o: &Outfit) -> Result<usize, String> {
    let mut n = 0;
    for l in &mut doc.layers {
        if let Some(v) = o.show.get(&l.id) { l.visible = *v; }
        for s in l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()) { if let Some(p) = o.paint.get(&s.id) { let now = s.paint(); if now.len() == p.len() && now != *p { s.set_paint(p); n += 1; } } }
    }
    Ok(n)
}
