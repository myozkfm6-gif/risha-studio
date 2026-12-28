//! بناء الهيكل التلقائي: من تحليل الشخصية إلى شجرة عظام مسمّاة + ربط الطبقات + أوزان + وحدات تحكم.
//! كل شيء يُبنى على نسخة من المشروع ثم يُطبَّق كأمر واحد قابل للتراجع (Snapshot).
use crate::character::{self, Analysis, PartGeom};
use crate::geom::Affine;
use crate::model::*;
use crate::rig;
use crate::weights;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct BuildReport {
    pub kind: String,
    pub bones: Vec<(Id, String)>,
    pub bound: Vec<(Id, Id)>,
    pub unbound: Vec<Id>,
    pub controllers: usize,
    pub warnings: Vec<String>,
}

fn cap(kind: &str) -> String {
    let mut c = kind.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// اسم عظمة قياسي: Dog_FrontLeg_L, Human_Forearm_R, Bird_Wing_L_02...
pub fn bone_name(kind: &str, part: &str, idx: Option<usize>) -> String {
    let side = if part.ends_with("_l") { Some("L") } else if part.ends_with("_r") { Some("R") } else { None };
    let b = part.trim_end_matches("_l").trim_end_matches("_r");
    let core = match b {
        "leg_front" => "FrontLeg", "leg_front_lower" => "FrontShin", "leg_back" => "BackLeg", "leg_back_lower" => "BackShin",
        "leg_upper" | "leg" => "Thigh", "leg_lower" => "Shin", "arm_upper" | "arm" => "UpperArm", "arm_lower" => "Forearm",
        "paw_front" => "FrontPaw", "paw_back" => "BackPaw", "torso" => "Spine", "pelvis" => "Hips", "chest" => "Chest",
        other => return format!("{}_{}{}{}", cap(kind), pascal(other), side.map_or(String::new(), |s| format!("_{s}")), idx.map_or(String::new(), |i| format!("_{:02}", i))),
    };
    format!("{}_{}{}{}", cap(kind), core, side.map_or(String::new(), |s| format!("_{s}")), idx.map_or(String::new(), |i| format!("_{:02}", i)))
}

fn pascal(s: &str) -> String {
    s.split('_').map(cap).collect()
}

struct Builder<'a> {
    doc: &'a mut Document,
    kind: String,
    world: HashMap<Id, (f32, f32, f32, f32)>, // x0,y0,x1,y1 بالمشهد
    report: BuildReport,
}

impl<'a> Builder<'a> {
    fn add(&mut self, part: &str, parent: Option<Id>, a: (f32, f32), b: (f32, f32), idx: Option<usize>, color: u32) -> Id {
        let id = self.doc.alloc();
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(4.0);
        let rot = (b.1 - a.1).atan2(b.0 - a.0);
        let wm = Affine::trs(a.0, a.1, rot, 1.0, 1.0);
        let local = match parent.and_then(|p| self.world.get(&p)) {
            Some(&(px0, py0, px1, py1)) => {
                let pm = Affine::trs(px0, py0, (py1 - py0).atan2(px1 - px0), 1.0, 1.0);
                pm.invert().unwrap_or_default().mul(&wm)
            }
            None => wm,
        };
        let mut bone = Bone::new(id, &bone_name(&self.kind, part, idx), parent, local.tx, local.ty, local.angle(), len);
        bone.color = color;
        bone.part = Some(part.to_string());
        bone.group = Some(group_of(part).into());
        self.doc.bones.push(bone);
        self.world.insert(id, (a.0, a.1, b.0, b.1));
        self.report.bones.push((id, self.doc.bones.last().unwrap().name.clone()));
        id
    }
}

