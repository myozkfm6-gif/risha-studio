//! وجه الشخصية: الرمش والفم والحواجب والنظر مهما جانت طريقة صنعها بموهو: قرص ذكي، طبقة تبديل، أو عظام.
//! ما نعتمد على الاسم وحده: الاسم يدلنا وين الفم والعين، وبعدها نقيس الرسمة نفسها (شكد مفتوحة، عريضة، تبتسم، الحاجب وين مايل).
use crate::anim::Pose;
use crate::geom::Affine;
use crate::model::*;
use crate::render::FrameCtx;
use crate::smart;
use crate::speech::Mouth;

/// طريقة الوصول لشكل: زاوية قرص أو خيار بطبقة تبديل.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way { Dial { bone: Id, angle: f32 }, Switch { id: Id, option: u32 } }

/// قياس فم: انفتاح وعرض 0..1، وانحناء الزوايا (موجب = ابتسامة).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape { pub open: f32, pub wide: f32, pub curve: f32 }

/// قياس الحواجب مقارنة بالراحة: رفعة (موجب فوگ) وميلان (موجب = معصّب، سالب = حزين).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brow { pub raise: f32, pub tilt: f32 }

/// كل ما يتحكم بوجه الشخصية.
#[derive(Clone, Debug, Default)]
pub struct Face {
    /// لكل جزء رمش: (مفتوح، مسكّر، يقبل نص تسكيرة؟)
    pub blink: Vec<(Way, Way, bool)>,
    /// لكل فم: أشكاله المقيسة (أولها الراحة) وهل هو قرص كلام بدون طبقة تبديل
    pub mouths: Vec<Vec<(Way, Shape)>>,
    pub talk: Vec<Vec<(Way, Shape)>>,
    pub brows: Vec<Vec<(Way, Brow)>>,
    /// عظام الحواجب المباشرة: (رقم العظمة، +1 يسار المركز / -1 يمينه)
    pub brow_bones: Vec<(usize, f32)>,
}

fn has(n: &str, keys: &[&str]) -> bool { let n = n.to_lowercase(); keys.iter().any(|k| n.contains(k)) }
fn is_blink(n: &str) -> bool { has(n, &["blink", "رمش", "eye close", "eyes close", "eye_close", "eyelid", "eyelids", "جفن"]) }
fn is_brow(n: &str) -> bool { has(n, &["brow", "حاجب", "حواجب"]) }
fn is_talk(n: &str) -> bool { has(n, &["visem", "visms", "vism", "lip_sync", "lip sync", "lipsync", "phoneme", "talk", "كلام", "حچي"]) }
fn is_mouth(n: &str) -> bool { is_talk(n) || (has(n, &["mouth", "smile", "boca", "فم", "شفا"]) && !has(n, &["flip"])) }

fn t_max(sb: &SmartBone) -> f32 { sb.curve.iter().map(|c| c[1]).fold(0.0, f32::max) }

/// وضعية الراحة مع قرص على وقت معيّن (وخيارات تبديل مفروضة).
fn ctx_at(doc: &Document, base: &Pose, dial: Option<(Id, f32)>, sw: Option<(Id, u32)>) -> FrameCtx {
    let mut p = base.clone();
    if let Some((b, a)) = dial { if let Some(i) = doc.bone_index(b) { p.locals[i].rot = a; } }
    smart::apply(doc, 0.0, &mut p);
    if let Some((id, o)) = sw {
        if let Some(si) = doc.switches.iter().position(|s| s.id == id) {
            let s = &doc.switches[si];
            for (oi, opt) in s.options.iter().enumerate() { for l in &opt.layers { if let Some(li) = doc.layer_index(*l) { p.layer_opacity[li] = if oi as u32 == o { doc.layers[li].opacity } else { 0.0 }; } } }
        }
    }
    let world = crate::rig::world(doc, &p.locals);
    let skin = crate::rig::skin_matrices(doc, &world);
    FrameCtx { pose: p, world, skin, warps: vec![], turned: vec![] }
}

/// الطبقات والخطوط الي يأثر عليها قرص.
fn touched(doc: &Document, sb: &SmartBone) -> Vec<(usize, Option<Id>)> {
    use std::collections::BTreeSet;
    let (mut strokes, mut layers, mut bones) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for s in &sb.samples {
        strokes.extend(s.points.iter().filter(|p| p.1.iter().any(|o| o[0].abs() + o[1].abs() > 0.3)).map(|p| p.0));
        layers.extend(s.vis.iter().map(|v| v.0));
        bones.extend(s.bones.iter().filter(|b| b.1.iter().any(|v| v.abs() > 1e-3)).map(|b| b.0));
        for (id, _) in &s.switch { if let Some(w) = doc.switches.iter().find(|w| w.id == *id) { layers.extend(w.options.iter().flat_map(|o| o.layers.iter().copied())); } }
    }
    let mut out = vec![];
    for (li, l) in doc.layers.iter().enumerate() {
        if !l.visible { continue; }
        if layers.contains(&l.id) || l.bone.map_or(false, |b| bones.contains(&b)) { out.push((li, None)); continue; }
        for s in l.cells.first().map(|c| c.strokes.as_slice()).unwrap_or(&[]) {
            if strokes.contains(&s.id) || s.skin.as_ref().and_then(|w| w.first()).map_or(false, |w| bones.contains(&w.b0)) { out.push((li, Some(s.id))); }
        }
    }
    out
}

type Pts = Vec<(f32, f32)>;

