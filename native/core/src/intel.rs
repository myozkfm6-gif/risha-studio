//! ذكاء الشخصية للوكلاء: تحليل الهيكل كامل (Character Intelligence Profile) وفحص الحركة بالأرقام.
//! كله حساب محلي بالمحرك، بدون رسم صور وبدون نموذج لغوي: سريع على الموبايل وعلى السيرفر.

use crate::model::*;
use crate::presets;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// أطراف العظمة بالعالم: بدايتها ونهايتها.
fn ends(w: &crate::geom::Affine, len: f32) -> ([f32; 2], [f32; 2]) {
    let a = w.apply(0.0, 0.0);
    let b = w.apply(len, 0.0);
    ([a.0, a.1], [b.0, b.1])
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt() }

/// بصمة الهيكل: تتغير إذا تغيرت العظام أو علاقاتها أو أطوالها أو الطبقات (حتى الذاكرة تعرف متى تعيد التحليل).
pub fn signature(doc: &Document) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |s: &str| for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); };
    for b in &doc.bones {
        eat(&format!("{}|{}|{:?}|{:.0}|{:.0}|{:.0};", b.id, b.name, b.parent, b.length, b.x, b.y));
    }
    for l in &doc.layers { eat(&format!("{}|{:?};", l.id, l.bone)); }
    format!("{h:016x}")
}

/// العظام الي تأثر بكل طبقة (ربط صلب + أوزان الضربات + شبكة الصورة).
pub(crate) fn layer_influence(l: &Layer) -> (BTreeSet<Id>, usize, usize) {
    let mut set = BTreeSet::new();
    let (mut skinned_pts, mut mesh_pts) = (0usize, 0usize);
    if let Some(b) = l.bone { set.insert(b); }
    for c in &l.cells {
        for s in &c.strokes {
            if let Some(sk) = &s.skin {
                skinned_pts += sk.len();
                for w in sk { if w.w0 > 0.0 { set.insert(w.b0); } if w.w1 > 0.0 { set.insert(w.b1); } }
            }
        }
    }
    if let Some(m) = l.image.as_ref().and_then(|i| i.mesh.as_ref()) {
        mesh_pts += m.rest.len();
        for w in &m.skin { if w.w0 > 0.0 { set.insert(w.b0); } if w.w1 > 0.0 { set.insert(w.b1); } }
    }
    (set, skinned_pts, mesh_pts)
}

/// لكل عظمة: هل تحرك رسم (هي أو أي عظمة تحتها مربوطة بطبقة)؟
pub fn drives(doc: &Document) -> Vec<bool> {
    let idx: HashMap<Id, usize> = doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    let mut d = vec![false; doc.bones.len()];
    for l in &doc.layers {
        for b in layer_influence(l).0 { if let Some(&i) = idx.get(&b) { d[i] = true; } }
    }
    // نصعد للأب: عظمة تحرك أبناء مربوطين تحرك رسم
    for _ in 0..64 {
        let mut ch = false;
        for i in 0..doc.bones.len() {
            if d[i] { if let Some(&p) = doc.bones[i].parent.and_then(|p| idx.get(&p)) { if !d[p] { d[p] = true; ch = true; } } }
        }
        if !ch { break; }
    }
    d
}

