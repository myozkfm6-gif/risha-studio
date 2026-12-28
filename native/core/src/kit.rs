//! عدّة المحرك: أساليب المشي، وأشكال الإيد، والقعدة والوقوف، ومنع دخول الإيد بالجسم، ودمج حركتين، وأفواه وعيون جاهزة.
use crate::anim::{evaluate_keys, Local};
use crate::geom::wrap_angle;
use crate::model::*;
use crate::perform::two_bone;
use crate::rig;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;

fn smooth(u: f32) -> f32 { let u = u.clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) }

/// عظام شخصية وحدة (أو كل العظام).
fn mine(doc: &Document, who: Option<&str>) -> Result<BTreeSet<Id>, String> {
    Ok(crate::cast::bones_of(doc, who)?.unwrap_or_else(|| doc.bones.iter().map(|b| b.id).collect()))
}
fn set_key(doc: &mut Document, bone: Id, ch: Channel, frame: f32, value: f32, interp: Interp) {
    let target = Target::Bone(bone);
    let i = doc.tracks.iter().position(|t| t.target == target && t.channel == ch).unwrap_or_else(|| { doc.tracks.push(Track { target, channel: ch, keys: vec![] }); doc.tracks.len() - 1 });
    let keys = &mut doc.tracks[i].keys;
    keys.retain(|k| (k.frame - frame).abs() > 0.01);
    keys.push(Key { frame, value, interp });
    keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
}
fn rest_value(doc: &Document, bone: usize, ch: Channel) -> f32 { let b = &doc.bones[bone]; match ch { Channel::X => b.x, Channel::Y => b.y, Channel::Rot => b.rot, Channel::Sx => b.sx, Channel::Sy => b.sy, _ => 0.0 } }
/// قبل أي حركة جديدة بوسط المشهد: نثبّت الي كان، حتى ما تنسحب الحركة على الي قبلها.
fn anchor(doc: &mut Document, bone: Id, ch: Channel, frame: f32) {
    let Some(i) = doc.bone_index(bone) else { return };
    let l = evaluate_keys(doc, frame).locals[i];
    let v = match ch { Channel::X => l.x, Channel::Y => l.y, Channel::Rot => l.rot, Channel::Sx => l.sx, _ => l.sy };
    set_key(doc, bone, ch, frame, v, Interp::Linear);
}
fn group_of(doc: &Document) -> BTreeMap<Id, u8> { crate::limbs::groups(doc).into_iter().collect() }
fn extend(doc: &mut Document, to: f32) { if doc.frames < to as u32 + 1 { doc.frames = to as u32 + 1; } }

// ---------------------------------------------------------------- أساليب المشي والركض والقفز
/// (المعرّف، الاسم، ميلان الجذع، ميلان الراس، سعة الإيدين، سعة الرجلين، سعة النطّة، مدة الخطوة)
pub const STYLES: &[(&str, &str, f32, f32, f32, f32, f32, f32)] = &[
    ("normal", "عادي", 0.0, 0.0, 1.0, 1.0, 1.0, 1.0), ("happy", "فرحان", -0.05, -0.1, 1.35, 1.1, 1.7, 0.85), ("sad", "حزين", 0.18, 0.28, 0.4, 0.75, 0.5, 1.4),
    ("tired", "تعبان", 0.26, 0.2, 0.5, 0.65, 0.6, 1.65), ("sneak", "متسلل", 0.24, -0.06, 0.55, 1.25, 0.35, 1.5), ("proud", "متكبر", -0.12, -0.14, 1.2, 1.05, 0.9, 1.15),
    ("heavy", "ثقيل", 0.08, 0.06, 0.75, 0.85, 1.9, 1.3), ("quick", "مستعجل", 0.1, 0.0, 1.2, 1.1, 1.0, 0.65), ("child", "طفولي", -0.03, 0.05, 1.5, 0.9, 2.1, 0.75), ("march", "عسكري", -0.04, -0.03, 1.7, 1.4, 0.6, 0.95)];