/// شكل كل خط ظاهر من القائمة بهالوضعية.
fn shapes(doc: &Document, ctx: &FrameCtx, list: &[(usize, Option<Id>)]) -> Vec<Pts> {
    let mut out = vec![];
    for (li, only) in list {
        if ctx.pose.layer_opacity[*li] < 0.05 { continue; }
        let l = &doc.layers[*li];
        for s in l.cells.first().map(|c| c.strokes.as_slice()).unwrap_or(&[]) {
            if only.map_or(false, |o| o != s.id) || s.points.len() < 2 { continue; }
            out.push(crate::render::posed_points(doc, ctx, l, s).into_iter().map(|p| (p.0, p.1)).collect());
        }
        if only.is_none() {
            if let Some(i) = &l.image {
                if let Some(r) = crate::render::region_of(i, ctx.pose.layer_region[*li]) {
                    let m = crate::render::image_matrix(doc, ctx, l, i, r);
                    out.push([(0.0, 0.0), (r[2], 0.0), (r[2], r[3]), (0.0, r[3])].iter().map(|p| m.apply(p.0, p.1)).collect());
                }
            }
        }
    }
    out
}

fn bbox(p: &Pts) -> [f32; 4] { p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, q| [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]) }

/// قرص الفم يلمس الأسنان واللحية هم، وهذني مقاسهم ثابت: نخلي الي شكلها يتغير بس (الشفايف)، وإلا كل الأشكال تنقاس مسكّرة.
fn only_lips(seen: &mut [(Way, Vec<Pts>)]) {
    let n = seen.first().map_or(0, |x| x.1.len());
    if n < 2 || seen.iter().any(|x| x.1.len() != n) { return; }
    let score: Vec<f32> = (0..n).map(|i| {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for x in seen.iter() { let b = bbox(&x.1[i]); for (k, v) in [b[2] - b[0], b[3] - b[1]].into_iter().enumerate() { lo[k] = lo[k].min(v); hi[k] = hi[k].max(v); } }
        (hi[0] - lo[0] + hi[1] - lo[1]) / (hi[0] + hi[1]).max(1.0)
    }).collect();
    let top = score.iter().copied().fold(0.0, f32::max);
    if top < 0.08 { return; }
    for x in seen.iter_mut() { let mut i = 0; x.1.retain(|_| { i += 1; score[i - 1] >= top * 0.4 }); }
}

/// (ارتفاع، عرض، انحناء) الفم بالبكسل.
fn mouth_raw(s: &[Pts]) -> Option<(f32, f32, f32)> {
    let b: Vec<[f32; 4]> = s.iter().map(bbox).collect();
    let main = (0..b.len()).max_by(|&i, &j| (b[i][2] - b[i][0]).total_cmp(&(b[j][2] - b[j][0])))?;
    let w = b[main][2] - b[main][0];
    if w < 0.5 { return None; }
    let h = b.iter().filter(|x| x[2] - x[0] > 0.35 * w).map(|x| x[3] - x[1]).fold(0.0, f32::max);
    // الزوايا مقابل النص
    let p = &s[main];
    let mean = |f: &dyn Fn(f32) -> bool| { let v: Vec<f32> = p.iter().filter(|q| f((q.0 - b[main][0]) / w)).map(|q| q.1).collect(); (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32) };
    let (side, mid) = (mean(&|u| u < 0.12 || u > 0.88), mean(&|u| (0.33..=0.67).contains(&u)));
    Some((h, w, match (side, mid) { (Some(a), Some(m)) => (m - a) / w, _ => 0.0 }))
}

fn normal(raw: Vec<(Way, (f32, f32, f32))>) -> Vec<(Way, Shape)> {
    let f = |g: &dyn Fn(&(f32, f32, f32)) -> f32| { let lo = raw.iter().map(|x| g(&x.1)).fold(f32::MAX, f32::min); let hi = raw.iter().map(|x| g(&x.1)).fold(f32::MIN, f32::max); (lo, (hi - lo).max(0.15 * hi).max(1e-3)) };
    let ((h0, hr), (w0, wr)) = (f(&|x| x.0), f(&|x| x.1));
    raw.iter().map(|(w, x)| (*w, Shape { open: (x.0 - h0) / hr, wide: (x.1 - w0) / wr, curve: x.2 })).collect()
}

/// أوقات القرص الي نقيسها: البداية وعُقد المنحنى، وعينات بالنص إذا قليلة.
fn times(sb: &SmartBone) -> Vec<f32> {
    let m = t_max(sb);
    let mut t: Vec<f32> = sb.curve.iter().map(|c| c[1]).collect();
    if t.len() < 6 { t.extend((0..=12).map(|i| m * i as f32 / 12.0)); }
    t.push(0.0);
    t.sort_by(f32::total_cmp);
    t.dedup_by(|a, b| (*a - *b).abs() < m * 0.02);
    if t.len() > 24 { let k = t.len(); t = (0..24).map(|i| t[i * (k - 1) / 23]).collect(); }
    t
}

/// القرص الي يغيّر هالخيار (أثره يغلب مفاتيح التبديل)، وإلا التبديل نفسه.
fn way_of(doc: &Document, id: Id, option: u32) -> Way {
    for sb in &doc.smart_bones {
        let at = |o: u32| sb.samples.iter().find(|q| q.switch.iter().any(|x| x.0 == id && x.1 == o)).map(|q| q.t);
        let n = doc.switches.iter().find(|s| s.id == id).map_or(0, |s| (0..s.options.len() as u32).filter(|o| at(*o).is_some()).count());
        if n < 2 { continue; }
        let t = at(option).unwrap_or(0.0);
        if let Some(angle) = smart::angle_of(&sb.curve, t) { return Way::Dial { bone: sb.bone, angle }; }
    }
    Way::Switch { id, option }
}

