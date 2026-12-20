//! توليد وحدات التحكم الدائرية حسب أجزاء الشخصية الموجودة فعلاً (لا أيدي لشخصية بلا أيدي).
use crate::model::*;

fn bones_with(doc: &Document, pred: impl Fn(&str) -> bool) -> Vec<Id> {
    doc.bones.iter().filter(|b| b.part.as_deref().map_or(false, |p| pred(p))).map(|b| b.id).collect()
}

fn base(p: &str) -> &str {
    p.trim_end_matches("_l").trim_end_matches("_r")
}

fn bind(target: Id, channel: Channel, axis: Axis, scale: f32) -> CtlBinding {
    CtlBinding { target: Target::Bone(target), channel, axis, scale, offset: 0.0 }
}

fn push(doc: &mut Document, name: &str, kind: &str, bindings: Vec<CtlBinding>, slot: &mut usize) {
    if bindings.is_empty() || doc.controllers.iter().any(|c| c.kind == kind && c.name == name) {
        return;
    }
    let id = doc.alloc();
    // ترتيب الدوائر بأعمدة على يسار مساحة العمل (يمينها شريط الأدوات)
    let col = (*slot / 6) as f32;
    let row = (*slot % 6) as f32;
    *slot += 1;
    doc.controllers.push(Controller {
        id, name: name.into(), kind: kind.into(), value: [0.0, 0.0], ui: [0.1 + col * 0.19, 0.17 + row * 0.14, 30.0],
        visible: true, locked: false, bindings, actions: vec![],
    });
}

/// يولّد العصي المناسبة. يرجع عدد العصي الجديدة.
pub fn generate(doc: &mut Document) -> usize {
    let before = doc.controllers.len();
    let mut slot = before;
    let first = |v: Vec<Id>| v.first().copied();
    // الرأس
    if let Some(h) = first(bones_with(doc, |p| p == "head")) {
        let mut b = vec![bind(h, Channel::Rot, Axis::X, 0.45), bind(h, Channel::Sy, Axis::Y, -0.08)];
        if let Some(n) = first(bones_with(doc, |p| p == "neck")) {
            b.push(bind(n, Channel::Rot, Axis::X, 0.15));
        }
        push(doc, "الرأس", "head", b, &mut slot);
    }
    // الجسم
    if let Some(r) = doc.bones.iter().find(|b| b.parent.is_none()).map(|b| b.id) {
        let mut b = vec![bind(r, Channel::Rot, Axis::X, 0.25), bind(r, Channel::Y, Axis::Y, 24.0)];
        if let Some(c) = first(bones_with(doc, |p| p == "chest")) {
            b.push(bind(c, Channel::Rot, Axis::X, 0.15));
        }
        push(doc, "الجسم", "body", b, &mut slot);
    }
    // العيون: إزاحة
    let eyes = bones_with(doc, |p| base(p) == "eye");
    if !eyes.is_empty() {
        let b = eyes.iter().flat_map(|e| [bind(*e, Channel::X, Axis::X, 6.0), bind(*e, Channel::Y, Axis::Y, 6.0)]).collect();
        push(doc, "العيون", "eye", b, &mut slot);
    }
    if let Some(m) = first(bones_with(doc, |p| p == "mouth" || p == "jaw" || p == "beak")) {
        push(doc, "الفم", "mouth", vec![bind(m, Channel::Sy, Axis::Y, 0.8), bind(m, Channel::Sx, Axis::X, 0.4)], &mut slot);
    }
    let brows = bones_with(doc, |p| base(p) == "eyebrow");
    if !brows.is_empty() {
        let b = brows.iter().flat_map(|e| [bind(*e, Channel::Y, Axis::Y, 8.0), bind(*e, Channel::Rot, Axis::X, 0.3)]).collect();
        push(doc, "الحواجب", "eyebrow", b, &mut slot);
    }
    // الأطراف: X يلف العظمة العليا، Y يثني السفلى
    let limbs: [(&str, &str, &str, &str); 8] = [
        ("arm_upper_l", "arm_lower_l", "الذراع اليسرى", "arm_l"), ("arm_upper_r", "arm_lower_r", "الذراع اليمنى", "arm_r"),
        ("leg_upper_l", "leg_lower_l", "الرجل اليسرى", "leg_l"), ("leg_upper_r", "leg_lower_r", "الرجل اليمنى", "leg_r"),
        ("leg_front_l", "leg_front_lower_l", "الرجل الأمامية اليسرى", "leg_l"), ("leg_front_r", "leg_front_lower_r", "الرجل الأمامية اليمنى", "leg_r"),
        ("leg_back_l", "leg_back_lower_l", "الرجل الخلفية اليسرى", "leg_l"), ("leg_back_r", "leg_back_lower_r", "الرجل الخلفية اليمنى", "leg_r"),
    ];
    for (up, low, name, kind) in limbs {
        let alt_up = up.replace("_upper", "");
        let Some(u) = first(bones_with(doc, |p| p == up || p == alt_up)) else { continue };
        let mut b = vec![bind(u, Channel::Rot, Axis::X, 0.9)];
        if let Some(l) = first(bones_with(doc, |p| p == low)) {
            b.push(bind(l, Channel::Rot, Axis::Y, 1.0));
        } else {
            b.push(bind(u, Channel::Sx, Axis::Y, -0.25));
        }
        let side = &up[up.len() - 1..];
        let hand = if up.starts_with("arm") { format!("hand_{side}") } else if up.starts_with("leg_front") { format!("paw_front_{side}") } else if up.starts_with("leg_back") { format!("paw_back_{side}") } else { format!("foot_{side}") };
        if let Some(h) = first(bones_with(doc, |p| p == hand)) {
            b.push(bind(h, Channel::Rot, Axis::Y, 0.5));
        }
        push(doc, name, kind, b, &mut slot);
    }
    // الذيل: كل عظمة تلتف أكثر (تموّج)
    let tail = bones_with(doc, |p| p == "tail");
    if !tail.is_empty() {
        let mut b = vec![];
        for (i, t) in tail.iter().enumerate() {
            b.push(bind(*t, Channel::Rot, Axis::X, 0.3 + 0.1 * i as f32));
        }
        b.push(bind(tail[0], Channel::Rot, Axis::Y, -0.5));
        push(doc, "الذيل", "tail", b, &mut slot);
    }
    for (side, name) in [("wing_l", "الجناح الأيسر"), ("wing_r", "الجناح الأيمن")] {
        let w = bones_with(doc, |p| p == side);
        if let Some(w1) = w.first() {
            let mut b = vec![bind(*w1, Channel::Rot, Axis::Y, 0.8)];
            if let Some(w2) = w.get(1) {
                b.push(bind(*w2, Channel::Rot, Axis::X, 0.6));
            }
            push(doc, name, "wing", b, &mut slot);
        }
    }
    let ears = bones_with(doc, |p| base(p) == "ear");
    if !ears.is_empty() {
        let b = ears.iter().map(|e| bind(*e, Channel::Rot, Axis::X, 0.5)).collect();
        push(doc, "الأذنين", "custom", b, &mut slot);
    }
    if let Some(h) = first(bones_with(doc, |p| p == "hair")) {
        push(doc, "الشعر", "hair", vec![bind(h, Channel::Rot, Axis::X, 0.35), bind(h, Channel::Sy, Axis::Y, 0.15)], &mut slot);
    }
    doc.controllers.len() - before
}