fn group_of(part: &str) -> &'static str {
    let b = part.trim_end_matches("_l").trim_end_matches("_r");
    match b {
        "head" | "neck" | "eye" | "eyebrow" | "mouth" | "jaw" | "nose" | "beak" | "ear" | "hair" | "horn" => "head",
        "tail" => "tail",
        "wing" => "wings",
        _ if b.starts_with("arm") || b.starts_with("hand") || b.starts_with("finger") => "arms",
        _ if b.starts_with("leg") || b.starts_with("paw") || b.starts_with("foot") => "legs",
        _ => "body",
    }
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// طرفا الجزء مرتبان: الأقرب لنقطة الاتصال أولاً.
fn oriented(g: &PartGeom, toward: (f32, f32)) -> ((f32, f32), (f32, f32)) {
    let a = (g.ends[0][0], g.ends[0][1]);
    let b = (g.ends[1][0], g.ends[1][1]);
    if dist(a, toward) <= dist(b, toward) { (a, b) } else { (b, a) }
}

fn lerp(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// يبني الهيكل. `replace`: يسمح باستبدال هيكل موجود (بعد تأكيد المستخدم).
pub fn build(doc: &Document, an: &Analysis, replace: bool) -> Result<(Document, BuildReport), String> {
    if an.flat_image {
        return Err("الشخصية بطبقة وحدة. افصل الأجزاء بطبقات (رأس، جسم، أطراف) أو أضف العظام يدوياً بزر + عظمة.".into());
    }
    if !doc.bones.is_empty() && !replace {
        return Err("REPLACE_CONFIRM: المشروع بيه هيكل وربط موجود. أكّد الاستبدال حتى أبني هيكل جديد.".into());
    }
    let mut d = doc.clone();
    if replace {
        d.bones.clear();
        d.ik_chains.clear();
        d.tracks.retain(|t| !matches!(t.target, Target::Bone(_) | Target::Controller(_)));
        d.controllers.clear();
        for l in d.layers.iter_mut() {
            l.bone = None;
            for c in l.cells.iter_mut() {
                for s in c.strokes.iter_mut() {
                    s.skin = None;
                }
            }
        }
        // صور الطبقات المربوطة: نعيدها لإحداثيات المشهد
        let ctx = crate::render::frame_ctx(doc, -1.0);
        for (li, l) in doc.layers.iter().enumerate() {
            if let (Some(img), Some(bi)) = (&l.image, l.bone.and_then(|b| doc.bone_index(b))) {
                let m = ctx.world[bi].mul(&Affine::trs(img.x, img.y, img.rot, img.sx, img.sy));
                if let Some(im) = d.layers[li].image.as_mut() {
                    im.x = m.tx;
                    im.y = m.ty;
                    im.rot = m.angle();
                    let (sx, sy) = m.scale_xy();
                    im.sx = sx;
                    im.sy = sy;
                }
            }
        }
    }
    let geo: HashMap<Id, PartGeom> = d.layers.iter().filter_map(|l| character::geometry(&d, l).map(|g| (l.id, g))).collect();
    let part_of: HashMap<Id, String> = an.parts.iter().map(|p| (p.layer, p.part.clone())).collect();
    let find = |pred: &dyn Fn(&str) -> bool| -> Vec<Id> {
        an.parts.iter().filter(|p| pred(&p.part) && geo.contains_key(&p.layer)).map(|p| p.layer).collect()
    };
    let kind = an.kind.clone();
    let mut b = Builder { doc: &mut d, kind: kind.clone(), world: HashMap::new(), report: BuildReport {
        kind: kind.clone(), bones: vec![], bound: vec![], unbound: vec![], controllers: 0, warnings: vec![] } };
    let mut bone_for: HashMap<Id, Vec<Id>> = HashMap::new(); // طبقة → عظامها
    // الجسم
    let body_layers = find(&|p| matches!(p, "torso" | "chest" | "pelvis" | "spine"));
    let all_char: Vec<&PartGeom> = an.parts.iter().filter(|p| p.part != "background").filter_map(|p| geo.get(&p.layer)).collect();
    if all_char.is_empty() {
        return Err("ما لكيت أجزاء للشخصية".into());
    }
    let ub = all_char.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, g| [a[0].min(g.bbox[0]), a[1].min(g.bbox[1]), a[2].max(g.bbox[2]), a[3].max(g.bbox[3])]);
    let body = body_layers.iter().filter_map(|l| geo.get(l)).fold(None::<[f32; 4]>, |a, g| Some(match a {
        None => g.bbox, Some(a) => [a[0].min(g.bbox[0]), a[1].min(g.bbox[1]), a[2].max(g.bbox[2]), a[3].max(g.bbox[3])] }))
        .unwrap_or([ (ub[0]+ub[2])/2.0 - (ub[2]-ub[0])*0.15, ub[1] + (ub[3]-ub[1])*0.3, (ub[0]+ub[2])/2.0 + (ub[2]-ub[0])*0.15, ub[1] + (ub[3]-ub[1])*0.65 ]);
    let horizontal = (body[2] - body[0]) > (body[3] - body[1]) * 1.25;
    let head_layer = find(&|p| p == "head").first().copied();
    let head_g = head_layer.and_then(|l| geo.get(&l));
    let head_dir = head_g.map_or(1.0, |h| if h.cx >= (body[0] + body[2]) / 2.0 { 1.0 } else { -1.0 });
    let (root, chest, hips);
    let body_c = ((body[0] + body[2]) / 2.0, (body[1] + body[3]) / 2.0);
    let neck_at;
    if horizontal {
        // عمود فقري أفقي: من الورك (عكس الرأس) إلى الكتف
        let hip = (if head_dir > 0.0 { body[0] + (body[2] - body[0]) * 0.15 } else { body[2] - (body[2] - body[0]) * 0.15 }, body_c.1);
        let sh = (if head_dir > 0.0 { body[2] - (body[2] - body[0]) * 0.15 } else { body[0] + (body[2] - body[0]) * 0.15 }, body_c.1);
        root = b.add("root", None, lerp(hip, sh, 0.5), lerp(hip, sh, 0.62), None, 0xFFFF8A1E);
        hips = b.add("pelvis", Some(root), lerp(hip, sh, 0.5), hip, None, 0xFFF43D4E);
        chest = b.add("chest", Some(root), lerp(hip, sh, 0.5), sh, None, 0xFFF43D4E);
        neck_at = sh;
    } else {
        let pelvis = (body_c.0, body[1] + (body[3] - body[1]) * 0.85);
        let top = (body_c.0, body[1] + (body[3] - body[1]) * 0.08);
        root = b.add("root", None, pelvis, (pelvis.0, pelvis.1 - (body[3] - body[1]) * 0.12), None, 0xFFFF8A1E);
        hips = root;
        let mid = lerp(pelvis, top, 0.5);
        let sp = b.add("torso", Some(root), pelvis, mid, Some(1), 0xFFF43D4E);
        chest = b.add("chest", Some(sp), mid, top, None, 0xFFF43D4E);
        neck_at = top;
    }
    for l in &body_layers {
        bone_for.insert(*l, vec![if horizontal { root } else { chest }]);
    }
    if horizontal {
        for l in &body_layers {
            bone_for.insert(*l, vec![hips, chest]);
        }
    } else {
        let spine1 = b.report.bones.iter().find(|(_, n)| n.contains("Spine")).map(|x| x.0).unwrap_or(root);
        for l in &body_layers {
            bone_for.insert(*l, vec![root, spine1, chest]);
        }
    }
    // الرقبة والرأس
    let mut head_bone = None;
    if let Some(hg) = head_g {
        let neck_layers = find(&|p| p == "neck");
        let mut parent = chest;
        let mut attach = neck_at;
        if let Some(nl) = neck_layers.first().and_then(|l| geo.get(l)) {
            let (a, e) = oriented(nl, neck_at);
            let nb = b.add("neck", Some(chest), a, e, None, 0xFFF43D4E);
            bone_for.insert(nl.layer, vec![nb]);
            parent = nb;
            attach = e;
        } else if !horizontal {
            let base = (hg.cx, hg.bbox[3]);
            let nb = b.add("neck", Some(chest), neck_at, base, None, 0xFFF43D4E);
            parent = nb;
            attach = base;
        }
        let top = if horizontal {
            (if head_dir > 0.0 { hg.bbox[2] } else { hg.bbox[0] }, hg.cy)
        } else {
            (hg.cx, hg.bbox[1])
        };
        let start = if horizontal { attach } else { (hg.cx, hg.bbox[3].min(attach.1.max(hg.bbox[1]))) };
        let hb = b.add("head", Some(parent), start, top, None, 0xFF9B2C7A);
        bone_for.insert(hg.layer, vec![hb]);
        head_bone = Some(hb);
    }
    // الأطراف
    let limb_specs: [(&str, Option<&str>, bool); 12] = [
        ("arm_l", None, false), ("arm_r", None, false), ("arm_upper_l", Some("arm_lower_l"), false), ("arm_upper_r", Some("arm_lower_r"), false),
        ("leg_l", None, true), ("leg_r", None, true), ("leg_upper_l", Some("leg_lower_l"), true), ("leg_upper_r", Some("leg_lower_r"), true),
        ("leg_front_l", Some("leg_front_lower_l"), true), ("leg_front_r", Some("leg_front_lower_r"), true),
        ("leg_back_l", Some("leg_back_lower_l"), true), ("leg_back_r", Some("leg_back_lower_r"), true),
    ];
    let mut limb_end: HashMap<String, Id> = HashMap::new();
    for (upper, lower, is_leg) in limb_specs {
        let Some(ul) = find(&|p| p == upper).first().copied() else { continue };
        let ug = &geo[&ul];
        let front = upper.starts_with("leg_front");
        let parent = if upper.starts_with("leg_back") || (is_leg && !front) { hips } else { chest };
        let anchor = b.world.get(&parent).map(|w| (w.2, w.3)).unwrap_or(body_c);
        let joint_hint = if is_leg { (ug.cx, ug.bbox[1]) } else { anchor };
        let (a, e) = oriented(ug, joint_hint);
        let lower_layer = lower.and_then(|lw| find(&|p| p == lw).first().copied());
        let c1 = if is_leg { 0xFF5B124F } else { 0xFF2EA8E6 };
        match lower_layer {
            Some(ll) => {
                let ub_ = b.add(upper, Some(parent), a, e, None, c1);
                let lg = &geo[&ll];
                let (la, le) = oriented(lg, e);
                let lname = lower.unwrap();
                let lb = b.add(lname, Some(ub_), la, le, None, c1);
                bone_for.insert(ul, vec![ub_]);
                bone_for.insert(ll, vec![lb]);
                limb_end.insert(upper.to_string(), lb);
            }
            None => {
                let is_draw = d_kind(b.doc, ul) == LayerKind::Draw;
                if is_draw {
                    // جزء واحد مرسوم: عظمتان بمفصل بالنص وأوزان ناعمة
                    let m = lerp(a, e, 0.5);
                    let up_name = upper.replace("arm_", "arm_upper_").replace("leg_", if upper.starts_with("leg_front") || upper.starts_with("leg_back") { "leg_" } else { "leg_upper_" });
                    let ub_ = b.add(&up_name, Some(parent), a, m, None, c1);
                    let low_name = if upper.starts_with("arm") { upper.replace("arm_", "arm_lower_") } else if upper.starts_with("leg_front") || upper.starts_with("leg_back") { upper.replacen("_l", "_lower_l", 1).replacen("_r", "_lower_r", 1) } else { upper.replace("leg_", "leg_lower_") };
                    let lb = b.add(&low_name, Some(ub_), m, e, None, c1);
                    bone_for.insert(ul, vec![ub_, lb]);
                    limb_end.insert(upper.to_string(), lb);
                } else {
                    let ub_ = b.add(upper, Some(parent), a, e, None, c1);
                    bone_for.insert(ul, vec![ub_]);
                    limb_end.insert(upper.to_string(), ub_);
                }
            }
        }
    }
    // اليدين والقدمين
    for (part, limbs) in [
        ("hand_l", &["arm_l", "arm_upper_l"][..]), ("hand_r", &["arm_r", "arm_upper_r"][..]),
        ("foot_l", &["leg_l", "leg_upper_l"][..]), ("foot_r", &["leg_r", "leg_upper_r"][..]),
        ("paw_front_l", &["leg_front_l"][..]), ("paw_front_r", &["leg_front_r"][..]),
        ("paw_back_l", &["leg_back_l"][..]), ("paw_back_r", &["leg_back_r"][..]),
    ] {
        for l in find(&|p| p == part) {
            let g = &geo[&l];
            let parent = limbs.iter().find_map(|k| limb_end.get(*k).copied()).unwrap_or(if part.starts_with("hand") { chest } else { hips });
            let pe = b.world.get(&parent).map(|w| (w.2, w.3)).unwrap_or((g.cx, g.cy));
            let (a, e) = oriented(g, pe);
            let hb = b.add(part, Some(parent), a, e, None, 0xFF2EA8E6);
            bone_for.insert(l, vec![hb]);
        }
    }
    // الذيل: سلسلة 3 عظام
    for l in find(&|p| p == "tail") {
        let g = &geo[&l];
        let hip_end = b.world.get(&hips).map(|w| (w.2, w.3)).unwrap_or(body_c);
        let (a, e) = oriented(g, hip_end);
        let mut parent = hips;
        let mut chain = vec![];
        let n = if d_kind(b.doc, l) == LayerKind::Draw { 3 } else { 1 };
        for i in 0..n {
            let p0 = lerp(a, e, i as f32 / n as f32);
            let p1 = lerp(a, e, (i + 1) as f32 / n as f32);
            parent = b.add("tail", Some(parent), p0, p1, Some(i + 1), 0xFFFF8A1E);
            chain.push(parent);
        }
        bone_for.insert(l, chain);
    }
    // الأجنحة: عظمتان
    for side in ["wing_l", "wing_r"] {
        for l in find(&|p| p == side) {
            let g = &geo[&l];
            let sh = b.world.get(&chest).map(|w| (w.2, w.3)).unwrap_or(body_c);
            let (a, e) = oriented(g, sh);
            let m = lerp(a, e, 0.5);
            let w1 = b.add(side, Some(chest), a, m, Some(1), 0xFF2EA8E6);
            let w2 = b.add(side, Some(w1), m, e, Some(2), 0xFF2EA8E6);
            bone_for.insert(l, vec![w1, w2]);
        }
    }
    // أجزاء الوجه والرأس
    if let Some(hb) = head_bone {
        for l in find(&|p| {
            let bp = p.trim_end_matches("_l").trim_end_matches("_r");
            matches!(bp, "eye" | "eyebrow" | "mouth" | "jaw" | "nose" | "beak" | "ear" | "hair" | "horn")
        }) {
            let g = &geo[&l];
            let part = part_of[&l].clone();
            let hw = b.world[&hb];
            let (a, e) = if part.starts_with("ear") || part.starts_with("hair") || part.starts_with("horn") {
                oriented(g, (hw.0, hw.1))
            } else {
                ((g.cx, g.cy), (g.cx + (g.bbox[2] - g.bbox[0]).max(6.0) * 0.4, g.cy))
            };
            let fb = b.add(&part, Some(hb), a, e, None, 0xFF9B2C7A);
            bone_for.insert(l, vec![fb]);
        }
    }
    // أجزاء لم تُعرف: تتبع أقرب عظمة (ربط صلب) — بدون اختلاق عظام.
    let rest = rig::world(b.doc, &rig::rest_locals(b.doc));
    for p in &an.parts {
        if p.part == "background" || bone_for.contains_key(&p.layer) {
            continue;
        }
        let Some(g) = geo.get(&p.layer) else { continue };
        if let Some((i, _)) = rig::pick_bone(b.doc, &rest, g.cx, g.cy) {
            bone_for.insert(p.layer, vec![b.doc.bones[i].id]);
            b.report.warnings.push(format!("«{}» ما انعرف؛ ربطته بأقرب عظمة ({}) — راجعه.", p.name, b.doc.bones[i].name));
        }
    }
    let mut report = std::mem::replace(&mut b.report, BuildReport { kind: String::new(), bones: vec![], bound: vec![], unbound: vec![], controllers: 0, warnings: vec![] });
    d.character = Some(kind.clone());
    // الربط
    for l in d.layers.clone() {
        let Some(bones) = bone_for.get(&l.id) else {
            if part_of.get(&l.id).map_or(true, |p| p != "background") && geo.contains_key(&l.id) {
                report.unbound.push(l.id);
            }
            continue;
        };
        bind_layer(&mut d, l.id, bones)?;
        if let Some(pt) = part_of.get(&l.id) {
            if let Some(ly) = d.layer_mut(l.id) {
                if ly.part.is_none() {
                    ly.part = Some(pt.clone());
                }
            }
        }
        report.bound.push((l.id, bones[0]));
    }
    report.controllers = crate::control_gen::generate(&mut d);
    crate::joints::soften(&mut d);
    d.validate()?;
    Ok((d, report))
}

