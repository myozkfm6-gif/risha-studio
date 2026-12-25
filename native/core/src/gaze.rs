//! العيون تتابع هدف: نلگه بياض العين والبؤبؤ من الرسمة نفسها، وبكل إطار نحط البؤبؤ باتجاه الهدف وما يطلع أبداً برا البياض.
//! الهدف عظمة عادية: تنسحب باللوحة وتتحرك بالمفاتيح، أو أي عظمة موجودة (إيد، كرة، شخصية ثانية).
use crate::fx::Fx;
use crate::model::*;
use crate::render::{posed_points, FrameCtx};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// عين وحدة: خطوط البياض (أكثر من واحد = تعابير بطبقة تبديل، ناخذ الظاهر منهن؛ فارغ = عين نقطة بدون بياض) وخطوط البؤبؤ (بؤبؤ وقزحية ولمعة يتحركن سوية).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Eye { #[serde(default)] pub white: Vec<Id>, pub pupil: Vec<Id> }

/// دخول وطلوع ناعم للنظرة (إطارات).
const EASE: f32 = 5.0;

fn has(n: &str, k: &[&str]) -> bool { let n = n.to_lowercase(); k.iter().any(|k| n.contains(k)) }
fn cover(n: &str) -> bool { has(n, &["brow", "lid", "lash", "blink", "clos", "brows", "mask", "crease", "bag", "squiggle", "nose", "naris", "nostril", "teeth", "tooth", "mouth", "خشم", "سن", "فم", "حاجب", "جفن", "رمش", "رموش"]) }
fn eyeish(n: &str) -> bool { has(n, &["eye", "pupil", "iris", "عين", "عيون", "بؤبؤ"]) }
fn pupilish(n: &str) -> bool { has(n, &["pupil", "iris", "بؤبؤ", "قزحية"]) }
fn luma(c: u32) -> f32 { ((c >> 16 & 255) as f32 * 0.3 + (c >> 8 & 255) as f32 * 0.59 + (c & 255) as f32 * 0.11) / 255.0 }
fn pale(c: u32) -> bool { let v = [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]; let (lo, hi) = (v.iter().copied().fold(255.0, f32::min), v.iter().copied().fold(0.0, f32::max)); (c >> 24) > 100 && hi > 170.0 && (hi - lo) < 0.32 * hi }
fn white(c: u32) -> bool { pale(c) && (c >> 16 & 255) > 215 && (c & 255) > 205 }
fn area(b: &Box4) -> f32 { let s = size(b); s.0 * s.1 }

type Box4 = [f32; 4];
fn bbox(p: &[(f32, f32, f32)]) -> Box4 { p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, q| [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]) }
fn size(b: &Box4) -> (f32, f32) { (b[2] - b[0], b[3] - b[1]) }
fn mid(b: &Box4) -> (f32, f32) { ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0) }
fn join(a: Box4, b: Box4) -> Box4 { [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] }

struct Item { id: Id, li: usize, order: usize, b: Box4, fill: Option<u32>, name: String, group: String }

