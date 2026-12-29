//! شخصيات المشهد: ملف واحد ممكن بيه أكثر من شخصية (علي بابا والحمار). كل شخصية هيكل منفصل، والحركة الجاهزة والوضعية
//! تنطبق على الشخصية المختارة بس: نشتغل على نسخة بيها عظامها ورسمها لحالها، ونرجع مفاتيحها للمشهد.
use crate::model::*;
use crate::presets;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

pub struct Actor { pub name: String, pub root: Id, pub bones: BTreeSet<Id> }

/// هياكل منفصلة: الأب والابن، سلسلة IK وهدفها، والعظمة الذكية والي تحركها = نفس الشخصية.
pub(crate) fn groups(doc: &Document) -> Vec<BTreeSet<Id>> {
    let idx: HashMap<Id, usize> = doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    let mut up: Vec<usize> = (0..doc.bones.len()).collect();
    fn top(up: &mut Vec<usize>, mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
    let mut join = |a: Id, b: Id| if let (Some(&a), Some(&b)) = (idx.get(&a), idx.get(&b)) { let (a, b) = (top(&mut up, a), top(&mut up, b)); if a != b { up[b.max(a)] = b.min(a); } };
    for b in &doc.bones { if let Some(p) = b.parent { join(p, b.id); } }
    for c in &doc.ik_chains { for w in c.bones.windows(2) { join(w[0], w[1]); } }
    for f in &doc.fx {
        let bs = f.bones();
        for w in bs.windows(2) { join(w[0], w[1]); }
        if let crate::fx::Fx::IkPin { chain, target, .. } = f { if let Some(b) = doc.ik_chains.iter().find(|c| c.id == *chain).and_then(|c| c.bones.first()) { join(*b, *target); } }
    }
    for s in &doc.smart_bones { for (b, _) in s.samples.iter().flat_map(|x| x.bones.iter()) { join(s.bone, *b); } }
    // قرص عائم (فم، عين) ما يحرك عظام بس يغيّر رسم شخصية: يتبعها
    if doc.smart_bones.iter().any(|s| doc.bone(s.bone).map_or(false, |b| b.parent.is_none())) {
        let of: HashMap<Id, Id> = doc.layers.iter().filter_map(|l| Some((l.id, crate::intel::layer_influence(l).0.first().copied()?))).collect();
        let mut line: HashMap<Id, Id> = HashMap::new();
        for l in &doc.layers { if of.contains_key(&l.id) { for s in l.cells.iter().flat_map(|c| c.strokes.iter()) { line.insert(s.id, l.id); } } }
        let mut set: HashMap<Id, Id> = HashMap::new();
        for w in &doc.switches { if let Some(l) = w.options.iter().flat_map(|o| o.layers.iter()).find(|l| of.contains_key(l)) { set.insert(w.id, *l); } }
        for s in &doc.smart_bones {
            if doc.bone(s.bone).map_or(true, |b| b.parent.is_some()) { continue; }
            let hit = s.samples.iter().find_map(|x| x.switch.iter().find_map(|w| set.get(&w.0)).or_else(|| x.points.iter().find_map(|p| line.get(&p.0))).or_else(|| x.vis.iter().chain([].iter()).map(|v| &v.0).find(|l| of.contains_key(l))));
            if let Some(b) = hit.and_then(|l| of.get(l)) { join(s.bone, *b); }
        }
    }
    let mut out: std::collections::BTreeMap<usize, BTreeSet<Id>> = Default::default();
    for i in 0..doc.bones.len() { let t = top(&mut up, i); out.entry(t).or_default().insert(doc.bones[i].id); }
    out.into_values().collect()
}

/// نسخة من المشهد بيها شخصية وحدة: عظامها، الطبقات المربوطة بيها، ومؤثراتها.
fn solo(doc: &Document, bones: &BTreeSet<Id>) -> Document {
    let layers: Vec<Layer> = doc.layers.iter().filter(|l| crate::intel::layer_influence(l).0.iter().any(|b| bones.contains(b))).cloned().collect();
    let mut d = Document::new(&doc.name, doc.width, doc.height, doc.fps, doc.frames);
    d.next_id = doc.next_id;
    d.character = doc.character.clone();
    d.camera = doc.camera.clone();
    d.layers = layers;
    d.bones = doc.bones.iter().filter(|b| bones.contains(&b.id)).cloned().collect();
    let lids: BTreeSet<Id> = d.layers.iter().map(|l| l.id).collect();
    d.tracks = doc.tracks.iter().filter(|t| match t.target { Target::Bone(b) => bones.contains(&b), Target::Layer(l) => lids.contains(&l), _ => false }).cloned().collect();
    d.ik_chains = doc.ik_chains.iter().filter(|c| c.bones.iter().all(|b| bones.contains(b))).cloned().collect();
    d.fx = doc.fx.iter().filter(|f| { let b = f.bones(); !b.is_empty() && b.iter().all(|b| bones.contains(b)) }).cloned().collect();
    d.switches = doc.switches.iter().filter(|s| s.options.iter().flat_map(|o| o.layers.iter()).any(|l| lids.contains(l))).cloned().map(|mut s| { for o in &mut s.options { o.layers.retain(|l| lids.contains(l)); } s }).collect();
    d.smart_bones = doc.smart_bones.iter().filter(|s| bones.contains(&s.bone)).cloned().collect();
    d
}

/// شخصيات المشهد (إذا أكثر من وحدة)، الأكثر عظام أولاً. مشهد بشخصية وحدة يرجع فاضي: كلشي مثل قبل.
pub fn actors(doc: &Document) -> Vec<Actor> {
    let drives = crate::intel::drives(doc);
    let mut found: Vec<(usize, Actor)> = vec![];
    for g in groups(doc) {
        let n = doc.bones.iter().zip(&drives).filter(|(b, d)| **d && g.contains(&b.id)).count();
        if n < 5 { continue; }
        let d = solo(doc, &g);
        // شخصية = بيها رجلين أو راس وجسم (مو باب ولا كيس بعظام)
        let roles: BTreeSet<String> = presets::bone_roles(&d).into_iter().map(|x| x.1).collect();
        let legs = roles.iter().filter(|r| r.contains("leg_")).count();
        if !(legs >= 2 || (roles.contains("head") && (roles.contains("body") || roles.contains("chest")) && roles.iter().any(|r| r.contains("arm_") || r.contains("wing_")))) { continue; }
        let root = d.bones[presets::root_index(&d)].id;
        found.push((n, Actor { name: rig_name(doc, root).unwrap_or_else(|| doc.bone(root).map(|b| b.name.clone()).unwrap_or_default()), root, bones: g }));
    }
    if found.len() < 2 { return vec![]; }
    found.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut out: Vec<Actor> = found.into_iter().map(|x| x.1).collect();
    // أسماء ما تتكرر حتى الاختيار بالاسم يبقى واضح
    for i in 1..out.len() { let same = out[..i].iter().filter(|a| a.name == out[i].name).count(); if same > 0 { out[i].name = format!("{} {}", out[i].name, same + 1); } }
    out
}

/// كل شخصية: ظاهرة بهالإطار؟ (كلب بثمان زوايا، كل زاوية هيكل وطبقة التبديل تظهر وحدة منهن بس)
fn shown(doc: &Document, all: &[Actor], frame: f32) -> Vec<bool> {
    let pose = crate::anim::evaluate(doc, frame);
    let infl: Vec<Vec<Id>> = doc.layers.iter().map(|l| crate::intel::layer_influence(l).0.into_iter().collect()).collect();
    all.iter().map(|a| {
        let mine: Vec<usize> = (0..doc.layers.len()).filter(|&i| doc.layers[i].visible && infl[i].iter().any(|b| a.bones.contains(b))).collect();
        mine.iter().filter(|&&i| pose.layer_opacity[i] > 0.01).count() * 4 >= mine.len().max(1)
    }).collect()
}

/// رقم الشخصية الظاهرة إذا الباقي زوايا مخفية إلها؛ مشهد كل شخصياته ظاهرة يرجع None.
pub fn visible_angle(doc: &Document, frame: f32) -> Option<String> {
    let all = actors(doc);
    let v = shown(doc, &all, frame);
    let on: Vec<usize> = (0..v.len()).filter(|&i| v[i]).collect();
    (all.len() > 1 && on.len() == 1).then(|| (on[0] + 1).to_string())
}

/// اسم طبقة العظام بملف موهو الأصلي (donkey، ababa...) أوضح من اسم العظمة.
pub(crate) fn rig_name(doc: &Document, root: Id) -> Option<String> {
    let v: Value = serde_json::from_str(doc.meta.get(crate::import::moho_back::META)?).ok()?;
    v["rigs"].as_array()?.iter().find(|r| r["ids"].as_array().map_or(false, |a| a.iter().any(|x| x.as_u64() == Some(root))))?["name"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string())
}

/// قائمة الشخصيات للواجهة والوكلاء: الرقم والاسم وأدوار العظام والحدود على اللوحة.
pub fn list(doc: &Document) -> Value {
    let all = actors(doc);
    let vis = shown(doc, &all, 0.0);
    json!(all.iter().enumerate().map(|(i, a)| {
        let d = solo(doc, &a.bones);
        let roles: BTreeSet<String> = presets::bone_roles(&d).into_iter().map(|x| x.1).filter(|r| !r.is_empty()).collect();
        json!({"index": i + 1, "visible": vis[i], "name": a.name, "root": a.root, "bones": a.bones.len(), "roles": roles, "bounds": presets::char_bounds(&d, 0.0)})
    }).collect::<Vec<_>>())
}

fn pick(doc: &Document, who: &str) -> Result<Actor, String> {
    let q = who.trim().to_lowercase();
    let mut all = actors(doc);
    if all.is_empty() { return Err("المشهد بيه شخصية وحدة بس".into()); }
    let at = q.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).filter(|n| *n < all.len())
        .or_else(|| q.strip_prefix('#').and_then(|n| n.parse::<Id>().ok()).and_then(|id| all.iter().position(|a| a.root == id || a.bones.contains(&id)))) // #رقم عظمة
        .or_else(|| all.iter().position(|a| a.name.to_lowercase() == q))
        .or_else(|| all.iter().position(|a| !q.is_empty() && a.name.to_lowercase().contains(&q)));
    match at {
        Some(i) => Ok(all.swap_remove(i)),
        None => Err(format!("ما لقيت شخصية «{who}». الموجود: {}", all.iter().enumerate().map(|(i, a)| format!("{} ({})", i + 1, a.name)).collect::<Vec<_>>().join("، "))),
    }
}

