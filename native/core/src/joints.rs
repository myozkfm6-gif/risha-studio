//! مصلّح المفاصل: يلوي كل مفصل فعلياً ويقيس ثلاث عيوب ويصلحها:
//! - `pinch` الكوع/الركبة ينعصر لما ينثني: المزج العادي بين عظمتين يقصّر النص. نبدله بلفّ حقيقي حول المفصل (العرض يبقى نفسه).
//! - `tear` نقاط متجاورة وحدة على العظمة هاي ووحدة على ذيج: ينمط الخط بينهم. نوزع الانتقال على عرض الطرف.
//! - `gap` قطعتين منفصلتين وتبين فتحة بيناتهم: نحط جواهم رقعة بلون القطعة، ما تبين إلا بمكان الفتحة.
//! شكل الشخصية وهي واگفة ما يتغير.
use crate::geom::{point_in_polygon, Affine};
use crate::model::*;
use crate::render::{posed_points, FrameCtx};
use crate::rig;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Fault { pub bone: Id, pub name: String, pub kind: String, /// نسبة العيب: 0 سليم، 1 خربان كامل
    pub value: f32, pub layers: Vec<Id>, pub x: f32, pub y: f32,
    /// زاوية الراحة ونص عرض الطرف (للمعاينة)
    pub rot: f32, pub half: f32 }
#[derive(Clone, Debug, Serialize)]
pub struct Fixed { pub bone: Id, pub name: String, pub kind: String, pub before: f32, pub after: f32 }

/// أقل عيب ينشاف بالعين
const PINCH: f32 = 0.12;
const TEAR: f32 = 0.6;
const GAP: f32 = 0.12;
pub const PATCH: &str = "رقعة مفصل";

/// أساس القياس: وضع الراحة ومفصل واحد ملوي.
struct Base { pose: crate::anim::Pose, locals: Vec<crate::anim::Local> }
fn base(doc: &Document) -> Base { Base { pose: crate::render::frame_ctx(doc, 0.0).pose, locals: rig::rest_locals(doc) } }
fn bent(doc: &Document, b: &Base, bi: usize, angle: f32) -> FrameCtx {
    let mut l = b.locals.clone(); l[bi].rot += angle;
    let world = rig::world(doc, &l); let skin = rig::skin_matrices(doc, &world);
    FrameCtx { pose: b.pose.clone(), world, skin, warps: vec![], turned: vec![] }
}

/// مفصل حقيقي: عظمة إلها أب، والأب ينتهي عندها تقريباً (كوع، ركبة، كتف، كاحل).
struct Joint2 { bi: usize, pi: usize, at: (f32, f32), /// اتجاه الطرف عند المفصل
    dir: (f32, f32), /// نص عرض الطرف
    half: f32, layers: Vec<usize> }

fn weight_of(w: &SkinW, id: Id) -> f32 { w.pairs().iter().filter(|p| p.0 == id).map(|p| p.1).sum() }

/// كل عظام المفصل تحته (الكف والأصابع ويا الساعد).
fn kin(doc: &Document, bi: usize) -> Vec<bool> {
    let mut out = vec![false; doc.bones.len()];
    for i in 0..doc.bones.len() { let mut c = Some(i); let mut n = 0; while let Some(k) = c { if k == bi { out[i] = true; break; } n += 1; if n > 64 { break; } c = doc.bones[k].parent.and_then(|p| doc.bone_index(p)); } }
    out
}

fn live(doc: &Document, b: &Base, li: usize) -> bool { let l = &doc.layers[li]; l.visible && !l.ground && l.kind == LayerKind::Draw && b.pose.layer_opacity[li] > 0.05 && !l.cells.is_empty() }

