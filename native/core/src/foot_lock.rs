//! قفل القدم: القدم الواقفة تبقى بمكانها على الشاشة (حتى لو الشخصية تتحرك كلها على مسار)،
//! بحل الفخذ والساق بكل إطار وكتابة مفاتيحهم.
use crate::{anim, geom::Affine, model::*, rig};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Locked { pub legs: usize, pub planted: usize, /** أكبر زحلقة لقدم واقفة بالبكسل قبل وبعد */ pub before: f32, pub after: f32 }

/// إزاحة الشخصية كلها (مسار الحركة على الطبقات) بهالإطار.
fn shift(doc: &Document, pose: &anim::Pose) -> (f32, f32) {
    doc.layers.iter().enumerate().find(|(_, l)| l.visible && l.bone.is_some()).map_or((0.0, 0.0), |(i, _)| (pose.layer_move[i][0], pose.layer_move[i][1]))
}

struct Frame { pose: anim::Pose, keyed: Vec<anim::Local>, world: Vec<Affine>, off: (f32, f32) }

fn ankle(doc: &Document, w: &[Affine], shin: usize, off: (f32, f32)) -> (f32, f32) {
    let p = w[shin].apply(doc.bones[shin].length, 0.0);
    (p.0 + off.0, p.1 + off.1)
}

/// يرجع أوامر المفاتيح الجديدة. ما يغير المشروع بنفسه.
pub fn plan(doc: &Document, from: u32, to: u32) -> Result<(Vec<(Id, f32, f32)>, Locked), String> {
    let to = to.min(doc.frames.saturating_sub(1));
    if to < from + 1 { return Err("المدى قصير: لازم إطارين بالأقل".into()); }
    let legs: Vec<(usize, usize)> = crate::gait::limbs_of(doc).iter().filter(|l| l.chain.len() >= 2).map(|l| (l.chain[0], l.chain[1])).collect();
    if legs.is_empty() { return Err("ما لگيت رجل بفخذ وساق بهالشخصية".into()); }
    let frames: Vec<Frame> = (from..=to).map(|f| {
        let pose = anim::evaluate(doc, f as f32);
        let keyed = anim::evaluate_keys(doc, f as f32).locals;
        let world = rig::world(doc, &pose.locals);
        let off = shift(doc, &pose);
        Frame { pose, keyed, world, off }
    }).collect();
    let root = doc.bones.iter().position(|b| b.parent.is_none()).unwrap_or(0);
    let mut out = Locked { legs: legs.len(), ..Default::default() };
    let mut keys = vec![];
    for &(thigh, shin) in &legs {
        let len = doc.bones[thigh].length + doc.bones[shin].length;
        if len < 4.0 { continue; }
        // «واقفة» = أوطى ما توصل نسبةً للحوض (بسماحية ٤٪ من طول الرجل)
        let rel: Vec<f32> = frames.iter().map(|f| f.world[shin].apply(doc.bones[shin].length, 0.0).1 - f.world[root].ty).collect();
        let low = rel.iter().copied().fold(f32::MIN, f32::max);
        let at: Vec<(f32, f32)> = frames.iter().map(|f| ankle(doc, &f.world, shin, f.off)).collect();
        let mut goal: Vec<Option<(f32, f32)>> = vec![None; frames.len()];
        let mut i = 0;
        while i < frames.len() {
            if rel[i] < low - len * 0.04 { i += 1; continue; }
            let lock = at[i];
            let mut j = i + 1;
            // تبقى مقفولة ما دامت واطية وما ابتعدت لدرجة الرجل ما توصلها
            while j < frames.len() && rel[j] >= low - len * 0.04 && (at[j].0 - lock.0).hypot(at[j].1 - lock.1) < len * 0.14 { j += 1; }
            if j - i >= 2 {
                out.planted += 1;
                for k in i..j { goal[k] = Some(lock); out.before = out.before.max((at[k].0 - lock.0).abs()); }
                // رفعة ناعمة: الفرق يذوب بثلاث إطارات بدل ما القدم تقفز
                let gap = (lock.0 - at[j - 1].0, lock.1 - at[j - 1].1);
                for k in 0..3 { if j + k < frames.len() && rel[j + k] < low - len * 0.04 { let w = 1.0 - (k as f32 + 1.0) / 4.0; goal[j + k] = Some((at[j + k].0 + gap.0 * w, at[j + k].1 + gap.1 * w)); } }
            }
            i = j;
        }
        let mut held: Option<(f32, f32)> = None;
        for (k, f) in frames.iter().enumerate() {
            let mut l = f.pose.locals.clone();
            if let Some(g) = goal[k] {
                rig::solve_two_bone(doc, &mut l, thigh, shin, g.0 - f.off.0, g.1 - f.off.1, 0.0);
                let got = ankle(doc, &rig::world(doc, &l), shin, f.off);
                if held == Some(g) { out.after = out.after.max((got.0 - g.0).abs()); }
                held = Some(g);
            } else { held = None; }
            for b in [thigh, shin] {
                // المفتاح = مفتاح الإطار + فرق الحل، حتى المؤثرات ما تنحسب مرتين
                keys.push((doc.bones[b].id, (from + k as u32) as f32, f.keyed[b].rot + (l[b].rot - f.pose.locals[b].rot)));
            }
        }
    }
    if out.planted == 0 { return Err("ما لگيت قدم واقفة بهالمدى".into()); }
    Ok((keys, out))
}

/// ينفذ القفل على المشروع (مفاتيح دوران للفخذ والساق).
pub fn apply(doc: &mut Document, from: u32, to: u32) -> Result<Locked, String> {
    let (keys, out) = plan(doc, from, to)?;
    // مسار مكرر (مشي بمكانه): نفك تكراره ونكتب كل قنواته على المدى كله
    let ids: std::collections::BTreeSet<Id> = keys.iter().map(|k| k.0).collect();
    for id in &ids {
        let t = Target::Bone(*id);
        if !doc.cycles.contains(&t) { continue; }
        let full: Vec<(usize, Vec<Key>)> = doc.tracks.iter().enumerate().filter(|(_, x)| x.target == t).map(|(i, x)| {
            let ks = (0..doc.frames).filter_map(|f| anim::sample(&x.keys, anim::cycle_frame(doc, x, f as f32), x.channel == Channel::Rot).map(|v| Key { frame: f as f32, value: v, interp: Interp::Linear })).collect();
            (i, ks)
        }).collect();
        for (i, ks) in full { doc.tracks[i].keys = ks; }
        doc.cycles.retain(|c| *c != t);
    }
    for (id, frame, value) in keys {
        let t = Target::Bone(id);
        let i = match doc.tracks.iter().position(|x| x.target == t && x.channel == Channel::Rot) {
            Some(i) => i,
            None => { doc.tracks.push(Track { target: t, channel: Channel::Rot, keys: vec![] }); doc.tracks.len() - 1 }
        };
        anim::upsert_key(&mut doc.tracks[i].keys, Key { frame, value, interp: Interp::Linear });
    }
    Ok(out)
}