/// يطبّق أسلوب على حركة مكتوبة بالمدة [from, to]: ميلان وسعة وسرعة. يرجّع نهاية الحركة الجديدة.
pub fn style(doc: &mut Document, who: Option<&str>, id: &str, from: f32, to: f32) -> Result<f32, String> {
    let s = STYLES.iter().find(|s| s.0 == id).ok_or("أسلوب غير معروف")?;
    let bones = mine(doc, who)?;
    let group = group_of(doc);
    let (head, chest, dir) = crate::presets::head_chest(doc);
    let rest = crate::presets::base_world(doc);
    let lean = |i: Option<usize>, v: f32| i.map(|i| (doc.bones[i].id, dir * v * rig::turn_sign(doc, &rest, i)));
    let leans = [lean(chest, s.2), lean(head, s.3)];
    let bone_rest: BTreeMap<Id, usize> = doc.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    let mut touched = 0;
    let rests: Vec<[f32; 3]> = doc.bones.iter().map(|b| [b.x, b.y, b.rot]).collect();
    let parents: Vec<bool> = doc.bones.iter().map(|b| b.parent.is_none()).collect();
    for t in &mut doc.tracks {
        let Target::Bone(b) = t.target else { continue };
        if !bones.contains(&b) { continue; }
        let Some(&i) = bone_rest.get(&b) else { continue };
        let g = group.get(&b).copied().unwrap_or(0);
        let k = match t.channel { Channel::Rot if g == 1 || g == 2 => s.4, Channel::Rot if g == 3 || g == 4 => s.5, Channel::Y if parents[i] || g == 6 => s.6, _ => 1.0 };
        let r = match t.channel { Channel::X => rests[i][0], Channel::Y => rests[i][1], _ => rests[i][2] };
        for key in t.keys.iter_mut().filter(|k| k.frame >= from - 0.01 && k.frame <= to + 0.01) {
            if (k - 1.0).abs() > 1e-4 { key.value = r + if t.channel == Channel::Rot { wrap_angle(key.value - r) * k } else { (key.value - r) * k }; }
            key.frame = from + (key.frame - from) * s.7;
            touched += 1;
        }
        t.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
    }
    if touched == 0 { return Err("ماكو حركة بهالمدة حتى يتطبق عليها الأسلوب".into()); }
    let end = from + (to - from) * s.7;
    extend(doc, end);
    for (bone, add) in leans.into_iter().flatten() {
        if add.abs() < 1e-4 { continue; }
        let Some(i) = doc.bone_index(bone) else { continue };
        let has = doc.tracks.iter().position(|t| t.target == Target::Bone(bone) && t.channel == Channel::Rot);
        let inside = has.is_some_and(|k| doc.tracks[k].keys.iter().any(|x| x.frame >= from - 0.01 && x.frame <= end + 0.01));
        if let (Some(k), true) = (has, inside) { for key in doc.tracks[k].keys.iter_mut().filter(|x| x.frame >= from - 0.01 && x.frame <= end + 0.01) { key.value += add; } }
        else { let base = evaluate_keys(doc, from).locals[i].rot; if from > 0.5 { set_key(doc, bone, Channel::Rot, from - 1.0, base, Interp::Linear); } set_key(doc, bone, Channel::Rot, from, base + add, Interp::Linear); set_key(doc, bone, Channel::Rot, end, base + add, Interp::Linear); }
    }
    Ok(end)
}

// ---------------------------------------------------------------- أشكال الإيد
/// (المعرّف، الاسم، انثناء: إبهام، سبابة، وسطى، بنصر، خنصر)
pub const HANDS: &[(&str, &str, [f32; 5])] = &[
    ("open", "كف مفتوح", [0.0, 0.0, 0.0, 0.0, 0.0]), ("fist", "قبضة", [0.8, 1.0, 1.0, 1.0, 1.0]), ("point", "يأشّر", [0.8, 0.0, 1.0, 1.0, 1.0]),
    ("victory", "علامة النصر", [0.8, 0.0, 0.0, 1.0, 1.0]), ("thumb", "إعجاب", [0.0, 1.0, 1.0, 1.0, 1.0]), ("ok", "تمام", [0.55, 0.6, 0.05, 0.0, 0.0]),
    ("rock", "روك", [0.6, 0.0, 1.0, 1.0, 0.0]), ("three", "ثلاثة", [0.8, 0.0, 0.0, 0.0, 1.0]), ("relax", "مرتخية", [0.2, 0.25, 0.3, 0.35, 0.4])];
const FINGERS: [&[&str]; 5] = [&["إبهام", "thumb"], &["سبابة", "index"], &["وسطى", "middle"], &["بنصر", "ring"], &["خنصر", "pinky", "little"]];

