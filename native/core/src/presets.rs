//! حركات جاهزة تُولَّد بالعظام (مشي، ركض، قفز، تلويح...). كل حركة تكتب مفاتيح حقيقية على عظام الشخصية
//! حسب دور كل عظمة (رجل، ذراع، ذيل، جناح...) فتبقى قابلة للتعديل والتراجع مثل أي مفتاح يدوي.
use crate::model::*;
use serde::Serialize;
use std::f32::consts::PI;

pub const PRESETS: &[(&str, &str)] = &[
    ("walk", "مشي للأمام"),
    ("run", "ركض"),
    ("walk_in_place", "مشي بمكانه"),
    ("jump", "قفز"),
    ("wave", "تلويح"),
    ("idle", "وقوف وتنفّس"),
    ("nod", "هز الرأس"),
    ("tail_wag", "هز الذيل"),
    ("flap", "رفرفة الأجنحة"),
    ("bounce", "نطّ كرتوني (مط وضغط)"),
];

#[derive(Clone, Debug)]
pub struct Args {
    pub name: String,
    pub from: f32,
    pub to: f32,
    /// طول الدورة بالإطارات (خطوتين للمشي). صفر = تلقائي حسب السرعة.
    pub cycle: f32,
    /// المسافة الكلية بالبكسل للمشي/الركض. سالب = تلقائي.
    pub distance: f32,
    /// اتجاه الحركة: 1 يمين، -1 يسار، 0 = حسب اتجاه وجه الشخصية.
    pub direction: f32,
    /// يعبر اللوحة من بدايتها لنهايتها.
    pub across: bool,
    /// شدة الحركة (1 = طبيعي).
    pub strength: f32,
}

