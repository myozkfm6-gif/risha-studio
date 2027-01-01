//! ميزات الدفعة الجديدة (1 كانون الثاني 2027). كل إعداداتها محفوظة بـ`meta["more"]` حتى
//! المشاريع القديمة ما تتأثر، والرسم الأصلي ما يتغير إلا بالأوامر الصريحة (وينرجع بالتراجع).
use crate::anim::{Local, Pose};
use crate::geom::Affine;
use crate::model::*;
use crate::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct More {
    /// (1) تدرج لون على طول الخط: معرف الخط ← ألوان.
    #[serde(default)] pub line_grad: BTreeMap<Id, Vec<u32>>,
    /// (7) أشكال فرش مستوردة (مضلعات بمربع ‎-0.5..0.5‎).
    #[serde(default)] pub stamps: Vec<Stamp>,
    /// (15) تعليم المفاتيح: 1 رئيسي، 2 بيني، 3 تفصيلي.
    #[serde(default)] pub key_tags: BTreeMap<u32, u8>,
    /// (17) طبقات يتحول رسمها بنعومة بين رسمتين.
    #[serde(default)] pub morph: BTreeSet<Id>,
    /// (18) مطة الحركة السريعة لكل طبقة (القوة).
    #[serde(default)] pub smear: BTreeMap<Id, f32>,
    /// (19) منحني الزمن: [إطار معروض، إطار مصدر].
    #[serde(default)] pub remap: Vec<[f32; 2]>,
    /// (21) عظمة تتحكم بموقع أو حجم عظمة ثانية.
    #[serde(default)] pub drivers: Vec<Driver>,
    /// (23) تغيير أبو العظمة ويا الوقت: العظمة ← [(إطار، الأب أو 0 = الأصلي)].
    #[serde(default)] pub reparent: BTreeMap<Id, Vec<(u32, Id)>>,
    /// (24) اهتزاز موقع وحجم.
    #[serde(default)] pub bounce: Vec<Bounce>,
    /// (25) لصق طبقتين.
    #[serde(default)] pub glue: Vec<Glue>,
    /// (26) أشكال مزج بمنزلقات.
    #[serde(default)] pub blends: Vec<BlendShape>,
    /// (32) أحداث على الخط الزمني (غبار).
    #[serde(default)] pub events: Vec<Event>,
    /// (33) آلة حالات للألعاب.
    #[serde(default)] pub states: Vec<State>,
    /// (39، 40) ضوء وضوء حافة.
    #[serde(default)] pub light: Option<Light>,
    /// (41) طبقات إلها ظل تلامس تحتها، وقوته.
    #[serde(default)] pub contact: BTreeSet<Id>,
    /// (42) ضباب هوائي حسب العمق: لون وقوة لكل 1000 بكسل.
    #[serde(default)] pub fog: Option<(u32, f32)>,
    /// (43) عمق الميدان: بعد التركيز وقوة التغويش.
    #[serde(default)] pub dof: Option<(f32, f32)>,
    /// (44) تموج: سعة، طول موجة، سرعة.
    #[serde(default)] pub wave: BTreeMap<Id, [f32; 3]>,
    /// (57) ألوان الطبقات.
    #[serde(default)] pub colors: BTreeMap<Id, u32>,
    /// (58) ملاحظات على الطبقات، والمفتاح 0 = ملاحظة المشهد.
    #[serde(default)] pub notes: BTreeMap<Id, String>,
    /// (59) قفل الخط الزمني.
    #[serde(default)] pub locked_time: bool,
    /// (47) لوحة القصة.
    #[serde(default)] pub board: Vec<Panel>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Panel { pub frame: u32, pub seconds: f32, #[serde(default)] pub action: String, #[serde(default)] pub dialog: String }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stamp { pub name: String, pub pts: Vec<[f32; 2]> }
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Driver { pub src: Id, pub dst: Id, pub prop: u8, pub ratio: f32 }
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bounce { pub bone: Id, pub stiff: f32, pub damp: f32, pub scale: bool }
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Glue { pub a: Id, pub b: Id, pub radius: f32 }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BlendShape {
    pub name: String,
    pub layer: Id,
    /// معرف الخط ← مواقع النقاط بالشكل الهدف.
    pub target: BTreeMap<Id, Vec<[f32; 2]>>,
    /// [إطار، قيمة 0..1].
    #[serde(default)] pub keys: Vec<[f32; 2]>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Event { pub frame: u32, pub x: f32, pub y: f32, pub size: f32 }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct State { pub name: String, pub from: u32, pub to: u32, pub looped: bool, #[serde(default)] pub next: Vec<String> }
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Light { pub angle: f32, pub strength: f32, pub color: u32, pub rim: f32, pub rim_color: u32 }

pub const LOCKED: &str = "الخط الزمني مقفول (افتح القفل من «ميزات إضافية»)";

pub fn read(doc: &Document) -> More { doc.meta.get("more").and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default() }
pub fn write(doc: &mut Document, m: &More) {
    if *m == More::default() { doc.meta.remove("more"); } else { doc.meta.insert("more".into(), serde_json::to_string(m).unwrap_or_default()); }
}

// ───────────── أدوات ─────────────

fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// قيمة من مفاتيح [إطار، قيمة] مرتبة.
pub fn at(keys: &[[f32; 2]], frame: f32) -> Option<f32> {
    let first = keys.first()?;
    if frame <= first[0] { return Some(first[1]); }
    for w in keys.windows(2) {
        if frame <= w[1][0] { return Some(lerp(w[0][1], w[1][1], (frame - w[0][0]) / (w[1][0] - w[0][0]).max(1e-6))); }
    }
    keys.last().map(|k| k[1])
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| (lerp(((a >> s) & 255) as f32, ((b >> s) & 255) as f32, t).round() as u32) << s;
    ch(24) | ch(16) | ch(8) | ch(0)
}

/// لون من قائمة ألوان على الموضع 0..1.
pub fn ramp(colors: &[u32], t: f32) -> u32 {
    if colors.len() < 2 { return colors.first().copied().unwrap_or(0xFF000000); }
    let x = t.clamp(0.0, 1.0) * (colors.len() - 1) as f32;
    let i = (x as usize).min(colors.len() - 2);
    mix(colors[i], colors[i + 1], x - i as f32)
}

impl More {
    /// (19) الإطار المصدر للإطار المعروض.
    pub fn time(&self, frame: f32) -> f32 { if frame < 0.0 { frame } else { at(&self.remap, frame).map_or(frame, |f| f.max(0.0)) } }

    /// (17، 26) خطوط الخلية بعد التحول بين الرسمتين وأشكال المزج. `None` = بدون تغيير.
    pub fn shaped(&self, layer: Id, src: &Layer, ci: usize, frame: f32) -> Option<Vec<Stroke>> {
        let morph = self.morph.contains(&layer);
        let blends: Vec<(&BlendShape, f32)> = self.blends.iter().filter(|b| b.layer == layer)
            .filter_map(|b| at(&b.keys, frame).filter(|v| *v > 0.001).map(|v| (b, v))).collect();
        if !morph && blends.is_empty() { return None; }
        let cell = &src.cells[ci];
        let mut out = cell.strokes.clone();
        if morph {
            if let Some(next) = src.cells.iter().filter(|c| c.frame > cell.frame).min_by_key(|c| c.frame) {
                let t = ((frame - cell.frame as f32) / (next.frame - cell.frame) as f32).clamp(0.0, 1.0);
                if t > 0.0 && next.strokes.len() == out.len() {
                    for (a, b) in out.iter_mut().zip(&next.strokes) { morph_stroke(a, b, t); }
                }
            }
        }
        for (b, v) in blends {
            for s in out.iter_mut() {
                let Some(to) = b.target.get(&s.id).filter(|t| t.len() == s.points.len()) else { continue };
                for (p, q) in s.points.iter_mut().zip(to) { p.x = lerp(p.x, q[0], v); p.y = lerp(p.y, q[1], v); }
            }
        }
        Some(out)
    }

    /// (44) تموج النقاط بعد وضعها.
    pub fn ripple(&self, layer: Id, frame: f32, pts: &mut [(f32, f32, f32)]) {
        let Some(&[amp, len, speed]) = self.wave.get(&layer) else { return };
        let k = std::f32::consts::TAU / len.max(4.0);
        for p in pts.iter_mut() {
            let ph = frame * speed * 0.2;
            p.0 += (p.1 * k + ph).sin() * amp * 0.5;
            p.1 += (p.0 * k - ph).sin() * amp;
        }
    }

    /// (42) لون بعد الضباب حسب العمق.
    pub fn fogged(&self, color: u32, z: f32) -> u32 {
        match self.fog {
            Some((c, per)) if z > 0.0 => (mix(color, c, (z / 1000.0 * per).min(1.0)) & 0x00FF_FFFF) | (color & 0xFF00_0000),
            _ => color,
        }
    }
}

/// يحوّل خط لخط: نفس عدد النقاط مباشرة، وإلا نعيد توزيع نقاط الهدف على طوله.
fn morph_stroke(a: &mut Stroke, b: &Stroke, t: f32) {
    let to = resample(&b.points, a.points.len());
    for (p, q) in a.points.iter_mut().zip(to) { p.x = lerp(p.x, q.x, t); p.y = lerp(p.y, q.y, t); p.p = lerp(p.p, q.p, t); }
    a.width = lerp(a.width, b.width, t);
    a.color = mix(a.color, b.color, t);
    if let (Some(x), Some(y)) = (a.fill, b.fill) { a.fill = Some(mix(x, y, t)); }
}

pub fn resample(pts: &[Pt], n: usize) -> Vec<Pt> {
    if pts.len() == n || pts.len() < 2 || n < 2 { return (0..n).map(|i| pts.get(i.min(pts.len().saturating_sub(1))).copied().unwrap_or(Pt { x: 0.0, y: 0.0, p: 1.0 })).collect(); }
    let mut len = vec![0.0f32];
    for w in pts.windows(2) { len.push(len.last().unwrap() + (w[1].x - w[0].x).hypot(w[1].y - w[0].y)); }
    let total = *len.last().unwrap();
    let mut j = 0;
    (0..n).map(|i| {
        let d = total * i as f32 / (n - 1) as f32;
        while j + 2 < pts.len() && len[j + 1] < d { j += 1; }
        let u = ((d - len[j]) / (len[j + 1] - len[j]).max(1e-6)).clamp(0.0, 1.0);
        Pt { x: lerp(pts[j].x, pts[j + 1].x, u), y: lerp(pts[j].y, pts[j + 1].y, u), p: lerp(pts[j].p, pts[j + 1].p, u) }
    }).collect()
}

// ───────────── وضعية العظام (21، 23، 24) ─────────────

fn decompose(m: &Affine) -> Local {
    let sx = m.a.hypot(m.b);
    let rot = m.b.atan2(m.a);
    let sy = if sx > 1e-6 { m.det() / sx } else { 1.0 };
    Local { x: m.tx, y: m.ty, rot, sx, sy }
}

/// تنطبق على الوضعية بعد المفاتيح والفيزياء.
pub fn pose(doc: &Document, frame: f32, pose: &mut Pose) {
    if !doc.meta.contains_key("more") { return; }
    let m = read(doc);
    for d in &m.drivers {
        let (Some(si), Some(di)) = (doc.bone_index(d.src), doc.bone_index(d.dst)) else { continue };
        let turn = pose.locals[si].rot - doc.bones[si].rot;
        let l = &mut pose.locals[di];
        match d.prop {
            0 => l.x += turn * d.ratio,
            1 => l.y += turn * d.ratio,
            _ => { let k = (1.0 + turn * d.ratio).clamp(0.01, 20.0); l.sx *= k; l.sy *= k; }
        }
    }
    for b in &m.bounce {
        let Some(i) = doc.bone_index(b.bone) else { continue };
        bounce(doc, b, i, frame, pose);
    }
    for (&bone, keys) in &m.reparent {
        let Some(i) = doc.bone_index(bone) else { continue };
        let Some(&(since, parent)) = keys.iter().filter(|k| k.0 as f32 <= frame).max_by_key(|k| k.0) else { continue };
        let Some(pi) = doc.bone_index(parent) else { continue };
        if parent == bone || !crate::rig::can_parent(doc, bone, Some(parent)) { continue; }
        // نحفظ مكان العظمة نسبة للأب الجديد لحظة التبديل، وبعدها تمشي وياه
        let then = crate::anim::evaluate_keys(doc, since as f32);
        let w0 = crate::rig::world(doc, &then.locals);
        let Some(inv) = w0[pi].invert() else { continue };
        let rel = inv.mul(&w0[i]);
        let now = crate::rig::world(doc, &pose.locals);
        let target = now[pi].mul(&rel);
        let own = doc.bones[i].parent.and_then(|p| doc.bone_index(p)).map_or(Affine::IDENTITY, |p| now[p]);
        if let Some(inv) = own.invert() { pose.locals[i] = decompose(&inv.mul(&target)); }
    }
}

/// نابض على موقع أو حجم العظمة: يلحق الحركة ويتجاوزها شوية (خدود وبطن). ينحسب من آخر 48 إطار.
fn bounce(doc: &Document, b: &Bounce, i: usize, frame: f32, pose: &mut Pose) {
    let bone = doc.bones[i].id;
    // حركة العظمة الي تهز: موقع أبوها بالعالم بكل إطار
    let probe = |f: f32| {
        let p = crate::anim::evaluate_keys(doc, f);
        let w = crate::rig::world(doc, &p.locals);
        let at = doc.bone_index(bone).map_or(Affine::IDENTITY, |k| w[k]);
        (at.tx, at.ty)
    };
    let end = frame.max(0.0).floor() as i32;
    let start = (end - 48).max(0);
    let mut pos = probe(start as f32);
    let mut vel = (0.0f32, 0.0f32);
    let mut target = pos;
    for f in start + 1..=end {
        target = probe(f as f32);
        vel.0 = (vel.0 + (target.0 - pos.0) * b.stiff) * (1.0 - b.damp);
        vel.1 = (vel.1 + (target.1 - pos.1) * b.stiff) * (1.0 - b.damp);
        pos = (pos.0 + vel.0, pos.1 + vel.1);
    }
    let lag = (pos.0 - target.0, pos.1 - target.1);
    let w = crate::rig::world(doc, &pose.locals);
    let par = doc.bones[i].parent.and_then(|p| doc.bone_index(p)).map_or(Affine::IDENTITY, |p| w[p]);
    let Some(mut inv) = par.invert() else { return };
    inv.tx = 0.0;
    inv.ty = 0.0;
    let (dx, dy) = inv.apply(lag.0, lag.1);
    let l = &mut pose.locals[i];
    if b.scale {
        let s = (lag.1 / doc.bones[i].length.max(20.0)).clamp(-0.5, 0.5);
        l.sx *= 1.0 + s;
        l.sy *= 1.0 - s;
    } else {
        l.x += dx;
        l.y += dy;
    }
}

// ───────────── أوامر ─────────────

fn f(a: &Value, k: &str) -> Result<f32, String> { a.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).filter(|x| x.is_finite()).ok_or(format!("حقل ناقص: {k}")) }
fn u(a: &Value, k: &str) -> Result<u64, String> { a.get(k).and_then(|x| x.as_u64()).ok_or(format!("حقل ناقص: {k}")) }
fn on(a: &Value, k: &str, d: bool) -> bool { a.get(k).and_then(|x| x.as_bool()).unwrap_or(d) }
fn ids(a: &Value) -> Vec<Id> { a.get("ids").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default() }
fn color(a: &Value, k: &str, d: u32) -> u32 { a.get(k).and_then(|x| x.as_u64()).map_or(d, |x| x as u32) }

fn cell_of<'a>(d: &'a mut Document, layer: Id, frame: f32) -> Result<&'a mut Cell, String> {
    let l = d.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
    if l.locked { return Err("الطبقة مقفلة".into()); }
    let i = Document::cell_index_at(l, frame.max(0.0) as u32).ok_or("ماكو رسمة بهالإطار")?;
    Ok(&mut l.cells[i])
}

