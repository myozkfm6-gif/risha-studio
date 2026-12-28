//! المسرح: كاميرا بعمق، ومسك الأشياء، وجمهور، وحوار بين شخصيتين، وترجمة كلمة كلمة.
use crate::geom::{wrap_angle, Affine};
use crate::model::*;
use crate::perform::{lay, two_bone, Live, Puppet};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::f32::consts::PI;

fn smooth(u: f32) -> f32 { let u = u.clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) }

// ---------------------------------------------------------------- العمق التلقائي
type Box4 = [f32; 4];
fn layer_box(doc: &Document, ctx: &crate::render::FrameCtx, li: usize, frame: f32) -> Option<Box4> {
    let l = &doc.layers[li];
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut add = |x: f32, y: f32| { b[0] = b[0].min(x); b[1] = b[1].min(y); b[2] = b[2].max(x); b[3] = b[3].max(y); };
    if let Some(img) = &l.image {
        let r = img.regions.get(img.region as usize)?;
        let m = crate::render::image_matrix(doc, ctx, l, img, *r);
        for (x, y) in [(0.0, 0.0), (r[2], 0.0), (0.0, r[3]), (r[2], r[3])] { let p = m.apply(x, y); add(p.0, p.1); }
    }
    for s in crate::render::layer_shapes(doc, ctx, li, frame.max(0.0) as u32, None) { for p in s { add(p.0, p.1); } }
    (b[0] < b[2]).then_some(b)
}

/// يوزع الطبقات على أعماق حسب مكانها بالمنظور: السما ثابتة، البعيد يتحرك أقل، الشخصيات والأرض 1، والي گدامها أسرع.
/// شكل المشهد والكاميرا واگفة ما يتغير ولا بكسل.
pub fn auto_depth(doc: &mut Document, frame: f32) -> Result<Vec<(Id, f32)>, String> {
    let ctx = crate::render::frame_ctx(doc, frame);
    let (w, h) = (doc.width as f32, doc.height as f32);
    let boxes: Vec<Option<Box4>> = (0..doc.layers.len()).map(|i| if doc.layers[i].visible { layer_box(doc, &ctx, i, frame) } else { None }).collect();
    let rigged: Vec<bool> = doc.layers.iter().map(|l| !crate::intel::layer_influence(l).0.is_empty()).collect();
    let who: Vec<usize> = (0..boxes.len()).filter(|&i| rigged[i] && boxes[i].is_some()).collect();
    let feet = who.iter().map(|&i| boxes[i].unwrap()[3]).fold(f32::MIN, f32::max);
    let feet = if who.is_empty() { h * 0.9 } else { feet.min(h) };
    let (first, last) = (who.first().copied().unwrap_or(boxes.len()), who.last().copied().unwrap_or(boxes.len()));
    // كل الطبقات المتلامسة بنفس الجهة هي شي واحد (بيت من عشر طبقات يتحرك سوا)
    let free: Vec<usize> = (0..boxes.len()).filter(|&i| !rigged[i] && boxes[i].is_some()).collect();
    let big = |b: &Box4| b[2] - b[0] > w * 0.85;
    let mut set: Vec<usize> = (0..boxes.len()).collect();
    fn root(s: &mut [usize], mut i: usize) -> usize { while s[i] != i { s[i] = s[s[i]]; i = s[i]; } i }
    for (k, &i) in free.iter().enumerate() { for &j in &free[k + 1..] {
        let (a, b) = (boxes[i].unwrap(), boxes[j].unwrap());
        if (i < first) != (j < first) || big(&a) || big(&b) { continue; }
        let touch = a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
        let kin = doc.layers[i].group.is_some() && doc.layers[i].group == doc.layers[j].group;
        if touch || kin { let (x, y) = (root(&mut set, i), root(&mut set, j)); set[x] = y; }
    } }
    // خط الأفق: أعلى أرضية عريضة ورا الشخصيات
    let ground = |b: &Box4| big(b) && b[3] >= feet - h * 0.03 && b[1] > h * 0.15;
    let sky = free.iter().filter(|&&i| i < first).filter_map(|&i| boxes[i]).filter(|b| ground(b)).map(|b| b[1]).fold(f32::MAX, f32::min);
    let sky = if sky == f32::MAX { h * 0.45 } else { sky.min(feet - h * 0.1) };
    // آخر لوحة تغطي المشهد كله من ورا (سما أو جدار)
    let back = (0..boxes.len()).filter(|&i| i < first).filter_map(|i| boxes[i].map(|b| (i, b))).take_while(|x| big(&x.1)).filter(|x| x.1[1] < h * 0.1).map(|x| x.0).last().unwrap_or(0);
    let mut out = vec![];
    for &i in &free {
        let r = root(&mut set, i);
        let b = free.iter().filter(|&&j| root(&mut set, j) == r).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, &j| { let b = boxes[j].unwrap(); [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] });
        let d = if i > last && !who.is_empty() { if b[3] > feet + h * 0.02 || big(&b) { 1.45 } else { 1.0 } }
            else if ground(&b) { 1.0 }
            else if big(&b) { if (b[3] < sky + h * 0.05 && b[1] < h * 0.1) || i <= back { 0.0 } else if b[3] < sky + h * 0.05 { 0.35 } else { 0.75 } }
            // الي ما واصل الأفق طاير: غيمة
            else if b[3] < sky { 0.15 }
            else { (0.35 + 0.65 * (b[3] - sky) / (feet - sky).max(1.0)).clamp(0.3, 1.0) };
        out.push((doc.layers[i].id, (d * 20.0).round() / 20.0));
    }
    if out.iter().all(|x| x.1 == 1.0) { return Err("ماكو خلفية أو مقدمة منفصلة بطبقات حتى ينطيها عمق".into()); }
    doc.fx.retain(|f| !matches!(f, crate::fx::Fx::Parallax { layer, .. } if out.iter().any(|o| o.0 == *layer)));
    for &(layer, depth) in &out { if depth != 1.0 { let id = doc.alloc(); doc.fx.push(crate::fx::Fx::Parallax { id, layer, depth }); } }
    // الأقنعة لازم بنفس عمق طبقتها
    Ok(out)
}

// ---------------------------------------------------------------- حركات الكاميرا
pub const MOVES: &[(&str, &str)] = &[("push", "تقدّم للشخصية"), ("pull", "رجوع وكشف المشهد"), ("close", "لقطة وجه"), ("pan_right", "سحب لليمين"), ("pan_left", "سحب لليسار"),
    ("orbit", "دوران بعمق"), ("crane", "رافعة من فوگ"), ("follow", "تلحق الشخصية"), ("hand", "كاميرا باليد"), ("whip", "لفتة سريعة"), ("reset", "ترجع لمكانها"),
    ("wide", "لقطة واسعة"), ("medium", "لقطة متوسطة"), ("full", "الجسم كامل"), ("cowboy", "من الركبة"), ("extreme_close", "قريبة جداً"),
    ("eyes", "على العيون"), ("low", "من جوه (بطل)"), ("high", "من فوگ"), ("dutch_left", "مايلة يسار"), ("dutch_right", "مايلة يمين"),
    ("left_third", "الشخصية بالثلث اليسار"), ("right_third", "الشخصية بالثلث اليمين"), ("headroom", "فسحة فوگ الراس"), ("feet", "على الأقدام"),
    ("dolly_zoom", "دوار (دولي زوم)"), ("zoom_in", "زوم سريع للوجه"), ("tilt_up", "نظرة من جوه لفوگ"), ("tilt_down", "نظرة من فوگ لجوه"),
    ("shake", "هزة قوية"), ("breathe", "تنفس هادئ"), ("spin", "لفة دخول")];

