//! أي عظام تنرسم: عظام التحريك (الجسم والأطراف الرئيسية والأهداف وعظام التحكم) تظهر، والداخلية
//! (أصابع، مساعدات، رقع) تبقى مخفية إلا إذا المستخدم طلب «كل العظام». وعظام الاتجاه المخفي ما تظهر أصلاً.
//! عرض فقط: ما يغير شي بالمشروع.
use crate::fx::Fx;
use crate::model::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Debug, Default)]
pub struct BoneView {
    /// العظام الظاهرة بهالإطار (بدون عظام الاتجاهات المخفية).
    pub live: Vec<Id>,
    /// الجزء الي يتحرك بيه المستخدم من [live].
    pub control: Vec<Id>,
    /// أهداف نظر العيون (تنرسم بشكل عيون).
    pub eyes: Vec<Id>,
}

pub fn view(doc: &Document, frame: f32) -> BoneView {
    let ctx = crate::render::frame_ctx(doc, frame);
    let n = doc.bones.len();
    let idx: HashMap<Id, usize> = doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    let parent: Vec<Option<usize>> = doc.bones.iter().map(|b| b.parent.and_then(|p| idx.get(&p).copied())).collect();
    // لكل عظمة: تحرك رسم أصلاً؟ وتحرك رسم ظاهر هسه؟
    let (mut any, mut seen) = (vec![false; n], vec![false; n]);
    for (li, l) in doc.layers.iter().enumerate() {
        let on = l.visible && ctx.pose.layer_opacity[li] > 0.0;
        for b in crate::intel::layer_influence(l).0 {
            if let Some(&i) = idx.get(&b) { any[i] = true; seen[i] |= on; }
        }
    }
    for i in 0..n {
        let mut c = i;
        for _ in 0..256 {
            let Some(p) = parent[c] else { break };
            any[p] |= any[i]; seen[p] |= seen[i]; c = p;
        }
    }
    // عظام بلا رسم (أهداف، أقراص): تختفي إذا هيكل شخصيتها كله مخفي
    let top = |mut i: usize| { for _ in 0..256 { match parent[i] { Some(p) => i = p, None => break } } i };
    let owner = |i: usize| doc.bones[i].owner.as_deref().filter(|o| !o.is_empty());
    let mut groups: HashMap<&str, (bool, bool)> = HashMap::new();
    for i in 0..n { if let Some(o) = owner(i) { let g = groups.entry(o).or_default(); g.0 |= any[i]; g.1 |= seen[i]; } }
    let live: Vec<bool> = (0..n).map(|i| {
        if doc.bones[i].hidden { return false; }
        if any[i] { return seen[i]; }
        match owner(i).and_then(|o| groups.get(o)) {
            Some(g) => !g.0 || g.1,
            None => { let r = top(i); !any[r] || seen[r] }
        }
    }).collect();

    let mut eyes = HashSet::new();
    let mut targets = HashSet::new();
    for f in &doc.fx {
        match f {
            Fx::Gaze { target, parallel, .. } => { if !*parallel { eyes.insert(*target); } }
            Fx::IkPin { target, .. } => { targets.insert(*target); }
            _ => {}
        }
    }
    // عظمة ما تحرك رسم بس إلها مفاتيح حركة: المستخدم يحركها
    let keyed: HashSet<Id> = doc.tracks.iter().filter_map(|t| match t.target { Target::Bone(id) => Some(id), _ => None }).collect();
    let dials: HashSet<Id> = doc.smart_bones.iter().map(|s| s.bone).collect();
    let roles = crate::presets::bone_roles(doc);
    let mut control: Vec<bool> = (0..n).map(|i| {
        let b = &doc.bones[i];
        live[i] && (!roles[i].1.is_empty() || dials.contains(&b.id) || targets.contains(&b.id) || eyes.contains(&b.id) || (!any[i] && keyed.contains(&b.id)))
    }).collect();
    // الشعر والأذن: أول عظمة بالسلسلة تكفي
    for i in 0..n {
        let r = roles[i].1.as_str();
        if (r == "hair" || r == "ear") && parent[i].is_some_and(|p| roles[p].1 == r) { control[i] = false; }
    }
    // هيكل ما ينعرف (مو شخصية): أحسن نعرض كل شي من لوحة فاضية
    let (nl, nc) = (live.iter().filter(|x| **x).count(), control.iter().filter(|x| **x).count());
    if nc < 3.min(nl) { control = live.clone(); }
    let pick = |v: &[bool]| (0..n).filter(|&i| v[i]).map(|i| doc.bones[i].id).collect::<Vec<Id>>();
    BoneView { live: pick(&live), control: pick(&control), eyes: (0..n).filter(|&i| live[i] && eyes.contains(&doc.bones[i].id)).map(|i| doc.bones[i].id).collect() }
}
