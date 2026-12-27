//! حركات جاهزة تُولَّد بالعظام (مشي، ركض، قفز، تلويح...). كل حركة تكتب مفاتيح حقيقية على عظام الشخصية
//! حسب دور كل عظمة (رجل، ذراع، ذيل، جناح...) فتبقى قابلة للتعديل والتراجع مثل أي مفتاح يدوي.
use crate::geom::Fcmp;
use crate::model::*;
use serde::{Deserialize, Serialize};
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
    ("sit", "قعدة"),
    ("stairs", "صعود درج"),
    ("pickup", "ياخذ غرض من الأرض"),
    ("dance", "رقص"),
    ("fall", "وقوع"),
    ("getup", "گومة من الأرض"),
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
    /// يستدير عكس اتجاهه الحالي قبل الحركة.
    pub turn: bool,
    /// منحنى السرعة للانتقال: linear، in (يبدي ببطء ويسرّع)، out (يبطّئ بالنهاية)، in_out.
    pub ease: String,
    /// ويا across: يبدي دائماً من حافة اللوحة (من بداية اللوحة لنهايتها)، مو من مكانه الحالي.
    pub from_edge: bool,
}

impl Default for Args {
    fn default() -> Self {
        Args { name: String::new(), from: 0.0, to: 0.0, cycle: 0.0, distance: -1.0, direction: 0.0, across: false, strength: 1.0, turn: false, ease: "linear".into(), from_edge: false }
    }
}

/// منحنى السرعة: نسبة المسافة المقطوعة عند نسبة الوقت u.
pub fn ease_curve(kind: &str, u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    match kind {
        "in" => u * u,
        "out" => 1.0 - (1.0 - u) * (1.0 - u),
        "in_out" => u * u * (3.0 - 2.0 * u),
        _ => u,
    }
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
    /// طول دورة الخطوتين بالإطارات (بعد مطابقة الخطوة).
    pub cycle: f32,
    pub warnings: Vec<String>,
    /// حافة الدرج المرسوم (صعود الدرج): نقاط من أول درجة لفوق، والرسمة تنضاف كطبقة ورا الشخصية.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stairs: Vec<[f32; 2]>,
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

/// أدوار العظام: من وسم الجزء (البناء التلقائي) وإلا من اسم العظمة، وإذا الأسماء ما تفيد (B1، Bone12 مثل موهو) من شكل الهيكل.
/// العظام الذكية (عظام تحكم بموهو) والعظام المساعدة الي ما تحرك أي رسم ما تاخذ دور جسم.
fn roles(doc: &Document) -> Vec<Role> {
    let drives = crate::intel::drives(doc);
    let smart: std::collections::HashSet<Id> = doc.smart_bones.iter().map(|s| s.bone).collect();
    let mut r = named_roles(doc);
    for (i, b) in doc.bones.iter().enumerate() {
        // عظمة ذكية بيها طرف مرسوم وراها (فخذ يصحح شكل الركبة) هي عظمة جسم حقيقية، مو قرص تحكم
        let dial = smart.contains(&b.id) && !(drives[i] && doc.bones.iter().enumerate().any(|(k, c)| c.parent == Some(b.id) && drives[k]));
        if dial || !drives[i] { r[i] = Role::Other; }
    }
    geometric_roles(doc, &drives, &mut r);
    target_legs(doc, &drives, &mut r);
    tidy_roles(doc, &drives, &mut r);
    repair_limbs(doc, &drives, &mut r);
    // ساعد معروف وأبوه بدون دور (اسمه غريب مثل Hindarm): أبوه العضد
    for (up, lo) in [(Role::ArmL, Role::ForeL), (Role::ArmR, Role::ForeR)] {
        if r.contains(&up) { continue; }
        if let Some(p) = r.iter().position(|x| *x == lo).and_then(|i| doc.bones[i].parent).and_then(|p| doc.bone_index(p)) { if r[p] == Role::Other && drives[p] && doc.bones[p].length > 2.0 { r[p] = up; } }
    }
    // الي طالع من الراس (قرون قبعة، ضفاير) مو إيد ولا صدر مهما چان طوله
    let head: Vec<usize> = (0..r.len()).filter(|&i| r[i] == Role::Head).collect();
    for i in 0..r.len() {
        if !matches!(r[i], Role::ArmL | Role::ArmR | Role::ForeL | Role::ForeR | Role::Chest) || !ancestors(doc, i).iter().any(|a| head.contains(a)) { continue; }
        r[i] = if matches!(r[i], Role::ArmL | Role::ArmR) { Role::Hair } else { Role::Other };
    }
    // جذر واحد بس: قاعدة قدم أو ظل بدون أب مو جذر الشخصية
    if r.contains(&Role::Root) {
        let k = root_of(doc, &r);
        for (i, x) in r.iter_mut().enumerate() { if *x == Role::Root && i != k { *x = Role::Other; } }
    }
    r
}

pub(crate) fn root_index(doc: &Document) -> usize { root_of(doc, &roles(doc)) }

/// أهداف القدم بملفات موهو تدلنا على الرجلين حتى لو الأسماء والشكل ما يبيّنون: سلسلة مثبتة على هدف وطرفها على الأرض = رجل.
fn target_legs(doc: &Document, drives: &[bool], r: &mut [Role]) {
    if r.iter().any(|x| LIMBS[..6].iter().any(|l| l.0 == *x || l.1 == *x)) { return; }
    let w = crate::rig::world(doc, &crate::rig::rest_locals(doc));
    let tip = |i: usize| w[i].apply(doc.bones[i].length, 0.0);
    let on: Vec<usize> = (0..doc.bones.len()).filter(|&i| drives[i]).collect();
    let (top, low) = on.iter().flat_map(|&i| [w[i].ty, tip(i).1]).fold((f32::MAX, f32::MIN), |a, y| (a.0.min(y), a.1.max(y)));
    let h = (low - top).max(1.0);
    let mut legs: Vec<Vec<usize>> = doc.fx.iter().filter_map(|f| {
        let crate::fx::Fx::IkPin { chain, .. } = f else { return None };
        let c = doc.ik_chains.iter().find(|c| c.id == *chain)?;
        let mut b: Vec<usize> = c.bones.iter().filter_map(|&b| doc.bone_index(b)).collect();
        if b.is_empty() || !b.iter().all(|&i| drives[i]) { return None; }
        // سلسلة من عظمة وحدة: فخذها أبوها إذا نازل
        if b.len() == 1 { let p = doc.bones[b[0]].parent.and_then(|p| doc.bone_index(p))?; if tip(p).1 - w[p].ty < 0.5 * doc.bones[p].length { return None; } b.insert(0, p); }
        let e = tip(*b.last()?);
        (e.1 > low - 0.15 * h && e.1 - w[b[0]].ty > 0.12 * h && b.iter().all(|&i| r[i] == Role::Other)).then_some(b)
    }).collect();
    legs.sort_by(|a, b| tip(*a.last().unwrap()).0.total_cmp(&tip(*b.last().unwrap()).0));
    legs.dedup_by(|a, b| a[0] == b[0]);
    let foot = |k: usize| tip(*legs[k].last().unwrap()).0;
    let names: Vec<usize> = match legs.len() {
        2 => vec![0, 1],
        4 => {
            // الأماميات بجهة الراس
            let hx = r.iter().position(|x| matches!(x, Role::Head | Role::Neck)).map(|i| w[i].tx);
            let left = hx.map_or(false, |x| (x - (foot(0) + foot(1)) / 2.0).abs() < (x - (foot(2) + foot(3)) / 2.0).abs());
            if left { vec![2, 3, 4, 5] } else { vec![4, 5, 2, 3] }
        }
        _ => return,
    };
    for (p, k) in legs.iter().zip(names) { r[p[0]] = LIMBS[k].0; if let Some(&s) = p.get(1) { r[s] = LIMBS[k].1; } }
}

/// جذر الشخصية: العظمة الي تحمل أكثر أعضاء (مو أول عظمة بدون أب، لأن أهداف القدم والظل همّ بدون أب).
fn root_of(doc: &Document, rs: &[Role]) -> usize {
    // الأعضاء المعروفة أولاً، وإذا تساوت (شخصية بدون رسم مربوط) فعدد العظام الي جوّاها
    let mut load = vec![(0usize, 0usize); doc.bones.len()];
    for i in 0..doc.bones.len() { let known = !matches!(rs[i], Role::Other | Role::Root) as usize; for a in ancestors(doc, i) { load[a].0 += known; load[a].1 += 1; } }
    let named = rs.contains(&Role::Root);
    (0..doc.bones.len()).filter(|&i| if named { rs[i] == Role::Root } else { doc.bones[i].parent.is_none() })
        .max_by_key(|&i| (load[i], std::cmp::Reverse(i))).unwrap_or(0)
}

const LIMBS: [(Role, Role); 8] = [(Role::ThighL, Role::ShinL), (Role::ThighR, Role::ShinR), (Role::FThighL, Role::FShinL), (Role::FThighR, Role::FShinR),
    (Role::BThighL, Role::BShinL), (Role::BThighR, Role::BShinR), (Role::ArmL, Role::ForeL), (Role::ArmR, Role::ForeR)];

/// آباء العظمة من الأقرب للأبعد.
fn ancestors(doc: &Document, i: usize) -> Vec<usize> {
    let mut v = vec![]; let mut c = i;
    while let Some(p) = doc.bones[c].parent.and_then(|p| doc.bone_index(p)) { if v.len() > 256 { break; } v.push(p); c = p; }
    v
}

/// كل طرف ياخذ مفصلين بس: الأول (فخذ/عضد) والي بعده بالسلسلة (ساق/ساعد). القدم والكف وأي عظمة ثانية تلحق أبوها،
/// وإلا «ساق» و«قدم» ياخذون نفس الدور وينلفّون سوه، والمفصل يلتوي مرتين.
fn tidy_roles(doc: &Document, drives: &[bool], r: &mut [Role]) {
    let n = doc.bones.len();
    let anc: Vec<Vec<usize>> = (0..n).map(|i| ancestors(doc, i)).collect();
    for (up, lo) in LIMBS {
        let ups: Vec<usize> = (0..n).filter(|&i| r[i] == up).collect();
        let los: Vec<usize> = (0..n).filter(|&i| r[i] == lo).collect();
        if ups.is_empty() {
            for &i in &los { if anc[i].iter().any(|a| los.contains(a)) { r[i] = Role::Other; } }
            continue;
        }
        let tops: Vec<usize> = ups.iter().copied().filter(|&i| !anc[i].iter().any(|a| ups.contains(a))).collect();
        let has_lo = |u: usize| los.iter().any(|&l| anc[l].contains(&u));
        let any = tops.iter().any(|&u| has_lo(u));
        for &i in ups.iter().chain(&los) { r[i] = Role::Other; }
        for &u in tops.iter().filter(|&&u| has_lo(u) || !any) {
            r[u] = up;
            let below = ups.iter().chain(&los).copied().filter(|&i| anc[i].contains(&u)).min_by_key(|&i| anc[i].len());
            if let Some(b) = below {
                // عظمة طويلة بالنص اسمها ما ينعرف هي المفصل الحقيقي (مثل Chin بدل Shin)، مو القدم الي بعدها
                let mid = anc[b].iter().copied().take_while(|&a| a != u).filter(|&a| doc.bones[a].length >= 0.5 * doc.bones[u].length).last();
                r[mid.unwrap_or(b)] = lo;
            } else if let Some(k) = (0..n).filter(|&k| anc[k].first() == Some(&u) && r[k] == Role::Other && drives[k] && doc.bones[k].length >= 0.5 * doc.bones[u].length)
                .max_by(|&a, &b| doc.bones[a].length.fcmp(&doc.bones[b].length)) {
                // المفصل الثاني اسمه ما ينعرف وماكو قدم بعده
                r[k] = lo;
            }
        }
    }
    for role in [Role::Head, Role::Chest, Role::Neck] {
        let all: Vec<usize> = (0..n).filter(|&i| r[i] == role).collect();
        for &i in &all { if anc[i].iter().any(|a| all.contains(a)) { r[i] = Role::Other; } }
    }
}

/// مراجعة أخيرة للأطراف: الأسماء بملفات موهو تخدع (عظمة مساعدة اسمها Arm Child، ربطة عنق، خصلة شعر، ترقوة).
fn repair_limbs(doc: &Document, drives: &[bool], r: &mut [Role]) {
    let n = doc.bones.len();
    let anc: Vec<Vec<usize>> = (0..n).map(|i| ancestors(doc, i)).collect();
    let kids: Vec<Vec<usize>> = (0..n).map(|i| (0..n).filter(|&c| anc[c].first() == Some(&i) && drives[c]).collect()).collect();
    let len = |i: usize| doc.bones[i].length;
    // أطول سلسلة عظام من عظمة (الأب دائماً قبل أبنائه بالحساب)
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(anc[i].len()));
    let mut reach: Vec<f32> = vec![0.0; n];
    for i in order { reach[i] = len(i) + kids[i].iter().map(|&c| reach[c]).fold(0.0, f32::max); }
    let path = |c: usize| { let mut p = vec![c]; let mut i = c; while let Some(&k) = kids[i].iter().max_by(|&&a, &&b| reach[a].total_cmp(&reach[b])) { p.push(k); i = k; } p };
    let limb = |x: Role| LIMBS.iter().any(|l| l.0 == x || l.1 == x);
    let at0 = crate::rig::world(doc, &crate::rig::rest_locals(doc));
    // 1) عظمة طرف جوه طرف ثاني (رسمة القدم من الكدام/الورا اسمها Leg Front) مو طرف جديد
    let before = r.to_vec();
    for i in 0..n {
        let Some(l) = LIMBS.iter().find(|l| l.0 == before[i] || l.1 == before[i]) else { continue };
        if anc[i].iter().any(|&a| limb(before[a]) && before[a] != l.0 && before[a] != l.1) { r[i] = Role::Other; }
    }
    // 2) المفصل الثاني عظمة مساعدة قصيرة والساعد/الساق الحقيقي جنبها
    for (up, lo) in LIMBS {
        let Some(u) = r.iter().position(|x| *x == up) else { continue };
        let cur = (0..n).find(|&i| r[i] == lo && anc[i].contains(&u));
        // ساق قصيرة وبعدها القدم على طول: صح مثل ما هي
        let foot = |c: usize| matches!(lo, Role::ShinL | Role::ShinR) && len(c) >= 0.2 * len(u) && kids[c].iter().any(|&k| { let (a, b) = (at0[k].apply(0.0, 0.0), at0[k].apply(len(k), 0.0)); (b.0 - a.0).abs() > 1.5 * (b.1 - a.1).abs() });
        if let Some(c) = cur.filter(|&c| len(c) >= 0.35 * len(u) || foot(c)) {
            // عظمة كوع بين العضد والساعد الحقيقي: الي بعدها أطول منها بهواي وبعدها كف
            let next = kids[c].iter().copied().max_by(|&a, &b| reach[a].total_cmp(&reach[b]));
            if let Some(k) = next.filter(|&k| r[k] == Role::Other && len(k) >= 1.35 * len(c) && len(c) <= 0.55 * len(u) && len(k) >= 0.6 * len(u) && !kids[k].is_empty()) { r[c] = Role::Other; r[k] = lo; }
            continue;
        }
        // أول عظمة طويلة بكل فرع (نعبر الكوع المساعد القصير)
        let joint = kids[u].iter().filter_map(|&c| path(c).into_iter().find(|&k| len(k) >= 0.35 * len(u)))
            .filter(|&k| r[k] == Role::Other || r[k] == lo).max_by(|&a, &b| reach[a].total_cmp(&reach[b]));
        if let Some(k) = joint {
            for i in 0..n { if r[i] == lo { r[i] = Role::Other; } }
            r[k] = lo;
        }
    }
    // طرفين بنفس الاسم (L_thigh وL_thigh_2) والجهة الثانية فارغة: واحد يصير يمين
    for k in (0..LIMBS.len()).step_by(2) {
        for (a, b) in [(k, k + 1), (k + 1, k)] {
            let tops: Vec<usize> = (0..n).filter(|&i| r[i] == LIMBS[a].0 && !anc[i].iter().any(|&x| r[x] == LIMBS[a].0)).collect();
            if tops.len() == 2 && !r.contains(&LIMBS[b].0) {
                for i in 0..n { if i == tops[1] || anc[i].contains(&tops[1]) { if r[i] == LIMBS[a].0 { r[i] = LIMBS[b].0 } else if r[i] == LIMBS[a].1 { r[i] = LIMBS[b].1 } } }
            }
        }
    }
    // 3) رجلين أماميات بدون خلفيات ويا ذراعين = شخصية واقفة
    let has = |r: &[Role], a: Role, b: Role| r.iter().any(|x| *x == a || *x == b);
    if has(r, Role::FThighL, Role::FThighR) && !has(r, Role::BThighL, Role::BThighR) && !has(r, Role::ThighL, Role::ThighR) && has(r, Role::ArmL, Role::ArmR) {
        for x in r.iter_mut() { *x = match *x { Role::FThighL => Role::ThighL, Role::FThighR => Role::ThighR, Role::FShinL => Role::ShinL, Role::FShinR => Role::ShinR, y => y }; }
    }
    if has(r, Role::FThighL, Role::FThighR) || has(r, Role::BThighL, Role::BThighR) { return; }
    // 4) الذراعين: لازم مفصلين، ومو جوه الراس، ومو أقصر بهواي من الفروع الطالعة من الصدر
    let (Some(head), Some(chest)) = (r.iter().position(|x| *x == Role::Head), r.iter().position(|x| *x == Role::Chest)) else { return };
    let mut br: Vec<Vec<usize>> = kids[chest].iter().filter(|&&c| c != head && !anc[head].contains(&c)).map(|&c| path(c))
        .filter(|p| !p.iter().any(|&i| matches!(r[i], Role::ThighL | Role::ThighR | Role::Tail(_) | Role::WingL(_) | Role::WingR(_)))).collect();
    br.sort_by(|a, b| reach[b[0]].total_cmp(&reach[a[0]]));
    let good = |up: Role, lo: Role| {
        let (Some(u), Some(f)) = (r.iter().position(|x| *x == up), r.iter().position(|x| *x == lo)) else { return false };
        let top = std::iter::once(u).chain(anc[u].iter().copied()).find(|&i| anc[i].first() == Some(&chest)).unwrap_or(u);
        anc[f].contains(&u) && !anc[u].contains(&head) && br.first().map_or(true, |b| reach[top] >= 0.7 * reach[b[0]])
    };
    let (gl, gr) = (good(Role::ArmL, Role::ForeL), good(Role::ArmR, Role::ForeR));
    if !(gl && gr) && br.len() >= 2 && reach[br[1][0]] >= 0.7 * reach[br[0][0]] {
        let sig = |p: &[usize]| -> Vec<usize> { let m = p.iter().map(|&i| len(i)).fold(0.0, f32::max); p.iter().copied().filter(|&i| len(i) > 0.22 * m).collect() };
        let mut two: Vec<Vec<usize>> = br[..2].iter().map(|p| sig(p)).collect();
        if two.iter().all(|p| p.len() >= 2) {
            for p in two.iter_mut() { if p.len() >= 3 && len(p[0]) < 0.72 * len(p[1]) { p.remove(0); } }
            let w = crate::rig::world(doc, &crate::rig::rest_locals(doc));
            let x = |p: &Vec<usize>| { let e = *p.last().unwrap(); w[e].apply(len(e), 0.0).0 };
            two.sort_by(|a, b| x(a).total_cmp(&x(b)));
            for v in r.iter_mut() { if matches!(*v, Role::ArmL | Role::ArmR | Role::ForeL | Role::ForeR) { *v = Role::Other; } }
            for (p, (u, f)) in two.iter().zip([(Role::ArmL, Role::ForeL), (Role::ArmR, Role::ForeR)]) { r[p[0]] = u; r[p[1]] = f; }
        }
    }
    // 5) ترقوة: حدود دورانها ضيگة، والعضد والساعد الحقيقيين بعدها
    for (up, lo) in [(Role::ArmL, Role::ForeL), (Role::ArmR, Role::ForeR)] {
        let (Some(u), Some(f)) = (r.iter().position(|x| *x == up), r.iter().position(|x| *x == lo)) else { continue };
        if anc[f].first() != Some(&u) || !doc.bones[u].limit.map_or(false, |l| (l[1] - l[0]).abs() < 1.2) { continue; }
        let next = |i: usize| kids[i].iter().copied().filter(|&k| len(k) >= 0.35 * len(i)).max_by(|&a, &b| reach[a].total_cmp(&reach[b]));
        if let Some(k) = next(f) { if next(k).is_some() { r[u] = Role::Other; r[f] = up; r[k] = lo; } }
    }
}