/// تقاطعات قطعتين: موضعها على الأولى (0..1) ونقطتها.
fn cross(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<(f32, f32, f32)> {
    let (r, s) = ((b.x - a.x, b.y - a.y), (d.x - c.x, d.y - c.y));
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-9 { return None; }
    let t = ((c.x - a.x) * s.1 - (c.y - a.y) * s.0) / den;
    let v = ((c.x - a.x) * r.1 - (c.y - a.y) * r.0) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&v)).then(|| (t, a.x + r.0 * t, a.y + r.1 * t))
}

/// كل تقاطعات خط ويا خطوط ثانية: (موضع على الخط بوحدة القطع، رقم الخط الثاني، x، y).
fn crossings(strokes: &[Stroke], k: usize) -> Vec<(f32, usize, f32, f32)> {
    let mut out = vec![];
    let me = &strokes[k].points;
    for (j, other) in strokes.iter().enumerate() {
        if j == k { continue; }
        for (i, w) in me.windows(2).enumerate() {
            for q in other.points.windows(2) {
                if let Some((t, x, y)) = cross(w[0], w[1], q[0], q[1]) { out.push((i as f32 + t, j, x, y)); }
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn piece(pts: &[Pt], from: (f32, f32, f32), to: (f32, f32, f32)) -> Vec<Pt> {
    let mut out = vec![Pt { x: from.1, y: from.2, p: 1.0 }];
    let (a, b) = (from.0.min(to.0), from.0.max(to.0));
    let mut mid: Vec<Pt> = (a.floor() as usize + 1..=b.floor() as usize).filter(|i| (*i as f32) < b && *i < pts.len()).map(|i| pts[i]).collect();
    if from.0 > to.0 { mid.reverse(); }
    out.extend(mid);
    out.push(Pt { x: to.1, y: to.2, p: 1.0 });
    out
}

/// (10) يقص الأطراف الطالعة بعد آخر تقاطع إذا أقصر من `max`.
pub fn trim_tails(strokes: &mut [Stroke], only: &[Id], max: f32) -> usize {
    let base: Vec<Stroke> = strokes.to_vec();
    let mut n = 0;
    for (k, s) in strokes.iter_mut().enumerate() {
        if s.closed || s.points.len() < 2 || (!only.is_empty() && !only.contains(&s.id)) { continue; }
        let c = crossings(&base, k);
        if c.is_empty() { continue; }
        let len = |p: &[Pt]| p.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum::<f32>();
        let pts = base[k].points.clone();
        let (first, last) = (c[0], c[c.len() - 1]);
        let end = (pts.len() - 1) as f32;
        let head = piece(&pts, (0.0, pts[0].x, pts[0].y), (first.0, first.2, first.3));
        let tail = piece(&pts, (last.0, last.2, last.3), (end, pts[pts.len() - 1].x, pts[pts.len() - 1].y));
        let cut_head = len(&head) > 0.5 && len(&head) <= max;
        let cut_tail = len(&tail) > 0.5 && len(&tail) <= max && !(cut_head && c.len() == 1);
        if !cut_head && !cut_tail { continue; }
        let from = if cut_head { (first.0, first.2, first.3) } else { (0.0, pts[0].x, pts[0].y) };
        let to = if cut_tail { (last.0, last.2, last.3) } else { (end, pts[pts.len() - 1].x, pts[pts.len() - 1].y) };
        s.points = piece(&pts, from, to);
        s.skin = None;
        s.joints = None;
        n += 1;
    }
    n
}

/// (9) من خطوط متقاطعة يطلع الشكل المسدود الي بينهن: كل خط ينقص بين تقاطعيه ويا جيرانه.
pub fn weld_loop(strokes: &[Stroke]) -> Result<Vec<Pt>, String> {
    if strokes.len() < 2 { return Err("حدد خطين على الأقل متقاطعين".into()); }
    let all: Vec<_> = (0..strokes.len()).map(|k| crossings(strokes, k)).collect();
    // خطين يتقاطعون مرتين (عين مثلاً)
    if strokes.len() == 2 {
        let c = &all[0];
        if c.len() < 2 { return Err("الخطين لازم يتقاطعون مرتين".into()); }
        let (p, q) = (c[0], c[c.len() - 1]);
        let other = &all[1];
        let near = |x: f32, y: f32| other.iter().min_by(|a, b| (a.2 - x).hypot(a.3 - y).total_cmp(&(b.2 - x).hypot(b.3 - y))).map(|v| (v.0, v.2, v.3));
        let (Some(q2), Some(p2)) = (near(q.2, q.3), near(p.2, p.3)) else { return Err("ما لگيت التقاطعين".into()) };
        let mut out = piece(&strokes[0].points, (p.0, p.2, p.3), (q.0, q.2, q.3));
        out.extend(piece(&strokes[1].points, q2, p2).into_iter().skip(1));
        out.pop();
        return Ok(out);
    }
    // حلقة: من الخط الأول نمشي لجار ما زرناه، ونرجع للأول بالآخر
    let mut order = vec![0usize];
    while order.len() < strokes.len() {
        let cur = *order.last().unwrap();
        let next = all[cur].iter().map(|c| c.1).find(|j| !order.contains(j)).ok_or("الخطوط ما تسوي حلقة وحدة")?;
        order.push(next);
    }
    let n = order.len();
    let mut out = vec![];
    for i in 0..n {
        let (k, prev, next) = (order[i], order[(i + n - 1) % n], order[(i + 1) % n]);
        let a = all[k].iter().find(|c| c.1 == prev).ok_or("الخطوط ما تسوي حلقة مسدودة")?;
        let b = all[k].iter().rev().find(|c| c.1 == next).ok_or("الخطوط ما تسوي حلقة مسدودة")?;
        let mut part = piece(&strokes[k].points, (a.0, a.2, a.3), (b.0, b.2, b.3));
        part.pop();
        out.extend(part);
    }
    Ok(out)
}

/// (16) يشيل المفاتيح الي ما تغير الحركة أكثر من السماحية.
pub fn reduce_keys(tracks: &mut [Track], tol: f32) -> usize {
    let mut removed = 0;
    for t in tracks.iter_mut() {
        let tol = if t.channel == Channel::Rot { tol * 0.0087 } else if matches!(t.channel, Channel::Sx | Channel::Sy) { tol * 0.005 } else { tol };
        let mut i = 1;
        while i + 1 < t.keys.len() {
            let (a, k, b) = (t.keys[i - 1].clone(), t.keys[i].clone(), t.keys[i + 1].clone());
            let u = (k.frame - a.frame) / (b.frame - a.frame).max(1e-6);
            if a.interp == Interp::Linear && k.interp == Interp::Linear && (lerp(a.value, b.value, u) - k.value).abs() <= tol {
                t.keys.remove(i);
                removed += 1;
                // نترك المفتاح الجاي حتى ما يتراكم الخطأ
                i += 1;
            } else {
                i += 1;
            }
        }
    }
    removed
}

fn set_key(d: &mut Document, target: Target, channel: Channel, frame: f32, value: f32) {
    let i = match d.tracks.iter().position(|t| t.target == target && t.channel == channel) {
        Some(i) => i,
        None => { d.tracks.push(Track { target, channel, keys: vec![] }); d.tracks.len() - 1 }
    };
    let keys = &mut d.tracks[i].keys;
    keys.retain(|k| (k.frame - frame).abs() > 1e-4);
    keys.push(Key { frame, value, interp: Interp::Linear });
    keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
}

/// (28) سقوط رخو: العظمة وأبناؤها تنسدل بالجاذبية وتنخبز مفاتيح.
pub fn ragdoll(d: &mut Document, root: Id, from: u32, to: u32, ground: f32) -> Result<usize, String> {
    d.bone(root).ok_or("اختار عظمة")?;
    let mut set = vec![root];
    let mut i = 0;
    while i < set.len() {
        let p = set[i];
        set.extend(d.bones.iter().filter(|b| b.parent == Some(p)).map(|b| b.id).collect::<Vec<_>>());
        i += 1;
        if set.len() > d.bones.len() { break; }
    }
    let start = crate::anim::evaluate_keys(d, from as f32);
    let mut locals = start.locals.clone();
    let mut vel = vec![0.0f32; locals.len()];
    let mut keys = vec![];
    for f in from..=to {
        let world = crate::rig::world(d, &locals);
        for &id in &set {
            let Some(bi) = d.bone_index(id) else { continue };
            let w = world[bi];
            let len = d.bones[bi].length.max(1.0);
            let tip = w.apply(len, 0.0);
            let ang = (tip.1 - w.ty).atan2(tip.0 - w.tx);
            // الجاذبية تسحب الطرف لجوه؛ إذا لمس الأرض يوگف
            let pull = (std::f32::consts::FRAC_PI_2 - ang).sin();
            let turn = pull * 0.035;
            vel[bi] = (vel[bi] + turn * crate::rig::turn_sign(d, &world, bi)) * 0.9;
            if tip.1 >= ground && vel[bi] * (ang.cos()) > 0.0 { vel[bi] = 0.0; }
            locals[bi].rot += vel[bi];
            if let Some([lo, hi]) = d.bones[bi].limit { locals[bi].rot = locals[bi].rot.clamp(lo, hi); }
            keys.push((id, f, locals[bi].rot));
        }
    }
    let n = keys.len();
    for (id, f, v) in keys { set_key(d, Target::Bone(id), Channel::Rot, f as f32, v); }
    Ok(n)
}

/// (29) يقلب وقفة اليمين واليسار بهالإطار (حسب أسماء العظام).
pub fn flip_pose(d: &mut Document, frame: f32) -> Result<usize, String> {
    let swap = |n: &str| -> Option<String> {
        for (a, b) in [("يمين", "يسار"), ("يمنى", "يسرى"), ("اليمين", "اليسار"), ("_r", "_l"), (" R", " L"), (".R", ".L"), ("right", "left"), ("Right", "Left")] {
            if n.contains(a) { return Some(n.replacen(a, b, 1)); }
            if n.contains(b) { return Some(n.replacen(b, a, 1)); }
        }
        None
    };
    let pose = crate::anim::evaluate_keys(d, frame);
    let mut pairs = vec![];
    for (i, b) in d.bones.iter().enumerate() {
        let Some(other) = swap(&b.name) else { continue };
        if let Some(j) = d.bones.iter().position(|x| x.name == other) {
            // مرآة: دوران كل طرف عن راحته يروح للطرف الثاني بالعكس
            pairs.push((d.bones[j].id, d.bones[j].rot - (pose.locals[i].rot - b.rot)));
        }
    }
    if pairs.is_empty() { return Err("ما لگيت عظام يمين ويسار بأسمائها".into()); }
    for (id, v) in &pairs { set_key(d, Target::Bone(*id), Channel::Rot, frame, *v); }
    Ok(pairs.len())
}

/// (20) مفصل ناعم: النقاط القريبة من بداية العظمة تتوزع بينها وبين أبوها بتدرج.
pub fn smooth_joint(d: &mut Document, layer: Id, bone: Id, radius: f32) -> Result<usize, String> {
    let i = d.bone_index(bone).ok_or("اختار عظمة المفصل (الساعد أو الساق)")?;
    let parent = d.bones[i].parent.ok_or("العظمة ما إلها أب")?;
    let rest = crate::rig::world(d, &crate::anim::Pose::rest(d).locals);
    let m = rest[i];
    let origin = (m.tx, m.ty);
    let tip = m.apply(1.0, 0.0);
    let dir = { let v = (tip.0 - origin.0, tip.1 - origin.1); let l = v.0.hypot(v.1).max(1e-6); (v.0 / l, v.1 / l) };
    let radius = radius.max(1.0);
    let l = d.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
    let mut n = 0;
    for s in l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()) {
        let mut skin = s.skin.clone().unwrap_or_else(|| vec![SkinW::two(parent, 1.0, 0, 0.0); s.points.len()]);
        if skin.len() != s.points.len() { continue; }
        let mut touched = false;
        for (p, w) in s.points.iter().zip(skin.iter_mut()) {
            let (dx, dy) = (p.x - origin.0, p.y - origin.1);
            if dx.hypot(dy) > radius * 1.5 { continue; }
            let along = ((dx * dir.0 + dy * dir.1) / radius).clamp(-1.0, 1.0);
            let t = along * 0.5 + 0.5;
            let child = t * t * (3.0 - 2.0 * t);
            *w = SkinW::from_pairs(vec![(bone, child.max(0.001)), (parent, (1.0 - child).max(0.001))]);
            touched = true;
            n += 1;
        }
        if touched || s.skin.is_some() { s.skin = Some(skin); }
    }
    if n == 0 { return Err("ماكو نقاط قريبة من المفصل بهالطبقة".into()); }
    Ok(n)
}

/// (22) حركة قوسية: بين مفتاحين لموقع العظمة نضيف مفاتيح على قوس.
pub fn arc_keys(d: &mut Document, bone: Id, from: f32, to: f32, bulge: f32) -> Result<usize, String> {
    d.bone(bone).ok_or("اختار عظمة")?;
    if to - from < 2.0 { return Err("لازم إطارين على الأقل بين البداية والنهاية".into()); }
    let i = d.bone_index(bone).unwrap();
    let a = crate::anim::evaluate_keys(d, from).locals[i];
    let b = crate::anim::evaluate_keys(d, to).locals[i];
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    if len < 1e-3 { return Err("العظمة ما تتحرك بين هالإطارين".into()); }
    let (nx, ny) = (dy / len, -dx / len);
    let mut n = 0;
    let mut f = from;
    while f <= to + 1e-3 {
        let t = (f - from) / (to - from);
        let h = 4.0 * t * (1.0 - t) * bulge * len * 0.5;
        set_key(d, Target::Bone(bone), Channel::X, f, lerp(a.x, b.x, t) + nx * h);
        set_key(d, Target::Bone(bone), Channel::Y, f, lerp(a.y, b.y, t) + ny * h);
        f += 1.0;
        n += 1;
    }
    Ok(n)
}

/// (37) حركات عين صغيرة: مفاتيح على عصا العين كل كم ثانية.
pub fn saccade(d: &mut Document, controller: Id, from: u32, to: u32, amount: f32, seed: u32) -> Result<usize, String> {
    let base = d.controller(controller).ok_or("اختار عصا العين")?.value;
    let mut rnd = seed.wrapping_mul(2654435761).max(1);
    let mut next = move || { rnd ^= rnd << 13; rnd ^= rnd >> 17; rnd ^= rnd << 5; (rnd % 10_000) as f32 / 10_000.0 };
    let fps = d.fps.max(1);
    let mut f = from;
    let mut n = 0;
    let mut cur = (base[0], base[1]);
    while f < to {
        let target = ((base[0] + (next() * 2.0 - 1.0) * amount).clamp(-1.0, 1.0), (base[1] + (next() - 0.5) * amount).clamp(-1.0, 1.0));
        // قفزة سريعة بإطارين وبعدها تثبت
        for (fr, v) in [(f, cur), (f + 2, target)] {
            if fr > to { break; }
            set_key(d, Target::Controller(controller), Channel::X, fr as f32, v.0);
            set_key(d, Target::Controller(controller), Channel::Y, fr as f32, v.1);
        }
        cur = target;
        n += 1;
        f += fps / 2 + (next() * fps as f32 * 1.5) as u32;
    }
    Ok(n)
}

/// (45) الكاميرا تلحق طبقة: تنخبز مفاتيح إزاحة بنعومة.
pub fn camera_follow(d: &mut Document, layer: Id, from: u32, to: u32, smooth: f32) -> Result<usize, String> {
    let li = d.layer_index(layer).ok_or("اختار طبقة")?;
    let centre = |d: &Document, f: u32| -> Option<(f32, f32)> {
        let ctx = crate::render::frame_ctx(d, f as f32);
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for poly in crate::render::layer_shapes(d, &ctx, li, f, None) {
            for (x, y) in poly { b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y)); }
        }
        (b.0 <= b.2).then(|| ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0))
    };
    let first = centre(d, from).ok_or("الطبقة فارغة بهالإطار")?;
    let mut cam = first;
    let mut keys = vec![];
    for f in from..=to.min(d.frames.saturating_sub(1)) {
        if let Some(c) = centre(d, f) {
            let k = (1.0 - smooth).clamp(0.05, 1.0);
            cam = (lerp(cam.0, c.0, k), lerp(cam.1, c.1, k));
        }
        keys.push((f, cam.0 - first.0, cam.1 - first.1));
    }
    if d.camera.is_none() { d.camera = serde_json::from_value(json!({"x": 0.0, "y": 0.0, "zoom": 1.0, "rot": 0.0})).ok(); }
    let n = keys.len();
    for (f, x, y) in keys { set_key(d, Target::Camera, Channel::X, f as f32, x); set_key(d, Target::Camera, Channel::Y, f as f32, y); }
    Ok(n)
}

