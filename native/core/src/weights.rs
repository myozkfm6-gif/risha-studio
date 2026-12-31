//! محرك الأوزان: أوزان غلافية تلقائية (حتى 4 عظام)، رسم الأوزان، تنعيم، تطبيع، مرآة، نسخ، اختبار المفاصل.
use crate::geom::Fcmp;
use crate::geom::{seg_dist2, Affine};
use crate::model::*;
use crate::rig;
use serde::Serialize;

/// أوزان غلافية: لكل نقطة، العظام المرشحة حسب المسافة للقطعة (معكوس القوة الرابعة)، أكبر 4 ثم تطبيع.
pub fn envelope(doc: &Document, rest: &[Affine], pts: &[Pt], candidates: &[usize]) -> Vec<SkinW> {
    let segs: Vec<_> = candidates.iter().map(|&i| (i, rig::bone_segment(doc, rest, i))).collect();
    pts.iter()
        .map(|p| {
            let mut v: Vec<(Id, f32)> = segs
                .iter()
                .map(|(i, ((ax, ay), (bx, by)))| {
                    let (d2, _) = seg_dist2(p.x, p.y, *ax, *ay, *bx, *by);
                    (doc.bones[*i].id, 1.0 / (d2 + 4.0).powi(2))
                })
                .collect();
            // تجاهل التأثيرات الضعيفة جداً (أقل من 2%) حتى ما تسحب الجزء
            let sum: f32 = v.iter().map(|x| x.1).sum();
            v.retain(|x| x.1 / sum > 0.02);
            SkinW::from_pairs(v)
        })
        .collect()
}

fn layer_strokes_mut(doc: &mut Document, layer: Id) -> Result<Vec<&mut Stroke>, String> {
    let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
    if l.kind != LayerKind::Draw {
        return Err("الأوزان للطبقات المرسومة فقط؛ طبقات الصور تُربط ربطاً صلباً".into());
    }
    Ok(l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()).collect())
}

/// أوزان تلقائية لطبقة على عظام محددة (أو كل العظام).
pub fn auto(doc: &mut Document, layer: Id, bones: Option<&[Id]>) -> Result<usize, String> {
    if doc.bones.is_empty() {
        return Err("أضف عظاماً أولاً".into());
    }
    let rest = rig::world(doc, &rig::rest_locals(doc));
    let idx: Vec<usize> = match bones {
        Some(b) => b.iter().filter_map(|x| doc.bone_index(*x)).collect(),
        // إخفاء العظمة بصري بس: الأوزان تنحسب على كل العظام
        None => (0..doc.bones.len()).collect(),
    };
    if idx.is_empty() {
        return Err("ما في عظام مختارة".into());
    }
    let snap = doc.clone();
    let mut n = 0;
    for s in layer_strokes_mut(doc, layer)? {
        s.skin = Some(envelope(&snap, &rest, &s.points, &idx));
        n += s.points.len();
    }
    doc.layer_mut(layer).unwrap().bone = None;
    Ok(n)
}

/// رسم وزن عظمة بفرشاة دائرية (إحداثيات وضع الراحة). strength موجبة تضيف، سالبة تطرح.
pub fn paint(doc: &mut Document, layer: Id, bone: Id, x: f32, y: f32, radius: f32, strength: f32) -> Result<usize, String> {
    if doc.bone(bone).is_none() {
        return Err("العظمة غير موجودة".into());
    }
    let mut n = 0;
    let r2 = radius * radius;
    for s in layer_strokes_mut(doc, layer)? {
        let len = s.points.len();
        let skin = s.skin.get_or_insert_with(|| vec![SkinW::two(0, 0.0, 0, 0.0); len]);
        if skin.len() != len {
            *skin = vec![SkinW::two(0, 0.0, 0, 0.0); len];
        }
        for (p, w) in s.points.iter().zip(skin.iter_mut()) {
            let d2 = (p.x - x).powi(2) + (p.y - y).powi(2);
            if d2 > r2 {
                continue;
            }
            let fall = 1.0 - (d2 / r2).sqrt();
            let mut pairs = w.pairs();
            let cur = pairs.iter().find(|e| e.0 == bone).map_or(0.0, |e| e.1);
            let target = (cur + strength * fall).clamp(0.0, 1.0);
            let others: f32 = pairs.iter().filter(|e| e.0 != bone).map(|e| e.1).sum();
            pairs.retain(|e| e.0 != bone);
            // الباقي يتوزع على العظام الأخرى بنفس نسبها
            let rest_share = 1.0 - target;
            let k = if others > 0.0 { rest_share / others } else { 0.0 };
            let mut v: Vec<(Id, f32)> = pairs.into_iter().map(|(b, wt)| (b, wt * k)).collect();
            if target > 0.0 {
                v.push((bone, target));
            }
            if v.is_empty() {
                v.push((bone, 1.0));
            }
            *w = SkinW::from_pairs(v);
            n += 1;
        }
    }
    Ok(n)
}

