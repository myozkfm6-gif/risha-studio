//! أدوات الاستوديو: حالة العظام، طلاء الأوزان، تحرير الشبكة، تسلسل المشوهات، IK/FK والقطب والمسامير،
//! العصي المتحكمة بالخصائص، تبديل الرسومات بالزاوية، طبقات الحركة، محرر المنحنيات، حلقات الحركة.
//! كل تعديل أمر واحد ينرجع بالتراجع، ويشتغل فوق الأنظمة الموجودة (ما يكررها).
use crate::anim::{self, upsert_key};
use crate::command::Command;
use crate::fx::Fx;
use crate::model::*;
use crate::{render, rig, weights, Engine};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// مشغّل طبقة تبديل: عصا تحكم أو زاوية عظمة تختار الرسمة بدل مفاتيح الخط الزمني.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Drive {
    pub switch: Id,
    /// "stick" أو "angle"
    pub kind: String,
    pub source: Id,
    /// محور العصا: "x" أو "y"
    #[serde(default)]
    pub axis: String,
    /// زاوية كل خيار بالدرجات (للنوع angle).
    #[serde(default)]
    pub angles: Vec<f32>,
}

/// الخيار الي يختاره المشغّل بهالوضع.
pub fn drive_choice(doc: &Document, d: &Drive, pose: &anim::Pose, options: usize) -> Option<u32> {
    if options == 0 { return None; }
    match d.kind.as_str() {
        "stick" => {
            let i = doc.controllers.iter().position(|c| c.id == d.source)?;
            let v = pose.controllers[i][if d.axis == "y" { 1 } else { 0 }];
            Some((((v + 1.0) * 0.5 * options as f32) as u32).min(options as u32 - 1))
        }
        "angle" => {
            let i = doc.bone_index(d.source)?;
            let w = rig::world_part(doc, &pose.locals, &[i]);
            let a = w[i].angle().to_degrees();
            let gap = |b: f32| crate::geom::wrap_angle((a - b).to_radians()).abs();
            d.angles.iter().take(options).enumerate().filter(|x| x.1.is_finite())
                .min_by(|x, y| gap(*x.1).total_cmp(&gap(*y.1))).map(|x| x.0 as u32)
        }
        _ => None,
    }
}

fn f(a: &Value, k: &str) -> Result<f32, String> { a.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).filter(|x| x.is_finite()).ok_or(format!("حقل ناقص: {k}")) }
fn u(a: &Value, k: &str) -> Result<u64, String> { a.get(k).and_then(|x| x.as_u64()).ok_or(format!("حقل ناقص: {k}")) }
fn ids(a: &Value, k: &str) -> Vec<Id> { a.get(k).and_then(|x| x.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default() }
fn frame_of(a: &Value) -> f32 { a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as f32 }

// ---------------------------------------------------------------- حالة العظام
/// كل العظام بترتيب الشجرة (الأب ثم أبناؤه) ويا مجموعتها وحالة ظهورها.
pub fn bone_status(doc: &Document) -> Vec<Value> {
    let groups = crate::limbs::groups(doc);
    let groups = serde_json::to_value(groups).unwrap_or_default();
    let mut drawer = std::collections::HashMap::new();
    for set in &doc.drawers { for d in &set.drawers { for b in &d.bones { drawer.insert(*b, d.name.clone()); } } }
    let n = doc.bones.len();
    let idx: std::collections::HashMap<Id, usize> = doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    let mut kids = vec![vec![]; n];
    let mut roots = vec![];
    for (i, b) in doc.bones.iter().enumerate() {
        match b.parent.and_then(|p| idx.get(&p)) { Some(&p) => kids[p].push(i), None => roots.push(i) }
    }
    let mut out = Vec::with_capacity(n);
    let mut seen = vec![false; n];
    let mut stack: Vec<(usize, usize, usize)> = roots.iter().rev().map(|&i| (i, 0, i)).collect();
    while let Some((i, depth, root)) = stack.pop() {
        if std::mem::replace(&mut seen[i], true) { continue; }
        let b = &doc.bones[i];
        let group = drawer.get(&b.id).cloned()
            .or_else(|| b.group.clone().filter(|g| !g.is_empty()))
            .or_else(|| b.owner.clone().filter(|g| !g.is_empty()));
        let r = &doc.bones[root];
        out.push(json!({"id": b.id, "name": b.name, "parent": b.parent, "depth": depth, "hidden": b.hidden, "locked": b.locked,
            "part": b.part, "group": group, "root": r.id, "root_name": r.owner.clone().filter(|o| !o.is_empty()).unwrap_or_else(|| r.name.clone()),
            "children": kids[i].len(), "limb": groups.get(b.id.to_string())}));
        for &k in kids[i].iter().rev() { stack.push((k, depth + 1, root)); }
    }
    out
}

// ---------------------------------------------------------------- الأوزان
fn share(w: &mut SkinW, bone: Id, strength: f32) {
    let mut pairs = w.pairs();
    let cur = pairs.iter().find(|e| e.0 == bone).map_or(0.0, |e| e.1);
    let target = (cur + strength).clamp(0.0, 1.0);
    let others: f32 = pairs.iter().filter(|e| e.0 != bone).map(|e| e.1).sum();
    pairs.retain(|e| e.0 != bone);
    let k = if others > 0.0 { (1.0 - target) / others } else { 0.0 };
    let mut v: Vec<(Id, f32)> = pairs.into_iter().map(|(b, wt)| (b, wt * k)).collect();
    if target > 0.0 { v.push((bone, target)); }
    if v.is_empty() { v.push((bone, 1.0)); }
    *w = SkinW::from_pairs(v);
}

const NONE: fn() -> SkinW = || SkinW::two(0, 0.0, 0, 0.0);

/// طلاء الأوزان على المكان الظاهر بالإطار (مو وضع الراحة)، للرسم ولشبكة الصورة.
pub fn paint_weights(doc: &mut Document, layer: Id, bone: Id, frame: f32, x: f32, y: f32, radius: f32, strength: f32) -> Result<usize, String> {
    if doc.bone(bone).is_none() { return Err("العظمة غير موجودة".into()); }
    let snap = doc.clone();
    let ctx = render::frame_ctx(&snap, frame);
    let src = snap.layer(layer).ok_or("الطبقة غير موجودة")?;
    let fi = frame.floor() as u32;
    let r2 = radius.max(1.0).powi(2);
    let fall = |px: f32, py: f32| { let d2 = (px - x).powi(2) + (py - y).powi(2); (d2 <= r2).then(|| 1.0 - (d2 / r2).sqrt()) };
    let mut n = 0;
    if src.kind == LayerKind::Image {
        let m = src.image.as_ref().and_then(|i| i.mesh.as_ref()).ok_or("الصورة بدون شبكة: سوّي «شبكة تشويه للصورة» أول")?;
        let posed = render::posed_mesh(&snap, &ctx, m);
        let mesh = doc.layer_mut(layer).unwrap().image.as_mut().unwrap().mesh.as_mut().unwrap();
        mesh.skin.resize(mesh.rest.len(), NONE());
        for (i, p) in posed.iter().enumerate() {
            if let Some(k) = fall(p.0, p.1) { share(&mut mesh.skin[i], bone, strength * k); n += 1; }
        }
        return Ok(n);
    }
    let ci = Document::cell_index_at(src, fi).ok_or("ماكو رسم بهالإطار")?;
    let posed: Vec<Vec<(f32, f32)>> = src.cells[ci].strokes.iter().map(|s| {
        let p = render::posed_points(&snap, &ctx, src, s);
        // التنعيم ممكن يغيّر عدد النقاط: ناخذ أقرب نقطة بالنسبة
        let n = s.points.len();
        (0..n).map(|i| { let j = if p.len() == n { i } else { i * p.len().saturating_sub(1) / n.saturating_sub(1).max(1) }; p.get(j).map_or((f32::MAX, f32::MAX), |q| (q.0, q.1)) }).collect()
    }).collect();
    let rigid = src.bone;
    let l = doc.layer_mut(layer).unwrap();
    // طبقة مربوطة صلباً: نحوّل الربط لأوزان حتى ينرسم فوقه
    if let Some(b) = rigid {
        for s in l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()) { s.skin = Some(vec![SkinW::two(b, 1.0, 0, 0.0); s.points.len()]); }
        l.bone = None;
    }
    for (s, pts) in l.cells[ci].strokes.iter_mut().zip(&posed) {
        let len = s.points.len();
        if !pts.iter().any(|p| fall(p.0, p.1).is_some()) { continue; }
        let skin = s.skin.get_or_insert_with(|| vec![NONE(); len]);
        skin.resize(len, NONE());
        for (p, w) in pts.iter().zip(skin.iter_mut()) {
            if let Some(k) = fall(p.0, p.1) { share(w, bone, strength * k); n += 1; }
        }
    }
    Ok(n)
}