/// قدم أو كف مرسومة على عظمة برا سلسلة الطرف (روبوتات دراغون بونز): (العظمة، آخر عظمة بالطرف الي لازم تلحقها).
fn satellites(doc: &Document, rs: &[Role]) -> Vec<(usize, usize)> {
    let named = named_roles(doc);
    let drives = crate::intel::drives(doc);
    let rest = base_world(doc);
    let mut out = vec![];
    for (up, lo) in LIMBS {
        for i in (0..doc.bones.len()).filter(|&i| named[i] == lo && rs[i] == Role::Other && drives[i]) {
            let (hx, hy) = rest[i].apply(0.0, 0.0);
            let best = (0..doc.bones.len()).filter_map(|j| {
                let u = std::iter::once(j).chain(ancestors(doc, j)).find(|&a| rs[a] == up)?;
                if j == i || ancestors(doc, i).contains(&u) || ancestors(doc, j).contains(&i) { return None; }
                // عظمة مساعدة راكبة على عضو ثاني (الورك) واسمها يشبه الطرف مو كف منفصل
                if ancestors(doc, i).first().map_or(false, |p| !ancestors(doc, u).contains(p)) { return None; }
                let (tx, ty) = rest[j].apply(doc.bones[j].length, 0.0);
                Some(((tx - hx).hypot(ty - hy), j, doc.bones[u].length))
            }).min_by(|a, b| a.0.fcmp(&b.0));
            if let Some((d, j, ul)) = best { if d < ul.max(20.0) { out.push((i, j)); } }
        }
    }
    if !rs.iter().any(|r| !matches!(r, Role::Other | Role::Root)) { face_pieces(doc, root_of(doc, rs), &mut out); }
    out
}

/// ملف وجه بس: عظام الحلگ مستقلة (بلا أب) والوجه على الجذر. إذا رسمها بنفس طبقة رسم الجذر أو مقصوص بيه، تلحقه وإلا الحلگ يطلع من الوجه.
fn face_pieces(doc: &Document, root: usize, out: &mut Vec<(usize, usize)>) {
    let uses: Vec<std::collections::BTreeSet<usize>> = doc.layers.iter().map(|l| {
        let mut b: std::collections::BTreeSet<usize> = l.cells.iter().flat_map(|c| &c.strokes).filter_map(|s| s.skin.as_ref()).flatten().filter_map(|w| doc.bone_index(w.b0)).collect();
        b.extend(l.bone.and_then(|b| doc.bone_index(b))); b
    }).collect();
    let on_root = |k: usize| uses[k].iter().any(|&b| b == root || ancestors(doc, b).contains(&root));
    for (k, l) in doc.layers.iter().enumerate() {
        if !on_root(k) && !l.clip.and_then(|c| doc.layers.iter().position(|x| x.id == c)).is_some_and(on_root) { continue; }
        for &b in &uses[k] {
            let top = ancestors(doc, b).last().copied().unwrap_or(b);
            if top != root && !ancestors(doc, root).contains(&top) && !out.iter().any(|o| o.0 == top) { out.push((top, root)); }
        }
    }
}

/// العظام الملحقة تتحرك ويا طرفها كأنها قطعة وحدة، حتى القدم ما تنفصل عن الرجل.
fn satellites_follow(doc: &mut Document, sats: &[(usize, usize)], frames: &[f32], from: f32, to: f32) {
    if sats.is_empty() { return; }
    let rest = base_world(doc);
    let snap = doc.clone();
    let ctx: Vec<Vec<crate::geom::Affine>> = frames.iter().map(|&f| crate::render::frame_ctx(&snap, f).world).collect();
    for &(i, j) in sats {
        let Some(inv) = rest[j].invert() else { continue };
        let rel = inv.mul(&rest[i]);
        let par = snap.bones[i].parent.and_then(|p| snap.bone_index(p));
        let (mut xs, mut ys, mut rots) = (vec![], vec![], vec![]);
        let mut last = snap.bones[i].rot;
        for (w, &fr) in ctx.iter().zip(frames) {
            let mut m = w[j].mul(&rel);
            if let Some(pi) = par.and_then(|p| w[p].invert()) { m = pi.mul(&m); }
            let s = if snap.bones[i].sx < 0.0 { -1.0 } else { 1.0 };
            last += crate::geom::wrap_angle((m.b * s).atan2(m.a * s) - last);
            for (v, k) in [(&mut xs, m.tx), (&mut ys, m.ty), (&mut rots, last)] { v.push(Key { frame: fr, value: k, interp: Interp::Linear }); }
        }
        let id = Target::Bone(snap.bones[i].id);
        for (ch, ks) in [(Channel::X, xs), (Channel::Y, ys), (Channel::Rot, rots)] {
            let k = doc.tracks.iter().position(|t| t.target == id && t.channel == ch).unwrap_or_else(|| { doc.tracks.push(Track { target: id, channel: ch, keys: vec![] }); doc.tracks.len() - 1 });
            let t = &mut doc.tracks[k];
            t.keys.retain(|k| k.frame < from - 0.5 || k.frame > to + 0.5);
            t.keys.extend(ks);
            t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
        }
    }
}

fn named_roles(doc: &Document) -> Vec<Role> {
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

/// الأدوار من شكل الهيكل للعظام الي ما عرفناها بالاسم: الرجلين نازلة من الحوض، العمود صاعد، الرأس آخر العمود،
/// والإيدين متفرعة من الصدر. يشتغل بس على الشجرة الرئيسية وإذا بعدها ناقصة أجزاء أساسية.
fn members_contains(root: usize, i: usize, kids: &[Vec<usize>]) -> bool {
    if root == i { return true; }
    kids[root].iter().any(|&c| members_contains(c, i, kids))
}

fn geometric_roles(doc: &Document, drives: &[bool], r: &mut [Role]) {
    if doc.bones.len() < 3 { return; }
    let n = doc.bones.len();
    let idx: std::collections::HashMap<Id, usize> = doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    let kids: Vec<Vec<usize>> = (0..n).map(|i| (0..n).filter(|&c| doc.bones[c].parent == Some(doc.bones[i].id) && drives[c]).collect()).collect();
    // الشجرة الرئيسية: الجذر الي تحته أكثر عظام تحرك رسم
    fn size(i: usize, kids: &[Vec<usize>]) -> usize { 1 + kids[i].iter().map(|&c| size(c, kids)).sum::<usize>() }
    let mut root = match (0..n).filter(|&i| doc.bones[i].parent.map_or(true, |p| !idx.contains_key(&p)) && drives[i]).max_by_key(|&i| size(i, &kids)) {
        Some(x) if size(x, &kids) >= 3 => x,
        _ => return,
    };
    let mut members = vec![]; let mut st = vec![root];
    while let Some(i) = st.pop() { members.push(i); st.extend(kids[i].iter().copied()); }
    // عظام مفردة برا الشجرة الرئيسية (أهداف IK ومساعدات موهو) ما تاخذ دور جسم
    for i in 0..n {
        if !members_contains(root, i, &kids) && kids[i].is_empty() && doc.bones[i].parent.map_or(true, |p| !idx.contains_key(&p)) { r[i] = Role::Other; }
    }
    // عظمة حاملة بس («مكان الشخصية» بالمشاهد المجمّعة، أو عظمة تحريك كاملة): الهيكل الحقيقي تحت ابن واحد، والباقي عظام مفردة
    let mut shifted = false;
    loop {
        let big: Vec<usize> = kids[root].iter().copied().filter(|&c| !kids[c].is_empty()).collect();
        if big.len() != 1 || kids[big[0]].iter().filter(|&&c| !kids[c].is_empty()).count() < 2 { break; }
        if r[root] == Role::Other { r[root] = Role::Root; }
        root = big[0];
        shifted = true;
    }
    // سلسلة عظام حمل بدون أي رسم (تحريك وتكبير وقلب بموهو) قبل الحوض الحقيقي: نعبرها كلها
    {
        let held: std::collections::BTreeSet<Id> = doc.layers.iter().flat_map(|l| crate::intel::layer_influence(l).0).collect();
        let (mut at, mut via) = (root, 0);
        while !held.contains(&doc.bones[at].id) {
            let big: Vec<usize> = kids[at].iter().copied().filter(|&c| !kids[c].is_empty()).collect();
            if big.len() != 1 { if big.len() >= 2 && via >= 1 { if r[root] == Role::Other { r[root] = Role::Root; } root = at; shifted = true; } break; }
            at = big[0]; via += 1;
        }
    }
    let known = |r: &[Role], f: &dyn Fn(Role) -> bool| members.iter().any(|&i| f(r[i]));
    let has_legs = known(r, &|x| matches!(x, Role::ThighL | Role::ThighR | Role::FThighL | Role::FThighR | Role::BThighL | Role::BThighR));
    let has_head = known(r, &|x| x == Role::Head);
    if has_legs && has_head { return; }
    let w = crate::rig::world(doc, &crate::rig::rest_locals(doc));
    let head_pt = |i: usize| w[i].apply(0.0, 0.0);
    let tip = |i: usize| w[i].apply(doc.bones[i].length, 0.0);
    let ys: Vec<f32> = members.iter().flat_map(|&i| [head_pt(i).1, tip(i).1]).collect();
    let hgt = (ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min)).max(1.0);
    // أطول نزول (بطول العظام) من عظمة: نتبع الفرع الأطول
    fn reach(i: usize, kids: &[Vec<usize>], doc: &Document) -> f32 { doc.bones[i].length + kids[i].iter().map(|&c| reach(c, kids, doc)).fold(0.0, f32::max) }
    let path = |start: usize| -> Vec<usize> {
        let mut p = vec![start]; let mut i = start;
        while let Some(&c) = kids[i].iter().max_by(|&&a, &&b| reach(a, &kids, doc).fcmp(&reach(b, &kids, doc))) { p.push(c); i = c; }
        p
    };
    let end_y = |p: &[usize]| tip(*p.last().unwrap()).1;
    // أعلى نقطة يوصلها فرع (للعمود الفقري: نتبع الفرع الصاعد مو الأطول)
    fn top(i: usize, kids: &[Vec<usize>], w: &[crate::geom::Affine], doc: &Document) -> f32 {
        let y = w[i].apply(doc.bones[i].length, 0.0).1.min(w[i].ty);
        kids[i].iter().map(|&c| top(c, kids, w, doc)).fold(y, f32::min)
    }
    let path_up = |start: usize| -> Vec<usize> {
        let mut p = vec![start]; let mut i = start;
        while let Some(&c) = kids[i].iter().min_by(|&&a, &&b| top(a, &kids, &w, doc).fcmp(&top(b, &kids, &w, doc))) { p.push(c); i = c; }
        p
    };
    let sig = |p: &[usize]| -> Vec<usize> { p.iter().copied().filter(|&i| doc.bones[i].length > hgt * 0.04).collect() };
    let free = |r: &[Role], i: usize| r[i] == Role::Other;
    let ry = head_pt(root).1;
    if free(r, root) { r[root] = if shifted { Role::Body } else { Role::Root }; }
    // الرجلين: فروع الجذر (أو أول عظمة تحته إذا وحدة) النازلة
    let mut base = vec![root];
    if kids[root].len() == 1 { base.push(kids[root][0]); }
    let mut legs: Vec<Vec<usize>> = vec![];
    let mut spine: Option<Vec<usize>> = None;
    for &bnode in &base {
        for &c in &kids[bnode] {
            let p = path(c);
            let up = path_up(c);
            if end_y(&up) < ry - hgt * 0.2 { if spine.as_ref().map_or(true, |s| end_y(&up) < end_y(s)) { spine = Some(up); } }
            else if end_y(&p) > ry + hgt * 0.25 || (kids[c].len() >= 2 && kids[c].iter().filter(|&&k| end_y(&path(k)) > ry + hgt * 0.25).count() == 2) {
                // عظمة حوض وحدة تتفرع منها الرجلين
                let two: Vec<Vec<usize>> = kids[c].iter().map(|&k| path(k)).filter(|p| end_y(p) > ry + hgt * 0.25).collect();
                if two.len() == 2 { legs.extend(two); } else if two.len() == 3 {
                    // رجلين وذيل من نفس الحوض: الرجلين هنه المتشابهات
                    let l: Vec<f32> = two.iter().map(|p| reach(p[0], &kids, doc)).collect();
                    let off = |i: usize, j: usize| (l[i] / l[j].max(1.0)).ln().abs();
                    let (i, j) = [(0, 1), (0, 2), (1, 2)].into_iter().min_by(|a, b| off(a.0, a.1).total_cmp(&off(b.0, b.1))).unwrap();
                    if off(i, j) < 0.25 {
                        for (k, &b) in two[3 - i - j].iter().enumerate() { if free(r, b) { r[b] = Role::Tail(k); } }
                        legs.push(two[i].clone()); legs.push(two[j].clone());
                    } else { legs.push(p); }
                } else { legs.push(p); }
            }
        }
    }
    // رجلين قصيرة (كرتون راسه وجسمه كبار): فرعين متشابهين نازلين لأوطى نقطة بالهيكل
    if legs.len() < 2 {
        let low = ys.iter().cloned().fold(f32::MIN, f32::max);
        for &bnode in &base {
            let c: Vec<Vec<usize>> = kids[bnode].iter().filter(|&&c| !spine.as_ref().is_some_and(|s| s.contains(&c))).map(|&c| path(c)).filter(|p| end_y(p) > ry + hgt * 0.06 && end_y(p) > low - hgt * 0.06).collect();
            let l: Vec<f32> = c.iter().map(|p| reach(p[0], &kids, doc)).collect();
            if c.len() == 2 && l[0].min(l[1]) > 0.65 * l[0].max(l[1]) { legs = c; break; }
        }
    }
    if !has_legs && (2..=4).contains(&legs.len()) {
        legs.sort_by(|a, b| tip(*a.last().unwrap()).0.fcmp(&tip(*b.last().unwrap()).0));
        let quad = legs.len() == 4;
        for (k, p) in legs.iter().enumerate() {
            let mut s = sig(p);
            // ساق قصيرة كلش والي بعدها قدم نايمة: الساق هي المفصل مو القدم
            if s.len() >= 2 {
                let (a, b) = (head_pt(s[1]), tip(s[1])); let at = p.iter().position(|&i| i == s[1]).unwrap();
                let mid = p[..at].iter().rposition(|&i| i == s[0]).map(|z| &p[z + 1..at]).unwrap_or(&[]);
                if (b.0 - a.0).abs() > 1.5 * (b.1 - a.1).abs() { if let Some(&m) = mid.iter().max_by(|&&x, &&y| doc.bones[x].length.total_cmp(&doc.bones[y].length)).filter(|&&m| doc.bones[m].length > 0.2 * doc.bones[s[0]].length) { s[1] = m; } }
            }
            let (th, sh) = if quad {
                // رباعي: حسب الاتجاه، الأماميتين بجهة الوجه
                match k { 0 => (Role::BThighL, Role::BShinL), 1 => (Role::BThighR, Role::BShinR), 2 => (Role::FThighL, Role::FShinL), _ => (Role::FThighR, Role::FShinR) }
            } else if k == 0 { (Role::ThighL, Role::ShinL) } else { (Role::ThighR, Role::ShinR) };
            if let Some(&a) = s.first() { if free(r, a) { r[a] = th; } }
            if let Some(&b) = s.get(1) { if free(r, b) { r[b] = sh; } }
        }
    }
    if let (Some(sp), false) = (spine, has_head) {
        let s = sig(&sp);
        if s.is_empty() { return; }
        // رباعي (حمار، حصان): فروع من العمود نفسه توصل للأرض مثل الرجلين الخلفيات = رجلين أماميات. الراس بعدهن،
        // وكل شي طالع من الراس (أذن، غرة) مو ذراع
        if legs.len() == 2 {
            let ground = legs.iter().map(|p| end_y(p)).fold(f32::MIN, f32::max);
            let mut front: Vec<(usize, Vec<usize>)> = sp.iter().enumerate().flat_map(|(at, &i)| kids[i].iter().filter(|&&c| !sp.contains(&c)).map(move |&c| (at, c)).collect::<Vec<_>>())
                .map(|(at, c)| (at, path(c))).filter(|(_, p)| end_y(p) > ground - hgt * 0.15).collect();
            // ظهر الحيوان نايم؛ ظهر واگف وإيدين طويلة نازلة = إنسان
            let across = front.first().map_or(false, |(_, p)| { let (a, b) = (head_pt(p[0]), head_pt(legs[0][0])); (a.0 - b.0).abs() > 0.5 * (a.1 - b.1).abs() });
            if front.len() == 2 && across {
                let own = |x: Role| matches!(x, Role::ThighL | Role::ThighR | Role::ShinL | Role::ShinR);
                for p in &legs { for &i in p { if own(r[i]) { r[i] = match r[i] { Role::ThighL => Role::BThighL, Role::ThighR => Role::BThighR, Role::ShinL => Role::BShinL, _ => Role::BShinR }; } } }
                front.sort_by(|a, b| tip(*a.1.last().unwrap()).0.fcmp(&tip(*b.1.last().unwrap()).0));
                for (k, (_, p)) in front.iter().enumerate() {
                    let q = sig(p);
                    let (th, sh) = if k == 0 { (Role::FThighL, Role::FShinL) } else { (Role::FThighR, Role::FShinR) };
                    if let Some(&a) = q.first() { if free(r, a) { r[a] = th; } }
                    if let Some(&b) = q.get(1) { if free(r, b) { r[b] = sh; } }
                }
                let after = front.iter().map(|f| f.0).max().unwrap() + 1;
                let up: Vec<usize> = sp[after.min(sp.len())..].iter().copied().filter(|i| s.contains(i)).collect();
                if let Some(k) = (0..up.len()).max_by(|&a, &b| doc.bones[up[a]].length.fcmp(&doc.bones[up[b]].length)) {
                    if free(r, up[k]) { r[up[k]] = Role::Head; }
                    if k > 0 && free(r, up[k - 1]) { r[up[k - 1]] = Role::Neck; }
                }
                if free(r, s[0]) { r[s[0]] = Role::Body; }
                return;
            }
        }
        // الرأس: آخر عظمة كبيرة بالعمود؛ الرقبة الي قبلها إذا قصيرة؛ الصدر وين تتفرع الإيدين
        // بعض الشخصيات فوق عظمة الراس عظام تحكم (عيون، حواجب) تطلع أعلى منها: الراس هو الي شايل الرسم مو عظمة التحكم
        let direct = |i: usize| doc.layers.iter().filter(|l| crate::intel::layer_influence(l).0.contains(&doc.bones[i].id)).count();
        let mut at = s.len() - 1;
        while at > 1 && kids[s[at - 1]].len() < 40 && direct(s[at - 1]) >= 5 && direct(s[at - 1]) > 3 * direct(s[at]) { at -= 1; }
        let s = s[..=at].to_vec();
        let mut arms_at = sp.iter().copied().rev().skip(1).find(|&i| kids[i].iter().filter(|&&c| !sp.contains(&c) && reach(c, &kids, doc) > hgt * 0.15).count() >= 1);
        // فكين أو خصل طالعة من الراس تشبه الإيدين: إذا جواها بالعمود زوج أطول ومتساوي، هو الإيدين
        let pair = |i: usize| { let mut l: Vec<f32> = kids[i].iter().filter(|&&c| !sp.contains(&c)).map(|&c| reach(c, &kids, doc)).filter(|&x| x > hgt * 0.15).collect(); l.sort_by(|a, b| b.total_cmp(a)); (l.len() >= 2).then(|| (l[1], l[1] / l[0])) };
        if let Some(h) = arms_at {
            let now = pair(h);
            let below = sp.iter().position(|&x| x == h).unwrap_or(0);
            if let Some(k) = sp[..below].iter().rev().copied().find(|&i| pair(i).is_some_and(|p| p.1 > 0.85 && now.map_or(true, |n| p.0 > 1.1 * n.0))) { arms_at = Some(k); }
        }
        // الراس الحقيقي يشيل أغلب رسم الوجه، والي فوقه ريشة أو قبعة
        let mut s = s;
        if let Some(z) = arms_at.and_then(|c| s.iter().position(|&i| i == c)) {
            if let Some(k) = (z + 1..s.len()).max_by_key(|&k| direct(s[k])).filter(|&k| direct(s[k]) >= 10 && direct(s[k]) > 3 * direct(*s.last().unwrap())) { s.truncate(k + 1); }
        }
        let head = *s.last().unwrap();
        if free(r, head) { r[head] = Role::Head; }
        if s.len() >= 3 {
            let nk = s[s.len() - 2];
            if free(r, nk) && Some(nk) != arms_at && doc.bones[nk].length < doc.bones[head].length { r[nk] = Role::Neck; }
        }
        if let Some(ch) = arms_at {
            if free(r, ch) { r[ch] = Role::Chest; }
            let mut arms: Vec<Vec<usize>> = kids[ch].iter().filter(|&&c| !sp.contains(&c) && reach(c, &kids, doc) > hgt * 0.15).map(|&c| path(c)).collect();
            arms.sort_by(|a, b| tip(*a.last().unwrap()).0.fcmp(&tip(*b.last().unwrap()).0));
            // عظام الإيد بدون العظام المساعدة القصيرة بين عظمتين طوال (مفصل الكوع بموهو)
            let mut helper = false;
            let mut limbs: Vec<Vec<usize>> = arms.iter().take(2).map(|p| {
                let s = sig(p);
                let len = |i: usize| doc.bones[s[i]].length;
                (0..s.len()).filter(|&i| {
                    let h = i > 0 && i + 1 < s.len() && len(i) < 0.6 * len(i - 1).min(len(i + 1));
                    if h && i >= 2 { helper = true; }
                    !h
                }).map(|i| s[i]).collect()
            }).collect();
            // أول عظمة ترقوة (كتف) مو عضد: قصيرة بالنسبة للي بعدها، أو الكوع يبين بعد العظمة الثانية.
            // لو لويناها كأنها عضد ينطوي الصدر وتتشوه الكتوف.
            let collar = limbs.iter().any(|s| s.len() >= 3 && (helper || doc.bones[s[0]].length < 0.62 * doc.bones[s[1]].length));
            if collar { for s in limbs.iter_mut().filter(|s| s.len() >= 3) { s.remove(0); } }
            for (k, s2) in limbs.iter().enumerate() {
                let (ua, fa) = if k == 0 { (Role::ArmL, Role::ForeL) } else { (Role::ArmR, Role::ForeR) };
                if let Some(&a) = s2.first() { if free(r, a) { r[a] = ua; } }
                if let Some(&b) = s2.get(1) { if free(r, b) { r[b] = fa; } }
            }
        }
        if !s.iter().chain([&root]).any(|&i| r[i] == Role::Body) { for &i in &s { if free(r, i) && Some(i) != arms_at { r[i] = Role::Body; break; } } }
    }
}