/// يحط أصابع الإيد (side: "l" أو "r" أو "both") بشكل معين من الإطار `from`.
pub fn hand(doc: &mut Document, who: Option<&str>, side: &str, shape: &str, from: f32) -> Result<usize, String> {
    let h = HANDS.iter().find(|h| h.0 == shape).ok_or("شكل إيد غير معروف")?;
    let bones = mine(doc, who)?;
    let group = group_of(doc);
    let rest = rig::world(doc, &rig::rest_locals(doc));
    let from = from.max(0.0).round();
    let ramp = (doc.fps as f32 * 0.2).round().max(2.0);
    let mut done = 0;
    let want: &[u8] = match side { "l" => &[1], "r" => &[2], _ => &[1, 2] };
    for &g in want {
        let is = |i: usize, f: usize| { let n = doc.bones[i].name.to_lowercase(); bones.contains(&doc.bones[i].id) && group.get(&doc.bones[i].id) == Some(&g) && FINGERS[f].iter().any(|k| n.contains(k)) && !n.contains("قدم") };
        // جهة الثني: ناحية الإبهام
        let thumb = (0..doc.bones.len()).find(|&i| is(i, 0) && !doc.bones[i].name.starts_with("طرف"));
        let index = (0..doc.bones.len()).find(|&i| is(i, 2) && !doc.bones[i].name.starts_with("طرف"));
        let sign = match (thumb, index) { (Some(t), Some(i)) => { let d = (rest[i].angle().cos(), rest[i].angle().sin()); let v = (rest[t].tx - rest[i].tx, rest[t].ty - rest[i].ty); if d.0 * v.1 - d.1 * v.0 >= 0.0 { 1.0 } else { -1.0 } } _ => if g == 1 { 1.0 } else { -1.0 } };
        let mut moves = vec![];
        for i in 0..doc.bones.len() {
            let Some(f) = (0..5).find(|&f| is(i, f)) else { continue };
            let amount = h.2[f] * if f == 0 { 0.7 } else { 1.15 };
            // الإبهام ينطوي للداخل بعكس باقي الأصابع
            let dir = if f == 0 { -sign } else { sign };
            moves.push((doc.bones[i].id, rest_value(doc, i, Channel::Rot) + dir * amount * rig::turn_sign(doc, &rest, i)));
        }
        for (id, v) in moves { if from > 0.5 { anchor(doc, id, Channel::Rot, from); set_key(doc, id, Channel::Rot, from + ramp, v, Interp::Ease); } else { set_key(doc, id, Channel::Rot, 0.0, v, Interp::Linear); } done += 1; }
    }
    if done == 0 { return Err("هالشخصية ما بيها عظام أصابع. أضف «قالب الإيد» على الساعد أول".into()); }
    extend(doc, from + ramp);
    Ok(done)
}

// ---------------------------------------------------------------- القعدة والوقوف
/// (المعرّف، الاسم، نزول الحوض بنسبة طول الرجل، ميلان الجذع)
pub const STANCES: &[(&str, &str, f32, f32)] = &[("stand", "يوگف", 0.0, 0.0), ("sit_chair", "يگعد على كرسي", 0.36, -0.02), ("sit_floor", "يگعد على الأرض", 0.72, 0.1), ("crouch", "يقرفص", 0.52, 0.3)];