/// كل عيون الشخصية (بكل الزوايا وخيارات التبديل). `bones` فارغة = المشهد كله.
pub fn find(doc: &Document, frame: f32, bones: Option<&BTreeSet<Id>>) -> Vec<Eye> {
    let ctx = crate::render::frame_ctx(doc, frame);
    let mut all: Vec<Item> = vec![];
    for (li, l) in doc.layers.iter().enumerate() {
        if !l.visible || cover(&l.name) { continue; }
        if let Some(b) = bones { if !crate::intel::layer_influence(l).0.iter().any(|x| b.contains(x)) { continue; } }
        for s in l.cells.first().map(|c| c.strokes.as_slice()).unwrap_or(&[]) {
            if s.points.len() < 2 { continue; }
            let b = bbox(&posed_points(doc, &ctx, l, s));
            // نقطة سميكة بلا تعبئة هم بؤبؤ
            let dot = s.fill.is_none() && size(&b).0.max(size(&b).1) < s.width * 0.8;
            all.push(Item { id: s.id, li, order: all.len(), b, fill: s.fill.or(dot.then_some(s.color)), name: l.name.clone(), group: l.group.clone().unwrap_or_default() });
        }
    }
    // خيارات مختلفة بنفس التبديل ما تظهر سوية: بياض من عين «مفتوحة» ما ياخذ بؤبؤ عين «زعلانة»
    let option: std::collections::HashMap<Id, Vec<(Id, usize)>> = {
        let mut m: std::collections::HashMap<Id, Vec<(Id, usize)>> = Default::default();
        for s in &doc.switches { for (i, o) in s.options.iter().enumerate() { for l in &o.layers { m.entry(*l).or_default().push((s.id, i)); } } }
        m
    };
    let together = |a: usize, b: usize| {
        let e = vec![]; let (x, y) = (option.get(&doc.layers[a].id).unwrap_or(&e), option.get(&doc.layers[b].id).unwrap_or(&e));
        !x.iter().any(|p| y.iter().any(|q| p.0 == q.0 && p.1 != q.1))
    };
    // نفس المجلد أو مجلدين أخوة (Eyes و Pupils جوه EYES)
    let near = |a: &Item, b: &Item| {
        let (x, y): (Vec<&str>, Vec<&str>) = (a.group.split('/').collect(), b.group.split('/').collect());
        a.li == b.li || x.iter().zip(&y).take_while(|p| p.0 == p.1).count() + 1 >= x.len().min(y.len())
    };
    let hint = |i: &Item| eyeish(&i.name) || eyeish(i.group.rsplit('/').next().unwrap_or(""));
    let mut eyes: Vec<(Eye, Box4)> = vec![];
    let mut used: BTreeSet<Id> = Default::default();
    for named in [true, false] {
        if !named && !eyes.is_empty() { break; }
        let mut found: Vec<(Eye, Box4)> = vec![];
        for w in &all {
            let Some(wf) = w.fill else { continue };
            let (ww, wh) = size(&w.b);
            if ww < 2.0 || wh < 2.0 || !(if hint(w) { pale(wf) } else { white(wf) }) || ww > wh * 5.0 || wh > ww * 4.0 { continue; }
            if !named && crate::intel::layer_influence(&doc.layers[w.li]).0.is_empty() { continue; }
            let least = if hint(w) { 0.12 } else { 0.25 };
            let inside = |p: &&Item| {
                let ((pw, ph), c) = (size(&p.b), mid(&p.b));
                p.order > w.order && p.id != w.id && near(w, p) && together(w.li, p.li) && pw * ph < 0.7 * ww * wh && pw < ww && ph < wh * 1.35
                    && c.0 > w.b[0] && c.0 < w.b[2] && c.1 > w.b[1] && c.1 < w.b[3]
            };
            let dark = |p: &&Item| p.fill.map_or(false, |f| luma(f) < luma(wf) - 0.2 || pupilish(&p.name));
            // أكبر قطعة غامقة = القزحية أو البؤبؤ
            let Some(core) = all.iter().filter(inside).filter(dark).filter(|p| !named || hint(w) || hint(p)).filter(|p| { let s = size(&p.b); s.0 > least * ww && s.0 < 3.0 * s.1 && s.1 < 4.0 * s.0 })
                .max_by(|a, b| { let k = |i: &Item| { let s = size(&i.b); s.0 * s.1 * if pupilish(&i.name) { 10.0 } else { 1.0 } }; k(a).total_cmp(&k(b)) }) else { continue };
            let (cw, ch) = size(&core.b);
            let part: Vec<&Item> = all.iter().filter(inside).filter(|p| p.fill.is_some() || p.li == core.li || pupilish(&p.name)).filter(|p| { let (c, s) = (mid(&p.b), size(&p.b)); c.0 > core.b[0] - cw * 0.1 && c.0 < core.b[2] + cw * 0.1 && c.1 > core.b[1] - ch * 0.1 && c.1 < core.b[3] + ch * 0.1 && s.0 <= cw * 1.15 && s.1 <= ch * 1.15 }).collect();
            found.push((Eye { white: vec![w.id], pupil: part.iter().map(|p| p.id).collect() }, w.b));
        }
        // نفس البؤبؤ ببياضين: تعابير بنفس الحجم تقريباً تنجمع سوية، والأكبر بهواي (وجه، راس) مو بياض عين
        found.sort_by(|a, b| area(&a.1).total_cmp(&area(&b.1)));
        let main = |e: &(Eye, Box4)| hint(all.iter().find(|i| i.id == e.0.white[0]).unwrap());
        found.sort_by_key(|e| !main(e));
        for (e, b) in found {
            if used.contains(&e.white[0]) { continue; }
            if let Some(o) = eyes.iter_mut().find(|o| o.0.pupil.iter().any(|p| e.pupil.contains(p))) {
                if size(&b).0 < size(&o.1).0 * 1.5 && size(&b).0 > size(&o.1).0 * 0.6 && size(&b).1 < size(&o.1).0 * 1.6 { o.0.white.push(e.white[0]); if area(&b) > area(&o.1) { o.1 = b; } for p in e.pupil { if used.insert(p) { o.0.pupil.push(p); } } }
                continue;
            }
            used.extend(e.pupil.iter().copied());
            eyes.push((e, b));
        }
        // بدون اسم يدل: نقبل بس زوج عيون متشابه وبنفس الارتفاع (مو دگمة على قميص أبيض)
        if !named {
            let ok: Vec<bool> = (0..eyes.len()).map(|i| eyes.iter().enumerate().any(|(j, o)| j != i && {
                let (a, b) = (&eyes[i].1, &o.1); let ((aw, ah), (bw, bh)) = (size(a), size(b)); let (p, q) = (mid(a), mid(b));
                (aw / bw).max(bw / aw) < 1.8 && (ah / bh).max(bh / ah) < 1.8 && (p.1 - q.1).abs() < 0.6 * ah && (p.0 - q.0).abs() > 0.5 * aw && (p.0 - q.0).abs() < 5.0 * aw
            })).collect();
            let mut k = ok.iter(); eyes.retain(|_| *k.next().unwrap());
        }
    }
    // عيون نقطة: طبقة اسمها بؤبؤ وماكو بياض وراها
    let mut dots: std::collections::BTreeMap<usize, Vec<Id>> = Default::default();
    for p in &all { if pupilish(&p.name) && p.fill.is_some() && !used.contains(&p.id) { dots.entry(p.li).or_default().push(p.id); } }
    let mut out: Vec<Eye> = eyes.into_iter().map(|e| e.0).collect();
    if out.is_empty() { out.extend(dots.into_values().map(|pupil| Eye { white: vec![], pupil })); }
    out
}

