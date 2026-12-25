//! استدارة الشخصية: مراية كاملة حول محورها، ولفّة راس تعطي إحساس ثلاثي الأبعاد (الملامح تمشي والحدود ثابتة).
//! المراية تصير بعد ما تنحسب العظام: IK وأقراص موهو والقيود تشتغل بنفس وضعها الأصلي وما تنقلب على راسها.
//! الحركة قنوات على عظمة المحور: `Turn` من 1 (مثل الرسم) إلى -1 (معكوس)، و`LookX`/`LookY` لفة الراس من -1 إلى 1.
use crate::anim::Pose;
use crate::fx::Fx;
use crate::geom::Affine;
use crate::model::*;
use crate::render::FrameCtx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// شكل الراس بمكان الراحة: بيضوي (النص ونصف القطرين).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeadShape { pub bone: Id, pub x: f32, pub y: f32, pub rx: f32, pub ry: f32,
    /// مكان الملامح بالرسمة: 0 وجه گدامي، موجب مباوع يمين
    #[serde(default)] pub off: f32 }

/// لفة راس جاهزة للحساب بهالإطار.
#[derive(Clone, Debug, Default)]
pub struct Warp { pub inside: Vec<bool>, pub c: (f32, f32), pub r: (f32, f32), pub yaw: f32, pub pitch: f32 }

/// أقصى زحف للملامح (نسبة نصف قطر الراس). أقل من النص حتى النقاط ما تعبر بعضها أبداً.
const REACH: f32 = 0.42;

impl Warp {
    /// إزاحة نقطة بمكان الراحة: النص يمشي والحافة ثابتة.
    fn shift(&self, x: f32, y: f32) -> (f32, f32) {
        let (u, v) = ((x - self.c.0) / self.r.0, (y - self.c.1) / self.r.1);
        let (a, b) = (1.0 - u * u, 1.0 - v * v);
        if a <= 0.0 || b <= 0.0 { return (0.0, 0.0); }
        (self.yaw * REACH * self.r.0 * a * b.sqrt(), self.pitch * REACH * 0.8 * self.r.1 * b * a.sqrt())
    }
}

fn is(ch: Channel) -> bool { matches!(ch, Channel::Turn | Channel::LookX | Channel::LookY) }

/// (المراية، اللفة، الرفعة) لعظمة محور بهالإطار.
pub fn at(doc: &Document, pose: &Pose, pivot: Id) -> [f32; 3] {
    let mut v = [1.0, 0.0, 0.0];
    let mut put = |c: Channel, x: f32| match c { Channel::Turn => v[0] = x, Channel::LookX => v[1] = x, Channel::LookY => v[2] = x, _ => {} };
    for t in &pose.turns { if t.0 == pivot { put(t.1, t.2); } }
    if let Some(l) = &doc.live { for b in &l.bones { if b.0 == pivot { put(b.1, b.2); } } }
    [v[0].clamp(-1.0, 1.0), v[1].clamp(-1.0, 1.0), v[2].clamp(-1.0, 1.0)]
}

fn all(doc: &Document) -> impl Iterator<Item = &Fx> { doc.fx.iter().chain(doc.live.iter().flat_map(|l| &l.facing)).filter(|f| matches!(f, Fx::Facing { .. })) }

/// كل عظام شخصية الاستدارة (القمم والي جوّاها).
fn members(doc: &Document, tops: &[Id]) -> Vec<bool> {
    let mut on: Vec<Option<bool>> = vec![None; doc.bones.len()];
    for i in 0..doc.bones.len() {
        let (mut path, mut c) = (vec![], Some(i));
        let r = loop { let Some(k) = c else { break false }; if let Some(v) = on[k] { break v; } if tops.contains(&doc.bones[k].id) { path.push(k); break true; } path.push(k); if path.len() > 512 { break false; } c = doc.bones[k].parent.and_then(|p| doc.bone_index(p)); };
        for k in path { on[k] = Some(r); }
    }
    on.into_iter().map(|x| x.unwrap_or(false)).collect()
}

/// مراية حول خط عمودي. قرب الصفر الصورة تصير خيط رفيع، فنوگف قبله حتى التحويل يبقى يرجع.
fn mirror(m: f32, x: f32) -> Affine { let m = if m.abs() < 0.06 { if m < 0.0 { -0.06 } else { 0.06 } } else { m }; Affine { a: m, b: 0.0, c: 0.0, d: 1.0, tx: x - m * x, ty: 0.0 } }

