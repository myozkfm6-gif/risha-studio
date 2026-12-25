//! مشي الحيوانات: الأرجل تنعرف من شكل الهيكل (كل سلسلة توصل للأرض)، مهما كان عددها وأسماؤها،
//! وكل عدد إله توقيته الحقيقي: مشي رباعي بأربع ضربات، خبب بالقطر، ركض بمرحلة طيران، قفز أرنب، وست أرجل بمثلثين.
//! القدم الواقفة ثابتة على الأرض بالبكسل.
use crate::geom::{wrap_angle, Affine};
use crate::anim::Local;
use crate::model::*;
use crate::perform::{lay, two_bone, Live, Puppet};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::f32::consts::PI;

pub const GAITS: &[(&str, &str)] = &[("walk", "مشي"), ("trot", "خبب"), ("run", "ركض"), ("hop", "قفز")];

#[derive(Clone, Debug, Deserialize)]
pub struct GaitArgs {
    pub kind: String,
    pub from: f32,
    pub to: f32,
    /// بالبكسل؛ بدونها تلقائي حسب طول الرجل. صفر = بمكانه.
    #[serde(default)] pub distance: Option<f32>,
    /// 1 يمين، -1 يسار، 0 حسب وجهه.
    #[serde(default)] pub direction: f32,
    #[serde(default)] pub strength: Option<f32>,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Gaited { pub legs: usize, pub keys: usize, pub distance: f32, pub cycle: f32, /** أكبر زحلقة لقدم واقفة بالبكسل */ pub slip: f32 }

#[derive(Clone, Debug)]
pub struct Limb { pub chain: Vec<usize>, pub tip: (f32, f32), pub len: f32, pair: usize, side: usize }

fn kids(doc: &Document) -> Vec<Vec<usize>> {
    let mut k = vec![vec![]; doc.bones.len()];
    for (i, b) in doc.bones.iter().enumerate() { if let Some(p) = b.parent.and_then(|p| doc.bone_index(p)) { k[p].push(i); } }
    k
}
fn under(k: &[Vec<usize>], i: usize) -> Vec<usize> { let mut v = vec![i]; let mut j = 0; while j < v.len() { v.extend(&k[v[j]]); j += 1; } v }

/// وضعية الوقوف: وضع الرسم، بس الجذر مثل ما هو بالمشهد (ملفات موهو ممكن ترسم الشخصية مقلوبة وتعدلها بالجذر).
pub fn stand_locals(doc: &Document, frame: f32, root: usize) -> Vec<Local> {
    let mut l = crate::rig::rest_locals(doc);
    let now = crate::anim::evaluate_keys(doc, frame).locals[root];
    let rot = l[root].rot;
    l[root] = now;
    if wrap_angle(now.rot - rot).abs() < 1.0 { l[root].rot = rot; }
    l
}

/// كل الأرجل الي توصل للأرض، مرتبة من الورا لگدام.
pub fn limbs(doc: &Document, w: &[Affine], frame: f32, facing: f32) -> Vec<Limb> {
    let Some(b) = crate::presets::char_bounds(doc, frame) else { return vec![] };
    let h = (b[3] - b[1]).max(1.0);
    // عظام ترسم شي ظاهر: الاتجاهات المخفية (3/4 يسار، گدام...) إلها أرجلها ومو مطلوبة
    let ctx = crate::render::frame_ctx(doc, frame);
    let mut seen: BTreeSet<Id> = BTreeSet::new();
    for (li, l) in doc.layers.iter().enumerate() { if l.visible && ctx.pose.layer_opacity[li] > 0.05 { seen.extend(crate::intel::layer_influence(l).0); } }
    let k = kids(doc);
    let roles = crate::presets::bone_roles(doc);
    let bad = |i: usize| { let r = roles[i].1.as_str(); r.starts_with("tail") || r.starts_with("head") || r.starts_with("ear") || r.starts_with("hair") || r.starts_with("wing") || r.starts_with("neck") || r == "root" };
    let goals: BTreeSet<Id> = doc.fx.iter().filter_map(|f| match f { crate::fx::Fx::IkPin { target, .. } => Some(*target), _ => None }).collect();
    let end = |i: usize| w[i].apply(doc.bones[i].length, 0.0);
    // أوطى نقطة للعظام نفسها: بعض الرسوم ترسم ظل تحت القدم
    let low = (0..doc.bones.len()).filter(|&i| !bad(i) && doc.bones[i].parent.is_some() && !goals.contains(&doc.bones[i].id)).map(|i| end(i).1.max(w[i].ty)).fold(f32::MIN, f32::max).min(b[3] + h * 0.05);
    let down: Vec<usize> = (0..doc.bones.len()).filter(|&i| {
        let bn = &doc.bones[i];
        k[i].is_empty() && bn.length > 1.0 && bn.parent.is_some() && !bad(i) && !goals.contains(&bn.id) && { let mut x = Some(i); let mut ok = false; for _ in 0..2 { if let Some(j) = x { ok |= seen.contains(&doc.bones[j].id); x = doc.bones[j].parent.and_then(|p| doc.bone_index(p)); } } ok } && end(i).1.max(w[i].ty) > low - h * 0.16
    }).collect();
    let mut out: Vec<Limb> = vec![];
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for &leaf in &down {
        if used.contains(&leaf) { continue; }
        let mut chain = vec![leaf];
        let mut at = leaf;
        while let Some(p) = doc.bones[at].parent.and_then(|p| doc.bone_index(p)) {
            if bad(p) || doc.bones[p].parent.is_none() || doc.bones[p].length <= 1.0 { break; }
            let u = under(&k, p);
            if u.iter().any(|&x| bad(x)) { break; }
            // عظمة تحمل أكثر من رجل هي ورك أو جسم؛ أصابع نفس القدم عادي
            if u.iter().any(|&x| down.contains(&x) && x != leaf && (end(x).0 - end(leaf).0).abs() > h * 0.12) { break; }
            // اثنين يوصلون للأرض من مفصل عالي: رجلين متراكبات
            if u.iter().any(|&x| down.contains(&x) && x != leaf) && w[p].ty < low - h * 0.3 && k[p].iter().filter(|&&c| under(&k, c).iter().any(|x| down.contains(x))).count() > 1 { break; }
            chain.push(p); at = p;
        }
        chain.reverse();
        for x in under(&k, chain[0]) { used.insert(x); }
        let last = *chain.last().unwrap();
        let (a, z) = ((w[chain[0]].tx, w[chain[0]].ty), end(last));
        let len = (z.0 - a.0).hypot(z.1 - a.1);
        if len < h * 0.06 || z.1 - a.1 < len * 0.35 { continue; }
        out.push(Limb { chain, tip: (doc.bones[last].length, 0.0), len, pair: 0, side: 0 });
    }
    // قطع صغيرة قريبة من الأرض (حذاء، فرو) مو أرجل
    let long = out.iter().map(|l| l.len).fold(0.0, f32::max);
    out.retain(|l| l.len > long * 0.5);
    // إيد طويلة نازلة تنربط أعلى من الأرجل: مو رجل
    let arm = |l: &Limb| { let r = roles[l.chain[0]].1.as_str(); r.starts_with("arm") || r.starts_with("forearm") };
    let hips: Vec<f32> = out.iter().filter(|l| !arm(l)).map(|l| w[l.chain[0]].ty).collect();
    if hips.len() >= 2 { let y = hips.iter().sum::<f32>() / hips.len() as f32; out.retain(|l| !arm(l) || w[l.chain[0]].ty > y - h * 0.12); }
    // الهيكل البسيط (عظمة رجل بدون قدم): الأدوار تعرفه
    if out.len() < 2 {
        let v: Vec<Limb> = crate::presets::legs_of(doc).into_iter().map(|g| Limb { chain: std::iter::once(g.thigh).chain(g.shin).collect(), tip: g.local(), len: g.len, pair: 0, side: 0 }).collect();
        if v.len() > out.len() { out = v; }
    }
    out.sort_by(|p, q| (w[p.chain[0]].tx * facing).total_cmp(&(w[q.chain[0]].tx * facing)));
    let n = out.len();
    let x = |l: &Limb| w[l.chain[0]].tx;
    let wide = (b[2] - b[0]).max(1.0);
    if n == 2 && (x(&out[0]) - x(&out[1])).abs() > wide * 0.28 { out[1].pair = 1; }
    else if n == 3 { let lone = if (x(&out[0]) - x(&out[1])).abs() > (x(&out[1]) - x(&out[2])).abs() { [(0, 0), (1, 0), (1, 1)] } else { [(0, 0), (0, 1), (1, 0)] }; for (l, (p, s)) in out.iter_mut().zip(lone) { l.pair = p; l.side = s; } }
    else { for (i, l) in out.iter_mut().enumerate() { l.pair = i / 2; l.side = i % 2; } }
    out
}

/// (الطور، نسبة الوقوف)
fn beat(kind: &str, l: &Limb, pairs: usize) -> (f32, f32) {
    let s = l.side as f32 * 0.5;
    match (kind, pairs) {
        ("hop", _) => (0.0, 0.42),
        ("run", 1) => (s, 0.36), ("trot", 1) => (s, 0.45), (_, 1) => (s, 0.6),
        ("walk", 2) => (s + l.pair as f32 * 0.25, 0.64),
        ("trot", 2) => (s + l.pair as f32 * 0.5, 0.48),
        ("run", 2) => (l.side as f32 * 0.1 + l.pair as f32 * 0.55, 0.3),
        (k, _) => (s + l.pair as f32 * 0.5, if k == "walk" { 0.62 } else { 0.5 }),
    }
}

pub fn gait(doc: &mut Document, a: &GaitArgs) -> Result<Gaited, String> {
    if doc.bones.is_empty() { return gait_drawn(doc, a); }
    let from = a.from.max(0.0).round();
    let now = facing_now(doc, from);
    let shown = now * crate::facing::side(doc, from);
    let want = if a.direction != 0.0 { a.direction.signum() } else { shown };
    crate::facing::directed(doc, from, now, want, |d, dir| gait_drawn(d, &GaitArgs { direction: dir, kind: a.kind.clone(), ..*a }))
}

/// اتجاه الوجه بالمشهد بدون المراية: بعض الملفات تقلب الشخصية عن وضع رسمها.
fn facing_now(doc: &Document, from: f32) -> f32 {
    let face = crate::presets::rest_facing(doc);
    let Some(root) = Puppet::build(doc, from, true).root.and_then(|r| doc.bone_index(r)) else { return face };
    let w = crate::rig::world(doc, &stand_locals(doc, from, root));
    let rest = crate::presets::base_world(doc);
    if (0..w.len()).map(|i| (rest[i].tx - rest[root].tx) * (w[i].tx - w[root].tx)).sum::<f32>() < 0.0 { -face } else { face }
}

fn gait_drawn(doc: &mut Document, a: &GaitArgs) -> Result<Gaited, String> {
    if !GAITS.iter().any(|g| g.0 == a.kind) { return Err(format!("مشية غير معروفة: {}. الموجود: {}", a.kind, GAITS.iter().map(|g| g.0).collect::<Vec<_>>().join("، "))); }
    let from = a.from.max(0.0).round();
    let n = (a.to - from).round() as i64 + 1;
    if n < 6 { return Err("المدة قصيرة".into()); }
    let p = Puppet::build(doc, from, true);
    let root = p.root.and_then(|r| doc.bone_index(r)).ok_or("الشخصية ما بيها عظمة أساسية")?;
    let face = crate::presets::rest_facing(doc);
    let b0 = stand_locals(doc, from, root);
    let w_now = crate::rig::world(doc, &b0);
    let rest = crate::presets::base_world(doc);
    // اتجاه الوجه الحالي: هل المشهد يقلب الشخصية يمين ويسار عن وضع الرسم؟
    let turned = (0..w_now.len()).map(|i| (rest[i].tx - rest[root].tx) * (w_now[i].tx - w_now[root].tx)).sum::<f32>() < 0.0;
    let facing = if turned { -face } else { face };
    let mut ls = limbs(doc, &w_now, from, facing);
    // وضع الرسم مو وقفة (بعض ملفات موهو ترسم الأرجل مفروشة): نعتمد وضعية الإطار نفسه
    let mut stance: Option<Vec<Local>> = None;
    if ls.len() < 4 {
        let now = crate::anim::evaluate_keys(doc, from).locals;
        let v = limbs(doc, &crate::rig::world(doc, &now), from, facing);
        if v.len() > ls.len() { ls = v; stance = Some(now); }
    }
    // شخصية تباوع علينا: الخطوة لگدام ما تبين يمين ويسار، بس رفعة رجل
    let front = {
        let xs: Vec<f32> = ls.iter().map(|l| w_now[l.chain[0]].tx).collect();
        let (lo, hi) = (xs.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max));
        let hx = p.head.and_then(|h| doc.bone_index(h)).map(|h| w_now[h].tx);
        let mid = hx.is_some_and(|x| x > lo + (hi - lo) * 0.2 && x < hi - (hi - lo) * 0.2);
        let m = ls.iter().map(|l| l.len).fold(0.0, f32::max);
        if mid && ls.len() >= 3 { 0.12 } else if mid && hi - lo > m * 0.5 { 0.5 } else { 1.0 }
    };
    if ls.is_empty() { return Err("ما لگيت أرجل توصل للأرض".into()); }
    // رجلين بس: زوج واحد يتبادل مهما جان بين الوركين (مو أمامية وخلفية)
    if ls.len() == 2 { for (i, l) in ls.iter_mut().enumerate() { l.pair = 0; l.side = i; } }
    let pairs = ls.iter().map(|l| l.pair).max().unwrap() + 1;
    let fps = doc.fps.max(1) as f32;
    let len = ls.iter().map(|l| l.len).sum::<f32>() / ls.len() as f32;
    let k = a.strength.unwrap_or(1.0).clamp(0.2, 2.0);
    let duty = beat(&a.kind, &ls[0], pairs).1;
    // خطوة الرجل نسبة لطولها، والدورة حسب حجم الحيوان (الصغير أسرع)
    let (reach, secs, lift) = match a.kind.as_str() { "trot" => (0.62, 0.62, 0.20), "run" => (0.85, 0.5, 0.26), "hop" => (0.9, 0.72, 0.22), _ => (0.5, 1.05, 0.15) };
    let size = (len / (doc.height as f32 * 0.25)).sqrt().clamp(0.65, 1.25);
    let mut cyc = secs * size * fps;
    let mut stride = if a.kind == "hop" { len * 1.7 * k } else { len * reach * k * front / duty };
    let total = (n - 1) as f32;
    match a.distance {
        Some(d) if d.abs() > 1.0 => {
            // المسافة مفروضة: عدد خطوات كامل، والباقي يتقسم بين طول الخطوة وسرعتها
            let m = (d.abs() / stride).round().max(1.0).max((total / (cyc * 1.5)).round());
            stride = d.abs() / m; cyc = total / m;
        }
        _ => { let m = (total / cyc).round().max(1.0); cyc = total / m; }
    }
    let still = a.distance.is_some_and(|d| d.abs() <= 1.0);
    // الاتجاه: نقلب الشخصية بمحورها إذا رايحة عكس وجهها
    let dir = if a.direction != 0.0 { a.direction.signum() } else { facing };
    let flip = dir != facing;
    let upright = rest[root].b.abs() > rest[root].a.abs();
    let run = if still { 0.0 } else { stride };
    let mut out = Gaited { legs: ls.len(), distance: run * total / cyc, cycle: cyc, ..Default::default() };
    let roles = crate::presets::bone_roles(doc);
    let tails: Vec<usize> = (0..doc.bones.len()).filter(|&i| roles[i].1.starts_with("tail")).collect();
    let head = p.head.and_then(|h| doc.bone_index(h));
    // وضعية الوقوف: وضع الرسم بمكان الشخصية الحالي
    let start = b0[root];
    let mut lives = Vec::with_capacity(n as usize);
    // أبعد ما توصله كل رجل من وركها
    let span: Vec<f32> = { let w = crate::rig::world(doc, &{ let mut l = b0.clone(); if let Some(s) = &stance { l.clone_from(s); } l }); ls.iter().map(|g| { let mut v: Vec<(f32, f32)> = g.chain.iter().map(|&i| (w[i].tx, w[i].ty)).collect(); v.push(w[*g.chain.last().unwrap()].apply(g.tip.0, g.tip.1)); if v.len() > 3 { v.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum::<f32>() * 0.97 } else { v.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum::<f32>() * 0.998 } }).collect() };
    let mut plant: Vec<Option<(f32, f32)>> = vec![None; ls.len()];
    for i in 0..n {
        let f = from + i as f32;
        let t = i as f32 / cyc;
        let mut l = crate::anim::evaluate_keys(doc, f).locals;
        let mut live = Live::default();
        let mut moved = vec![];
        // الأرجل والجذر من وضع الرسم، والباقي (الوجه، العيون) من الخط الزمني
        for x in ls.iter().flat_map(|x| x.chain.iter()) { if let Some(s) = &stance { l[*x] = s[*x]; continue; } let r = &doc.bones[*x]; l[*x].rot = r.rot; l[*x].x = r.x; l[*x].y = r.y; }
        l[root] = start;
        if flip { if upright { l[root].sy = -l[root].sy; } else { l[root].sx = -l[root].sx; } }
        let stand = crate::rig::world(doc, &l);
        // الجسم
        let hop = if a.kind == "hop" { let u = t.fract(); if u < duty { (0.0, u / duty) } else { ((u - duty) / (1.0 - duty), 1.0) } } else { (0.0, 0.0) };
        let (mut x, mut y, mut pitch) = (run * t, 0.0, 0.0);
        let c = |m: f32, o: f32| (2.0 * PI * (t * m + o)).cos();
        match a.kind.as_str() {
            "hop" => {
                let u = hop.0;
                x = run * (t.floor() + u);
                // ينكبس قبل القفزة، يطير بقوس، وينكبس عند الهبوط
                let squat = if u == 0.0 { (PI * hop.1).sin() * 0.22 } else { 0.0 };
                y = (squat - 4.0 * u * (1.0 - u) * 0.75 * k) * len;
                pitch = if u > 0.0 { -0.22 * (PI * u).cos() } else { -0.08 * (2.0 * PI * hop.1).sin() };
            }
            "run" if pairs >= 2 => { y = (0.05 - 0.11 * c(1.0, -0.38)) * len * k; pitch = 0.07 * k * c(1.0, 0.0); }
            "run" => { y = 0.06 * len * k * c(2.0, -0.18); pitch = 0.0; }
            "trot" => y = 0.04 * len * k * c(2.0, -0.2),
            _ => { y = 0.02 * len * k * c(2.0, -0.15); if pairs >= 2 { pitch = 0.012 * c(2.0, 0.1); } }
        }
        let mut goals = vec![];
        for (n, g) in ls.iter().enumerate() {
            let (ph, duty) = beat(&a.kind, g, pairs);
            let tip = *g.chain.last().unwrap();
            let hip = (stand[g.chain[0]].tx, stand[g.chain[0]].ty);
            let z = stand[tip].apply(g.tip.0, g.tip.1);
            // رسمة بنص خطوة: القدم ترجع يم وركها
            let z = (hip.0 + (z.0 - hip.0).clamp(-0.3 * g.len, 0.3 * g.len), z.1);
            let (dx, dy, swing);
            if a.kind == "hop" {
                let u = hop.0;
                // الورا يدفع لآخر لحظة والگدام يوصل قبل
                let lead = if g.pair > 0 { 0.10 } else { -0.05 };
                let q = if u == 0.0 { 0.0 } else { ((u + lead * (PI * u).sin()).clamp(0.0, 1.0)).powf(if g.pair > 0 { 0.8 } else { 1.25 }) };
                dx = run * (t.floor() + q);
                dy = -4.0 * u * (1.0 - u) * 0.75 * k * len - (PI * u).sin() * lift * 1.6 * len;
                swing = (PI * u).sin();
            } else {
                let u = (t + ph).rem_euclid(1.0);
                let exc = stride * duty;
                if u < duty { dx = run * t + exc * (0.5 - u / duty); dy = 0.0; swing = 0.0; }
                else {
                    let q = (u - duty) / (1.0 - duty);
                    // تقلع وتنزل بنفس سرعة الأرض تقريباً: منحنى هيرمت بدل خط
                    let m = -exc * (1.0 - duty) / duty * 0.5;
                    let (q2, q3) = (q * q, q * q * q);
                    let e = -exc * 0.5 + exc * (3.0 * q2 - 2.0 * q3) + m * (q3 - 2.0 * q2 + q) + m * (q3 - q2);
                    dx = run * t + e; dy = -(PI * q.powf(0.85)).sin() * lift * g.len * k; swing = (PI * q).sin();
                }
            }
            goals.push(((z.0 + dx * dir, z.1 + dy), swing, dy));
            // الورك ينزل بقدر ما تحتاج القدم الواقفة حتى توصل: لا تنقلع ولا تتمطط
            if swing == 0.0 || dy == 0.0 {
                let (sn, cs) = (pitch * dir).sin_cos();
                let (rx, ry) = (hip.0 - stand[root].tx, hip.1 - stand[root].ty);
                let h = (stand[root].tx + rx * cs - ry * sn, stand[root].ty + rx * sn + ry * cs);
                let w = (z.0 + dx * dir - (h.0 + x * dir)).abs();
                let high = (span[n] * span[n] - w * w).max(0.0).sqrt();
                y = y.max(z.1 + dy - high - h.1);
            }
        }
        let par = doc.bones[root].parent.and_then(|q| doc.bone_index(q)).and_then(|q| stand[q].invert());
        let v = (x * dir, y);
        let v = par.map_or(v, |m| (m.a * v.0 + m.c * v.1, m.b * v.0 + m.d * v.1));
        l[root].x += v.0; l[root].y += v.1;
        l[root].rot += pitch * dir * crate::rig::turn_sign(doc, &stand, root);
        // الراس يعاكس الجسم فيبقى ثابت بالنظر
        if let Some(h) = head {
            let bob = match a.kind.as_str() { "walk" => 0.05 * k * c(if pairs == 1 { 2.0 } else { 1.0 }, 0.2), "run" => -pitch * 0.9, "hop" => -pitch * 0.7, _ => 0.02 * c(2.0, 0.1) };
            l[h].rot += bob * dir * crate::rig::turn_sign(doc, &stand, h);
            live.bones.push((doc.bones[h].id, Channel::Rot, l[h].rot));
        }
        for (q, &i) in tails.iter().enumerate() {
            l[i].rot += (0.10 + 0.03 * q as f32).min(0.25) * k * (2.0 * PI * (t * if a.kind == "walk" { 1.0 } else { 2.0 }) - q as f32 * 0.6).sin();
            live.bones.push((doc.bones[i].id, Channel::Rot, l[i].rot));
        }
        for (n, g) in ls.iter().enumerate() {
            let (to, swing, dy) = goals[n];
            let tip = *g.chain.last().unwrap();
            leg(doc, &mut l, g, &stand, to, swing, dir, pairs);
            for x in &g.chain { live.bones.push((doc.bones[*x].id, Channel::Rot, l[*x].rot)); moved.push(doc.bones[*x].id); }
            // قياس الزحلقة الحقيقية
            let e = crate::rig::world(doc, &l)[tip].apply(g.tip.0, g.tip.1);
            if swing == 0.0 && !still && dy == 0.0 { if let Some(q) = plant[n] { out.slip = out.slip.max((e.0 - q.0).abs()); } else { plant[n] = Some(e); } } else { plant[n] = None; }
        }
        let id = doc.bones[root].id;
        live.bones.extend([(id, Channel::X, l[root].x), (id, Channel::Y, l[root].y), (id, Channel::Rot, l[root].rot)]);
        if flip { live.bones.push(if upright { (id, Channel::Sy, l[root].sy) } else { (id, Channel::Sx, l[root].sx) }); }
        p.attach(doc, &l, &rest, &moved, &mut live);
        lives.push(live);
    }
    out.keys = lay(doc, lives, from, &Default::default(), None, false, false).1;
    Ok(out)
}