fn d_kind(doc: &Document, id: Id) -> LayerKind {
    doc.layer(id).map_or(LayerKind::Draw, |l| l.kind)
}

/// ربط طبقة بعظام: صورة → ربط صلب بأول عظمة (تحويل الموضع لإحداثيات العظمة)،
/// رسم → عظمة واحدة صلبة أو أوزان ناعمة على السلسلة.
pub fn bind_layer(d: &mut Document, layer: Id, bones: &[Id]) -> Result<(), String> {
    let rest = rig::world(d, &rig::rest_locals(d));
    let li = d.layer_index(layer).ok_or("الطبقة غير موجودة")?;
    let first = *bones.first().ok_or("ما في عظام للربط")?;
    let bi = d.bone_index(first).ok_or("العظمة غير موجودة")?;
    match d.layers[li].kind {
        LayerKind::Image => {
            let old_bone = d.layers[li].bone.and_then(|b| d.bone_index(b));
            if let Some(img) = d.layers[li].image.as_mut() {
                let scene = match old_bone {
                    Some(ob) => rest[ob].mul(&Affine::trs(img.x, img.y, img.rot, img.sx, img.sy)),
                    None => Affine::trs(img.x, img.y, img.rot, img.sx, img.sy),
                };
                let local = rest[bi].invert().unwrap_or_default().mul(&scene);
                img.x = local.tx;
                img.y = local.ty;
                img.rot = local.angle();
                let (sx, sy) = local.scale_xy();
                img.sx = sx;
                img.sy = sy;
            }
            d.layers[li].bone = Some(first);
        }
        LayerKind::Draw => {
            let idx: Vec<usize> = bones.iter().filter_map(|b| d.bone_index(*b)).collect();
            d.layers[li].bone = None;
            let snapshot = d.clone();
            for c in d.layers[li].cells.iter_mut() {
                for s in c.strokes.iter_mut() {
                    s.skin = Some(if idx.len() == 1 {
                        vec![SkinW::two(first, 1.0, 0, 0.0); s.points.len()]
                    } else {
                        weights::envelope(&snapshot, &rest, &s.points, &idx)
                    });
                }
            }
        }
    }
    Ok(())
}