const STANCE_SIGN: f32 = 1.0;

/// رجل وحدة: عظمة الفخذ، الساق (إذا موجودة)، والطول المرسوم من الورك للأرض.
/// القدم = نقطة ثابتة على آخر عظمة بالرجل، تحت مفصلها بأوطى نقطة بالرسم (حتى لو العظمة نفسها مايلة أو قصيرة).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leg { pub thigh: usize, pub shin: Option<usize>, pub len: f32, seg: usize, local: (f32, f32) }

impl Leg {
    pub fn local(&self) -> (f32, f32) { self.local }
    pub fn foot(&self, w: &[crate::geom::Affine]) -> [f32; 2] {
        let (x, y) = w[self.seg].apply(self.local.0, self.local.1);
        [x, y]
    }
}

/// وضع الأساس: وضع الرسم الأصلي بس بحجم الشخصية الظاهر (مفاتيح المقياس إذا الملف يخزن الحجم كمفتاح).
/// الراس والصدر واتجاه الوجه بالرسم (للتعابير وحركة الكلام).
pub(crate) fn head_chest(doc: &Document) -> (Option<usize>, Option<usize>, f32) {
    let rs = roles(doc);
    let find = |r: Role| rs.iter().position(|x| *x == r);
    (find(Role::Head).or_else(|| find(Role::Neck)), find(Role::Chest), rest_facing(doc))
}

/// تنفس هادئ: الصدر يصعد وينزل شوية، الراس يبقى مستقر، والأكتاف تلحقه. بس العظام الساكتة، والحركة الموجودة ما تنلمس.
pub fn breathe(doc: &mut Document, from: f32, to: f32) -> usize {
    let fps = doc.fps.max(1) as f32;
    if to - from < fps { return 0; }
    let rs = roles(doc);
    let rest = base_world(doc);
    let dir = rest_facing(doc);
    let n = ((to - from) / (fps * 3.4)).round().max(1.0);
    let (a, mut done) = (crate::anim::evaluate_keys(doc, from), 0);
    for i in 0..rs.len() {
        let k = match rs[i] { Role::Chest => -0.018, Role::Head => 0.012, Role::ArmL | Role::ArmR => 0.02, _ => continue };
        let id = doc.bones[i].id;
        if doc.ik_chains.iter().any(|c| c.bones.contains(&id)) { continue; }
        if doc.tracks.iter().any(|t| t.target == Target::Bone(id) && t.channel == Channel::Rot && t.keys.iter().any(|x| x.frame > from + 0.5 && x.frame <= to)) { continue; }
        let (base, s) = (a.locals[i].rot, crate::rig::turn_sign(doc, &rest, i) * dir * k);
        let late = if rs[i] == Role::Chest { 0.0 } else { 0.06 };
        let half = (to - from) / (n * 2.0);
        // شهيق أسرع من الزفير مثل الطبيعي
        let mut keys = vec![];
        for c in 0..n as usize { let t0 = from + c as f32 * half * 2.0; keys.push(((t0 + half * (0.85 + late)).round(), base + s, Interp::Ease)); if c + 1 < n as usize { keys.push(((t0 + half * 2.0).round(), base, Interp::Ease)); } }
        keys.push((to, base, Interp::Ease));
        crate::face::write(doc, id, Channel::Rot, from, to, &keys);
        done += 1;
    }
    done
}

/// جسم يحچي: هزات راس خفيفة على المقاطع المشددة، والصدر وياه، والإيدين تتناوب بإشارات طبيعية وترجع لمكانها.
/// `beats` إطارات المقاطع المشددة. العظمة الي عدها حركة أصلاً بهالمدة (يمشي، يلوّح) ما تنلمس. يرجّع أسماء الأدوار الي تحركت.
pub fn talk_body(doc: &mut Document, from: f32, to: f32, beats: &[f32], hands: bool, seed: u32) -> Vec<&'static str> {
    let fps = doc.fps.max(1) as f32;
    let mut did = vec![];
    if to - from < fps * 0.5 || beats.is_empty() { return did; }
    let rs = roles(doc);
    let rest = base_world(doc);
    let dir = rest_facing(doc);
    let sign: Vec<f32> = (0..rs.len()).map(|i| crate::rig::turn_sign(doc, &rest, i)).collect();
    let mut r = seed.wrapping_mul(747796405).wrapping_add(2891336453);
    let mut rnd = || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; (r % 1000) as f32 / 1000.0 };
    let free = |doc: &Document, i: usize| !doc.tracks.iter().any(|t| t.target == Target::Bone(doc.bones[i].id) && t.channel == Channel::Rot && t.keys.iter().any(|k| k.frame > from + 0.5 && k.frame < to - 0.5));
    let (a, b) = (crate::anim::evaluate_keys(doc, from), crate::anim::evaluate_keys(doc, to));
    // الراس: كل مقطع مشدد نزلة صغيرة، وبين المقاطع يميل يمنة ويسرة
    let mut nods: Vec<f32> = vec![];
    for &f in beats { if f >= from && f < to - fps * 0.35 && nods.last().map_or(true, |l| f - l >= fps * 0.75) { nods.push(f); } }
    for (role, k, late) in [(Role::Head, 1.0, 0.0), (Role::Chest, 0.3, 2.0)] {
        let Some(i) = rs.iter().position(|x| *x == role) else { continue };
        if !free(doc, i) { continue; }
        let base = a.locals[i].rot;
        let mut keys = vec![]; let mut side = 1.0f32;
        for &f in &nods {
            let deep = 0.055 + 0.04 * rnd();
            keys.push(((f + late + fps * 0.1).round(), base + sign[i] * dir * deep * k, Interp::Ease));
            keys.push(((f + late + fps * 0.35).round(), base + sign[i] * side * (0.015 + 0.03 * rnd()) * k, Interp::Ease));
            side = -side;
        }
        keys.retain(|x| x.0 < to - 1.0);
        keys.push((to, b.locals[i].rot, Interp::Ease));
        crate::face::write(doc, doc.bones[i].id, Channel::Rot, from, to, &keys);
        did.push(if role == Role::Head { "head" } else { "chest" });
    }
    if !hands { return did; }
    // الإيدين: عضد وساعد لكل جهة
    let arms: Vec<(usize, usize)> = [(Role::ArmL, Role::ForeL), (Role::ArmR, Role::ForeR)].iter().filter_map(|(x, y)| {
        let u = rs.iter().position(|r| r == x)?; let f = rs.iter().position(|r| r == y)?;
        (ancestors(doc, f).contains(&u) && free(doc, u) && free(doc, f)).then_some((u, f))
    }).collect();
    if arms.is_empty() { return did; }
    let ik: Vec<Id> = doc.ik_chains.iter().flat_map(|c| c.bones.iter().copied()).collect();
    let arms: Vec<_> = arms.into_iter().filter(|(u, f)| !ik.contains(&doc.bones[*u].id) && !ik.contains(&doc.bones[*f].id)).collect();
    // إيدين كلها على IK (مثل التمساح): يتحركون بأهدافهم، فماكو إشارة
    if arms.is_empty() || beats.is_empty() { return did; }
    let mid = rs.iter().position(|r| *r == Role::Chest).or_else(|| rs.iter().position(|r| *r == Role::Body)).map(|i| rest[i].tx);
    let len = |u: usize, f: usize| (rest[f].tx - rest[u].tx).hypot(rest[f].ty - rest[u].ty).max(1.0);
    // وضعية الإشارة: (عضد، ساعد) لكل إيد، بزوايا حقيقية من الرسمة
    let pose = |u: usize, f: usize, up: f32, fore: f32| -> (f32, f32) {
        // إيد بعيدة عن وسط الجسم تنفتح لبرا، والي يم الوسط (جانبي) لقدام
        let off = mid.map_or(0.0, |m| rest[u].tx - m);
        let side = if off.abs() > 0.3 * len(u, f) { off.signum() } else { dir };
        let lu = (rest[f].ty - rest[u].ty).atan2(rest[f].tx - rest[u].tx);
        let lf = rest[f].b.atan2(rest[f].a);
        let tu = crate::geom::wrap_angle(PI * 0.5 - side * up - lu);
        let tf = crate::geom::wrap_angle(PI * 0.5 - side * fore - lf);
        (doc.bones[u].rot + tu * sign[u], doc.bones[f].rot + crate::geom::wrap_angle(tf - tu) * sign[f])
    };
    let mut plan: Vec<Vec<(f32, f32, f32)>> = vec![vec![]; arms.len()];
    let (rise, fall) = ((fps * 0.33).round(), (fps * 0.42).round());
    let (mut at, mut turn) = (beats[0].max(from), 0usize);
    while at + rise + fall + fps * 0.3 < to {
        let hold = (fps * (0.45 + 0.6 * rnd())).round().min(to - at - rise - fall);
        let both = arms.len() == 2 && rnd() < 0.3;
        for (k, &(u, f)) in arms.iter().enumerate() {
            if !both && k != turn % arms.len() { continue; }
            let (up, fore) = (0.16 + 0.16 * rnd(), 1.5 + 0.55 * rnd());
            let (p, q) = (pose(u, f, up, fore), pose(u, f, up + 0.05, fore - 0.22));
            let (ru, rf) = (a.locals[u].rot, a.locals[f].rot);
            plan[k].push((at, ru, rf));
            plan[k].push((at + rise, p.0, p.1));
            plan[k].push((at + rise + (hold * 0.45).round(), q.0, q.1));
            plan[k].push((at + rise + hold, p.0, p.1));
            plan[k].push((at + rise + hold + fall, ru, rf));
        }
        turn += 1;
        // الإشارة الجاية تبدي ويا أول مقطع مشدد بعد ما ترجع الإيد
        let done = at + rise + hold + fall * if both { 1.0 } else { 0.5 };
        at = beats.iter().copied().find(|b| *b >= done).unwrap_or(f32::MAX);
        // نفس الإيد ما تبدي قبل ما ترجع
        if arms.len() == 1 || both { at = at.max(done); }
        if at.is_finite() { let k = turn % arms.len(); if let Some(l) = plan[k].last() { at = at.max(l.0 + 1.0); } }
    }
    for (k, &(u, f)) in arms.iter().enumerate() {
        if plan[k].is_empty() { continue; }
        // إيد ترتفع بالاثنين وهي بعدها نازلة من قبل: ناخذ بالوقت الجديد بس
        let mut p = plan[k].clone(); let mut last = -1.0; p.retain(|x| { let ok = x.0 > last; if ok { last = x.0; } ok });
        for (i, w) in [(u, 1), (f, 2)] {
            let mut keys: Vec<(f32, f32, Interp)> = p.iter().map(|x| (x.0.round(), if w == 1 { x.1 } else { x.2 }, Interp::Ease)).filter(|x| x.0 < to).collect();
            keys.push((to, b.locals[i].rot, Interp::Ease));
            crate::face::write(doc, doc.bones[i].id, Channel::Rot, from, to, &keys);
        }
        if !did.contains(&"hands") { did.push("hands"); }
    }
    did
}

pub(crate) fn base_world(doc: &Document) -> Vec<crate::geom::Affine> { crate::rig::world(doc, &base_locals(doc)) }

fn base_locals(doc: &Document) -> Vec<crate::anim::Local> {
    let mut l = crate::rig::rest_locals(doc);
    let ev = crate::anim::evaluate_keys(doc, 0.0);
    for (i, b) in doc.bones.iter().enumerate() {
        let has = |ch: Channel| doc.tracks.iter().any(|t| t.target == Target::Bone(b.id) && t.channel == ch && !t.keys.is_empty());
        if has(Channel::Sx) {
            // عظمة مقلوبة بسلسلة IK: الـIK هو الي چان يعوّض القلب بالدوران. الوضع هنا دورانه الأصلي، فالقلب بدونه يرفع الرجل للسما
            let undone = ev.locals[i].sx * b.sx < 0.0 && doc.ik_chains.iter().any(|c| c.bones.contains(&b.id));
            l[i].sx = if undone { -ev.locals[i].sx } else { ev.locals[i].sx };
        }
        if has(Channel::Sy) { l[i].sy = ev.locals[i].sy; }
    }
    l
}

/// عظام الأطراف (إيدين ورجلين) بدون الجذر.
pub(crate) fn limb_bones(doc: &Document, rs: &[Role]) -> Vec<usize> {
    let root = root_of(doc, rs);
    (0..rs.len()).filter(|&i| i != root && LIMBS.iter().any(|l| l.0 == rs[i] || l.1 == rs[i])).collect()
}

/// ملفات موهو تقلب عظمة الفخذ أو العضد بنص المشهد (الشخصية تلتفت). الحركة الجديدة محسوبة على وضع الأساس،
/// فطول ما هي شغالة العظمة تبقى على جهتها، وبعدها ترجع مثل ما جانت. الحجم نفسه ما ينمس.
pub(crate) fn steady_sides(doc: &mut Document, bones: &[usize], from: f32, to: f32) {
    let base = base_locals(doc);
    let at = |f: f32| crate::anim::evaluate_keys(doc, f).locals;
    let (before, start, after) = (at((from - 1.0).max(0.0)), at(from), at(to + 1.0));
    let last = doc.frames as f32 - 1.0;
    for &i in bones {
        let id = doc.bones[i].id;
        for ch in [Channel::Sx, Channel::Sy] {
            let v = |l: &[crate::anim::Local]| if ch == Channel::Sx { l[i].sx } else { l[i].sy };
            let side = if v(&base) < 0.0 { -1.0 } else { 1.0 };
            let Some(t) = doc.tracks.iter_mut().find(|t| t.target == Target::Bone(id) && t.channel == ch) else { continue };
            let inside = |k: &Key| k.frame > from - 0.5 && k.frame < to + 0.5;
            if v(&start) * side >= 0.0 && !t.keys.iter().any(|k| inside(k) && k.value * side < 0.0) { continue; }
            for k in t.keys.iter_mut().filter(|k| inside(k)) { k.value = k.value.abs() * side; }
            let mut put = |f: f32, value: f32| if f >= 0.0 && !t.keys.iter().any(|k| (k.frame - f).abs() < 0.5) { t.keys.push(Key { frame: f, value, interp: Interp::Linear }); };
            put(from - 1.0, v(&before)); put(from, v(&start).abs() * side);
            let end = t.keys.iter().filter(|k| inside(k)).max_by(|a, b| a.frame.total_cmp(&b.frame)).map_or(side, |k| k.value);
            let mut put = |f: f32, value: f32| if !t.keys.iter().any(|k| (k.frame - f).abs() < 0.5) { t.keys.push(Key { frame: f, value, interp: Interp::Linear }); };
            put(to, end);
            if to + 1.0 <= last { put(to + 1.0, v(&after)); }
            t.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
        }
    }
}

/// حدود رسم الراس (وكلشي راكب عليه: شعر، قبعة) بوضع الأساس.
fn head_box(doc: &Document, head: usize, rest: &[crate::geom::Affine]) -> [f32; 4] {
    let mine: std::collections::BTreeSet<Id> = (0..doc.bones.len()).filter(|&i| i == head || ancestors(doc, i).contains(&head)).map(|i| doc.bones[i].id).collect();
    let mut d = doc.clone();
    d.tracks.retain(|t| matches!(t.target, Target::Bone(_)) && matches!(t.channel, Channel::Sx | Channel::Sy));
    d.fx.clear();
    let mut o = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let ctx = crate::render::frame_ctx(&d, 0.0);
    for (li, l) in d.layers.iter().enumerate() {
        let inf = crate::intel::layer_influence(l).0;
        if !l.visible || inf.is_empty() || !inf.iter().all(|b| mine.contains(b)) { continue; }
        for p in crate::render::layer_shapes(&d, &ctx, li, 0, None).into_iter().flatten() { o = [o[0].min(p.0), o[1].min(p.1), o[2].max(p.0), o[3].max(p.1)]; }
    }
    if o[0] > o[2] {
        let (a, b) = (rest[head].apply(0.0, 0.0), rest[head].apply(doc.bones[head].length, 0.0));
        let w = (a.0 - b.0).hypot(a.1 - b.1) * 0.5;
        o = [a.0.min(b.0) - w, a.1.min(b.1), a.0.max(b.0) + w, a.1.max(b.1)];
    }
    o
}