/// خريطة التأثير على المكان الظاهر: [x, y, وزن].
pub fn weight_map(doc: &Document, layer: Id, bone: Id, frame: f32) -> Vec<[f32; 3]> {
    let ctx = render::frame_ctx(doc, frame);
    let Some(l) = doc.layer(layer) else { return vec![] };
    let of = |w: Option<&SkinW>| if l.bone == Some(bone) { 1.0 } else { w.map_or(0.0, |w| w.pairs().iter().find(|e| e.0 == bone).map_or(0.0, |e| e.1)) };
    if let Some(m) = l.image.as_ref().and_then(|i| i.mesh.as_ref()) {
        return render::posed_mesh(doc, &ctx, m).iter().enumerate().map(|(i, p)| [p.0, p.1, of(m.skin.get(i))]).collect();
    }
    let Some(ci) = Document::cell_index_at(l, frame.floor() as u32) else { return vec![] };
    let mut out = vec![];
    for s in &l.cells[ci].strokes {
        let p = render::posed_points(doc, &ctx, l, s);
        let n = s.points.len().max(1);
        for (j, q) in p.iter().enumerate() {
            let i = if p.len() == n { j } else { j * (n - 1) / p.len().saturating_sub(1).max(1) };
            out.push([q.0, q.1, of(s.skin.as_ref().and_then(|k| k.get(i)))]);
        }
    }
    // حد أعلى لعدد نقاط العرض حتى الأجهزة الضعيفة ما تتعب
    let step = out.len() / 2500 + 1;
    out.into_iter().step_by(step).collect()
}

/// تنعيم وتطبيع ومرآة أوزان شبكة الصورة (طبقات الرسم إلها دوالها بـ weights).
fn mesh_weights(m: &mut ImageMesh, op: &str, doc: &Document, cx: f32) {
    m.skin.resize(m.rest.len(), NONE());
    let (c, r) = (m.cols as usize + 1, m.rows as usize + 1);
    match op {
        "smooth" => for _ in 0..2 {
            let old = m.skin.clone();
            for j in 0..r { for i in 0..c {
                let k = j * c + i;
                let mut v: Vec<(Id, f32)> = old[k].pairs().into_iter().map(|(b, w)| (b, w * 4.0)).collect();
                if i > 0 { v.extend(old[k - 1].pairs()); }
                if i + 1 < c { v.extend(old[k + 1].pairs()); }
                if j > 0 { v.extend(old[k - c].pairs()); }
                if j + 1 < r { v.extend(old[k + c].pairs()); }
                m.skin[k] = SkinW::from_pairs(v);
            } }
        },
        "mirror" => {
            let old = m.skin.clone();
            let mirrored = |id: Id| {
                let Some(b) = doc.bone(id) else { return id };
                let n = &b.name;
                let other = if let Some(x) = n.strip_suffix("_L") { format!("{x}_R") } else if let Some(x) = n.strip_suffix("_R") { format!("{x}_L") }
                    else if n.contains("يسار") { n.replace("يسار", "يمين") } else if n.contains("يمين") { n.replace("يمين", "يسار") } else { return id };
                doc.bones.iter().find(|x| x.name == other).map_or(id, |x| x.id)
            };
            // النصف الأيسر ينعكس على الأيمن
            for (k, p) in m.rest.iter().enumerate() {
                if p[0] <= cx { continue; }
                let q = [2.0 * cx - p[0], p[1]];
                let best = (0..m.rest.len()).filter(|&s| m.rest[s][0] <= cx)
                    .min_by(|&a, &b| ((m.rest[a][0] - q[0]).powi(2) + (m.rest[a][1] - q[1]).powi(2)).total_cmp(&((m.rest[b][0] - q[0]).powi(2) + (m.rest[b][1] - q[1]).powi(2))));
                if let Some(s) = best { m.skin[k] = SkinW::from_pairs(old[s].pairs().into_iter().map(|(b, w)| (mirrored(b), w)).collect()); }
            }
        }
        _ => for w in m.skin.iter_mut() { *w = SkinW::from_pairs(w.pairs().into_iter().filter(|(b, _)| doc.bone(*b).is_some()).collect()); },
    }
}

fn weights_op(doc: &mut Document, layer: Id, op: &str) -> Result<usize, String> {
    let l = doc.layer(layer).ok_or("الطبقة غير موجودة")?;
    let center = |pts: &mut dyn Iterator<Item = f32>| { let (a, b) = pts.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x))); (a + b) * 0.5 };
    if l.kind == LayerKind::Image {
        let cx = center(&mut l.image.as_ref().and_then(|i| i.mesh.as_ref()).ok_or("الصورة بدون شبكة")?.rest.iter().map(|p| p[0]));
        let snap = doc.clone();
        let m = doc.layer_mut(layer).unwrap().image.as_mut().unwrap().mesh.as_mut().unwrap();
        mesh_weights(m, op, &snap, cx);
        return Ok(m.rest.len());
    }
    match op {
        "smooth" => weights::smooth(doc, layer, 2),
        "mirror" => {
            let cx = center(&mut l.cells.iter().flat_map(|c| c.strokes.iter()).flat_map(|s| s.points.iter().map(|p| p.x)));
            let n = weights::transfer(doc, layer, layer, Some(cx))?;
            Ok(n)
        }
        _ => weights::normalize(doc, layer),
    }
}

// ---------------------------------------------------------------- شبكة الصورة
fn lines(v: &[f32], n: u32) -> Vec<f32> {
    if v.len() == n as usize + 1 { v.to_vec() } else { (0..=n).map(|i| i as f32 / n as f32).collect() }
}

fn cell(lines: &[f32], t: f32) -> (usize, f32) {
    let i = lines.partition_point(|x| *x <= t).clamp(1, lines.len() - 1) - 1;
    (i, ((t - lines[i]) / (lines[i + 1] - lines[i]).max(1e-6)).clamp(0.0, 1.0))
}

fn at(pts: &[(f32, f32)], cols: usize, us: &[f32], vs: &[f32], u: f32, v: f32) -> (f32, f32) {
    let ((i, a), (j, b)) = (cell(us, u), cell(vs, v));
    let g = |i: usize, j: usize| pts[j * (cols + 1) + i];
    let l = |p: (f32, f32), q: (f32, f32), t: f32| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
    l(l(g(i, j), g(i + 1, j), a), l(g(i, j + 1), g(i + 1, j + 1), a), b)
}

/// شبكة بخطوط غير متساوية ← شبكة متساوية كثيفة للرسم (الرسام يعرف المتساوية بس).
pub fn resample(m: &ImageMesh, posed: &[(f32, f32)]) -> (u32, u32, Vec<(f32, f32)>) {
    let (us, vs) = (lines(&m.us, m.cols), lines(&m.vs, m.rows));
    let (cols, rows) = ((m.cols * 2).clamp(24, 48), (m.rows * 2).clamp(24, 48));
    let mut out = Vec::with_capacity(((cols + 1) * (rows + 1)) as usize);
    for j in 0..=rows { for i in 0..=cols { out.push(at(posed, m.cols as usize, &us, &vs, i as f32 / cols as f32, j as f32 / rows as f32)); } }
    (cols, rows, out)
}