#[derive(Serialize, Debug, Default)]
pub struct Report {
    pub preset: String,
    pub bones: usize,
    pub keys: usize,
    pub from: f32,
    pub to: f32,
    pub direction: f32,
    pub distance: f32,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role { Root, Body, Chest, Neck, Head, ThighL, ThighR, ShinL, ShinR, FThighL, FThighR, FShinL, FShinR, BThighL, BThighR, BShinL, BShinR, ArmL, ArmR, ForeL, ForeR, Tail(usize), WingL(usize), WingR(usize), Ear, Hair, Other }

fn role_of(part: &str, idx_in_part: usize) -> Role {
    let p = part.to_lowercase();
    let side_l = p.ends_with("_l");
    let side_r = p.ends_with("_r");
    let base = p.trim_end_matches("_l").trim_end_matches("_r");
    let lr = |l: Role, r: Role, def: Role| if side_l { l } else if side_r { r } else { def };
    match base {
        "root" => Role::Root,
        "pelvis" | "hip" | "hips" | "torso" | "spine" | "body" => Role::Body,
        "chest" => Role::Chest,
        "neck" => Role::Neck,
        "head" => Role::Head,
        "leg_upper" | "leg" | "thigh" => lr(Role::ThighL, Role::ThighR, Role::Other),
        "leg_lower" | "shin" | "calf" | "foot" => lr(Role::ShinL, Role::ShinR, Role::Other),
        "leg_front" => lr(Role::FThighL, Role::FThighR, Role::Other),
        "leg_front_lower" | "paw_front" => lr(Role::FShinL, Role::FShinR, Role::Other),
        "leg_back" => lr(Role::BThighL, Role::BThighR, Role::Other),
        "leg_back_lower" | "paw_back" => lr(Role::BShinL, Role::BShinR, Role::Other),
        "arm_upper" | "arm" | "upperarm" => lr(Role::ArmL, Role::ArmR, Role::Other),
        "arm_lower" | "forearm" | "hand" => lr(Role::ForeL, Role::ForeR, Role::Other),
        "tail" => Role::Tail(idx_in_part),
        "wing" => lr(Role::WingL(idx_in_part), Role::WingR(idx_in_part), Role::Other),
        "ear" | "ears" => Role::Ear,
        "hair" => Role::Hair,
        _ => Role::Other,
    }
}

/// أدوار العظام: من وسم الجزء (البناء التلقائي) وإلا من اسم العظمة.
fn roles(doc: &Document) -> Vec<Role> {
    let mut count: std::collections::HashMap<String, usize> = Default::default();
    doc.bones.iter().map(|b| {
        let part = b.part.clone().or_else(|| crate::character::part_from_name(&b.name).map(|x| x.0)).or_else(|| {
            if b.parent.is_none() { Some("root".into()) } else { None }
        });
        match part {
            Some(p) => {
                let n = count.entry(p.clone()).or_insert(0);
                let r = role_of(&p, *n);
                *n += 1;
                r
            }
            None => Role::Other,
        }
    }).collect()
}

pub fn list() -> Vec<(&'static str, &'static str)> { PRESETS.to_vec() }

pub fn apply(doc: &mut Document, a: &Args) -> Result<Report, String> {
    if !PRESETS.iter().any(|p| p.0 == a.name) {
        return Err(format!("حركة غير معروفة: {}", a.name));
    }
    if doc.bones.is_empty() {
        return Err("الشخصية ما بيها عظام: ابنِ الهيكل أولاً (بناء تلقائي)".into());
    }
    let from = a.from.max(0.0).round();
    let to = a.to.min(doc.frames as f32 - 1.0).round();
    if to <= from {
        return Err("مدى الإطارات غير صالح".into());
    }
    let rs = roles(doc);
    let fps = doc.fps.max(1) as f32;
    let st = if a.strength > 0.0 { a.strength } else { 1.0 };
    let mut rep = Report { preset: a.name.clone(), from, to, ..Default::default() };

    // اتجاه الوجه: الرأس قدام الجذر؟
    let rest = crate::rig::world(doc, &crate::rig::rest_locals(doc));
    let find = |r: Role| rs.iter().position(|x| *x == r);
    let root_i = find(Role::Root).or_else(|| doc.bones.iter().position(|b| b.parent.is_none())).unwrap();
    let dir = if a.direction != 0.0 { a.direction.signum() } else {
        match find(Role::Head) {
            Some(h) if (rest[h].tx - rest[root_i].tx).abs() > 8.0 => (rest[h].tx - rest[root_i].tx).signum(),
            _ => 1.0,
        }
    };
    rep.direction = dir;
    let quad = rs.iter().any(|r| matches!(r, Role::FThighL | Role::FThighR | Role::BThighL | Role::BThighR));
    let has_legs = quad || rs.iter().any(|r| matches!(r, Role::ThighL | Role::ThighR));
    let run = a.name == "run";
    let cycle = if a.cycle > 0.0 { a.cycle } else {
        match a.name.as_str() { "run" => fps * 0.6, "walk" | "walk_in_place" => fps * 1.0, "jump" => fps * 1.2, "wave" => fps * 0.8,
            "idle" => fps * 3.0, "nod" => fps * 1.0, "tail_wag" => fps * 0.5, "flap" => fps * 0.4, _ => fps * 0.8 }
    };
    if matches!(a.name.as_str(), "walk" | "run" | "walk_in_place") && !has_legs {
        rep.warnings.push("ما لقيت عظام رجلين: الشخصية راح تنزلق وتنطّ بدون خطوات".into());
    }

    // طول الخطوة من طول الرجل
    let leg_len: f32 = doc.bones.iter().zip(&rs).filter(|(_, r)| matches!(r, Role::ThighL | Role::ThighR | Role::FThighL | Role::BThighL | Role::ShinL | Role::FShinL | Role::BShinL))
        .map(|(b, _)| b.length).sum::<f32>().max(40.0);
    let cycles = (to - from) / cycle;
    let mut distance = if a.distance >= 0.0 { a.distance } else { leg_len * if run { 2.2 } else { 1.1 } * cycles };
    let root = &doc.bones[root_i];
    let (mut x0, y0) = (root.x, root.y);
    if a.across && matches!(a.name.as_str(), "walk" | "run") && root.parent.is_none() {
        // من حافة اللوحة للحافة الثانية (مع هامش بعرض الشخصية)
        let span: f32 = rest.iter().map(|m| (m.tx - rest[root_i].tx).abs()).fold(0.0, f32::max) + 40.0;
        let w = doc.width as f32;
        let (sx, ex) = if dir > 0.0 { (span, w - span) } else { (w - span, span) };
        x0 = x0 + (sx - rest[root_i].tx);
        distance = (ex - sx).abs();
    }
    rep.distance = if matches!(a.name.as_str(), "walk" | "run") { distance } else { 0.0 };

    // نحذف مفاتيح العظام المتأثرة داخل المدى حتى ما تتعارض
    let affected: Vec<usize> = (0..doc.bones.len()).filter(|&i| rs[i] != Role::Other || i == root_i).collect();
    for t in doc.tracks.iter_mut() {
        if let Target::Bone(id) = t.target {
            if let Some(i) = doc.bones.iter().position(|b| b.id == id) {
                if affected.contains(&i) { t.keys.retain(|k| k.frame < from - 0.5 || k.frame > to + 0.5); }
            }
        }
    }
    doc.tracks.retain(|t| !t.keys.is_empty());

    let step = (cycle / 8.0).max(1.0).round();
    let mut frames: Vec<f32> = vec![];
    let mut f = from;
    while f < to { frames.push(f); f += step; }
    frames.push(to);

    let mut keys = 0usize;
    let mut touched = std::collections::BTreeSet::new();
    let mut put = |doc: &mut Document, bi: usize, ch: Channel, frame: f32, v: f32| {
        let id = doc.bones[bi].id;
        let t = match doc.tracks.iter_mut().position(|t| t.target == Target::Bone(id) && t.channel == ch) {
            Some(i) => &mut doc.tracks[i],
            None => { doc.tracks.push(Track { target: Target::Bone(id), channel: ch, keys: vec![] }); doc.tracks.last_mut().unwrap() }
        };
        t.keys.retain(|k| (k.frame - frame).abs() > 1e-3);
        t.keys.push(Key { frame, value: v, interp: Interp::Linear });
        t.keys.sort_by(|a, b| a.frame.partial_cmp(&b.frame).unwrap());
        keys += 1;
        touched.insert(bi);
    };

    let name = a.name.as_str();
    for &fr in &frames {
        let t = (fr - from) / cycle;
        let p = 2.0 * PI * t;
        let u = if to > from { (fr - from) / (to - from) } else { 0.0 };
        for (i, r) in rs.iter().enumerate() {
            let b = doc.bones[i].clone();
            let rot = |d: f32| b.rot + d;
            match name {
                "walk" | "run" | "walk_in_place" => {
                    let (aa, kk, bob) = if run { (0.75 * st, 1.1 * st, leg_len * 0.10) } else { (0.42 * st, 0.6 * st, leg_len * 0.045) };
                    // دورة الرجل: الفخذ يتأرجح، والركبة تنثني بمرحلة الرفع
                    let thigh = |ph: f32| -dir * aa * (p + ph).sin();
                    let knee = |ph: f32| dir * kk * ((p + ph + PI * 0.5).sin().max(0.0));
                    match r {
                        Role::Root if i == root_i => {
                            let x = if name == "walk_in_place" { x0 } else { x0 + dir * distance * u };
                            put(doc, i, Channel::X, fr, x);
                            put(doc, i, Channel::Y, fr, y0 - bob * (2.0 * p).cos().mul_add(-0.5, 0.5));
                        }
                        Role::ThighL => put(doc, i, Channel::Rot, fr, rot(thigh(0.0))),
                        Role::ThighR => put(doc, i, Channel::Rot, fr, rot(thigh(PI))),
                        Role::ShinL => put(doc, i, Channel::Rot, fr, rot(knee(0.0))),
                        Role::ShinR => put(doc, i, Channel::Rot, fr, rot(knee(PI))),
                        // رباعي: الأقطار تتحرك سوا
                        Role::FThighL | Role::BThighR => put(doc, i, Channel::Rot, fr, rot(thigh(0.0))),
                        Role::FThighR | Role::BThighL => put(doc, i, Channel::Rot, fr, rot(thigh(PI))),
                        Role::FShinL | Role::BShinR => put(doc, i, Channel::Rot, fr, rot(knee(0.0))),
                        Role::FShinR | Role::BShinL => put(doc, i, Channel::Rot, fr, rot(knee(PI))),
                        // الذراعين عكس الرجلين
                        Role::ArmL => put(doc, i, Channel::Rot, fr, rot(-thigh(PI) * 0.8)),
                        Role::ArmR => put(doc, i, Channel::Rot, fr, rot(-thigh(0.0) * 0.8)),
                        Role::ForeL | Role::ForeR => put(doc, i, Channel::Rot, fr, rot(-dir * 0.25 * st * (1.0 + (p).sin() * 0.3))),
                        Role::Head => put(doc, i, Channel::Rot, fr, rot(0.04 * st * (2.0 * p).sin())),
                        Role::Chest => put(doc, i, Channel::Rot, fr, rot(dir * if run { 0.12 } else { 0.03 } + 0.02 * (2.0 * p).sin())),
                        Role::Tail(k) => put(doc, i, Channel::Rot, fr, rot(0.25 * st * (p * 2.0 - *k as f32 * 0.7).sin())),
                        Role::Ear | Role::Hair => put(doc, i, Channel::Rot, fr, rot(0.06 * (2.0 * p - 0.8).sin())),
                        Role::WingL(_) | Role::WingR(_) => put(doc, i, Channel::Rot, fr, rot(0.08 * (2.0 * p).sin())),
                        _ => {}
                    }
                }
                "jump" => {
                    // تحضير (انضغاط) ← قفزة ← هبوط
                    let ph = t.fract();
                    let h = leg_len * 1.4 * st;
                    let (dy, crouch) = if ph < 0.25 { (0.0, (ph / 0.25 * PI).sin()) } else if ph < 0.8 { let q = (ph - 0.25) / 0.55; (-h * (q * PI).sin(), 0.0) } else { (0.0, ((ph - 0.8) / 0.2 * PI).sin() * 0.7) };
                    match r {
                        Role::Root if i == root_i => {
                            put(doc, i, Channel::Y, fr, y0 + dy + crouch * leg_len * 0.15);
                            put(doc, i, Channel::Sy, fr, b.sy * (1.0 - 0.12 * crouch + if dy < -1.0 { 0.06 } else { 0.0 }));
                            put(doc, i, Channel::Sx, fr, b.sx * (1.0 + 0.10 * crouch));
                        }
                        Role::ThighL | Role::ThighR | Role::FThighL | Role::FThighR | Role::BThighL | Role::BThighR => put(doc, i, Channel::Rot, fr, rot(-dir * 0.5 * crouch)),
                        Role::ShinL | Role::ShinR | Role::FShinL | Role::FShinR | Role::BShinL | Role::BShinR => put(doc, i, Channel::Rot, fr, rot(dir * 0.9 * crouch)),
                        Role::ArmL | Role::ArmR => put(doc, i, Channel::Rot, fr, rot(if dy < -1.0 { -dir * 1.4 } else { dir * 0.4 * crouch })),
                        Role::Tail(k) => put(doc, i, Channel::Rot, fr, rot(0.3 * (dy / h.max(1.0)) * (1.0 + *k as f32 * 0.3))),
                        Role::Ear | Role::Hair => put(doc, i, Channel::Rot, fr, rot(-0.2 * (dy / h.max(1.0)))),
                        _ => {}
                    }
                }
                "wave" => {
                    match r {
                        Role::ArmR => put(doc, i, Channel::Rot, fr, rot(-dir * 2.2 * st.min(1.2))),
                        Role::ForeR => put(doc, i, Channel::Rot, fr, rot(-dir * (0.6 + 0.45 * st * p.sin()))),
                        Role::Head => put(doc, i, Channel::Rot, fr, rot(0.06 * p.sin())),
                        Role::WingR(0) => put(doc, i, Channel::Rot, fr, rot(-0.9 + 0.4 * p.sin())),
                        Role::FThighR => put(doc, i, Channel::Rot, fr, rot(-dir * (0.9 + 0.3 * p.sin()))),
                        Role::Tail(k) => put(doc, i, Channel::Rot, fr, rot(0.2 * (p - *k as f32 * 0.6).sin())),
                        _ => {}
                    }
                }
                "idle" => match r {
                    Role::Chest | Role::Body => { put(doc, i, Channel::Sy, fr, b.sy * (1.0 + 0.025 * st * p.sin())); }
                    Role::Head => put(doc, i, Channel::Rot, fr, rot(0.03 * st * (p + 0.6).sin())),
                    Role::ArmL | Role::ArmR => put(doc, i, Channel::Rot, fr, rot(0.04 * st * p.sin())),
                    Role::Tail(k) => put(doc, i, Channel::Rot, fr, rot(0.1 * st * (p - *k as f32 * 0.5).sin())),
                    Role::Ear | Role::Hair => put(doc, i, Channel::Rot, fr, rot(0.05 * (p - 0.7).sin())),
                    _ => {}
                },
                "nod" => if *r == Role::Head { put(doc, i, Channel::Rot, fr, rot(dir * 0.25 * st * p.sin().max(0.0))) } else if *r == Role::Neck { put(doc, i, Channel::Rot, fr, rot(dir * 0.08 * st * p.sin().max(0.0))) },
                "tail_wag" => if let Role::Tail(k) = r { put(doc, i, Channel::Rot, fr, rot(0.45 * st * (p - *k as f32 * 0.8).sin())) },
                "flap" => match r {
                    Role::WingL(k) | Role::WingR(k) => put(doc, i, Channel::Rot, fr, rot((if *k == 0 { 0.9 } else { 0.5 }) * st * (p - *k as f32 * 0.5).sin())),
                    Role::Root if i == root_i => put(doc, i, Channel::Y, fr, y0 - leg_len * 0.2 * st * (p + PI * 0.5).sin().max(0.0)),
                    _ => {}
                },
                "bounce" => if *r == Role::Root && i == root_i {
                    let s = (p).sin();
                    put(doc, i, Channel::Y, fr, y0 - leg_len * 0.8 * st * s.max(0.0));
                    let squash = if s < -0.6 { 0.18 } else { -0.08 * s.max(0.0) };
                    put(doc, i, Channel::Sy, fr, b.sy * (1.0 - squash * st));
                    put(doc, i, Channel::Sx, fr, b.sx * (1.0 + squash * st));
                },
                _ => {}
            }
        }
    }
    rep.bones = touched.len();
    rep.keys = keys;
    if rep.keys == 0 {
        return Err("ما لقيت عظام مناسبة لهاي الحركة بهذي الشخصية".into());
    }
    Ok(rep)
}