/// انتقال ناعم للقعدة أو الوقوف والقدمين مقفولة بمكانها. `chair` يرسم كرسي ورا الشخصية.
pub fn stance(doc: &mut Document, who: Option<&str>, kind: &str, from: f32, seconds: f32, chair: bool, face: Option<f32>) -> Result<usize, String> {
    let s = STANCES.iter().find(|s| s.0 == kind).ok_or("وضعية غير معروفة")?;
    let bones = mine(doc, who)?;
    let legs: Vec<_> = crate::presets::two_legs(doc).into_iter().filter(|l| bones.contains(&doc.bones[l.thigh].id)).collect();
    if legs.is_empty() { return Err("الشخصية ما بيها رجلين بعظام".into()); }
    let hip = doc.bones[legs[0].thigh].parent.and_then(|p| doc.bone_index(p)).ok_or("ما لگيت عظمة الحوض")?;
    let (_, chest, _) = crate::presets::head_chest(doc);
    // وين باچة الشخصية: من اختيار المستخدم، وإلا من قدميها ووجهها
    let dir = match face { Some(d) if d != 0.0 => d.signum(), _ => crate::cast::with(doc, who, |d| crate::perform::Puppet::build(d, from, true))?.dir };
    let rest = rig::rest_locals(doc);
    let rw = rig::world(doc, &rest);
    let reach = legs.iter().map(|l| doc.bones[l.thigh].length + l.shin.map_or(0.0, |x| doc.bones[x].length)).fold(1.0f32, f32::max);
    // الأرض من الرسمة نفسها: عظام الرجل مرات أقصر من الرجل المرسومة
    // ارتفاع الورك الحقيقي هو بداية الفخذ (أبوها مرات يكون على الأرض)
    let (hx, hy) = (rw[legs[0].thigh].tx, rw[legs[0].thigh].ty);
    let sole = drawing_bottom(doc, &bones).unwrap_or(hy + reach);
    let tall = reach.max(sole - hy);
    // القدمين بمكانهن الواگف، والهدف من وضع الرسم
    let feet: Vec<(usize, usize, (f32, f32))> = legs.iter().filter_map(|l| l.shin.map(|x| (l.thigh, x, rw[x].apply(doc.bones[x].length, 0.0)))).collect();
    let from = from.max(0.0).round();
    let n = (seconds.clamp(0.2, 10.0) * doc.fps.max(1) as f32).round().max(2.0) as usize;
    let start = evaluate_keys(doc, from).locals;
    let mut goal_hip = rest[hip];
    {
        let pw = doc.bones[hip].parent.and_then(|p| doc.bone_index(p)).map(|p| rw[p]).unwrap_or_default();
        let (x, y) = pw.invert().unwrap_or_default().apply(rw[hip].tx - dir * s.2 * tall * 0.25, rw[hip].ty + s.2 * tall);
        goal_hip.x = x; goal_hip.y = y;
    }
    let chest_goal = chest.map(|c| rest[c].rot + dir * s.3 * rig::turn_sign(doc, &rw, c));
    let mut keys: Vec<(usize, Channel, f32, f32)> = vec![];
    for i in 0..=n {
        let u = smooth(i as f32 / n as f32);
        let f = from + i as f32;
        let mut l = start.clone();
        l[hip].x = start[hip].x + (goal_hip.x - start[hip].x) * u;
        l[hip].y = start[hip].y + (goal_hip.y - start[hip].y) * u;
        if let (Some(c), Some(g)) = (chest, chest_goal) { l[c].rot = start[c].rot + wrap_angle(g - start[c].rot) * u; keys.push((c, Channel::Rot, f, l[c].rot)); }
        for &(t, sh, foot) in &feet {
            let want = if (foot.0 - rw[t].tx) * dir >= 0.0 { dir } else { -dir };
            two_bone(doc, &mut l, t, sh, (doc.bones[sh].length, 0.0), foot, want);
            keys.push((t, Channel::Rot, f, l[t].rot)); keys.push((sh, Channel::Rot, f, l[sh].rot));
        }
        keys.push((hip, Channel::X, f, l[hip].x)); keys.push((hip, Channel::Y, f, l[hip].y));
    }
    let end = from + n as f32;
    let touched: BTreeSet<(Id, u8)> = keys.iter().map(|k| (doc.bones[k.0].id, k.1 as u8)).collect();
    for t in &mut doc.tracks { if let Target::Bone(b) = t.target { if touched.contains(&(b, t.channel as u8)) { t.keys.retain(|k| k.frame < from - 0.01 || k.frame > end + 0.01); } } }
    if from > 0.5 { for &(b, c) in &touched { let ch = if c == Channel::X as u8 { Channel::X } else if c == Channel::Y as u8 { Channel::Y } else { Channel::Rot }; if !doc.tracks.iter().any(|t| t.target == Target::Bone(b) && t.channel == ch && !t.keys.is_empty()) { let i = doc.bone_index(b).unwrap(); let v = rest_value(doc, i, ch); set_key(doc, b, ch, 0.0, v, Interp::Linear); } } }
    let made = keys.len();
    for (i, ch, f, v) in keys { let id = doc.bones[i].id; set_key(doc, id, ch, f, v, Interp::Linear); }
    extend(doc, end);
    if chair && kind == "sit_chair" {
        let seat = hy + s.2 * tall + tall * 0.09;
        let ground = sole.max(feet.iter().map(|f| f.2 .1).fold(hy, f32::max));
        let cx = hx - dir * s.2 * tall * 0.25;
        add_chair(doc, &bones, cx, seat, ground, tall * 0.34, dir);
    }
    Ok(made)
}

fn shape(doc: &mut Document, pts: &[(f32, f32)], fill: Option<u32>, color: u32, width: f32, closed: bool) -> Stroke {
    Stroke { id: doc.alloc(), color, width, brush: Brush::Pen, opacity: 1.0, points: pts.iter().map(|p| Pt { x: p.0, y: p.1, p: 1.0 }).collect(), fill, closed, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }
}
fn rect(a: f32, b: f32, c: f32, d: f32) -> [(f32, f32); 4] { [(a, b), (c, b), (c, d), (a, d)] }