fn find(doc: &Document, b: &Base, only: Option<&std::collections::BTreeSet<Id>>) -> Vec<Joint2> {
    if doc.bones.is_empty() { return vec![]; }
    let world = rig::world(doc, &b.locals);
    let rest = bent(doc, b, 0, 0.0);
    let inf: Vec<Vec<usize>> = doc.layers.iter().map(|l| crate::intel::layer_influence(l).0.iter().filter_map(|x| doc.bone_index(*x)).collect()).collect();
    let polys: Vec<Vec<Vec<(f32, f32)>>> = (0..doc.layers.len()).map(|i| if live(doc, b, i) && !inf[i].is_empty() { crate::render::layer_shapes(doc, &rest, i, 0, None) } else { vec![] }).collect();
    let ys = || polys.iter().flatten().flatten().map(|p| p.1);
    let tall = ys().fold(f32::MIN, f32::max) - ys().fold(f32::MAX, f32::min);
    let mut out = vec![];
    for (bi, bone) in doc.bones.iter().enumerate() {
        if bone.hidden || only.is_some_and(|o| !o.contains(&bone.id)) { continue; }
        let Some(pi) = bone.parent.and_then(|p| doc.bone_index(p)) else { continue };
        if bone.length < 4.0 || doc.bones[pi].length < 4.0 { continue; }
        let at = (world[bi].tx, world[bi].ty);
        let ((ax, ay), (bx, by)) = rig::bone_segment(doc, &world, pi);
        let plen = (bx - ax).hypot(by - ay);
        // المفصل لازم بنهاية الأب، مو بنصه (الكتف على الصدر ما ينحسب كوع)
        if (at.0 - bx).hypot(at.1 - by) > plen * 0.35 { continue; }
        let ((cx, cy), (dx, dy)) = rig::bone_segment(doc, &world, bi);
        let clen = (dx - cx).hypot(dy - cy).max(1e-3);
        let u = ((bx - ax) / plen.max(1e-3), (by - ay) / plen.max(1e-3)); let v = ((dx - cx) / clen, (dy - cy) / clen);
        let m = (u.0 + v.0, u.1 + v.1); let ml = m.0.hypot(m.1);
        // مطوي على روحه بوضع الرسم: ما نعرف اتجاهه
        if ml < 0.5 { continue; }
        let dir = (m.0 / ml, m.1 / ml);
        let under = kin(doc, bi);
        let (mut near, mut half) = (vec![], f32::MAX);
        for (li, ps) in polys.iter().enumerate() {
            if ps.is_empty() || !inf[li].iter().any(|&i| i == pi || under[i]) { continue; }
            if !ps.iter().any(|p| point_in_polygon(at.0, at.1, p)) { continue; }
            // لطبقة وحدة تعبر المفصل، عرضها هو عرض الطرف
            near.push(li);
        }
        if near.is_empty() { continue; }
        let reach = plen.min(clen) * 0.9;
        for side in [-1.0f32, 1.0] {
            let n = (-dir.1 * side, dir.0 * side); let step = reach / 60.0; let mut d = 0.0;
            while d < reach { let q = (at.0 + n.0 * d, at.1 + n.1 * d); if !near.iter().any(|&li| polys[li].iter().any(|p| point_in_polygon(q.0, q.1, p))) { break; } d += step; }
            half = half.min(d);
        }
        // حواجب ورموش وخطوط رفيعة: مو أطراف
        if half < (tall * 0.014).max(1.5) || half >= reach * 0.98 { continue; }
        out.push(Joint2 { bi, pi, at, dir, half, layers: near });
    }
    out
}

/// زوايا الاختبار: 80 درجة للجهتين، وبحدود العظمة إذا إلها حدود.
fn bends(doc: &Document, bi: usize) -> Vec<f32> {
    [-1.4f32, 1.4].into_iter().map(|a| match doc.bones[bi].limit { Some(l) => a.clamp(l[0].min(l[1]).min(0.0), l[0].max(l[1]).max(0.0)), None => a }).filter(|a: &f32| a.abs() > 0.35).collect()
}