/// يحط البؤبؤ باتجاه الهدف. يشتغل بعد ما العظام والعظام الذكية تاخذ مكانها.
pub fn apply(doc: &Document, ctx: &mut FrameCtx, frame: f32) {
    let live = doc.live.as_ref().map(|l| &l.look).filter(|l| !l.is_empty());
    if live.is_none() && !doc.fx.iter().any(|f| matches!(f, Fx::Gaze { .. })) { return; }
    let at: std::collections::HashMap<Id, (usize, &Stroke)> = doc.layers.iter().enumerate().filter(|(i, l)| l.visible && ctx.pose.layer_opacity[*i] > 0.02)
        .filter_map(|(i, l)| Some((i, &l.cells[Document::cell_index_at(l, frame.max(0.0) as u32)?].strokes))).flat_map(|(i, v)| v.iter().map(move |s| (s.id, (i, s)))).collect();
    let carry = crate::render::bone_carry(doc, ctx);
    // (العيون، القوة، نقطة بالمشهد أو اتجاه من مكان البؤبؤ المرسوم)
    enum Aim { At(f32, f32), Turn(f32, f32) }
    let mut jobs: Vec<(&Vec<Eye>, f32, Aim)> = vec![];
    for (eyes, x, y) in live.into_iter().flatten() {
        // النظرة محسوبة على وضع الرسم؛ الشخصية المستديرة نظرتها تنعكس وياها
        let m = if ctx.turned.is_empty() { 1.0 } else { eyes.first().and_then(|e| at.get(e.pupil.first()?)).and_then(|(li, s)| s.skin.as_ref().and_then(|w| w.first()).map(|w| w.b0).or(doc.layers[*li].bone)).and_then(|b| doc.bone_index(b)).map_or(1.0, |i| ctx.turned[i].a.signum()) };
        jobs.push((eyes, 1.0, Aim::Turn(*x * m, *y)));
    }
    for f in doc.fx.iter().filter(|_| live.is_none()) {
        let Fx::Gaze { target, eyes, from, to, influence, parallel, .. } = f else { continue };
        let k = (((frame - from) / EASE + 1.0).min(to.map_or(1.0, |t| (t - frame) / EASE + 1.0))).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k) * influence.clamp(0.0, 1.0);
        if k <= 0.0 { continue; }
        let Some(i) = doc.bone_index(*target) else { continue };
        let o = (ctx.world[i].tx, ctx.world[i].ty);
        if *parallel {
            // عظمة النظرة أصلها بنص العيون وتمشي ويا الراس؛ بُعدها عن أصلها على طولها = شكد مباوع
            let b = &doc.bones[i];
            let up = b.parent.and_then(|p| doc.bone_index(p)).map_or(crate::geom::Affine::IDENTITY, |p| ctx.world[p]);
            let z = up.apply(b.x, b.y);
            let unit = b.length.max(1.0) * up.det().abs().sqrt().max(1e-3);
            jobs.push((eyes, k, Aim::Turn((o.0 - z.0) / unit, (o.1 - z.1) / unit)));
        } else { jobs.push((eyes, k, { let t = carry.get(i).map_or(o, |m| m.apply(o.0, o.1)); Aim::At(t.0, t.1) })); }
    }
    for (eyes, k, aim) in jobs {
        for e in eyes {
            let pts = |id: &Id, ctx: &FrameCtx| at.get(id).map(|(li, s)| bbox(&posed_points(doc, ctx, &doc.layers[*li], s)));
            let Some(p) = e.pupil.iter().filter_map(|i| pts(i, ctx)).reduce(join) else { continue };
            let (pw, ph) = size(&p);
            // البياض الظاهر بهالإطار؛ إذا كلهن مخفيات العين مسكّرة وما نحرك شي
            let shape = e.white.iter().filter_map(|i| at.get(i)).map(|(li, s)| posed_points(doc, ctx, &doc.layers[*li], s)).max_by(|a, b| area(&bbox(a)).total_cmp(&area(&bbox(b))));
            let c = match &shape {
                Some(w) => { let n = w.len() as f32; let b = mid(&bbox(w)); let m = (w.iter().map(|p| p.0).sum::<f32>() / n, w.iter().map(|p| p.1).sum::<f32>() / n); ((b.0 + m.0) / 2.0, (b.1 + m.1) / 2.0) }
                None if e.white.is_empty() => mid(&p),
                None => continue,
            };
            // الهدف بالمشهد، والعين بطبقة ممكن تكون ماشية: نرجعه لمكان العين قبل حركة طبقتها
            if let Aim::Turn(..) = aim { if shape.is_none() && !e.white.is_empty() { continue; } }
            let c = if let Aim::Turn(..) = aim { mid(&p) } else { c };
            let t = match aim { Aim::At(x, y) => (x, y), Aim::Turn(x, y) => (c.0 + x, c.1 + y) };
            let back = if let Aim::Turn(..) = aim { None } else { Some(()) }.and_then(|_| e.pupil.iter().find_map(|i| at.get(i)).and_then(|(li, _)| crate::render::layer_motion(&doc.layers[*li], ctx.pose.layer_move[*li])).and_then(|m| m.invert()));
            let t = back.map_or(t, |m| m.apply(t.0, t.1));
            let v = (t.0 - c.0, t.1 - c.1);
            let d = v.0.hypot(v.1);
            // الهدف القريب من العين يحركها أقل (نظرة طبيعية بدل قفزة للحافة)
            let far = if let Aim::Turn(..) = aim { d.min(1.0) } else { d / (d + 2.0 * (pw + ph)) };
            let u = if d > 1e-3 { (v.0 / d * far, v.1 / d * far) } else { (0.0, 0.0) };
            // شكد يگدر يمشي البؤبؤ بهالاتجاه: من مركز العين لحافة البياض الحقيقية (مو مستطيلها) ناقص حجم البؤبؤ
            let dir = if d > 1e-3 { (v.0 / d, v.1 / d) } else { (0.0, 0.0) };
            let room = match &shape {
                Some(w) => {
                    let side = |s: f32| { // ثلاث أشعة: نص البؤبؤ وحافتيه، حتى ما تطلع زاويته برا العين المايلة
                        let o = (c.0 - dir.1 * s, c.1 + dir.0 * s);
                        let mut r = 0.0f32;
                        for i in 0..w.len() {
                            let (a, b) = (w[i], w[(i + 1) % w.len()]);
                            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                            let det = dir.0 * ey - dir.1 * ex;
                            if det.abs() < 1e-6 { continue; }
                            let (qx, qy) = (a.0 - o.0, a.1 - o.1);
                            let (t, k) = ((qx * ey - qy * ex) / det, (qx * dir.1 - qy * dir.0) / det);
                            if t > r && (0.0..=1.0).contains(&k) { r = t; }
                        }
                        r
                    };
                    let half = (dir.0 * pw * 0.5).hypot(dir.1 * ph * 0.5);
                    let wide = (dir.1 * pw * 0.5).hypot(dir.0 * ph * 0.5);
                    ((side(0.0)).min((side(wide * 0.6) + side(-wide * 0.6)) * 0.5 + half * 0.3) - half * 0.8).max(0.0)
                }
                None => (dir.0 * pw * 0.4).hypot(dir.1 * ph * 0.35),
            };
            let (want, now) = ((c.0 + u.0 * room, c.1 + u.1 * room), mid(&p));
            let mv = ((want.0 - now.0) * k, (want.1 - now.1) * k);
            if mv.0.abs() + mv.1.abs() < 1e-3 { continue; }
            for id in &e.pupil {
                let Some((li, s)) = at.get(id) else { continue };
                let l = &doc.layers[*li];
                // من حركة اللوحة لحركة نقاط الراحة: نقيس تحويل الخط نفسه (مهما چان ربطه: عظمة، طبقة، قلب)
                let base = posed_points(doc, ctx, l, s);
                let moved = |ctx: &mut FrameCtx, o: [f32; 2]| {
                    let e = ctx.pose.stroke_off.entry(*id).or_insert_with(|| vec![[0.0; 2]; s.points.len()]);
                    for q in e.iter_mut() { q[0] += o[0]; q[1] += o[1]; }
                };
                let mut col = [[0.0f32; 2]; 2];
                for (n, o) in [[1.0, 0.0], [0.0, 1.0]].into_iter().enumerate() {
                    moved(ctx, o);
                    let q = posed_points(doc, ctx, l, s);
                    moved(ctx, [-o[0], -o[1]]);
                    let m = q.len().max(1) as f32;
                    col[n] = [q.iter().zip(&base).map(|(a, b)| a.0 - b.0).sum::<f32>() / m, q.iter().zip(&base).map(|(a, b)| a.1 - b.1).sum::<f32>() / m];
                }
                let det = col[0][0] * col[1][1] - col[1][0] * col[0][1];
                if det.abs() < 1e-5 { continue; }
                let o = [(mv.0 * col[1][1] - mv.1 * col[1][0]) / det, (mv.1 * col[0][0] - mv.0 * col[0][1]) / det];
                moved(ctx, o);
                if let Some(g) = ctx.pose.stroke_grad.get(id).copied().or(s.gradient.and_then(|g| g.line)) { ctx.pose.stroke_grad.insert(*id, [g[0] + o[0], g[1] + o[1], g[2] + o[0], g[3] + o[1]]); }
            }
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LookArgs { pub target: Option<Id>, pub x: Option<f32>, pub y: Option<f32>, pub from: f32, pub to: Option<f32>, pub influence: Option<f32> }

/// يخلي الشخصية تباوع على هدف. بدون هدف موجود نسوي عظمة «هدف النظر» جاهزة للسحب.
pub fn look(doc: &mut Document, a: &LookArgs, bones: Option<&BTreeSet<Id>>) -> Result<(Id, usize), String> {
    let eyes = find(doc, a.from, bones);
    if eyes.is_empty() { return Err("ما لگيت بياض عين وبؤبؤ بهالشخصية".into()); }
    let ctx = crate::render::frame_ctx(doc, a.from);
    let target = match a.target {
        Some(t) => { doc.bone(t).ok_or("عظمة الهدف غير موجودة")?; t }
        None => {
            // گدام الوجه إذا ما انحدد مكان
            let b = eyes.iter().flat_map(|e| e.pupil.iter()).filter_map(|id| doc.layers.iter().find_map(|l| l.cells.first()?.strokes.iter().find(|s| s.id == *id).map(|s| bbox(&posed_points(doc, &ctx, l, s))))).reduce(join).unwrap_or([0.0; 4]);
            let (m, w) = (mid(&b), (b[2] - b[0]).max(20.0));
            let (x, y) = (a.x.unwrap_or(m.0 + w * 2.5), a.y.unwrap_or(m.1));
            if !x.is_finite() || !y.is_finite() { return Err("مكان الهدف غير صالح".into()); }
            let id = doc.alloc();
            let n = doc.bones.iter().filter(|b| b.name.starts_with("هدف النظر")).count();
            doc.bones.push(Bone::new(id, &if n == 0 { "هدف النظر".to_string() } else { format!("هدف النظر {}", n + 1) }, None, x, y, 0.0, 30.0));
            id
        }
    };
    // نظرة جديدة تشيل القديمة لنفس العيون بنفس الوقت
    let mine: BTreeSet<Id> = eyes.iter().flat_map(|e| e.pupil.iter().copied()).collect();
    let (f0, t0) = (a.from, a.to.unwrap_or(f32::MAX));
    doc.fx.retain(|f| !matches!(f, Fx::Gaze { eyes, from, to, .. } if eyes.iter().any(|e| e.pupil.iter().any(|p| mine.contains(p))) && *from < t0 && to.unwrap_or(f32::MAX) > f0));
    let id = doc.alloc();
    let n = eyes.len();
    doc.fx.push(Fx::Gaze { id, target, eyes, from: a.from, to: a.to, influence: a.influence.unwrap_or(1.0), parallel: false });
    Ok((target, n))
}

/// مستطيل كل عين ظاهرة (البياض، أو البؤبؤ إذا ماكو بياض).
pub(crate) fn boxes(doc: &Document, frame: f32) -> Vec<[f32; 4]> {
    let ctx = crate::render::frame_ctx(doc, frame);
    let at = |id: &Id| doc.layers.iter().enumerate().filter(|(i, l)| l.visible && ctx.pose.layer_opacity[*i] > 0.02).find_map(|(_, l)| l.cells.first()?.strokes.iter().find(|s| s.id == *id).map(|s| bbox(&posed_points(doc, &ctx, l, s))));
    find(doc, frame, None).iter().filter_map(|e| if e.white.is_empty() { e.pupil.iter().filter_map(at).reduce(join) } else { e.white.iter().filter_map(at).reduce(join) }).collect()
}

/// يكتب نظرة مسجّلة (يمين/جوه من -1 لـ1 لكل إطار) على عظمة تمشي ويا الراس. يرجّع عدد المفاتيح.
pub fn write_look(doc: &mut Document, eyes: &[Eye], head: Option<Id>, from: f32, look: &[(f32, f32)]) -> usize {
    let ctx = crate::render::frame_ctx(doc, -1.0);
    let all: Vec<Box4> = eyes.iter().flat_map(|e| e.pupil.iter()).filter_map(|id| doc.layers.iter().find_map(|l| l.cells.first()?.strokes.iter().find(|s| s.id == *id).map(|s| bbox(&posed_points(doc, &ctx, l, s))))).collect();
    let Some(b) = all.into_iter().reduce(join) else { return 0 };
    let (m, r) = (mid(&b), ((b[2] - b[0]) * 0.8).max(20.0));
    let to = from + look.len() as f32 - 1.0;
    let mine: BTreeSet<Id> = eyes.iter().flat_map(|e| e.pupil.iter().copied()).collect();
    doc.fx.retain(|f| !matches!(f, Fx::Gaze { eyes, from: a, to: z, .. } if eyes.iter().any(|e| e.pupil.iter().any(|p| mine.contains(p))) && *a <= to && z.unwrap_or(f32::MAX) >= from));
    let up = head.and_then(|h| doc.bone_index(h)).map(|i| ctx.world[i]).unwrap_or_default();
    let inv = up.invert().unwrap_or_default();
    let o = inv.apply(m.0, m.1);
    let unit = r / up.det().abs().sqrt().max(1e-3);
    let id = doc.alloc();
    let n = doc.bones.iter().filter(|b| b.name.starts_with("نظرة")).count();
    let mut bone = Bone::new(id, &format!("نظرة {}", n + 1), head, o.0, o.1, 0.0, unit);
    bone.owner = head.and_then(|h| doc.bone(h)).and_then(|h| h.owner.clone());
    doc.bones.push(bone);
    let at: Vec<(f32, f32)> = look.iter().map(|(x, y)| { let p = inv.apply(m.0 + x * r, m.1 + y * r); (p.0, p.1) }).collect();
    let mut keys = 0;
    for (ch, v) in [(Channel::X, at.iter().map(|p| p.0).collect::<Vec<_>>()), (Channel::Y, at.iter().map(|p| p.1).collect())] {
        let ks: Vec<Key> = crate::import::sparse_keys(&v, unit * 0.02).into_iter().map(|k| Key { frame: from + k.frame, ..k }).collect();
        keys += ks.len();
        doc.tracks.push(Track { target: Target::Bone(id), channel: ch, keys: ks });
    }
    let fid = doc.alloc();
    doc.fx.push(Fx::Gaze { id: fid, target: id, eyes: eyes.to_vec(), from, to: Some(to), influence: 1.0, parallel: true });
    keys
}