fn add_chair(doc: &mut Document, bones: &BTreeSet<Id>, cx: f32, seat: f32, ground: f32, half: f32, dir: f32) {
    let t = (half * 0.18).max(3.0);
    let (wood, ink, lw) = (0xFFB9773F_u32, 0xFF3A2314_u32, (t * 0.22).max(1.0));
    let back = cx - dir * half;
    let parts = [rect(back - t * 0.5, seat - half * 2.1, back + t * 0.5, ground), rect(cx + dir * half * 0.8 - t * 0.4, seat, cx + dir * half * 0.8 + t * 0.4, ground), rect(cx - half - t, seat, cx + half + t, seat + t)];
    let strokes: Vec<Stroke> = parts.iter().map(|p| shape(doc, p, Some(wood), ink, lw, true)).collect();
    let id = doc.alloc();
    let mut l = Layer::new_draw(id, "كرسي");
    l.cells[0].strokes = strokes;
    // ورا الشخصية مباشرة، وگدام الخلفية
    let at = doc.layers.iter().position(|l| crate::intel::layer_influence(l).0.iter().any(|b| bones.contains(b))).unwrap_or(doc.layers.len());
    doc.layers.insert(at, l);
}

// ---------------------------------------------------------------- الإيد ما تدخل بالجسم
fn inside(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let mut r = false;
    let mut j = poly.len().wrapping_sub(1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 { r = !r; }
        j = i;
    }
    r
}
/// أقرب نقطة على الحافة (والمسافة).
fn edge(p: (f32, f32), poly: &[(f32, f32)]) -> ((f32, f32), f32) {
    let mut best = (p, f32::MAX);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        let q = (a.0 + dx * t, a.1 + dy * t);
        let d = (p.0 - q.0).hypot(p.1 - q.1);
        if d < best.1 { best = (q, d); }
    }
    best
}

#[derive(Debug, Default, Serialize)]
pub struct Collided { pub frames: usize, pub fixed: usize }

/// يمر على الإطارات: إذا طرف الإيد دخل بالجذع أو الراس أو بشي من `things` يطلع لحافته (بحل الذراع).
pub fn collide(doc: &mut Document, who: Option<&str>, from: f32, to: f32, things: &[Id]) -> Result<Collided, String> {
    let bones = mine(doc, who)?;
    let group = group_of(doc);
    let p = crate::cast::with(doc, who, |d| crate::perform::Puppet::build(d, from, true))?;
    let arms: Vec<(usize, usize, (f32, f32))> = p.arms.iter().flatten().filter_map(|a| Some((doc.bone_index(a.upper)?, doc.bone_index(a.fore?)?, (a.tip, 0.0)))).collect();
    if arms.is_empty() { return Err("ما لگيت ذراعين بعظمتين".into()); }
    let body: Vec<usize> = doc.layers.iter().enumerate().filter(|(_, l)| {
        if things.contains(&l.id) { return true; }
        // حصة كل عضو من أوزان الطبقة: الجذع والراس بس (الذراع والرجل ما تنحسب جسم)
        let (mut limb, mut trunk) = (0.0f32, 0.0f32);
        let mut add = |b: Id, w: f32| if bones.contains(&b) { if matches!(group.get(&b), Some(1..=4) | Some(7)) { limb += w } else { trunk += w } };
        for p in l.cells.first().map(|c| c.strokes.as_slice()).unwrap_or(&[]) {
            match &p.skin { Some(k) => for x in k { add(x.b0, x.w0); add(x.b1, x.w1); add(x.b2, x.w2); add(x.b3, x.w3); }, None => if let Some(b) = l.bone { add(b, p.points.len() as f32) } }
        }
        // طبقة الذراع أغلب وزنها للذراع؛ الجذع حتى لو أطرافه مربوطة بالذراعين يبقى ثلثه على الأقل للعمود
        trunk > 0.0 && trunk >= limb * 0.5
    }).map(|x| x.0).collect();
    if body.is_empty() { return Err("ما لگيت طبقات للجذع أو الراس حتى أمنع الدخول بيها".into()); }
    let (from, to) = (from.max(0.0).round() as u32, (to.round() as u32).min(doc.frames.saturating_sub(1)));
    // الطبقة الي الإيد فوگها أصلاً بوضع الرسم (مستريحة على الورك مثلاً) ما نطلعها منها
    let resting: Vec<Vec<usize>> = {
        let mut still = doc.clone(); still.tracks.clear(); still.live = None;
        let ctx = crate::render::frame_ctx(&still, 0.0);
        let w = rig::world(&still, &rig::rest_locals(&still));
        arms.iter().map(|a| {
            let h = w[a.1].apply(a.2 .0, a.2 .1); let m = (still.bones[a.1].length * 0.12).max(2.0);
            body.iter().copied().filter(|&li| crate::render::layer_shapes(&still, &ctx, li, 0, None).iter().any(|s| s.len() > 2 && inside(h, s) && edge(h, s).1 > m)).collect()
        }).collect()
    };
    let mut out = Collided::default();
    let mut writes: Vec<(u32, usize, f32)> = vec![];
    for f in from..=to {
        out.frames += 1;
        let ctx = crate::render::frame_ctx(doc, f as f32);
        let polys: Vec<(usize, Vec<(f32, f32)>)> = body.iter().filter(|&&li| doc.layers[li].visible).flat_map(|&li| crate::render::layer_shapes(doc, &ctx, li, f, None).into_iter().filter(|s| s.len() > 2).map(move |s| (li, s))).collect();
        let mut l = evaluate_keys(doc, f as f32).locals;
        for (ai, &(u, fo, tip)) in arms.iter().enumerate() {
            let w = rig::world(doc, &l);
            let hand = w[fo].apply(tip.0, tip.1);
            let margin = (doc.bones[fo].length * 0.12).max(2.0);
            let Some((_, poly)) = polys.iter().find(|(li, s)| !resting[ai].contains(li) && inside(hand, s) && edge(hand, s).1 > margin) else { continue };
            let (q, d) = edge(hand, poly);
            let goal = (q.0 + (q.0 - hand.0) / d.max(1e-3) * margin, q.1 + (q.1 - hand.1) / d.max(1e-3) * margin);
            let elbow = (w[fo].tx - w[u].tx) * (hand.1 - w[u].ty) - (w[fo].ty - w[u].ty) * (hand.0 - w[u].tx);
            two_bone(doc, &mut l, u, fo, tip, goal, if elbow >= 0.0 { 1.0 } else { -1.0 });
            writes.push((f, u, l[u].rot)); writes.push((f, fo, l[fo].rot));
            out.fixed += 1;
        }
    }
    // نثبّت الإطارات المجاورة حتى التصليح ما ينتشر على الحركة كلها
    let changed: BTreeSet<(usize, u32)> = writes.iter().map(|w| (w.1, w.0)).collect();
    let mut keep = vec![];
    for &(b, f) in &changed { for n in [f.wrapping_sub(1), f + 1] { if n <= to.saturating_add(1) && n < doc.frames && !changed.contains(&(b, n)) { keep.push((n, b, evaluate_keys(doc, n as f32).locals[b].rot)); } } }
    for (f, b, v) in keep.into_iter().chain(writes) { let id = doc.bones[b].id; set_key(doc, id, Channel::Rot, f as f32, v, Interp::Linear); }
    Ok(out)
}