/// (عصر، شگ) لخطوط تعبر المفصل
fn skin_faults(doc: &Document, b: &Base, j: &Joint2) -> (f32, f32) {
    let under = kin(doc, j.bi);
    let rest = bent(doc, b, j.bi, 0.0);
    let (mut pinch, mut tear) = (0.0f32, 0.0f32);
    for a in bends(doc, j.bi) {
        let ctx = bent(doc, b, j.bi, a);
        let jp = (ctx.world[j.bi].tx, ctx.world[j.bi].ty);
        for &li in &j.layers {
            let l = &doc.layers[li];
            for s in &l.cells[0].strokes {
                let Some(w) = &s.skin else { continue };
                if w.len() != s.points.len() || !w.iter().any(|w| w.pairs().iter().any(|p| p.0 == doc.bones[j.pi].id)) || !w.iter().any(|w| w.pairs().iter().any(|p| doc.bone_index(p.0).is_some_and(|i| under[i]))) { continue; }
                let (r, q) = (posed_points(doc, &rest, l, s), posed_points(doc, &ctx, l, s));
                let n = r.len();
                for i in 0..n {
                    let d0 = (r[i].0 - j.at.0, r[i].1 - j.at.1);
                    let (along, across) = (d0.0 * j.dir.0 + d0.1 * j.dir.1, (d0.1 * j.dir.0 - d0.0 * j.dir.1).abs());
                    // بس النقاط الممزوجة بين العظمتين: غيرها يحركها شي ثاني ومو عصر
                    let mix = weight_of(&w[i], doc.bones[j.pi].id).min(weight_of(&w[i], doc.bones[j.bi].id));
                    // نقاط موهو (بإزاحات) منحنيات محسوبة بالضبط مثل موهو: مو عصر
                    if mix > 0.15 && w[i].d0 == [0.0; 2] && w[i].d1 == [0.0; 2] && along.abs() < j.half * 0.35 && across > j.half * 0.5 && across < j.half * 1.6 {
                        let k = (q[i].0 - jp.0).hypot(q[i].1 - jp.1) / d0.0.hypot(d0.1).max(1e-3);
                        pinch = pinch.max(1.0 - k);
                    }
                    if i + 1 < n || s.closed {
                        let e = (i + 1) % n;
                        if along.abs() > j.half * 1.6 || across > j.half * 1.6 { continue; }
                        let (x, y) = ((r[e].0 - r[i].0).hypot(r[e].1 - r[i].1), (q[e].0 - q[i].0).hypot(q[e].1 - q[i].1));
                        // ثني 80 درجة يمط الجهة البرانية طبيعي (نص العرض × الزاوية): الشگ هو الزيادة عنه
                        let spare = y - x * 3.0;
                        if spare > j.half * 0.35 { tear = tear.max((spare / j.half).min(1.0)); }
                    }
                }
            }
        }
    }
    (pinch, tear)
}

/// نسبة نقاط قرص المفصل الي تنكشف لما ينثني (قطع منفصلة)
fn gap(doc: &Document, b: &Base, j: &Joint2) -> f32 {
    if j.layers.len() < 2 { return 0.0; }
    // خط واحد يعبر المفصل: الطرف متصل وما بيه فتحة
    let under = kin(doc, j.bi);
    for &li in &j.layers { for s in &doc.layers[li].cells[0].strokes { if let Some(w) = &s.skin {
        let side = |c: bool| w.iter().any(|w| w.pairs().iter().any(|p| p.1 > 0.05 && doc.bone_index(p.0).is_some_and(|i| under[i] == c)));
        if side(true) && side(false) { return 0.0; }
    } } }
    let extra: Vec<usize> = (0..doc.layers.len()).filter(|&i| live(doc, b, i) && doc.layers[i].name.starts_with(PATCH) && doc.layers[i].bone == Some(doc.bones[j.bi].id)).collect();
    let r = j.half * 0.92;
    let spots: Vec<(f32, f32)> = (0..24).flat_map(|i| { let a = i as f32 * std::f32::consts::TAU / 24.0; [0.55f32, 0.8, 1.0].map(|k| (a.cos() * r * k, a.sin() * r * k)) }).collect();
    let cover = |ctx: &FrameCtx| -> Vec<bool> {
        let c = (ctx.world[j.bi].tx, ctx.world[j.bi].ty);
        let ps: Vec<_> = j.layers.iter().chain(&extra).flat_map(|&li| crate::render::layer_shapes(doc, ctx, li, 0, None)).collect();
        spots.iter().map(|s| ps.iter().any(|p| point_in_polygon(c.0 + s.0, c.1 + s.1, p))).collect()
    };
    let at_rest = cover(&bent(doc, b, j.bi, 0.0)).iter().filter(|x| **x).count();
    if at_rest * 100 < spots.len() * 90 { return 0.0; }
    bends(doc, j.bi).into_iter().map(|a| { let n = cover(&bent(doc, b, j.bi, a)).iter().filter(|x| **x).count(); (at_rest as f32 - n as f32) / spots.len() as f32 }).fold(0.0, f32::max)
}

pub fn scan(doc: &Document, only: Option<&std::collections::BTreeSet<Id>>) -> Vec<Fault> {
    let b = base(doc);
    let mut out = vec![];
    for j in find(doc, &b, only) {
        let bone = &doc.bones[j.bi];
        let mut put = |kind: &str, value: f32| out.push(Fault { bone: bone.id, name: bone.name.clone(), kind: kind.into(), value, layers: j.layers.iter().map(|&i| doc.layers[i].id).collect(), x: j.at.0, y: j.at.1, rot: b.locals[j.bi].rot, half: j.half });
        let (p, t) = skin_faults(doc, &b, &j);
        if t >= TEAR { put("tear", t); } else if p >= PINCH { put("pinch", p); }
        let g = gap(doc, &b, &j); if g >= GAP { put("gap", g); }
    }
    out.sort_by(|a, b| b.value.total_cmp(&a.value));
    out
}

