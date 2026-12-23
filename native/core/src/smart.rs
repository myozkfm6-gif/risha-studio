//! العظام الذكية وطبقات التبديل (مثل موهو).
//! زاوية العظمة المحركة تتحول لوقت حركة، والحالات المسجّلة تنمزج حسب هذا الوقت بشكل حي:
//! تحرك عظام ثانية، تغيّر شكل النقاط (فم، جفون)، تختار خيار تبديل، وتظهر/تخفي طبقات.
use crate::anim::Pose;
use crate::model::*;

/// وقت الحركة من زاوية العظمة (أول قطعة من المنحنى تحتوي الزاوية، وإلا أقرب نقطة).
pub fn time_of(curve: &[[f32; 2]], a: f32) -> f32 {
    for w in curve.windows(2) {
        let (a0, a1) = (w[0][0], w[1][0]);
        if (a1 - a0).abs() > 1e-6 && (a - a0) * (a - a1) <= 0.0 {
            return w[0][1] + (a - a0) / (a1 - a0) * (w[1][1] - w[0][1]);
        }
    }
    curve.iter().min_by(|x, y| (x[0] - a).abs().partial_cmp(&(y[0] - a).abs()).unwrap_or(std::cmp::Ordering::Equal)).map_or(0.0, |c| c[1])
}

/// زاوية العظمة الي تعطي وقت t (للمعاينة والوكلاء: «خلي العين تسكر نص»).
pub fn angle_of(curve: &[[f32; 2]], t: f32) -> Option<f32> {
    for w in curve.windows(2) {
        let (t0, t1) = (w[0][1], w[1][1]);
        if (t1 - t0).abs() > 1e-6 && (t - t0) * (t - t1) <= 0.0 {
            return Some(w[0][0] + (t - t0) / (t1 - t0) * (w[1][0] - w[0][0]));
        }
    }
    curve.first().map(|c| c[0])
}

fn lerp4(a: [f32; 4], b: [f32; 4], u: f32) -> [f32; 4] {
    [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u, a[3] + (b[3] - a[3]) * u]
}

/// الخيار المختار بالخط الزمني لطبقة تبديل.
pub fn switch_at(s: &SwitchSet, frame: u32) -> u32 {
    let mut sel = s.default;
    let mut best = None;
    for k in &s.keys {
        if k[0] <= frame && best.map_or(true, |b| k[0] >= b) { best = Some(k[0]); sel = k[1]; }
    }
    sel
}

pub fn apply(doc: &Document, frame: f32, pose: &mut Pose) {
    if doc.smart_bones.is_empty() && doc.switches.is_empty() { return; }
    let fi = frame.max(0.0).floor() as u32;
    for (si, s) in doc.switches.iter().enumerate() {
        pose.switch_sel[si] = switch_at(s, fi);
    }
    for sb in &doc.smart_bones {
        let Some(bi) = doc.bone_index(sb.bone) else { continue };
        let t = time_of(&sb.curve, pose.locals[bi].rot);
        if t <= 1e-4 || sb.samples.is_empty() { continue; }
        let j = sb.samples.iter().rposition(|s| s.t <= t).unwrap_or(0);
        let a = &sb.samples[j];
        let b = sb.samples.get(j + 1).unwrap_or(a);
        let u = if b.t > a.t { ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0) } else { 0.0 };
        // العظام
        for (k, (id, da)) in a.bones.iter().enumerate() {
            let db = match b.bones.get(k) { Some((i, d)) if i == id => *d, _ => b.bones.iter().find(|x| x.0 == *id).map_or(*da, |x| x.1) };
            let d = lerp4(*da, db, u);
            if let Some(i) = doc.bone_index(*id) {
                let l = &mut pose.locals[i];
                l.x += d[0]; l.y += d[1]; l.rot += d[2]; l.sx += d[3];
            }
        }
        // شكل النقاط: الخط الغايب من عينة يعني إزاحته صفر (العينات مضغوطة)
        let mut add = |sid: Id, pa: Option<&Vec<[f32; 2]>>, pb: Option<&Vec<[f32; 2]>>| {
            let n = pa.map_or(0, |v| v.len()).max(pb.map_or(0, |v| v.len()));
            let e = pose.stroke_off.entry(sid).or_insert_with(|| vec![[0.0, 0.0]; n]);
            if e.len() < n { e.resize(n, [0.0, 0.0]); }
            for (i, o) in e.iter_mut().enumerate().take(n) {
                let p = pa.and_then(|v| v.get(i)).copied().unwrap_or([0.0, 0.0]);
                let q = pb.and_then(|v| v.get(i)).copied().unwrap_or([0.0, 0.0]);
                o[0] += p[0] + (q[0] - p[0]) * u;
                o[1] += p[1] + (q[1] - p[1]) * u;
            }
        };
        for (k, (sid, pa)) in a.points.iter().enumerate() {
            let pb = match b.points.get(k) { Some((i, p)) if i == sid => Some(p), _ => b.points.iter().find(|x| x.0 == *sid).map(|x| &x.1) };
            add(*sid, Some(pa), if std::ptr::eq(a, b) { Some(pa) } else { pb });
        }
        if !std::ptr::eq(a, b) {
            for (sid, pb) in &b.points {
                if !a.points.iter().any(|x| x.0 == *sid) { add(*sid, None, Some(pb)); }
            }
        }
        // الأشياء المتقطعة تاخذ قيمة الحالة الي وصلناها
        let d = if u >= 0.999 { b } else { a };
        if d.t > 0.0 {
            for (sid, opt) in &d.switch {
                if let Some(si) = doc.switches.iter().position(|s| s.id == *sid) { pose.switch_sel[si] = *opt; }
            }
            for (lid, z) in &d.z {
                if let Some(li) = doc.layer_index(*lid) { pose.layer_z[li] += z; }
            }
            for (lid, v) in &d.vis {
                if let Some(li) = doc.layer_index(*lid) {
                    pose.layer_opacity[li] = if *v { doc.layers[li].opacity.max(pose.layer_opacity[li]) } else { 0.0 };
                }
            }
        }
    }
    // الخيارات غير المختارة تختفي (مع كل طبقاتها المتداخلة)
    for (si, s) in doc.switches.iter().enumerate() {
        for (oi, o) in s.options.iter().enumerate() {
            if oi as u32 == pose.switch_sel[si] { continue; }
            for lid in &o.layers {
                if let Some(li) = doc.layer_index(*lid) { pose.layer_opacity[li] = 0.0; }
            }
        }
    }
}

/// يضغط عينات العظام الذكية: يشيل الخطوط الي ما تتحرك بعينة (إزاحة ~0) ويقرّب الأرقام.
/// النتيجة نفسها بالضبط بالرسم (الغايب = صفر) والملف أصغر بكثير وأسرع بالفتح.
pub fn compact(doc: &mut Document) {
    for sb in &mut doc.smart_bones {
        for smp in &mut sb.samples {
            smp.points.retain(|(_, v)| v.iter().any(|p| p[0].abs() > 0.02 || p[1].abs() > 0.02));
            for (_, v) in &mut smp.points {
                for p in v.iter_mut() { p[0] = (p[0] * 100.0).round() / 100.0; p[1] = (p[1] * 100.0).round() / 100.0; }
                while v.last().is_some_and(|p| p[0] == 0.0 && p[1] == 0.0) { v.pop(); }
            }
        }
    }
}