// ---------------------------------------------------------------- دمج حركتين
/// عند الإطار `at` (بداية الحركة الثانية): يذوّب الأولى بالثانية على `n` إطار من كل جهة.
pub fn blend(doc: &mut Document, who: Option<&str>, at: f32, n: f32) -> Result<usize, String> {
    let bones = mine(doc, who)?;
    let (at, n) = (at.round(), n.round().clamp(2.0, 120.0));
    let (a, b) = ((at - n).max(0.0), (at + n).min(doc.frames as f32 - 1.0));
    if b - a < 2.0 { return Err("المدة قصيرة".into()); }
    let mut made = 0;
    for t in &mut doc.tracks {
        let Target::Bone(id) = t.target else { continue };
        if !bones.contains(&id) || t.keys.len() < 2 || !matches!(t.channel, Channel::X | Channel::Y | Channel::Rot) { continue; }
        let get = |f: f32| crate::anim::sample(&t.keys, f, t.channel == Channel::Rot).unwrap_or(0.0);
        let new: Vec<Key> = (0..=(b - a) as usize).map(|i| {
            let f = a + i as f32;
            let u = smooth((f - a) / (b - a));
            let (x, y) = (get(f.min(at - 1.0).max(a)), get(f.max(at)));
            let v = if t.channel == Channel::Rot { x + wrap_angle(y - x) * u } else { x + (y - x) * u };
            Key { frame: f, value: v, interp: Interp::Linear }
        }).collect();
        if new.windows(2).all(|w| (w[0].value - w[1].value).abs() < 1e-5) { continue; }
        t.keys.retain(|k| k.frame < a - 0.01 || k.frame > b + 0.01);
        made += new.len();
        t.keys.extend(new);
        t.keys.sort_by(|x, y| x.frame.total_cmp(&y.frame));
    }
    if made == 0 { return Err("ماكو حركة حوالين هالإطار حتى تندمج".into()); }
    Ok(made)
}

// ---------------------------------------------------------------- أفواه وعيون جاهزة
#[derive(Debug, Default, Serialize)]
pub struct FaceKit { pub mouths: usize, pub eyes: bool }

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<(f32, f32)> { (0..24).map(|i| { let a = i as f32 * PI / 12.0; (cx + rx * a.cos(), cy + ry * a.sin()) }).collect() }

