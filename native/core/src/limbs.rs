//! قوالب الإيد والقدم تنضاف على طرف أي عظمة، ومجموعات الأعضاء لتلوين العظام.
use crate::{geom::Affine, model::*, rig};

/// يضيف كف بخمس أصابع (hand) أو قدم وإبهام (foot) على طرف العظمة. قياسها من طولها.
pub fn add(doc: &mut Document, parent: Id, kind: &str) -> Result<Vec<Id>, String> {
    let pi = doc.bone_index(parent).ok_or("العظمة غير موجودة")?;
    let rest = rig::world(doc, &rig::rest_locals(doc));
    let (p, pw) = (doc.bones[pi].clone(), rest[pi]);
    let tip = pw.apply(p.length, 0.0);
    let base = pw.apply(0.0, 0.0);
    let dir = (tip.1 - base.1).atan2(tip.0 - base.0);
    let l = p.length.max(20.0);
    let mut made = vec![];
    let mut add = |doc: &mut Document, name: &str, par: Id, pw: Affine, from: (f32, f32), ang: f32, len: f32| -> (Id, Affine, (f32, f32)) {
        let world = Affine::trs(from.0, from.1, ang, 1.0, 1.0);
        let local = pw.invert().unwrap_or_default().mul(&world);
        let id = doc.alloc();
        let mut unique = name.to_string(); let mut k = 2;
        while doc.bones.iter().any(|b| b.name == unique) { unique = format!("{name} {k}"); k += 1; }
        let mut b = Bone::new(id, &unique, Some(par), local.tx, local.ty, local.angle(), len);
        b.color = p.color; b.owner = p.owner.clone(); b.group = p.group.clone();
        doc.bones.push(b); made.push(id);
        (id, world, (from.0 + ang.cos() * len, from.1 + ang.sin() * len))
    };
    match kind {
        "hand" => {
            let (palm, w, end) = add(doc, "كف", parent, pw, tip, dir, l * 0.3);
            // الإبهام يطلع من نص الكف على صفحته
            let side = (tip.0 + (end.0 - tip.0) * 0.3, tip.1 + (end.1 - tip.1) * 0.3);
            for (name, from, spread, a, b) in [("إبهام", side, -0.85f32, 0.14, 0.11), ("سبابة", end, -0.30, 0.17, 0.13), ("وسطى", end, -0.08, 0.19, 0.14), ("بنصر", end, 0.14, 0.17, 0.13), ("خنصر", end, 0.36, 0.14, 0.11)] {
                let (one, w1, e1) = add(doc, name, palm, w, from, dir + spread, l * a);
                add(doc, &format!("طرف {name}"), one, w1, e1, dir + spread, l * b);
            }
        }
        "foot" => {
            // القدم تأشر لبرّه عن جذر الشخصية
            let root = doc.bones.iter().position(|b| b.parent.is_none()).map(|i| rest[i].tx).unwrap_or(tip.0);
            let ang = if tip.0 < root - 1.0 { std::f32::consts::PI } else { 0.0 };
            let (foot, w, end) = add(doc, "قدم", parent, pw, tip, ang, l * 0.32);
            add(doc, "إبهام القدم", foot, w, end, ang, l * 0.14);
        }
        _ => return Err("النوع لازم hand أو foot".into()),
    }
    Ok(made)
}

/// مجموعة كل عظمة: 1 ذراع يسار، 2 ذراع يمين، 3 رجل يسار، 4 رجل يمين، 5 راس، 6 جذع، 7 ذيل وأجنحة، 0 غير معروف.
/// العظمة الي ما إلها دور (أصابع، مساعدة) تاخذ مجموعة أبوها.
pub fn groups(doc: &Document) -> Vec<(Id, u8)> {
    let roles = crate::presets::bone_roles(doc);
    let named = crate::presets::name_roles(doc);
    let own: Vec<u8> = roles.iter().zip(&named).map(|((_, r), n)| {
        let r = if r.is_empty() { n.as_str() } else { r.as_str() };
        let left = r.ends_with("_l");
        if r.contains("arm") { if left { 1 } else { 2 } }
        else if r.contains("leg") || r.contains("shin") { if left { 3 } else { 4 } }
        else if ["head", "neck", "ear", "hair"].contains(&r) { 5 }
        else if ["root", "body", "chest"].contains(&r) { 6 }
        else if r.starts_with("tail") || r.starts_with("wing") { 7 }
        else { 0 }
    }).collect();
    doc.bones.iter().enumerate().map(|(i, b)| {
        let mut at = i; let mut steps = 0;
        while own[at] == 0 && steps <= doc.bones.len() {
            match doc.bones[at].parent.and_then(|p| doc.bone_index(p)) { Some(p) => at = p, None => break }
            steps += 1;
        }
        // ورث الجذع ما يفيد: العظمة المجهولة تحت الجذع تبقى بلا لون
        (b.id, if at != i && own[at] == 6 { 0 } else { own[at] })
    }).collect()
}