/// يصلح ويرجع كل عيب قبل وبعد. الي ما يتحسن يرجع مثل ما چان.
pub fn fix(doc: &mut Document, only: Option<&std::collections::BTreeSet<Id>>) -> Vec<Fixed> {
    let faults = scan(doc, only);
    apply(doc, faults)
}

/// مفاصل مدورة من أول ما تنبني العظام (الكوع والركبة ما ينعصرون)، بلا ما نضيف طبقات.
pub fn soften(doc: &mut Document) -> usize {
    let faults: Vec<Fault> = scan(doc, None).into_iter().filter(|f| f.kind != "gap").collect();
    apply(doc, faults).len()
}

fn apply(doc: &mut Document, faults: Vec<Fault>) -> Vec<Fixed> {
    let mut out = vec![];
    for f in faults {
        let keep = doc.clone();
        let one = std::collections::BTreeSet::from([f.bone]);
        let b = base(doc);
        let Some(j) = find(doc, &b, Some(&one)).into_iter().next() else { continue };
        match f.kind.as_str() { "gap" => patch(doc, &b, &j), k => round(doc, &j, k == "tear") }
        let b2 = base(doc);
        let after = match find(doc, &b2, Some(&one)).into_iter().next() { Some(j) => match f.kind.as_str() { "gap" => gap(doc, &b2, &j), "tear" => { let (p, t) = skin_faults(doc, &b2, &j); t.max(if p >= PINCH { p } else { 0.0 }) } _ => { let (p, t) = skin_faults(doc, &b2, &j); p.max(if t >= TEAR { t } else { 0.0 }) } }, None => f.value };
        if after > f.value * 0.8 { *doc = keep; continue; }
        out.push(Fixed { bone: f.bone, name: f.name, kind: f.kind, before: f.value, after });
    }
    out
}

/// لفّ حقيقي حول المفصل، وانتقال ناعم بعرض الطرف إذا الأوزان مشگوگة.
fn round(doc: &mut Document, j: &Joint2, blend: bool) {
    let (pid, cid) = (doc.bones[j.pi].id, doc.bones[j.bi].id);
    let h = j.half * 0.9;
    for &li in &j.layers {
        for s in doc.layers[li].cells.iter_mut().flat_map(|c| c.strokes.iter_mut()) {
            let Some(w) = s.skin.as_mut() else { continue };
            if w.len() != s.points.len() { continue; }
            let mut hit = false;
            for (p, w) in s.points.iter().zip(w.iter_mut()) {
                let (a, c) = (weight_of(w, pid), weight_of(w, cid));
                if a.min(c) < 0.02 && a + c < 0.9 { continue; }
                let d = (p.x - j.at.0, p.y - j.at.1);
                let (along, across) = (d.0 * j.dir.0 + d.1 * j.dir.1, (d.1 * j.dir.0 - d.0 * j.dir.1).abs());
                if along.abs() > h * 1.3 || across > j.half * 1.8 { continue; }
                hit = true;
                if blend && a + c > 0.9 { let t = ((along + h) / (2.0 * h)).clamp(0.0, 1.0); let u = t * t * (3.0 - 2.0 * t); *w = SkinW::from_pairs(vec![(pid, 1.0 - u), (cid, u)]); }
            }
            if hit { let n = s.points.len() as u32; match s.joints.as_mut() { Some(k) if k.n == n => k.round = true, _ => s.joints = Some(Box::new(Joints { n, list: vec![], round: true })) } }
        }
    }
}