/// سلسلة عظام من نقاط متتالية (كتف → كوع → رسغ → كف).
pub fn chain(doc: &mut Document, parent: Option<Id>, pts: &[(f32, f32)], names: &[String]) -> Result<Vec<Id>, String> {
    if pts.len() < 2 {
        return Err("السلسلة تحتاج نقطتين على الأقل".into());
    }
    let mut ids = vec![];
    let mut par = parent;
    for i in 0..pts.len() - 1 {
        let (a, e) = (pts[i], pts[i + 1]);
        if dist(a, e) < 2.0 {
            return Err("نقطتان متطابقتان بالسلسلة".into());
        }
        let rest = rig::world(doc, &rig::rest_locals(doc));
        let pw = match par {
            Some(p) => rest[doc.bone_index(p).ok_or("الأب غير موجود")?],
            None => Affine::IDENTITY,
        };
        let wm = Affine::trs(a.0, a.1, (e.1 - a.1).atan2(e.0 - a.0), 1.0, 1.0);
        let l = pw.invert().unwrap_or_default().mul(&wm);
        let id = doc.alloc();
        let name = names.get(i).cloned().unwrap_or_else(|| format!("سلسلة {}_{:02}", doc.bones.len() / 8 + 1, i + 1));
        let mut b = Bone::new(id, &name, par, l.tx, l.ty, l.angle(), dist(a, e));
        b.color = [0xFFFF8A1E_u32, 0xFFF43D4E, 0xFF9B2C7A, 0xFF2EA8E6][i % 4];
        doc.bones.push(b);
        ids.push(id);
        par = Some(id);
    }
    Ok(ids)
}