/// إيد التلويح: (العضد، الساعد، دوران العضد، دوران الساعد). نجرب الإيدين والزوايا على الهيكل نفسه ونختار وضعية
/// كفها مرفوع جنب الراس ومبيّن (مو ورا الراس أو القبعة)، والساعد لفوق، وداخل اللوحة. زاوية ثابتة ما تصلح: وضع الإيد
/// بالرسم الأصلي يختلف من شخصية لشخصية.
fn wave_arm(doc: &Document, rs: &[Role]) -> Option<(usize, usize, f32, f32)> {
    let find = |r: Role| rs.iter().position(|x| *x == r);
    let head = find(Role::Head)?;
    let base = base_locals(doc);
    let rest = crate::rig::world(doc, &base);
    let hb = head_box(doc, head, &rest);
    let cy = (hb[1] + hb[3]) * 0.5;
    let neck_x = rest[head].tx;
    let mut best: Option<(f32, (usize, usize, f32, f32))> = None;
    for (up, lo, cost0) in [(Role::ArmR, Role::ForeR, 0.0), (Role::ArmL, Role::ForeL, 0.2)] {
        let (Some(u), Some(f)) = (find(up), find(lo)) else { continue };
        if !ancestors(doc, f).contains(&u) { continue; }
        // الكف: أبعد طرف عظمة بعد الساعد
        let (ex, ey) = (rest[f].tx, rest[f].ty);
        let hand = (0..doc.bones.len()).filter(|&i| i == f || ancestors(doc, i).contains(&f)).max_by(|&a, &b| {
            let d = |i: usize| { let (x, y) = rest[i].apply(doc.bones[i].length, 0.0); (x - ex).hypot(y - ey) };
            d(a).fcmp(&d(b))
        })?;
        let tip = |w: &[crate::geom::Affine]| w[hand].apply(doc.bones[hand].length, 0.0);
        let h0 = tip(&rest);
        let (l1, l2) = ((rest[u].tx - ex).hypot(rest[u].ty - ey), (h0.0 - ex).hypot(h0.1 - ey));
        let len = (l1 + l2).max(1.0);
        let side = if (rest[u].tx - neck_x).abs() > len * 0.08 { (rest[u].tx - neck_x).signum() } else { 0.0 };
        for i in -16..=16 {
            for j in -13..=13 {
                let (du, df) = (i as f32 * 0.18, j as f32 * 0.18);
                let mut l = base.clone();
                l[u].rot += du; l[f].rot += df;
                let w = crate::rig::world(doc, &l);
                let (hx, hy) = tip(&w);
                let (kx, ky) = (w[f].tx, w[f].ty);
                let out = (hb[0] - hx).max(hx - hb[2]);
                let elbow_in = kx > hb[0] && kx < hb[2] && ky > hb[1] && ky < hb[3];
                let a1 = (ky - w[u].ty).atan2(kx - w[u].tx);
                let a2 = (hy - ky).atan2(hx - kx);
                let bend = crate::geom::wrap_angle(a2 - a1).abs();
                let off = (-hx).max(hx - doc.width as f32).max(-hy).max(0.0);
                let c = cost0
                    + 3.0 * ((0.12 * len - out) / len).max(0.0)
                    + 0.8 * (hy - cy).abs() / len
                    + 0.5 * crate::geom::wrap_angle(a2 + PI * 0.5).abs()
                    + if elbow_in { 0.6 } else { 0.0 }
                    + 2.0 * (bend - 2.1).max(0.0)
                    + if side != 0.0 && (hx - neck_x) * side < 0.0 { 2.5 } else { 0.0 }
                    + 3.0 * off / len
                    + 0.08 * (du.abs() + df.abs());
                if best.map_or(true, |b| c < b.0) { best = Some((c, (u, f, du, df))); }
            }
        }
    }
    best.map(|b| b.1)
}

/// رجلين شخصية واقفة (بدون الحيوانات)، من يسار الشاشة ليمينها.
pub(crate) fn two_legs(doc: &Document) -> Vec<Leg> {
    let rs = roles(doc);
    let rest = base_world(doc);
    let mut v: Vec<Leg> = legs(doc, &rs).into_iter().filter(|l| matches!(rs[l.thigh], Role::ThighL | Role::ThighR) && l.shin.is_some()).collect();
    v.sort_by(|a, b| rest[a.thigh].tx.total_cmp(&rest[b.thigh].tx));
    v
}

/// القطع المنفصلة عن طرفها (قدم على عظمة وحدها) وآخر عظمة تلحقها.
pub(crate) fn loose_ends(doc: &Document) -> Vec<(usize, usize)> { satellites(doc, &roles(doc)) }

/// أهداف IK لسلاسل بيها وحدة من هالعظام: (الهدف، آخر عظمة بالسلسلة).
pub(crate) fn pins_of(doc: &Document, bones: &[Id]) -> Vec<(usize, usize)> {
    doc.fx.iter().filter_map(|f| match f {
        crate::fx::Fx::IkPin { chain, target, .. } => {
            let c = doc.ik_chains.iter().find(|c| c.id == *chain)?;
            c.bones.iter().any(|b| bones.contains(b)).then_some((doc.bone_index(*target)?, doc.bone_index(*c.bones.last()?)?))
        }
        _ => None,
    }).collect()
}

fn legs(doc: &Document, rs: &[Role]) -> Vec<Leg> {
    let rest = base_world(doc);
    let bottom = char_bounds(doc, -1.0).map(|b| b[3]);
    let pairs = [(Role::ThighL, Role::ShinL), (Role::ThighR, Role::ShinR), (Role::FThighL, Role::FShinL), (Role::FThighR, Role::FShinR), (Role::BThighL, Role::BShinL), (Role::BThighR, Role::BShinR)];
    let mut out = vec![];
    for (t, sh) in pairs {
        let Some(ti) = rs.iter().position(|r| *r == t) else { continue };
        let si = rs.iter().position(|r| *r == sh);
        let (hx, hy) = rest[ti].apply(0.0, 0.0);
        let seg = si.unwrap_or(ti);
        let (sx, sy) = rest[seg].apply(0.0, 0.0);
        let tip = rest[seg].apply(doc.bones[seg].length, 0.0);
        let by = bottom.unwrap_or(tip.1).max(tip.1).max(sy);
        // القدم تحت مفصل آخر عظمة (أو طرفها إذا العظمة نازلة)، بمستوى الأرض
        let fx = if (tip.1 - sy) > (tip.0 - sx).abs() { tip.0 } else { sx };
        let local = rest[seg].invert().map(|m| m.apply(fx, by)).unwrap_or((doc.bones[seg].length, 0.0));
        out.push(Leg { thigh: ti, shin: si, len: (by - hy).max(doc.bones[ti].length + si.map_or(0.0, |s| doc.bones[s].length)), seg, local });
    }
    out
}

/// نقاط القدمين المرسومة بإطار معين (للفحص).
pub fn foot_points(doc: &Document, w: &[crate::geom::Affine]) -> Vec<[f32; 2]> {
    let rs = roles(doc);
    legs(doc, &rs).iter().map(|l| l.foot(w)).collect()
}

pub fn list() -> Vec<(&'static str, &'static str)> { PRESETS.to_vec() }

/// كل حركة تبدي من حيث خلصت الي قبلها: مفتاح «ثبات» قبل البداية بإطار، حتى ما ينخلط ما بين حركتين بالاستيفاء.
/// العظام الي توقفت وهي بعدها تتحرك (نص خطوة): آخر مفتاحين متقاربين ومختلفين. وضعية ثابتة (قاعد) ما تنحسب.
fn stopped_moving(doc: &Document, from: f32) -> std::collections::HashSet<Id> {
    doc.tracks.iter().filter_map(|t| {
        let Target::Bone(id) = t.target else { return None };
        if !matches!(t.channel, Channel::Rot | Channel::Y) { return None; }
        let mut before: Vec<Key> = t.keys.iter().filter(|k| k.frame < from - 1e-3).copied().collect();
        // مفاتيح «ثبات» بعد نهاية الحركة ما تنحسب
        while before.len() > 2 && before[before.len() - 1].frame - before[before.len() - 2].frame > 6.0 && (before[before.len() - 1].value - before[before.len() - 2].value).abs() < 1e-4 { before.pop(); }
        let n = before.len();
        (n >= 4 && before[n - 1].frame - before[n - 4].frame <= 24.0 && before[n - 4..].windows(2).any(|w| (w[1].value - w[0].value).abs() > 1e-3)).then_some(id)
    }).collect()
}

/// الحركة المتكررة (cycle) تعيد كل مفاتيح العظمة، فأي حركة جديدة فوقها راح تنعاد وياها وتخرب الي قبلها.
/// نفرد التكرار لمفاتيح عادية بطول المشهد: نفس الشكل بالضبط، وبعدها تنكتب الحركة الجديدة بمكانها بس.
pub(crate) fn unroll(doc: &mut Document, only: impl Fn(Id) -> bool) {
    let turn: Vec<Target> = doc.cycles.iter().filter(|t| matches!(t, Target::Bone(b) if only(*b))).copied().collect();
    let last = doc.frames as f32 - 1.0;
    for tg in turn {
        let (mut a, mut b) = (f32::MAX, f32::MIN);
        for t in doc.tracks.iter().filter(|t| t.target == tg) { if let (Some(f), Some(l)) = (t.keys.first(), t.keys.last()) { a = a.min(f.frame); b = b.max(l.frame); } }
        doc.cycles.retain(|t| *t != tg);
        let len = b - a;
        if len < 1.0 { continue; }
        for t in doc.tracks.iter_mut().filter(|t| t.target == tg && !t.keys.is_empty()) {
            let angular = t.channel == Channel::Rot;
            let (first, end) = (t.keys[0], *t.keys.last().unwrap());
            if first.frame > a { t.keys.insert(0, Key { frame: a, value: first.value, interp: Interp::Linear }); }
            if end.frame < b { t.keys.push(Key { frame: b, value: end.value, interp: Interp::Linear }); }
            let one = t.keys.clone();
            // البداية غير النهاية = قفزة بين إطارين، مو انتقال ناعم
            let jump = (one[0].value - one[one.len() - 1].value).abs() > 1e-3 && len > 2.5;
            let on = |f: f32| Key { frame: f, value: crate::anim::sample(&one, f, angular).unwrap_or(one[0].value), interp: Interp::Linear };
            let mut at = b;
            while at < last && t.keys.len() < 200_000 {
                let put = |k: Key| Key { frame: k.frame - a + at, ..k };
                if jump {
                    // آخر إطار بالدورة الأولى قيمة النهاية، وبالباقيات قيمة البداية (مثل ما ينعرض بالتكرار)
                    if at > b { t.keys.push(put(one[0])); }
                    if !one.iter().any(|k| (k.frame - a - 1.0).abs() < 1e-3) { t.keys.push(put(on(a + 1.0))); }
                    t.keys.extend(one.iter().filter(|k| k.frame > a + 0.999 && k.frame < b - 1.001).map(|k| put(*k)));
                    t.keys.push(put(on(b - 1.0)));
                } else {
                    if let Some(k) = t.keys.last_mut() { k.interp = one[0].interp; }
                    t.keys.extend(one.iter().filter(|k| k.frame > a).map(|k| put(*k)));
                }
                at += len;
            }
        }
    }
}

/// يحط مفتاح عند إطار بدون ما يغير شكل المنحنى الي قبله: المقطع الناعم إذا انگص يتغير شكله، فينكتب إطار إطار.
pub(crate) fn cut_at(keys: &mut Vec<Key>, at: f32, angular: bool) {
    let Some(pi) = keys.iter().rposition(|k| k.frame <= at + 1e-3) else { return };
    let p = keys[pi];
    if pi + 1 >= keys.len() || (p.frame - at).abs() <= 1e-3 { return; }
    let soft = !matches!(p.interp, Interp::Linear | Interp::Step);
    let mut fs = vec![at];
    if soft { let mut f = p.frame.floor() + 1.0; while f < at - 1e-3 { fs.push(f); f += 1.0; } }
    let new: Vec<Key> = fs.into_iter().filter_map(|f| Some(Key { frame: f, value: crate::anim::sample(keys, f, angular)?, interp: Interp::Linear })).collect();
    if soft { keys[pi].interp = Interp::Linear; }
    keys.extend(new);
    keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
}

fn hold_before(doc: &mut Document, from: f32) {
    if from < 1.0 { return; }
    let at = from - 1.0;
    // بعد حركة كتبناها إحنا: تبقى واگفة لحد الجديدة. أما حركة الملف أو المستخدم فتبقى مثل ما هي بالضبط لحد آخر إطار
    let ours = moves(doc);
    for t in doc.tracks.iter_mut() {
        if !matches!(t.target, Target::Bone(_)) { continue; }
        let Some(pi) = t.keys.iter().rposition(|k| k.frame <= at + 1e-3) else { continue };
        let p = t.keys[pi];
        if pi + 1 >= t.keys.len() || (p.frame - at).abs() <= 1e-3 { continue; }
        // المفتاح الي بعده جوه نفس حركتنا (الجديدة تبدي بنفس إطار نهايتها): الحركة لسه ماشية، فتنقص بمكانها وما توگف
        let next = t.keys[pi + 1].frame;
        if p.interp == Interp::Step || ours.iter().any(|m| p.frame > m[0] - 0.5 && p.frame < m[1] + 24.5) && !ours.iter().any(|m| p.frame > m[0] - 0.5 && next < m[1] + 0.5) {
            t.keys.push(Key { frame: at, value: p.value, interp: Interp::Linear });
        } else {
            cut_at(&mut t.keys, at, t.channel == Channel::Rot);
        }
        t.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
    }
}

/// عظمة ما جان إلها مفاتيح قريبة (هدف قدم مثلاً) وانكتبت من [from]: الإطار الي قبلها ياخذ وضعها القديم،
/// وإلا تطفر لمكانها الجديد من بداية المشهد.
fn keep_before(doc: &mut Document, kept: &[(Target, Channel, f32)], from: f32) {
    let at = from - 1.0;
    let bones: std::collections::HashMap<Id, usize> = doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    for ti in 0..doc.tracks.len() {
        let t = &doc.tracks[ti];
        let Target::Bone(id) = t.target else { continue };
        if from < 1.0 || t.keys.iter().any(|k| (k.frame - at).abs() < 0.5) || !t.keys.iter().any(|k| k.frame > at) { continue; }
        let old = kept.iter().find(|k| k.0 == t.target && k.1 == t.channel).map(|k| k.2);
        let Some(v) = old.or_else(|| rest_value(&doc.bones[*bones.get(&id)?], t.channel)) else { continue };
        let t = &mut doc.tracks[ti];
        t.keys.push(Key { frame: at, value: v, interp: Interp::Linear });
        t.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
    }
}

fn rest_value(b: &Bone, ch: Channel) -> Option<f32> {
    match ch { Channel::X => Some(b.x), Channel::Y => Some(b.y), Channel::Rot => Some(b.rot), Channel::Sx => Some(b.sx), Channel::Sy => Some(b.sy), _ => None }
}

/// قيمة المفاتيح نفسها (أو وضع العظمة إذا ماكو مفاتيح) بدون العظام الذكية والقيود: الي ينحفظ كمفتاح لازم يكون هي، وإلا القيد ينحسب مرتين.
pub(crate) fn raw_value(doc: &Document, i: usize, ch: Channel, f: f32) -> Option<f32> {
    doc.tracks.iter().find(|t| t.target == Target::Bone(doc.bones[i].id) && t.channel == ch)
        .and_then(|t| crate::anim::sample(&t.keys, f, ch == Channel::Rot)).or_else(|| rest_value(&doc.bones[i], ch))
}

/// مدايات الحركات الي كتبتها ريشة (جاهزة، وضعية، كاميرا)، محفوظة ويا المشروع.
fn moves(doc: &Document) -> Vec<[f32; 2]> { doc.meta.get("moves").and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default() }

pub(crate) fn note_move(doc: &mut Document, from: f32, to: f32) {
    let mut v = moves(doc);
    v.retain(|m| m[0] < from || m[1] > to);
    v.push([from, to]);
    if v.len() > 400 { v.remove(0); }
    doc.meta.insert("moves".into(), serde_json::to_string(&v).unwrap_or_default());
}

fn get(l: &crate::anim::Local, ch: Channel) -> Option<f32> {
    match ch { Channel::X => Some(l.x), Channel::Y => Some(l.y), Channel::Rot => Some(l.rot), Channel::Sx => Some(l.sx), Channel::Sy => Some(l.sy), _ => None }
}

type Moves = Vec<(f32, usize, Channel, f32)>;

/// صعود الدرج: كل قدم تنحط على درجة وتثبت عليها، والجسم يرتفع لما الرجل الواگفة تنفرد. الرجلين تنحسب بالمفصلين (IK) لكل إطار.
/// يرجع المفاتيح ودالة تأرجح الإيدين (-1..1).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn climb(doc: &Document, rs: &[Role], cur: &[crate::anim::Local], root_i: usize, root_sx: f32, want: f32, from: f32, to: f32, strength: f32, rep: &mut Report) -> Result<(Moves, Box<dyn Fn(f32) -> f32>), String> {
    let lg: Vec<Leg> = legs(doc, rs).into_iter().filter(|l| matches!(rs[l.thigh], Role::ThighL | Role::ThighR) && l.shin.is_some()).collect();
    if lg.len() != 2 || doc.bones[root_i].parent.is_some() { return Err("صعود الدرج يحتاج شخصية واگفة إلها رجلين بركبة".into()); }
    let mut base = base_locals(doc);
    base[root_i].x = cur[root_i].x; base[root_i].sx = root_sx;
    let w0 = crate::rig::world(doc, &base);
    let feet: Vec<[f32; 2]> = lg.iter().map(|l| l.foot(&w0)).collect();
    let ground = feet[0][1].max(feet[1][1]);
    let leg = lg[0].len.min(lg[1].len);
    let (h, d) = (leg * 0.26, leg * 0.5);
    let fps = doc.fps.max(1) as f32;
    // عدد الدرجات من المدة ومن مكان اللوحة
    let cx = (feet[0][0] + feet[1][0]) * 0.5;
    let (mut room_x, mut room_y) = (f32::MAX, f32::MAX);
    if let Some(b) = char_bounds(doc, (from - 1.0).max(0.0)) {
        room_x = if want > 0.0 { doc.width as f32 - b[2] } else { b[0] } - leg * 0.1;
        room_y = b[1] - 4.0;
    }
    let steps = ((to - from) / (fps * 0.65)).round().max(2.0) - 1.0;
    let n = steps.min((room_x / d).floor()).min((room_y / h).floor()).clamp(2.0, 12.0);
    // أول درجة تبدي قدام القدم الأمامية، والقدمين تلتم بنص الدرجة (الوقفة العريضة ما تطلع برا)
    let front = if want > 0.0 { feet[0][0].max(feet[1][0]) } else { feet[0][0].min(feet[1][0]) };
    let riser = front + want * leg * 0.14;
    let (h, d) = (h * (room_y / (n * h)).clamp(0.35, 1.0), d * ((room_x - (riser - cx).abs()) / (n * d)).clamp(0.55, 1.0));
    // مكان الدرجة i (صفر = الأرض) بين مكانين
    let along = move |i: f32, at0: f32, off: f32| { let on = |j: f32| riser + want * d * (j - 0.5) + off; if i >= 1.0 { on(i) } else { at0 + (on(1.0) - at0) * i.max(0.0) } };
    if n < steps { rep.warnings.push(format!("عدد الدرجات {} حسب مكان اللوحة", n)); }
    let sm = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    let total = n + 1.0;
    let time = move |fr: f32| ((fr - from) / (to - from).max(1.0) * total).clamp(0.0, total - 1e-4);
    // أول خطوة بالرجل البعيدة باتجاه الصعود
    let first = if (feet[0][0] - feet[1][0]) * want > 0.0 { 0 } else { 1 };
    let mut moves: Moves = vec![];
    let mut fr = from;
    while fr <= to + 1e-3 {
        let t = time(fr);
        let (k, q) = (t.floor(), t.fract());
        let q = if fr >= to - 1e-3 { 1.0 } else { q };
        // رقم الدرجة الي عليها كل قدم: القدم المتحركة تروح من k-1 إلى k+1
        let mut l = base.clone();
        let rise_i = (k - 1.0 + sm(q)).max(0.0).min(n);
        let go_i = (k - 0.5 + q).clamp(0.0, n);
        l[root_i].x = base[root_i].x + along(go_i, cx, 0.0) - cx;
        l[root_i].y = doc.bones[root_i].y - h * rise_i;
        let mut target = [[0.0f32; 2]; 2];
        for f in 0..2 {
            let swings = (k as usize + if f == first { 0 } else { 1 }) % 2 == 0;
            let (ix, iy) = if swings {
                let (a0, b0) = ((k - 1.0).max(0.0), (k + 1.0).min(n));
                (a0 + (b0 - a0) * sm((q - 0.12) / 0.8), a0 + (b0 - a0) * sm(q / 0.6) + 0.35 * ((q / 0.9).min(1.0) * PI).sin())
            } else { (k.min(n), k.min(n)) };
            target[f] = [along(ix, feet[f][0], ((feet[f][0] - cx) * 0.25).clamp(-d * 0.2, d * 0.2)), feet[f][1] - h * iy];
        }
        // الرجل الواگفة ما تنمد أكثر من طولها: الحوض ينزل بقد النقص حتى القدم تبقى ثابتة على درجتها
        let w = crate::rig::world(doc, &l);
        let drop = lg.iter().enumerate().filter(|(f, _)| (k as usize + if *f == first { 0 } else { 1 }) % 2 == 1).map(|(f, g)| {
            let (p0, p1, p2) = ((w[g.thigh].tx, w[g.thigh].ty), (w[g.shin.unwrap()].tx, w[g.shin.unwrap()].ty), g.foot(&w));
            let reach = ((p1.0 - p0.0).hypot(p1.1 - p0.1) + (p2[0] - p1.0).hypot(p2[1] - p1.1)) * 0.998;
            let dx = target[f][0] - p0.0;
            target[f][1] - p0.1 - (reach * reach - dx * dx).max(0.0).sqrt()
        }).fold(0.0f32, f32::max);
        l[root_i].y += drop.min(leg * 0.3);
        for (f, g) in lg.iter().enumerate() {
            let sh = g.shin.unwrap();
            let w = crate::rig::world(doc, &l);
            let (p0, p1, p2) = ((w[g.thigh].tx, w[g.thigh].ty), (w[sh].tx, w[sh].ty), g.foot(&w));
            let (l1, l2) = ((p1.0 - p0.0).hypot(p1.1 - p0.1), (p2[0] - p1.0).hypot(p2[1] - p1.1));
            let (tx, ty) = (target[f][0] - p0.0, target[f][1] - p0.1);
            let r = tx.hypot(ty).clamp((l1 - l2).abs() + 1.0, (l1 + l2) * 0.9995);
            let bend = ((l1 * l1 + r * r - l2 * l2) / (2.0 * l1 * r).max(1e-3)).clamp(-1.0, 1.0).acos();
            // الركبة لقدام: الفخذ يميل باتجاه الصعود
            let a1 = ty.atan2(tx) - want * bend;
            let d1 = crate::geom::wrap_angle(a1 - (p1.1 - p0.1).atan2(p1.0 - p0.0));
            l[g.thigh].rot += d1 * crate::rig::turn_sign(doc, &w, g.thigh);
            let w = crate::rig::world(doc, &l);
            let (p1, p2) = ((w[sh].tx, w[sh].ty), g.foot(&w));
            let d2 = crate::geom::wrap_angle((target[f][1] - p1.1).atan2(target[f][0] - p1.0) - (p2[1] - p1.1).atan2(p2[0] - p1.0));
            l[sh].rot += d2 * crate::rig::turn_sign(doc, &w, sh);
            moves.push((fr, g.thigh, Channel::Rot, l[g.thigh].rot));
            moves.push((fr, sh, Channel::Rot, l[sh].rot));
        }
        moves.push((fr, root_i, Channel::X, l[root_i].x));
        moves.push((fr, root_i, Channel::Y, l[root_i].y));
        fr += 1.0;
    }
    // حواف الدرج: القدم تنحط بنص الدرجة
    let x0 = riser;
    let mut edge = vec![[x0, ground]];
    for i in 1..=n as i32 {
        let y = ground - h * i as f32;
        edge.push([x0 + want * d * (i - 1) as f32, y]);
        edge.push([x0 + want * d * if i == n as i32 { i as f32 + 0.5 } else { i as f32 }, y]);
    }
    edge.push([edge.last().unwrap()[0], ground]);
    rep.stairs = edge;
    rep.distance = (along(n, cx, 0.0) - cx).abs();
    Ok((moves, Box::new(move |fr| (time(fr) * PI).sin())))
}