fn option_layers(doc: &Document, s: &SwitchSet) -> Vec<(usize, Option<Id>)> {
    let mut v: Vec<usize> = s.options.iter().flat_map(|o| o.layers.iter()).filter_map(|l| doc.layer_index(*l)).filter(|&i| doc.layers[i].visible).collect();
    v.sort(); v.dedup();
    v.into_iter().map(|i| (i, None)).collect()
}

/// ميلان وارتفاع الحواجب: (متوسط y، متوسط ميل الطرف الداخلي).
fn brow_raw(s: &[Pts]) -> Option<(f32, f32, f32)> {
    let b: Vec<[f32; 4]> = s.iter().map(bbox).filter(|b| b[2] - b[0] > 1.0).collect();
    if b.is_empty() { return None; }
    let cx = b.iter().map(|x| (x[0] + x[2]) * 0.5).sum::<f32>() / b.len() as f32;
    let span = b.iter().map(|x| x[2]).fold(f32::MIN, f32::max) - b.iter().map(|x| x[0]).fold(f32::MAX, f32::min);
    let (mut y, mut tilt, mut n) = (0.0, 0.0, 0.0);
    for p in s {
        let q = bbox(p); let w = q[2] - q[0];
        if w <= 1.0 { continue; }
        let mean = |f: &dyn Fn(f32) -> bool| { let v: Vec<f32> = p.iter().filter(|a| f((a.0 - q[0]) / w)).map(|a| a.1).collect(); v.iter().sum::<f32>() / v.len().max(1) as f32 };
        let (l, r) = (mean(&|u| u < 0.3), mean(&|u| u > 0.7));
        let right_inner = (q[0] + q[2]) * 0.5 <= cx;
        tilt += if right_inner { r - l } else { l - r } / w;
        y += (q[1] + q[3]) * 0.5; n += 1.0;
    }
    Some((y / n, tilt / n, span))
}

fn brow_list(raw: Vec<(Way, (f32, f32, f32))>) -> Vec<(Way, Brow)> {
    let Some(r) = raw.first().map(|x| x.1) else { return vec![] };
    raw.iter().map(|(w, x)| (*w, Brow { raise: (r.0 - x.0) / r.2.max(1.0), tilt: x.1 - r.1 })).collect()
}