/// عظام شخصية مختارة (فارغة = المشهد كله شخصية وحدة).
pub fn bones_of(doc: &Document, who: Option<&str>) -> Result<Option<BTreeSet<Id>>, String> {
    match who.filter(|w| !w.trim().is_empty()) {
        Some(w) if !actors(doc).is_empty() => Ok(Some(pick(doc, w)?.bones)),
        _ => Ok(None),
    }
}

/// يقرا شخصية مختارة لوحدها.
pub fn with<R>(doc: &Document, who: Option<&str>, f: impl FnOnce(&Document) -> R) -> Result<R, String> {
    match who.filter(|w| !w.trim().is_empty()) {
        Some(w) if !actors(doc).is_empty() => Ok(f(&solo(doc, &pick(doc, w)?.bones))),
        _ => Ok(f(doc)),
    }
}

/// يشغّل التعديل على شخصية وحدة ويرجع مفاتيح عظامها للمشهد؛ الباقي ما ينلمس.
pub fn on<R>(doc: &mut Document, who: Option<&str>, f: impl FnOnce(&mut Document) -> Result<R, String>) -> Result<R, String> {
    let Some(who) = who.filter(|w| !w.trim().is_empty()) else { return f(doc) };
    let a = match pick(doc, who) { Ok(a) => a, Err(_) if actors(doc).is_empty() => return f(doc), Err(e) => return Err(e) };
    let mut d = solo(doc, &a.bones);
    let r = f(&mut d)?;
    let mine = |t: &Track| matches!(t.target, Target::Bone(b) if a.bones.contains(&b));
    doc.tracks.retain(|t| !mine(t));
    for s in d.switches { if let Some(x) = doc.switches.iter_mut().find(|x| x.id == s.id) { x.keys = s.keys; } }
    if let Some(m) = d.meta.get("moves") { doc.meta.insert("moves".into(), m.clone()); }
    // تكرار انفرد لمفاتيح عادية بالنسخة لازم ينفرد هنا هم
    doc.cycles.retain(|t| !matches!(t, Target::Bone(b) if a.bones.contains(b)) || d.cycles.contains(t));
    doc.tracks.extend(d.tracks.into_iter().filter(|t| mine(t)));
    // استدارة الشخصية تنضاف للمشهد ويا حركتها
    for f in d.fx { if matches!(f, crate::fx::Fx::Facing { .. }) { crate::facing::ensure(doc, f); } }
    Ok(r)
}

/// أدوار العظام لشخصية مختارة.
pub fn roles(doc: &Document, who: Option<&str>) -> Result<Vec<(String, String)>, String> {
    match who.filter(|w| !w.trim().is_empty()) {
        Some(w) if !actors(doc).is_empty() => Ok(presets::bone_roles(&solo(doc, &pick(doc, w)?.bones))),
        _ => Ok(presets::bone_roles(doc)),
    }
}

/// اتجاه وجه الشخصية المختارة بالرسم الأصلي (1 يمين، -1 يسار).
pub fn facing(doc: &Document, who: Option<&str>) -> Result<f32, String> {
    match who.filter(|w| !w.trim().is_empty()) {
        Some(w) if !actors(doc).is_empty() => Ok(presets::rest_facing(&solo(doc, &pick(doc, w)?.bones))),
        _ => Ok(presets::rest_facing(doc)),
    }
}

/// حدود كل شخصية على اللوحة.
pub fn boxes(doc: &Document) -> Vec<[f32; 4]> { actors(doc).iter().filter_map(|a| presets::char_bounds(&solo(doc, &a.bones), 0.0)).collect() }
