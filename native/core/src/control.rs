//! محرك وحدات التحكم الدائرية (Joystick) والعظام الذكية وتبديل الاتجاهات 360°.
//! يُطبَّق بعد تقييم مفاتيح الخط الزمني، فالنتيجة نفسها بالمعاينة والتصدير والبوت.
use crate::geom::Fcmp;
use crate::anim::Pose;
use crate::geom::wrap_angle;
use crate::model::*;

/// قيمة محور من موضع المقبض.
pub fn axis_value(axis: Axis, v: [f32; 2]) -> f32 {
    match axis {
        Axis::X => v[0],
        Axis::Y => v[1],
        Axis::Angle => v[1].atan2(v[0]),
        Axis::Dist => (v[0] * v[0] + v[1] * v[1]).sqrt().min(1.0),
    }
}

/// عصا العجلة (كل روابطها على الزاوية): المقبض دايماً على حافة الدائرة، حتى الحركة بين مفتاحين
/// تدور بالاتجاه الصحيح بدل ما تعبر المركز. المركز نفسه = وضع الراحة.
pub fn dial_knob(c: &Controller, v: [f32; 2]) -> [f32; 2] {
    let dial = !c.bindings.is_empty() && c.bindings.iter().all(|b| b.axis == Axis::Angle);
    let d = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if dial && d > 0.05 { [v[0] / d, v[1] / d] } else { v }
}

/// يحدّ المقبض داخل الدائرة.
pub fn clamp_knob(x: f32, y: f32) -> [f32; 2] {
    let d = (x * x + y * y).sqrt();
    if d > 1.0 { [x / d, y / d] } else { [x, y] }
}

fn add_delta(doc: &Document, pose: &mut Pose, target: Target, channel: Channel, d: f32) {
    match target {
        Target::Bone(id) => {
            let Some(i) = doc.bone_index(id) else { return };
            let l = &mut pose.locals[i];
            match channel {
                Channel::X => l.x += d,
                Channel::Y => l.y += d,
                Channel::Rot => l.rot += d,
                Channel::Sx => l.sx += d,
                Channel::Sy => l.sy += d,
                _ => {}
            }
        }
        Target::Layer(id) => {
            let Some(i) = doc.layer_index(id) else { return };
            match channel {
                Channel::Opacity => pose.layer_opacity[i] = (pose.layer_opacity[i] + d).clamp(0.0, 1.0),
                Channel::Z => pose.layer_z[i] += d,
                // عصا النظر تحرك طبقة البؤبؤ نفسها
                Channel::X => pose.layer_move[i][0] += d,
                Channel::Y => pose.layer_move[i][1] += d,
                Channel::Rot => pose.layer_move[i][2] += d,
                Channel::Sx => pose.layer_move[i][3] += d,
                _ => {}
            }
        }
        Target::Controller(_) | Target::Camera => {}
    }
}

fn set_region(doc: &Document, pose: &mut Pose, target: Target, v: f32) {
    if let Target::Layer(id) = target {
        if let Some(i) = doc.layer_index(id) {
            let n = doc.layers[i].image.as_ref().map_or(0, |im| im.regions.len());
            if n > 0 {
                pose.layer_region[i] = Some((v.round().max(0.0) as u32).min(n as u32 - 1));
            }
        }
    }
}

/// أوزان مزج الحالات المسجّلة عند موضع المقبض (معكوس مربع المسافة، مع حالة محايدة ضمنية بالمركز).
pub fn action_weights(actions: &[CtlAction], v: [f32; 2]) -> Vec<f32> {
    let has_center = actions.iter().any(|a| a.at[0].abs() < 1e-3 && a.at[1].abs() < 1e-3);
    let mut pts: Vec<[f32; 2]> = actions.iter().map(|a| a.at).collect();
    if !has_center {
        pts.push([0.0, 0.0]);
    }
    let mut w: Vec<f32> = Vec::with_capacity(pts.len());
    for p in &pts {
        let d2 = (p[0] - v[0]).powi(2) + (p[1] - v[1]).powi(2);
        if d2 < 1e-8 {
            let mut exact = vec![0.0; pts.len()];
            exact[w.len()] = 1.0;
            exact.truncate(actions.len());
            return exact;
        }
        w.push(1.0 / (d2 * d2));
    }
    let sum: f32 = w.iter().sum();
    w.iter().take(actions.len()).map(|x| x / sum).collect()
}

/// أوزان رسومات الاتجاهات عند زاوية `yaw` (درجات): أقرب اتجاهين مع مزج ناعم بعرض `blend`.
pub fn view_weights(set: &ViewSet, yaw: f32) -> Vec<f32> {
    let n = set.views.len();
    let mut w = vec![0.0; n];
    if n == 0 {
        return w;
    }
    let dist = |i: usize| wrap_angle((yaw - set.views[i].yaw).to_radians()).abs().to_degrees();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| dist(*a).fcmp(&dist(*b)));
    let a = order[0];
    if n == 1 || set.blend <= 0.0 {
        w[a] = 1.0;
        return w;
    }
    let b = order[1];
    let (da, db) = (dist(a), dist(b));
    let gap = wrap_angle((set.views[a].yaw - set.views[b].yaw).to_radians()).abs().to_degrees().max(1e-3);
    let s = da / (da + db).max(1e-6);
    let hb = (set.blend / (2.0 * gap)).min(0.5);
    let t = if hb <= 0.0 { 0.0 } else { ((s - (0.5 - hb)) / (2.0 * hb)).clamp(0.0, 1.0) };
    let t = t * t * (3.0 - 2.0 * t);
    w[a] = 1.0 - t;
    w[b] = t;
    w
}

