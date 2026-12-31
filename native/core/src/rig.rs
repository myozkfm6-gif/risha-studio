//! الهيكل العظمي: التحويلات العالمية، IK (تحليلي لعظمتين + CCD)، الأوزان، واقتراح الهيكل التلقائي.
use crate::anim::Local;
use crate::geom::*;
use crate::model::*;

/// هل يوجد تسلسل دائري بين العظام؟
pub fn has_cycle(doc: &Document) -> bool {
    for b in &doc.bones {
        let mut cur = b.parent;
        let mut steps = 0;
        while let Some(p) = cur {
            if p == b.id {
                return true;
            }
            steps += 1;
            if steps > doc.bones.len() + 1 {
                return true;
            }
            cur = doc.bone(p).and_then(|x| x.parent);
        }
    }
    false
}

/// هل يصبح `parent` أباً لـ `child` بدون حلقة؟
pub fn can_parent(doc: &Document, child: Id, parent: Option<Id>) -> bool {
    let mut cur = parent;
    let mut steps = 0;
    while let Some(p) = cur {
        if p == child {
            return false;
        }
        steps += 1;
        if steps > doc.bones.len() + 1 {
            return false;
        }
        cur = doc.bone(p).and_then(|x| x.parent);
    }
    true
}

/// اتجاه الدوران المحلي للعظمة بالعالم: ‎-1‎ إذا هي جوّا أب مقلوب (مرآة)، فزيادة الزاوية تدوّرها بالعكس.
pub fn turn_sign(doc: &Document, w: &[Affine], i: usize) -> f32 {
    match doc.bones[i].parent.and_then(|p| doc.bone_index(p)) { Some(pi) if w[pi].det() < 0.0 => -1.0, _ => 1.0 }
}

/// التحويلات العالمية لكل عظمة (بنفس ترتيب doc.bones) من تحويلات محلية.
pub fn world(doc: &Document, locals: &[Local]) -> Vec<Affine> {
    let n = doc.bones.len();
    let (mut out, mut rest) = (vec![None; n], vec![]);
    for i in 0..n { calc(doc, &|k| locals[k], Some(&mut rest), i, &mut out, 0); }
    out.into_iter().map(|m| m.unwrap_or_default()).collect()
}

/// مثل [`world`] بس تحسب عظام معينة وآباءها فقط (البقية تبقى بدون تحويل).
/// القيود وأهداف الأرجل تناديها مئات المرات بالإطار، والشخصية بيها مئات العظام: هذا الي يخلي الملف الثقيل سلس.
pub fn world_part(doc: &Document, locals: &[Local], want: &[usize]) -> Vec<Affine> {
    let (mut out, mut rest) = (vec![None; doc.bones.len()], vec![]);
    for &i in want { calc(doc, &|k| locals[k], Some(&mut rest), i, &mut out, 0); }
    out.into_iter().map(|m| m.unwrap_or_default()).collect()
}

/// تكبير العظمة الفعلي بعد «مط وكبس».
fn squashed(b: &Bone, l: &Local) -> (f32, f32) {
    if b.squash > 0.0 && l.sx.abs() > 1e-3 { (l.sx, l.sy * l.sx.abs().powf(-b.squash.min(4.0)).clamp(0.2, 5.0)) } else { (l.sx, l.sy) }
}

/// تحويل عظمة وحدة (وآبائها). `rest` ذاكرة وضع البداية: العظام بزاوية مستقلة تحتاجه حتى نلغي دوران الأب بس.
fn calc(doc: &Document, local: &dyn Fn(usize) -> Local, mut rest: Option<&mut Vec<Option<Affine>>>, i: usize, out: &mut Vec<Option<Affine>>, depth: usize) -> Affine {
    if let Some(m) = out[i] {
        return m;
    }
    let mut l = local(i);
    l.sy = squashed(&doc.bones[i], &l).1;
    let m = match doc.bones[i].parent.and_then(|p| doc.bone_index(p)) {
        Some(pi) if depth < 512 => {
            let pw = calc(doc, local, rest.as_deref_mut(), pi, out, depth + 1);
            let undo = match rest {
                Some(r) if doc.bones[i].fixed_angle => {
                    if r.is_empty() { r.resize(doc.bones.len(), None); }
                    let rp = calc(doc, &|k| Local::rest(&doc.bones[k]), None, pi, r, 0);
                    // شخصية انقلبت كلها (مرآة أفقية): زاوية البداية تنعكس وياها حتى القدم ما تدور
                    let flipped = pw.det() * rp.det() < 0.0;
                    let base = if flipped { std::f32::consts::PI - rp.angle() } else { rp.angle() };
                    crate::geom::wrap_angle(pw.angle() - base) * if pw.det() < 0.0 { -1.0 } else { 1.0 }
                }
                _ => 0.0,
            };
            if doc.bones[pi].solo_scale {
                // نشيل تكبير الأب من محاور الابن، ونخلي مكانه ويا طرف الأب
                let (px, py) = squashed(&doc.bones[pi], &local(pi));
                let (kx, ky) = (1.0 / px.abs().max(1e-3), 1.0 / py.abs().max(1e-3));
                let at = pw.apply(l.x, l.y);
                let mut b = pw.mul(&Affine::scale(kx, ky)).mul(&Affine::trs(0.0, 0.0, l.rot - undo, l.sx, l.sy));
                let o = b.apply(0.0, 0.0);
                b = Affine::translate(at.0 - o.0, at.1 - o.1).mul(&b);
                b
            } else { pw.mul(&Affine::trs(l.x, l.y, l.rot - undo, l.sx, l.sy)) }
        }
        _ => Affine::trs(l.x, l.y, l.rot, l.sx, l.sy),
    };
    out[i] = Some(m);
    m
}