/// التحويل الي ينقلب بيه كل عظم بهالإطار. فارغ = ماكو استدارة.
pub fn carry(doc: &Document, pose: &Pose, flat: &[Affine]) -> Vec<Affine> {
    let mut out = vec![];
    for f in all(doc) {
        let Fx::Facing { pivot, tops, dx, .. } = f else { continue };
        let m = at(doc, pose, *pivot)[0];
        if (m - 1.0).abs() < 1e-4 { continue; }
        let Some(i) = doc.bone_index(*pivot) else { continue };
        let k = mirror(m, flat[i].tx + dx);
        if out.is_empty() { out = vec![Affine::IDENTITY; doc.bones.len()]; }
        for (j, on) in members(doc, tops).into_iter().enumerate() { if on { out[j] = k; } }
    }
    out
}

/// ينادى مرة لكل إطار بعد حساب العظام.
pub fn apply(doc: &Document, ctx: &mut FrameCtx) {
    if all(doc).next().is_none() { return; }
    for f in all(doc) {
        let Fx::Facing { pivot, head: Some(h), .. } = f else { continue };
        let v = at(doc, &ctx.pose, *pivot);
        if v[1].abs() + v[2].abs() < 1e-3 || h.rx < 1.0 || h.ry < 1.0 { continue; }
        ctx.warps.push(Warp { inside: members(doc, &[h.bone]), c: (h.x, h.y), r: (h.rx, h.ry), yaw: v[1], pitch: v[2] });
    }
    let k = carry(doc, &ctx.pose, &ctx.world);
    if k.is_empty() { return; }
    for (i, m) in k.iter().enumerate() { ctx.world[i] = m.mul(&ctx.world[i]); ctx.skin[i] = m.mul(&ctx.skin[i]); }
    ctx.turned = k;
}

/// إزاحة نقطة راحة وزنها على الراس `w(عظمة)`.
pub fn shift(ctx: &FrameCtx, x: f32, y: f32, w: impl Fn(&[bool]) -> f32) -> (f32, f32) {
    let mut o = (0.0, 0.0);
    for p in &ctx.warps { let k = w(&p.inside); if k > 0.0 { let s = p.shift(x, y); o.0 += s.0 * k; o.1 += s.1 * k; } }
    o
}

/// نسبة ربط نقطة بعظام معلّمة.
pub fn held(doc: &Document, w: &SkinW, on: &[bool]) -> f32 {
    let (mut a, mut t) = (0.0, 0.0);
    for (b, k) in w.pairs() { if let Some(i) = doc.bone_index(b) { t += k; if on.get(i) == Some(&true) { a += k; } } }
    if t > 0.0 { a / t } else { 0.0 }
}

/// يبني استدارة لشخصية (`d` نسخة بيها هالشخصية بس). None إذا ما بيها عظام.
pub fn build(d: &Document, frame: f32) -> Option<Fx> {
    if d.bones.is_empty() { return None; }
    if let Some(f) = d.fx.iter().find(|f| matches!(f, Fx::Facing { .. })) { return Some(f.clone()); }
    let root = crate::presets::root_index(d);
    let rest = crate::presets::base_world(d);
    let tops: Vec<Id> = d.bones.iter().filter(|b| b.parent.map_or(true, |p| d.bone(p).is_none())).map(|b| b.id).collect();
    // المحور: نص الوركين، وإلا الراس، وإلا نص الشخصية المرسومة
    let legs = crate::presets::two_legs(d);
    let head = crate::presets::head_chest(d).0;
    let mid = if legs.len() == 2 { (rest[legs[0].thigh].tx + rest[legs[1].thigh].tx) * 0.5 } else if let Some(h) = head { rest[h].tx }
        else { crate::presets::char_bounds(d, -1.0).map_or(rest[root].tx, |b| (b[0] + b[2]) * 0.5) };
    Some(Fx::Facing { id: 0, pivot: d.bones[root].id, tops, dx: mid - rest[root].tx, head: head.and_then(|h| head_shape(d, h, frame)) })
}