/// زاوية الالتفاف (درجات) لمجموعة اتجاهات حسب عصاها.
pub fn view_yaw(doc: &Document, pose: &Pose, set: &ViewSet) -> f32 {
    set.controller
        .and_then(|c| doc.controllers.iter().position(|x| x.id == c))
        .map_or(0.0, |ci| pose.controllers[ci][0] * 180.0)
}

/// تطبيق الاتجاهات فقط (يستخدم بوضع الراحة).
pub fn apply_views(doc: &Document, pose: &mut Pose) {
    for set in &doc.view_sets {
        let yaw = view_yaw(doc, pose, set);
        let w = view_weights(set, yaw);
        let mut vis: std::collections::HashMap<Id, f32> = Default::default();
        for v in &set.views {
            for l in &v.layers {
                vis.entry(*l).or_insert(0.0);
            }
        }
        for (i, v) in set.views.iter().enumerate() {
            for l in &v.layers {
                *vis.get_mut(l).unwrap() += w[i];
            }
        }
        for (l, k) in vis {
            if let Some(li) = doc.layer_index(l) {
                pose.layer_opacity[li] *= k.clamp(0.0, 1.0);
            }
        }
        // ترتيب الرسم من الاتجاه الغالب
        if let Some((best, _)) = w.iter().enumerate().max_by(|a, b| a.1.fcmp(b.1)) {
            for (l, z) in &set.views[best].z {
                if let Some(li) = doc.layer_index(*l) {
                    pose.layer_z[li] += z;
                }
            }
        }
    }
}

/// تطبيق كل العصي: الروابط الخطية، الحالات المسجّلة (Smart Actions)، ثم الاتجاهات.
pub fn apply(doc: &Document, pose: &mut Pose) {
    for (ci, c) in doc.controllers.iter().enumerate() {
        let v = pose.controllers[ci];
        for b in &c.bindings {
            let d = axis_value(b.axis, v) * b.scale + b.offset;
            if b.channel == Channel::Frame {
                set_region(doc, pose, b.target, d);
            } else {
                add_delta(doc, pose, b.target, b.channel, d);
            }
        }
        if !c.actions.is_empty() {
            let w = action_weights(&c.actions, v);
            let mut region: Vec<(Target, f32, f32)> = vec![];
            for (a, wi) in c.actions.iter().zip(&w) {
                for d in &a.deltas {
                    if d.channel == Channel::Frame {
                        match region.iter_mut().find(|r| r.0 == d.target) {
                            Some(r) if r.2 < *wi => { r.1 = d.value; r.2 = *wi; }
                            Some(_) => {}
                            None => region.push((d.target, d.value, *wi)),
                        }
                    } else if *wi > 0.0 {
                        add_delta(doc, pose, d.target, d.channel, d.value * wi);
                    }
                }
            }
            for (t, v, wi) in region {
                if wi >= 0.5 {
                    set_region(doc, pose, t, v);
                }
            }
        }
    }
    apply_views(doc, pose);
}

/// الاتجاهات القياسية الثمانية.
pub const STANDARD_VIEWS: [(&str, f32); 8] = [
    ("front", 0.0), ("front_right", 45.0), ("right", 90.0), ("back_right", 135.0),
    ("back", 180.0), ("back_left", -135.0), ("left", -90.0), ("front_left", -45.0),
];

/// زاوية اتجاه بإسمه (وأسماء التطبيق القديمة مثل side_r).
pub fn yaw_of(name: &str) -> f32 {
    let n = match name { "front_3q_r" => "front_right", "side_r" | "side" => "right", "back_3q_r" => "back_right", "back_3q_l" => "back_left", "side_l" => "left", "front_3q_l" => "front_left", n => n };
    STANDARD_VIEWS.iter().find(|v| v.0 == n).map(|v| v.1).or_else(|| n.trim_end_matches("deg").parse::<f32>().ok()).unwrap_or(0.0)
}

/// تغطية الاتجاهات: لكل اتجاه قياسي، أقرب رسمة موجودة وبعدها (للتنبيه بالرسومات الناقصة).
pub fn view_coverage(set: &ViewSet) -> Vec<(String, Option<String>, f32)> {
    STANDARD_VIEWS
        .iter()
        .map(|(name, yaw)| {
            let best = set.views.iter().map(|v| (v, wrap_angle((v.yaw - yaw).to_radians()).abs().to_degrees()))
                .min_by(|a, b| a.1.fcmp(&b.1));
            match best {
                Some((v, d)) => (name.to_string(), Some(v.name.clone()), d),
                None => (name.to_string(), None, 180.0),
            }
        })
        .collect()
}