/// يفهم وجه الشخصية الظاهر بهالإطار (الوجوه المخفية لزوايا ثانية ما تنحسب).
pub fn read(doc: &Document, frame: f32) -> Face {
    let mut f = Face::default();
    let base = crate::anim::evaluate_keys(doc, frame);
    // نقيس من صفر القرص مو من مفتاحه الحالي، حتى «الراحة» تبقى راحة
    let mut base = base;
    for sb in &doc.smart_bones { if let (Some(i), Some(a)) = (doc.bone_index(sb.bone), smart::angle_of(&sb.curve, 0.0)) { if is_blink(&sb.name) || is_brow(&sb.name) || is_mouth(&sb.name) { base.locals[i].rot = a; } } }
    let any_talk = doc.smart_bones.iter().any(|s| is_talk(&s.name));
    let drives_switch = |sb: &SmartBone| doc.switches.iter().any(|s| (0..s.options.len() as u32).filter(|o| sb.samples.iter().any(|q| q.switch.iter().any(|x| x.0 == s.id && x.1 == *o))).count() >= 3);
    for sb in &doc.smart_bones {
        let (blink, brow, mouth) = (is_blink(&sb.name), is_brow(&sb.name), is_mouth(&sb.name));
        if !(blink || brow || mouth) || sb.curve.len() < 2 || sb.samples.len() < 2 || t_max(sb) <= 0.0 { continue; }
        if !blink && drives_switch(sb) { continue; }
        let list = touched(doc, sb);
        if list.is_empty() { continue; }
        let mut seen: Vec<(Way, Vec<Pts>)> = times(sb).into_iter().filter_map(|t| {
            let angle = smart::angle_of(&sb.curve, t)?;
            Some((Way::Dial { bone: sb.bone, angle }, shapes(doc, &ctx_at(doc, &base, Some((sb.bone, angle)), None), &list)))
        }).collect();
        if blink {
            // المسكّر = أبعد شكل عن الراحة
            let rest = &seen[0].1;
            let far = |s: &Vec<Pts>| if s.len() != rest.len() { 1e6 } else { s.iter().zip(rest).map(|(a, b)| a.iter().zip(b).map(|(p, q)| (p.0 - q.0).hypot(p.1 - q.1)).sum::<f32>()).sum::<f32>() };
            let d: Vec<f32> = seen.iter().map(|x| far(&x.1)).collect();
            let k = (0..d.len()).max_by(|&a, &b| d[a].total_cmp(&d[b]).then(b.cmp(&a))).unwrap();
            if d[k] > 1.0 { f.blink.push((seen[0].0, seen[k].0, d[k] < 1e6)); }
        } else if brow {
            let raw: Vec<_> = seen.iter().filter_map(|(w, s)| brow_raw(s).map(|r| (*w, r))).collect();
            if raw.len() >= 2 { f.brows.push(brow_list(raw)); }
        } else {
            only_lips(&mut seen);
            let raw: Vec<_> = seen.iter().filter_map(|(w, s)| mouth_raw(s).map(|r| (*w, r))).collect();
            if raw.len() >= 2 {
                let list = normal(raw);
                // قرص اسمه فم بس ما يغير شي ينشاف: مو فم يحچي
                let gap = |g: &dyn Fn(&Shape) -> f32| { let v: Vec<f32> = list.iter().map(|x| g(&x.1)).collect(); v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min) };
                if gap(&|s| s.open) < 0.02 && gap(&|s| s.wide) < 0.02 && gap(&|s| s.curve) < 0.02 { continue; }
                if is_talk(&sb.name) || (!any_talk && !has(&sb.name, &["left", "right", "smile", " l", " r"])) { f.talk.push(list.clone()); }
                f.mouths.push(list);
            }
        }
    }
    let dial_blink = !f.blink.is_empty();
    let now = ctx_at(doc, &base, None, None).pose.layer_opacity;
    let shown = |s: &SwitchSet| s.options.iter().flat_map(|o| o.layers.iter()).any(|l| doc.layer_index(*l).map_or(false, |i| doc.layers[i].visible && now[i] > 0.05));
    // طبقات تبديل أسماؤها ما تدل (F، T) بس قرص «Lip_Sync» يحركها
    let driven = |s: &SwitchSet, is: &dyn Fn(&str) -> bool| doc.smart_bones.iter().any(|b| is(&b.name) && (0..s.options.len() as u32).filter(|o| b.samples.iter().any(|q| q.switch.iter().any(|x| x.0 == s.id && x.1 == *o))).count() >= 3);
    for s in &doc.switches {
        if !shown(s) { continue; }
        let low: Vec<String> = s.options.iter().map(|o| o.name.to_lowercase()).collect();
        // خيار «مسكّر» بطبقة عين
        if !dial_blink && has(&s.name, &["eye", "عين", "عيون"]) && !is_brow(&s.name) {
            if let Some(c) = low.iter().position(|n| has(n, &["blink", "close", "shut", "مسكر", "مغلق", "رمش"])) {
                if c as u32 != s.default { let (a, b) = (way_of(doc, s.id, s.default), way_of(doc, s.id, c as u32)); if a != b && !f.blink.iter().any(|x| x.1 == b) { f.blink.push((a, b, false)); } }
            }
        }
        if s.options.len() < 2 { continue; }
        let list = || option_layers(doc, s);
        let look = |o: u32, l: &[(usize, Option<Id>)]| shapes(doc, &ctx_at(doc, &base, None, Some((s.id, o))), l);
        let order = std::iter::once(s.default).chain((0..s.options.len() as u32).filter(|o| *o != s.default));
        if is_brow(&s.name) || driven(s, &is_brow) {
            let l = list();
            let raw: Vec<_> = order.filter_map(|o| brow_raw(&look(o, &l)).map(|r| (way_of(doc, s.id, o), r))).collect();
            if raw.len() >= 2 { f.brows.push(brow_list(raw)); }
        } else if crate::speech::plan(doc, s, is_mouth(&s.name) || driven_by_mouth(doc, s)).is_some() {
            let l = list();
            let raw: Vec<_> = order.filter_map(|o| mouth_raw(&look(o, &l)).map(|r| (way_of(doc, s.id, o), r))).collect();
            if raw.len() >= 2 { f.mouths.push(normal(raw)); }
        }
    }
    // عظام حواجب حرّة
    if f.brows.is_empty() {
        let dial: Vec<Id> = doc.smart_bones.iter().map(|s| s.bone).collect();
        let anc = |i: usize| { let mut v = vec![]; let mut c = i; while let Some(p) = doc.bones[c].parent.and_then(|p| doc.bone_index(p)) { if v.len() > 256 { break; } v.push(p); c = p; } v };
        let drives = crate::intel::drives(doc);
        let all: Vec<usize> = (0..doc.bones.len()).filter(|&i| is_brow(&doc.bones[i].name) && !has(&doc.bones[i].name, &["control", "switch"]) && !dial.contains(&doc.bones[i].id) && drives[i]).collect();
        let tops: Vec<usize> = all.iter().copied().filter(|&i| !anc(i).iter().any(|a| all.contains(a))).collect();
        if !tops.is_empty() {
            let w = crate::rig::world(doc, &base.locals);
            let mid = |i: usize| w[i].apply(doc.bones[i].length * 0.5, 0.0).0;
            let cx = tops.iter().map(|&i| mid(i)).sum::<f32>() / tops.len() as f32;
            // عظمة وحدة للحاجبين سوه: رفعة ونزلة بس، اللف يعوج الوجه
            f.brow_bones = tops.iter().map(|&i| (i, if tops.len() == 1 { 0.0 } else if mid(i) <= cx { 1.0 } else { -1.0 })).collect();
        }
    }
    f
}

/// أقراص الكلام (الفم بقرص مو بطبقة تبديل): زاوية القرص لكل شكل صوت.
pub fn talk_dials(doc: &Document, frame: f32) -> Vec<(Id, Vec<(Mouth, f32)>)> {
    use Mouth::*;
    read(doc, frame).talk.iter().filter_map(|m| {
        let bone = match m.first()?.0 { Way::Dial { bone, .. } => bone, _ => return None };
        let map = [Rest, Open, E, O, U, L, W, Closed, F, Th, Etc].iter().filter_map(|x| {
            let d = |s: &Shape| (s.open - x.open()).abs() + 0.45 * (s.wide - x.wide()).abs();
            m.iter().min_by(|a, b| d(&a.1).total_cmp(&d(&b.1))).and_then(|b| match b.0 { Way::Dial { angle, .. } => Some((*x, angle)), _ => None })
        }).collect();
        Some((bone, map))
    }).collect()
}

