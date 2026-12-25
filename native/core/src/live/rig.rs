//! تجهيز العظام من مفاصل الرسم الحي (بعد مراجعة المستخدم). عظمة تنبني بس إذا مفاصلها موجودة؛ الناقص ينذكر بالتقرير.
use super::P;
use crate::geom::Affine;
use crate::model::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const NAMES: [&str; 17] = ["head", "neck", "hip", "shoulder_l", "elbow_l", "wrist_l", "hand_l", "shoulder_r", "elbow_r", "wrist_r", "hand_r", "thigh_l", "knee_l", "foot_l", "thigh_r", "knee_r", "foot_r"];

struct Limb { upper: Id, lower: Option<Id>, end: Option<Id>, mid: P, dir: P, soft: f32 }

/// يبني الهيكل ويربط كل طبقة رسم حي بعظامها. يستبدل هيكل سابق انبنى من نفس الأداة.
pub fn build(doc: &mut Document, j: &BTreeMap<String, P>) -> Result<Value, String> {
    if !doc.meta.contains_key("live_draw") { return Err("المشروع مو من الرسم الحي".into()); }
    if let Some(old) = doc.meta.get("live_rig").and_then(|v| serde_json::from_str::<Vec<Id>>(v).ok()) { let mine: std::collections::HashSet<Id> = old.into_iter().collect(); doc.bones.retain(|b| !mine.contains(&b.id)); doc.tracks.retain(|t| !matches!(&t.target, Target::Bone(id) if mine.contains(id))); for l in doc.layers.iter_mut() { if l.bone.is_some_and(|b| mine.contains(&b)) { l.bone = None; } for c in l.cells.iter_mut() { for s in c.strokes.iter_mut() { if s.skin.as_ref().is_some_and(|k| k.iter().any(|w| w.pairs().iter().any(|p| mine.contains(&p.0)))) { s.skin = None; } } } } }
    let get = |n: &str| j.get(n).copied().filter(|p| p.0.is_finite() && p.1.is_finite()); let mut missing: Vec<&str> = NAMES.iter().copied().filter(|n| get(n).is_none()).collect();
    let (Some(hip), Some(neck)) = (get("hip"), get("neck")) else { return Err("لازم مفصل الحوض والرقبة حتى ينبني الهيكل. حطهم على الصورة وجرب".into()); };
    let mut world: Vec<(Id, Affine)> = vec![]; let mut made: Vec<Id> = vec![];
    let mut bone = |doc: &mut Document, name: String, parent: Option<Id>, a: P, b: P, color: u32| -> Id {
        let id = doc.alloc(); let d = (b.0 - a.0, b.1 - a.1); let wm = Affine::trs(a.0, a.1, d.1.atan2(d.0), 1.0, 1.0);
        let l = parent.and_then(|p| world.iter().find(|x| x.0 == p)).and_then(|x| x.1.invert()).map_or(wm, |i| i.mul(&wm)); world.push((id, wm)); made.push(id);
        doc.bones.push(Bone { id, name, parent, x: l.tx, y: l.ty, rot: l.angle(), sx: 1.0, sy: 1.0, length: d.0.hypot(d.1).max(4.0), color, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None }); id };
    let mix = |a: P, b: P, u: f32| (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u); let far = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    let up = mix(hip, neck, 0.12); let root = bone(doc, "الجذر".into(), None, hip, up, 0xFFFF8A1E); let spine = bone(doc, "العمود".into(), Some(root), up, neck, 0xFFF43D4E);
    let head = get("head").map(|h| bone(doc, "الرأس".into(), Some(spine), neck, h, 0xFF9B2C7A));
    // إصبع القدم: أبعد نقطة بطبقة القدم عن الكاحل
    let toe = |doc: &Document, s: &str, a: P| -> Option<P> { let key = format!("foot_{s}"); doc.layers.iter().filter(|l| l.part.as_deref() == Some(&key)).flat_map(|l| l.cells.iter()).flat_map(|c| c.strokes.iter()).flat_map(|s| s.points.iter()).map(|p| (p.x, p.y)).max_by(|p, q| (p.0 - a.0).abs().total_cmp(&(q.0 - a.0).abs())) };
    let mut limbs: BTreeMap<String, Limb> = BTreeMap::new();
    for (s, n) in [("l", "يسار"), ("r", "يمين")] { for arm in [true, false] {
        let (a, b, c, d) = if arm { (get(&format!("shoulder_{s}")), get(&format!("elbow_{s}")), get(&format!("wrist_{s}")).or(get(&format!("hand_{s}"))), get(&format!("wrist_{s}")).and(get(&format!("hand_{s}")))) } else { (get(&format!("thigh_{s}")), get(&format!("knee_{s}")), get(&format!("foot_{s}")), None) };
        let Some(a) = a else { continue }; let (Some(b), c) = (b.or(c), if b.is_some() { c } else { None }) else { continue }; let names = if arm { ["عضد", "ساعد", "كف"] } else { ["فخذ", "ساق", "قدم"] }; let col = if arm { 0xFF2EA8E6 } else { 0xFF5B124F };
        let upper = bone(doc, format!("{} {n}", names[0]), Some(if arm { spine } else { root }), a, b, col); let lower = c.map(|c| bone(doc, format!("{} {n}", names[1]), Some(upper), b, c, col));
        let end = match (lower, c) { (Some(l), Some(c)) => { let tip = if arm { d } else { toe(doc, s, c) }; tip.filter(|t| far(*t, c) > 6.0).map(|t| bone(doc, format!("{} {n}", names[2]), Some(l), c, t, col)) } _ => None };
        let (dir, soft) = c.map_or(((0.0, 1.0), 1.0), |c| { let (u, v) = (far(a, b).max(1.0), far(b, c).max(1.0)); let d = ((b.0 - a.0) / u + (c.0 - b.0) / v, (b.1 - a.1) / u + (c.1 - b.1) / v); let l = d.0.hypot(d.1).max(1e-3); ((d.0 / l, d.1 / l), (u + v) * 0.09) });
        limbs.insert(format!("{}_{s}", if arm { "arm" } else { "leg" }), Limb { upper, lower, end, mid: b, dir, soft }); } }
    drop(bone); missing.retain(|m| !(m.starts_with("wrist") || m.starts_with("hand")) || !limbs.contains_key(&format!("arm{}", &m[m.len() - 2..])));
    // الربط
    let segs: Vec<(Id, P, P)> = doc.bones.iter().filter(|b| made.contains(&b.id)).filter_map(|b| { let m = world.iter().find(|w| w.0 == b.id)?.1; let e = m.apply(b.length, 0.0); Some((b.id, (m.tx, m.ty), e)) }).collect();
    let near = |p: P, only: &[Id]| segs.iter().filter(|s| only.is_empty() || only.contains(&s.0)).min_by(|a, b| crate::geom::seg_dist2(p.0, p.1, a.1.0, a.1.1, a.2.0, a.2.1).0.total_cmp(&crate::geom::seg_dist2(p.0, p.1, b.1.0, b.1.1, b.2.0, b.2.1).0)).map(|s| s.0);
    let (mut bound, mut free) = (0, vec![]); let mut auto = vec![];
    // طرف إله مفاصل بس رسمه ملزوگ بالجذع (بدلة بلون واحد): الجذع ياخذ أوزان ويا عظام الطرف
    let keys: Vec<String> = doc.layers.iter().filter_map(|l| l.part.clone()).collect(); let mixed: Vec<Id> = limbs.iter().filter(|(k, _)| { let (a, s) = k.split_once('_').unwrap(); !keys.iter().any(|q| q.starts_with(&format!("{a}_")) && q.ends_with(&format!("_{s}"))) }).flat_map(|l| [Some(l.1.upper), l.1.lower, l.1.end]).flatten().collect(); let mut soft = vec![];
    for l in doc.layers.iter_mut() { let Some(part) = l.part.clone() else { continue }; if l.kind != LayerKind::Draw || part == "reference" || part == "background" { continue; }
        let side = if part.ends_with("_l") || part.contains("_l_") { "l" } else { "r" }; let group = l.group.clone().unwrap_or_default(); let c = { let (mut x, mut y, mut n) = (0.0, 0.0, 0.0f32); for p in l.cells.iter().flat_map(|c| &c.strokes).flat_map(|s| &s.points) { x += p.x; y += p.y; n += 1.0; } let n = n.max(1.0); (x / n, y / n) };
        let arm = limbs.get(&format!("arm_{side}")); let leg = limbs.get(&format!("leg_{side}"));
        let mut bend: Option<&Limb> = None; let rigid = if part.starts_with("hand_") { arm.map(|a| a.end.or(a.lower).unwrap_or(a.upper)) } else if part.starts_with("foot_") { leg.map(|a| a.end.or(a.lower).unwrap_or(a.upper)) } else if part.starts_with("arm_") { bend = arm; None } else if part.starts_with("leg_") { bend = leg; None }
            else if group == "الراس" || group == "العيون" { Some(head.unwrap_or(spine)) } else if group == "الجذع" { if !mixed.is_empty() && part != "neck" { soft.push(l.id); continue; } Some(spine) }
            else if group == "الإيدين" || group == "الأرجل" { let k = if group == "الإيدين" { "arm" } else { "leg" }; let ids: Vec<Id> = limbs.iter().filter(|l| l.0.starts_with(k)).flat_map(|l| [Some(l.1.upper), l.1.lower, l.1.end]).flatten().collect(); near(c, &ids) } else { auto.push(l.id); continue; };
        if let Some(b) = rigid { l.bone = Some(b); for s in l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()) { s.skin = None; } bound += 1; continue; }
        match bend { Some(b) => { let Some(low) = b.lower else { l.bone = Some(b.upper); bound += 1; continue }; l.bone = None; for s in l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()) { joint(s, b, low); } bound += 1; }
            // إيد أو رجل بدون مفاصل: تبقى ويا الجذع بدل عظمة من الخيال
            None => { l.bone = Some(if part.starts_with("arm_") { spine } else { root }); bound += 1; free.push(l.name.clone()); } } }
    let mut some = mixed.clone(); some.push(spine); for id in soft { crate::weights::auto(doc, id, Some(&some))?; bound += 1; }
    for id in auto { crate::weights::auto(doc, id, Some(&made))?; bound += 1; }
    doc.meta.insert("live_rig".into(), serde_json::to_string(&made).unwrap()); doc.meta.insert("live_joints".into(), json!(j).to_string());
    Ok(json!({"root": root, "bones": made.len(), "bound": bound, "missing": missing, "loose": free}))
}