/// بيضوي الراس من رسمته الظاهرة، ومكان العيون يگول گدامي لو جانبي.
fn head_shape(d: &Document, head: usize, frame: f32) -> Option<HeadShape> {
    let bone = d.bones[head].id;
    let inside = members(d, &[bone]);
    let pose = crate::anim::evaluate(d, frame.max(0.0));
    let mut boxes: Vec<[f32; 4]> = vec![];
    for (li, l) in d.layers.iter().enumerate() {
        if !l.visible || pose.layer_opacity[li] < 0.05 { continue; }
        let Some(c) = Document::cell_index_at(l, frame.max(0.0) as u32) else { continue };
        for s in &l.cells[c].strokes {
            let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN]; let mut n = 0;
            for (i, p) in s.points.iter().enumerate() {
                let k = match &s.skin { Some(w) if w.len() == s.points.len() => held(d, &w[i], &inside), _ => layer_held(d, l, &inside) };
                if k > 0.6 { n += 1; b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]; }
            }
            if n * 2 > s.points.len() && b[2] > b[0] && b[3] > b[1] { boxes.push(b); }
        }
    }
    // عيون الوجه تدلنا على نصه؛ الشعر الطويل والقبعة ما يوسعون الوجه
    let eyes = crate::gaze::find(d, frame.max(0.0), None);
    let ids: BTreeSet<Id> = eyes.iter().flat_map(|e| e.white.iter().chain(&e.pupil)).copied().collect();
    let mut eye: Option<[f32; 4]> = None;
    for s in d.layers.iter().filter(|l| l.visible).flat_map(|l| l.cells.iter().flat_map(|c| &c.strokes)).filter(|s| ids.contains(&s.id)) {
        for p in &s.points { eye = Some(match eye { Some(b) => [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)], None => [p.x, p.y, p.x, p.y] }); }
    }
    let area = |b: &[f32; 4]| (b[2] - b[0]) * (b[3] - b[1]);
    let e = eye.map(|b| ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5));
    // الوجه: أكبر شكل بالراس يلم العيون ومو أطول من عرضه بهواي
    let face = boxes.iter().filter(|b| e.map_or(true, |e| b[0] < e.0 && e.0 < b[2] && b[1] < e.1 && e.1 < b[3])).filter(|b| { let r = (b[3] - b[1]) / (b[2] - b[0]); r > 0.5 && r < 2.0 })
        .max_by(|a, b| area(a).total_cmp(&area(b))).copied()?;
    let (rx, ry) = ((face[2] - face[0]) * 0.5, (face[3] - face[1]) * 0.5);
    let (x, y) = ((face[0] + face[2]) * 0.5, (face[1] + face[3]) * 0.5);
    let off = e.map_or(crate::presets::rest_facing(d) * 0.5, |e| ((e.0 - x) / rx).clamp(-1.0, 1.0));
    (rx > 2.0 && ry > 2.0).then_some(HeadShape { bone, x, y, rx, ry, off })
}

/// نسبة ربط الطبقة كلها (بدون أوزان نقاط).
pub fn layer_held(d: &Document, l: &Layer, on: &[bool]) -> f32 {
    let hit = |b: Id| d.bone_index(b).is_some_and(|i| on.get(i) == Some(&true));
    if !l.parents.is_empty() { let t: f32 = l.parents.iter().map(|p| p.1.max(0.0)).sum(); return if t > 0.0 { l.parents.iter().filter(|p| hit(p.0)).map(|p| p.1.max(0.0)).sum::<f32>() / t } else { 0.0 }; }
    l.bone.is_some_and(hit) as u8 as f32
}

/// يضيف الاستدارة للمشروع إذا مو موجودة ويرجع عظمة المحور.
pub fn ensure(doc: &mut Document, f: Fx) -> Option<Id> {
    let Fx::Facing { pivot, .. } = &f else { return None };
    let p = *pivot;
    if !doc.fx.iter().any(|x| matches!(x, Fx::Facing { pivot, .. } if *pivot == p)) { let id = doc.alloc(); let mut f = f; f.set_id(id); doc.fx.push(f); }
    Some(p)
}

/// المكان المحلي لعظمة بعد مراية كاملة (بدون الاعتماد على هالمؤثر): للبرامج الثانية وقت التصدير.
fn flip_local(l: &mut crate::anim::Local, x: f32) {
    l.x = 2.0 * x - l.x;
    if l.rot.sin().abs() > l.rot.cos().abs() { l.rot = crate::geom::wrap_angle(std::f32::consts::PI - l.rot); l.sy = -l.sy; } else { l.rot = -l.rot; l.sx = -l.sx; }
}

