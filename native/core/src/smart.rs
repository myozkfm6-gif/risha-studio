//! العظام الذكية وطبقات التبديل (مثل موهو).
//! زاوية العظمة المحركة تتحول لوقت حركة، والحالات المسجّلة تنمزج حسب هذا الوقت بشكل حي:
//! تحرك عظام ثانية، تغيّر شكل النقاط (فم، جفون)، تختار خيار تبديل، وتظهر/تخفي طبقات.
use crate::geom::Fcmp;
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
    curve.iter().min_by(|x, y| (x[0] - a).abs().fcmp(&(y[0] - a).abs())).map_or(0.0, |c| c[1])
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

/// المفتاحين حوالي الوقت t ونسبة المزج بينهم.
fn span<T>(ks: &[(f32, T)], t: f32) -> (usize, usize, f32) {
    let a = ks.iter().rposition(|k| k.0 <= t).unwrap_or(0);
    let b = (a + 1).min(ks.len() - 1);
    (a, b, if ks[b].0 > ks[a].0 { ((t - ks[a].0) / (ks[b].0 - ks[a].0)).clamp(0.0, 1.0) } else { 0.0 })
}

fn mix_argb(a: u32, b: u32, u: f32) -> u32 {
    (0..4).fold(0, |o, i| { let s = i * 8; let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32); o | ((x + (y - x) * u).round() as u32) << s })
}

/// يشيل المفاتيح الي على خط مستقيم بين جيرانها (الملف أصغر والنتيجة نفسها).
pub fn thin<T: Clone>(ks: Vec<(f32, T)>, near: impl Fn(&T, &T, &T, f32) -> bool) -> Vec<(f32, T)> {
    let mut out: Vec<(f32, T)> = vec![];
    let mut a = 0;
    for i in 0..ks.len() {
        if i == 0 || i + 1 == ks.len() { out.push(ks[i].clone()); a = i; continue; }
        // كل المفاتيح من آخر واحد محفوظ لحد الجاي لازم تكون على الخط
        let e = i + 1;
        if !(a + 1..e).all(|k| near(&ks[a].1, &ks[e].1, &ks[k].1, (ks[k].0 - ks[a].0) / (ks[e].0 - ks[a].0).max(1e-6))) { out.push(ks[i].clone()); a = i; }
    }
    out
}
pub fn thin_paint(ks: Vec<(f32, Vec<u32>)>) -> Vec<(f32, Vec<u32>)> {
    thin(ks, |a, b, m, u| m.iter().enumerate().all(|(i, c)| { let w = mix_argb(a[i], b[i], u); (0..4).all(|k| ((w >> (k * 8) & 255) as i32 - (c >> (k * 8) & 255) as i32).abs() <= 2) }))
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
        if let Some(o) = doc.live.as_ref().and_then(|l| l.switches.iter().find(|x| x.0 == s.id)) { pose.switch_sel[si] = o.1; }
    }
    // مشغّلات التبديل: عصا أو زاوية عظمة تختار الرسمة
    if let Some(p) = &doc.plus {
        for d in &p.drives {
            let Some(si) = doc.switches.iter().position(|s| s.id == d.switch) else { continue };
            if let Some(c) = crate::pro::drive_choice(doc, d, pose, doc.switches[si].options.len()) { pose.switch_sel[si] = c; }
        }
    }
    for sb in &doc.smart_bones {
        let gain = doc.meta.get(&format!("smart_gain:{}", sb.bone)).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        let Some(bi) = doc.bone_index(sb.bone) else { continue };
        let t = time_of(&sb.curve, pose.locals[bi].rot);
        if t <= 1e-4 { continue; }
        for (id, ks) in &sb.paint {
            let (a, b, u) = span(ks, t);
            let mix: Vec<u32> = ks[a].1.iter().zip(&ks[b].1).map(|(x, y)| mix_argb(*x, *y, u)).collect();
            pose.stroke_paint.insert(*id, mix);
        }
        for (id, ks) in &sb.grad {
            let (a, b, u) = span(ks, t);
            pose.stroke_grad.insert(*id, std::array::from_fn(|i| ks[a].1[i] + (ks[b].1[i] - ks[a].1[i]) * u));
        }
        for (id, ks) in &sb.alpha {
            let (a, b, u) = span(ks, t);
            if let Some(li) = doc.layer_index(*id) { pose.layer_opacity[li] = (pose.layer_opacity[li] + ks[a].1 + (ks[b].1 - ks[a].1) * u).clamp(0.0, 1.0); }
        }
        if sb.samples.is_empty() { continue; }
        let j = sb.samples.iter().rposition(|s| s.t <= t).unwrap_or(0);
        let a = &sb.samples[j];
        let b = sb.samples.get(j + 1).unwrap_or(a);
        let u = if b.t > a.t { ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0) } else { 0.0 };
        // العظام
        for (k, (id, da)) in a.bones.iter().enumerate() {
            let db = match b.bones.get(k) { Some((i, d)) if i == id => *d, _ => b.bones.iter().find(|x| x.0 == *id).map_or(*da, |x| x.1) };
            let d = lerp4(*da, db, u).map(|v| v * gain);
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
                o[0] += (p[0] + (q[0] - p[0]) * u) * gain;
                o[1] += (p[1] + (q[1] - p[1]) * u) * gain;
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