/// تنعيم الأوزان على طول كل خط (متوسط مع الجيران).
pub fn smooth(doc: &mut Document, layer: Id, iterations: usize) -> Result<usize, String> {
    let mut n = 0;
    for s in layer_strokes_mut(doc, layer)? {
        let Some(skin) = s.skin.as_mut() else { continue };
        for _ in 0..iterations.max(1) {
            let old = skin.clone();
            for i in 0..old.len() {
                let mut v: Vec<(Id, f32)> = old[i].pairs().into_iter().map(|(b, w)| (b, w * 2.0)).collect();
                if i > 0 { v.extend(old[i - 1].pairs()); }
                if i + 1 < old.len() { v.extend(old[i + 1].pairs()); }
                skin[i] = SkinW::from_pairs(v);
            }
        }
        n += skin.len();
    }
    Ok(n)
}

/// تطبيع: مجموع أوزان كل نقطة = 1 (ويحذف المراجع لعظام محذوفة).
pub fn normalize(doc: &mut Document, layer: Id) -> Result<usize, String> {
    let valid: Vec<Id> = doc.bones.iter().map(|b| b.id).collect();
    let mut n = 0;
    for s in layer_strokes_mut(doc, layer)? {
        let Some(skin) = s.skin.as_mut() else { continue };
        for w in skin.iter_mut() {
            *w = SkinW::from_pairs(w.pairs().into_iter().filter(|(b, _)| valid.contains(b)).collect());
            n += 1;
        }
    }
    Ok(n)
}

fn mirror_id(doc: &Document, id: Id) -> Id {
    let Some(b) = doc.bone(id) else { return id };
    let n = &b.name;
    let other = if n.ends_with("_L") { format!("{}_R", &n[..n.len() - 2]) }
        else if n.ends_with("_R") { format!("{}_L", &n[..n.len() - 2]) }
        else if n.contains("يسار") { n.replace("يسار", "يمين") }
        else if n.contains("يمين") { n.replace("يمين", "يسار") }
        else { return id };
    doc.bones.iter().find(|x| x.name == other).map_or(id, |x| x.id)
}

/// نسخ أوزان طبقة إلى طبقة أخرى بأقرب نقطة (وضع الراحة). mirror: يعكس حول x=cx ويبدّل عظام L/R.
pub fn transfer(doc: &mut Document, from: Id, to: Id, mirror: Option<f32>) -> Result<usize, String> {
    let src: Vec<(Pt, SkinW)> = doc
        .layer(from)
        .ok_or("الطبقة المصدر غير موجودة")?
        .cells
        .iter()
        .flat_map(|c| c.strokes.iter())
        .filter_map(|s| s.skin.as_ref().map(|k| s.points.iter().copied().zip(k.iter().copied()).collect::<Vec<_>>()))
        .flatten()
        .collect();
    if src.is_empty() {
        return Err("الطبقة المصدر ما بيها أوزان".into());
    }
    let snap = doc.clone();
    let mut n = 0;
    for s in layer_strokes_mut(doc, to)? {
        let skin: Vec<SkinW> = s
            .points
            .iter()
            .map(|p| {
                let qx = mirror.map_or(p.x, |cx| 2.0 * cx - p.x);
                let best = src.iter().min_by(|a, b| {
                    let da = (a.0.x - qx).powi(2) + (a.0.y - p.y).powi(2);
                    let db = (b.0.x - qx).powi(2) + (b.0.y - p.y).powi(2);
                    da.fcmp(&db)
                }).unwrap().1;
                if mirror.is_some() {
                    SkinW::from_pairs(best.pairs().into_iter().map(|(b, w)| (mirror_id(&snap, b), w)).collect())
                } else {
                    best
                }
            })
            .collect();
        n += skin.len();
        s.skin = Some(skin);
    }
    Ok(n)
}