/// التحليل الكامل للشخصيات بالمشروع.
pub fn profile(doc: &Document) -> Value {
    let roles: Vec<String> = presets::bone_roles(doc).into_iter().map(|(_, r)| r).collect();
    let rest = crate::presets::base_world(doc);
    let idx: HashMap<Id, usize> = doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    // العمق والجذر لكل عظمة
    let root_of = |mut i: usize| -> usize {
        let mut n = 0;
        while let Some(p) = doc.bones[i].parent.and_then(|p| idx.get(&p).copied()) { i = p; n += 1; if n > 256 { break; } }
        i
    };
    let depth = |mut i: usize| -> usize {
        let mut n = 0;
        while let Some(p) = doc.bones[i].parent.and_then(|p| idx.get(&p).copied()) { i = p; n += 1; if n > 256 { break; } }
        n
    };
    // تأثير الطبقات
    let mut infl: HashMap<Id, Vec<Id>> = HashMap::new();
    let (mut bound_layers, mut skinned_pts, mut mesh_pts) = (0, 0, 0);
    let mut layer_bones: Vec<(Id, BTreeSet<Id>)> = vec![];
    for l in &doc.layers {
        let (set, sp, mp) = layer_influence(l);
        skinned_pts += sp; mesh_pts += mp;
        if !set.is_empty() { bound_layers += 1; }
        for b in &set { infl.entry(*b).or_default().push(l.id); }
        layer_bones.push((l.id, set));
    }
    // عظام ما تحرك شي: لا هي ولا أي وحدة تحتها مربوطة بطبقة
    let mut drives: Vec<bool> = doc.bones.iter().map(|b| infl.contains_key(&b.id)).collect();
    let mut order: Vec<usize> = (0..doc.bones.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(depth(i)));
    for &i in &order {
        if drives[i] { if let Some(p) = doc.bones[i].parent.and_then(|p| idx.get(&p).copied()) { drives[p] = true; } }
    }
    let smart: BTreeSet<Id> = doc.smart_bones.iter().map(|s| s.bone).collect();

    let bones: Vec<Value> = doc.bones.iter().enumerate().map(|(i, b)| {
        let (p0, p1) = ends(&rest[i], b.length);
        let finite = p0.iter().chain(p1.iter()).all(|v| v.is_finite());
        let children = doc.bones.iter().filter(|c| c.parent == Some(b.id)).count();
        let mut issues: Vec<&str> = vec![];
        if !finite { issues.push("تحويل غير صالح"); }
        if b.length < 0.5 && children == 0 && !smart.contains(&b.id) { issues.push("طولها صفر"); }
        if let Some([lo, hi]) = b.limit { if !(lo <= hi) { issues.push("حدود الدوران مقلوبة"); } }
        if !drives[i] && !smart.contains(&b.id) { issues.push("ما تحرك أي طبقة"); }
        json!({
            "id": b.id, "name": b.name, "parent": b.parent, "role": roles[i], "part": b.part,
            "depth": depth(i), "children": children, "length": (b.length * 10.0).round() / 10.0,
            "head": [p0[0].round(), p0[1].round()], "tip": [p1[0].round(), p1[1].round()],
            "layers": infl.get(&b.id).map(|v| v.len()).unwrap_or(0), "smart": smart.contains(&b.id),
            "locked": b.locked, "limit": b.limit, "valid": issues.is_empty(), "issues": issues,
        })
    }).collect();

    // الشخصيات: كل شجرة عظام تحرك طبقات = شخصية
    let mut trees: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..doc.bones.len() { trees.entry(root_of(i)).or_default().push(i); }
    let ctx = crate::render::frame_ctx(doc, -1.0);
    let mut characters = vec![];
    for (root, members) in &trees {
        let ids: BTreeSet<Id> = members.iter().map(|&i| doc.bones[i].id).collect();
        let lays: Vec<usize> = layer_bones.iter().enumerate().filter(|(_, (_, s))| s.iter().any(|b| ids.contains(b))).map(|(li, _)| li).collect();
        if lays.is_empty() && members.len() < 2 { continue; }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &li in &lays {
            if !doc.layers[li].visible { continue; }
            for sh in crate::render::layer_shapes(doc, &ctx, li, 0, None) {
                for p in sh { x0 = x0.min(p.0); y0 = y0.min(p.1); x1 = x1.max(p.0); y1 = y1.max(p.1); }
            }
        }
        let bounds = if x0 <= x1 { Some([x0.round(), y0.round(), x1.round(), y1.round()]) } else { None };
        let rs: Vec<&str> = members.iter().map(|&i| roles[i].as_str()).collect();
        let has = |p: &str| rs.iter().any(|r| r.starts_with(p));
        let count = |p: &str| rs.iter().filter(|r| r.starts_with(p)).count();
        let name_has = |ws: &[&str]| members.iter().any(|&i| { let n = doc.bones[i].name.to_lowercase(); ws.iter().any(|w| n.contains(w)) });
        let legs = count("leg_") + count("front_leg") + count("back_leg");
        let quad = has("front_leg") || has("back_leg");
        let kind = if has("wing_") && legs <= 2 { "bird" } else if quad { "quadruped" } else if legs >= 2 && (has("arm_") || has("head")) { "biped" }
            else if legs == 0 && !has("arm_") && members.len() > 2 { "creature" } else { "object" };
        let leg_len: f32 = members.iter().filter(|&&i| roles[i].starts_with("leg_") || roles[i].starts_with("shin_") || roles[i].starts_with("front_"))
            .map(|&i| doc.bones[i].length).sum();
        characters.push(json!({
            "root": doc.bones[*root].id, "root_name": doc.bones[*root].name, "bones": members.len(), "layers": lays.len(),
            "kind": kind, "bounds": bounds,
            "size": bounds.map(|b| [b[2] - b[0], b[3] - b[1]]),
            "parts": {
                "head": has("head"), "neck": has("neck"), "spine": has("body") || has("chest"), "pelvis": has("root"),
                "arms": count("arm_"), "forearms": count("forearm_"), "legs": legs, "shins": count("shin_") + count("front_shin") + count("back_shin"),
                "wings": count("wing_"), "tail": count("tail"), "ears": count("ear"), "hair": count("hair"),
                "fingers": name_has(&["finger", "thumb", "اصبع", "إصبع", "指"]),
            },
            "leg_length": leg_len.round(),
        }));
    }
    // الاتجاهات والحركات الموجودة
    let views: Vec<Value> = doc.view_sets.iter().map(|vs| json!({"name": vs.name, "views": vs.views.iter().map(|v| json!({"name": v.name, "yaw": v.yaw})).collect::<Vec<_>>()})).collect();
    let three_quarter = doc.view_sets.iter().any(|vs| vs.views.iter().any(|v| (v.yaw.abs() - 45.0).abs() < 20.0))
        || doc.switches.iter().any(|s| s.options.iter().any(|o| { let n = o.name.to_lowercase(); n.contains("3/4") || n.contains("3-4") || n.contains("three quarter") || n.contains("three-quarter") || n.contains("quarter") || n.contains("ربع") }));
    let keyed: BTreeSet<Id> = doc.tracks.iter().filter_map(|t| if let Target::Bone(b) = t.target { if t.keys.len() > 1 { Some(b) } else { None } } else { None }).collect();
    let issues: Vec<Value> = bones.iter().filter(|b| !b["valid"].as_bool().unwrap_or(true))
        .map(|b| json!({"bone": b["name"], "issues": b["issues"]})).collect();
    let usable = doc.bones.len() - issues.len();
    let ready = !doc.bones.is_empty() && characters.iter().any(|c| c["layers"].as_u64().unwrap_or(0) > 0);
    json!({
        "signature": signature(doc),
        "canvas": [doc.width, doc.height], "fps": doc.fps, "frames": doc.frames,
        "bones": bones, "bone_count": doc.bones.len(), "usable_bones": usable,
        "layers": doc.layers.len(), "bound_layers": bound_layers, "skinned_points": skinned_pts, "mesh_points": mesh_pts,
        "roots": trees.keys().map(|&r| doc.bones[r].id).collect::<Vec<_>>(),
        "characters": characters,
        "facing": presets::rest_facing(doc),
        "views": views, "three_quarter": three_quarter,
        // عظام ذكية للالتفاف (مثل HEAD TURN بموهو): تلف الراس، مو الجسم كله
        "turn_controls": doc.smart_bones.iter().filter(|s| { let n = s.name.to_lowercase(); n.contains("turn") || n.contains("لف") || n.contains("التفاف") }).map(|s| s.name.clone()).collect::<Vec<_>>(),
        "smart_bones": doc.smart_bones.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
        "switches": doc.switches.iter().map(|s| json!({"name": s.name, "options": s.options.iter().map(|o| o.name.clone()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "ik_chains": doc.ik_chains.len(),
        "controllers": doc.controllers.len(),
        "animated_bones": keyed.len(),
        "physics": doc.fx.len(),
        "issues": issues,
        "ready": ready,
        "needs_rig": doc.bones.is_empty(),
    })
}

/// ما ينتظره الفحص من الحركة.
#[derive(Default)]
pub struct Expect {
    pub from: f32,
    pub to: f32,
    /// اتجاه الانتقال المطلوب: 1 يمين، -1 يسار، 0 بمكانه/ما يهم.
    pub travel: f32,
    /// لازم يوصل لحافة اللوحة بنهاية الحركة.
    pub reach_edge: bool,
    /// أدوار/أسماء العظام الي لازم تتحرك.
    pub bones: Vec<String>,
    /// المدة المطلوبة بالثواني (0 = ما محددة).
    pub seconds: f32,
    /// حركة مشي/ركض: نفحص التصاق القدم بالأرض والانزلاق.
    pub gait: bool,
    pub samples: usize,
}

/// فحص الحركة بالأرقام: تحركت؟ العظام المطلوبة تحركت؟ القدم على الأرض وما تنزلق؟ تشوه؟ وصلت؟ التوقيت؟ ترتيب الطبقات؟ داخل اللوحة؟
pub fn motion_check(doc: &Document, e: &Expect) -> Value {
    let from = e.from.max(0.0).round();
    let to = e.to.min(doc.frames as f32 - 1.0).max(from).round();
    let (w, h) = (doc.width as f32, doc.height as f32);
    let fps = doc.fps.max(1) as f32;
    let roles: Vec<String> = presets::bone_roles(doc).into_iter().map(|(_, r)| r).collect();
    let n = e.samples.max(5);
    let samples: Vec<f32> = (0..n).map(|k| (from + (to - from) * k as f32 / (n - 1) as f32).round()).collect();
    let bounds: Vec<Option<[f32; 4]>> = samples.iter().map(|&f| presets::char_bounds(doc, f)).collect();
    let mut checks: Vec<Value> = vec![];
    let mut push = |id: &str, ok: bool, msg: String, val: Value| checks.push(json!({"id": id, "ok": ok, "note": msg, "value": val}));

    // 1) تحركت فعلاً؟
    let poses: Vec<crate::anim::Pose> = samples.iter().map(|&f| crate::anim::evaluate(doc, f)).collect();
    let mut moved: Vec<String> = vec![];
    for (i, b) in doc.bones.iter().enumerate() {
        let (mut lo, mut hi) = ([f32::MAX; 5], [f32::MIN; 5]);
        for p in &poses {
            let l = p.locals[i];
            for (k, v) in [l.rot, l.x, l.y, l.sy, l.sx.abs()].into_iter().enumerate() { lo[k] = lo[k].min(v); hi[k] = hi[k].max(v); }
        }
        if hi[0] - lo[0] > 0.03 || hi[1] - lo[1] > 1.0 || hi[2] - lo[2] > 1.0 || hi[3] - lo[3] > 0.01 || hi[4] - lo[4] > 0.01 {
            moved.push(if roles[i].is_empty() { b.name.clone() } else { roles[i].clone() });
        }
    }
    let c0 = bounds.first().copied().flatten().map(|b| (b[0] + b[2]) / 2.0);
    let c1 = bounds.last().copied().flatten().map(|b| (b[0] + b[2]) / 2.0);
    let dx = match (c0, c1) { (Some(a), Some(b)) => b - a, _ => 0.0 };
    push("moved", !moved.is_empty(), if moved.is_empty() { "ما تحركت أي عظمة".into() } else { format!("{} عظمة تحركت", moved.len()) }, json!(moved.len()));

    // 2) العظام المطلوبة
    if !e.bones.is_empty() {
        let miss: Vec<&String> = e.bones.iter().filter(|want| {
            let wl = want.to_lowercase();
            // الدور بالضبط أو بدايته (arm تشمل arm_l و arm_r) أو اسم العظمة
            !moved.iter().any(|m| m == &wl || m.starts_with(&wl))
        }).filter(|want| {
            let wl = want.to_lowercase();
            // إذا العظمة أصلاً مو موجودة بالشخصية ما نحسبها فشل
            roles.iter().any(|r| r == &wl || r.starts_with(&wl)) || doc.bones.iter().any(|b| b.name.to_lowercase() == wl)
        }).collect();
        push("bones", miss.is_empty(), if miss.is_empty() { "العظام المطلوبة تحركت".into() } else { format!("ما تحركت: {}", miss.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("، ")) }, json!(miss));
    }

    // 3) الاتجاه والوصول
    if e.travel != 0.0 {
        let ok = dx * e.travel > w * 0.05;
        push("direction", ok, format!("انتقل {:.0} بكسل {}", dx.abs(), if dx > 0.0 { "يمين" } else { "يسار" }), json!(dx.round()));
        if e.reach_edge {
            let last = bounds.last().copied().flatten();
            let first = bounds.first().copied().flatten();
            let margin = w * 0.08;
            let reach = last.map_or(false, |b| if e.travel > 0.0 { b[2] >= w - margin } else { b[0] <= margin });
            let start = first.map_or(false, |b| if e.travel > 0.0 { b[0] <= margin * 2.0 } else { b[2] >= w - margin * 2.0 });
            push("reach", reach && start, format!("{}، {}", if start { "بدا من حافة اللوحة" } else { "ما بدا من الحافة" }, if reach { "ووصل للحافة الثانية" } else { "وما وصل للحافة الثانية" }), json!([first, last]));
        }
    }

    // 4) داخل اللوحة
    let out = bounds.iter().flatten().map(|b| (-b[0]).max(b[2] - w).max(-b[1]).max(b[3] - h).max(0.0)).fold(0.0f32, f32::max);
    let out0 = bounds.first().copied().flatten().map_or(0.0, |b| (-b[0]).max(b[2] - w).max(-b[1]).max(b[3] - h).max(0.0));
    push("inside", out <= out0 + 3.0, if out <= out0 + 3.0 { "بقت داخل اللوحة".into() } else { format!("طلعت برا اللوحة {:.0} بكسل", out) }, json!(out.round()));
    let empty = bounds.iter().filter(|b| b.is_none()).count();
    push("visible", empty == 0, if empty == 0 { "الشخصية ظاهرة بكل العينات".into() } else { format!("اختفت بـ{} عينة", empty) }, json!(empty));

    // 5) تشوه: طول كل عظمة بالعالم وحجم الشخصية
    let rest = crate::presets::base_world(doc);
    let mut worst = 1.0f32;
    let mut worst_bone = String::new();
    // الوضعية النهائية بعد المؤثرات (IK وغيره)، مو بس المفاتيح
    let mut bend = 0.0f32;
    let mut bend_bone = String::new();
    for &f in &samples {
        let wd = crate::render::frame_ctx(doc, f).world;
        if e.gait {
            // الرجل بالمشي ما تتأرجح أكثر من ~80° عن وضعها (نسبةً للجسم)
            for (i, r) in roles.iter().enumerate() {
                if !(r.starts_with("leg_") || r.starts_with("front_leg") || r.starts_with("back_leg")) { continue; }
                // الاتجاه بمحاور الجذر (حتى الاستدارة/المراية ما تنحسب انثناء)
                let rel = |w: &[crate::geom::Affine]| -> f32 {
                    let r = doc.bones.iter().position(|b| b.parent.is_none()).unwrap_or(0);
                    let Some(inv) = w[r].invert() else { return 0.0 };
                    let (ax, ay) = inv.apply(w[i].tx, w[i].ty);
                    let (bx, by) = { let (x, y) = w[i].apply(1.0, 0.0); inv.apply(x, y) };
                    (by - ay).atan2(bx - ax)
                };
                let d0 = rel(&rest);
                let d1 = rel(&wd);
                let mut d = (d1 - d0).rem_euclid(2.0 * std::f32::consts::PI);
                if d > std::f32::consts::PI { d = 2.0 * std::f32::consts::PI - d; }
                if d > bend { bend = d; bend_bone = doc.bones[i].name.clone(); }
            }
        }
        for (i, b) in doc.bones.iter().enumerate() {
            if b.length < 2.0 { continue; }
            let (a0, a1) = ends(&rest[i], b.length);
            let (b0, b1) = ends(&wd[i], b.length);
            let r = dist(b0, b1) / dist(a0, a1).max(0.5);
            let dev = if r > 1.0 { r } else { 1.0 / r.max(1e-3) };
            if dev > worst { worst = dev; worst_bone = b.name.clone(); }
        }
    }
    let areas: Vec<f32> = bounds.iter().flatten().map(|b| (b[2] - b[0]).max(1.0) * (b[3] - b[1]).max(1.0)).collect();
    let a_ratio = if areas.is_empty() { 1.0 } else { areas.iter().cloned().fold(f32::MIN, f32::max) / areas.iter().cloned().fold(f32::MAX, f32::min) };
    if bend > 1.4 {
        push("limbs", false, format!("الرجل «{}» انثنت {:.0}° عن وضعها (غير طبيعي للمشي)", bend_bone, bend.to_degrees()), json!(bend.to_degrees().round()));
    } else if e.gait {
        push("limbs", true, format!("زوايا الرجلين طبيعية (أقصى {:.0}°)", bend.to_degrees()), json!(bend.to_degrees().round()));
    }
    let deform_ok = worst < 1.6 && a_ratio < 3.0;
    push("deform", deform_ok, if deform_ok { "ماكو تشوه (أطوال العظام محفوظة)".into() } else if worst >= 1.6 { format!("العظمة «{}» انمطت/انضغطت ×{:.2}", worst_bone, worst) } else { format!("حجم الشخصية تغير ×{:.1}", a_ratio) }, json!({"bone_stretch": (worst * 100.0).round() / 100.0, "area_ratio": (a_ratio * 100.0).round() / 100.0}));

    // 6) القدم على الأرض وما تنزلق (للمشي والركض)
    if e.gait {
        let feet: Vec<usize> = roles.iter().enumerate().filter(|(_, r)| r.starts_with("shin_") || r.starts_with("front_shin") || r.starts_with("back_shin")).map(|(i, _)| i).collect();
        let feet: Vec<usize> = if feet.is_empty() { roles.iter().enumerate().filter(|(_, r)| r.contains("leg_")).map(|(i, _)| i).collect() } else { feet };
        if feet.is_empty() {
            push("feet", false, "ماكو عظام رجلين حتى نفحص القدم".into(), json!(null));
        } else {
            // السماحية من طول الشخصية (مو من عظمة القدم وحدها، الي ممكن تكون قصيرة)
            let ch = bounds.iter().flatten().map(|b| b[3] - b[1]).fold(0.0f32, f32::max);
            let leg = (ch * 0.25).max(feet.iter().map(|&i| doc.bones[i].length).fold(0.0f32, f32::max)).max(10.0);
            let dense: Vec<f32> = { let mut v = vec![]; let mut f = from; while f <= to { v.push(f); f += 1.0; } v };
            // نقطة القدم المرسومة (مو طرف العظمة، الي ممكن يكون قصير بشخصيات سباين وموهو)
            let tips: Vec<Vec<[f32; 2]>> = dense.iter().map(|&f| {
                let c = crate::render::frame_ctx(doc, f);
                let fp = presets::foot_points(doc, &c.world);
                if fp.is_empty() { feet.iter().map(|&i| ends(&c.world[i], doc.bones[i].length).1).collect() } else { fp }
            }).collect();
            let ground = tips[0].iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            let tol = leg * 0.25;
            let (mut contact, mut slip, mut travel) = (0usize, 0.0f32, 0.0f32);
            for k in 1..tips.len() {
                if tips[k].iter().any(|p| (p[1] - ground).abs() < tol) { contact += 1; }
                // القدم الواقفة = أثبت قدم لامسة الأرض بالإطارين؛ حركتها الأفقية = انزلاق
                let planted = (0..tips[k].len()).filter(|&j| (tips[k][j][1] - ground).abs() < tol * 0.6 && (tips[k - 1][j][1] - ground).abs() < tol * 0.6)
                    .map(|j| (tips[k][j][0] - tips[k - 1][j][0]).abs()).fold(f32::MAX, f32::min);
                if planted < f32::MAX { slip += planted; }
                let ra = crate::render::frame_ctx(doc, dense[k]).world.first().map(|w| w.tx).unwrap_or(0.0);
                let rb = crate::render::frame_ctx(doc, dense[k - 1]).world.first().map(|w| w.tx).unwrap_or(0.0);
                travel += (ra - rb).abs();
            }
            let cratio = contact as f32 / (tips.len() - 1).max(1) as f32;
            push("ground", cratio > 0.7, format!("القدم على الأرض {:.0}٪ من الوقت", cratio * 100.0), json!((cratio * 100.0).round()));
            let sr = if travel > 1.0 { slip / travel } else { slip / leg };
            push("slip", sr < 0.45, if sr < 0.45 { format!("انزلاق القدم قليل ({:.0}٪)", sr * 100.0) } else { format!("القدم تنزلق ({:.0}٪ من المسافة)", sr * 100.0) }, json!((sr * 100.0).round()));
        }
    }

    // 7) التوقيت
    if e.seconds > 0.0 {
        let got = (to - from + 1.0) / fps;
        let ok = (got - e.seconds).abs() <= 1.5 / fps + 0.02;
        push("timing", ok, format!("المدة {:.2} ثانية (المطلوب {:.2})", got, e.seconds), json!((got * 100.0).round() / 100.0));
    }

    // 8) ترتيب الطبقات ما تخربط (إلا إذا جان بيه مفاتيح ترتيب مقصودة)
    let z_keyed = doc.tracks.iter().any(|t| matches!(t.target, Target::Layer(_)) && t.channel == Channel::Z);
    let o0 = crate::render::draw_order(&poses[0]);
    let changed = poses.iter().any(|p| crate::render::draw_order(p) != o0);
    push("layers", !changed || z_keyed, if !changed { "ترتيب الطبقات محفوظ".into() } else if z_keyed { "ترتيب الطبقات يتغير بمفاتيح مقصودة".into() } else { "ترتيب الطبقات تخربط".into() }, json!(changed));

    let ok = checks.iter().all(|c| c["ok"].as_bool().unwrap_or(false));
    json!({"ok": ok, "checks": checks, "dx": dx.round(), "moved": moved, "samples": samples, "bounds": bounds})
}