/// تسمية تلقائية للعظام الموجودة حسب أجزائها/طبقاتها ونوع الشخصية.
pub fn auto_name(doc: &mut Document) -> usize {
    let kind = doc.character.clone().unwrap_or_else(|| "character".into());
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut n = 0;
    let parts: Vec<Option<String>> = doc
        .bones
        .iter()
        .map(|b| b.part.clone().or_else(|| doc.layers.iter().find(|l| l.bone == Some(b.id)).and_then(|l| l.part.clone().or_else(|| character::part_from_name(&l.name).map(|x| x.0)))))
        .collect();
    for (i, p) in parts.into_iter().enumerate() {
        let Some(p) = p else { continue };
        let base = bone_name(&kind, &p, None);
        let k = used.entry(base.clone()).or_insert(0);
        *k += 1;
        let name = if *k > 1 { format!("{base}_{:02}", *k) } else { base };
        if doc.bones[i].name != name {
            doc.bones[i].name = name;
            doc.bones[i].part = Some(p);
            n += 1;
        }
    }
    n
}

/// مرآة عظمة (ومع أبنائها) حول محور عمودي x = cx، مع تبديل L/R بالأسماء.
pub fn mirror_bone(doc: &mut Document, bone: Id, cx: f32) -> Result<Vec<Id>, String> {
    let rest = rig::world(doc, &rig::rest_locals(doc));
    let mut subtree = vec![bone];
    let mut i = 0;
    while i < subtree.len() {
        let p = subtree[i];
        for b in &doc.bones {
            if b.parent == Some(p) {
                subtree.push(b.id);
            }
        }
        i += 1;
    }
    let mut map: HashMap<Id, Id> = HashMap::new();
    let mut out = vec![];
    for id in subtree {
        let bi = doc.bone_index(id).ok_or("العظمة غير موجودة")?;
        let src = doc.bones[bi].clone();
        let ((x0, y0), (x1, y1)) = rig::bone_segment(doc, &rest, bi);
        let a = (2.0 * cx - x0, y0);
        let e = (2.0 * cx - x1, y1);
        let parent = match src.parent {
            Some(p) => Some(*map.get(&p).unwrap_or(&p)),
            None => None,
        };
        let swap = |s: &str| -> String {
            if s.ends_with("_L") { format!("{}_R", &s[..s.len() - 2]) } else if s.ends_with("_R") { format!("{}_L", &s[..s.len() - 2]) }
            else if s.contains("يسار") { s.replace("يسار", "يمين") } else if s.contains("يمين") { s.replace("يمين", "يسار") } else { format!("{s} مرآة") }
        };
        let names = vec![swap(&src.name)];
        let new = chain(doc, parent, &[a, e], &names)?[0];
        let nb = doc.bone_mut(new).unwrap();
        nb.color = src.color;
        nb.group = src.group.clone();
        nb.part = src.part.as_ref().map(|p| if p.ends_with("_l") { format!("{}_r", &p[..p.len() - 2]) } else if p.ends_with("_r") { format!("{}_l", &p[..p.len() - 2]) } else { p.clone() });
        nb.limit = src.limit.map(|[a, b]| [-b, -a]);
        map.insert(id, new);
        out.push(new);
    }
    Ok(out)
}