/// يعيد بناء الشبكة على خطوط جديدة: المكان والوزن والصلابة تنستوفى من القديمة.
fn reline(m: &ImageMesh, us: Vec<f32>, vs: Vec<f32>) -> ImageMesh {
    let (ou, ov) = (lines(&m.us, m.cols), lines(&m.vs, m.rows));
    let rest: Vec<(f32, f32)> = m.rest.iter().map(|p| (p[0], p[1])).collect();
    let (c, mut out, mut skin, mut rigid) = (m.cols as usize, vec![], vec![], vec![]);
    for &v in &vs { for &u in &us {
        let p = at(&rest, c, &ou, &ov, u, v);
        out.push([p.0, p.1]);
        let ((i, a), (j, b)) = (cell(&ou, u), cell(&ov, v));
        let corners = [(i, j, (1.0 - a) * (1.0 - b)), (i + 1, j, a * (1.0 - b)), (i, j + 1, (1.0 - a) * b), (i + 1, j + 1, a * b)];
        if !m.skin.is_empty() {
            let mut pairs = vec![];
            for (x, y, k) in corners { if k > 0.0 { if let Some(w) = m.skin.get(y * (c + 1) + x) { pairs.extend(w.pairs().into_iter().map(|(bb, wt)| (bb, wt * k))); } } }
            skin.push(SkinW::from_pairs(pairs));
        }
        if !m.rigid.is_empty() { rigid.push(corners.iter().map(|(x, y, k)| m.rigid.get(y * (c + 1) + x).copied().unwrap_or(0.0) * k).sum()); }
    } }
    ImageMesh { cols: us.len() as u32 - 1, rows: vs.len() as u32 - 1, rest: out, skin, rigid, us, vs }
}

/// مكان (u,v) لأقرب نقطة من شبكة مشوهة لـ (x,y).
fn uv_of(m: &ImageMesh, pts: &[(f32, f32)], x: f32, y: f32) -> (f32, f32) {
    let (us, vs) = (lines(&m.us, m.cols), lines(&m.vs, m.rows));
    let mut best = (f32::MAX, 0.5, 0.5);
    for j in 0..=64 { for i in 0..=64 {
        let (u, v) = (i as f32 / 64.0, j as f32 / 64.0);
        let p = at(pts, m.cols as usize, &us, &vs, u, v);
        let d = (p.0 - x).powi(2) + (p.1 - y).powi(2);
        if d < best.0 { best = (d, u, v); }
    } }
    (best.1, best.2)
}

fn insert_line(v: &mut Vec<f32>, t: f32) -> bool {
    if v.len() >= 41 || v.iter().any(|x| (x - t).abs() < 0.015) { return false; }
    v.push(t); v.sort_by(f32::total_cmp); true
}

/// كثافة متكيفة: خطوط قليلة بالأماكن الهادئة وزيادة حوالين المفاصل.
fn adaptive(doc: &Document, layer: Id) -> Result<ImageMesh, String> {
    let l = doc.layer(layer).ok_or("الطبقة غير موجودة")?;
    let m = l.image.as_ref().and_then(|i| i.mesh.as_ref()).ok_or("الصورة بدون شبكة: سوّي «شبكة تشويه للصورة» أول")?;
    let used: BTreeSet<Id> = m.skin.iter().flat_map(|w| w.pairs()).filter(|p| p.1 > 0.05).map(|p| p.0).collect();
    if used.is_empty() { return Err("الشبكة مو مربوطة بعظام".into()); }
    let world = rig::world(doc, &rig::rest_locals(doc));
    let rest: Vec<(f32, f32)> = m.rest.iter().map(|p| (p[0], p[1])).collect();
    let mut us: Vec<f32> = (0..=8).map(|i| i as f32 / 8.0).collect();
    let mut vs = us.clone();
    let mut joints = 0;
    for &b in &used {
        let Some(i) = doc.bone_index(b) else { continue };
        if doc.bones[i].parent.map_or(true, |p| !used.contains(&p)) { continue; }
        let (u, v) = uv_of(m, &rest, world[i].tx, world[i].ty);
        for d in [-0.07, -0.035, 0.0, 0.035, 0.07] {
            insert_line(&mut us, (u + d).clamp(0.0, 1.0));
            insert_line(&mut vs, (v + d).clamp(0.0, 1.0));
        }
        joints += 1;
    }
    if joints == 0 { return Err("ما لگيت مفاصل داخل هالشبكة".into()); }
    Ok(reline(m, us, vs))
}

// ---------------------------------------------------------------- مساعدات المفاتيح
fn key(doc: &mut Document, target: Target, channel: Channel, frame: f32, value: f32, interp: Interp) {
    let i = match doc.tracks.iter().position(|t| t.target == target && t.channel == channel) {
        Some(i) => i,
        None => { doc.tracks.push(Track { target, channel, keys: vec![] }); doc.tracks.len() - 1 }
    };
    upsert_key(&mut doc.tracks[i].keys, Key { frame, value, interp });
}

fn chain_tip(doc: &Document, locals: &[anim::Local], chain: &IkChain) -> Option<(f32, f32)> {
    let i = doc.bone_index(*chain.bones.last()?)?;
    let w = rig::world_part(doc, locals, &[i]);
    Some(w[i].apply(doc.bones[i].length, 0.0))
}

/// يسوي عظمة جديدة مستقلة (هدف أو قطب) بمكان على المشهد.
fn free_bone(doc: &mut Document, name: String, x: f32, y: f32) -> Id {
    let id = doc.alloc();
    let owner = doc.bones.iter().find(|b| b.parent.is_none()).and_then(|b| b.owner.clone());
    let mut b = Bone::new(id, &name, None, x, y, 0.0, 18.0);
    b.color = 0xFF16B8C8; b.owner = owner;
    doc.bones.push(b);
    id
}

fn pin_of(doc: &Document, chain: Id) -> Option<usize> { doc.fx.iter().position(|f| matches!(f, Fx::IkPin { chain: c, .. } if *c == chain)) }

fn next_fx(doc: &mut Document) -> Id { doc.alloc() }

/// يضيف قيد IK (هدف بطرف السلسلة) إذا ماكو، ويرجع مكانه بقائمة المؤثرات.
fn ensure_pin(doc: &mut Document, chain: Id, frame: f32) -> Result<usize, String> {
    if let Some(i) = pin_of(doc, chain) { return Ok(i); }
    let c = doc.ik_chains.iter().find(|c| c.id == chain).cloned().ok_or("السلسلة غير موجودة")?;
    let pose = anim::evaluate(doc, frame);
    let (x, y) = chain_tip(doc, &pose.locals, &c).ok_or("السلسلة فاضية")?;
    let target = free_bone(doc, format!("هدف {}", c.name), x, y);
    let id = next_fx(doc);
    doc.fx.push(Fx::IkPin { id, chain, target, blend: vec![], pole: None });
    Ok(doc.fx.len() - 1)
}

/// تبديل IK/FK بإطار بدون قفزة: نطابق المفاتيح أولاً ثم نحط مفتاح التبديل.
pub fn ikfk(doc: &mut Document, chain: Id, frame: f32, ik: f32) -> Result<(), String> {
    let frame = frame.round();
    let fx = ensure_pin(doc, chain, frame)?;
    let c = doc.ik_chains.iter().find(|c| c.id == chain).cloned().ok_or("السلسلة غير موجودة")?;
    let now = anim::evaluate(doc, frame);
    let prev = match &doc.fx[fx] { Fx::IkPin { blend, .. } => crate::fx::blend_at(blend, (frame - 1.0).max(0.0)), _ => 1.0 };
    let target = match &doc.fx[fx] { Fx::IkPin { target, .. } => *target, _ => 0 };
    if ik < 0.5 {
        // لـ FK: زوايا الحل الحالي تنكتب مفاتيح دوران
        for b in &c.bones {
            if let Some(i) = doc.bone_index(*b) { key(doc, Target::Bone(*b), Channel::Rot, frame, now.locals[i].rot, Interp::Linear); }
        }
    } else if let (Some(i), Some((x, y))) = (doc.bone_index(target), chain_tip(doc, &now.locals, &c)) {
        // لـ IK: الهدف يروح لطرف السلسلة الحالي
        let parent = doc.bones[i].parent.and_then(|p| doc.bone_index(p));
        let (x, y) = match parent { Some(p) => rig::world(doc, &now.locals)[p].invert().unwrap_or_default().apply(x, y), None => (x, y) };
        key(doc, Target::Bone(target), Channel::X, frame, x, Interp::Linear);
        key(doc, Target::Bone(target), Channel::Y, frame, y, Interp::Linear);
    }
    if let Fx::IkPin { blend, .. } = &mut doc.fx[fx] {
        blend.retain(|k| (k[0] - frame).abs() > 0.5 && (k[0] - (frame - 1.0)).abs() > 0.5);
        if frame >= 1.0 { blend.push([frame - 1.0, prev]); }
        blend.push([frame, ik.clamp(0.0, 1.0)]);
        blend.sort_by(|a, b| a[0].total_cmp(&b[0]));
    }
    Ok(())
}