/// نسخة للتصدير: المراية تصير مفاتيح عادية على قمم الشخصية، لأن باقي البرامج ما تعرف قناة الاستدارة.
/// لفة الراس (الملامح) ما إلها مقابل بالعظام، فما تنتقل.
pub fn baked(doc: &Document) -> Option<Document> {
    if !doc.fx.iter().any(|f| matches!(f, Fx::Facing { .. })) { return None; }
    let mut d = doc.clone();
    d.fx.retain(|f| !matches!(f, Fx::Facing { .. }));
    let poses: Vec<Pose> = (0..doc.frames).map(|f| crate::anim::evaluate_keys(doc, f as f32)).collect();
    for f in &doc.fx {
        let Fx::Facing { pivot, tops, dx, .. } = f else { continue };
        let Some(pi) = doc.bone_index(*pivot) else { continue };
        let turned: Vec<bool> = poses.iter().map(|p| at(doc, p, *pivot)[0] < 0.0).collect();
        if !turned.iter().any(|t| *t) { continue; }
        for t in tops {
            let Some(i) = doc.bone_index(*t) else { continue };
            let vals: Vec<crate::anim::Local> = poses.iter().zip(&turned).map(|(p, on)| { let mut l = p.locals[i]; if *on { flip_local(&mut l, crate::rig::world(doc, &p.locals)[pi].tx + dx); } l }).collect();
            d.tracks.retain(|k| k.target != Target::Bone(*t));
            for (c, tol) in [(Channel::X, 0.05), (Channel::Y, 0.05), (Channel::Rot, 0.002), (Channel::Sx, 0.002), (Channel::Sy, 0.002)] {
                let v: Vec<f32> = vals.iter().map(|l| match c { Channel::X => l.x, Channel::Y => l.y, Channel::Rot => l.rot, Channel::Sx => l.sx, _ => l.sy }).collect();
                // كل مقطع اتجاه لحاله: القفزة بيناتهم ما تصير حركة بطيئة
                let (mut keys, mut a) = (vec![], 0);
                while a < v.len() {
                    let mut b = a; while b + 1 < v.len() && turned[b + 1] == turned[a] { b += 1; }
                    let mut ks = crate::import::sparse_keys(&v[a..=b], tol);
                    for k in &mut ks { k.frame += a as f32; }
                    if let Some(k) = ks.last_mut() { k.interp = Interp::Step; }
                    keys.extend(ks); a = b + 1;
                }
                d.tracks.push(Track { target: Target::Bone(*t), channel: c, keys });
            }
        }
    }
    d.tracks.retain(|t| !is(t.channel));
    Some(d)
}