/// يوصّل رجل من أي عدد مفاصل لنقطة: المفصل الأخير ينطوي بالهوا، والقدم تبقى مستوية وهي واقفة.
fn leg(doc: &Document, l: &mut [crate::anim::Local], g: &Limb, stand: &[Affine], to: (f32, f32), swing: f32, dir: f32, pairs: usize) {
    let c = &g.chain;
    let tip = *c.last().unwrap();
    let w = crate::rig::world(doc, l);
    if c.len() == 1 {
        let (o, e) = ((w[tip].tx, w[tip].ty), w[tip].apply(g.tip.0, g.tip.1));
        l[tip].rot += wrap_angle((to.1 - o.1).atan2(to.0 - o.0) - (e.1 - o.1).atan2(e.0 - o.0)) * crate::rig::turn_sign(doc, &w, tip);
        return;
    }
    let (a, m, z) = ((stand[c[0]].tx, stand[c[0]].ty), (stand[c[1]].tx, stand[c[1]].ty), stand[tip].apply(g.tip.0, g.tip.1));
    let cross = (z.0 - a.0) * (m.1 - a.1) - (z.1 - a.1) * (m.0 - a.0);
    let hind = pairs >= 2 && g.pair == 0;
    // مثل ما مرسومة؛ الرجل المستقيمة: ركبة الگدام لگدام، وعرقوب الورا لورا
    let want = if cross.abs() > 0.03 * g.len * g.len { cross.signum() } else if hind { dir } else { -dir };
    // آخر جزء (رسغ/قدم): ينثني لورا بالهوا، ويرجع لوضع الرسم وهو واقف
    if c.len() >= 3 {
        let flat = |l: &mut [crate::anim::Local]| {
            let w = crate::rig::world(doc, l);
            let ang = |m: &Affine| m.b.atan2(m.a);
            let foot = doc.bones[tip].length < g.len * 0.45;
            let lay = if foot { ang(&stand[tip]) + swing * 0.7 * dir } else { ang(&w[tip]) + swing * 0.5 * dir };
            l[tip].rot += wrap_angle(lay - ang(&w[tip])) * crate::rig::turn_sign(doc, &w, tip);
        };
        for _ in 0..3 {
            flat(l);
            // الهدف لمفصل القدم: نطرح القدم المستوية ونحل المفصلين الي قبلها
            let w = crate::rig::world(doc, l);
            let e = w[tip].apply(g.tip.0, g.tip.1);
            let mid = c[c.len() - 1];
            let ank = (to.0 - (e.0 - w[mid].tx), to.1 - (e.1 - w[mid].ty));
            let inv = match w[c[1]].invert() { Some(i) => i, None => return };
            let local = inv.apply(w[mid].tx, w[mid].ty);
            two_bone(doc, l, c[0], c[1], local, ank, want);
        }
        flat(l);
    } else { two_bone(doc, l, c[0], c[1], g.tip, to, want); }
}

/// أرجل الشخصية بأول المشهد (للعرض).
pub fn limbs_of(doc: &Document) -> Vec<Limb> {
    let Some(root) = Puppet::build(doc, 0.0, true).root.and_then(|r| doc.bone_index(r)) else { return vec![] };
    limbs(doc, &crate::rig::world(doc, &stand_locals(doc, 0.0, root)), 0.0, crate::presets::rest_facing(doc))
}