/// يرسم الدرج كطبقة عادية ورا الشخصية (المستخدم يكدر يلونها أو يحذفها).
pub fn draw_stairs(doc: &mut Document, edge: &[[f32; 2]]) {
    let (id, sid) = (doc.alloc(), doc.alloc());
    let mut l = Layer::new_draw(id, "درج");
    l.cells[0].strokes.push(Stroke { id: sid, color: 0xFF4A3B32, width: 3.0, brush: Brush::Pen, opacity: 1.0, points: edge.iter().map(|p| Pt { x: p[0], y: p[1], p: 1.0 }).collect(),
        fill: Some(0xFFB08968), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
    // تحت أول طبقة مربوطة بالعظام وفوق الخلفية
    let at = doc.layers.iter().position(|l| l.bone.is_some() || l.cells.iter().any(|c| c.strokes.iter().any(|s| s.skin.is_some()))).unwrap_or(doc.layers.len());
    doc.layers.insert(at, l);
}

/// الوقوع: يفقد توازنه، يوقع، ينط نطة صغيرة ويستقر على الأرض. الگومة: يرفع جسمه ويوگف مثل ما جان.
fn tumble(doc: &mut Document, a: &Args, from: f32, to: f32) -> Result<Report, String> {
    let face = rest_facing(doc);
    let ri = root_index(doc);
    let sx = crate::anim::evaluate_keys(doc, from).locals[ri].sx;
    let now = if sx * doc.bones[ri].sx < 0.0 { -face } else { face };
    let want = if a.direction != 0.0 { a.direction.signum() } else { now };
    let fps = doc.fps.max(1) as f32;
    // السقوط سريع مهما كانت المدة طويلة، والباقي يبقى على الأرض
    let span = (to - from).min(fps * if a.name == "fall" { 1.5 } else { 2.0 });
    let pb = |bone: &str, rot: f32| PoseBone { bone: bone.into(), rot: Some(rot), dx: None, dy: None, sx: None, sy: None };
    let limbs = |al: f32, fl: f32, lg: f32, sh: f32, head: f32| {
        // زوايا الأطراف مكتوبة لوجه يمين
        let m = face;
        vec![pb("arm_l", -al * m), pb("arm_r", -al * 0.7 * m), pb("forearm_l", -fl * m), pb("forearm_r", -fl * m), pb("leg_l", -lg * m), pb("leg_r", -lg * 0.55 * m), pb("shin_l", sh * m), pb("shin_r", sh * 0.6 * m), pb("head", head * m)]
    };
    let st = a.strength.clamp(0.4, 1.4);
    let script: Vec<(f32, f32, Vec<PoseBone>)> = if a.name == "fall" {
        vec![(0.0, -9.0, limbs(70.0 * st, 25.0, 6.0, 8.0, 6.0)), (0.22, -86.0, limbs(110.0 * st, 20.0, 38.0 * st, 25.0, -14.0)), (0.55, -78.0, limbs(80.0, 25.0, 22.0, 18.0, 8.0)), (0.72, -86.0, limbs(35.0, 12.0, 4.0, 6.0, 0.0))].into_iter().collect()
    } else {
        vec![(0.0, -58.0, limbs(-28.0, 18.0, 55.0, 75.0, 14.0)), (0.35, -16.0, limbs(38.0, 20.0, 62.0, 95.0, 6.0)), (0.7, 0.0, limbs(0.0, 0.0, 0.0, 0.0, 0.0))]
    };
    let root = doc.bones[ri].name.clone();
    let unique = doc.bones.iter().filter(|b| b.name.to_lowercase() == root.to_lowercase()).count() == 1;
    let mut rep = Report { preset: a.name.clone(), from, to, direction: want, ..Default::default() };
    let marks: Vec<f32> = script.iter().map(|s| (from + s.0 * span).round()).chain([(from + span).round()]).collect();
    // حركة الملف الأصلية لعظام الجسم توگف بهالمدة، وإلا ترجعه واگف بين مقاطع الوگوع
    let mut body: std::collections::HashSet<Id> = roles(doc).iter().enumerate().filter(|(i, r)| *i == ri || **r != Role::Other).map(|(i, _)| doc.bones[i].id).collect();
    // وأهداف أطرافها هم
    body.extend(doc.fx.iter().filter_map(|f| match f { crate::fx::Fx::IkPin { chain, target, .. } => doc.ik_chains.iter().find(|c| c.id == *chain).and_then(|c| doc.bone_index(*c.bones.first()?)).filter(|&i| ancestors(doc, i).contains(&ri)).map(|_| *target), _ => None }).collect::<Vec<_>>());
    let mine = |t: &Track| matches!(t.target, Target::Bone(b) if body.contains(&b));
    for t in doc.tracks.iter_mut().filter(|t| mine(t)) {
        if !t.keys.iter().any(|k| k.frame > from + 0.5 && k.frame < to + 0.5) { continue; }
        let Some(v) = crate::anim::sample(&t.keys, from, t.channel == Channel::Rot) else { continue };
        t.keys.retain(|k| k.frame < from - 0.5 || k.frame > to + 0.5);
        t.keys.push(Key { frame: from, value: v, interp: Interp::Linear });
        t.keys.push(Key { frame: to, value: v, interp: Interp::Linear });
        t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
    }
    // الگومة ترجع الجذر لزاويته من أقرب لفة
    for (k, (_, ang, mut bones)) in script.into_iter().enumerate() {
        let (f0, f1) = (marks[k], marks[k + 1]);
        if f1 <= f0 { continue; }
        let side = if a.name == "getup" { let r = crate::anim::evaluate_keys(doc, from).locals[ri].rot - doc.bones[ri].rot; if r.abs() > 0.2 { -r.signum() } else { want } } else { want };
        bones.push(pb(if unique { &root } else { "root" }, ang * side));
        let r = pose(doc, &PoseArgs { from: f0, to: f1, bones, back: false, ground: Some(true) })?;
        rep.keys += r.keys; rep.bones = rep.bones.max(r.bones);
        // تبقى على وضعها لحد نهاية المدة
        for t in doc.tracks.iter_mut().filter(|t| mine(t)) {
            if f1 >= to { break; }
            let Some(v) = crate::anim::sample(&t.keys, f1, t.channel == Channel::Rot) else { continue };
            if !t.keys.iter().any(|k| k.frame > f1 + 0.5 && k.frame < to + 0.5) { if t.keys.last().is_some_and(|k| k.frame > to) { t.keys.push(Key { frame: to, value: v, interp: Interp::Linear }); t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame)); } continue; }
            t.keys.retain(|k| k.frame < f1 + 0.5 || k.frame > to + 0.5);
            if !t.keys.iter().any(|k| (k.frame - f1).abs() < 0.5) { t.keys.push(Key { frame: f1, value: v, interp: Interp::Linear }); }
            t.keys.push(Key { frame: to, value: v, interp: Interp::Linear });
            t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
        }
    }
    Ok(rep)
}

/// (اتجاه الوجه بدون المراية، الاتجاه الي يبين على الشاشة)
pub(crate) fn facing_at(doc: &Document, from: f32) -> (f32, f32) {
    let ri = root_index(doc);
    let sx = crate::anim::evaluate_keys(doc, (from - 1.0).max(0.0)).locals[ri].sx;
    let now = if sx * doc.bones[ri].sx < 0.0 { -rest_facing(doc) } else { rest_facing(doc) };
    (now, now * crate::facing::side(doc, (from - 1.0).max(0.0)))
}

pub fn apply(doc: &mut Document, a: &Args) -> Result<Report, String> {
    if doc.bones.is_empty() || !PRESETS.iter().any(|p| p.0 == a.name) { return apply_drawn(doc, a); }
    let from = a.from.max(0.0).round();
    if a.to.min(doc.frames as f32 - 1.0).round() <= from { return apply_drawn(doc, a); }
    let (now, shown) = facing_at(doc, from);
    let want = if a.turn { -shown } else if a.direction != 0.0 { a.direction.signum() } else { shown };
    let mut r = crate::facing::directed(doc, from, now, want, |d, dir| apply_drawn(d, &Args { direction: dir, turn: false, ..a.clone() }))?;
    r.direction = want;
    Ok(r)
}