/// رقعة دائرية جوه القطعتين بلون القطعة وخطها.
fn patch(doc: &mut Document, b: &Base, j: &Joint2) {
    let ctx = bent(doc, b, j.bi, 0.0);
    let mut look: Option<(u32, u32, f32, Brush)> = None;
    // لون القطعة عند المفصل: أعلى تعبئة تغطيه، وخط أعلى قطعة إلها خط
    let mut line: Option<(u32, f32, Brush)> = None;
    for &li in j.layers.iter().rev() {
        let l = &doc.layers[li];
        for s in l.cells[0].strokes.iter().rev() {
            let q: Vec<(f32, f32)> = posed_points(doc, &ctx, l, s).iter().map(|p| (p.0, p.1)).collect();
            if let Some(f) = s.fill { if look.is_none() && f >> 24 > 200 && point_in_polygon(j.at.0, j.at.1, &q) { look = Some((f, s.color, s.width, s.brush)); } }
            if line.is_none() && s.width > 0.4 && s.opacity > 0.5 && s.color >> 24 > 100 && q.iter().any(|p| { let d = (p.0 - j.at.0).hypot(p.1 - j.at.1); d > j.half * 0.8 && d < j.half * 1.3 }) { line = Some((s.color, s.width, s.brush)); }
        }
    }
    let Some((fill, ..)) = look else { return };
    let (color, width, brush) = line.unwrap_or((fill, 0.0, Brush::Pen));
    let r = (j.half - width * 0.5).max(1.0) * 0.97;
    // نقاط الرسم مخزونة بوضع الراحة، ووضع القياس نفسه وضع الراحة
    let n = 40;
    let points = (0..n).map(|i| { let a = i as f32 * std::f32::consts::TAU / n as f32; Pt { x: j.at.0 + a.cos() * r, y: j.at.1 + a.sin() * r, p: 1.0 } }).collect();
    let (id, sid) = (doc.alloc(), doc.alloc());
    let mut l = Layer::new_draw(id, &format!("{PATCH} {}", doc.bones[j.bi].name));
    l.bone = Some(doc.bones[j.bi].id);
    let low = *j.layers.iter().min().unwrap();
    l.group = doc.layers[low].group.clone();
    l.clip = doc.layers[low].clip;
    l.cells[0].strokes.push(Stroke { id: sid, color, width, brush, opacity: 1.0, points, fill: Some(fill), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
    // تختفي ويا قطعتها إذا القطعة خيار بتبديل
    let piece = doc.layers[low].id;
    for o in doc.switches.iter_mut().flat_map(|s| s.options.iter_mut()) { if o.layers.contains(&piece) { o.layers.push(id); } }
    doc.layers.insert(low, l);
}

/// تحويل نقطة على عظمتين متتاليتين بلفّ حول المفصل. `None` إذا الحالة ثانية (يبقى المزج العادي).
pub struct Arc { p: Id, c: Id, rest: (f32, f32), a0: (f32, f32), a1: (f32, f32), m: Affine, turn: f32, grow: f32 }
impl Arc {
    pub fn new(doc: &Document, ctx: &FrameCtx, x: Id, y: Id) -> Option<Arc> {
        let (xi, yi) = (doc.bone_index(x)?, doc.bone_index(y)?);
        let (pi, ci) = if doc.bones[yi].parent == Some(x) { (xi, yi) } else if doc.bones[xi].parent == Some(y) { (yi, xi) } else { return None };
        let (ma, mc) = (ctx.skin[pi], ctx.skin[ci]);
        let o = (ctx.world[ci].tx, ctx.world[ci].ty);
        let rest = mc.invert()?.apply(o.0, o.1);
        let d = ma.invert()?.mul(&mc);
        let z = d.apply(0.0, 0.0); let e = d.apply(1.0, 0.0); let g = d.apply(0.0, 1.0);
        let (ex, ey) = ((e.0 - z.0, e.1 - z.1), (g.0 - z.0, g.1 - z.1));
        let det = ex.0 * ey.1 - ex.1 * ey.0;
        // قلب مراية: ما ينلف
        if det <= 1e-4 { return None; }
        Some(Arc { p: doc.bones[pi].id, c: doc.bones[ci].id, rest, a0: ma.apply(rest.0, rest.1), a1: o, m: ma, turn: (ex.1 - ey.0).atan2(ex.0 + ey.1), grow: det.sqrt() })
    }
    pub fn of(&self, x: Id, y: Id) -> bool { self.p == x && self.c == y || self.p == y && self.c == x }
    pub fn child(&self) -> Id { self.c }
    pub fn apply(&self, x: f32, y: f32, u: f32) -> (f32, f32) {
        let (s, c) = (self.turn * u).sin_cos(); let k = 1.0 + (self.grow - 1.0) * u;
        let d = ((x - self.rest.0) * k, (y - self.rest.1) * k);
        let q = self.m.apply(d.0 * c - d.1 * s, d.0 * s + d.1 * c); let z = self.m.apply(0.0, 0.0);
        (self.a0.0 + (self.a1.0 - self.a0.0) * u + q.0 - z.0, self.a0.1 + (self.a1.1 - self.a0.1) * u + q.1 - z.1)
    }
}