/// أوزان كل النقاط لعظمة (لعرض الخريطة الحرارية): [x, y, w] بوضع الراحة.
pub fn influence(doc: &Document, layer: Id, bone: Id) -> Vec<[f32; 3]> {
    let Some(l) = doc.layer(layer) else { return vec![] };
    l.cells
        .iter()
        .flat_map(|c| c.strokes.iter())
        .flat_map(|s| {
            let rigid = l.bone == Some(bone);
            s.points.iter().enumerate().map(move |(i, p)| {
                let w = if rigid { 1.0 } else { s.skin.as_ref().and_then(|k| k.get(i)).map_or(0.0, |w| w.pairs().iter().find(|e| e.0 == bone).map_or(0.0, |e| e.1)) };
                [p.x, p.y, w]
            })
        })
        .collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct JointIssue {
    pub bone: Id,
    pub bone_name: String,
    pub layer: Id,
    pub kind: String,
    pub value: f32,
    pub message: String,
}

/// اختبار المفاصل: يلوي كل عظمة ±angle ويكشف التمدد الشديد والانفصال والأوزان الناقصة.
pub fn joint_test(doc: &Document, angle: f32) -> Vec<JointIssue> {
    let mut out = vec![];
    let rest_locals = rig::rest_locals(doc);
    let rest_world = rig::world(doc, &rest_locals);
    let rest_skin = rig::skin_matrices(doc, &rest_world);
    let pos = |skin: &[Affine], l: &Layer, s: &Stroke| -> Vec<(f32, f32)> {
        s.points.iter().enumerate().map(|(i, p)| {
            match s.skin.as_ref().and_then(|k| k.get(i)) {
                Some(w) => {
                    let (mut x, mut y, mut t) = (0.0, 0.0, 0.0);
                    for (b, wt) in w.pairs() {
                        if let Some(bi) = doc.bone_index(b) {
                            let (px, py) = skin[bi].apply(p.x, p.y);
                            x += px * wt; y += py * wt; t += wt;
                        }
                    }
                    if t > 0.0 { (x / t, y / t) } else { (p.x, p.y) }
                }
                None => l.bone.and_then(|b| doc.bone_index(b)).map_or((p.x, p.y), |bi| skin[bi].apply(p.x, p.y)),
            }
        }).collect()
    };
    // أوزان ناقصة
    for l in doc.layers.iter().filter(|l| l.kind == LayerKind::Draw) {
        for s in l.cells.iter().flat_map(|c| c.strokes.iter()) {
            if let Some(k) = &s.skin {
                if k.len() != s.points.len() || k.iter().any(|w| (w.pairs().iter().map(|e| e.1).sum::<f32>() - 1.0).abs() > 0.02) {
                    out.push(JointIssue { bone: 0, bone_name: String::new(), layer: l.id, kind: "weights".into(), value: 0.0,
                        message: format!("«{}»: أوزان غير مطبّعة أو ناقصة — شغّل التطبيع.", l.name) });
                    break;
                }
            }
        }
    }
    for (bi, bone) in doc.bones.iter().enumerate() {
        if bone.parent.is_none() {
            continue;
        }
        for sign in [-1.0f32, 1.0] {
            let mut locals = rest_locals.clone();
            locals[bi].rot += angle * sign;
            let w = rig::world(doc, &locals);
            let skin = rig::skin_matrices(doc, &w);
            for l in doc.layers.iter().filter(|l| l.kind == LayerKind::Draw && l.visible) {
                for s in l.cells.iter().take(1).flat_map(|c| c.strokes.iter()) {
                    let a = pos(&rest_skin, l, s);
                    let b = pos(&skin, l, s);
                    let mut worst: f32 = 1.0;
                    for i in 1..a.len() {
                        let la = ((a[i].0 - a[i - 1].0).powi(2) + (a[i].1 - a[i - 1].1).powi(2)).sqrt();
                        let lb = ((b[i].0 - b[i - 1].0).powi(2) + (b[i].1 - b[i - 1].1).powi(2)).sqrt();
                        if la > 0.5 {
                            worst = worst.max(lb / la);
                        }
                    }
                    if worst > 3.0 {
                        out.push(JointIssue { bone: bone.id, bone_name: bone.name.clone(), layer: l.id, kind: "stretch".into(), value: worst,
                            message: format!("«{}» يتمدد ×{:.1} لما تلوي {} — نعّم الأوزان أو حرّك المفصل.", l.name, worst, bone.name) });
                        break;
                    }
                }
            }
        }
    }
    // انفصال: جزء صورة مربوط بعظمة ابن وبعيد جداً عن مفصل أبيه
    for l in doc.layers.iter().filter(|l| l.kind == LayerKind::Image) {
        if let (Some(img), Some(bi)) = (&l.image, l.bone.and_then(|b| doc.bone_index(b))) {
            let c = rest_world[bi].apply(img.x, img.y);
            let ((x0, y0), (x1, y1)) = rig::bone_segment(doc, &rest_world, bi);
            let (d2, _) = seg_dist2(c.0, c.1, x0, y0, x1, y1);
            let reach = doc.bones[bi].length.max(20.0) * 3.0;
            if d2.sqrt() > reach {
                out.push(JointIssue { bone: doc.bones[bi].id, bone_name: doc.bones[bi].name.clone(), layer: l.id, kind: "detached".into(), value: d2.sqrt(),
                    message: format!("«{}» بعيد عن عظمته {} — يمكن مربوط بعظمة غلط.", l.name, doc.bones[bi].name) });
            }
        }
    }
    out
}