/// يضيف طقم أفواه (٩ أشكال) وعيون ترمش لأي شخصية بيها عظمة راس، مربوط ويشتغل ويا مزامنة الشفاه.
pub fn face_set(doc: &mut Document, who: Option<&str>, frame: f32, mouth: bool, eyes: bool, at: Option<(f32, f32, f32)>) -> Result<FaceKit, String> {
    let (head, mut r) = crate::cast::with(doc, who, |d| {
        let h = crate::presets::head_chest(d).0.map(|i| d.bones[i].id);
        let fx = crate::facing::build(d, frame);
        let r = match fx { Some(crate::fx::Fx::Facing { head: Some(s), .. }) => Some((s.x, s.y, s.rx, s.ry)), _ => None };
        (h, r)
    })?;
    let head = head.ok_or("الشخصية ما بيها عظمة راس")?;
    // شخصيات الصور: ماكو خطوط نقيس منها، فنقيس صندوق رسمة الراس نفسها
    // الشعر والقبعة والأذان فوگ: الوجه أوطأ وأصغر من الصندوق
    if r.is_none() { r = art_box(doc, head).map(|b| { let (w, h) = (b[2] - b[0], b[3] - b[1]); ((b[0] + b[2]) * 0.5, b[1] + h * 0.6, w * 0.4, h * 0.38) }); }
    // بدون رسمة وجه واضحة: من طول العظمة
    let (cx, cy, rx, ry) = r.unwrap_or_else(|| {
        let i = doc.bone_index(head).unwrap();
        let w = rig::world(doc, &rig::rest_locals(doc));
        let e = w[i].apply(doc.bones[i].length, 0.0);
        let h = doc.bones[i].length.max(20.0);
        ((w[i].tx + e.0) * 0.5, (w[i].ty + e.1) * 0.5, h * 0.45, h * 0.55)
    });
    let (ink, red, dark, white) = (0xFF2A1612_u32, 0xFFD8545A_u32, 0xFF5A1A1C_u32, 0xFFFFFFFF_u32);
    let lw = (rx * 0.035).max(1.2);
    let (mx, my, w) = at.unwrap_or((cx, cy + ry * 0.48, rx * 0.34));
    let mut out = FaceKit::default();
    let mut add = |doc: &mut Document, name: String, strokes: Vec<Stroke>| {
        let id = doc.alloc();
        let mut l = Layer::new_draw(id, &name);
        l.bone = Some(head); l.group = Some("وجه جاهز".into()); l.cells[0].strokes = strokes;
        doc.layers.push(l); id
    };
    if mouth {
        let h = w * 0.62;
        let mut options = vec![];
        let line = |doc: &mut Document, pts: Vec<(f32, f32)>| shape(doc, &pts, None, ink, lw * 1.3, false);
        for (key, label) in [("rest", "ساكت"), ("a", "آ"), ("e", "إي"), ("o", "أو"), ("u", "وو"), ("mbp", "م ب"), ("fv", "ف"), ("l", "ل"), ("etc", "باقي")] {
            let open = |doc: &mut Document, rx: f32, ry: f32, tongue: bool| { let mut v = vec![shape(doc, &ellipse(mx, my, rx, ry), Some(dark), ink, lw, true)]; if tongue { v.push(shape(doc, &ellipse(mx, my + ry * 0.5, rx * 0.55, ry * 0.38), Some(red), red, 0.0, true)); } v };
            let strokes = match key {
                "rest" => vec![line(doc, (0..9).map(|i| { let t = i as f32 / 8.0 * 2.0 - 1.0; (mx + t * w * 0.8, my - h * 0.14 * t * t + h * 0.06) }).collect())],
                "a" => open(doc, w * 0.72, h * 0.95, true),
                "e" => { let mut v = open(doc, w * 0.95, h * 0.45, false); v.push(shape(doc, &rect(mx - w * 0.7, my - h * 0.36, mx + w * 0.7, my - h * 0.1), Some(white), ink, lw * 0.5, true)); v }
                "o" => open(doc, w * 0.5, h * 0.7, true),
                "u" => open(doc, w * 0.3, h * 0.36, false),
                "mbp" => vec![line(doc, vec![(mx - w * 0.7, my), (mx - w * 0.2, my - h * 0.05), (mx + w * 0.2, my - h * 0.05), (mx + w * 0.7, my)])],
                "fv" => { let mut v = vec![shape(doc, &rect(mx - w * 0.55, my - h * 0.16, mx + w * 0.55, my + h * 0.14), Some(white), ink, lw, true)]; v.push(line(doc, vec![(mx - w * 0.75, my + h * 0.16), (mx, my + h * 0.3), (mx + w * 0.75, my + h * 0.16)])); v }
                "l" => { let mut v = open(doc, w * 0.66, h * 0.55, false); v.push(shape(doc, &ellipse(mx, my - h * 0.2, w * 0.28, h * 0.22), Some(red), red, 0.0, true)); v }
                _ => { let mut v = open(doc, w * 0.62, h * 0.3, false); v.push(shape(doc, &rect(mx - w * 0.45, my - h * 0.22, mx + w * 0.45, my - h * 0.04), Some(white), white, 0.0, true)); v }
            };
            let id = add(doc, format!("فم جاهز {label}"), strokes);
            options.push(SwitchOption { name: format!("{key} {label}"), layers: vec![id] });
        }
        out.mouths = options.len();
        let sid = doc.alloc();
        doc.switches.push(SwitchSet { id: sid, name: "فم جاهز".into(), options, keys: vec![], default: 0 });
    }
    if eyes {
        let (ex, ey, er) = (rx * 0.36, cy - ry * 0.08, rx * 0.14);
        let (mut open, mut shut) = (vec![], vec![]);
        for s in [-1.0f32, 1.0] {
            let x = cx + s * ex;
            open.push(shape(doc, &ellipse(x, ey, er, er * 1.15), Some(white), ink, lw, true));
            open.push(shape(doc, &ellipse(x, ey + er * 0.1, er * 0.52, er * 0.62), Some(ink), ink, 0.0, true));
            open.push(shape(doc, &ellipse(x - er * 0.16, ey - er * 0.16, er * 0.16, er * 0.16), Some(white), white, 0.0, true));
            shut.push(shape(doc, &[(x - er, ey), (x - er * 0.4, ey + er * 0.35), (x + er * 0.4, ey + er * 0.35), (x + er, ey)], None, ink, lw * 1.6, false));
        }
        let a = add(doc, "عين جاهزة مفتوحة".into(), open);
        let b = add(doc, "عين جاهزة مغمضة".into(), shut);
        let sid = doc.alloc();
        doc.switches.push(SwitchSet { id: sid, name: "رمش العين".into(), options: vec![SwitchOption { name: "open مفتوحة".into(), layers: vec![a] }, SwitchOption { name: "blink مغمضة".into(), layers: vec![b] }], keys: vec![], default: 0 });
        out.eyes = true;
    }
    Ok(out)
}