/// تعبير جاهز: رفعة الحاجب وميلانه، تسكيرة العين، شكل الفم المطلوب (انفتاح، عرض، ابتسامة)، ميلان الراس والصدر لقدام.
struct Mood { id: &'static str, name: &'static str, raise: f32, tilt: f32, lid: f32, mouth: (f32, f32, f32), head: f32, chest: f32 }
const MOODS: [Mood; 9] = [
    Mood { id: "laugh", name: "يضحك", raise: 0.5, tilt: 0.0, lid: 0.75, mouth: (0.9, 1.0, 1.0), head: -0.14, chest: -0.05 },
    Mood { id: "cry", name: "يبچي", raise: 0.35, tilt: -1.0, lid: 0.9, mouth: (0.55, 0.8, -1.0), head: 0.2, chest: 0.09 },
    Mood { id: "neutral", name: "عادي", raise: 0.0, tilt: 0.0, lid: 0.0, mouth: (0.0, 0.0, 0.0), head: 0.0, chest: 0.0 },
    Mood { id: "happy", name: "فرحان", raise: 0.45, tilt: 0.0, lid: 0.0, mouth: (0.7, 1.0, 1.0), head: -0.05, chest: -0.02 },
    Mood { id: "sad", name: "حزين", raise: 0.15, tilt: -1.0, lid: 0.35, mouth: (0.05, 0.5, -1.0), head: 0.15, chest: 0.06 },
    Mood { id: "angry", name: "معصّب", raise: -0.5, tilt: 1.0, lid: 0.15, mouth: (0.15, 0.7, -0.8), head: 0.07, chest: 0.05 },
    Mood { id: "surprised", name: "متفاجئ", raise: 1.0, tilt: 0.0, lid: 0.0, mouth: (0.95, 0.2, 0.0), head: -0.09, chest: -0.04 },
    Mood { id: "scared", name: "خايف", raise: 0.7, tilt: -0.7, lid: 0.0, mouth: (0.35, 1.0, -0.6), head: -0.06, chest: -0.07 },
    Mood { id: "sleepy", name: "نعسان", raise: -0.2, tilt: -0.2, lid: 0.7, mouth: (0.0, 0.5, 0.0), head: 0.17, chest: 0.05 },
];
pub fn moods() -> Vec<(&'static str, &'static str)> { MOODS.iter().map(|m| (m.id, m.name)).collect() }

#[derive(Clone, Debug, serde::Deserialize)]
pub struct MoodArgs {
    pub name: String,
    #[serde(default)] pub from: f32,
    /// إطار الرجوع للي جان عليه (بدونه يبقى التعبير لنهاية المشروع)
    #[serde(default)] pub to: Option<f32>,
    #[serde(default = "one")] pub strength: f32,
    /// الفم ياخذ التعبير (لا = الفم للكلام)
    #[serde(default = "yes")] pub mouth: bool,
    #[serde(default = "yes")] pub body: bool,
}
fn one() -> f32 { 1.0 }
fn yes() -> bool { true }

fn track<'a>(doc: &'a mut Document, bone: Id, ch: Channel) -> &'a mut Vec<Key> {
    let t = Target::Bone(bone);
    let i = match doc.tracks.iter().position(|x| x.target == t && x.channel == ch) { Some(i) => i, None => { doc.tracks.push(Track { target: t, channel: ch, keys: vec![] }); doc.tracks.len() - 1 } };
    &mut doc.tracks[i].keys
}

/// يحط القيم داخل المدى: يشيل المفاتيح القديمة بالمدى، والي قبل المدى يبقى مثل ما هو.
pub(crate) fn write(doc: &mut Document, bone: Id, ch: Channel, from: f32, to: f32, keys: &[(f32, f32, Interp)]) {
    let Some(i) = doc.bone_index(bone) else { return };
    crate::presets::unroll(doc, |b| b == bone);
    let before = crate::anim::evaluate_keys(doc, from).locals[i].clone();
    let old = match ch { Channel::X => before.x, Channel::Y => before.y, Channel::Rot => before.rot, Channel::Sx => before.sx, _ => before.sy };
    // قفزة مباشرة على أول إطار: الإطار الي قبله يحفظ الوضع القديم، وإلا التغيير يرجع لبداية المشهد
    let sharp = from >= 1.0 && keys.first().map_or(false, |x| x.0 <= from + 1e-3);
    let prev = if sharp { crate::presets::raw_value(doc, i, ch, from - 1.0) } else { None };
    let k = track(doc, bone, ch);
    if from >= 1.0 { crate::presets::cut_at(k, from - 1.0, ch == Channel::Rot); }
    if let Some(v) = prev { k.retain(|x| (x.frame - from + 1.0).abs() > 1e-3); k.push(Key { frame: from - 1.0, value: v, interp: Interp::Step }); }
    k.retain(|x| x.frame < from - 1e-3 || x.frame > to + 1e-3);
    if from > 0.0 { k.push(Key { frame: from, value: old, interp: Interp::Ease }); }
    for (f, v, e) in keys { k.retain(|x| (x.frame - f).abs() > 1e-3); k.push(Key { frame: *f, value: *v, interp: *e }); }
    k.sort_by(|a, b| a.frame.total_cmp(&b.frame));
}

/// يمشي للشكل المطلوب بين إطارين ويرجع إذا اكو نهاية. القرص الي يمر على أشكال ثانية ينتقل دفعة وحدة.
fn go(doc: &mut Document, w: Way, back: Way, from: f32, ramp: f32, to: Option<f32>, jump: bool) {
    let end = to.map_or(from + ramp, |t| t.max(from + ramp + 1.0));
    match (w, back) {
        (Way::Dial { bone, angle }, Way::Dial { .. }) => {
            let Some(i) = doc.bone_index(bone) else { return };
            let rest = crate::anim::evaluate_keys(doc, end).locals[i].rot;
            let e = if jump { Interp::Step } else { Interp::Ease };
            let mut k = vec![(if jump { from } else { from + ramp }, angle, e)];
            if to.is_some() { if jump { k.push((end, rest, Interp::Step)); } else { k.push(((end - ramp).max(from + ramp), angle, e)); k.push((end, rest, e)); } }
            write(doc, bone, Channel::Rot, from, if to.is_some() { end } else { f32::MAX }, &k);
        }
        (Way::Switch { id, option }, Way::Switch { .. }) => {
            if let Some(s) = doc.switches.iter_mut().find(|s| s.id == id) {
                let (a, b) = (from as u32, end as u32);
                let rest = smart::switch_at(s, b);
                s.keys.retain(|k| k[0] < a || (to.is_some() && k[0] > b));
                s.keys.push([a, option]);
                if to.is_some() { s.keys.push([b, rest]); }
                s.keys.sort();
            }
        }
        _ => {}
    }
}