/// نسخ الطرف المقابل: العظام ورسمها سوا. ترسم الإيد اليمنى مرة وتطلع اليسرى مقلوبة ومربوطة.
pub fn mirror_limb(doc: &mut Document, bone: Id, cx: Option<f32>) -> Result<(Vec<Id>, usize), String> {
    let rest = rig::world(doc, &rig::rest_locals(doc));
    // المحور: نص الهيكل (جذر الشخصية) إذا ما انحدد
    let cx = cx.unwrap_or_else(|| doc.bones.iter().position(|b| b.parent.is_none()).map_or(doc.width as f32 * 0.5, |i| rest[i].tx));
    let mut old = vec![bone];
    let mut i = 0;
    while i < old.len() { let p = old[i]; old.extend(doc.bones.iter().filter(|b| b.parent == Some(p)).map(|b| b.id)); i += 1; }
    let new = mirror_bone(doc, bone, cx)?;
    let map: HashMap<Id, Id> = old.iter().copied().zip(new.iter().copied()).collect();
    let mut made: Vec<(usize, Layer)> = vec![];
    let mut count = 0;
    for (li, l) in doc.layers.iter().enumerate() {
        if l.kind != LayerKind::Draw { continue; }
        let whole = l.bone.is_some_and(|b| map.contains_key(&b));
        // الخط يتبع الطرف إذا أكثر من نص وزنه على عظامه
        let mine = |s: &Stroke| whole || s.skin.as_ref().is_some_and(|k| {
            let (mut a, mut t) = (0.0, 0.0);
            for w in k { for (b, v) in w.pairs() { t += v; if map.contains_key(&b) { a += v; } } }
            t > 0.0 && a > t * 0.5
        });
        if !l.cells.iter().any(|c| c.strokes.iter().any(mine)) { continue; }
        let mut copy = l.clone();
        copy.name = format!("{} مرآة", l.name);
        copy.bone = l.bone.map(|b| *map.get(&b).unwrap_or(&b));
        copy.clip = None; copy.clip_add.clear(); copy.clip_sub.clear();
        for c in &mut copy.cells {
            c.strokes.retain(mine);
            for s in &mut c.strokes {
                for p in &mut s.points { p.x = 2.0 * cx - p.x; }
                s.joints = None;
                if let Some(k) = s.skin.as_mut() {
                    for w in k.iter_mut() { *w = SkinW::from_pairs(w.pairs().into_iter().map(|(b, v)| (*map.get(&b).unwrap_or(&b), v)).collect()); }
                }
                count += 1;
            }
        }
        made.push((li, copy));
    }
    // تحت الأصل: الطرف البعيد يبقى ورا الجسم. من آخر واحد حتى الفهارس ما تتغير
    for (li, mut copy) in made.into_iter().rev() {
        copy.id = doc.alloc();
        for c in &mut copy.cells { for s in &mut c.strokes { s.id = doc.alloc(); } }
        doc.layers.insert(li, copy);
    }
    Ok((new, count))
}