pub fn rest_locals(doc: &Document) -> Vec<Local> {
    doc.bones.iter().map(Local::rest).collect()
}

/// مصفوفات التشويه: pose * inverse(rest).
pub fn skin_matrices(doc: &Document, pose_world: &[Affine]) -> Vec<Affine> {
    let rest = world(doc, &rest_locals(doc));
    rest.iter()
        .zip(pose_world)
        .map(|(r, p)| p.mul(&r.invert().unwrap_or_default()))
        .collect()
}

/// بداية ونهاية العظمة بالإحداثيات العالمية.
pub fn bone_segment(doc: &Document, w: &[Affine], i: usize) -> ((f32, f32), (f32, f32)) {
    let m = w[i];
    (m.apply(0.0, 0.0), m.apply(doc.bones[i].length, 0.0))
}

/// أقرب عظمة لنقطة (للتحديد باللمس): يعيد (index, المسافة).
pub fn pick_bone(doc: &Document, w: &[Affine], x: f32, y: f32) -> Option<(usize, f32)> {
    // للحسابات (ربط تلقائي): كل العظام حتى المخفية بصرياً
    nearest(doc, w, x, y, None, true)
}

pub fn pick_bone_of(doc: &Document, w: &[Affine], x: f32, y: f32, only: Option<&std::collections::HashSet<Id>>) -> Option<(usize, f32)> {
    // للمس: المخفية ما تنلمس
    nearest(doc, w, x, y, only, false)
}