pub(crate) fn between(a: Way, b: Way, u: f32) -> Way {
    match (a, b) { (Way::Dial { bone, angle: x }, Way::Dial { angle: y, .. }) => Way::Dial { bone, angle: x + (y - x) * u }, _ => if u >= 0.6 { b } else { a } }
}

/// جهة الرمش على الشاشة (-1 يسار، 1 يمين، 0 العينين): نقيس وين تغيرت الرسمة نسبة لكل العيون.
pub(crate) fn blink_side(doc: &Document, frame: f32, open: Way, shut: Way) -> f32 {
    let base = crate::anim::evaluate_keys(doc, frame);
    let list: Vec<(usize, Option<Id>)> = match open {
        Way::Dial { bone, .. } => match doc.smart_bones.iter().find(|s| s.bone == bone) { Some(s) => touched(doc, s), None => return 0.0 },
        Way::Switch { id, .. } => match doc.switches.iter().find(|s| s.id == id) { Some(s) => option_layers(doc, s), None => return 0.0 },
    };
    let see = |w: Way| match w { Way::Dial { bone, angle } => shapes(doc, &ctx_at(doc, &base, Some((bone, angle)), None), &list), Way::Switch { id, option } => shapes(doc, &ctx_at(doc, &base, None, Some((id, option))), &list) };
    let (a, b) = (see(open), see(shut));
    let mut xs: Vec<f32> = vec![];
    if a.len() == b.len() { for (p, q) in a.iter().zip(&b) { for (m, n) in p.iter().zip(q) { if (m.0 - n.0).hypot(m.1 - n.1) > 0.4 { xs.push(m.0); } } } }
    if xs.is_empty() { xs = a.iter().chain(&b).flatten().map(|p| p.0).collect(); }
    if xs.is_empty() { return 0.0; }
    xs.sort_by(f32::total_cmp);
    let eyes: Vec<[f32; 4]> = crate::gaze::boxes(doc, frame);
    if eyes.len() != 2 { return 0.0; }
    let (l, r) = if eyes[0][0] < eyes[1][0] { (eyes[0], eyes[1]) } else { (eyes[1], eyes[0]) };
    let cut = (l[2] + r[0]) * 0.5;
    let left = xs.iter().filter(|x| **x < cut).count() as f32 / xs.len() as f32;
    if left > 0.85 { -1.0 } else if left < 0.15 { 1.0 } else { 0.0 }
}

/// وين ياخذ القرص الرسمة: (يمين، جوه، حجم الشي، زاوية أبعد لفة).
pub(crate) fn dial_shift(doc: &Document, frame: f32, sb: &SmartBone) -> Option<(f32, f32, f32, f32)> {
    let base = crate::anim::evaluate_keys(doc, frame);
    let list = touched(doc, sb);
    if list.is_empty() { return None; }
    let at = |t: f32| { let angle = smart::angle_of(&sb.curve, t)?; Some((angle, shapes(doc, &ctx_at(doc, &base, Some((sb.bone, angle)), None), &list))) };
    let (_, rest) = at(0.0)?;
    let b = rest.iter().map(bbox).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
    let size = (b[2] - b[0]).max(b[3] - b[1]).max(1.0);
    let mut best: Option<(f32, f32, f32, f32)> = None;
    for t in times(sb).into_iter().skip(1) {
        let Some((angle, s)) = at(t) else { continue };
        if s.len() != rest.len() { continue; }
        let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
        for (p, q) in s.iter().zip(&rest) { if p.len() != q.len() { continue; } for (m, r) in p.iter().zip(q) { let (a, b) = (m.0 - r.0, m.1 - r.1); if a.hypot(b) > 0.3 { x += a; y += b; n += 1.0; } } }
        // لفة راس حقيقية تحرك أغلب الرسمة؛ إذا بس البؤبؤ طفر فهذا مو لف
        if n < 0.25 * rest.iter().map(|p| p.len()).sum::<usize>() as f32 { continue; }
        let (x, y) = (x / n, y / n);
        // أقرب زاوية توصل لنفس اللفة، حتى ما نمر بوضعيات ثانية بالطريق
        if best.map_or(true, |o| x.hypot(y) > o.0.hypot(o.1) * 1.1) { best = Some((x, y, size, angle)); }
    }
    best
}

/// رفعة عظمة الحاجب بمحاور أبوها.
pub(crate) fn brow_move(doc: &Document, rest: &[Affine], i: usize, raise: f32) -> (f32, f32) {
    let b = &doc.bones[i];
    let up = b.parent.and_then(|p| doc.bone_index(p)).map_or(Affine::IDENTITY, |p| rest[p]);
    let tip = rest[i].apply(b.length, 0.0);
    let len = (tip.0 - rest[i].tx).hypot(tip.1 - rest[i].ty).max(6.0);
    let (wx, wy) = (0.0, -len * 0.28 * raise);
    let det = up.det();
    if det.abs() > 1e-6 { ((wx * up.d - wy * up.c) / det, (wy * up.a - wx * up.b) / det) } else { (0.0, 0.0) }
}