/// (63) شخصية عشوائية مرسومة: راس وجسم وعيون وأذرع وأرجل، كل جزء طبقة.
pub fn random_character(d: &mut Document, seed: u32) -> usize {
    let mut rnd = seed.wrapping_mul(2654435761).wrapping_add(7).max(1);
    let mut next = move |n: u32| { rnd ^= rnd << 13; rnd ^= rnd >> 17; rnd ^= rnd << 5; rnd % n };
    const SKIN: [u32; 6] = [0xFFF2C29B, 0xFFE0A57A, 0xFFB97A50, 0xFF8ACB68, 0xFF7FC4E8, 0xFFF3A6C0];
    const CLOTH: [u32; 6] = [0xFFE94F4F, 0xFF3F7FD8, 0xFF3FAE6A, 0xFFF2B233, 0xFF8A5BD1, 0xFF3A3A46];
    let skin = SKIN[next(6) as usize];
    let cloth = CLOTH[next(6) as usize];
    let legs = CLOTH[next(6) as usize];
    let s = d.height as f32 / 720.0;
    let cx = d.width as f32 / 2.0;
    let cy = d.height as f32 / 2.0;
    let head = 70.0 + next(40) as f32;
    let body_w = 55.0 + next(45) as f32;
    let body_h = 110.0 + next(50) as f32;
    let eye = 10.0 + next(9) as f32;
    let ears = next(3);
    let ellipse = |x: f32, y: f32, rx: f32, ry: f32, square: bool| -> Vec<Pt> {
        (0..40).map(|i| {
            let a = i as f32 / 40.0 * std::f32::consts::TAU;
            let (mut c, mut n) = (a.cos(), a.sin());
            if square { c = c.signum() * c.abs().sqrt(); n = n.signum() * n.abs().sqrt(); }
            Pt { x: cx + (x + c * rx) * s, y: cy + (y + n * ry) * s, p: 1.0 }
        }).collect()
    };
    let mut add = |d: &mut Document, name: &str, shapes: Vec<(Vec<Pt>, u32)>| {
        let lid = d.alloc();
        let mut l = Layer::new_draw(lid, name);
        for (points, fill) in shapes {
            let id = d.alloc();
            l.cells[0].strokes.push(Stroke { id, color: 0xFF22202A, width: 5.0 * s, brush: Brush::Pen, opacity: 1.0, points, fill: Some(fill), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
        }
        d.layers.push(l);
    };
    let head_y = -body_h / 2.0 - head * 0.75;
    let square = next(2) == 0;
    for (side, name) in [(-1.0f32, "رجل يمين"), (1.0, "رجل يسار")] {
        add(d, name, vec![(ellipse(side * body_w * 0.45, body_h / 2.0 + 55.0, 17.0, 65.0, true), legs), (ellipse(side * body_w * 0.55, body_h / 2.0 + 120.0, 30.0, 14.0, false), 0xFF2E2A34)]);
    }
    add(d, "جسم", vec![(ellipse(0.0, 0.0, body_w, body_h / 2.0 + 10.0, next(2) == 0), cloth)]);
    for (side, name) in [(-1.0f32, "ذراع يمين"), (1.0, "ذراع يسار")] {
        add(d, name, vec![(ellipse(side * (body_w + 12.0), 5.0, 15.0, body_h / 2.0 - 5.0, true), cloth), (ellipse(side * (body_w + 12.0), body_h / 2.0 + 8.0, 17.0, 17.0, false), skin)]);
    }
    let mut parts = vec![];
    if ears > 0 {
        for side in [-1.0f32, 1.0] {
            let up = if ears == 2 { head * 0.75 } else { 0.0 };
            parts.push((ellipse(side * head * if ears == 2 { 0.6 } else { 0.97 }, head_y - up, head * 0.2, head * if ears == 2 { 0.45 } else { 0.25 }, false), skin));
        }
    }
    parts.push((ellipse(0.0, head_y, head, head * 0.92, square), skin));
    add(d, "راس", parts);
    let mut eyes = vec![];
    for side in [-1.0f32, 1.0] {
        eyes.push((ellipse(side * head * 0.38, head_y - head * 0.08, eye * 1.5, eye * 1.8, false), 0xFFFFFFFF));
        eyes.push((ellipse(side * head * 0.38, head_y - head * 0.05, eye * 0.65, eye * 0.8, false), 0xFF22202A));
    }
    add(d, "عيون", eyes);
    add(d, "فم", vec![(ellipse(0.0, head_y + head * 0.45, head * (0.18 + next(20) as f32 / 100.0), head * (0.06 + next(12) as f32 / 100.0), false), 0xFF8E2F3A)]);
    8
}

// ───────────── فرش ABR (7) ─────────────

/// يقرا فرش فوتوشوب (الإصدار 6 وفوگ، عينات غير مضغوطة أو مضغوطة) ويطلع حدود كل فرشة كمضلع.
pub fn read_abr(data: &[u8]) -> Result<Vec<Stamp>, String> {
    let be16 = |p: usize| -> Option<u32> { data.get(p..p + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as u32) };
    let be32 = |p: usize| -> Option<u32> { data.get(p..p + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]])) };
    let version = be16(0).ok_or("ملف فاضي")?;
    let sub = be16(2).ok_or("ملف قصير")?;
    if !(6..=10).contains(&version) { return Err(format!("إصدار ABR {version} غير مدعوم (المدعوم 6 وفوگ)")); }
    // ندور على قسم العينات 8BIMsamp
    let mut p = 4;
    let (mut start, mut end) = (0usize, 0usize);
    while p + 12 <= data.len() && &data[p..p + 4] == b"8BIM" {
        let len = be32(p + 8).ok_or("ملف مقطوع")? as usize;
        if &data[p + 4..p + 8] == b"samp" { start = p + 12; end = (p + 12 + len).min(data.len()); break; }
        p += 12 + len + (len & 1);
    }
    if start == 0 { return Err("ماكو عينات فرش بالملف".into()); }
    let mut out = vec![];
    let mut q = start;
    while q + 4 <= end && out.len() < 64 {
        let len = be32(q).ok_or("ملف مقطوع")? as usize;
        let next = q + 4 + ((len + 3) & !3);
        let mut h = q + 4 + if sub == 1 { 47 } else { 301 };
        let read = (|| {
            let (top, left, bottom, right) = (be32(h)?, be32(h + 4)?, be32(h + 8)?, be32(h + 12)?);
            let depth = be16(h + 16)?;
            let packed = *data.get(h + 18)?;
            h += 19;
            let (w, ht) = (right.checked_sub(left)? as usize, bottom.checked_sub(top)? as usize);
            if w == 0 || ht == 0 || w > 5000 || ht > 5000 || depth != 8 { return None; }
            let pix = if packed == 0 { data.get(h..h + w * ht)?.to_vec() } else { unpack(data, h, w, ht)? };
            trace(&pix, w, ht)
        })();
        if let Some(pts) = read { out.push(Stamp { name: format!("فرشة {}", out.len() + 1), pts }); }
        if next <= q { break; }
        q = next;
    }
    if out.is_empty() { return Err("ما گدرت أقرا أي فرشة من الملف".into()); }
    Ok(out)
}