/// الحركة باتجاه الرسم (المراية تصير برا، شوف facing::directed).
fn apply_drawn(doc: &mut Document, a: &Args) -> Result<Report, String> {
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
    if matches!(a.name.as_str(), "fall" | "getup") { return tumble(doc, a, from, to); }
    let rs = roles(doc);
    let fps = doc.fps.max(1) as f32;
    let st = if a.strength > 0.0 { a.strength } else { 1.0 };
    let mut rep = Report { preset: a.name.clone(), from, to, ..Default::default() };

    // اتجاه الوجه: الرأس قدام الجذر؟
    let rest = base_world(doc);
    let find = |r: Role| rs.iter().position(|x| *x == r);
    let root_i = root_of(doc, &rs);
    // اتجاه الوجه الأصلي (بالرسم) والحالي (بعد أي استدارة سابقة بمقياس الجذر السالب)
    let face = rest_facing(doc);
    let moving = if from > 0.5 { stopped_moving(doc, from) } else { Default::default() };
    steady_sides(doc, &limb_bones(doc, &rs), from, to);
    unroll(doc, |_| true);
    hold_before(doc, from);
    let kept: Vec<(Target, Channel, f32)> = doc.tracks.iter().filter_map(|t| Some((t.target, t.channel, crate::anim::sample(&t.keys, from - 1.0, t.channel == Channel::Rot)?))).collect();
    let cur = crate::anim::evaluate_keys(doc, (from - 1.0).max(0.0));
    // الحجم الحالي للشخصية (مفتاح المقياس إذا موجود)، مو قيمة العظمة الخام: بعض الملفات تخزن حجم الرسم كمفتاح
    let base_sx = doc.bones[root_i].sx.signum() * cur.locals[root_i].sx.abs().max(1e-4);
    let flipped_now = cur.locals[root_i].sx * base_sx < 0.0;
    let facing_now = if flipped_now { -face } else { face };
    let want = if a.turn { -facing_now } else if a.direction != 0.0 { a.direction.signum() } else { facing_now };
    let root_sx = if want == face { base_sx } else { -base_sx };
    // الأطراف تتحسب بالاتجاه الأصلي؛ الانعكاس يجي من مقياس الجذر
    let dir = face;
    rep.direction = want;
    let quad = rs.iter().any(|r| matches!(r, Role::FThighL | Role::FThighR | Role::BThighL | Role::BThighR));
    let has_legs = quad || rs.iter().any(|r| matches!(r, Role::ThighL | Role::ThighR));
    let run = a.name == "run";
    let cycle = if a.cycle > 0.0 { a.cycle } else {
        match a.name.as_str() { "run" => fps * 0.6, "walk" | "walk_in_place" => fps * 1.0, "jump" => fps * 1.2, "wave" => fps * 0.8,
            "idle" => fps * 3.0, "dance" => fps * 1.0, "nod" => fps * 1.0, "tail_wag" => fps * 0.5, "flap" => fps * 0.4, _ => fps * 0.8 }
    };
    // الحركة الي بمكانها تخلص بدورات كاملة (القفزة تنتهي بهبوط مو بالهوا، والتكرار ما ينقطع)
    let cycle = if a.cycle > 0.0 || matches!(a.name.as_str(), "walk" | "run") { cycle } else { (to - from) / ((to - from) / cycle).round().max(1.0) };
    if matches!(a.name.as_str(), "walk" | "run" | "walk_in_place") && !has_legs {
        rep.warnings.push("ما لقيت عظام رجلين: الشخصية راح تنزلق وتنطّ بدون خطوات".into());
    }

    // طول الخطوة من طول الرجل
    // طول الرجل المرسومة (من الورك لأوطى نقطة بالرسم)، مو طول العظام بس: عظام سباين/موهو ممكن تكون قصيرة والرسمة أطول
    let leg_len: f32 = legs(doc, &rs).first().map(|l| l.len).unwrap_or(0.0).max(40.0);
    let cycles = (to - from) / cycle;
    let mut distance = if a.distance >= 0.0 { a.distance } else { leg_len * if run { 2.2 } else { 1.1 } * cycles };
    let root = &doc.bones[root_i];
    // تكمل من مكان الشخصية الحالي (نهاية الحركة الي قبلها)، مو من مكان الرسم الأصلي
    let (mut x0, y0) = (cur.locals[root_i].x, root.y);
    let cur_y = cur.locals[root_i].y;
    let cur_rot = cur.locals[root_i].rot;
    if a.across && matches!(a.name.as_str(), "walk" | "run") && root.parent.is_none() {
        // من حافة اللوحة للحافة الثانية: الرسمة كلها تبقى داخل اللوحة (حدودها الفعلية، مو العظام)
        let w = doc.width as f32;
        let wx = cur.locals[root_i].x;
        let (mut l, mut r) = match char_bounds(doc, from) {
            Some(b) => (wx - b[0], b[2] - wx),
            None => { let s = rest.iter().map(|m| (m.tx - rest[root_i].tx).abs()).fold(0.0, f32::max) + 40.0; (s, s) }
        };
        if want != facing_now { std::mem::swap(&mut l, &mut r); }
        // هامش لتأرجح الإيدين والذيل أثناء المشي (الحدود محسوبة على وضعية البداية)
        let m = 16.0 + (l + r) * 0.12;
        let (lo, hi) = (l + m, w - r - m);
        let ex = if want > 0.0 { hi } else { lo };
        // يبدي من مكانه إذا بعد قدامه مسافة زينة، وإلا من الحافة الثانية
        let here = wx.clamp(lo.min(hi), hi.max(lo));
        let sx = if !a.from_edge && (ex - here).abs() >= w * 0.25 { here } else if want > 0.0 { lo } else { hi };
        x0 = sx;
        distance = (ex - sx).abs();
        if (ex - sx) * want < 0.0 { distance = 0.0; }
    }
    // مسافة تلقائية (ما طلبها المستخدم): الشخصية توقف قبل حافة اللوحة وما تختفي
    if a.distance < 0.0 && !a.across && matches!(a.name.as_str(), "walk" | "run") && root.parent.is_none() {
        if let Some(b) = char_bounds(doc, (from - 1.0).max(0.0)) {
            let w = doc.width as f32;
            let m = 8.0 + (b[2] - b[0]) * 0.12;
            if b[0] > -1.0 && b[2] < w + 1.0 && b[2] - b[0] < w * 0.9 {
                let room = if want > 0.0 { w - m - b[2] } else { b[0] - m }.max(0.0);
                if room < distance { distance = room; rep.warnings.push("المسافة تقصّرت حتى الشخصية تبقى داخل اللوحة".into()); }
            }
        }
    }
    rep.distance = if matches!(a.name.as_str(), "walk" | "run") { distance } else { 0.0 };
    // طول الخطوة الطبيعي للرجل: الدورة تنحسب من المسافة المقطوعة (مو من الوقت) حتى القدم ما تنزلق
    let stride = leg_len * if run { 2.2 } else { 1.1 };
    let travel = matches!(a.name.as_str(), "walk" | "run") && distance > 1.0 && has_legs;
    let mut cycle = cycle;
    if travel && a.cycle <= 0.0 {
        let n = (distance / stride).max(0.5);
        let c = (to - from) / n;
        let (mut lo, hi) = if run { (fps * 0.35, fps * 0.9) } else { (fps * 0.6, fps * 1.6) };
        // مشي أسرع من الطبيعي (شخصية صغيرة تعبر مسافة طويلة): خطوات أسرع (هرولة) بدل ما القدم تنزلق
        if !run && c < lo {
            lo = fps * 0.2;
            rep.warnings.push("المسافة طويلة على المدة: صارت الخطوات أسرع (هرولة) حتى القدم تبقى ثابتة".into());
        }
        if c < lo || c > hi {
            rep.warnings.push(format!("المسافة على المدة تحتاج سرعة {} من الطبيعي: الخطوة راح تطول أو تقصر شوية", if c < lo { "أكثر" } else { "أقل" }));
        }
        cycle = c.clamp(lo, hi);
    }
    rep.cycle = cycle;
    let ease = a.ease.as_str();
    let total_cycles = (to - from) / cycle;
    // مرحلة الدورة من المسافة المقطوعة فعلاً (ويا منحنى السرعة) حتى خطوات الرجل تطابق تقدم الجسم
    let phase_at = |fr: f32| -> f32 {
        let u = if to > from { (fr - from) / (to - from) } else { 0.0 };
        if travel { ease_curve(ease, u) * total_cycles } else { (fr - from) / cycle }
    };

    let climb = if a.name == "stairs" { Some(climb(doc, &rs, &cur.locals, root_i, root_sx, want, from, to, a.strength, &mut rep)?) } else { None };
    // رفع الذراع: من الكدام كل إيد ترتفع لجهتها، ومن الجنب الثنتين لقدام
    let lift: Vec<f32> = (0..rs.len()).map(|i| {
        let (Role::ArmL | Role::ArmR, Some(h)) = (rs[i], find(Role::Head)) else { return -dir };
        let off = rest[i].tx - rest[h].tx;
        if off.abs() > doc.bones[i].length * 0.3 { -off.signum() * crate::rig::turn_sign(doc, &rest, i) } else { -dir }
    }).collect();
    let fore_lift = |i: usize| ancestors(doc, i).into_iter().find(|&k| matches!(rs[k], Role::ArmL | Role::ArmR)).map_or(-dir, |k| lift[k]);
    let fore: Vec<f32> = (0..rs.len()).map(fore_lift).collect();
    // الانحناء بالصدر بس؛ إذا ماكو صدر فأول عظمة جسم ما تحمل الرجلين
    let bend_at = find(Role::Chest).or_else(|| (0..rs.len()).find(|&i| rs[i] == Role::Body && i != root_i && !(0..rs.len()).any(|k| matches!(rs[k], Role::ThighL | Role::ThighR) && ancestors(doc, k).contains(&i))));

    // نحذف مفاتيح العظام المتأثرة داخل المدى حتى ما تتعارض
    let affected: Vec<usize> = (0..doc.bones.len()).filter(|&i| rs[i] != Role::Other || i == root_i).collect();
    let limb_set = limb_bones(doc, &rs);
    let (at_from, at_after) = (crate::anim::evaluate_keys(doc, from), crate::anim::evaluate_keys(doc, to + 1.0));
    for t in doc.tracks.iter_mut() {
        if let Target::Bone(id) = t.target {
            if let Some(i) = doc.bones.iter().position(|b| b.id == id) {
                if affected.contains(&i) {
                    let had = t.keys.iter().any(|k| k.frame >= from - 0.5 && k.frame <= to + 0.5);
                    t.keys.retain(|k| k.frame < from - 0.5 || k.frame > to + 0.5);
                    // المقياس (حجم الرسمة) يبقى مثل ما جان: بعض الملفات تخزن حجم الشخصية كمفتاح، والحركة ما لازم تكبرها أو تصغرها
                    if had && matches!(t.channel, Channel::Sx | Channel::Sy) {
                        let now = if limb_set.contains(&i) { &at_from.locals[i] } else { &cur.locals[i] };
                        if let (Some(v), Some(next)) = (get(now, t.channel), get(&at_after.locals[i], t.channel)) {
                            t.keys.push(Key { frame: from, value: v, interp: Interp::Linear });
                            // الي بعد الحركة يبقى مثل ما جان، والحجم ما يزحف شوية شوية بيناتهم
                            if (next - v).abs() > 1e-4 && to + 1.0 <= doc.frames as f32 - 1.0 {
                                t.keys.push(Key { frame: to, value: v, interp: Interp::Linear });
                                if !t.keys.iter().any(|k| (k.frame - to - 1.0).abs() < 0.5) { t.keys.push(Key { frame: to + 1.0, value: next, interp: Interp::Linear }); }
                            }
                            t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
                        }
                    }
                }
            }
        }
    }
    doc.tracks.retain(|t| !t.keys.is_empty());

    // المشي عبر اللوحة: مفتاح بكل إطار حتى القدم الواقفة تبقى ثابتة (بين المفاتيح الاستيفاء الخطي يرجّف القدم)
    let step = if travel || matches!(a.name.as_str(), "sit" | "stairs" | "pickup" | "dance") { 1.0 } else { (cycle / 8.0).max(1.0).round() };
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
            None => {
                // قناة ما جان بيها حركة: قبل بداية الحركة تبقى على قيمتها الثابتة
                let l = cur.locals[bi];
                let before = match ch { Channel::X => l.x, Channel::Y => l.y, Channel::Rot => l.rot, Channel::Sx => l.sx, Channel::Sy => l.sy, _ => v };
                let keys = if from > 0.5 { vec![Key { frame: 0.0, value: before, interp: Interp::Linear }, Key { frame: from - 1.0, value: before, interp: Interp::Linear }] } else { vec![] };
                doc.tracks.push(Track { target: Target::Bone(id), channel: ch, keys });
                doc.tracks.last_mut().unwrap()
            }
        };
        t.keys.retain(|k| (k.frame - frame).abs() > 1e-3);
        t.keys.push(Key { frame, value: v, interp: Interp::Linear });
        t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
        keys += 1;
        touched.insert(bi);
    };

    // الاستدارة: مقياس الجذر يتبدل فوراً ببداية الحركة ويبقى بعدها
    if (root_sx - cur.locals[root_i].sx).abs() > 1e-4 || doc.tracks.iter().any(|t| t.target == Target::Bone(doc.bones[root_i].id) && t.channel == Channel::Sx) {
        let id = doc.bones[root_i].id;
        let t = match doc.tracks.iter_mut().position(|t| t.target == Target::Bone(id) && t.channel == Channel::Sx) {
            Some(i) => &mut doc.tracks[i],
            None => { doc.tracks.push(Track { target: Target::Bone(id), channel: Channel::Sx, keys: vec![] }); doc.tracks.last_mut().unwrap() }
        };
        t.keys.retain(|k| (k.frame - from).abs() > 1e-3);
        // الاتجاه قبل الاستدارة يبقى مثل ما جان
        if from > 0.5 && !t.keys.iter().any(|k| k.frame < from - 1e-3) {
            t.keys.push(Key { frame: 0.0, value: cur.locals[root_i].sx, interp: Interp::Step });
        }
        t.keys.push(Key { frame: from, value: root_sx, interp: Interp::Step });
        t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
    }
    // إذا الشخصية جانت نايمة/مايلة من وضعية قبلها: تكوم بنص ثانية قبل ما تبدي
    let rise = (fps * 0.5).min((to - from) * 0.3);
    let stand_up = (cur_rot - doc.bones[root_i].rot).abs() > 0.05 || (cur_y - y0).abs() > 2.0;
    let root_rot_rest = doc.bones[root_i].rot;
    let name = a.name.as_str();
    // ارتفاع القفزة: واضح بس الراس يبقى داخل اللوحة (إلا إذا المكان فوگ ضيق كلش، فنخلي قفزة صغيرة تنشاف)
    let jump_h = leg_len * if a.name == "bounce" { 0.8 } else { 0.9 };
    let jump_max = if a.name == "jump" || a.name == "bounce" {
        let head = rs.iter().enumerate().filter(|(_, r)| **r != Role::Other).map(|(i, _)| { let (x, y) = rest[i].apply(doc.bones[i].length, 0.0); let _ = x; y.min(rest[i].ty) }).fold(f32::MAX, f32::min);
        let top = char_bounds(doc, from).map_or(head, |b| b[1]);
        ((top - 6.0) / jump_h).max(0.25)
    } else { 1.0 };
    // جذر واگف (كل ملفات موهو): طول العظمة هو ارتفاع الشخصية، فالضغط والمط ينعكس محوره.
    // والعظمة الي بيها «حفظ الحجم» تعدّل عرضها لوحدها، فما نضربه مرتين.
    let upright = doc.bones[root_i].rot.sin().abs() > 0.7;
    let (root_sy, keeps_volume) = (doc.bones[root_i].sy, doc.bones[root_i].squash > 0.0);
    let squash_root = |doc: &mut Document, put: &mut dyn FnMut(&mut Document, usize, Channel, f32, f32), fr: f32, tall: f32, wide: f32| {
        if !upright { put(doc, root_i, Channel::Sy, fr, root_sy * tall); put(doc, root_i, Channel::Sx, fr, root_sx * wide); return; }
        // حتى العرض ما يزيد عن المطلوب مهما كانت قوة «حفظ الحجم»
        let tall = if keeps_volume { let k = wide.max(0.1).powf(-1.0 / doc.bones[root_i].squash.max(1.0)); if tall < 1.0 { tall.max(k) } else { tall.min(k.max(1.0)) } } else { tall };
        put(doc, root_i, Channel::Sx, fr, root_sx * tall);
        if !keeps_volume { put(doc, root_i, Channel::Sy, fr, root_sy * wide); }
    };
    let waver = if name == "wave" && !quad { wave_arm(doc, &rs) } else { None };
    let plain = !rs.iter().any(|r| matches!(r, Role::Head | Role::Neck | Role::Chest | Role::Body));
    // إيدين القعدة: العضد نازل يم الجسم والساعد مايل على الفخذ، محسوبة من زاوية الرسمة الحقيقية (إيد مفتوحة أو نازلة نفس النتيجة)
    let lap: Vec<f32> = {
        let look = |i: usize| -> f32 {
            let k = if matches!(rs[i], Role::ArmL | Role::ArmR) { (0..rs.len()).find(|&k| matches!(rs[k], Role::ForeL | Role::ForeR) && ancestors(doc, k).contains(&i)) } else { None };
            match k { Some(k) => (rest[k].ty - rest[i].ty).atan2(rest[k].tx - rest[i].tx), None => rest[i].b.atan2(rest[i].a) }
        };
        let turn = |i: usize, down: f32| crate::geom::wrap_angle(PI * 0.5 - dir * down - look(i));
        (0..rs.len()).map(|i| match rs[i] {
            Role::ArmL | Role::ArmR => turn(i, 0.12) * crate::rig::turn_sign(doc, &rest, i),
            Role::ForeL | Role::ForeR => {
                let up = ancestors(doc, i).into_iter().find(|&k| matches!(rs[k], Role::ArmL | Role::ArmR)).map_or(0.0, |k| turn(k, 0.12));
                crate::geom::wrap_angle(turn(i, 0.85) - up) * crate::rig::turn_sign(doc, &rest, i)
            }
            _ => 0.0,
        }).collect()
    };
    for &fr in &frames {
        let t = phase_at(fr);
        let p = 2.0 * PI * t;
        let u = if to > from { (fr - from) / (to - from) } else { 0.0 };
        for (i, r) in rs.iter().enumerate() {
            let b = doc.bones[i].clone();
            let rot = |d: f32| b.rot + d;
            match name {
                "walk" | "run" | "walk_in_place" => {
                    let (aa0, kk, bob) = if run { (0.75 * st, 1.1 * st, leg_len * 0.10) } else { (0.42 * st, 0.6 * st, leg_len * 0.045) };
                    // المشي: زاوية التأرجح من طول الخطوة الفعلي (حتى القدم الواقفة ترجع بنفس سرعة الجسم = بلا انزلاق)
                    let aa = if travel && !run && leg_len > 1.0 {
                        let step = distance / (2.0 * total_cycles.max(0.25));
                        (step / (2.0 * leg_len)).clamp(0.05, 0.8).asin()
                    } else { aa0 };
                    let walk_wave = !run && travel;
                    // دورة الرجل: نص الدورة القدم على الأرض (حركتها الأفقية خطية)، والنص الثاني ترتفع وترجع لقدام
                    let wave = |ph: f32| -> (f32, f32) {
                        let q = ((p + ph) / (2.0 * PI)).rem_euclid(1.0);
                        if !walk_wave { return ((p + ph).sin(), ((p + ph + PI * 0.5).sin().max(0.0))); }
                        if q < 0.5 { let sx = STANCE_SIGN * (1.0 - 4.0 * q); (sx.clamp(-1.0, 1.0).asin() / (PI * 0.5), 0.0) }
                        else { let v = ((q - 0.5) * 2.0 * PI).cos(); let sx = -STANCE_SIGN * v; (sx.asin() / (PI * 0.5), ((q - 0.5) * 2.0 * PI).sin()) }
                    };
                    let thigh = |ph: f32| if walk_wave { -dir * (aa.sin() * (wave(ph).0 * PI * 0.5).sin()).asin() } else { -dir * aa * wave(ph).0 };
                    let knee = |ph: f32| dir * kk * wave(ph).1;
                    match r {
                        _ if i == root_i => {
                            let x = if name == "walk_in_place" { x0 } else { x0 + want * distance * ease_curve(ease, u) };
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
                    let h = jump_h * st.min(jump_max);
                    let (dy, crouch) = if ph < 0.25 { (0.0, (ph / 0.25 * PI).sin()) } else if ph < 0.8 { let q = (ph - 0.25) / 0.55; (-h * (q * PI).sin(), 0.0) } else { (0.0, ((ph - 0.8) / 0.2 * PI).sin() * 0.7) };
                    // الإيدين ترتفع بأول الطيران وتنزل بآخره بنعومة، مو بإطار واحد
                    let q = ((ph - 0.25) / 0.55).clamp(0.0, 1.0);
                    let up = (q.min(1.0 - q) / 0.38).min(1.0);
                    let up = up * up * (3.0 - 2.0 * up);
                    match r {
                        _ if i == root_i => {
                            put(doc, i, Channel::Y, fr, y0 + dy + crouch * leg_len * 0.15);
                            squash_root(doc, &mut put, fr, 1.0 - 0.12 * crouch + 0.06 * up, 1.0 + 0.10 * crouch);
                        }
                        Role::ThighL | Role::ThighR | Role::FThighL | Role::FThighR | Role::BThighL | Role::BThighR => put(doc, i, Channel::Rot, fr, rot(-dir * 0.5 * crouch)),
                        Role::ShinL | Role::ShinR | Role::FShinL | Role::FShinR | Role::BShinL | Role::BShinR => put(doc, i, Channel::Rot, fr, rot(dir * 0.9 * crouch)),
                        Role::ArmL | Role::ArmR => put(doc, i, Channel::Rot, fr, rot(lift[i] * (1.4 * up - 0.3 * crouch))),
                        Role::Tail(k) => put(doc, i, Channel::Rot, fr, rot(0.3 * (dy / h.max(1.0)) * (1.0 + *k as f32 * 0.3))),
                        Role::Ear | Role::Hair => put(doc, i, Channel::Rot, fr, rot(-0.2 * (dy / h.max(1.0)))),
                        _ => {}
                    }
                }
                "wave" => {
                    match r {
                        _ if waver.map_or(false, |w| w.0 == i) => put(doc, i, Channel::Rot, fr, rot(waver.unwrap().2)),
                        _ if waver.map_or(false, |w| w.1 == i) => put(doc, i, Channel::Rot, fr, rot(waver.unwrap().3 + 0.32 * st * p.sin())),
                        Role::ArmR | Role::ForeR if waver.is_some() => {}
                        Role::ArmR => put(doc, i, Channel::Rot, fr, rot(-dir * 2.2 * st.min(1.2))),
                        Role::ForeR => put(doc, i, Channel::Rot, fr, rot(-dir * (0.6 + 0.45 * st * p.sin()))),
                        Role::Head => put(doc, i, Channel::Rot, fr, rot(0.06 * p.sin())),
                        Role::WingR(0) => put(doc, i, Channel::Rot, fr, rot(-0.9 + 0.4 * p.sin())),
                        Role::FThighR => put(doc, i, Channel::Rot, fr, rot(-dir * (0.9 + 0.3 * p.sin()))),
                        Role::Tail(k) => put(doc, i, Channel::Rot, fr, rot(0.2 * (p - *k as f32 * 0.6).sin())),
                        _ => {}
                    }
                }
                // شخصية بلا صدر ولا راس معروفين (بيضة، كيس، غرض): تتنفس كلها من الجذر
                "idle" if plain && i == root_i => { let v = 0.025 * st * p.sin(); squash_root(doc, &mut put, fr, 1.0 + v, 1.0 - v); }
                "idle" => match r {
                    Role::Chest | Role::Body => { put(doc, i, Channel::Sy, fr, b.sy * (1.0 + 0.025 * st * p.sin())); }
                    Role::Head => put(doc, i, Channel::Rot, fr, rot(0.03 * st * (p + 0.6).sin())),
                    Role::ArmL | Role::ArmR => put(doc, i, Channel::Rot, fr, rot(0.04 * st * p.sin())),
                    Role::Tail(k) => put(doc, i, Channel::Rot, fr, rot(0.1 * st * (p - *k as f32 * 0.5).sin())),
                    Role::Ear | Role::Hair => put(doc, i, Channel::Rot, fr, rot(0.05 * (p - 0.7).sin())),
                    _ => {}
                },
                "nod" if plain && i == root_i => put(doc, i, Channel::Rot, fr, rot(dir * 0.10 * st * p.sin().max(0.0))),
                "nod" => if *r == Role::Head { put(doc, i, Channel::Rot, fr, rot(dir * 0.25 * st * p.sin().max(0.0))) } else if *r == Role::Neck { put(doc, i, Channel::Rot, fr, rot(dir * 0.08 * st * p.sin().max(0.0))) },
                "tail_wag" => if let Role::Tail(k) = r { put(doc, i, Channel::Rot, fr, rot(0.45 * st * (p - *k as f32 * 0.8).sin())) },
                "flap" => match r {
                    Role::WingL(k) | Role::WingR(k) => put(doc, i, Channel::Rot, fr, rot((if *k == 0 { 0.9 } else { 0.5 }) * st * (p - *k as f32 * 0.5).sin())),
                    _ if i == root_i => put(doc, i, Channel::Y, fr, y0 - leg_len * 0.2 * st * (p + PI * 0.5).sin().max(0.0)),
                    _ => {}
                },
                "sit" | "pickup" => {
                    // القعدة تثبت على وضعيتها؛ أخذ الغرض ينزل ويمسك ويرجع يوگف
                    let sm = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
                    let sit = name == "sit";
                    let time = fr - from;
                    let q = if sit { sm(time / (fps * 0.9).min((to - from) * 0.7)) } else { sm(u / 0.36) * (1.0 - sm((u - 0.56) / 0.4)) };
                    // ينحني لقدام وهو ينزل حتى يبين وزنه
                    let lean = if sit { 0.32 * (q * PI).sin() } else { 0.75 * q };
                    let (th, kn) = if sit { (1.42, 1.42) } else { (0.95, 1.75) };
                    match r {
                        _ if i == root_i => { put(doc, i, Channel::X, fr, x0); put(doc, i, Channel::Y, fr, y0); }
                        _ if bend_at == Some(i) => put(doc, i, Channel::Rot, fr, rot(dir * lean * st.min(1.3))),
                        Role::ThighL | Role::ThighR | Role::BThighL | Role::BThighR => put(doc, i, Channel::Rot, fr, rot(-dir * th * q)),
                        Role::ShinL | Role::ShinR | Role::BShinL | Role::BShinR => put(doc, i, Channel::Rot, fr, rot(dir * kn * q)),
                        Role::ArmL | Role::ArmR => put(doc, i, Channel::Rot, fr, rot(if sit { lap[i] } else { -dir * 0.75 } * q)),
                        Role::ForeL | Role::ForeR => put(doc, i, Channel::Rot, fr, rot(if sit { lap[i] } else { -dir * 0.1 } * q)),
                        Role::Head => put(doc, i, Channel::Rot, fr, rot(-dir * lean * if sit { 0.7 } else { 0.25 })),
                        _ => {}
                    }
                }
                "dance" => {
                    let sway = p.sin();
                    let dip = (2.0 * p).cos().mul_add(-0.5, 0.5);
                    match r {
                        _ if i == root_i => { put(doc, i, Channel::X, fr, x0 + leg_len * 0.10 * st * sway); put(doc, i, Channel::Y, fr, y0); }
                        _ if bend_at == Some(i) => put(doc, i, Channel::Rot, fr, rot(0.12 * st * sway)),
                        Role::ThighL => put(doc, i, Channel::Rot, fr, rot(-dir * (0.18 + 0.42 * st * sway.max(0.0)) * dip.max(0.25))),
                        Role::ThighR => put(doc, i, Channel::Rot, fr, rot(-dir * (0.18 + 0.42 * st * (-sway).max(0.0)) * dip.max(0.25))),
                        Role::ShinL => put(doc, i, Channel::Rot, fr, rot(dir * (0.36 + 0.7 * st * sway.max(0.0)) * dip.max(0.25))),
                        Role::ShinR => put(doc, i, Channel::Rot, fr, rot(dir * (0.36 + 0.7 * st * (-sway).max(0.0)) * dip.max(0.25))),
                        Role::ArmL => put(doc, i, Channel::Rot, fr, rot(lift[i] * (1.0 + 0.75 * st.min(1.2) * sway))),
                        Role::ArmR => put(doc, i, Channel::Rot, fr, rot(lift[i] * (1.0 - 0.75 * st.min(1.2) * sway))),
                        Role::ForeL => put(doc, i, Channel::Rot, fr, rot(fore[i] * (0.8 + 0.5 * (p + 0.6).sin()))),
                        Role::ForeR => put(doc, i, Channel::Rot, fr, rot(fore[i] * (0.8 - 0.5 * (p + 0.6).sin()))),
                        Role::Head => put(doc, i, Channel::Rot, fr, rot(-0.10 * st * (p - 0.5).sin())),
                        Role::Tail(k) => put(doc, i, Channel::Rot, fr, rot(0.3 * st * (2.0 * p - *k as f32 * 0.7).sin())),
                        Role::Hair | Role::Ear => put(doc, i, Channel::Rot, fr, rot(0.08 * (2.0 * p - 0.8).sin())),
                        _ => {}
                    }
                }
                "stairs" => match r {
                    Role::ArmL => put(doc, i, Channel::Rot, fr, rot(dir * 0.35 * st * climb.as_ref().unwrap().1(fr))),
                    Role::ArmR => put(doc, i, Channel::Rot, fr, rot(-dir * 0.35 * st * climb.as_ref().unwrap().1(fr))),
                    Role::ForeL | Role::ForeR => put(doc, i, Channel::Rot, fr, rot(-dir * 0.3 * st)),
                    _ if bend_at == Some(i) => put(doc, i, Channel::Rot, fr, rot(dir * 0.08)),
                    _ => {}
                },
                "bounce" => if i == root_i {
                    let s = (p).sin();
                    put(doc, i, Channel::Y, fr, y0 - jump_h * st.min(jump_max) * s.max(0.0));
                    let squash = if s < -0.6 { 0.18 } else { -0.08 * s.max(0.0) };
                    squash_root(doc, &mut put, fr, 1.0 - squash * st, 1.0 + squash * st);
                },
                _ => {}
            }
        }
    }
    if let Some((moves, _)) = &climb { for &(fr, i, ch, v) in moves { put(doc, i, ch, fr, v); } }
    // الحركة السابقة وگفت بنص خطوة (مشي وبعده تلويح): العظام الي ما تستعملها الحركة الجديدة ترجع تستقر بنعومة
    let mut settled = std::collections::HashSet::new();
    if rs.iter().zip(&doc.bones).any(|(r, b)| LIMBS.iter().any(|l| l.0 == *r) && moving.contains(&b.id)) {
        let base = base_locals(doc);
        let used: std::collections::HashSet<Id> = doc.tracks.iter().filter(|t| matches!(t.channel, Channel::X | Channel::Y | Channel::Rot) && t.keys.iter().any(|k| k.frame >= from - 1e-3 && k.frame <= to + 1e-3))
            .filter_map(|t| if let Target::Bone(b) = t.target { Some(b) } else { None }).collect();
        for i in 0..doc.bones.len() {
            if used.contains(&doc.bones[i].id) || (rs[i] == Role::Other && i != root_i) || !moving.contains(&doc.bones[i].id) { continue; }
            for (ch, now, home) in [(Channel::Rot, cur.locals[i].rot, base[i].rot), (Channel::Y, cur.locals[i].y, base[i].y)] {
                if (ch == Channel::Y && i != root_i) || (now - home).abs() < 1e-3 { continue; }
                let home = if ch == Channel::Rot { now + crate::geom::wrap_angle(home - now) } else { home };
                settled.insert(i);
                let n = (rise.max(2.0) * 0.8).round().max(1.0);
                for k in 0..=n as i32 { let x = k as f32 / n; put(doc, i, ch, from + k as f32, now + (home - now) * x * x * (3.0 - 2.0 * x)); }
            }
        }
    }
    // انتقال ناعم: أول نص ثانية من الحركة تبدي من الوضعية الحالية (بدل القفز لأول وضعية بالحركة)
    if from > 0.5 {
        for t in doc.tracks.iter_mut() {
            let Target::Bone(id) = t.target else { continue };
            let Some(bi) = doc.bones.iter().position(|b| b.id == id) else { continue };
            if !touched.contains(&bi) || t.channel == Channel::Sx && bi == root_i { continue; }
            // استقرار الرجل بعد المشي منحسب بمنحناه
            if settled.contains(&bi) { continue; }
            let Some(c) = get(&cur.locals[bi], t.channel) else { continue };
            for k in t.keys.iter_mut().filter(|k| k.frame >= from - 1e-3 && k.frame <= from + rise) {
                let u = ((k.frame - from) / rise.max(1.0)).clamp(0.0, 1.0);
                let s = u * u * (3.0 - 2.0 * u);
                k.value = c + (k.value - c) * s;
            }
        }
    }
    let root_rot_written = doc.tracks.iter().any(|t| t.target == Target::Bone(doc.bones[root_i].id) && t.channel == Channel::Rot
        && t.keys.iter().any(|k| k.frame >= from - 1e-3 && k.frame <= to + 1e-3));
    if stand_up && !root_rot_written {
        // كان نايم/مايل والحركة ما تكتب دوران الجذر: يكوم خلال أول نص ثانية
        let id = doc.bones[root_i].id;
        for (ch, from_v, rest_v) in [(Channel::Rot, cur_rot, root_rot_rest)] {
            let t = match doc.tracks.iter_mut().position(|t| t.target == Target::Bone(id) && t.channel == ch) {
                Some(i) => &mut doc.tracks[i],
                None => { doc.tracks.push(Track { target: Target::Bone(id), channel: ch, keys: vec![] }); doc.tracks.last_mut().unwrap() }
            };
            // مفاتيح الحركة نفسها بالمدى الأول نخليها تبدي من الوضعية الحالية
            t.keys.retain(|k| k.frame < from - 0.5 || k.frame > to + 0.5);
            t.keys.push(Key { frame: from, value: from_v, interp: Interp::Ease });
            t.keys.push(Key { frame: from + rise, value: rest_v, interp: Interp::Linear });
            t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
        }
        rep.warnings.push("الشخصية جانت بوضعية ثانية؛ كامت خلال نص ثانية قبل الحركة".into());
    }
    // أهداف IK (مثل رجول موهو): الحركة تنحسب على العظام نفسها، فنحسبها بدون الـIK ونحرك الهدف لمكان طرف السلسلة
    let pins: Vec<(usize, usize, crate::model::Id)> = doc.fx.iter().filter_map(|f| match f {
        crate::fx::Fx::IkPin { chain, target, .. } => {
            let c = doc.ik_chains.iter().find(|c| c.id == *chain)?;
            let idx: Vec<usize> = c.bones.iter().filter_map(|b| doc.bone_index(*b)).collect();
            let t = doc.bone_index(*target)?;
            // طرف ما انعرف بس مثبت على هدف برا الجسم: يلحق الجسم، وإلا يبقى لازگ بمكانه والرسمة تتمطط
            let left_behind = || ancestors(doc, *idx.first().unwrap_or(&t)).contains(&root_i) && t != root_i && !ancestors(doc, t).contains(&root_i);
            if !idx.iter().any(|&i| rs[i] != Role::Other) && !left_behind() { return None; }
            Some((t, *idx.last()?, *chain))
        }
        _ => None,
    }).collect();
    let fk_doc = |doc: &Document| without_pins(doc, &pins);
    // تثبيت القدم على الأرض بالمشي: الرجل لما تتأرجح ترفع الجسم، فنصحح ارتفاع الجذر إطار إطار
    // حتى أوطى قدم تلمس الأرض دائماً (الأرض = أوطى قدم بوضع الرسم الأصلي).
    if matches!(name, "walk" | "walk_in_place" | "sit" | "pickup" | "dance") && has_legs && doc.bones[root_i].parent.is_none() {
        let feet: Vec<usize> = (0..rs.len()).filter(|&i| matches!(rs[i], Role::ShinL | Role::ShinR | Role::FShinL | Role::FShinR | Role::BShinL | Role::BShinR)).collect();
        let feet = if feet.is_empty() { (0..rs.len()).filter(|&i| matches!(rs[i], Role::ThighL | Role::ThighR | Role::FThighL | Role::FThighR | Role::BThighL | Role::BThighR)).collect() } else { feet };
        if !feet.is_empty() {
            let lg = legs(doc, &rs);
            let _ = &feet;
            let tip_y = |w: &[crate::geom::Affine]| lg.iter().map(|l| l.foot(w)[1]).fold(f32::MIN, f32::max);
            let ground = tip_y(&rest);
            let lock_from = if stand_up && matches!(name, "walk" | "walk_in_place") { from + rise } else { from };
            let fk = fk_doc(doc);
            let fixes: Vec<(f32, f32)> = frames.iter().filter(|&&fr| fr >= lock_from - 1e-3).map(|&fr| {
                let c = crate::render::frame_ctx(&fk, fr);
                (fr, ground - tip_y(&c.world))
            }).collect();
            let id = doc.bones[root_i].id;
            if let Some(t) = doc.tracks.iter_mut().find(|t| t.target == Target::Bone(id) && t.channel == Channel::Y) {
                let mut worst = 0.0f32;
                for (fr, d) in fixes {
                    if let Some(k) = t.keys.iter_mut().find(|k| (k.frame - fr).abs() < 1e-3) { k.value += d; worst = worst.max(d.abs()); }
                }
                if worst > leg_len * 0.6 && matches!(name, "walk" | "walk_in_place") { rep.warnings.push("تثبيت القدم احتاج تصحيح كبير؛ راجع أطوال الرجلين".into()); }
            }
        }
    }
    // عبر اللوحة: نقيس حدود الرسمة الحقيقية على طول المشي (مو بوضعية البداية بس) ونضبط المسار حتى تبقى كلها داخل اللوحة
    let auto_len = !a.across && a.distance < 0.0 && char_bounds(doc, from).map_or(false, |b| b[0] >= 0.0 && b[2] <= doc.width as f32);
    if (a.across || auto_len) && travel && doc.bones[root_i].parent.is_none() {
        let w = doc.width as f32;
        let (lo, hi) = (6.0, w - 6.0);
        let id = doc.bones[root_i].id;
        let step = ((to - from) / 16.0).max(1.0);
        let samples: Vec<f32> = { let mut v = vec![]; let mut f = from; while f < to { v.push(f); f += step; } v.push(to); v };
        let span = |d: &Document| -> (f32, f32) {
            let fk = fk_doc(d);
            samples.iter().filter_map(|&f| char_bounds(&fk, f)).fold((f32::MAX, f32::MIN), |(l, r), b| (l.min(b[0]), r.max(b[2])))
        };
        for pass in 0..3 {
            let (l, r) = span(doc);
            if l > r { break; }
            let extra = (r - l) - (hi - lo);
            let (k, shift) = if pass == 0 && extra > 0.0 && distance > 1.0 {
                (((distance - extra) / distance).max(0.0), 0.0)
            } else if (auto_len || !a.from_edge) && distance > 1.0 && ((want > 0.0 && r > hi) || (want < 0.0 && l < lo)) {
                // تبدي من مكانها الحالي (بدون قفزة): نقصر المسافة بدل ما نزحف البداية
                let over = if want > 0.0 { r - hi } else { lo - l };
                (((distance - over) / distance).max(0.0), 0.0)
            } else if auto_len { break } else if r > hi { (1.0, hi - r) } else if l < lo { (1.0, lo - l) } else { break };
            if let Some(t) = doc.tracks.iter_mut().find(|t| t.target == Target::Bone(id) && t.channel == Channel::X) {
                for key in t.keys.iter_mut().filter(|k| k.frame >= from - 1e-3 && k.frame <= to + 1e-3) {
                    key.value = x0 + (key.value - x0) * k + shift;
                }
            }
            if k < 1.0 {
                distance *= k;
                rep.warnings.push("المسافة انقصرت شوية حتى الرسمة كلها تبقى داخل اللوحة".into());
            }
        }
        rep.distance = distance;
    }
    // القفز: ذراع أو غرض مرفوع يوصل أعلى من الراس، فنقيس الرسمة الحقيقية ونخفف القفزة حتى ما ينگص شي من فوگ
    if (name == "jump" || name == "bounce") && doc.bones[root_i].parent.is_none() && char_bounds(doc, from).map_or(false, |b| b[1] >= 0.0) {
        let id = doc.bones[root_i].id;
        let least = leg_len * 0.1;
        for _ in 0..2 {
            let ys: Vec<(f32, f32)> = doc.tracks.iter().find(|t| t.target == Target::Bone(id) && t.channel == Channel::Y)
                .map(|t| t.keys.iter().filter(|k| k.frame >= from && k.frame <= to && k.value < y0 - 1.0).map(|k| (k.frame, y0 - k.value)).collect()).unwrap_or_default();
            let high = ys.iter().map(|y| y.1).fold(0.0f32, f32::max);
            let near: Vec<f32> = ys.iter().filter(|y| y.1 > high * 0.6).map(|y| y.0).collect();
            let fk = fk_doc(doc);
            let over = near.iter().step_by((near.len() / 8).max(1)).filter_map(|&f| char_bounds(&fk, f)).map(|b| 4.0 - b[1]).fold(0.0f32, f32::max);
            if over <= 1.0 || high <= least { break; }
            let k = ((high - over) / high).max(least / high).min(1.0);
            if let Some(t) = doc.tracks.iter_mut().find(|t| t.target == Target::Bone(id) && t.channel == Channel::Y) {
                for key in t.keys.iter_mut().filter(|q| q.frame >= from && q.frame <= to && q.value < y0) { key.value = y0 - (y0 - key.value) * k; }
            }
        }
    }
    if !pins.is_empty() {
        pins_follow(doc, &pins, &frames, from, to);
        touched.extend(pins.iter().map(|p| p.0));
        rep.warnings.push(format!("{} هدف IK تحرك ويا الرجل (مثل موهو) حتى القدم تمشي صح", pins.len()));
    }
    let sats: Vec<(usize, usize)> = satellites(doc, &rs).into_iter().filter(|(i, j)| !touched.contains(i) && (touched.contains(j) || ancestors(doc, *j).iter().any(|a| touched.contains(a)))).collect();
    if !sats.is_empty() {
        let frames: Vec<f32> = (from as i64..=to as i64).map(|f| f as f32).collect();
        satellites_follow(doc, &sats, &frames, from, to);
        touched.extend(sats.iter().map(|s| s.0));
    }
    rep.bones = touched.len();
    keep_before(doc, &kept, from);
    note_move(doc, from, to);
    rep.keys = keys;
    if rep.keys == 0 {
        return Err("ما لقيت عظام مناسبة لهاي الحركة بهذي الشخصية".into());
    }
    Ok(rep)
}

/// ظل على الأرض: اسمه ظل (بأي لغة شائعة) وشكله مسطح (عرضه ضعف ارتفاعه أو أكثر).
fn ground_shadow(l: &Layer) -> bool {
    let n = l.name.to_lowercase();
    if !["shadow", "shd", "ظل", "影", "sombra", "ombre", "schatten", "тень", "그림자"].iter().any(|k| n.contains(k)) { return false; }
    let strokes: Vec<&Stroke> = l.cells.iter().flat_map(|c| &c.strokes).filter(|s| !s.points.is_empty()).collect();
    !strokes.is_empty() && strokes.iter().all(|s| { let b = raw_box(std::iter::once(*s)); b[2] - b[0] > 2.0 * (b[3] - b[1]) })
}

/// ظل مرسوم ويا الخلفية بنفس الطبقة: شكل غامق نص شفاف ومسطح (مثل ديف). يرجع أرقام أشكاله.
fn loose_shadow(l: &Layer) -> Option<Vec<usize>> {
    if l.cells.len() != 1 || l.bone.is_some() || l.ground || l.clip.is_some() || l.cells[0].strokes.len() < 2 { return None; }
    let v: Vec<usize> = l.cells[0].strokes.iter().enumerate().filter(|(_, s)| {
        let Some(c) = s.fill else { return false };
        let (a, lum) = ((c >> 24) as f32 * s.opacity, ((c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255)) / 10);
        let b = raw_box(std::iter::once(*s));
        a > 8.0 && a < 215.0 && lum < 90 && s.closed && s.skin.is_none() && s.points.len() >= 4 && b[2] - b[0] > 4.0 * (b[3] - b[1])
    }).map(|x| x.0).collect();
    (!v.is_empty() && v.len() < l.cells[0].strokes.len()).then_some(v)
}

/// يفصل هالظل بطبقة لحاله فوگ الخلفية حتى يمشي ويا الشخصية (بس إذا جوّه قدمها).
fn split_loose_shadows(doc: &mut Document, bx: [f32; 4]) {
    let mut li = 0;
    while li < doc.layers.len() {
        let under = |s: &Stroke| { let b = raw_box(std::iter::once(s)); let m = (b[0] + b[2]) * 0.5; m > bx[0] && m < bx[2] && ((b[1] + b[3]) * 0.5 - bx[3]).abs() < (bx[3] - bx[1]) * 0.08 };
        if let Some(v) = loose_shadow(&doc.layers[li]) {
            let strokes = &doc.layers[li].cells[0].strokes;
            // لازم ماكو رسم فوگ الظل بنفس الطبقة، وإلا الترتيب يتغير
            let first = strokes.len() - v.len();
            if v.iter().all(|&i| under(&strokes[i]) && i >= first) {
                let id = doc.alloc();
                let mut l = doc.layers[li].clone();
                l.id = id; l.name = "ظل".into(); l.effects.clear();
                l.cells[0].strokes.drain(..first);
                doc.layers[li].cells[0].strokes.truncate(first);
                doc.layers.insert(li + 1, l);
                li += 1;
            }
        }
        li += 1;
    }
}

fn raw_box<'a>(it: impl Iterator<Item = &'a Stroke>) -> [f32; 4] {
    it.flat_map(|s| &s.points).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)])
}