/// أي أجزاء من الوجه تشتغل بهالشخصية.
pub fn parts(f: &Face) -> Vec<&'static str> {
    let mut v = vec![];
    if !f.blink.is_empty() { v.push("eyes"); }
    if !f.mouths.is_empty() { v.push("mouth"); }
    if !f.brows.is_empty() || !f.brow_bones.is_empty() { v.push("brows"); }
    v
}

/// الفم الهادي: شكل الراحة، وإذا مرسوم مفتوح (أول شكل كلام مثلاً) فأسد شكل.
pub(crate) fn calm(l: &[(Way, Shape)]) -> Way {
    if l[0].1.open < 0.35 { return l[0].0; }
    let k = |s: &Shape| s.open + 0.3 * (0.7 - s.wide).max(0.0) - (s.curve * 2.0).clamp(-0.15, 0.15);
    l.iter().min_by(|a, b| k(&a.1).total_cmp(&k(&b.1))).unwrap().0
}

/// تعبير بضغطة. يرجّع الأجزاء الي تحركت.
pub fn express(doc: &mut Document, a: &MoodArgs) -> Result<Vec<&'static str>, String> {
    let m = MOODS.iter().find(|m| m.id == a.name).ok_or("تعبير غير معروف")?;
    if doc.bones.is_empty() && doc.switches.is_empty() { return Err("الشخصية ما بيها عظام ولا طبقات تبديل".into()); }
    let from = a.from.max(0.0).round();
    let f = read(doc, from);
    let k = a.strength.clamp(0.1, 1.6);
    let to = a.to.map(|t| t.min(doc.frames as f32 - 1.0).round()).filter(|t| *t > from + 2.0);
    let ramp = (doc.fps as f32 * 0.17).round().max(2.0);
    let mut did = vec![];
    let neutral = m.id == "neutral";
    // جزء بيه حركة مكتوبة بعد هالإطار (كلام، رمش، مشي): ما نمسحها إلا إذا التعبير يحتاجه فعلاً
    let till = to.unwrap_or(f32::MAX);
    let moving = |doc: &Document, bone: Id| doc.tracks.iter().filter(|t| t.target == Target::Bone(bone) && t.channel == Channel::Rot).map(|t| t.keys.iter().filter(|k| k.frame > from + 0.5 && k.frame < till).count()).sum::<usize>();
    let busy = |doc: &Document, w: &Way| match *w { Way::Dial { bone, .. } => moving(doc, bone), Way::Switch { id, .. } => doc.switches.iter().find(|s| s.id == id).map_or(0, |s| s.keys.iter().filter(|k| k[0] as f32 > from && (k[0] as f32) < till).count()) };
    // العيون
    for (o, c, half) in &f.blink {
        let u = if *half { (m.lid * k).min(0.85) } else if m.lid * k >= 0.6 { 1.0 } else { 0.0 };
        if u < 0.2 && busy(doc, o) > 0 { continue; }
        go(doc, between(*o, *c, u), *o, from, ramp, to, !*half);
        if !did.contains(&"eyes") { did.push("eyes"); }
    }
    // الحواجب: أقرب شكل للمطلوب، وإذا ماكو شكل أحسن من الراحة بوضوح تبقى
    for list in &f.brows {
        let r = list.iter().map(|x| x.1.raise.abs()).fold(0.06, f32::max);
        let t = list.iter().map(|x| x.1.tilt.abs()).fold(0.22, f32::max);
        let cost = |b: &Brow| (b.raise / r - m.raise).powi(2) * 0.8 + (b.tilt / t - m.tilt).powi(2);
        let best = list.iter().min_by(|x, y| cost(&x.1).total_cmp(&cost(&y.1))).unwrap();
        let pick = if neutral || cost(&best.1) > cost(&list[0].1) - 0.08 { list[0].0 } else { best.0 };
        let half = if let Way::Dial { .. } = pick { between(list[0].0, pick, 1.0) } else { pick };
        go(doc, half, list[0].0, from, ramp, to, false);
        if !did.contains(&"brows") { did.push("brows"); }
    }
    if !f.brow_bones.is_empty() {
        let rest = crate::presets::base_world(doc);
        for (i, side) in &f.brow_bones {
            let b = doc.bones[*i].clone();
            let (dx, dy) = brow_move(doc, &rest, *i, m.raise * k);
            let turn = side * 0.3 * m.tilt * k * crate::rig::turn_sign(doc, &rest, *i);
            for (ch, r, d) in [(Channel::X, b.x, dx), (Channel::Y, b.y, dy), (Channel::Rot, b.rot, turn)] {
                let w = Way::Dial { bone: b.id, angle: r + d };
                go_ch(doc, w, ch, from, ramp, to);
            }
        }
        did.push("brows");
    }
    // الفم
    if a.mouth {
        for list in &f.mouths {
            // الشخصية تحچي بهالوقت: الفم للكلام
            if busy(doc, &list[0].0) >= 3 { continue; }
            let c = list.iter().map(|x| x.1.curve.abs()).fold(0.12, f32::max);
            let cost = |s: &Shape| (s.open - m.mouth.0).abs() + 0.7 * (s.wide - m.mouth.1).abs() + 0.9 * (s.curve / c - m.mouth.2).abs();
            let w = if neutral { calm(list) } else { list.iter().min_by(|x, y| cost(&x.1).total_cmp(&cost(&y.1))).unwrap().0 };
            go(doc, w, list[0].0, from, ramp, to, true);
            if !did.contains(&"mouth") { did.push("mouth"); }
        }
    }
    if did.is_empty() { return Err("هالشخصية ما بيها تحكم بالوجه (عيون أو فم أو حواجب تتحرك)".into()); }
    if a.body {
        let (head, chest, dir) = crate::presets::head_chest(doc);
        let rest = crate::presets::base_world(doc);
        for (i, v) in [(head, m.head), (chest, m.chest)] {
            let Some(i) = i else { continue };
            let (id, r) = (doc.bones[i].id, doc.bones[i].rot);
            if moving(doc, id) > 0 { continue; }
            go_ch(doc, Way::Dial { bone: id, angle: r + dir * v * k * crate::rig::turn_sign(doc, &rest, i) }, Channel::Rot, from, ramp * 1.5, to);
        }
        if !did.contains(&"head") { did.push("head"); }
        // الضحك والبچي: الصدر والراس يهتزون طول التعبير
        if matches!(m.id, "laugh" | "cry") {
            let fps = doc.fps.max(1) as f32;
            let end = to.unwrap_or(from + fps * 2.0);
            let (hz, amp) = if m.id == "laugh" { (4.2, 0.05) } else { (2.6, 0.045) };
            for (i, size) in [(chest, amp), (head, amp * 0.8)] {
                let Some(i) = i else { continue };
                let id = doc.bones[i].id;
                let base = crate::anim::evaluate_keys(doc, from + ramp * 1.5).locals[i].rot;
                let sign = crate::rig::turn_sign(doc, &rest, i);
                let start = (from + ramp * 1.5).round();
                let mut k = vec![];
                let mut fr = start;
                while fr <= end { let fade = ((end - fr) / (fps * 0.4)).clamp(0.0, 1.0); k.push((fr, base + sign * size * k_shake(k_strength(a.strength), (fr - start) / fps * hz) * fade, Interp::Ease)); fr += (fps / hz / 2.0).max(1.0); }
                if k.len() > 1 { write(doc, id, Channel::Rot, start, k[k.len() - 1].0, &k); }
            }
        }
    }
    Ok(did)
}