/// فك ضغط PackBits: أطوال الأسطر أولاً.
fn unpack(data: &[u8], mut p: usize, w: usize, h: usize) -> Option<Vec<u8>> {
    let lens: Vec<usize> = (0..h).map(|i| data.get(p + i * 2..p + i * 2 + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize)).collect::<Option<_>>()?;
    p += h * 2;
    let mut out = Vec::with_capacity(w * h);
    for len in lens {
        let row = data.get(p..p + len)?;
        p += len;
        let begin = out.len();
        let mut i = 0;
        while i < row.len() && out.len() - begin < w {
            let n = row[i] as i8;
            i += 1;
            if n >= 0 {
                let c = n as usize + 1;
                out.extend_from_slice(row.get(i..i + c)?);
                i += c;
            } else if n != -128 {
                let v = *row.get(i)?;
                i += 1;
                out.extend(std::iter::repeat(v).take(1 - n as isize as usize));
            }
        }
        out.resize(begin + w, 0);
    }
    Some(out)
}

/// حدود الشكل كمضلع: من المركز بـ72 اتجاه لأبعد بكسل معتم.
pub fn trace(pix: &[u8], w: usize, h: usize) -> Option<Vec<[f32; 2]>> {
    let (mut sx, mut sy, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for y in 0..h { for x in 0..w { if pix[y * w + x] > 96 { sx += x as f32; sy += y as f32; n += 1.0; } } }
    if n < 4.0 { return None; }
    let c = (sx / n, sy / n);
    let size = w.max(h) as f32;
    Some((0..72).map(|i| {
        let a = i as f32 / 72.0 * std::f32::consts::TAU;
        let (dy, dx) = a.sin_cos();
        let mut best = 0.5;
        let mut r = 0.0;
        while r < size {
            let (x, y) = (c.0 + dx * r, c.1 + dy * r);
            if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 { break; }
            if pix[y as usize * w + x as usize] > 96 { best = r; }
            r += 0.5;
        }
        [dx * best / size, dy * best / size]
    }).collect())
}

/// يطبع شكل فرشة على طول خط.
fn stamp_along(d: &mut Document, layer: Id, frame: f32, which: &[Id], stamp: &Stamp, size: f32, spacing: f32) -> Result<usize, String> {
    let next = d.next_id;
    let cell = cell_of(d, layer, frame)?;
    let mut made = vec![];
    for s in cell.strokes.iter().filter(|s| which.contains(&s.id) && s.points.len() > 1) {
        let len: f32 = s.points.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
        let n = ((len / spacing.max(2.0)) as usize + 1).min(600);
        for p in resample(&s.points, n.max(2)) {
            made.push((stamp.pts.iter().map(|q| Pt { x: p.x + q[0] * size * p.p, y: p.y + q[1] * size * p.p, p: 1.0 }).collect::<Vec<_>>(), s.color));
        }
    }
    if made.is_empty() { return Err("حدد خط أولاً".into()); }
    let n = made.len();
    for (i, (points, color)) in made.into_iter().enumerate() {
        cell.strokes.push(Stroke { id: next + i as Id, color, width: 0.0, brush: Brush::Pen, opacity: 1.0, points, fill: Some(color), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
    }
    d.next_id = next + n as Id;
    Ok(n)
}

impl Engine {
    fn more_edit<T>(&mut self, op: impl FnOnce(&mut Document, &mut More) -> Result<T, String>) -> Result<T, String> {
        self.edit(|d| {
            let mut m = read(d);
            let r = op(d, &mut m)?;
            write(d, &m);
            Ok(r)
        })
    }

    pub(crate) fn more_call(&mut self, method: &str, a: &Value) -> Option<Result<Value, String>> {
        let done = |r: Result<usize, String>| r.map(|n| json!({"count": n}));
        let ok = |r: Result<(), String>| r.map(|_| json!(true));
        Some(match method {
            "more_get" => Ok(serde_json::to_value(read(&self.doc)).unwrap_or(Value::Null)),
            // 1
            "line_gradient" => ok(self.more_edit(|_, m| {
                let colors: Vec<u32> = a.get("colors").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64().map(|c| c as u32)).collect()).unwrap_or_default();
                let which = ids(a);
                if which.is_empty() { return Err("حدد خط أولاً".into()); }
                for id in which { if colors.len() < 2 { m.line_grad.remove(&id); } else { m.line_grad.insert(id, colors.clone()); } }
                Ok(())
            })),
            // 2
            "split_line_color" => ok((|| {
                let layer = u(a, "layer")?;
                self.edit(|d| {
                    let i = d.layer_index(layer).ok_or("الطبقة غير موجودة")?;
                    if d.layers[i].kind != LayerKind::Draw { return Err("للطبقات المرسومة بس".into()); }
                    let mut lines = d.layers[i].clone();
                    lines.id = d.alloc();
                    lines.name = format!("{} · خط", lines.name);
                    for c in lines.cells.iter_mut() {
                        c.strokes.retain(|s| s.width > 0.05);
                        for s in c.strokes.iter_mut() { s.fill = None; s.gradient = None; s.shade = None; s.id = d.next_id; d.next_id += 1; }
                    }
                    if lines.cells.iter().all(|c| c.strokes.is_empty()) { return Err("الطبقة ما بيها خطوط".into()); }
                    for c in d.layers[i].cells.iter_mut() { for s in c.strokes.iter_mut() { if s.fill.is_some() { s.width = 0.0; } } c.strokes.retain(|s| s.fill.is_some()); }
                    d.layers.insert(i + 1, lines);
                    Ok(())
                })
            })()),
            // 3
            "clip_layer_new" => (|| {
                let layer = u(a, "layer")?;
                let light = a.get("kind").and_then(|v| v.as_str()) == Some("light");
                let id = self.edit(|d| {
                    let i = d.layer_index(layer).ok_or("الطبقة غير موجودة")?;
                    let id = d.alloc();
                    let mut l = Layer::new_draw(id, &format!("{} · {}", d.layers[i].name, if light { "لمعة" } else { "ظل" }));
                    l.clip = Some(layer);
                    l.bone = d.layers[i].bone;
                    l.group = d.layers[i].group.clone();
                    l.blend = if light { Blend::Screen } else { Blend::Multiply };
                    l.opacity = 0.6;
                    d.layers.insert(i + 1, l);
                    Ok(id)
                })?;
                Ok(json!({"layer": id}))
            })(),
            // 7
            "brush_import" => done((|| {
                let b64 = a.get("data").and_then(|v| v.as_str()).ok_or("data مطلوب")?;
                let bytes = crate::more::unbase64(b64)?;
                let stamps = read_abr(&bytes)?;
                let n = stamps.len();
                self.more_edit(|_, m| { m.stamps.extend(stamps); let extra = m.stamps.len().saturating_sub(64); m.stamps.drain(..extra); Ok(()) })?;
                Ok(n)
            })()),
            "stamp_apply" => done((|| {
                let (layer, frame) = (u(a, "layer")?, f(a, "frame")?);
                let (size, spacing) = (f(a, "size")?.clamp(2.0, 600.0), f(a, "spacing")?);
                let k = u(a, "stamp")? as usize;
                let which = ids(a);
                let stamp = read(&self.doc).stamps.get(k).cloned().ok_or("الفرشة مو موجودة")?;
                self.edit(|d| stamp_along(d, layer, frame, &which, &stamp, size, spacing))
            })()),
            // 9
            "weld_shape" => ok((|| {
                let (layer, frame) = (u(a, "layer")?, f(a, "frame")?);
                let which = ids(a);
                let fill = color(a, "fill", 0xFFFFD166);
                self.edit(|d| {
                    let id = d.alloc();
                    let cell = cell_of(d, layer, frame)?;
                    let pick: Vec<Stroke> = cell.strokes.iter().filter(|s| which.contains(&s.id)).cloned().collect();
                    let points = weld_loop(&pick)?;
                    let first = pick[0].clone();
                    let at = cell.strokes.iter().position(|s| which.contains(&s.id)).unwrap_or(0);
                    cell.strokes.insert(at, Stroke { id, color: first.color, width: 0.0, brush: first.brush, opacity: 1.0, points, fill: Some(fill), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
                    Ok(())
                })
            })()),
            // 10
            "trim_tails" => done((|| {
                let (layer, frame) = (u(a, "layer")?, f(a, "frame")?);
                let max = f(a, "max").unwrap_or(30.0);
                let which = ids(a);
                self.edit(|d| {
                    let cell = cell_of(d, layer, frame)?;
                    let n = trim_tails(&mut cell.strokes, &which, max);
                    if n == 0 { return Err("ماكو ذيول طالعة بهالطول".into()); }
                    Ok(n)
                })
            })()),
            // 14: يحط رسمة من خلية ثانية بهالإطار (من منتقي الرسمات)
            "cell_paste" => ok((|| {
                let (layer, from, frame) = (u(a, "layer")?, f(a, "from")?.max(0.0) as u32, f(a, "frame")?.max(0.0) as u32);
                self.edit(|d| {
                    let mut next = d.next_id;
                    let l = d.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
                    if l.locked || l.kind != LayerKind::Draw { return Err("اختار طبقة رسم مفتوحة".into()); }
                    let i = Document::cell_index_at(l, from).ok_or("ماكو رسمة")?;
                    let mut strokes = l.cells[i].strokes.clone();
                    for s in strokes.iter_mut() { s.id = next; next += 1; }
                    match l.cells.iter_mut().find(|c| c.frame == frame) {
                        Some(c) => c.strokes = strokes,
                        None => { l.cells.push(Cell { frame, strokes }); l.cells.sort_by_key(|c| c.frame); }
                    }
                    d.next_id = next;
                    Ok(())
                })
            })()),
            // 15
            "key_tag" => ok(self.more_edit(|_, m| {
                let frame = f(a, "frame")?.max(0.0).round() as u32;
                let tag = a.get("tag").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                if tag == 0 { m.key_tags.remove(&frame); } else { m.key_tags.insert(frame, tag.min(3)); }
                Ok(())
            })),
            // 16
            "keys_reduce" => done(self.edit(|d| {
                let n = reduce_keys(&mut d.tracks, f(a, "tolerance").unwrap_or(1.0).clamp(0.01, 100.0));
                if n == 0 { return Err("ماكو مفاتيح زايدة".into()); }
                Ok(n)
            })),
            // 17، 18
            "morph_set" => ok(self.more_edit(|_, m| { let l = u(a, "layer")?; if on(a, "on", true) { m.morph.insert(l); } else { m.morph.remove(&l); } Ok(()) })),
            "smear_set" => ok(self.more_edit(|_, m| {
                let (l, v) = (u(a, "layer")?, f(a, "amount")?);
                if v <= 0.0 { m.smear.remove(&l); } else { m.smear.insert(l, v.min(4.0)); }
                Ok(())
            })),
            // 19
            "time_remap" => ok(self.more_edit(|_, m| {
                let mut k: Vec<[f32; 2]> = serde_json::from_value(a.get("keys").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
                k.retain(|k| k[0].is_finite() && k[1].is_finite());
                k.sort_by(|a, b| a[0].total_cmp(&b[0]));
                m.remap = k;
                Ok(())
            })),
            // 20
            "smooth_joint" => done((|| { let (l, b, r) = (u(a, "layer")?, u(a, "bone")?, f(a, "radius")?); self.edit(|d| smooth_joint(d, l, b, r)) })()),
            // 21
            "driver_set" => ok(self.more_edit(|d, m| {
                let (src, dst) = (u(a, "src")?, u(a, "dst")?);
                let prop = u(a, "prop")? as u8;
                let ratio = f(a, "ratio")?;
                d.bone(src).and(d.bone(dst)).ok_or("العظمة غير موجودة")?;
                if src == dst { return Err("اختار عظمتين مختلفتين".into()); }
                m.drivers.retain(|x| !(x.src == src && x.dst == dst && x.prop == prop));
                if ratio != 0.0 { m.drivers.push(Driver { src, dst, prop, ratio }); }
                Ok(())
            })),
            // 22
            "arc_keys" => done((|| { let (b, x, y, h) = (u(a, "bone")?, f(a, "from")?, f(a, "to")?, f(a, "bulge")?); self.edit(|d| arc_keys(d, b, x, y, h)) })()),
            // 23
            "parent_key" => ok(self.more_edit(|d, m| {
                let (bone, parent) = (u(a, "bone")?, a.get("parent").and_then(|v| v.as_u64()).unwrap_or(0));
                let frame = f(a, "frame")?.max(0.0).round() as u32;
                d.bone(bone).ok_or("اختار عظمة")?;
                if parent != 0 && (parent == bone || !crate::rig::can_parent(d, bone, Some(parent))) { return Err("ما يصير هالأب".into()); }
                let keys = m.reparent.entry(bone).or_default();
                keys.retain(|k| k.0 != frame);
                if !on(a, "remove", false) { keys.push((frame, parent)); keys.sort_unstable(); }
                if keys.is_empty() { m.reparent.remove(&bone); }
                Ok(())
            })),
            // 24
            "bounce_set" => ok(self.more_edit(|d, m| {
                let bone = u(a, "bone")?;
                d.bone(bone).ok_or("اختار عظمة")?;
                m.bounce.retain(|b| b.bone != bone);
                if on(a, "on", true) {
                    m.bounce.push(Bounce { bone, stiff: f(a, "stiff").unwrap_or(0.3).clamp(0.02, 0.9), damp: f(a, "damp").unwrap_or(0.3).clamp(0.05, 0.95), scale: on(a, "scale", false) });
                }
                Ok(())
            })),
            // 25
            "glue_set" => ok(self.more_edit(|d, m| {
                let (x, y) = (u(a, "a")?, u(a, "b")?);
                d.layer(x).and(d.layer(y)).ok_or("الطبقة غير موجودة")?;
                if x == y { return Err("اختار طبقتين".into()); }
                let radius = f(a, "radius")?;
                m.glue.retain(|g| !(g.a == x && g.b == y) && !(g.a == y && g.b == x));
                if radius > 0.0 { m.glue.push(Glue { a: x, b: y, radius }); }
                Ok(())
            })),
            // 26: يحفظ شكل الرسمة الحالي كهدف، ويرجع الرسمة لأصلها بالتراجع
            "blend_save" => ok((|| {
                let (layer, frame) = (u(a, "layer")?, f(a, "frame")?);
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("شكل").to_string();
                let dx = f(a, "grow").unwrap_or(0.0);
                let dy = f(a, "lift").unwrap_or(0.0);
                let which = ids(a);
                self.more_edit(|d, m| {
                    let cell = cell_of(d, layer, frame)?;
                    let mut target = BTreeMap::new();
                    for s in cell.strokes.iter().filter(|s| which.is_empty() || which.contains(&s.id)) {
                        let n = s.points.len().max(1) as f32;
                        let (cx, cy) = s.points.iter().fold((0.0, 0.0), |c, p| (c.0 + p.x / n, c.1 + p.y / n));
                        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
                        for p in &s.points { x0 = x0.min(p.x); x1 = x1.max(p.x); }
                        let half = ((x1 - x0) / 2.0).max(1.0);
                        // grow يفتح الشكل عمودياً، lift يرفع الأطراف (ابتسامة/عبوس)
                        target.insert(s.id, s.points.iter().map(|p| {
                            let side = ((p.x - cx) / half).abs();
                            [p.x, cy + (p.y - cy) * (1.0 + dx) - dy * side * side]
                        }).collect());
                    }
                    if target.is_empty() { return Err("الرسمة فارغة".into()); }
                    m.blends.retain(|b| !(b.layer == layer && b.name == name));
                    m.blends.push(BlendShape { name, layer, target, keys: vec![] });
                    Ok(())
                })
            })()),
            "blend_key" => ok(self.more_edit(|_, m| {
                let (k, frame, v) = (u(a, "index")? as usize, f(a, "frame")?.max(0.0), f(a, "value")?.clamp(0.0, 1.0));
                let b = m.blends.get_mut(k).ok_or("الشكل مو موجود")?;
                b.keys.retain(|x| (x[0] - frame).abs() > 0.5);
                b.keys.push([frame, v]);
                b.keys.sort_by(|a, b| a[0].total_cmp(&b[0]));
                Ok(())
            })),
            "blend_remove" => ok(self.more_edit(|_, m| { let k = u(a, "index")? as usize; if k >= m.blends.len() { return Err("الشكل مو موجود".into()); } m.blends.remove(k); Ok(()) })),
            // 28، 29
            "ragdoll" => done((|| { let (b, x, y) = (u(a, "bone")?, f(a, "from")?.max(0.0) as u32, f(a, "to")?.max(0.0) as u32); let g = f(a, "ground").unwrap_or(self.doc.height as f32 * 0.9); if y <= x || y - x > 2000 { return Err("مدى الإطارات غلط".into()); } self.edit(|d| ragdoll(d, b, x, y, g)) })()),
            "flip_pose" => done((|| { let fr = f(a, "frame")?.max(0.0); self.edit(|d| flip_pose(d, fr)) })()),
            // 32
            "event_add" => ok(self.more_edit(|d, m| {
                let frame = f(a, "frame")?.max(0.0).round() as u32;
                let x = f(a, "x").unwrap_or(d.width as f32 / 2.0);
                let y = f(a, "y").unwrap_or(d.height as f32 * 0.85);
                m.events.retain(|e| e.frame != frame);
                if !on(a, "remove", false) { m.events.push(Event { frame, x, y, size: f(a, "size").unwrap_or(60.0).clamp(5.0, 600.0) }); }
                Ok(())
            })),
            // 33
            "state_set" => ok(self.more_edit(|_, m| {
                let s: State = serde_json::from_value(a.clone()).map_err(|e| e.to_string())?;
                if s.to < s.from || s.name.trim().is_empty() { return Err("اسم ومدى صحيح".into()); }
                match m.states.iter_mut().find(|x| x.name == s.name) { Some(x) => *x = s, None => m.states.push(s) }
                Ok(())
            })),
            "state_remove" => ok(self.more_edit(|_, m| { let n = a.get("name").and_then(|v| v.as_str()).unwrap_or(""); m.states.retain(|s| s.name != n); Ok(()) })),
            // 37
            "saccade" => done((|| {
                let c = u(a, "controller")?;
                let (x, y) = (f(a, "from")?.max(0.0) as u32, f(a, "to")?.max(0.0) as u32);
                let amt = f(a, "amount").unwrap_or(0.25);
                let seed = a.get("seed").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                self.edit(|d| saccade(d, c, x, y, amt, seed))
            })()),
            // 39-44
            "light_set" => ok(self.more_edit(|_, m| {
                m.light = if on(a, "on", true) {
                    Some(Light { angle: f(a, "angle").unwrap_or(-45.0), strength: f(a, "strength").unwrap_or(0.4).clamp(0.0, 1.0), color: color(a, "color", 0xFF1B1430), rim: f(a, "rim").unwrap_or(0.0).clamp(0.0, 1.0), rim_color: color(a, "rim_color", 0xFFFFF2C4) })
                } else { None };
                Ok(())
            })),
            "contact_shadow" => ok(self.more_edit(|_, m| { let l = u(a, "layer")?; if on(a, "on", true) { m.contact.insert(l); } else { m.contact.remove(&l); } Ok(()) })),
            "fog_set" => ok(self.more_edit(|_, m| { let s = f(a, "strength")?; m.fog = (s > 0.0).then(|| (color(a, "color", 0xFFBFD3E6), s.min(1.0))); Ok(()) })),
            "dof_set" => ok(self.more_edit(|_, m| { let s = f(a, "blur")?; m.dof = (s > 0.0).then(|| (f(a, "focus").unwrap_or(0.0), s.min(60.0))); Ok(()) })),
            "wave_set" => ok(self.more_edit(|_, m| {
                let l = u(a, "layer")?;
                let amp = f(a, "amp")?;
                if amp <= 0.0 { m.wave.remove(&l); } else { m.wave.insert(l, [amp.min(200.0), f(a, "length").unwrap_or(120.0), f(a, "speed").unwrap_or(1.0)]); }
                Ok(())
            })),
            // 45
            "camera_follow" => done((|| {
                let l = u(a, "layer")?;
                let (x, y) = (f(a, "from")?.max(0.0) as u32, f(a, "to")?.max(0.0) as u32);
                let s = f(a, "smooth").unwrap_or(0.6);
                if y <= x { return Err("مدى الإطارات غلط".into()); }
                self.edit(|d| camera_follow(d, l, x, y, s))
            })()),
            // 57-59
            "layer_color" => ok(self.more_edit(|_, m| { let l = u(a, "layer")?; let c = color(a, "color", 0); if c == 0 { m.colors.remove(&l); } else { m.colors.insert(l, c); } Ok(()) })),
            "layer_note" => ok(self.more_edit(|_, m| {
                let l = a.get("layer").and_then(|v| v.as_u64()).unwrap_or(0);
                let t: String = a.get("text").and_then(|v| v.as_str()).unwrap_or("").chars().take(2000).collect();
                if t.trim().is_empty() { m.notes.remove(&l); } else { m.notes.insert(l, t); }
                Ok(())
            })),
            "time_lock" => ok(self.more_edit(|_, m| { m.locked_time = on(a, "on", true); Ok(()) })),
            // 8: حافة ناعمة / ظل داخلي للشكل
            "shade_set" => ok((|| {
                let (layer, frame) = (u(a, "layer")?, f(a, "frame")?);
                let which = ids(a);
                let soft = f(a, "soft").unwrap_or(0.0).clamp(0.0, 80.0);
                let blur = f(a, "blur").unwrap_or(0.0).clamp(0.0, 80.0);
                let (dx, dy) = (f(a, "dx").unwrap_or(0.0), f(a, "dy").unwrap_or(0.0));
                let c = color(a, "color", 0);
                self.edit(|d| {
                    let cell = cell_of(d, layer, frame)?;
                    let mut n = 0;
                    for s in cell.strokes.iter_mut().filter(|s| which.contains(&s.id)) {
                        s.shade = (soft > 0.0 || c != 0).then_some(Shade { soft, dx, dy, blur, color: c });
                        n += 1;
                    }
                    if n == 0 { return Err("حدد شكل أولاً".into()); }
                    Ok(())
                })
            })()),
            // 47
            "board_set" => ok(self.more_edit(|d, m| {
                let mut list: Vec<Panel> = serde_json::from_value(a.get("panels").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
                list.truncate(200);
                for p in list.iter_mut() { p.frame = p.frame.min(d.frames.saturating_sub(1)); p.seconds = p.seconds.clamp(0.1, 600.0); }
                m.board = list;
                Ok(())
            })),
            // 60: مسار طرف العظمة بكل إطار
            "motion_arc" => (|| {
                let bone = u(a, "bone")?;
                let i = self.doc.bone_index(bone).ok_or("اختار عظمة")?;
                let len = self.doc.bones[i].length;
                let pts: Vec<[f32; 2]> = (0..self.doc.frames.min(1200)).map(|fr| {
                    let ctx = crate::render::frame_ctx(&self.doc, fr as f32);
                    let (x, y) = ctx.world[i].apply(len, 0.0);
                    [x, y]
                }).collect();
                Ok(json!(pts))
            })(),
            // 63
            "random_character" => done((|| { let seed = a.get("seed").and_then(|v| v.as_u64()).unwrap_or(1) as u32; self.edit(|d| Ok(random_character(d, seed))) })()),
            _ => return None,
        })
    }
}

pub fn unbase64(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, b'=' | b'\n' | b'\r' => continue, _ => return Err("بيانات غير صالحة".into()) };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); }
    }
    Ok(out)
}

// ───────────── ربط الرسم ─────────────

/// إعدادات الرسم لطبقة وحدة بإطار واحد.
#[derive(Default)]
#[derive(Clone)]
pub struct Draw {
    pub on: bool,
    pub m: More,
    /// نقاط الطبقة الملصوقة (بعد وضعها) ونصف قطر اللصق.
    pub glue: Vec<(Vec<(f32, f32)>, f32)>,
    /// مطة: اتجاه الحركة (بكسل)، المركز، ونصف العرض.
    pub smear: Option<((f32, f32), (f32, f32), f32)>,
    /// عمق الطبقة للضباب.
    pub z: f32,
}

impl Draw {
    pub fn for_doc(doc: &Document) -> Draw {
        if !doc.meta.contains_key("more") { return Draw::default(); }
        Draw { on: true, m: read(doc), ..Default::default() }
    }

    pub fn prepare(&mut self, doc: &Document, ctx: &crate::render::FrameCtx, li: usize, frame: f32) {
        if !self.on { return; }
        let layer = &doc.layers[li];
        self.z = layer.z3d;
        self.glue.clear();
        for g in &self.m.glue {
            let other = if g.a == layer.id { g.b } else if g.b == layer.id { g.a } else { continue };
            let Some(l) = doc.layer(other) else { continue };
            let src = crate::render::cell_source(doc, l);
            let Some(ci) = Document::cell_index_at(src, frame.max(0.0) as u32) else { continue };
            let pts = src.cells[ci].strokes.iter().flat_map(|s| crate::render::posed_points(doc, ctx, src, s)).map(|p| (p.0, p.1)).collect();
            self.glue.push((pts, g.radius));
        }
        self.smear = None;
        if let Some(&amount) = self.m.smear.get(&layer.id).filter(|_| frame >= 1.0) {
            let bounds = |c: &crate::render::FrameCtx, f: f32| {
                let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for poly in crate::render::layer_shapes(doc, c, li, f as u32, None) { for (x, y) in poly { b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y)); } }
                (b.0 <= b.2).then(|| (((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0), ((b.2 - b.0).max(b.3 - b.1) / 2.0).max(1.0)))
            };
            let before = crate::render::frame_ctx(doc, frame - 1.0);
            if let (Some((now, half)), Some((then, _))) = (bounds(ctx, frame), bounds(&before, frame - 1.0)) {
                let v = (now.0 - then.0, now.1 - then.1);
                // بس الحركة السريعة تنمط
                if v.0.hypot(v.1) > half * 0.12 { self.smear = Some(((v.0 * amount, v.1 * amount), now, half)); }
            }
        }
    }

    /// (18، 25، 44) تعديل مواقع النقاط بعد وضعها.
    pub fn bend(&self, layer: Id, frame: f32, pts: &mut [(f32, f32, f32)]) {
        if !self.on { return; }
        self.m.ripple(layer, frame, pts);
        for (other, r) in &self.glue {
            for p in pts.iter_mut() {
                let near = other.iter().map(|q| ((q.0 - p.0).hypot(q.1 - p.1), q)).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((d, q)) = near.filter(|n| n.0 < *r) {
                    let k = 0.5 * (1.0 - (d / r).powi(4));
                    p.0 += (q.0 - p.0) * k;
                    p.1 += (q.1 - p.1) * k;
                }
            }
        }
        if let Some((v, c, half)) = self.smear {
            let len = v.0.hypot(v.1).max(1e-3);
            let dir = (v.0 / len, v.1 / len);
            for p in pts.iter_mut() {
                // الجهة الورّانية تتأخر (تنمط عكس الحركة)
                let back = (-((p.0 - c.0) * dir.0 + (p.1 - c.1) * dir.1) / half).clamp(0.0, 1.0);
                p.0 -= v.0 * back;
                p.1 -= v.1 * back;
            }
        }
    }

    pub fn color(&self, c: u32) -> u32 { if self.on { self.m.fogged(c, self.z) } else { c } }

    /// (39) ظل الضوء الداخلي للتعبئة: [نعومة، dx، dy، ضبابية، لون].
    pub fn shade(&self, pts: &[(f32, f32, f32)]) -> Option<([f32; 4], u32)> {
        let l = self.m.light.filter(|l| self.on && l.strength > 0.0)?;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts { x0 = x0.min(p.0); y0 = y0.min(p.1); x1 = x1.max(p.0); y1 = y1.max(p.1); }
        let size = (x1 - x0).min(y1 - y0).max(1.0);
        let (s, c) = l.angle.to_radians().sin_cos();
        let alpha = (l.strength * 255.0) as u32;
        Some(([0.0, c * size * 0.18, s * size * 0.18, size * 0.06], (l.color & 0x00FF_FFFF) | (alpha << 24)))
    }

    /// (40) ضوء حافة: قطع الحدود الي وجهها للضوء.
    pub fn rim(&self, pts: &[(f32, f32, f32)]) -> Vec<(Vec<(f32, f32, f32)>, f32, u32)> {
        let Some(l) = self.m.light.filter(|l| self.on && l.rim > 0.0) else { return vec![] };
        let n = pts.len();
        if n < 3 { return vec![]; }
        let area: f32 = (0..n).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % n]); a.0 * b.1 - b.0 * a.1 }).sum();
        let turn = if area >= 0.0 { 1.0 } else { -1.0 };
        let (ls, lc) = l.angle.to_radians().sin_cos();
        let (mut out, mut run) = (vec![], vec![]);
        let width = 3.0 + l.rim * 9.0;
        for i in 0..=n {
            let (a, b) = (pts[i % n], pts[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = dx.hypot(dy).max(1e-6);
            let normal = (dy / len * turn, -dx / len * turn);
            if i < n && normal.0 * lc + normal.1 * ls > 0.45 {
                let inset = width * 0.6;
                if run.is_empty() { run.push((a.0 - normal.0 * inset, a.1 - normal.1 * inset, 0.2)); }
                run.push((b.0 - normal.0 * inset, b.1 - normal.1 * inset, 1.0));
            } else if run.len() > 1 {
                if let Some(e) = run.last_mut() { e.2 = 0.2; }
                out.push((std::mem::take(&mut run), width, l.rim_color));
            } else {
                run.clear();
            }
        }
        out
    }

    /// (1) يقسم الخط لقطع، كل قطعة بلونها من التدرج.
    pub fn gradient(&self, id: Id, pts: &[(f32, f32, f32)]) -> Option<Vec<(Vec<(f32, f32, f32)>, u32)>> {
        let colors = self.m.line_grad.get(&id).filter(|_| self.on && pts.len() > 1)?;
        let dense: Vec<(f32, f32, f32)> = {
            let mut v = vec![pts[0]];
            for w in pts.windows(2) {
                let n = (((w[1].0 - w[0].0).hypot(w[1].1 - w[0].1) / 6.0).ceil() as usize).clamp(1, 64);
                for i in 1..=n { let t = i as f32 / n as f32; v.push((lerp(w[0].0, w[1].0, t), lerp(w[0].1, w[1].1, t), lerp(w[0].2, w[1].2, t))); }
            }
            v
        };
        let mut len = vec![0.0f32];
        for w in dense.windows(2) { len.push(len.last().unwrap() + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)); }
        let total = len.last().unwrap().max(1e-3);
        let steps = 24usize;
        let mut out = vec![];
        let mut start = 0;
        for k in 0..steps {
            let limit = total * (k + 1) as f32 / steps as f32;
            let mut end = start;
            while end + 1 < dense.len() && len[end] < limit { end += 1; }
            if end > start { out.push((dense[start..=end].to_vec(), ramp(colors, (k as f32 + 0.5) / steps as f32))); start = end; }
        }
        Some(out)
    }

    /// (43) تغويش حسب البعد عن التركيز.
    pub fn blur(&self, z: f32) -> f32 {
        match self.m.dof { Some((focus, k)) if self.on => ((z - focus).abs() / 500.0 * k).min(60.0), _ => 0.0 }
    }
}