fn nearest(doc: &Document, w: &[Affine], x: f32, y: f32, only: Option<&std::collections::HashSet<Id>>, hidden: bool) -> Option<(usize, f32)> {
    let mut best: Option<(usize, f32)> = None;
    for i in (0..doc.bones.len()).filter(|&i| (hidden || !doc.bones[i].hidden) && only.map_or(true, |o| o.contains(&doc.bones[i].id))) {
        let ((ax, ay), (bx, by)) = bone_segment(doc, w, i);
        let (d2, _) = seg_dist2(x, y, ax, ay, bx, by);
        let d = d2.sqrt();
        if best.map_or(true, |(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    best
}

fn clamp_limit(b: &Bone, rot: f32) -> f32 {
    match b.limit {
        Some([lo, hi]) if lo <= hi && lo.is_finite() && hi.is_finite() => rot.clamp(lo, hi),
        _ => rot,
    }
}

/// IK تحليلي لعظمتين متتاليتين. يعدّل `locals` ويعيد true إذا الهدف ضمن المدى.
pub fn solve_two_bone(doc: &Document, locals: &mut [Local], b1: usize, b2: usize, tx: f32, ty: f32, bend: f32) -> bool {
    let w = world_part(doc, locals, &[b1, b2]);
    let p0 = w[b1].apply(0.0, 0.0);
    let p1 = w[b2].apply(0.0, 0.0);
    let p2 = w[b2].apply(doc.bones[b2].length, 0.0);
    let l1 = dist2(p0.0, p0.1, p1.0, p1.1).sqrt();
    let l2 = dist2(p1.0, p1.1, p2.0, p2.1).sqrt();
    if l1 < 1e-4 || l2 < 1e-4 {
        return false;
    }
    let dx = tx - p0.0;
    let dy = ty - p0.1;
    let d_raw = (dx * dx + dy * dy).sqrt();
    let reachable = d_raw <= l1 + l2 && d_raw >= (l1 - l2).abs();
    // عظمة طولها صفر (عظام التحكم بموهو) ما تنحل بالمثلث: نتركها، وبدون انهيار
    let (lo, hi) = ((l1 - l2).abs() + 1e-3, l1 + l2 - 1e-3);
    if !(l1 > 1e-4 && l2 > 1e-4 && hi > lo && d_raw.is_finite()) { return false; }
    let d = d_raw.clamp(lo, hi);
    let base = dy.atan2(dx);
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let a = cos_a.acos() * if bend != 0.0 { bend.signum() } else {
        // 0 = تلقائي: نفس جهة الثني الحالية (المفاتيح)، وإذا الطرف مستقيم فجهة وضع البداية
        let side = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        let mut s = side(p0, p1, p2);
        if s.abs() < l1 * l2 * 0.01 {
            let r = world_part(doc, &rest_locals(doc), &[b1, b2]);
            s = side(r[b1].apply(0.0, 0.0), r[b2].apply(0.0, 0.0), r[b2].apply(doc.bones[b2].length, 0.0));
        }
        if s >= 0.0 { 1.0 } else { -1.0 }
    };
    let want1 = base - a;
    let cur1 = (p1.1 - p0.1).atan2(p1.0 - p0.0);
    locals[b1].rot = clamp_limit(&doc.bones[b1], locals[b1].rot + wrap_angle(want1 - cur1) * turn_sign(doc, &w, b1));
    // العظمة الثانية بعد تحديث الأولى
    let w = world_part(doc, locals, &[b1, b2]);
    let q1 = w[b2].apply(0.0, 0.0);
    let q2 = w[b2].apply(doc.bones[b2].length, 0.0);
    let want2 = (ty - q1.1).atan2(tx - q1.0);
    let cur2 = (q2.1 - q1.1).atan2(q2.0 - q1.0);
    locals[b2].rot = clamp_limit(&doc.bones[b2], locals[b2].rot + wrap_angle(want2 - cur2) * turn_sign(doc, &w, b2));
    reachable
}

/// CCD لسلسلة أي طول (من الجذر إلى الطرف). يعيد المسافة المتبقية للهدف.
pub fn solve_ccd(doc: &Document, locals: &mut [Local], chain: &[usize], tx: f32, ty: f32, iterations: usize) -> f32 {
    let Some(&tip) = chain.last() else { return f32::INFINITY };
    let mut err = f32::INFINITY;
    for _ in 0..iterations.max(1) {
        for &j in chain.iter().rev() {
            let w = world_part(doc, locals, &[tip, j]);
            let e = w[tip].apply(doc.bones[tip].length, 0.0);
            let o = w[j].apply(0.0, 0.0);
            let cur = (e.1 - o.1).atan2(e.0 - o.0);
            let want = (ty - o.1).atan2(tx - o.0);
            locals[j].rot = clamp_limit(&doc.bones[j], locals[j].rot + wrap_angle(want - cur) * turn_sign(doc, &w, j));
        }
        let w = world_part(doc, locals, &[tip]);
        let e = w[tip].apply(doc.bones[tip].length, 0.0);
        err = dist2(e.0, e.1, tx, ty).sqrt();
        if err < 0.5 {
            break;
        }
    }
    err
}

/// ربط تلقائي لنقاط خط بعظمتين بالأقرب (أوزان عكس مربع المسافة، مجموعها 1).
pub fn auto_weights(doc: &Document, rest_world: &[Affine], pts: &[Pt]) -> Option<Vec<SkinW>> {
    if doc.bones.is_empty() {
        return None;
    }
    let segs: Vec<_> = (0..doc.bones.len()).map(|i| bone_segment(doc, rest_world, i)).collect();
    let mut out = Vec::with_capacity(pts.len());
    for p in pts {
        let mut best = [(usize::MAX, f32::INFINITY); 2];
        for (i, ((ax, ay), (bx, by))) in segs.iter().enumerate() {
            let (d2, _) = seg_dist2(p.x, p.y, *ax, *ay, *bx, *by);
            if d2 < best[0].1 {
                best[1] = best[0];
                best[0] = (i, d2);
            } else if d2 < best[1].1 {
                best[1] = (i, d2);
            }
        }
        let (i0, d0) = best[0];
        let b0 = doc.bones[i0].id;
        let (w0, b1, w1) = if best[1].0 != usize::MAX {
            let (i1, d1) = best[1];
            // بعيدة جداً؟ ربط كامل بالأقرب
            if d1.sqrt() > d0.sqrt() * 2.5 + 8.0 {
                (1.0, b0, 0.0)
            } else {
                let a = 1.0 / (d0 + 1.0);
                let b = 1.0 / (d1 + 1.0);
                (a / (a + b), doc.bones[i1].id, b / (a + b))
            }
        } else {
            (1.0, b0, 0.0)
        };
        out.push(SkinW::two(b0, w0, b1, w1));
    }
    Some(out)
}

/// نتيجة اقتراح الهيكل التلقائي.
pub struct RigSuggestion {
    pub bones: Vec<Bone>,
    pub confidence: f32,
    pub note: String,
}

/// يقترح هيكلاً بشرياً داخل صندوق الرسم. اقتراح قابل للتصحيح، وليس تحليلاً دقيقاً.
pub fn suggest_humanoid(doc: &mut Document, min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> RigSuggestion {
    let w = (max_x - min_x).max(1.0);
    let h = (max_y - min_y).max(1.0);
    let cx = (min_x + max_x) * 0.5;
    let up = -std::f32::consts::FRAC_PI_2;
    let down = std::f32::consts::FRAC_PI_2;
    // نسب تقريبية لجسم كرتوني: الرأس ~ ربع الطول
    let hip_y = min_y + h * 0.58;
    let mut bones = vec![];
    let mut mk = |doc: &mut Document, name: &str, parent: Option<Id>, wx: f32, wy: f32, wrot: f32, len: f32, color: u32| -> Id {
        let id = doc.alloc();
        bones.push((id, name.to_string(), parent, wx, wy, wrot, len, color));
        id
    };
    let root = mk(doc, "الجذر", None, cx, hip_y, up, h * 0.06, 0xFFFF8A1E);
    let spine = mk(doc, "العمود", Some(root), cx, hip_y - h * 0.06, up, h * 0.2, 0xFFF43D4E);
    let neck = mk(doc, "الرقبة", Some(spine), cx, hip_y - h * 0.26, up, h * 0.06, 0xFFF43D4E);
    mk(doc, "الرأس", Some(neck), cx, hip_y - h * 0.32, up, h * 0.24, 0xFF9B2C7A);
    let sh_y = hip_y - h * 0.24;
    let arm = w * 0.22;
    let ua_l = mk(doc, "عضد يسار", Some(spine), cx + w * 0.12, sh_y, down - 0.35, arm, 0xFF2EA8E6);
    mk(doc, "ساعد يسار", Some(ua_l), 0.0, 0.0, down - 0.15, arm, 0xFF2EA8E6);
    let ua_r = mk(doc, "عضد يمين", Some(spine), cx - w * 0.12, sh_y, down + 0.35, arm, 0xFF2EA8E6);
    mk(doc, "ساعد يمين", Some(ua_r), 0.0, 0.0, down + 0.15, arm, 0xFF2EA8E6);
    let leg = (max_y - hip_y) * 0.5;
    let th_l = mk(doc, "فخذ يسار", Some(root), cx + w * 0.08, hip_y, down, leg, 0xFF5B124F);
    mk(doc, "ساق يسار", Some(th_l), 0.0, 0.0, down, leg, 0xFF5B124F);
    let th_r = mk(doc, "فخذ يمين", Some(root), cx - w * 0.08, hip_y, down, leg, 0xFF5B124F);
    mk(doc, "ساق يمين", Some(th_r), 0.0, 0.0, down, leg, 0xFF5B124F);
    // تحويل الإحداثيات العالمية إلى محلية مع الحفاظ على تسلسل الأب
    let mut world_of: std::collections::HashMap<Id, Affine> = Default::default();
    let mut out = vec![];
    for (id, name, parent, wx, wy, wrot, len, color) in bones.into_iter() {
        let pw = parent.and_then(|p| world_of.get(&p).copied());
        // العظام التي موضعها (0,0) تبدأ من نهاية الأب
        let (gx, gy) = match (pw, wx == 0.0 && wy == 0.0) {
            (Some(m), true) => {
                let plen = out.iter().find(|b: &&Bone| Some(b.id) == parent).map_or(0.0, |b| b.length);
                m.apply(plen, 0.0)
            }
            _ => (wx, wy),
        };
        let wm = Affine::trs(gx, gy, wrot, 1.0, 1.0);
        let local = match pw {
            Some(m) => m.invert().unwrap_or_default().mul(&wm),
            None => wm,
        };
        world_of.insert(id, wm);
        out.push(Bone {
            id,
            name,
            parent,
            x: local.tx,
            y: local.ty,
            rot: local.angle(),
            sx: 1.0,
            sy: 1.0,
            length: len,
            color,
            limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None,
            owner: None,
        });
    }
    let aspect = h / w;
    let confidence = if (1.2..=4.0).contains(&aspect) { 0.55 } else { 0.25 };
    RigSuggestion {
        bones: out,
        confidence,
        note: if confidence > 0.5 {
            "اقتراح مبني على نسب الجسم داخل صندوق الرسم. اسحب المفاصل لتصحيحها قبل الربط.".into()
        } else {
            "شكل الرسم لا يشبه جسماً واقفاً؛ الاقتراح ضعيف ويحتاج تصحيحاً يدوياً.".into()
        },
    }
}