/// بعد الحركة الجاهزة: ظل الأرض المربوط بالقدم ينعوج ويطير وياها، والظل غير المربوط يبقى ورا الشخصية.
/// نخلي ظل الشخصية الي تحركت مسطح على الأرض ويمشي وياها (الشخصيات الثانية ظلها ما يتغير).
pub fn settle_ground_shadows(doc: &mut Document, before: &Document, from: f32) {
    if !doc.layers.iter().any(|l| !l.ground && (ground_shadow(l) || loose_shadow(l).is_some())) { return; }
    let snap = &doc.clone();
    let of = |d: &Document, id: Id| d.tracks.iter().filter(|t| t.target == Target::Bone(id)).cloned().collect::<Vec<_>>();
    let moved: Vec<usize> = (0..snap.bones.len()).filter(|&i| { let id = snap.bones[i].id; of(snap, id) != of(before, id) }).collect();
    let kids = |r: usize| -> Vec<usize> { (0..snap.bones.len()).filter(|&i| i == r || ancestors(snap, i).contains(&r)).collect() };
    let Some(root) = moved.iter().copied().filter(|&i| !ancestors(snap, i).iter().any(|a| moved.contains(a))).max_by_key(|&i| kids(i).len()) else { return };
    let body: std::collections::HashSet<Id> = kids(root).into_iter().map(|i| snap.bones[i].id).collect();
    let follows = |b: Id| body.contains(&b) || snap.bone_index(b).map_or(false, |i| moved.contains(&i) || ancestors(snap, i).iter().any(|a| moved.contains(a)));
    // عظمة ما تتحرك أبداً (مقبض ظل لحاله) مثل عدمها: الظل عليها يبقى ورا الشخصية
    let still: std::collections::HashSet<Id> = (0..snap.bones.len()).filter(|&i| std::iter::once(i).chain(ancestors(snap, i)).all(|k| of(snap, snap.bones[k].id).iter().all(|t| t.keys.windows(2).all(|w| w[0].value == w[1].value)))).map(|i| snap.bones[i].id).collect();
    let idle = |b: Id| !follows(b) && still.contains(&b);
    let infl = |l: &Layer| crate::intel::layer_influence(l).0;
    // حدود الشخصيات بمكانها الفعلي ببداية الحركة (مو مكان الرسم الأصلي)
    let box_of = |has: &dyn Fn(Id) -> bool| -> [f32; 4] {
        let ctx = crate::render::frame_ctx(before, from);
        before.layers.iter().enumerate().filter(|(_, l)| l.visible && !ground_shadow(l) && infl(l).into_iter().any(has))
            .flat_map(|(li, _)| crate::render::layer_shapes(before, &ctx, li, from as u32, None)).flatten()
            .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])
    };
    let bx = box_of(&|b| body.contains(&b));
    split_loose_shadows(doc, bx);
    // أكثر من شخصية: كل ظل لأقرب وحدة إله (راس الحمار فوگ ظل صاحبه ما يعني إن الظل للحمار)
    let others: Vec<f32> = crate::cast::actors(before).iter().filter(|a| !a.bones.iter().any(|b| body.contains(b))).map(|a| box_of(&|b| a.bones.contains(&b))).map(|b| (b[0] + b[2]) * 0.5).collect();
    // حركة الجذر عن مكانه الأصلي ببداية الحركة: حتى الظل ما يقفز لما نربطه
    let at = |d: &Document, l: &[crate::anim::Local]| crate::rig::world(d, l)[root].tx;
    let dx0 = at(before, &crate::anim::evaluate_keys(before, from).locals) - at(before, &before.bones.iter().map(crate::anim::Local::rest).collect::<Vec<_>>());
    let root_id = doc.bones[root].id;
    let ids: Vec<(Id, bool)> = doc.layers.iter().filter(|l| !l.ground && ground_shadow(l)).map(|l| { let i = infl(l); (l.id, i.iter().all(|b| idle(*b)), i.into_iter().any(&follows)) }).filter(|x| x.1 || x.2).map(|x| (x.0, x.1)).collect();
    for (id, free) in ids {
        let Some(l) = doc.layer_mut(id) else { continue };
        if !free { l.ground = true; continue; }
        for s in l.cells.iter_mut().flat_map(|c| c.strokes.iter_mut()).filter(|s| !s.points.is_empty()) {
            let b = raw_box(std::iter::once(&*s));
            let (mid, tall) = ((b[0] + b[2]) * 0.5, bx[3] - bx[1]);
            if mid < bx[0] || mid > bx[2] || ((b[1] + b[3]) * 0.5 - bx[3]).abs() > tall * 0.15 { continue; }
            let near = (mid - (bx[0] + bx[2]) * 0.5).abs();
            if others.iter().any(|x| (mid - x).abs() < near) { continue; }
            for p in s.points.iter_mut() { p.x -= dx0; }
            s.skin = Some(vec![SkinW::two(root_id, 1.0, 0, 0.0); s.points.len()]);
            l.ground = true;
        }
    }
}