fn pole(doc: &mut Document, chain: Id, on: bool, frame: f32) -> Result<(), String> {
    let fx = ensure_pin(doc, chain, frame)?;
    let c = doc.ik_chains.iter().find(|c| c.id == chain).cloned().ok_or("السلسلة غير موجودة")?;
    if c.bones.len() != 2 { return Err("هدف القطب للسلسلة المكونة من عظمتين (فخذ وساق، عضد وساعد)".into()); }
    let old = match &doc.fx[fx] { Fx::IkPin { pole, .. } => *pole, _ => None };
    if !on {
        if let Fx::IkPin { pole, .. } = &mut doc.fx[fx] { *pole = None; }
        if let Some(p) = old { doc.bones.retain(|b| b.id != p); doc.tracks.retain(|t| t.target != Target::Bone(p)); }
        return Ok(());
    }
    if old.is_some() { return Ok(()); }
    let pose = anim::evaluate(doc, frame);
    let w = rig::world(doc, &pose.locals);
    let (a, b) = (doc.bone_index(c.bones[0]).ok_or("عظمة ناقصة")?, doc.bone_index(c.bones[1]).ok_or("عظمة ناقصة")?);
    let root = (w[a].tx, w[a].ty); let knee = (w[b].tx, w[b].ty); let tip = w[b].apply(doc.bones[b].length, 0.0);
    // القطب برا المفصل بنفس جهة انثنائه الحالي
    let mid = ((root.0 + tip.0) / 2.0, (root.1 + tip.1) / 2.0);
    let (mut dx, mut dy) = (knee.0 - mid.0, knee.1 - mid.1);
    if dx.hypot(dy) < 1.0 { dx = -(tip.1 - root.1); dy = tip.0 - root.0; }
    let len = dx.hypot(dy).max(1e-3); let far = doc.bones[a].length.max(30.0);
    let id = free_bone(doc, format!("قطب {}", c.name), knee.0 + dx / len * far, knee.1 + dy / len * far);
    if let Fx::IkPin { pole, .. } = &mut doc.fx[fx] { *pole = Some(id); }
    Ok(())
}

// ---------------------------------------------------------------- قيم العظمة بدون طبقة
fn channel_of(l: &anim::Local, ch: Channel) -> Option<f32> {
    Some(match ch { Channel::X => l.x, Channel::Y => l.y, Channel::Rot => l.rot, Channel::Sx => l.sx, Channel::Sy => l.sy, _ => return None })
}

/// مفتاح المستخدم وهو مختار طبقة حركة: نخزن بالطبقة الفرق عن الحركة الأساسية.
pub fn key_into_layer(doc: &Document, strip: Id, bone: Id, channel: Channel, frame: f32, value: f32) -> Option<Vec<Strip>> {
    let si = doc.strips.iter().position(|s| s.id == strip && s.layer && !s.muted)?;
    let bi = doc.bone_index(bone)?;
    let rest = channel_of(&anim::Local::rest(&doc.bones[bi]), channel)?;
    let mut without = doc.clone();
    without.strips.remove(si);
    let base = channel_of(&anim::evaluate_keys(&without, frame).locals[bi], channel)?;
    let k = doc.strips[si].influence.clamp(0.05, 1.0);
    let v = match channel {
        Channel::Sx | Channel::Sy => rest * (1.0 + (value / base.abs().max(1e-4).copysign(if base < 0.0 { -1.0 } else { 1.0 }) - 1.0) / k),
        Channel::Rot => rest + crate::geom::wrap_angle(value - base) / k,
        _ => rest + (value - base) / k,
    };
    let mut strips = doc.strips.clone();
    let s = &mut strips[si];
    let t = (frame - s.start).clamp(0.0, s.length);
    let target = Target::Bone(bone);
    let i = match s.tracks.iter().position(|x| x.target == target && x.channel == channel) {
        Some(i) => i,
        None => {
            // أول مفتاح: نثبت الراحة بأول الطبقة حتى التعديل يدخل تدريجياً
            let keys = if t > 0.5 { vec![Key { frame: 0.0, value: rest, interp: Interp::Ease }] } else { vec![] };
            s.tracks.push(Track { target, channel, keys }); s.tracks.len() - 1
        }
    };
    upsert_key(&mut s.tracks[i].keys, Key { frame: t, value: v, interp: Interp::Ease });
    Some(strips)
}

fn new_layer(doc: &mut Document, name: &str) -> Id {
    let id = doc.strips.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    let lane = doc.strips.iter().map(|s| s.lane.unwrap_or(0) + 1).max().unwrap_or(0);
    doc.strips.push(Strip { id, name: name.into(), start: 0.0, length: doc.frames.saturating_sub(1).max(1) as f32, repeat: 1, speed: 1.0, influence: 1.0,
        additive: true, muted: false, tracks: vec![], lane: Some(lane), fade_in: None, fade_out: None, layer: true });
    id
}

/// ينقل مفاتيح عظام من الأساس لطبقة حركة جديدة (تقدر تطفيها أو تخفف تأثيرها).
pub fn keys_to_layer(doc: &mut Document, bones: &[Id], name: &str) -> Result<Id, String> {
    let take = |t: &Track| matches!(t.target, Target::Bone(b) if bones.is_empty() || bones.contains(&b));
    let moved: Vec<Track> = doc.tracks.iter().filter(|t| take(t)).cloned().collect();
    if moved.is_empty() { return Err("ماكو مفاتيح لهالعظام".into()); }
    doc.tracks.retain(|t| !take(t));
    let id = new_layer(doc, name);
    let s = doc.strips.last_mut().unwrap();
    s.tracks = moved;
    Ok(id)
}

// ---------------------------------------------------------------- الحلقات
/// يخلي آخر المدى مثل أوله ويفعّل التكرار.
pub fn make_loop(doc: &mut Document, bones: &[Id], from: f32, to: f32) -> Result<usize, String> {
    if to < from + 2.0 { return Err("المدى قصير".into()); }
    let mine = |d: &Document, t: &Target| match *t {
        Target::Bone(b) => bones.is_empty() || bones.contains(&b),
        Target::Controller(c) => bones.is_empty() || d.controllers.iter().find(|x| x.id == c).is_some_and(|x| x.bindings.iter().any(|x| matches!(x.target, Target::Bone(b) if bones.contains(&b)))),
        _ => false,
    };
    let which: Vec<usize> = (0..doc.tracks.len()).filter(|&i| mine(doc, &doc.tracks[i].target) && !doc.tracks[i].keys.is_empty()).collect();
    if which.is_empty() { return Err("ماكو مفاتيح حتى نسوي حلقة".into()); }
    let mut targets = BTreeSet::new();
    for &i in &which {
        let t = &mut doc.tracks[i];
        let v = anim::sample(&t.keys, from, t.channel == Channel::Rot).unwrap_or(0.0);
        let interp = t.keys.iter().rev().find(|k| k.frame <= from).map_or(Interp::Ease, |k| k.interp);
        t.keys.retain(|k| k.frame >= from && k.frame <= to);
        upsert_key(&mut t.keys, Key { frame: from, value: v, interp });
        upsert_key(&mut t.keys, Key { frame: to, value: v, interp });
        targets.insert(serde_json::to_string(&t.target).unwrap_or_default());
    }
    for s in targets {
        if let Ok(t) = serde_json::from_str::<Target>(&s) { if !doc.cycles.contains(&t) { doc.cycles.push(t); } }
    }
    Ok(which.len())
}

/// أكبر قفزة بين آخر الحلقة وأولها (درجات للدوران، بكسل للمكان).
pub fn loop_gap(doc: &Document, from: f32, to: f32) -> (f32, f32) {
    let (mut deg, mut px) = (0.0f32, 0.0f32);
    for t in &doc.tracks {
        let (Some(a), Some(b)) = (anim::sample(&t.keys, from, false), anim::sample(&t.keys, to, false)) else { continue };
        match t.channel {
            Channel::Rot => deg = deg.max(crate::geom::wrap_angle(b - a).abs().to_degrees()),
            Channel::X | Channel::Y => px = px.max((b - a).abs()),
            _ => {}
        }
    }
    (deg, px)
}