/// أوطأ نقطة برسمة الشخصية بوضع الرسم.
fn drawing_bottom(doc: &Document, bones: &BTreeSet<Id>) -> Option<f32> {
    let mut still = doc.clone(); still.tracks.clear(); still.live = None;
    let ctx = crate::render::frame_ctx(&still, 0.0);
    let mut low: Option<f32> = None;
    for (li, l) in still.layers.iter().enumerate() {
        let inf = crate::intel::layer_influence(l).0;
        let on = l.bone.map_or(!inf.is_empty() && inf.iter().all(|b| bones.contains(b)), |b| bones.contains(&b));
        if !l.visible || !on { continue; }
        for q in crate::render::layer_shapes(&still, &ctx, li, 0, None) { for p in q { low = Some(low.map_or(p.1, |v: f32| v.max(p.1))); } }
    }
    low
}

/// صندوق رسمة العظمة وأولادها بوضع الرسم (خطوط أو صور).
fn art_box(doc: &Document, head: Id) -> Option<[f32; 4]> {
    let mut set = BTreeSet::from([head]);
    loop { let n = set.len(); for b in &doc.bones { if b.parent.is_some_and(|p| set.contains(&p)) { set.insert(b.id); } } if set.len() == n { break; } }
    let mut still = doc.clone(); still.tracks.clear(); still.live = None;
    let ctx = crate::render::frame_ctx(&still, 0.0);
    let mut out: Option<[f32; 4]> = None;
    for (li, l) in still.layers.iter().enumerate() {
        let inf = crate::intel::layer_influence(l).0;
        let on = l.bone.is_some_and(|b| set.contains(&b)) || (l.bone.is_none() && !inf.is_empty() && inf.iter().all(|b| set.contains(b)));
        if !l.visible || !on { continue; }
        for q in crate::render::layer_shapes(&still, &ctx, li, 0, None) { for p in q { out = Some(out.map_or([p.0, p.1, p.0, p.1], |b| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])); } }
    }
    out.filter(|b| b[2] - b[0] > 4.0 && b[3] - b[1] > 4.0)
}

/// مكان محلي لعظمة (للاختبار).
pub fn local(doc: &Document, bone: Id, frame: f32) -> Option<Local> { let i = doc.bone_index(bone)?; Some(evaluate_keys(doc, frame).locals[i]) }