#[derive(Clone, Debug, Deserialize)]
pub struct ShotArgs { pub kind: String, pub from: f32, pub to: f32, #[serde(default)] pub who: Option<Value>, #[serde(default)] pub strength: Option<f32> }
use serde_json::Value;

const CAM: [Channel; 4] = [Channel::X, Channel::Y, Channel::Sx, Channel::Z];
fn cam_now(doc: &Document, f: f32) -> [f32; 5] { let p = crate::anim::evaluate_keys(doc, f); [p.camera[0], p.camera[1], p.camera[2], p.camera_z, p.camera[3]] }

fn cam_keys(doc: &mut Document, from: f32, to: f32, pts: &[(f32, [f32; 5])], interp: Interp) {
    let chans = [CAM[0], CAM[1], CAM[2], CAM[3], Channel::Rot];
    let was = cam_now(doc, (from - 1.0).max(0.0));
    for (c, ch) in chans.into_iter().enumerate() {
        let vary = pts.iter().any(|p| (p.1[c] - was[c]).abs() > 1e-4);
        let i = doc.tracks.iter().position(|t| t.target == Target::Camera && t.channel == ch);
        if i.is_none() && !vary { continue; }
        let i = i.unwrap_or_else(|| { doc.tracks.push(Track { target: Target::Camera, channel: ch, keys: vec![] }); doc.tracks.len() - 1 });
        let t = &mut doc.tracks[i];
        t.keys.retain(|k| k.frame < from - 0.5 || k.frame > to + 0.5);
        // قبل اللقطة تبقى مثل ما جانت
        if from > 0.5 && !t.keys.iter().any(|k| k.frame < from) { t.keys.push(Key { frame: from - 1.0, value: was[c], interp: Interp::Step }); }
        for p in pts { t.keys.push(Key { frame: p.0, value: p.1[c], interp }); }
        t.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
    }
}

/// إطار يحتوي مربع: (x, y, تقريب) بدون ما تبين حافة اللوحة.
fn frame_on(doc: &Document, b: Box4, fill: f32) -> [f32; 3] {
    let (w, h) = (doc.width as f32, doc.height as f32);
    let z = (h * fill / (b[3] - b[1]).max(1.0)).min(w * fill / (b[2] - b[0]).max(1.0)).clamp(1.0, 6.0);
    let (rx, ry) = (w * 0.5 * (1.0 - 1.0 / z), h * 0.5 * (1.0 - 1.0 / z));
    [((b[0] + b[2]) * 0.5 - w * 0.5).clamp(-rx, rx), ((b[1] + b[3]) * 0.5 - h * 0.5).clamp(-ry, ry), z]
}

fn whom(who: &Option<Value>) -> Option<String> { who.as_ref().and_then(|v| v.as_str().map(String::from).or_else(|| v.as_u64().map(|n| n.to_string()))) }
fn body_box(doc: &Document, who: Option<&str>, f: f32) -> Option<Box4> { crate::cast::with(doc, who, |d| crate::presets::char_bounds(d, f)).ok()? }
/// الراس والصدر.
fn face_box(doc: &Document, who: Option<&str>, f: f32) -> Option<Box4> {
    let b = body_box(doc, who, f)?;
    let hb = crate::cast::with(doc, who, |d| {
        let h = Puppet::build(d, f, true).head.and_then(|h| d.bone_index(h))?;
        let w = crate::render::frame_ctx(d, f).world;
        let a = (w[h].tx, w[h].ty); let e = w[h].apply(d.bones[h].length, 0.0);
        Some([a.0.min(e.0), a.1.min(e.1), a.0.max(e.0), a.1.max(e.1)])
    }).ok()??;
    let r = ((b[3] - b[1]) * 0.16).max(hb[3] - hb[1]);
    let c = ((hb[0] + hb[2]) * 0.5, (hb[1] + hb[3]) * 0.5);
    Some([(c.0 - r).max(b[0] - r), (c.1 - r).max(b[1] - r * 0.3), (c.0 + r).min(b[2] + r), c.1 + r * 1.5])
}

pub fn shot(doc: &mut Document, a: &ShotArgs) -> Result<(), String> {
    if !MOVES.iter().any(|m| m.0 == a.kind) { return Err(format!("حركة كاميرا غير معروفة: {}. الموجود: {}", a.kind, MOVES.iter().map(|m| m.0).collect::<Vec<_>>().join("، "))); }
    let (from, to) = (a.from.max(0.0).round(), a.to.round());
    if to - from < 2.0 { return Err("المدة قصيرة".into()); }
    if doc.frames < to as u32 + 1 { doc.frames = to as u32 + 1; }
    let k = a.strength.unwrap_or(1.0).clamp(0.1, 2.0);
    let who = whom(&a.who);
    let s = cam_now(doc, from);
    let (w, f) = (doc.width as f32, crate::fx::focal(doc));
    let fps = doc.fps.max(1) as f32;
    let need = |b: Option<Box4>| b.ok_or("ماكو شخصية تركز عليها الكاميرا".to_string());
    let ease = Interp::Ease;
    let samples = |g: &dyn Fn(f32, f32) -> [f32; 5], step: f32| { let n = ((to - from) / step).ceil() as usize; (0..=n).map(|i| { let fr = (from + i as f32 * step).min(to); (fr, g((fr - from) / (to - from), fr)) }).collect::<Vec<_>>() };
    // سحبة بتقريب بسيط حتى ما تبين حافة اللوحة
    let side = |z: f32| w * 0.5 * (1.0 - 1.0 / z) * 0.96;
    match a.kind.as_str() {
        "push" => {
            // تقدم حقيقي بالعمق (الخلفية تنفتح) ويا توجيه للشخصية
            // بدون شخصية: لنص المشهد
            let b = body_box(doc, who.as_deref(), to).unwrap_or([w * 0.25, doc.height as f32 * 0.25, w * 0.75, doc.height as f32 * 0.75]);
            let t = frame_on(doc, b, 0.92);
            let cz = f * (1.0 - 1.0 / (1.0 + 0.35 * k));
            cam_keys(doc, from, to, &[(from, s), (to, [t[0], t[1], (t[2] / (1.0 + 0.35 * k)).max(1.0), cz, 0.0])], ease);
        }
        "close" => { let b = need(face_box(doc, who.as_deref(), to))?; let t = frame_on(doc, b, 0.85); cam_keys(doc, from, to, &[(from, s), (to, [t[0], t[1], t[2], 0.0, 0.0])], ease); }
        "pull" => {
            let b = body_box(doc, who.as_deref(), from).unwrap_or([w * 0.35, doc.height as f32 * 0.3, w * 0.65, doc.height as f32 * 0.8]);
            let t = frame_on(doc, b, 0.8);
            let cz = f * (1.0 - 1.0 / (1.0 + 0.3 * k));
            cam_keys(doc, from, to, &[(from, [t[0], t[1], (t[2] / (1.0 + 0.3 * k)).max(1.0), cz, 0.0]), (to, [0.0, 0.0, 1.0, 0.0, 0.0])], ease);
        }
        "pan_right" | "pan_left" => { let d = if a.kind == "pan_right" { 1.0 } else { -1.0 }; let z = 1.0 + 0.3 * k; cam_keys(doc, from, to, &[(from, [-d * side(z), 0.0, z, 0.0, 0.0]), (to, [d * side(z), 0.0, z, 0.0, 0.0])], ease); }
        "orbit" => { let z = 1.0 + 0.22 * k; let p = samples(&|u, _| { let q = 2.0 * PI * u; [side(z) * q.sin(), -side(z) * 0.12 * (1.0 - q.cos()), z, f * 0.06 * k * (1.0 - q.cos()), 0.0] }, 2.0); cam_keys(doc, from, to, &p, Interp::Linear); }
        "crane" => { let z = 1.0 + 0.35 * k; let r = doc.height as f32 * 0.5 * (1.0 - 1.0 / z) * 0.96; cam_keys(doc, from, to, &[(from, [0.0, -r, z, 0.0, 0.0]), (to, [0.0, r, z, f * 0.05 * k, 0.0])], ease); }
        "whip" => { let z = 1.0 + 0.4 * k; let m = from + (to - from) * 0.35; let e = m + (fps * 0.28).max(3.0); let e = e.min(to); let x = side(z);
            cam_keys(doc, from, to, &[(from, [-x, 0.0, z, 0.0, 0.0]), (m, [-x, 0.0, z, 0.0, 0.0]), (e, [x, 0.0, z, 0.0, 0.0]), (to, [x, 0.0, z, 0.0, 0.0])], ease); }
        "hand" => { let z = 1.05 + 0.03 * k; let g = |t: f32, i: u32| crate::fx::smooth_noise(t, 40 + i); let r = side(z).min(w * 0.012 * k);
            let p = samples(&|_, fr| { let t = fr / fps; [s[0] + r * (g(t * 0.9, 1) + 0.35 * g(t * 3.1, 2)) * 0.7, s[1] + r * (g(t * 0.8, 3) + 0.35 * g(t * 2.7, 4)) * 0.55, s[2].max(z), s[3], 0.006 * k * g(t * 0.7, 5)] }, 2.0); cam_keys(doc, from, to, &p, Interp::Linear); }
        "follow" => {
            let z = 1.0 + 0.45 * k;
            let mut v = vec![];
            let step = 2.0; let n = ((to - from) / step).ceil() as usize;
            for i in 0..=n { let fr = (from + i as f32 * step).min(to); let b = need(body_box(doc, who.as_deref(), fr))?; v.push((fr, [(b[0] + b[2]) * 0.5 - w * 0.5, (b[1] + b[3]) * 0.5 - doc.height as f32 * 0.5])); }
            // نعومة ثقيلة للجهتين: الكاميرا ما ترجف ويا الخطوات
            let r = (fps * 0.45 / step).round().max(1.0) as i64; let len = v.len() as i64;
            let (lx, ly) = (side(z), doc.height as f32 * 0.5 * (1.0 - 1.0 / z) * 0.96);
            let p: Vec<_> = (0..len).map(|i| { let (mut x, mut y, mut m) = (0.0, 0.0, 0.0); for d in -2 * r..=2 * r { let g = (-(d * d) as f32 / (r * r) as f32).exp(); let q = &v[(i + d).clamp(0, len - 1) as usize].1; x += q[0] * g; y += q[1] * g; m += g; }
                let fr = v[i as usize].0; let e = if from > 0.5 { smooth((fr - from) / (fps * 0.5)) } else { 1.0 };
                let t = [(x / m).clamp(-lx, lx), (y / m).clamp(-ly, ly), z, 0.0, 0.0]; (fr, std::array::from_fn(|c| s[c] + (t[c] - s[c]) * e)) }).collect();
            cam_keys(doc, from, to, &p, Interp::Linear);
        }
        // لقطات ثابتة: قطع مباشر على الكادر ويبقى
        "wide" | "medium" | "full" | "cowboy" | "extreme_close" | "eyes" | "low" | "high" | "dutch_left" | "dutch_right" | "left_third" | "right_third" | "headroom" | "feet" => {
            let h = doc.height as f32;
            let b = if a.kind == "wide" { [0.0, 0.0, w, h] } else { need(body_box(doc, who.as_deref(), from))? };
            let (bw, bh) = (b[2] - b[0], b[3] - b[1]);
            // شريحة من الجسم من أعلى (نسبة) لأسفل (نسبة)
            let part = |t: f32, u: f32, n: f32| { let c = (b[0] + b[2]) * 0.5; [c - bw * n * 0.5, b[1] + bh * t, c + bw * n * 0.5, b[1] + bh * u] };
            let face = |doc: &Document| need(face_box(doc, who.as_deref(), from));
            let (mut t, rot) = match a.kind.as_str() {
                "wide" => ([0.0, 0.0, 1.0], 0.0),
                "medium" => (frame_on(doc, part(0.0, 0.58, 0.8), 0.9), 0.0),
                "full" => (frame_on(doc, b, 0.86), 0.0),
                "cowboy" => (frame_on(doc, part(0.0, 0.76, 0.9), 0.92), 0.0),
                "extreme_close" => { let f = face(doc)?; let (cx, cy, hw, hh) = ((f[0] + f[2]) * 0.5, (f[1] + f[3]) * 0.5, (f[2] - f[0]) * 0.3, (f[3] - f[1]) * 0.3); (frame_on(doc, [cx - hw, cy - hh, cx + hw, cy + hh], 0.95), 0.0) }
                "eyes" => { let f = face(doc)?; let y = f[1] + (f[3] - f[1]) * 0.42; let hh = (f[3] - f[1]) * 0.14; (frame_on(doc, [f[0], y - hh, f[2], y + hh], 0.9), 0.0) }
                "low" => (frame_on(doc, part(0.3, 1.0, 0.9), 0.9), 0.05),
                "high" => (frame_on(doc, part(-0.15, 0.55, 1.1), 0.9), -0.04),
                "dutch_left" => (frame_on(doc, b, 0.8), -0.16),
                "dutch_right" => (frame_on(doc, b, 0.8), 0.16),
                "left_third" | "right_third" => { let mut t = frame_on(doc, b, 0.6); t[2] = t[2].max(1.5); t = [(b[0] + b[2]) * 0.5 - w * 0.5 + if a.kind == "left_third" { w / (6.0 * t[2]) } else { -w / (6.0 * t[2]) }, t[1], t[2]]; (t, 0.0) }
                "headroom" => (frame_on(doc, part(-0.35, 0.6, 1.0), 0.95), 0.0),
                _ => (frame_on(doc, part(0.66, 1.04, 1.0), 0.9), 0.0),
            };
            // القوة: أكبر = أقرب (بالكادر الثابت)
            if a.kind != "wide" { t[2] = (1.0 + (t[2] - 1.0) * (0.6 + 0.4 * k)).clamp(1.0, 6.0); }
            let z = t[2];
            let (rx, ry) = (side(z), h * 0.5 * (1.0 - 1.0 / z) * 0.96);
            let v = [t[0].clamp(-rx, rx), t[1].clamp(-ry, ry), z, 0.0, rot * k.min(1.3)];
            cam_keys(doc, from, to, &[(from, v), (to, v)], Interp::Step);
        }
        "dolly_zoom" => {
            let b = need(body_box(doc, who.as_deref(), from))?; let t = frame_on(doc, b, 0.7);
            let cz = f * 0.3 * k.min(1.5);
            cam_keys(doc, from, to, &[(from, [t[0], t[1], t[2] * 1.45, 0.0, 0.0]), (to, [t[0], t[1], (t[2] * 0.85).max(1.0), cz, 0.0])], ease);
        }
        "zoom_in" => { let b = need(face_box(doc, who.as_deref(), from))?; let t = frame_on(doc, b, 0.85); let e = (from + (fps * 0.4).max(3.0)).min(to); let v = [t[0], t[1], t[2], 0.0, 0.0]; cam_keys(doc, from, to, &[(from, s), (e, v), (to, v)], ease); }
        "tilt_up" | "tilt_down" => { let z = 1.0 + 0.4 * k; let h = doc.height as f32; let r = h * 0.5 * (1.0 - 1.0 / z) * 0.96; let d = if a.kind == "tilt_up" { 1.0 } else { -1.0 }; cam_keys(doc, from, to, &[(from, [0.0, d * r, z, 0.0, 0.0]), (to, [0.0, -d * r, z, 0.0, 0.0])], ease); }
        "shake" => { let z = 1.08 + 0.04 * k; let r = side(z).min(w * 0.025 * k);
            let p = samples(&|u, fr| { let t = fr / fps * 9.0; let fade = 1.0 - u; [r * fade * crate::fx::smooth_noise(t, 71), r * fade * crate::fx::smooth_noise(t, 72), z, 0.0, 0.02 * k * fade * crate::fx::smooth_noise(t, 73)] }, 1.0); cam_keys(doc, from, to, &p, Interp::Linear); }
        "breathe" => { let z = 1.04; let p = samples(&|_, fr| { let q = 2.0 * PI * fr / (fps * 4.0); [0.0, doc.height as f32 * 0.006 * k * q.sin(), z + 0.02 * k * q.sin(), 0.0, 0.0] }, 3.0); cam_keys(doc, from, to, &p, Interp::Linear); }
        "spin" => { let z = 1.0 + 0.5 * k; cam_keys(doc, from, to, &[(from, [0.0, 0.0, z, 0.0, PI * 2.0]), (to, [0.0, 0.0, 1.0, 0.0, 0.0])], ease); }
        _ => cam_keys(doc, from, to, &[(from, s), (to, [0.0, 0.0, 1.0, 0.0, 0.0])], ease),
    }
    Ok(())
}

// ---------------------------------------------------------------- تغيير المقاس (يوتيوب ← تيك توك)
/// مركز نافذة القص لكل إطار (إحداثيات اللوحة بعد الكاميرا) لما نملي مقاس ثاني (w×h نسبة) من نفس المشهد:
/// النافذة تلحق الشخصية بنعومة، وما تطلع برا اللوحة.
pub fn reframe(doc: &Document, w: f32, h: f32, who: Option<&str>) -> Vec<[f32; 2]> {
    let (cw, ch) = (doc.width as f32, doc.height as f32);
    let n = doc.frames.max(1) as usize;
    let k = (cw / w.max(1.0)).min(ch / h.max(1.0));
    let win = [w * k, h * k];
    let mid = [cw * 0.5, ch * 0.5];
    if win[0] > cw * 0.995 && win[1] > ch * 0.995 { return vec![mid; n]; }
    let cast: Vec<_> = match who { Some(i) => vec![i.to_string()], None => (1..=crate::cast::actors(doc).len()).map(|i| i.to_string()).collect() };
    // الشخصيات منفصلة مرة وحدة، حتى ما نعيد العزل بكل إطار
    let docs: Vec<Document> = if cast.len() < 2 && who.is_none() { vec![doc.clone()] } else { cast.iter().filter_map(|c| crate::cast::with(doc, Some(c), |d| d.clone()).ok()).collect() };
    let step = ((n / 240).max(2)) as f32;
    let len = ((n - 1) as f32 / step).ceil() as usize + 1;
    let raw: Vec<[f32; 2]> = (0..len).map(|i| {
        let f = (i as f32 * step).min((n - 1) as f32);
        let pose = crate::anim::evaluate_keys(doc, f);
        let view = crate::fx::view_matrix_3d(doc, pose.camera, pose.camera_z, 1.0, 0.0);
        let boxes: Vec<Box4> = docs.iter().filter_map(|d| crate::presets::char_bounds(d, f)).map(|b| match &view {
            None => b,
            Some(m) => { let q = [m.apply(b[0], b[1]), m.apply(b[2], b[1]), m.apply(b[0], b[3]), m.apply(b[2], b[3])];
                [q.iter().map(|p| p.0).fold(f32::MAX, f32::min), q.iter().map(|p| p.1).fold(f32::MAX, f32::min), q.iter().map(|p| p.0).fold(f32::MIN, f32::max), q.iter().map(|p| p.1).fold(f32::MIN, f32::max)] }
        // بس الي يبين بالكادر
        }).filter(|b| b[2] > 0.0 && b[0] < cw && b[3] > 0.0 && b[1] < ch).collect();
        let all = boxes.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        if boxes.is_empty() { return mid; }
        // الكل يدخل بالنافذة؟ نوسطهم. وإلا الأكبر (الأقرب للكاميرا)
        let b = if all[2] - all[0] <= win[0] * 1.1 { all } else { *boxes.iter().max_by(|a, b| ((a[2] - a[0]) * (a[3] - a[1])).total_cmp(&((b[2] - b[0]) * (b[3] - b[1])))).unwrap() };
        // الراس أهم من الرجل إذا الشخصية أطول من النافذة
        let y = if b[3] - b[1] > win[1] { b[1] + win[1] * 0.45 } else { (b[1] + b[3]) * 0.5 };
        [(b[0] + b[2]) * 0.5, y]
    }).collect();
    let r = (doc.fps.max(1) as f32 * 0.4 / step).round().max(1.0) as i64;
    let lim = [win[0] * 0.5, win[1] * 0.5];
    let soft: Vec<[f32; 2]> = (0..len as i64).map(|i| {
        let (mut p, mut m) = ([0.0f32; 2], 0.0f32);
        for d in -2 * r..=2 * r { let g = (-(d * d) as f32 / (r * r) as f32).exp(); let q = raw[(i + d).clamp(0, len as i64 - 1) as usize]; p[0] += q[0] * g; p[1] += q[1] * g; m += g; }
        [(p[0] / m).clamp(lim[0], (cw - lim[0]).max(lim[0])), (p[1] / m).clamp(lim[1], (ch - lim[1]).max(lim[1]))]
    }).collect();
    (0..n).map(|f| { let x = f as f32 / step; let i = (x as usize).min(len - 1); let j = (i + 1).min(len - 1); let u = x - i as f32; std::array::from_fn(|c| soft[i][c] + (soft[j][c] - soft[i][c]) * u.clamp(0.0, 1.0)) }).collect()
}

/// طبقات شخصية وحدة (بدون تحديد: الأولى، أو كل المربوط بعظام إذا المشهد بيه وحدة).
pub fn character_layers(doc: &Document, who: Option<&str>) -> Result<std::collections::HashSet<Id>, String> {
    let keep: std::collections::BTreeSet<Id> = match crate::cast::bones_of(doc, who)? { Some(b) => b, None => crate::cast::actors(doc).first().map(|a| a.bones.clone()).unwrap_or_else(|| doc.bones.iter().map(|b| b.id).collect()) };
    let ids: std::collections::HashSet<Id> = doc.layers.iter().filter(|l| crate::intel::layer_influence(l).0.iter().any(|b| keep.contains(b))).map(|l| l.id).collect();
    if ids.is_empty() { return Err("ماكو شخصية بالعظام بهالمشهد".into()); }
    Ok(ids)
}

/// يبقي الشخصية بس (للملصقات): باقي الطبقات تختفي وتأثيرات المشهد والكاميرا تنشال.
pub fn isolate(doc: &mut Document, who: Option<&str>) -> Result<usize, String> {
    let ids = character_layers(doc, who)?;
    doc.tracks.retain(|t| !matches!(t.target, Target::Camera));
    doc.fx.retain(|f| !f.bones().is_empty());
    let mut hid = 0;
    for l in doc.layers.iter_mut() { if !ids.contains(&l.id) && l.visible { l.visible = false; hid += 1; } }
    Ok(hid)
}

// ---------------------------------------------------------------- مسك الأشياء
#[derive(Clone, Debug, Deserialize)]
pub struct HoldArgs {
    pub layer: Id,
    #[serde(default)] pub who: Option<Value>,
    /// "l" أو "r" أو فارغ: الأقرب
    #[serde(default)] pub hand: String,
    #[serde(default)] pub from: f32,
    /// بدونه يبقى ماسكها لآخر المشهد
    #[serde(default)] pub to: Option<f32>,
    /// stay يخليها بمكانها، drop توگع للأرض، throw يرميها
    #[serde(default)] pub after: String,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Held { pub hand: String, pub reach: bool, pub keys: usize, pub bone: Id }

pub fn hold(doc: &mut Document, a: &HoldArgs) -> Result<Held, String> {
    let li = doc.layer_index(a.layer).ok_or("الطبقة غير موجودة")?;
    if doc.layers[li].locked { return Err("الطبقة مقفلة".into()); }
    let who = whom(&a.who);
    let from = a.from.max(0.0).round();
    let p = crate::cast::with(doc, who.as_deref(), |d| Puppet::build(d, from, true))?;
    let ctx = crate::render::frame_ctx(doc, from);
    let bx = layer_box(doc, &ctx, li, from).ok_or("الطبقة فارغة بهالإطار")?;
    let c = ((bx[0] + bx[2]) * 0.5, (bx[1] + bx[3]) * 0.5);
    if a.hand == "both" { return carry(doc, li, who.as_deref(), &p, from, bx); }
    // نص الكف المرسوم: مركز الرسم الي على عظمة الكف وأصابعها بس
    let palm: [Option<(usize, (f32, f32))>; 2] = std::array::from_fn(|s| {
        let x = p.arms[s]?;
        let b = doc.bone_index(x.hand.or(x.fore).unwrap_or(x.upper))?;
        let mid = if x.hand.is_some() { (doc.bones[b].length * 0.5, 0.0) } else if x.fore.is_some() { (x.tip, 0.0) } else { (doc.bones[b].length, 0.0) };
        if x.hand.is_none() { return Some((b, mid)); }
        let mut kin = vec![false; doc.bones.len()];
        for i in 0..doc.bones.len() { let mut c = Some(i); let mut n = 0; while let Some(k) = c { if k == b { kin[i] = true; break; } n += 1; if n > 64 { break; } c = doc.bones[k].parent.and_then(|p| doc.bone_index(p)); } }
        let mut bb = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (i, l) in doc.layers.iter().enumerate() {
            if !l.visible || ctx.pose.layer_opacity[i] <= 0.01 { continue; }
            let inf = crate::intel::layer_influence(l).0;
            if inf.is_empty() || !inf.iter().all(|q| doc.bone_index(*q).map_or(false, |k| kin[k])) { continue; }
            if let Some(q) = layer_box(doc, &ctx, i, from) { bb = [bb[0].min(q[0]), bb[1].min(q[1]), bb[2].max(q[2]), bb[3].max(q[3])]; }
        }
        let loc = (bb[0] < bb[2]).then(|| ctx.world[b].invert()).flatten().map(|m| m.apply((bb[0] + bb[2]) * 0.5, (bb[1] + bb[3]) * 0.5));
        Some((b, loc.unwrap_or(mid)))
    });
    let grab = |w: &[Affine], s: usize| palm[s].map(|(b, q)| (b, w[b].apply(q.0, q.1)));
    let dist = |s: usize| grab(&ctx.world, s).map_or(f32::MAX, |g| (g.1 .0 - c.0).hypot(g.1 .1 - c.1));
    let side = match a.hand.as_str() { "l" => 0, "r" => 1, _ => if dist(0) < dist(1) { 0 } else { 1 } };
    let (hb, _) = grab(&ctx.world, side).ok_or("هالشخصية ما بيها هالإيد")?;
    if crate::intel::layer_influence(&doc.layers[li]).0.iter().any(|b| *b == doc.bones[hb].id) { return Err("هاي الطبقة جزء من الشخصية نفسها".into()); }
    let mut out = Held { hand: if side == 0 { "l".into() } else { "r".into() }, reach: true, ..Default::default() };
    let whole = from < 0.5 && a.to.is_none();
    let fps = doc.fps.max(1) as f32;
    // عظمة الشي نفسه: أصلها مركزه
    let id = doc.alloc();
    let name = doc.layers[li].name.clone();
    let mk = |parent: Option<Id>, x: f32, y: f32, rot: f32| Bone { id, name: format!("مسكة {name}"), parent, x, y, rot, sx: 1.0, sy: 1.0, length: 20.0, color: 0xFFFFC93C, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None };
    out.bone = id;
    if whole {
        // حية: تلحق الكف بكل حركة جديدة. الرسم مخزون بوضع الراحة، فالعظمة تنبني من وضع الكف بالإطار
        let g = grab(&ctx.world, side).unwrap().1;
        let inv = ctx.world[hb].invert().ok_or("عظمة الكف مسطحة")?;
        let loc = inv.apply(g.0, g.1);
        let rot = -(ctx.world[hb].b.atan2(ctx.world[hb].a)) * ctx.world[hb].det().signum();
        let hand = doc.bones[hb].id;
        doc.bones.push(mk(Some(hand), loc.0, loc.1, rot));
        bind_here(doc, li, id, from, (g.0 - c.0, g.1 - c.1))?;
        return Ok(out);
    }
    doc.bones.push(mk(None, c.0, c.1, 0.0));
    let me = doc.bones.len() - 1;
    bind_here(doc, li, id, 0.0, (0.0, 0.0))?;
    let to = a.to.unwrap_or(doc.frames as f32 - 1.0).round().max(from + 2.0);
    if doc.frames < to as u32 + 1 { doc.frames = to as u32 + 1; }
    // الإيد تروح للشي قبل المسك وترجع لحركتها بعده
    let arm = p.arms[side].unwrap();
    // الشخصية المستديرة: الهدف بمكانه قبل المراية
    let goal = ctx.turned.get(hb).and_then(|m| m.invert()).map_or(c, |m| m.apply(c.0, c.1));
    if let (Some(u), Some(f)) = (doc.bone_index(arm.upper), arm.fore.and_then(|f| doc.bone_index(f))) {
        let t = (fps * 0.4).round().max(3.0);
        let s = (from - t).max(0.0); let last_f = from + t;
        let mut lives = vec![];
        let mut fr = s;
        while fr <= last_f {
            let mut l = crate::anim::evaluate_keys(doc, fr).locals;
            let g = smooth(1.0 - (fr - from).abs() / if fr < from { (from - s).max(1.0) } else { t });
            let w = crate::rig::world(doc, &l);
            // نقطة الكف بإحداثيات الساعد (زاوية الرسغ مثل ما هي)
            let pt = w[hb].apply(palm[side].unwrap().1 .0, palm[side].unwrap().1 .1);
            let e = w[f].invert().map_or((arm.tip, 0.0), |m| m.apply(pt.0, pt.1));
            let now = w[f].apply(e.0, e.1);
            let tgt = (now.0 + (goal.0 - now.0) * g, now.1 + (goal.1 - now.1) * g);
            two_bone(doc, &mut l, u, f, e, tgt, if tgt.0 > w[u].tx { 1.0 } else { -1.0 });
            let w = crate::rig::world(doc, &l);
            let end = w[f].apply(e.0, e.1);
            if fr == from { out.reach = (end.0 - goal.0).hypot(end.1 - goal.1) < (bx[2] - bx[0]).max(bx[3] - bx[1]).max(12.0); }
            let mut live = Live { bones: vec![(arm.upper, Channel::Rot, l[u].rot), (doc.bones[f].id, Channel::Rot, l[f].rot)], ..Default::default() };
            p.attach(doc, &l, &crate::presets::base_world(doc), &[arm.upper, doc.bones[f].id], &mut live);
            lives.push(live); fr += 1.0;
        }
        out.keys += lay(doc, lives, s, &Default::default(), None, false, false).1;
    }
    // الشي: بمكانه، بعدين بالكف، بعدين يوگع
    let ground = crate::cast::with(doc, who.as_deref(), |d| crate::presets::char_bounds(d, from)).ok().flatten().map_or(doc.height as f32 * 0.95, |b| b[3]) - (bx[3] - bx[1]) * 0.5;
    let mut lives = vec![];
    let ang = |m: &Affine| m.b.atan2(m.a);
    let snap = doc.clone();
    let at_palm = palm[side].unwrap().1;
    let at = |fr: f32| { let w = crate::render::frame_ctx(&snap, fr).world; (w[hb].apply(at_palm.0, at_palm.1), ang(&w[hb])) };
    let a0 = at(from).1;
    let mut fr = from; let (mut last, mut rot) = (c, 0.0);
    let mut vel = (0.0, 0.0);
    while fr <= to {
        let (g, an) = at(fr);
        // أول كم إطار: تنسحب للكف إذا الإيد ما وصلت بالضبط
        let k = smooth((fr - from) / (fps * 0.12).max(1.0));
        let q = (c.0 + (g.0 - c.0) * k, c.1 + (g.1 - c.1) * k);
        rot += wrap_angle(an - a0 - rot);
        if fr > from { vel = (vel.0 * 0.5 + (q.0 - last.0) * 0.5, vel.1 * 0.5 + (q.1 - last.1) * 0.5); }
        last = q;
        lives.push(Live { bones: vec![(id, Channel::X, q.0), (id, Channel::Y, q.1), (id, Channel::Rot, rot)], ..Default::default() });
        fr += 1.0;
    }
    if a.to.is_some() && (a.after == "drop" || a.after == "throw") {
        let grav = doc.height as f32 * 1.6 / (fps * fps);
        let dir = crate::cast::facing(doc, who.as_deref()).unwrap_or(1.0);
        let mut v = if a.after == "throw" { (vel.0 + dir * doc.width as f32 * 0.55 / fps, vel.1 - doc.height as f32 * 0.55 / fps) } else { (vel.0 * 0.6, vel.1.min(0.0) * 0.5) };
        let spin = v.0 * 0.012; let mut sp = spin;
        for _ in 0..(fps * 3.0) as usize {
            v.1 += grav; last.0 += v.0; last.1 += v.1; rot += sp;
            if last.1 > ground { last.1 = ground; v.1 = -v.1 * 0.38; v.0 *= 0.6; sp *= 0.5; if v.1.abs() < grav * 2.5 { v.1 = 0.0; v.0 *= 0.7; sp *= 0.6; } }
            lives.push(Live { bones: vec![(id, Channel::X, last.0), (id, Channel::Y, last.1), (id, Channel::Rot, rot)], ..Default::default() });
            if v.0.abs() < 0.2 && v.1 == 0.0 && last.1 == ground { break; }
        }
    }
    let _ = me;
    out.keys += lay(doc, lives, from, &Default::default(), None, false, false).1;
    Ok(out)
}

/// يربط الطبقة بعظمة بدون ما يتغير مكانها بهالإطار (زائد إزاحة).
/// يحمل الشي بالإيدين الثنتين (صندوق، كوب): يمشي ويا الصدر، والإيدين تلزمه من جانبيه لآخر المشهد.
fn carry(doc: &mut Document, li: usize, who: Option<&str>, p: &Puppet, from: f32, bx: Box4) -> Result<Held, String> {
    let mut arms = vec![];
    for x in p.arms.iter().flatten() {
        if let (Some(u), Some(f)) = (doc.bone_index(x.upper), x.fore.and_then(|f| doc.bone_index(f))) { arms.push((u, f, x.upper, x.tip)); }
    }
    if arms.len() < 2 { return Err("الحمل بالإيدين يحتاج ذراعين بعظمتين".into()); }
    let w = crate::render::frame_ctx(doc, from).world;
    arms.sort_by(|a, b| w[a.0].tx.partial_cmp(&w[b.0].tx).unwrap_or(std::cmp::Ordering::Equal));
    let (s0, s1) = ((w[arms[0].0].tx, w[arms[0].0].ty), (w[arms[1].0].tx, w[arms[1].0].ty));
    let reach = doc.bones[arms[0].0].length + arms[0].3;
    let mut dest = ((s0.0 + s1.0) * 0.5, (s0.1 + s1.1) * 0.5 + reach * 0.5);
    // شخصية بالجنب: الشي گدامها
    if s1.0 - s0.0 < reach * 0.25 { dest.0 += crate::cast::facing(doc, who).unwrap_or(1.0) * reach * 0.45; }
    let half = ((bx[2] - bx[0]) * 0.45).max(1.0);
    let chest = doc.bones[arms[0].0].parent.and_then(|x| doc.bone_index(x));
    let (parent, loc, rot) = match chest {
        Some(k) => {
            let q = w[k].invert().ok_or("عظمة الصدر مسطحة")?.apply(dest.0, dest.1);
            (Some(doc.bones[k].id), q, -(w[k].b.atan2(w[k].a)) * w[k].det().signum())
        }
        None => (None, dest, 0.0),
    };
    let id = doc.alloc();
    let name = doc.layers[li].name.clone();
    doc.bones.push(Bone { id, name: format!("مسكة {name}"), parent, x: loc.0, y: loc.1, rot, sx: 1.0, sy: 1.0, length: 20.0, color: 0xFFFFC93C, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None });
    let me = doc.bones.len() - 1;
    bind_here(doc, li, id, from, (dest.0 - (bx[0] + bx[2]) * 0.5, dest.1 - (bx[1] + bx[3]) * 0.5))?;
    let mut out = Held { hand: "both".into(), reach: true, bone: id, ..Default::default() };
    let base = crate::presets::base_world(doc);
    let mut lives = vec![];
    let mut fr = from;
    while fr <= doc.frames as f32 - 1.0 {
        let obj = crate::render::frame_ctx(doc, fr).world[me];
        let mut l = crate::anim::evaluate_keys(doc, fr).locals;
        let mut live = Live::default();
        for (i, &(u, f, upper, tip)) in arms.iter().enumerate() {
            let side = if i == 0 { -1.0 } else { 1.0 };
            let goal = obj.apply(side * half, 0.0);
            two_bone(doc, &mut l, u, f, (tip, 0.0), goal, -side);
            if fr == from {
                let e = crate::rig::world(doc, &l)[f].apply(tip, 0.0);
                if (e.0 - goal.0).hypot(e.1 - goal.1) > reach * 0.15 { out.reach = false; }
            }
            let fore = doc.bones[f].id;
            live.bones.push((upper, Channel::Rot, l[u].rot)); live.bones.push((fore, Channel::Rot, l[f].rot));
            p.attach(doc, &l, &base, &[upper, fore], &mut live);
        }
        lives.push(live); fr += 1.0;
    }
    out.keys = lay(doc, lives, from, &Default::default(), None, false, false).1;
    Ok(out)
}

fn bind_here(doc: &mut Document, li: usize, bone: Id, frame: f32, by: (f32, f32)) -> Result<(), String> {
    let busy = "هاي الطبقة مربوطة بعظام غيرها، فكها أول";
    if doc.layers[li].bone.is_some() || !doc.layers[li].parents.is_empty() { return Err(busy.into()); }
    let i = doc.bone_index(bone).unwrap();
    let rest = crate::rig::world(doc, &crate::rig::rest_locals(doc))[i];
    let inv = crate::render::frame_ctx(doc, frame).world[i].invert().ok_or("العظمة مسطحة")?;
    let l = &mut doc.layers[li];
    let shift = Affine::translate(by.0, by.1);
    let m = rest.mul(&inv).mul(&shift);
    for s in l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()) {
        if s.skin.is_some() { return Err(busy.into()); }
        for p in s.points.iter_mut() { let q = m.apply(p.x, p.y); p.x = q.0; p.y = q.1; }
        if let Some(j) = s.joints.as_mut() { j.map(|x, y| m.apply(x, y)); }
        s.width *= m.det().abs().sqrt();
    }
    if let Some(p) = l.pivot.as_mut() { let q = m.apply(p[0], p[1]); *p = [q.0, q.1]; }
    if let Some(img) = l.image.as_mut() {
        if img.mesh.is_some() { return Err("هاي الصورة إلها شبكة تشويه مربوطة، فكها أول".into()); }
        // الصورة مكانها بإحداثيات العظمة
        let t = inv.mul(&shift).mul(&Affine::trs(img.x, img.y, img.rot, img.sx, img.sy));
        (img.x, img.y, img.rot) = (t.tx, t.ty, t.b.atan2(t.a));
        img.sx = t.a.hypot(t.b); img.sy = t.det() / img.sx.max(1e-6);
    }
    l.bone = Some(bone);
    Ok(())
}

// ---------------------------------------------------------------- الترجمة كلمة كلمة
#[derive(Clone, Debug, Deserialize)]
pub struct Line { pub text: String, pub from: f32, pub to: f32, #[serde(default)] pub color: Option<u32> }

pub const SUBS: &str = "ترجمة";

/// طبقة ترجمة: كل كلمة تتلوّن بوقتها حسب طولها. ثابتة على الشاشة مهما تحركت الكاميرا.
pub fn subtitles(doc: &mut Document, lines: &[Line], size: f32, y: f32, hot: u32) -> Result<Id, String> {
    let (w, h) = (doc.width as f32, doc.height as f32);
    let size = if size > 0.0 { size } else { (w.min(h) * 0.075).max(14.0) };
    let mut cells: Vec<Cell> = vec![Cell { frame: 0, strokes: vec![] }];
    let mut any = false;
    for ln in lines {
        let words: Vec<&str> = ln.text.split_whitespace().collect();
        if words.is_empty() || ln.to <= ln.from { continue; }
        any = true;
        // وزن الكلمة من مدة نطقها
        let ws: Vec<f32> = words.iter().map(|x| crate::speech::mouths(x).iter().map(|m| m.1).sum::<f32>().max(0.12)).collect();
        let total: f32 = ws.iter().sum();
        let mut chunks: Vec<(usize, usize)> = vec![]; let mut a = 0; let mut len = 0;
        for (i, x) in words.iter().enumerate() { let c = x.chars().count() + 1; if i > a && (len + c > 26 || i - a >= 5) { chunks.push((a, i)); a = i; len = 0; } len += c; }
        chunks.push((a, words.len()));
        let mut t = ln.from;
        for (a, b) in chunks { for k in a..b {
            let fr = t.round().max(0.0) as u32;
            t += (ln.to - ln.from) * ws[k] / total;
            let base = ln.color.unwrap_or(0xFFFFFFFF);
            let mut runs: Vec<crate::text::Run> = vec![];
            for j in a..b { runs.push(crate::text::Run { text: format!("{}{}", words[j], if j + 1 < b { " " } else { "" }), size, color: if j == k { hot } else { base } }); }
            let glyphs = crate::text::layout(&runs, w * 0.04, 0.0, w * 0.92, crate::text::Align::Center, 1.1, None);
            let bot = glyphs.iter().flat_map(|g| g.0.iter()).flatten().map(|p| p.1).fold(f32::MIN, f32::max);
            let dy = h * y - bot;
            let mut strokes = vec![];
            for back in [true, false] { for (polys, col) in &glyphs { for poly in polys {
                let id = doc.next_id; doc.next_id += 1;
                let points = poly.iter().map(|p| Pt { x: p.0, y: p.1 + dy, p: 1.0 }).collect();
                strokes.push(if back { ink(id, 0xFF101018, size * 0.2, points) } else { ink(id, 0, 0.0, points) });
                let s = strokes.last_mut().unwrap();
                s.fill = Some(if back { 0xFF101018 } else { *col });
            } } }
            if cells.last().is_some_and(|c| c.frame == fr) { cells.pop(); }
            cells.push(Cell { frame: fr, strokes });
        } }
        let e = ln.to.round().max(0.0) as u32 + 1;
        cells.push(Cell { frame: e, strokes: vec![] });
    }
    if !any { return Err("اكتب الكلام أول".into()); }
    cells.sort_by_key(|c| c.frame);
    // سطر يبدي بنفس إطار نهاية الي قبله: الفارغ ينشال
    let mut clean: Vec<Cell> = vec![];
    for c in cells { match clean.last_mut() { Some(l) if l.frame == c.frame => if l.strokes.is_empty() { *l = c; }, _ => clean.push(c) } }
    if let Some(old) = doc.layers.iter().position(|l| l.name == SUBS && l.group.as_deref() == Some(SUBS)) { let id = doc.layers[old].id; doc.layers.remove(old); doc.fx.retain(|f| !matches!(f, crate::fx::Fx::Parallax { layer, .. } if *layer == id)); }
    let id = doc.alloc();
    let mut l = Layer::new_draw(id, SUBS);
    l.group = Some(SUBS.into());
    l.cells = clean;
    doc.layers.push(l);
    let fx = doc.alloc();
    doc.fx.push(crate::fx::Fx::Parallax { id: fx, layer: id, depth: 0.0 });
    Ok(id)
}

fn ink(id: Id, color: u32, width: f32, points: Vec<Pt>) -> Stroke {
    Stroke { id, color, width, brush: Brush::Ink, opacity: 1.0, points, fill: None, closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }
}

// ---------------------------------------------------------------- مخرج الحوار
#[derive(Clone, Debug, Deserialize)]
pub struct Say { pub who: Value, pub text: String, /** علو الصوت لكل إطار إذا مسجل */ #[serde(default)] pub amps: Option<Vec<f32>> }
#[derive(Clone, Debug, Deserialize)]
pub struct TalkArgs {
    pub lines: Vec<Say>,
    #[serde(default)] pub from: f32,
    /// cuts قطع مباشر، smooth حركة ناعمة، wide بدون كاميرا
    #[serde(default)] pub camera: String,
    #[serde(default)] pub subtitles: bool,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Talked { pub to: u32, pub spans: Vec<[u32; 2]>, pub silent: Vec<String> }

pub fn talk(doc: &mut Document, a: &TalkArgs) -> Result<Talked, String> {
    let lines: Vec<&Say> = a.lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    if lines.is_empty() { return Err("اكتب جملة وحدة عالأقل".into()); }
    let fps = doc.fps.max(1) as f32;
    let mut out = Talked::default();
    let names: BTreeSet<String> = lines.iter().filter_map(|l| whom(&Some(l.who.clone()))).collect();
    // المدد أول: الكاميرا تعرف وين تروح
    let mut t = a.from.max(0.0).round();
    for l in &lines {
        let args = crate::speech::SpeakArgs { text: l.text.clone(), start: t, end: None, amps: l.amps.clone(), bright: None, switch: None, bone: None, amount: None, blink: true, head: true, hands: true };
        let (s, n) = crate::speech::span(doc.fps, &args);
        out.spans.push([s, s + n]);
        t = (s + n) as f32 + (fps * 0.3).round();
    }
    out.to = out.spans.last().unwrap()[1] + (fps * 0.6) as u32;
    if doc.frames < out.to + 1 { doc.frames = out.to + 1; }
    let mut subs = vec![];
    const TINT: [u32; 2] = [0xFFFFFFFF, 0xFFBDE7FF];
    for (l, sp) in lines.iter().zip(&out.spans) {
        let who = whom(&Some(l.who.clone()));
        let args = crate::speech::SpeakArgs { text: l.text.clone(), start: sp[0] as f32, end: Some(sp[1] as f32), amps: l.amps.clone(), bright: None, switch: None, bone: None, amount: None, blink: true, head: true, hands: true };
        if crate::cast::on(doc, who.as_deref(), |d| crate::speech::speak(d, &args)).is_err() { let n = who.clone().unwrap_or_default(); if !out.silent.contains(&n) { out.silent.push(n); } }
        for other in names.iter().filter(|n| Some(*n) != who.as_ref()) { listen(doc, other, who.as_deref(), sp[0] as f32, sp[1] as f32); }
        let k = names.iter().position(|n| Some(n) == who.as_ref()).unwrap_or(0);
        subs.push(Line { text: l.text.clone(), from: sp[0] as f32, to: sp[1] as f32, color: Some(TINT[k % 2]) });
    }
    if a.camera != "wide" {
        let first = out.spans[0][0] as f32;
        let mut pts: Vec<(f32, [f32; 5])> = vec![];
        let ease = (fps * 0.45).round();
        let mut last: Option<String> = None;
        for (l, sp) in lines.iter().zip(&out.spans) {
            let who = whom(&Some(l.who.clone()));
            let Some(b) = face_box(doc, who.as_deref(), sp[0] as f32) else { continue };
            // لقطة وسط: الوجه والصدر، والثاني يبقى جزء منه أحياناً
            let f = frame_on(doc, b, 0.6);
            let z = f[2].min(2.6);
            let f2 = { let (w, h) = (doc.width as f32, doc.height as f32); let (rx, ry) = (w * 0.5 * (1.0 - 1.0 / z), h * 0.5 * (1.0 - 1.0 / z)); [((b[0] + b[2]) * 0.5 - w * 0.5).clamp(-rx, rx), ((b[1] + b[3]) * 0.5 - h * 0.5).clamp(-ry, ry)] };
            let v = [f2[0], f2[1], z, 0.0, 0.0];
            let s = sp[0] as f32;
            if last.is_some() && last != who { let p = pts.last().unwrap().1; if a.camera == "smooth" { pts.push(((s - ease).max(pts.last().unwrap().0 + 1.0), p)); pts.push((s.max(pts.last().unwrap().0 + 1.0), v)); } else { pts.push((s - 1.0, p)); pts.push((s, v)); } }
            else if last.is_none() { pts.push((s, v)); }
            // تقريب بطيء جداً ويا الكلام: اللقطة تبقى حية
            let z2 = z * 1.04; pts.push((sp[1] as f32, [v[0] * 1.02, v[1] * 1.02, z2, 0.0, 0.0]));
            last = who;
        }
        if !pts.is_empty() { cam_keys(doc, first, out.to as f32, &pts, if a.camera == "smooth" { Interp::Ease } else { Interp::Linear }); }
    }
    if a.subtitles { subtitles(doc, &subs, 0.0, 0.93, 0xFFFFD23F)?; }
    Ok(out)
}

/// المستمع: يميل راسه للمتكلم ويهز راسه بموافقة خفيفة.
fn listen(doc: &mut Document, who: &str, to: Option<&str>, from: f32, end: f32) {
    let (Some(a), Some(b)) = (body_box(doc, Some(who), from), body_box(doc, to, from)) else { return };
    let dir = ((b[0] + b[2]) - (a[0] + a[2])).signum();
    let Ok(Some(head)) = crate::cast::with(doc, Some(who), |d| Puppet::build(d, from, true).head) else { return };
    let Some(h) = doc.bone_index(head) else { return };
    let rest = crate::presets::base_world(doc);
    let fps = doc.fps.max(1) as f32;
    let sg = crate::rig::turn_sign(doc, &rest, h);
    let nods: Vec<f32> = { let n = ((end - from) / (fps * 1.6)).floor().max(1.0) as usize; (0..n).map(|i| from + (end - from) * (i as f32 + 0.6) / n as f32).collect() };
    let lives = ((from as i64)..=(end as i64)).map(|f| {
        let f = f as f32;
        let g = smooth((f - from) / (fps * 0.35)) * smooth((end - f) / (fps * 0.35));
        let nod: f32 = nods.iter().map(|n| { let u = (f - n) / (fps * 0.55); if (0.0..1.0).contains(&u) { (u * PI * 2.0).sin().max(0.0) * 0.09 + (u * PI).sin() * 0.03 } else { 0.0 } }).sum();
        let r = crate::anim::evaluate_keys(doc, f).locals[h].rot;
        Live { bones: vec![(head, Channel::Rot, r + (0.05 * g + nod) * dir * sg)], ..Default::default() }
    }).collect();
    lay(doc, lives, from, &Default::default(), None, false, false);
}

// ---------------------------------------------------------------- الجمهور
#[derive(Clone, Debug, Deserialize)]
pub struct CrowdArgs {
    #[serde(default)] pub who: Option<Value>,
    pub count: usize,
    /// المنطقة [x0, y0, x1, y1]: y هو خط الأقدام (البعيد فوگ والقريب جوه)
    #[serde(default)] pub area: Option<Box4>,
    /// ورا الشخصيات أو گدامها
    #[serde(default)] pub front: bool,
    /// رقصة أو idle أو فارغ (نفس حركتها بتأخير)
    #[serde(default)] pub act: String,
    #[serde(default)] pub recolor: Option<bool>,
}

fn rnd(i: usize, k: u32) -> f32 { let mut x = (i as u32).wrapping_mul(0x9E3779B9) ^ k.wrapping_mul(0x85EBCA6B); x ^= x >> 15; x = x.wrapping_mul(0x2C1B3C6D); x ^= x >> 12; x = x.wrapping_mul(0x297A2D39); x ^= x >> 15; (x & 0xFFFFFF) as f32 / 16777216.0 }

/// يلف لون الملابس ويخلي البشرة والأسود والأبيض والرمادي مثل ما هم.
pub fn recolor(c: u32, turn: f32, dark: f32) -> u32 {
    let (r, g, b) = ((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let s = if mx > 0.0 { d / mx } else { 0.0 };
    if d < 0.06 || s < 0.18 { return c; }
    let hue = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } * 60.0;
    if (8.0..=42.0).contains(&hue) && s < 0.78 && mx > 0.2 { return c; }
    let h = (hue + turn * 360.0).rem_euclid(360.0) / 60.0;
    let v = (mx * dark).min(1.0); let cc = v * s; let x = cc * (1.0 - (h.rem_euclid(2.0) - 1.0).abs()); let m = v - cc;
    let (r, g, b) = match h as u32 { 0 => (cc, x, 0.0), 1 => (x, cc, 0.0), 2 => (0.0, cc, x), 3 => (0.0, x, cc), 4 => (x, 0.0, cc), _ => (cc, 0.0, x) };
    let q = |t: f32| ((t + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    c & 0xFF000000 | q(r) << 16 | q(g) << 8 | q(b)
}

type Assets = std::collections::HashMap<Id, Vec<u8>>;
/// نسخ من شخصية: البعيد أصغر وأعلى وورا، كل وحد بلون ملابس وتوقيت مختلف.
pub fn crowd(doc: &Document, assets: &Assets, a: &CrowdArgs) -> Result<(Document, Assets, usize), String> {
    let who = whom(&a.who);
    let bones = match crate::cast::bones_of(doc, who.as_deref())? { Some(b) => b, None => crate::cast::actors(doc).first().map(|x| x.bones.clone()).unwrap_or_else(|| doc.bones.iter().map(|b| b.id).collect()) };
    if bones.is_empty() { return Err("المشهد ما بيه شخصية بعظام حتى ينسخها".into()); }
    let mut one = doc.clone();
    one.layers.retain(|l| crate::intel::layer_influence(l).0.iter().any(|b| bones.contains(b)));
    if one.layers.is_empty() { return Err("هالشخصية ما بيها رسم".into()); }
    // خيارات التبديل الي ما تظهر ولا إطار (أيادي وأفواه مخفية) ما تنعاد ويا كل نسخة
    {
        let step = (doc.frames / 40).max(1);
        let mut seen = vec![false; doc.layers.len()];
        for f in (0..doc.frames.max(1)).step_by(step as usize) { let p = crate::anim::evaluate(doc, f as f32); for (i, s) in seen.iter_mut().enumerate() { *s |= doc.layers[i].visible && p.layer_opacity[i] > 0.0; } }
        let mut on: BTreeSet<Id> = doc.layers.iter().zip(&seen).filter(|x| *x.1).map(|x| x.0.id).collect();
        for l in &doc.layers { if on.contains(&l.id) || seen[doc.layer_index(l.id).unwrap()] { on.extend(l.clip); on.extend(l.clip_add.iter().chain(&l.clip_sub).copied()); } }
        one.layers.retain(|l| on.contains(&l.id));
    }
    let keep: BTreeSet<Id> = one.layers.iter().map(|l| l.id).collect();
    let gone: Vec<Id> = doc.layers.iter().map(|l| l.id).filter(|l| !keep.contains(l)).collect();
    one.tracks.retain(|t| !matches!(t.target, Target::Layer(id) if gone.contains(&id)) && t.target != Target::Camera);
    crate::compose::prune(&mut one);
    let (w, h) = (doc.width as f32, doc.height as f32);
    let cb = crate::presets::char_bounds(&one, 0.0).ok_or("هالشخصية ما بيها رسم")?;
    let tall = (cb[3] - cb[1]).max(1.0);
    let area = a.area.unwrap_or([w * 0.04, (cb[3] - tall * 0.42).max(h * 0.3), w * 0.96, cb[3] - tall * 0.12]);
    let n = a.count.clamp(1, 60);
    // المشاريع الثقيلة: عدد النقاط الكلي بحد حتى الهاتف الضعيف يبقى سلس
    let pts: usize = one.layers.iter().map(|l| l.cells.iter().map(|c| c.strokes.iter().map(|s| s.points.len()).sum::<usize>()).max().unwrap_or(0)).sum::<usize>().max(1);
    let n = n.min((160_000 / pts).max(3));
    let mut spots: Vec<(f32, f32, usize)> = (0..n).map(|i| {
        // توزيع منتظم بهزة: ما يصيرون كومة ولا صفوف
        let u = ((i as f32 + 0.5) * 0.618034).fract(); let v = (i as f32 + 0.5) / n as f32;
        (area[0] + (area[2] - area[0]) * (u + (rnd(i, 1) - 0.5) * 0.06).clamp(0.0, 1.0), area[1] + (area[3] - area[1]) * v, i)
    }).collect();
    spots.sort_by(|a, b| a.1.total_cmp(&b.1));
    // كاميرا بعلو العين: كل الروس تقريباً بنفس الخط
    let horizon = (cb[3] - tall * 0.93).min(area[1] - tall * 0.15);
    let mut out = doc.clone(); let mut files = assets.clone();
    let base: BTreeSet<Id> = doc.layers.iter().map(|l| l.id).collect();
    let secs = doc.frames as f32 / doc.fps.max(1) as f32;
    for (x, y, i) in spots {
        let mut c = one.clone();
        if a.recolor.unwrap_or(true) {
            let turn = rnd(i, 3); let dark = 0.75 + 0.35 * rnd(i, 4);
            for s in c.layers.iter_mut().flat_map(|l| l.cells.iter_mut()).flat_map(|c| c.strokes.iter_mut()) { let v: Vec<u32> = s.paint().iter().map(|c| recolor(*c, turn, dark)).collect(); s.set_paint(&v); }
        }
        if a.act == "idle" { c.tracks.retain(|t| !matches!(t.target, Target::Bone(_))); let _ = crate::presets::apply(&mut c, &crate::presets::Args { name: "idle".into(), from: 0.0, to: doc.frames as f32 - 1.0, cycle: doc.fps as f32 * (2.0 + 1.5 * rnd(i, 5)), ..Default::default() }); }
        else if !a.act.is_empty() { crate::acting::dance(&mut c, None, &crate::acting::DanceArgs { style: a.act.clone(), from: 0.0, to: doc.frames as f32 - 1.0, beats: vec![], bpm: Some(112.0), strength: Some(0.7 + 0.5 * rnd(i, 6)), phase: (rnd(i, 5) * 4.0).floor() * 2.0 })?; }
        else { let sh = (rnd(i, 5) * doc.fps as f32 * 0.8).round(); for t in c.tracks.iter_mut() { for k in t.keys.iter_mut() { if k.frame > 0.0 { k.frame += sh; } } } }
        let scale = ((y - horizon) / (cb[3] - horizon)).clamp(0.12, 2.0) * (0.92 + 0.16 * rnd(i, 7));
        let r = crate::compose::Recipe { title: doc.name.clone(), secs, scale, dir: if rnd(i, 8) < 0.5 { -1.0 } else { 1.0 }, anchor: [(cb[0] + cb[2]) * 0.5, cb[3]], place: [x, y], ..Default::default() };
        let (d, f) = crate::compose::compose_docs(&out, &files, c, assets, &r)?;
        out = d; files = f; out.frames = doc.frames;
    }
    // الجمهور كله ورا الشخصيات الأصلية (أو گدامها)
    if !a.front {
        let first = out.layers.iter().position(|l| base.contains(&l.id) && !crate::intel::layer_influence(l).0.is_empty()).unwrap_or(0);
        let (mut old, new): (Vec<Layer>, Vec<Layer>) = out.layers.into_iter().partition(|l| base.contains(&l.id));
        let tail = old.split_off(first.min(old.len()));
        old.extend(new); old.extend(tail);
        out.layers = old;
    }
    for (k, v) in assets { files.entry(*k).or_insert_with(|| v.clone()); }
    Ok((out, files, n))
}