/// وزن عظمتين حوالين المفصل، ونقاط إضافية هناك حتى الطوية تطلع ناعمة.
fn joint(s: &mut Stroke, b: &Limb, low: Id) {
    let at = |p: &Pt| (p.x - b.mid.0) * b.dir.0 + (p.y - b.mid.1) * b.dir.1; let n = s.points.len(); let mut out: Vec<Pt> = Vec::with_capacity(n + 16); let end = if s.closed { n } else { n.saturating_sub(1) };
    for i in 0..n { let p = s.points[i]; out.push(p); if i >= end { continue; } let q = s.points[(i + 1) % n]; let (a, c) = (at(&p), at(&q)); let len = (p.x - q.x).hypot(p.y - q.y); if a.min(c) > b.soft * 1.2 || a.max(c) < -b.soft * 1.2 || len < b.soft * 0.4 { continue; } let k = ((len / (b.soft * 0.25)).ceil() as usize).min(64); for z in 1..k { let u = z as f32 / k as f32; let t = Pt { x: p.x + (q.x - p.x) * u, y: p.y + (q.y - p.y) * u, p: p.p + (q.p - p.p) * u }; if at(&t).abs() < b.soft * 1.2 { out.push(t); } } }
    s.skin = Some(out.iter().map(|p| { let t = (at(p) / b.soft * 0.5 + 0.5).clamp(0.0, 1.0); let w = t * t * (3.0 - 2.0 * t); SkinW::two(b.upper, 1.0 - w, low, w) }).collect()); s.points = out; s.joints = None;
}