/// مع طبقة حركة مفعّلة: مفاتيح العظام تروح للطبقة (فرق عن الأساس) بدل المسار الأساسي.
pub fn route_keys(doc: &Document, strip: Id, cmd: Command) -> Command {
    fn walk(tmp: &mut Document, strip: Id, c: Command, hit: &mut bool) -> Option<Command> {
        match c {
            Command::SetKey { target: Target::Bone(b), channel, frame, value, interp } => match key_into_layer(tmp, strip, b, channel, frame, value) {
                Some(s) => { tmp.strips = s; *hit = true; None }
                None => Some(Command::SetKey { target: Target::Bone(b), channel, frame, value, interp }),
            },
            Command::Batch { cmds } => Some(Command::Batch { cmds: cmds.into_iter().filter_map(|c| walk(tmp, strip, c, hit)).collect() }),
            c => Some(c),
        }
    }
    fn has(c: &Command) -> bool {
        match c { Command::SetKey { target: Target::Bone(_), .. } => true, Command::Batch { cmds } => cmds.iter().any(has), _ => false }
    }
    if !has(&cmd) || !doc.strips.iter().any(|s| s.id == strip && s.layer) { return cmd; }
    let mut tmp = doc.clone();
    let mut hit = false;
    let rest = walk(&mut tmp, strip, cmd, &mut hit);
    let set = hit.then(|| Command::SetStrips { strips: tmp.strips });
    match (rest, set) {
        (Some(r), Some(s)) => Command::Batch { cmds: vec![r, s] },
        (None, Some(s)) => s,
        (Some(r), None) => r,
        (None, None) => Command::Batch { cmds: vec![] },
    }
}