/// يشغّل حركة جاهزة وينطي الشخصية اتجاهها الصحيح.
/// الحركات تنحسب بوضع الرسم الأصلي؛ إذا الشخصية لازم تطلع معكوسة: نحسبها على لوحة معكوسة، وبعدها نرجع المكان.
/// `now` اتجاه الوجه بدون المراية، `f` ياخذ الاتجاه الي يحسب بيه.
pub fn directed<R>(doc: &mut Document, from: f32, now: f32, want: f32, f: impl FnOnce(&mut Document, f32) -> Result<R, String>) -> Result<R, String> {
    let fx = build(doc, from);
    let Some(Fx::Facing { pivot, tops, dx, .. }) = fx.clone() else { return f(doc, want) };
    let was = at(doc, &crate::anim::evaluate_keys(doc, from), pivot)[0] < 0.0;
    let flip = want != now;
    // أبد ما صارت استدارة ولا مطلوبة: نفس الطريق القديم بالضبط
    if !flip && !doc.tracks.iter().any(|t| t.target == Target::Bone(pivot) && t.channel == Channel::Turn) { return f(doc, want); }
    let pi = doc.bone_index(pivot).ok_or("محور الشخصية ضايع")?;
    // خارج مدة الحركة تبقى الاستدارة القديمة
    let turns: Vec<Track> = doc.tracks.iter().filter(|t| is(t.channel) && t.target == Target::Bone(pivot)).cloned().collect();
    doc.tracks.retain(|t| !(t.channel == Channel::Turn && t.target == Target::Bone(pivot)));
    let r = if flip {
        let line = |d: &Document, fr: f32| crate::rig::world(d, &crate::anim::evaluate_keys(d, fr).locals)[pi].tx + dx;
        let orig = doc.clone();
        let shift = doc.width as f32 - 2.0 * line(doc, from);
        let slide = |d: &mut Document, by: f32| for t in &tops {
            let rest = d.bone(*t).map_or(0.0, |b| b.x);
            match d.tracks.iter_mut().find(|k| k.target == Target::Bone(*t) && k.channel == Channel::X && !k.keys.is_empty()) {
                Some(k) => for k in &mut k.keys { k.value += by; },
                None => d.tracks.push(Track { target: Target::Bone(*t), channel: Channel::X, keys: vec![Key { frame: 0.0, value: rest + by, interp: Interp::Linear }] }),
            }
        };
        slide(doc, shift);
        let r = f(doc, -want);
        slide(doc, -shift);
        if r.is_ok() {
            // المكان بعد المراية: كل قطعة ترجع بضعف ما مشى المحور
            let end = doc.frames.max(1);
            let gone: Vec<f32> = (0..end).map(|i| line(doc, i as f32) - line(&orig, i as f32)).collect();
            if gone.iter().any(|g| g.abs() > 1e-3) {
                let poses: Vec<Pose> = (0..end).map(|i| crate::anim::evaluate_keys(doc, i as f32)).collect();
                let d = |f: f32| { let f = f.clamp(0.0, end as f32 - 1.0); let i = f as usize; let j = (i + 1).min(gone.len() - 1); gone[i] + (gone[j] - gone[i]) * f.fract() };
                for t in &tops {
                    let Some(bi) = doc.bone_index(*t) else { continue };
                    let want: Vec<f32> = poses.iter().zip(&gone).map(|(p, g)| p.locals[bi].x - 2.0 * g).collect();
                    let Some(k) = doc.tracks.iter_mut().find(|k| k.target == Target::Bone(*t) && k.channel == Channel::X) else { continue };
                    let mut keys = k.keys.clone();
                    for x in &mut keys { x.value -= 2.0 * d(x.frame); }
                    // المفاتيح ما تكفي (قطعة واگفة والجسم يمشي)؟ نعيد أخذها إطار إطار
                    let off = (0..end as usize).any(|i| (crate::anim::sample(&keys, i as f32, false).unwrap_or(0.0) - want[i]).abs() > 0.4);
                    k.keys = if off { crate::import::sparse_keys(&want, 0.1) } else { keys };
                }
            }
        }
        // مفاتيح X الي ضفناها وما تغيرت تنشال
        doc.tracks.retain(|t| !(t.channel == Channel::X && t.keys.len() == 1 && matches!(t.target, Target::Bone(b) if tops.contains(&b) && !orig.tracks.iter().any(|o| o.target == t.target && o.channel == Channel::X) && orig.bone(b).is_some_and(|b| (b.x - t.keys[0].value).abs() < 1e-3))));
        r
    } else { f(doc, want) };
    let value = if flip { -1.0 } else { 1.0 };
    let mut keys: Vec<Key> = turns.iter().find(|t| t.channel == Channel::Turn).map(|t| t.keys.clone()).unwrap_or_default();
    if r.is_ok() {
        if keys.is_empty() && from > 0.5 { keys.push(Key { frame: 0.0, value: 1.0, interp: Interp::Step }); }
        keys.retain(|k| k.frame < from - 1e-3);
        // المفتاح الي قبله يقفز حتى الشخصية ما تصير خيط رفيع طول المدة
        if let Some(k) = keys.last_mut() { k.interp = Interp::Step; }
        if was != flip || keys.is_empty() { keys.push(Key { frame: from, value, interp: Interp::Step }); }
    }
    if !keys.is_empty() { doc.tracks.push(Track { target: Target::Bone(pivot), channel: Channel::Turn, keys }); }
    ensure(doc, fx.unwrap());
    r
}

/// الشخصية معكوسة بهالإطار؟ (1 أو -1)
pub fn side(doc: &Document, frame: f32) -> f32 {
    let Some(p) = doc.fx.iter().find_map(|f| match f { Fx::Facing { pivot, .. } => Some(*pivot), _ => None }) else { return 1.0 };
    if at(doc, &crate::anim::evaluate_keys(doc, frame), p)[0] < 0.0 { -1.0 } else { 1.0 }
}