/// (32) غبار الأحداث: دوائر تكبر وتختفي خلال 10 إطارات.
pub fn dust(m: &More, frame: f32) -> Vec<(Vec<(f32, f32)>, f32)> {
    let mut out = vec![];
    for e in &m.events {
        let age = frame - e.frame as f32;
        if !(0.0..10.0).contains(&age) { continue; }
        let t = age / 10.0;
        for i in 0..7 {
            let side = (i as f32 - 3.0) / 3.0;
            let (x, y) = (e.x + side * e.size * (0.4 + t), e.y - t * e.size * 0.3 * (1.0 - side.abs() * 0.5));
            let r = e.size * (0.12 + t * 0.2) * (1.0 - side.abs() * 0.3);
            out.push(((0..14).map(|k| { let (s, c) = (k as f32 / 14.0 * std::f32::consts::TAU).sin_cos(); (x + c * r, y + s * r * 0.75) }).collect(), 0.6 * (1.0 - t)));
        }
    }
    out
}

/// (41) بيضوية ظل تحت الطبقة.
pub fn contact(shapes: &[Vec<(f32, f32)>]) -> Option<Vec<(f32, f32)>> {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in shapes.iter().flatten() { b = (b.0.min(*x), b.1.min(*y), b.2.max(*x), b.3.max(*y)); }
    if b.0 > b.2 { return None; }
    let (cx, rx) = ((b.0 + b.2) / 2.0, (b.2 - b.0) * 0.48);
    let ry = (rx * 0.18).max(4.0);
    Some((0..32).map(|k| { let (s, c) = (k as f32 / 32.0 * std::f32::consts::TAU).sin_cos(); (cx + c * rx, b.3 + s * ry) }).collect())
}