impl Engine {
    pub(crate) fn pro_call(&mut self, method: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match method {
            "bone_status" => Ok(json!(bone_status(&self.doc))),
            // صورة الإطار بدون كاميرا، للوحات التحرير (الأوزان والشبكة) حتى اللمس يطابق الرسم
            "pro_preview" => {
                let mut d = self.doc.clone();
                d.camera = None;
                d.tracks.retain(|t| t.target != Target::Camera);
                Ok(json!(render::draw_list(&d, frame_of(a), None)))
            }
            "paint_weights" => (|| {
                let (l, b) = (u(a, "layer")?, u(a, "bone")?);
                let (x, y, r, s) = (f(a, "x")?, f(a, "y")?, f(a, "radius")?, f(a, "strength")?);
                let fr = frame_of(a);
                self.edit(|d| paint_weights(d, l, b, fr, x, y, r, s)).map(|n| json!(n))
            })(),
            "weight_map" => (|| Ok(json!(weight_map(&self.doc, u(a, "layer")?, u(a, "bone")?, frame_of(a)))))(),
            "weights_op" => (|| {
                let l = u(a, "layer")?; let op = a.get("op").and_then(|v| v.as_str()).unwrap_or("normalize").to_string();
                self.edit(|d| weights_op(d, l, &op)).map(|n| json!(n))
            })(),
            "mesh_points" => (|| {
                let l = self.doc.layer(u(a, "layer")?).ok_or("الطبقة غير موجودة")?;
                let Some(m) = l.image.as_ref().and_then(|i| i.mesh.as_ref()) else { return Ok(Value::Null) };
                let ctx = render::frame_ctx(&self.doc, frame_of(a));
                let pts: Vec<[f32; 2]> = render::posed_mesh(&self.doc, &ctx, m).into_iter().map(|p| [p.0, p.1]).collect();
                Ok(json!({"cols": m.cols, "rows": m.rows, "points": pts, "rigid": m.rigid}))
            })(),
            "mesh_move" => (|| {
                let (id, i) = (u(a, "layer")?, u(a, "index")? as usize);
                let (dx, dy) = (f(a, "dx")?, f(a, "dy")?);
                let ctx = render::frame_ctx(&self.doc, frame_of(a));
                let m = self.doc.layer(id).and_then(|l| l.image.as_ref()).and_then(|i| i.mesh.as_ref()).ok_or("الصورة بدون شبكة")?;
                let p = *m.rest.get(i).ok_or("نقطة غير موجودة")?;
                // نقلب حركة العظام: السحبة على الشاشة ← إزاحة بوضع الراحة
                let probe = ImageMesh { cols: 1, rows: 1, rest: vec![p, [p[0] + 1.0, p[1]], [p[0], p[1] + 1.0]], skin: m.skin.get(i).map_or(vec![], |w| vec![*w; 3]), rigid: vec![m.rigid.get(i).copied().unwrap_or(0.0); 3], us: vec![], vs: vec![] };
                let q = render::posed_mesh(&self.doc, &ctx, &probe);
                let (ax, ay, bx, by) = (q[1].0 - q[0].0, q[1].1 - q[0].1, q[2].0 - q[0].0, q[2].1 - q[0].1);
                let det = ax * by - bx * ay;
                let (rx, ry) = if det.abs() < 1e-5 { (dx, dy) } else { ((dx * by - bx * dy) / det, (ax * dy - dx * ay) / det) };
                self.edit(|d| { let m = d.layer_mut(id).and_then(|l| l.image.as_mut()).and_then(|i| i.mesh.as_mut()).ok_or("الصورة بدون شبكة")?; m.rest[i] = [p[0] + rx, p[1] + ry]; Ok(Value::Null) })
            })(),
            "mesh_pin" => (|| {
                let (id, i) = (u(a, "layer")?, u(a, "index")? as usize);
                self.edit(|d| {
                    let m = d.layer_mut(id).and_then(|l| l.image.as_mut()).and_then(|i| i.mesh.as_mut()).ok_or("الصورة بدون شبكة")?;
                    m.rigid.resize(m.rest.len(), 0.0);
                    let v = m.rigid.get_mut(i).ok_or("نقطة غير موجودة")?;
                    *v = if *v > 0.5 { 0.0 } else { 1.0 };
                    Ok(json!(*v > 0.5))
                })
            })(),
            "mesh_line" => (|| {
                let id = u(a, "layer")?;
                let (x, y) = (f(a, "x")?, f(a, "y")?);
                let vertical = a.get("axis").and_then(|v| v.as_str()).unwrap_or("col") == "col";
                let remove = a.get("remove").and_then(|v| v.as_bool()).unwrap_or(false);
                let ctx = render::frame_ctx(&self.doc, frame_of(a));
                let m = self.doc.layer(id).and_then(|l| l.image.as_ref()).and_then(|i| i.mesh.as_ref()).ok_or("الصورة بدون شبكة")?;
                let posed = render::posed_mesh(&self.doc, &ctx, m);
                let (pu, pv) = uv_of(m, &posed, x, y);
                let (mut us, mut vs) = (lines(&m.us, m.cols), lines(&m.vs, m.rows));
                let t = if vertical { pu } else { pv };
                let v = if vertical { &mut us } else { &mut vs };
                if remove {
                    if v.len() <= 2 + 1 { return Err("ما يصير نحذف بعد".into()); }
                    let i = (1..v.len() - 1).min_by(|&a, &b| (v[a] - t).abs().total_cmp(&(v[b] - t).abs())).ok_or("ماكو خط")?;
                    v.remove(i);
                } else if !insert_line(v, t) { return Err("أكو خط هنا، أو الشبكة وصلت الحد".into()); }
                let nm = reline(m, us, vs);
                let size = json!({"cols": nm.cols, "rows": nm.rows});
                self.edit(|d| { d.layer_mut(id).unwrap().image.as_mut().unwrap().mesh = Some(nm); Ok(size) })
            })(),
            "mesh_adaptive" => (|| {
                let id = u(a, "layer")?;
                let nm = adaptive(&self.doc, id)?;
                let size = json!({"cols": nm.cols, "rows": nm.rows});
                self.edit(|d| { d.layer_mut(id).unwrap().image.as_mut().unwrap().mesh = Some(nm); Ok(size) })
            })(),
            "mesh_relax" => (|| {
                let id = u(a, "layer")?;
                self.edit(|d| {
                    let m = d.layer_mut(id).and_then(|l| l.image.as_mut()).and_then(|i| i.mesh.as_mut()).ok_or("الصورة بدون شبكة")?;
                    let (c, r) = (m.cols as usize + 1, m.rows as usize + 1);
                    let old = m.rest.clone();
                    // النقاط الداخلية غير المثبتة تقترب من معدل جيرانها
                    for j in 1..r.saturating_sub(1) { for i in 1..c - 1 {
                        let k = j * c + i;
                        if m.rigid.get(k).is_some_and(|v| *v > 0.5) { continue; }
                        for x in 0..2 { m.rest[k][x] = old[k][x] * 0.4 + (old[k - 1][x] + old[k + 1][x] + old[k - c][x] + old[k + c][x]) * 0.15; }
                    } }
                    Ok(Value::Null)
                })
            })(),
            "deformer_set" => (|| {
                let id = u(a, "layer")?;
                let under = a.get("under").and_then(|v| v.as_u64());
                let strength = a.get("strength").and_then(|v| v.as_f64()).map(|v| (v as f32).clamp(0.0, 2.0));
                self.edit(|d| {
                    if let Some(p) = under {
                        if p != 0 {
                            if d.layer(p).and_then(|l| l.lattice.as_ref()).is_none() { return Err("الطبقة الأب لازم بيها قفص تشويه".into()); }
                            let mut c = p;
                            for _ in 0..16 { if c == id { return Err("هذا يسوي حلقة".into()); } c = d.layer(c).and_then(|l| l.plus.as_ref()).map_or(0, |p| p.under); if c == 0 { break; } }
                        }
                        let l = d.layer_mut(id).ok_or("الطبقة غير موجودة")?;
                        let mut pl = l.plus.take().unwrap_or_default(); pl.under = p;
                        l.plus = (*pl != crate::plus::LayerPlus::default()).then_some(pl);
                    }
                    if let Some(s) = strength {
                        let lt = d.layer_mut(id).and_then(|l| l.lattice.as_mut()).ok_or("ماكو قفص تشويه بهالطبقة")?;
                        lt.strength = (s != 1.0).then_some(s);
                    }
                    Ok(Value::Null)
                })
            })(),
            "deformer_list" => Ok(json!(self.doc.layers.iter().map(|l| json!({"id": l.id, "name": l.name, "cage": l.lattice.is_some(),
                "strength": l.lattice.as_ref().and_then(|x| x.strength).unwrap_or(1.0), "under": l.plus.as_ref().map_or(0, |p| p.under)})).collect::<Vec<_>>())),

            // ---------------- IK / FK والمسامير
            "ik_list" => {
                let fr = frame_of(a);
                Ok(json!(self.doc.ik_chains.iter().map(|c| {
                    let pin = pin_of(&self.doc, c.id).map(|i| &self.doc.fx[i]);
                    let (ik, pole) = match pin { Some(Fx::IkPin { blend, pole, .. }) => (crate::fx::blend_at(blend, fr), pole.is_some()), _ => (0.0, false) };
                    json!({"id": c.id, "name": c.name, "bones": c.bones, "pinned": pin.is_some(), "ik": ik, "pole": pole})
                }).collect::<Vec<_>>()))
            }
            "ik_make" => (|| {
                let bone = u(a, "bone")?;
                self.edit(|d| {
                    let b = d.bone(bone).ok_or("العظمة غير موجودة")?;
                    let parent = b.parent.filter(|p| d.bone(*p).is_some()).ok_or("اختار العظمة السفلى (ساعد أو ساق) حتى تنربط ويا أبوها")?;
                    if let Some(c) = d.ik_chains.iter().find(|c| c.bones == [parent, bone]) { return Ok(c.id); }
                    let name = b.name.clone();
                    let id = d.alloc();
                    d.ik_chains.push(IkChain { id, name, bones: vec![parent, bone], bend: 0.0 });
                    Ok(id)
                }).map(|id| json!(id))
            })(),
            "ikfk_set" => (|| {
                let (c, ik) = (u(a, "chain")?, f(a, "ik")?);
                let fr = frame_of(a);
                self.edit(|d| ikfk(d, c, fr, ik)).map(|_| Value::Null)
            })(),
            "ik_pole" => (|| {
                let c = u(a, "chain")?; let on = a.get("on").and_then(|v| v.as_bool()).unwrap_or(true);
                let fr = frame_of(a);
                self.edit(|d| pole(d, c, on, fr)).map(|_| Value::Null)
            })(),
            "pin_bone" => (|| {
                let bone = u(a, "bone")?; let fr = frame_of(a).round();
                let to = a.get("to").and_then(|v| v.as_f64()).map_or(0.0, |v| v as f32);
                self.edit(|d| {
                    let i = d.bone_index(bone).ok_or("العظمة غير موجودة")?;
                    let pose = anim::evaluate(d, fr);
                    let (x, y) = rig::world(d, &pose.locals)[i].apply(d.bones[i].length, 0.0);
                    d.fx.retain(|f| !matches!(f, Fx::Pin { bone: b, .. } if *b == bone));
                    let id = next_fx(d);
                    d.fx.push(Fx::Pin { id, bone, x, y, from: fr, to });
                    Ok(Value::Null)
                })
            })(),
            "unpin_bone" => (|| {
                let bone = u(a, "bone")?;
                self.edit(|d| { d.fx.retain(|f| !matches!(f, Fx::Pin { bone: b, .. } if *b == bone)); Ok(Value::Null) })
            })(),
            "pins" => Ok(json!(self.doc.fx.iter().filter_map(|f| match f { Fx::Pin { bone, from, to, .. } => Some(json!({"bone": bone, "from": from, "to": to})), _ => None }).collect::<Vec<_>>())),

            // ---------------- القيود المتأخرة
            "constraint_list" => Ok(json!(self.doc.fx.iter().filter_map(|f| {
                let name = |id: &Id| self.doc.bone(*id).map_or_else(String::new, |b| b.name.clone());
                match f {
                    Fx::CopyRot { id, bone, source, delay, .. } => Some(json!({"id": id, "kind": "copy_rot", "bone": name(bone), "source": name(source), "delay": delay})),
                    Fx::CopyLoc { id, bone, source, delay, .. } => Some(json!({"id": id, "kind": "copy_loc", "bone": name(bone), "source": name(source), "delay": delay})),
                    Fx::LookAt { id, bone, target, delay, .. } => Some(json!({"id": id, "kind": "look_at", "bone": name(bone), "source": name(target), "delay": delay})),
                    _ => None,
                }
            }).collect::<Vec<_>>())),
            "constraint_delay" => (|| {
                let (id, v) = (u(a, "id")?, f(a, "delay")?.clamp(0.0, 120.0));
                self.edit(|d| {
                    for x in d.fx.iter_mut() {
                        match x { Fx::CopyRot { id: i, delay, .. } | Fx::CopyLoc { id: i, delay, .. } | Fx::LookAt { id: i, delay, .. } if *i == id => { *delay = v; return Ok(Value::Null); } _ => {} }
                    }
                    Err("القيد غير موجود".into())
                })
            })(),
            "delayed_follow" => (|| {
                // ذيل أو شعر: كل عظمة تتبع دوران أبوها بتأخير متزايد
                let root = u(a, "bone")?; let delay = f(a, "delay")?.clamp(0.0, 60.0);
                self.edit(|d| {
                    let mut chain = vec![root];
                    while let Some(k) = d.bones.iter().find(|b| b.parent == chain.last().copied()).map(|b| b.id) { chain.push(k); if chain.len() > 64 { break; } }
                    if chain.len() < 2 { return Err("العظمة ما إلها أبناء تتبعها".into()); }
                    for w in chain.windows(2) {
                        d.fx.retain(|f| !matches!(f, Fx::CopyRot { bone, .. } if *bone == w[1]));
                        let id = next_fx(d);
                        let k = chain.iter().position(|b| *b == w[1]).unwrap_or(1) as f32;
                        d.fx.push(Fx::CopyRot { id, bone: w[1], source: chain[0], factor: 1.0, offset: 0.0, delay: delay * k });
                    }
                    Ok(json!(chain.len() - 1))
                })
            })(),

            // ---------------- عصا تتحكم بخاصية
            "attr_bind" => (|| {
                let channel: Channel = serde_json::from_value(a.get("channel").cloned().unwrap_or_default()).map_err(|_| "الخاصية غير معروفة".to_string())?;
                let target = match (a.get("layer").and_then(|v| v.as_u64()), a.get("bone").and_then(|v| v.as_u64())) {
                    (Some(l), _) => Target::Layer(l), (_, Some(b)) => Target::Bone(b), _ => return Err("اختار طبقة أو عظمة".into()),
                };
                let (min, max) = (f(a, "min")?, f(a, "max")?);
                let axis = if a.get("axis").and_then(|v| v.as_str()) == Some("y") { Axis::Y } else { Axis::X };
                let controller = a.get("controller").and_then(|v| v.as_u64());
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("تحكم").to_string();
                self.edit(|d| {
                    match target { Target::Layer(l) if d.layer(l).is_none() => return Err("الطبقة غير موجودة".into()), Target::Bone(b) if d.bone(b).is_none() => return Err("العظمة غير موجودة".into()), _ => {} }
                    // الحدود قيم فعلية: الربط يضيف فرق عن قيمة الراحة
                    let base = match target {
                        Target::Layer(l) => match channel { Channel::Opacity => d.layer(l).map_or(1.0, |x| x.opacity), Channel::Sx => 1.0, _ => 0.0 },
                        Target::Bone(b) => d.bone(b).map_or(0.0, |x| match channel { Channel::X => x.x, Channel::Y => x.y, Channel::Rot => x.rot, Channel::Sx => x.sx, Channel::Sy => x.sy, _ => 0.0 }),
                        _ => 0.0,
                    };
                    let (min, max) = if matches!((target, channel), (Target::Layer(_), Channel::X | Channel::Y | Channel::Rot | Channel::Z)) { (min, max) } else { (min - base, max - base) };
                    let binding = CtlBinding { target, channel, axis, scale: (max - min) * 0.5, offset: (max + min) * 0.5 };
                    let id = match controller {
                        Some(c) => { let c = d.controllers.iter_mut().find(|x| x.id == c).ok_or("العصا غير موجودة")?; c.bindings.retain(|b| !(b.target == target && b.channel == channel)); c.bindings.push(binding); c.id }
                        None => {
                            let n = d.controllers.iter().filter(|c| c.kind == "stick_attr").count();
                            let id = d.alloc();
                            d.controllers.push(Controller { id, name, kind: "stick_attr".into(), value: [0.0, 0.0], ui: [0.12 + 0.1 * (n % 8) as f32, 0.86, 30.0], visible: true, locked: false, bindings: vec![binding], actions: vec![] });
                            id
                        }
                    };
                    Ok(json!(id))
                })
            })(),
            "attr_list" => Ok(json!(self.doc.controllers.iter().map(|c| json!({"id": c.id, "name": c.name, "kind": c.kind,
                "bindings": c.bindings.len(), "points": c.actions.iter().map(|x| x.at).collect::<Vec<_>>()})).collect::<Vec<_>>())),
            "stick_point_remove" => (|| {
                let (c, i) = (u(a, "id")?, u(a, "index")? as usize);
                self.edit(|d| {
                    let c = d.controllers.iter_mut().find(|x| x.id == c).ok_or("العصا غير موجودة")?;
                    if i >= c.actions.len() { return Err("النقطة غير موجودة".into()); }
                    c.actions.remove(i);
                    Ok(Value::Null)
                })
            })(),

            // ---------------- تبديل الرسومات بعصا أو زاوية
            "switch_list" => Ok(json!(self.doc.switches.iter().map(|s| {
                let d = self.doc.plus.as_ref().and_then(|p| p.drives.iter().find(|d| d.switch == s.id));
                json!({"id": s.id, "name": s.name, "options": s.options.iter().map(|o| o.name.clone()).collect::<Vec<_>>(), "drive": d})
            }).collect::<Vec<_>>())),
            "switch_drive" => (|| {
                let sw = u(a, "switch")?;
                let kind = a.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let source = a.get("source").and_then(|v| v.as_u64()).unwrap_or(0);
                let axis = a.get("axis").and_then(|v| v.as_str()).unwrap_or("x").to_string();
                self.edit(|d| {
                    let n = d.switches.iter().find(|s| s.id == sw).ok_or("طبقة التبديل غير موجودة")?.options.len();
                    let mut p = d.plus.take().unwrap_or_default();
                    p.drives.retain(|x| x.switch != sw);
                    match kind.as_str() {
                        "" => {}
                        "stick" if d.controllers.iter().any(|c| c.id == source) => p.drives.push(Drive { switch: sw, kind: kind.clone(), source, axis: axis.clone(), angles: vec![] }),
                        "angle" if d.bone(source).is_some() => {
                            // البداية: توزيع متساوي، وبعدين المستخدم يسجل زاوية كل رسمة
                            let rest = rig::world(d, &rig::rest_locals(d))[d.bone_index(source).unwrap()].angle().to_degrees();
                            p.drives.push(Drive { switch: sw, kind: kind.clone(), source, axis: String::new(), angles: (0..n).map(|i| rest + i as f32 * 360.0 / n.max(1) as f32).collect() })
                        }
                        _ => { d.plus = Some(p); return Err("اختار مصدر صحيح".into()); }
                    }
                    d.plus = Some(p);
                    Ok(Value::Null)
                })
            })(),
            "switch_angle_key" => (|| {
                let (sw, opt) = (u(a, "switch")?, u(a, "option")? as usize);
                let fr = frame_of(a);
                self.edit(|d| {
                    let pose = anim::evaluate(d, fr);
                    let world = rig::world(d, &pose.locals);
                    let mut p = d.plus.take().unwrap_or_default();
                    let dr = p.drives.iter_mut().find(|x| x.switch == sw && x.kind == "angle");
                    let r = match dr.and_then(|x| d.bone_index(x.source).map(|i| (x, i))) {
                        Some((x, i)) if opt < x.angles.len() => { x.angles[opt] = world[i].angle().to_degrees(); Ok(json!(x.angles[opt])) }
                        _ => Err("فعّل التبديل بالزاوية أول".to_string()),
                    };
                    d.plus = Some(p);
                    r
                })
            })(),

            // ---------------- طبقات الحركة
            "anim_layer_add" => (|| {
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("طبقة حركة").to_string();
                self.edit(|d| Ok(new_layer(d, &name))).map(|id| { self.active_layer = Some(id); json!(id) })
            })(),
            "anim_layer_activate" => {
                self.active_layer = a.get("id").and_then(|v| v.as_u64()).filter(|id| self.doc.strips.iter().any(|s| s.id == *id && s.layer));
                Ok(json!(self.active_layer))
            }
            "anim_layer_active" => Ok(json!(self.active_layer.filter(|id| self.doc.strips.iter().any(|s| s.id == *id)))),
            "keys_to_layer" => (|| {
                let bones = ids(a, "bones");
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("طبقة حركة").to_string();
                self.edit(|d| keys_to_layer(d, &bones, &name)).map(|id| json!(id))
            })(),

            // ---------------- محرر المنحنيات
            "graph_targets" => Ok(json!(self.doc.tracks.iter().filter(|t| !t.keys.is_empty()).map(|t| {
                let name = match t.target {
                    Target::Bone(id) => self.doc.bone(id).map_or_else(String::new, |b| b.name.clone()),
                    Target::Layer(id) => self.doc.layer(id).map_or_else(String::new, |l| l.name.clone()),
                    Target::Controller(id) => self.doc.controllers.iter().find(|c| c.id == id).map_or_else(String::new, |c| c.name.clone()),
                    Target::Camera => "الكاميرا".into(),
                };
                json!({"target": t.target, "channel": t.channel, "name": name, "count": t.keys.len()})
            }).collect::<Vec<_>>())),
            "graph_get" => (|| {
                let target: Target = serde_json::from_value(a.get("target").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
                let channel: Channel = serde_json::from_value(a.get("channel").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
                let t = self.doc.tracks.iter().find(|t| t.target == target && t.channel == channel).ok_or("ماكو مسار")?;
                let angular = channel == Channel::Rot;
                let end = (self.doc.frames.saturating_sub(1)).max(1);
                let curve: Vec<f32> = (0..=240).map(|i| anim::sample(&t.keys, i as f32 * end as f32 / 240.0, angular).unwrap_or(0.0)).collect();
                Ok(json!({"keys": t.keys, "curve": curve, "frames": end}))
            })(),
            "graph_set" => (|| {
                let target: Target = serde_json::from_value(a.get("target").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
                let channel: Channel = serde_json::from_value(a.get("channel").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
                let mut keys: Vec<Key> = serde_json::from_value(a.get("keys").cloned().unwrap_or_default()).map_err(|e| format!("مفاتيح غير صالحة: {e}"))?;
                if keys.iter().any(|k| !k.frame.is_finite() || !k.value.is_finite() || k.frame < 0.0) { return Err("قيمة غير صالحة".into()); }
                keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
                keys.dedup_by(|a, b| (a.frame - b.frame).abs() < 1e-3);
                self.edit(|d| {
                    let i = d.tracks.iter().position(|t| t.target == target && t.channel == channel).ok_or("ماكو مسار")?;
                    if keys.is_empty() { d.tracks.remove(i); } else { d.tracks[i].keys = keys; }
                    Ok(Value::Null)
                })
            })(),

            // ---------------- الحلقات وإزاحة المفاتيح
            "loop_make" => (|| {
                let bones = ids(a, "bones"); let (from, to) = (f(a, "from")?.round(), f(a, "to")?.round());
                self.edit(|d| make_loop(d, &bones, from, to)).map(|n| json!(n))
            })(),
            "loop_check" => (|| { let (d, p) = loop_gap(&self.doc, f(a, "from")?, f(a, "to")?); Ok(json!({"deg": d, "px": p})) })(),
            "keys_shift" => (|| {
                // يزيح (أو يمط) مفاتيح مدى من الخط الزمني، والي بعده ينزاح وياه
                let (from, to) = (f(a, "from")?.round(), f(a, "to")?.round());
                let factor = a.get("factor").and_then(|v| v.as_f64()).map_or(1.0, |v| (v as f32).clamp(0.1, 8.0));
                let delta = a.get("delta").and_then(|v| v.as_f64()).map_or(0.0, |v| v as f32);
                let bones = ids(a, "bones");
                if to < from { return Err("المدى غلط".into()); }
                self.edit(|d| {
                    let grow = (to - from) * (factor - 1.0) + delta;
                    let mut n = 0;
                    for t in d.tracks.iter_mut() {
                        if !bones.is_empty() && !matches!(t.target, Target::Bone(b) if bones.contains(&b)) { continue; }
                        for k in t.keys.iter_mut() {
                            if k.frame >= from && k.frame <= to { k.frame = (from + delta + (k.frame - from) * factor).round().max(0.0); n += 1; }
                            else if k.frame > to { k.frame = (k.frame + grow).round().max(0.0); n += 1; }
                        }
                        t.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
                        t.keys.dedup_by(|a, b| (a.frame - b.frame).abs() < 0.5);
                    }
                    d.frames = ((d.frames as f32 + grow).round() as i64).clamp(1, 100_000) as u32;
                    Ok(json!(n))
                })
            })(),

            // ---------------- تطوير الموجود
            "spring_chain" => (|| {
                let root = u(a, "bone")?; let part = a.get("part").and_then(|v| v.as_str()).unwrap_or("hair").to_string();
                let on = a.get("on").and_then(|v| v.as_bool()).unwrap_or(true);
                self.edit(|d| {
                    let mut chain = vec![root]; let mut i = 0;
                    while i < chain.len() && chain.len() < 128 { let p = chain[i]; chain.extend(d.bones.iter().filter(|b| b.parent == Some(p)).map(|b| b.id)); i += 1; }
                    d.fx.retain(|f| !matches!(f, Fx::Spring { bone, .. } if chain.contains(bone)));
                    if on {
                        let (stiffness, damping, gravity) = crate::fx::spring_preset(&part);
                        for bone in &chain { let id = next_fx(d); d.fx.push(Fx::Spring { id, bone: *bone, stiffness, damping, gravity, wind: 0.0, influence: 1.0, collide: false }); }
                    }
                    Ok(json!(chain.len()))
                })
            })(),
            "shake_preset" => (|| {
                let (amp, freq, secs) = match a.get("kind").and_then(|v| v.as_str()).unwrap_or("hand") {
                    "quake" => (22.0, 14.0, 2.0), "hit" => (30.0, 18.0, 0.4), "walk" => (6.0, 2.0, 4.0), "off" => (0.0, 1.0, 0.0), _ => (3.0, 3.0, 3.0),
                };
                let fr = frame_of(a).round();
                self.edit(|d| {
                    let to = (fr + secs * d.fps as f32).min(d.frames as f32);
                    d.fx.retain(|f| !matches!(f, Fx::Shake { from, to: t, .. } if amp == 0.0 || (*from < to && *t > fr)));
                    if amp > 0.0 { let id = next_fx(d); d.fx.push(Fx::Shake { id, from: fr, to, amp, freq }); }
                    Ok(Value::Null)
                })
            })(),
            "patch_joints" => (|| {
                // رقعة لكل مفصل داخلي بهالطبقة (يعيد استعمال «رقعة المفصل»)
                let layer = u(a, "layer")?;
                let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
                let mut used: BTreeSet<Id> = l.cells.iter().flat_map(|c| &c.strokes).flat_map(|s| s.skin.iter().flatten()).flat_map(|w| w.pairs()).filter(|p| p.1 > 0.2).map(|p| p.0).collect();
                used.extend(l.bone);
                let have: BTreeSet<Id> = self.doc.layers.iter().filter(|x| x.plus.as_ref().is_some_and(|p| p.patch == layer)).filter_map(|x| x.bone).collect();
                let joints: Vec<Id> = used.iter().copied().filter(|b| !have.contains(b) && self.doc.bone(*b).and_then(|b| b.parent).is_some_and(|p| used.contains(&p))).collect();
                if joints.is_empty() { return Err("ما لگيت مفاصل بدون رقعة بهالطبقة".into()); }
                self.history.begin();
                let mut n = 0;
                let mut failed = None;
                for b in joints {
                    match self.plus_call("patch_make", &json!({"bone": b, "target": layer})) { Some(Ok(_)) => n += 1, Some(Err(e)) => failed = Some(e), None => {} }
                }
                self.history.commit();
                match (n, failed) { (0, Some(e)) => Err(e), _ => Ok(json!(n)) }
            })(),
            "smart_gain" => (|| {
                let (bone, g) = (u(a, "bone")?, f(a, "gain")?.clamp(0.0, 3.0));
                self.edit(|d| {
                    if !d.smart_bones.iter().any(|s| s.bone == bone) { return Err("هاي مو عظمة ذكية".into()); }
                    d.meta.retain(|k, _| k != &format!("smart_gain:{bone}"));
                    if g != 1.0 { d.meta.insert(format!("smart_gain:{bone}"), g.to_string()); }
                    Ok(Value::Null)
                })
            })(),
            "bone_set_match" => (|| {
                // عظام بديلة: المجموعة الجديدة تاخذ وضعية الحالية قبل ما تتبدل، حتى ما تصير قفزة
                let (set, option) = (u(a, "set")?, u(a, "option")? as usize);
                let fr = frame_of(a).round();
                self.edit(|d| {
                    let p = d.plus.as_ref().ok_or("ماكو مجموعات عظام بديلة")?;
                    let s = p.bone_sets.iter().find(|s| s.id == set).ok_or("المجموعة غير موجودة")?;
                    let cur = s.keys.iter().filter(|k| k[0] as f32 <= fr).last().map_or(0, |k| k[1] as usize);
                    let from = s.options.get(cur).ok_or("خيار غير موجود")?.bones.clone();
                    let to = s.options.get(option).ok_or("خيار غير موجود")?.bones.clone();
                    let pose = anim::evaluate(d, fr);
                    let mut n = 0;
                    for (a, b) in from.iter().zip(&to) {
                        let (Some(i), Some(j)) = (d.bone_index(*a), d.bone_index(*b)) else { continue };
                        let v = d.bones[j].rot + crate::geom::wrap_angle(pose.locals[i].rot - d.bones[i].rot);
                        key(d, Target::Bone(*b), Channel::Rot, fr, v, Interp::Ease);
                        n += 1;
                    }
                    Ok(json!(n))
                })
            })(),
            _ => return None,
        })
    }
}