fn go_ch(doc: &mut Document, w: Way, ch: Channel, from: f32, ramp: f32, to: Option<f32>) {
    let Way::Dial { bone, angle } = w else { return };
    let ramp = ramp.round();
    let end = to.map_or(from + ramp, |t| t.max(from + ramp + 1.0));
    let Some(i) = doc.bone_index(bone) else { return };
    let l = crate::anim::evaluate_keys(doc, end).locals[i].clone();
    let rest = match ch { Channel::X => l.x, Channel::Y => l.y, _ => l.rot };
    let mut k = vec![(from + ramp, angle, Interp::Ease)];
    if to.is_some() { k.push(((end - ramp).max(from + ramp), angle, Interp::Ease)); k.push((end, rest, Interp::Ease)); }
    write(doc, bone, ch, from, if to.is_some() { end } else { f32::MAX }, &k);
}

/// رمش طبيعي: كل ثانيتين لأربع ثواني، ومرات رمشتين ورا بعض. يرجّع عدد الرمشات.
pub fn blinks(doc: &mut Document, from: f32, to: f32, seed: u32) -> usize {
    let f = read(doc, from);
    if f.blink.is_empty() { return 0; }
    let fps = doc.fps.max(1) as f32;
    let (down, hold) = ((fps * 0.08).round().max(1.0), (fps * 0.04).round().max(1.0));
    let len = down * 2.0 + hold;
    let mut r = seed.wrapping_mul(747796405).wrapping_add(2891336453);
    let mut rnd = || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; (r % 1000) as f32 / 1000.0 };
    let (mut at, mut list) = (from + fps * (0.5 + rnd()), vec![]);
    while at + len < to {
        list.push(at.round());
        at += if rnd() < 0.15 { len + fps * 0.12 } else { fps * (2.0 + 2.0 * rnd()) };
    }
    for (o, c, half) in &f.blink {
        for &t in &list {
            match (o, c) {
                (Way::Dial { bone, .. }, Way::Dial { angle, .. }) => {
                    let Some(i) = doc.bone_index(*bone) else { continue };
                    // يرجع لنفس فتحة العين الي جانت (نعسان يرمش ويبقى نعسان)
                    let was = crate::anim::evaluate_keys(doc, t).locals[i].rot;
                    let e = if *half { Interp::Ease } else { Interp::Step };
                    let k = if *half { vec![(t, was, e), (t + down, *angle, e), (t + down + hold, *angle, e), (t + len, was, e)] } else { vec![(t, was, e), (t + down, *angle, e), (t + down + hold + 1.0, was, e)] };
                    write(doc, *bone, Channel::Rot, t, t + len, &k);
                }
                (Way::Switch { id, .. }, Way::Switch { option, .. }) => if let Some(s) = doc.switches.iter_mut().find(|s| s.id == *id) {
                    let was = smart::switch_at(s, t as u32);
                    let (a, b) = ((t + 1.0) as u32, (t + 1.0 + down + hold) as u32);
                    s.keys.retain(|k| k[0] < a || k[0] > b);
                    s.keys.push([a, *option]); s.keys.push([b, was]); s.keys.sort();
                },
                _ => {}
            }
        }
    }
    list.len()
}

/// طبقة تبديل يحركها قرص فم أو كلام (الاسم نفسه ما يدل).
pub fn driven_by_mouth(doc: &Document, s: &SwitchSet) -> bool {
    doc.smart_bones.iter().any(|b| is_mouth(&b.name) && (0..s.options.len() as u32).filter(|o| b.samples.iter().any(|q| q.switch.iter().any(|x| x.0 == s.id && x.1 == *o))).count() >= 3)
}

fn k_strength(v: f32) -> f32 { v.clamp(0.1, 1.6) }
/// اهتزازة: تروح وترجع.
fn k_shake(strength: f32, cycles: f32) -> f32 { strength * (cycles * std::f32::consts::TAU).cos() }