fn role_key(r: Role) -> String {
    match r {
        Role::Root => "root".into(), Role::Body => "body".into(), Role::Chest => "chest".into(), Role::Neck => "neck".into(), Role::Head => "head".into(),
        Role::ThighL => "leg_l".into(), Role::ThighR => "leg_r".into(), Role::ShinL => "shin_l".into(), Role::ShinR => "shin_r".into(),
        Role::FThighL => "front_leg_l".into(), Role::FThighR => "front_leg_r".into(), Role::FShinL => "front_shin_l".into(), Role::FShinR => "front_shin_r".into(),
        Role::BThighL => "back_leg_l".into(), Role::BThighR => "back_leg_r".into(), Role::BShinL => "back_shin_l".into(), Role::BShinR => "back_shin_r".into(),
        Role::ArmL => "arm_l".into(), Role::ArmR => "arm_r".into(), Role::ForeL => "forearm_l".into(), Role::ForeR => "forearm_r".into(),
        Role::Tail(k) => format!("tail{}", k + 1), Role::WingL(k) => format!("wing_l{}", k + 1), Role::WingR(k) => format!("wing_r{}", k + 1),
        Role::Ear => "ear".into(), Role::Hair => "hair".into(), Role::Other => String::new(),
    }
}

/// أسماء العظام وأدوارها (للوكلاء): [{name, role}].
pub(crate) fn legs_of(doc: &Document) -> Vec<Leg> { legs(doc, &roles(doc)) }
/// الأدوار من الأسماء وحدها (حتى العظمة الي بعد ما انربط بيها رسم).
pub(crate) fn name_roles(doc: &Document) -> Vec<String> { named_roles(doc).into_iter().map(role_key).collect() }
pub fn bone_roles(doc: &Document) -> Vec<(String, String)> {
    let rs = roles(doc);
    doc.bones.iter().zip(rs).map(|(b, r)| (b.name.clone(), role_key(r))).collect()
}

/// (العظمة الهدف، آخر عظمة بالسلسلة، السلسلة)
type Pin = (usize, usize, Id);

fn without_pins(doc: &Document, pins: &[Pin]) -> Document {
    let mut d = doc.clone();
    d.fx.retain(|f| !matches!(f, crate::fx::Fx::IkPin { chain, .. } if pins.iter().any(|p| p.2 == *chain)));
    d
}

/// الحركة مكتوبة على عظام السلسلة نفسها: نحسبها بدون الـIK ونحط الهدف بمكان طرف السلسلة، وإلا الـIK يلغيها.
fn pins_follow(doc: &mut Document, pins: &[Pin], frames: &[f32], from: f32, to: f32) {
    let fk = without_pins(doc, pins);
    for &(ti, tip, _) in pins {
        let tid = doc.bones[ti].id;
        let par = doc.bones[ti].parent.and_then(|p| doc.bone_index(p));
        let mut xs = vec![]; let mut ys = vec![];
        for &fr in frames {
            let c = crate::render::frame_ctx(&fk, fr);
            let (wx, wy) = c.world[tip].apply(fk.bones[tip].length, 0.0);
            let (lx, ly) = match par { Some(pi) => c.world[pi].invert().map(|m| m.apply(wx, wy)).unwrap_or((wx, wy)), None => (wx, wy) };
            xs.push(Key { frame: fr, value: lx, interp: Interp::Linear });
            ys.push(Key { frame: fr, value: ly, interp: Interp::Linear });
        }
        for (ch, ks) in [(Channel::X, xs), (Channel::Y, ys)] {
            let t = match doc.tracks.iter_mut().position(|t| t.target == Target::Bone(tid) && t.channel == ch) {
                Some(i) => &mut doc.tracks[i],
                None => { doc.tracks.push(Track { target: Target::Bone(tid), channel: ch, keys: vec![] }); doc.tracks.last_mut().unwrap() }
            };
            t.keys.retain(|k| k.frame < from - 0.5 || k.frame > to + 0.5);
            t.keys.extend(ks);
            t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
pub struct PoseBone {
    /// اسم العظمة أو دورها: root, head, neck, body, chest, arm_l, forearm_r, leg_l, shin_r, front_leg_l, back_leg_r, tail (كل الذيل), tail1.., ear, wing_l...
    pub bone: String,
    /// الدوران بالدرجات نسبةً لوضع الرسم الأصلي (موجب = مع عقارب الساعة).
    #[serde(default)] pub rot: Option<f32>,
    /// إزاحة بالبكسل: للجذر نسبةً لمكانه الحالي، ولغيره نسبةً لوضع الرسم.
    #[serde(default)] pub dx: Option<f32>,
    #[serde(default)] pub dy: Option<f32>,
    /// مقياس نسبةً للرسم (1 = طبيعي).
    #[serde(default)] pub sx: Option<f32>,
    #[serde(default)] pub sy: Option<f32>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct PoseArgs {
    pub from: f32,
    pub to: f32,
    pub bones: Vec<PoseBone>,
    /// يرجع للوضعية الحالية بعد ما يوصل (ذهاب وإياب) بدل ما يثبت عليها.
    #[serde(default)] pub back: bool,
    /// يثبت أوطى نقطة بالشخصية على الأرض (افتراضياً شغال إذا الجذر يدور، مثل النوم أو الوقوع).
    #[serde(default)] pub ground: Option<bool>,
}

/// اسم دور مكتوب بمرادف ← الاسم المعتمد (thigh_l ← leg_l، fore_r ← forearm_r، torso ← body...).
fn alias(q: &str) -> String {
    let (part, side) = match q.rsplit_once('_') { Some((p, "l" | "left")) => (p, "_l"), Some((p, "r" | "right")) => (p, "_r"), _ => (q, "") };
    let part = match part {
        "thigh" | "upperleg" | "upper_leg" | "leg_upper" => "leg",
        "calf" | "lowerleg" | "lower_leg" | "leg_lower" | "knee" => "shin",
        "fore" | "lowerarm" | "lower_arm" | "arm_lower" | "elbow" => "forearm",
        "upperarm" | "upper_arm" | "arm_upper" | "shoulder" => "arm",
        "torso" | "spine" | "hips" | "hip" | "pelvis" => "body",
        p => p,
    };
    format!("{part}{side}")
}

/// وضعية حرة: الشخصية تنتقل بسلاسة من وضعها الحالي (عند from) لوضعية الهدف (عند to) وتبقى عليها.
/// هذا أداة «الخيال»: نايم، قاعد، يباوع فوك، رافع إيده، خايف... أي وضعية توصفها زوايا العظام.
pub fn pose(doc: &mut Document, a: &PoseArgs) -> Result<Report, String> {
    if doc.bones.is_empty() { return Err("الشخصية ما بيها عظام".into()); }
    let from = a.from.max(0.0).round();
    let to = a.to.min(doc.frames as f32 - 1.0).round();
    if to <= from { return Err("مدى الإطارات غير صالح".into()); }
    let rs = roles(doc);
    let keys_of: Vec<String> = rs.iter().map(|r| role_key(*r)).collect();
    unroll(doc, |_| true);
    hold_before(doc, from);
    let kept: Vec<(Target, Channel, f32)> = doc.tracks.iter().filter_map(|t| Some((t.target, t.channel, crate::anim::sample(&t.keys, from - 1.0, t.channel == Channel::Rot)?))).collect();
    let cur = crate::anim::evaluate_keys(doc, (from - 1.0).max(0.0));
    let root_i = root_of(doc, &rs);
    let mut rep = Report { preset: "pose".into(), from, to, ..Default::default() };
    // أولاً نجمع الأهداف: (عظمة، قناة، بداية، هدف)
    let mut plan: Vec<(usize, Channel, f32, f32)> = vec![];
    let mut root_rot = false;
    for pb in &a.bones {
        let q = pb.bone.trim().to_lowercase();
        // مرادفات أسماء الأدوار (الوكلاء يكتبونها بأكثر من شكل)؛ اسم العظمة نفسه إله الأولوية
        let q = if doc.bones.iter().any(|b| b.name.to_lowercase() == q) || keys_of.contains(&q) { q } else { alias(&q) };
        let idxs: Vec<usize> = (0..doc.bones.len()).filter(|&i| {
            doc.bones[i].name.to_lowercase() == q || keys_of[i] == q || (q == "tail" && keys_of[i].starts_with("tail"))
                || (q == "wing_l" && keys_of[i].starts_with("wing_l")) || (q == "wing_r" && keys_of[i].starts_with("wing_r"))
        }).collect();
        if idxs.is_empty() { rep.warnings.push(format!("ما لقيت عظمة «{}»", pb.bone)); continue; }
        let n = idxs.len() as f32;
        for &i in &idxs {
            let b = &doc.bones[i];
            let c = cur.locals[i];
            let is_root = i == root_i;
            // الذيل كله: الزاوية تتوزع على عظامه
            if let Some(r) = pb.rot { plan.push((i, Channel::Rot, c.rot, b.rot + r.to_radians() / n)); if is_root { root_rot = true; } }
            if let Some(d) = pb.dx { plan.push((i, Channel::X, c.x, if is_root { c.x + d } else { b.x + d })); }
            if let Some(d) = pb.dy { plan.push((i, Channel::Y, c.y, if is_root { c.y + d } else { b.y + d })); }
            if let Some(v) = pb.sx { plan.push((i, Channel::Sx, c.sx, c.sx.signum() * b.sx.abs() * v)); }
            if let Some(v) = pb.sy { plan.push((i, Channel::Sy, c.sy, b.sy * v)); }
        }
    }
    plan.retain(|p| p.3.is_finite());
    // الجسم كله ينقلب (نوم، وقوع): العظام بزاوية مستقلة (ورك، كاحل، رسغ) تدور وياه، وإلا تبقى واگفة وتلتوي
    if let Some(d) = plan.iter().find(|p| p.0 == root_i && p.1 == Channel::Rot).map(|p| p.3 - p.2).filter(|d| d.abs() > 0.6) {
        let w = crate::rig::world(doc, &cur.locals);
        for i in 0..doc.bones.len() {
            if !doc.bones[i].fixed_angle || !ancestors(doc, i).contains(&root_i) { continue; }
            let d = d * crate::rig::turn_sign(doc, &w, i);
            match plan.iter_mut().find(|p| p.0 == i && p.1 == Channel::Rot) {
                Some(p) => p.3 += d,
                None => plan.push((i, Channel::Rot, cur.locals[i].rot, cur.locals[i].rot + d)),
            }
        }
    }
    if a.ground.unwrap_or(root_rot) && !plan.is_empty() {
        // أوطى نقطة (رؤوس وأطراف العظام) قبل وبعد؛ نرفع/ننزل الجذر بالفرق
        // أوطى نقطة بالرسم الفعلي (صور وخطوط الطبقات المربوطة بالعظام)
        let fi = from as u32;
        let low = |locals: &[crate::anim::Local]| -> (f32, f32, f32) {
            let mut pose = crate::anim::evaluate_keys(doc, from);
            pose.locals = locals.to_vec();
            let world = crate::rig::world(doc, &pose.locals);
            let skin = crate::rig::skin_matrices(doc, &world);
            let ctx = crate::render::FrameCtx { pose, world, skin, warps: vec![], turned: vec![] };
            let (mut m, mut x0, mut x1) = (f32::MIN, f32::MAX, f32::MIN);
            for (li, l) in doc.layers.iter().enumerate() {
                let rigged = l.bone.is_some() || l.cells.iter().any(|c| c.strokes.iter().any(|s| s.skin.is_some()));
                // المخفي (رسمات بديلة وأدوات تحكم) ما ينحسب، وإلا الشخصية تنام معلّقة بالهوا
                if !rigged || !l.visible || ctx.pose.layer_opacity.get(li).map_or(false, |o| *o < 0.05) { continue; }
                for sh in crate::render::layer_shapes(doc, &ctx, li, fi, None) {
                    for p in sh { m = m.max(p.1); x0 = x0.min(p.0); x1 = x1.max(p.0); }
                }
            }
            if m == f32::MIN {
                for (i, t) in ctx.world.iter().enumerate() {
                    if i == root_i { continue; }
                    m = m.max(t.ty).max(t.b * doc.bones[i].length + t.ty);
                    x0 = x0.min(t.tx); x1 = x1.max(t.tx);
                }
            }
            (m, x0, x1)
        };
        let mut tl = cur.locals.clone();
        for &(i, ch, _, v) in &plan {
            let l = &mut tl[i];
            match ch { Channel::X => l.x = v, Channel::Y => l.y = v, Channel::Rot => l.rot = v, Channel::Sx => l.sx = v, Channel::Sy => l.sy = v, _ => {} }
        }
        let (b0, _, _) = low(&cur.locals);
        let (b1, l1, r1) = low(&tl);
        let shift = b0 - b1;
        // وتبقى داخل اللوحة بالعرض
        let w = doc.width as f32;
        let hx = if l1 < 0.0 { -l1 + 8.0 } else if r1 > w { w - r1 - 8.0 } else { 0.0 };
        for (ch, d) in [(Channel::Y, shift), (Channel::X, hx)] {
            if d.abs() <= 0.5 { continue; }
            let c = if ch == Channel::Y { cur.locals[root_i].y } else { cur.locals[root_i].x };
            match plan.iter_mut().find(|p| p.0 == root_i && p.1 == ch) {
                Some(p) => p.3 += d,
                None => plan.push((root_i, ch, c, c + d)),
            }
        }
    }
    let mut touched = std::collections::BTreeSet::new();
    let mut keys = 0;
    let spun: Vec<usize> = plan.iter().filter(|p| p.1 == Channel::Rot && (p.3 - p.2).abs() > 0.6).map(|p| p.0).collect();
    for (i, ch, start, target) in plan {
        let id = doc.bones[i].id;
        let t = match doc.tracks.iter_mut().position(|t| t.target == Target::Bone(id) && t.channel == ch) {
            Some(k) => &mut doc.tracks[k],
            None => { doc.tracks.push(Track { target: Target::Bone(id), channel: ch, keys: vec![] }); doc.tracks.last_mut().unwrap() }
        };
        t.keys.retain(|k| k.frame < from - 0.5 || k.frame > to + 0.5);
        t.keys.push(Key { frame: from, value: start, interp: Interp::Ease });
        if a.back {
            let mid = ((from + to) / 2.0).round();
            t.keys.push(Key { frame: mid, value: target, interp: Interp::Ease });
            t.keys.push(Key { frame: to, value: start, interp: Interp::Ease });
            keys += 3;
        } else {
            t.keys.push(Key { frame: to, value: target, interp: Interp::Ease });
            keys += 2;
        }
        t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
        touched.insert(i);
    }
    // رجل أو إيد عليها هدف IK: الهدف ينتقل وياها. وإذا بس الجسم تحرك تبقى القدم ثابتة بمكانها،
    // إلا إذا الجسم كله انقلب (نوم، وقوع): القدم تدور وياه وإلا الرجلين تنطوي.
    let pins: Vec<Pin> = doc.fx.iter().filter_map(|f| match f {
        crate::fx::Fx::IkPin { chain, target, .. } => {
            let c = doc.ik_chains.iter().find(|c| c.id == *chain)?;
            let idx: Vec<usize> = c.bones.iter().filter_map(|b| doc.bone_index(*b)).collect();
            let t = doc.bone_index(*target)?;
            ((idx.iter().any(|i| touched.contains(i)) || ancestors(doc, *idx.first()?).iter().any(|a| spun.contains(a))) && !touched.contains(&t)).then_some((t, *idx.last()?, *chain))
        }
        _ => None,
    }).collect();
    if !pins.is_empty() {
        let mut frames = vec![];
        let mut f = from;
        while f < to { frames.push(f); f += 1.0; }
        frames.push(to);
        pins_follow(doc, &pins, &frames, from, to);
        touched.extend(pins.iter().map(|p| p.0));
    }
    let sats: Vec<(usize, usize)> = satellites(doc, &rs).into_iter().filter(|(i, j)| !touched.contains(i) && (touched.contains(j) || ancestors(doc, *j).iter().any(|a| touched.contains(a)))).collect();
    if !sats.is_empty() {
        let frames: Vec<f32> = (from as i64..=to as i64).map(|f| f as f32).collect();
        satellites_follow(doc, &sats, &frames, from, to);
        touched.extend(sats.iter().map(|s| s.0));
    }
    rep.bones = touched.len();
    keep_before(doc, &kept, from);
    note_move(doc, from, to);
    rep.keys = keys;
    if keys == 0 { return Err(format!("ما انكتبت أي وضعية: {}", rep.warnings.join("، "))); }
    Ok(rep)
}

/// اتجاه وجه الشخصية بالرسم الأصلي: 1 يمين، -1 يسار (الرأس قدام الجذر).
pub fn rest_facing(doc: &Document) -> f32 {
    if doc.bones.is_empty() { return 1.0; }
    let rs = roles(doc);
    let rest = crate::rig::world(doc, &crate::rig::rest_locals(doc));
    let root_i = root_of(doc, &rs);
    // الذيل ورا الشخصية: أوضح علامة للاتجاه. بعدين الرأس قدام الجذر.
    let tail = rs.iter().position(|r| matches!(r, Role::Tail(_)));
    if let Some(t) = tail {
        let d = rest[t].tx - rest[root_i].tx;
        if d.abs() > 8.0 { return -d.signum(); }
    }
    match rs.iter().position(|r| *r == Role::Head) {
        Some(h) if (rest[h].tx - rest[root_i].tx).abs() > 8.0 => (rest[h].tx - rest[root_i].tx).signum(),
        _ => 1.0,
    }
}

/// حدود الشخصية الفعلية (الطبقات المربوطة بالعظام) عند إطار: [x0, y0, x1, y1]، أو None إذا ماكو شي مرسوم.
pub fn char_bounds(doc: &Document, frame: f32) -> Option<[f32; 4]> {
    let ctx = crate::render::frame_ctx(doc, frame);
    let fi = frame.max(0.0) as u32;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (li, l) in doc.layers.iter().enumerate() {
        let rigged = l.bone.is_some() || l.cells.iter().any(|c| c.strokes.iter().any(|s| s.skin.is_some()));
        if !rigged || !l.visible { continue; }
        for sh in crate::render::layer_shapes(doc, &ctx, li, fi, None) {
            for p in sh { x0 = x0.min(p.0); y0 = y0.min(p.1); x1 = x1.max(p.0); y1 = y1.max(p.1); }
        }
    }
    if x0 > x1 { None } else { Some([x0, y0, x1, y1]) }
}
