//! فاحص التشوه (اختياري قبل التصدير): يمشي على الفيديو ويقارن كل خط بنفس الخط قبل ما تحركه العظام.
//! التشوه الحقيقي = قطعة من الخط انمطت أكثر بهواي من باقي الخط (نقطة لازگة بعظمة غلط، مفصل مشگوگ).
//! تغيّر الشكل المقصود (عظام ذكية، رمش، فم، تكبير الشخصية كلها) ما ينحسب تشوه.
use crate::model::*;
use crate::render::FrameCtx;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Tear { pub layer: Id, pub name: String, pub from: u32, pub to: u32, pub worst: u32, pub stretch: f32, pub x: f32, pub y: f32, pub bones: Vec<String> }
#[derive(Clone, Debug, Serialize)]
pub struct Checked { pub frames: usize, pub strokes: usize, pub tears: Vec<Tear> }

/// قطعة تنحسب مشگوگة: أطول من باقي الخط بهالقد، والزيادة تنشاف بالعين.
const STRETCH: f32 = 3.0;
const VISIBLE: f32 = 0.05;

/// `span` من ≤ إطار < إلى: الواجهة تفحص على دفعات حتى تبين النسبة وما يعلق التطبيق.
pub fn distortion(doc: &Document, step: u32, span: (u32, u32)) -> Checked {
    let bind = |pose: crate::anim::Pose| { let world = crate::rig::world(doc, &crate::rig::rest_locals(doc)); let skin = crate::rig::skin_matrices(doc, &world); FrameCtx { pose, world, skin, warps: vec![], turned: vec![] } };
    let last = doc.frames.saturating_sub(1);
    let mut list: Vec<u32> = (0..=last).step_by(step.max(1) as usize).collect();
    let last_in = |f: &u32| *f >= span.0 && *f < span.1;
    // وقفات الحركة القوية هي وين يصير التشوه: نضيف مفاتيح العظام نفسها
    let mut keys: Vec<u32> = doc.tracks.iter().filter(|t| matches!(t.target, Target::Bone(_))).flat_map(|t| t.keys.iter().map(|k| k.frame.max(0.0) as u32)).filter(|f| *f <= last).collect();
    keys.sort(); keys.dedup();
    if keys.len() <= 400 { list.extend(keys); list.sort(); list.dedup(); }
    list.retain(last_in);
    // طول الشخصية بالراحة: مقياس «تنشاف بالعين»
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for l in doc.layers.iter().filter(|l| l.visible && !crate::intel::layer_influence(l).0.is_empty()) { for s in l.cells.first().map(|c| c.strokes.as_slice()).unwrap_or(&[]) { for p in &s.points { lo = lo.min(p.y); hi = hi.max(p.y); } } }
    let tall = if hi > lo { (hi - lo).min(doc.height as f32 * 2.0) } else { doc.height as f32 };
    let mut found: std::collections::BTreeMap<Id, Tear> = Default::default();
    let mut strokes = std::collections::BTreeSet::new();
    for &f in &list {
        let ctx = crate::render::frame_ctx(doc, f as f32);
        let base = bind(ctx.pose.clone());
        for (li, l) in doc.layers.iter().enumerate() {
            if !l.visible || l.ground || ctx.pose.layer_opacity[li] < 0.05 { continue; }
            let Some(ci) = Document::cell_index_at(l, f) else { continue };
            for s in &l.cells[ci].strokes {
                // خط على عظمة وحدة يتحرك كقطعة، ما يتشوه
                let Some(w) = &s.skin else { continue };
                if w.is_empty() || s.points.len() < 3 || w.iter().all(|x| x.b0 == w[0].b0 && x.w1 == 0.0) { continue; }
                strokes.insert(s.id);
                let (a, b) = (crate::render::posed_points(doc, &base, l, s), crate::render::posed_points(doc, &ctx, l, s));
                let end = if s.closed { a.len() } else { a.len() - 1 };
                let seg = |p: &[(f32, f32, f32)], i: usize| { let q = p[(i + 1) % p.len()]; (q.0 - p[i].0).hypot(q.1 - p[i].1) };
                let mut r: Vec<f32> = (0..end).filter_map(|i| { let d = seg(&a, i); (d > tall * 0.002).then(|| seg(&b, i) / d) }).collect();
                if r.len() < 2 { continue; }
                r.sort_by(f32::total_cmp);
                let mid = r[r.len() / 2].max(1e-3);
                for i in 0..end {
                    let (d, e) = (seg(&a, i) * mid, seg(&b, i));
                    if e - d < tall * mid * VISIBLE || e < d.max(tall * mid * 0.01) * STRETCH { continue; }
                    let q = b[(i + 1) % b.len()];
                    let st = (e / d.max(tall * mid * 0.01) * 10.0).round() / 10.0;
                    let t = found.entry(l.id).or_insert_with(|| Tear { layer: l.id, name: l.name.clone(), from: f, to: f, worst: f, stretch: 0.0, x: 0.0, y: 0.0, bones: vec![] });
                    t.from = t.from.min(f); t.to = t.to.max(f);
                    if st > t.stretch {
                        t.stretch = st; t.worst = f; t.x = (b[i].0 + q.0) * 0.5; t.y = (b[i].1 + q.1) * 0.5;
                        let mut names: Vec<String> = [i, (i + 1) % w.len()].iter().filter_map(|k| w.get(*k)).filter_map(|x| doc.bone(x.b0).map(|b| b.name.clone())).collect();
                        names.dedup(); t.bones = names;
                    }
                }
            }
        }
    }
    let mut tears: Vec<Tear> = found.into_values().collect();
    tears.sort_by(|a, b| b.stretch.total_cmp(&a.stretch));
    Checked { frames: list.len(), strokes: strokes.len(), tears }
}
