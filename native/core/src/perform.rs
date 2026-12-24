//! الأداء الحي: وجهك وجسمك (من الكاميرا) أو صوتك (من المايك) يحرك الشخصية مباشرة، وبعدها ينكتب مفاتيح عادية تتعدل.
//! ما نحتاج شخصية مجهزة خصيصاً: نستعمل أقراص موهو وطبقات التبديل والعظام الي بيها أصلاً، ونقيس الرسمة حتى نعرف شنو يسوي كل قرص.
//! المعاينة تنحط على المشروع كطبقة مؤقتة (`Document::live`) ما تنحفظ وما تدخل بالتراجع.
use crate::face::{self, Brow, Shape, Way};
use crate::gaze::Eye;
use crate::geom::wrap_angle;
use crate::model::*;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};

/// أداء هاللحظة: قيم تغلب مفاتيح الخط الزمني.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub bones: Vec<(Id, Channel, f32)>,
    pub switches: Vec<(Id, u32)>,
    pub look: Option<(Vec<Eye>, f32, f32)>,
}

/// قراءة خام وحدة: من نموذج الوجه (أسماء ARKit)، مصفوفة الراس، نقاط الجسم، أو الصوت.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Raw {
    /// بالثواني
    pub t: f32,
    #[serde(default)] pub shapes: HashMap<String, f32>,
    #[serde(default)] pub head: Option<Vec<f32>>,
    /// 33 نقطة [x, y, ظهور] بنسبة الصورة (0..1) والصورة مو معكوسة
    #[serde(default)] pub pose: Option<Vec<[f32; 3]>>,
    /// عرض الصورة على ارتفاعها
    #[serde(default)] pub aspect: Option<f32>,
    /// علو الصوت 0..1، وحدّته 0..1 (س/ش/إي أعلى)
    #[serde(default)] pub voice: Option<[f32; 2]>,
}

/// الأداء بعد الفهم. كله كأنه مراية: يسارك = يسار الشاشة. الزوايا بالراديان والموجب ويا عقرب الساعة.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct Act {
    pub blink_l: f32, pub blink_r: f32,
    pub open: f32, pub wide: f32, pub smile: f32,
    pub raise: f32, pub tilt: f32,
    pub look_x: f32, pub look_y: f32,
    /// لف الراس لليمين، ورفعه لفوگ، وميلانه
    pub yaw: f32, pub pitch: f32, pub roll: f32,
    pub lean: f32,
}
const N: usize = 13;
impl Act {
    fn arr(&self) -> [f32; N] { [self.blink_l, self.blink_r, self.open, self.wide, self.smile, self.raise, self.tilt, self.look_x, self.look_y, self.yaw, self.pitch, self.roll, self.lean] }
    fn from(a: [f32; N]) -> Act { Act { blink_l: a[0], blink_r: a[1], open: a[2], wide: a[3], smile: a[4], raise: a[5], tilt: a[6], look_x: a[7], look_y: a[8], yaw: a[9], pitch: a[10], roll: a[11], lean: a[12] } }
}

/// قراءة الوجه بدون معايرة.
fn understand(r: &Raw) -> Act {
    let g = |k: &str| r.shapes.get(k).copied().filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, 1.0);
    let two = |k: &str| (g(&format!("{k}Left")) + g(&format!("{k}Right"))) * 0.5;
    let mut a = Act::default();
    if !r.shapes.is_empty() {
        a.blink_l = g("eyeBlinkLeft"); a.blink_r = g("eyeBlinkRight");
        a.open = (g("jawOpen") * 1.25 - g("mouthClose") * 0.8).max(two("mouthLowerDown") * 0.35);
        a.smile = two("mouthSmile") - two("mouthFrown") * 1.4 - g("mouthShrugLower") * 0.25;
        a.wide = 0.5 + 0.4 * two("mouthSmile") + 0.5 * two("mouthStretch") - 0.75 * g("mouthPucker").max(g("mouthFunnel"));
        let (inner, outer, down) = (g("browInnerUp"), two("browOuterUp"), two("browDown"));
        a.raise = (inner * 0.6 + outer * 0.8) - down * 0.8;
        a.tilt = down * 1.1 - (inner - outer).max(0.0) * 1.1;
        // عيني اليسار تباوع لبرا = يسار المراية
        a.look_x = (g("eyeLookOutRight") + g("eyeLookInLeft") - g("eyeLookOutLeft") - g("eyeLookInRight")) * 0.5;
        a.look_y = two("eyeLookDown") - two("eyeLookUp");
    }
    if let Some(m) = r.head.as_ref().filter(|m| m.len() == 16 && m.iter().all(|v| v.is_finite())) {
        // المكتبة ترجعها أعمدة؛ إذا الإزاحة بآخر عمود فهي صفوف ونقلبها
        let row = m[3].abs() + m[7].abs() + m[11].abs() > m[12].abs() + m[13].abs() + m[14].abs();
        let at = |i: usize, j: usize| if row { m[i * 4 + j] } else { m[j * 4 + i] };
        a.roll = at(1, 0).atan2(at(0, 0));
        a.yaw = -at(0, 2).atan2(at(2, 2));
        a.pitch = at(1, 2).atan2(at(2, 2));
        a.lean = -(at(0, 3) / at(2, 3).abs().max(1.0)).atan();
    }
    if let Some([v, bright]) = r.voice {
        let v = v.clamp(0.0, 1.0);
        a.open = a.open.max(v);
        if r.shapes.is_empty() { a.wide = 0.2 + 0.8 * bright.clamp(0.0, 1.0); }
    }
    a
}

/// وجه الراحة لصاحب الكاميرا: ينطرح حتى الي حواجبه نازلة أو عيونه ضيگة ما يطلع معصّب طول الوقت.
fn calibrated(a: Act, zero: &Act, faced: bool) -> Act {
    let up = |v: f32, z: f32, full: f32| ((v - z) / (full - z).max(0.15)).clamp(0.0, 1.0);
    let mut o = a;
    if faced {
        o.blink_l = up(a.blink_l, zero.blink_l + 0.08, 0.62); o.blink_r = up(a.blink_r, zero.blink_r + 0.08, 0.62);
        // نموذج الوجه يخلط الغمزة بالعين الثانية: الفرق الكبير غمزة فعلاً
        if (o.blink_l - o.blink_r).abs() > 0.45 { if o.blink_l > o.blink_r { o.blink_r *= 0.4 } else { o.blink_l *= 0.4 } }
        o.open = ((a.open - zero.open - 0.03) / 0.62).clamp(0.0, 1.0);
        o.wide = (0.5 + (a.wide - zero.wide) * 1.3).clamp(0.0, 1.0);
        o.smile = ((a.smile - zero.smile) * 1.4).clamp(-1.0, 1.0);
        o.raise = ((a.raise - zero.raise) * 1.5).clamp(-1.0, 1.0);
        o.tilt = ((a.tilt - zero.tilt) * 1.5).clamp(-1.0, 1.0);
        o.look_x = ((a.look_x - zero.look_x) * 1.7).clamp(-1.0, 1.0);
        o.look_y = ((a.look_y - zero.look_y) * 1.7).clamp(-1.0, 1.0);
        o.yaw = wrap_angle(a.yaw - zero.yaw); o.pitch = wrap_angle(a.pitch - zero.pitch); o.roll = wrap_angle(a.roll - zero.roll); o.lean = a.lean - zero.lean;
    }
    o
}

/// مرشح يشيل الرجفة وهو ساكن وما يأخر الحركة السريعة (One Euro).
#[derive(Clone, Copy, Debug, Default)]
struct Calm { v: f32, dv: f32, on: bool }
impl Calm {
    fn step(&mut self, x: f32, dt: f32, slow: f32, fast: f32) -> f32 {
        if !self.on { *self = Calm { v: x, dv: 0.0, on: true }; return x; }
        let k = |hz: f32| { let r = std::f32::consts::TAU * hz * dt; r / (r + 1.0) };
        let d = (x - self.v) / dt.max(1e-3);
        self.dv += (d - self.dv) * k(1.0);
        self.v += (x - self.v) * k(slow + fast * self.dv.abs());
        self.v
    }
}

/// قرص يلف الراس باتجاه: من زاوية الراحة لزاوية نهاية اللفة.
#[derive(Clone, Copy, Debug)]
struct Turn { bone: Id, rest: f32, end: f32 }

#[derive(Clone, Copy, Debug)]
struct Arm { upper: Id, fore: Option<Id>, tip: f32 }

/// كل شي ينفتل بالشخصية، ينقره مرة وحدة قبل التصوير.
#[derive(Clone, Debug, Default)]
pub struct Puppet {
    /// (مفتوح، مسكّر، يقبل نص تسكيرة؟، الجهة: -1 يسار الشاشة، 1 يمينها، 0 الثنتين)
    blink: Vec<(Way, Way, bool, f32)>,
    mouths: Vec<Vec<(Way, Shape)>>,
    brows: Vec<Vec<(Way, Brow)>>,
    brow_bones: Vec<(Id, f32)>,
    eyes: Vec<Eye>,
    turn: [Option<Turn>; 4],
    head: Option<Id>, chest: Option<Id>, dir: f32,
    arms: [Option<Arm>; 2],
}

impl Puppet {
    /// `d` نسخة بيها الشخصية المختارة بس.
    pub fn build(d: &Document, frame: f32, body: bool) -> Puppet {
        let f = face::read(d, frame);
        let mut blink: Vec<(Way, Way, bool, f32)> = f.blink.iter().map(|(o, c, h)| (*o, *c, *h, face::blink_side(d, frame, *o, *c))).collect();
        // قرص للعينين سوية وقرص لكل عين: نخلي المفصولين ونترك المشترك مفتوح
        if blink.iter().any(|b| b.3 < 0.0) && blink.iter().any(|b| b.3 > 0.0) { blink.retain(|b| b.3 != 0.0); } else { for b in &mut blink { b.3 = 0.0; } }
        let (head, chest, dir) = crate::presets::head_chest(d);
        let id = |i: Option<usize>| i.map(|i| d.bones[i].id);
        let rest = crate::presets::base_world(d);
        let mut arms = [None, None];
        if body {
            let roles = crate::presets::bone_roles(d);
            let of = |r: &str| roles.iter().position(|x| x.1 == r);
            let mut both: Vec<(f32, Arm)> = vec![];
            for (a, b) in [("arm_l", "forearm_l"), ("arm_r", "forearm_r")] {
                let Some(u) = of(a) else { continue };
                let fore = of(b).filter(|&k| { let mut c = d.bones[k].parent; while let Some(p) = c { if p == d.bones[u].id { return true; } c = d.bone(p).and_then(|x| x.parent); } false });
                both.push((rest[u].tx, Arm { upper: d.bones[u].id, fore: fore.map(|k| d.bones[k].id), tip: fore.map_or(0.0, |k| d.bones[k].length) }));
            }
            both.sort_by(|a, b| a.0.total_cmp(&b.0));
            // إيد وحدة ظاهرة (شخصية جانبية): تتبع الإيد الي بجهتها
            match both.len() { 2 => { arms = [Some(both[0].1), Some(both[1].1)]; } 1 => { arms[if dir > 0.0 { 1 } else { 0 }] = Some(both[0].1); } _ => {} }
        }
        Puppet {
            blink, mouths: f.mouths, brows: f.brows, brow_bones: f.brow_bones.iter().map(|(i, s)| (d.bones[*i].id, *s)).collect(),
            eyes: crate::gaze::find(d, frame, None), turn: turns(d, frame),
            head: id(head), chest: id(chest), dir, arms,
        }
    }

    /// شنو راح يتحرك (للواجهة).
    pub fn parts(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if !self.blink.is_empty() { v.push("eyes"); }
        if !self.eyes.is_empty() { v.push("gaze"); }
        if !self.mouths.is_empty() { v.push("mouth"); }
        if !self.brows.is_empty() || !self.brow_bones.is_empty() { v.push("brows"); }
        if self.head.is_some() { v.push("head"); }
        if self.turn[0].is_some() || self.turn[1].is_some() { v.push("turn"); }
        if self.arms.iter().any(|a| a.is_some()) { v.push("arms"); }
        v
    }
    /// يخلي بس الأجزاء المختارة (نفس أسماء `parts`، ولف الراس ويا head).
    fn keep(&mut self, only: &[String]) {
        let has = |k: &str| only.iter().any(|o| o == k);
        if !has("eyes") { self.blink.clear(); }
        if !has("gaze") { self.eyes.clear(); }
        if !has("mouth") { self.mouths.clear(); }
        if !has("brows") { self.brows.clear(); self.brow_bones.clear(); }
        if !has("head") { self.head = None; self.chest = None; self.turn = [None; 4]; }
        if !has("arms") { self.arms = [None; 2]; }
    }
}

/// أقراص لف الراس: نجرب كل قرص اسمه راس/وجه ونشوف وين تروح الرسمة: يمين، يسار، فوگ، جوه.
fn turns(d: &Document, frame: f32) -> [Option<Turn>; 4] {
    let mut best: [(f32, Option<Turn>); 4] = [(0.0, None); 4];
    for sb in &d.smart_bones {
        let n = sb.name.to_lowercase();
        if !["head", "face", "راس", "رأس", "وجه"].iter().any(|k| n.contains(k)) || ["blink", "brow", "mouth", "hair", "smile", "switch", "eye"].iter().any(|k| n.contains(k)) || sb.curve.len() < 2 { continue; }
        let Some(rest) = crate::smart::angle_of(&sb.curve, 0.0) else { continue };
        let Some((dx, dy, size, end)) = face::dial_shift(d, frame, sb) else { continue };
        for (k, v) in [(0, dx), (1, -dx), (2, -dy), (3, dy)] {
            let side = if k < 2 { dx.abs() >= dy.abs() } else { dy.abs() > dx.abs() };
            if side && v > 0.02 * size && v > best[k].0 { best[k] = (v, Some(Turn { bone: sb.bone, rest, end })); }
        }
    }
    best.map(|b| b.1)
}

/// ذاكرة بين قراءة وقراءة: المرشحات، واختيار الفم والحاجب الحالي (حتى ما يرفرف بين شكلين متقاربين).
#[derive(Clone, Debug, Default)]
pub struct Memory { calm: [Calm; N], arm: [Calm; 4], last: Option<f32>, mouth: Vec<usize>, brow: Vec<usize>, arm_seen: [f32; 2] }

pub struct Performer { pub puppet: Puppet, pub mem: Memory, pub zero: Option<Act>, pub act: Act }

impl Performer {
    pub fn new(puppet: Puppet) -> Performer { Performer { puppet, mem: Memory::default(), zero: None, act: Act::default() } }

    /// هالقراءة هي وجه الراحة.
    pub fn neutral(&mut self, r: &Raw) { if !r.shapes.is_empty() { self.zero = Some(understand(r)); } }

    /// ذراعين من نقاط الجسم: زاوية العضد والساعد على الشاشة (معكوسة مثل المراية). None = مو مبيّنة.
    fn arm_angles(r: &Raw, side: usize) -> Option<(f32, Option<f32>)> {
        let p = r.pose.as_ref().filter(|p| p.len() >= 25)?;
        let asp = r.aspect.unwrap_or(1.0).max(0.1);
        // يسار الشاشة = يساري (نقاط 11، 13، 15)
        let k = if side == 0 { [11, 13, 15] } else { [12, 14, 16] };
        let at = |i: usize| (-(p[i][0]) * asp, p[i][1]);
        let span = { let (a, b) = (at(11), at(12)); (a.0 - b.0).hypot(a.1 - b.1).max(0.02) };
        let seen = |i: usize| p[i][2] > 0.5;
        if !seen(k[0]) || !seen(k[1]) { return None; }
        let (s, e, w) = (at(k[0]), at(k[1]), at(k[2]));
        let (u, f) = ((e.0 - s.0, e.1 - s.1), (w.0 - e.0, w.1 - e.1));
        // الذراع باتجاه الكاميرا تبين قصيرة وزاويتها عشوائية
        if u.0.hypot(u.1) < 0.28 * span { return None; }
        Some((u.1.atan2(u.0), (seen(k[2]) && f.0.hypot(f.1) > 0.25 * span).then(|| f.1.atan2(f.0))))
    }

    /// قراءة خام ← وضعية الشخصية هاللحظة. `doc` المشروع كامل، `frame` الإطار الي يلحقه الأداء.
    pub fn step(&mut self, doc: &Document, frame: f32, r: &Raw) -> Live {
        let raw = understand(r);
        let faced = !r.shapes.is_empty();
        let dt = self.mem.last.map_or(1.0 / 30.0, |l| (r.t - l).clamp(1.0 / 240.0, 0.5));
        self.mem.last = Some(r.t);
        let a = calibrated(raw, &self.zero.unwrap_or_default(), faced);
        // الرمش والفم سريعات، الراس والحواجب أنعم
        const HZ: [(f32, f32); N] = [(9.0, 2.0), (9.0, 2.0), (8.0, 1.5), (4.0, 1.0), (3.0, 1.0), (2.5, 1.0), (2.5, 1.0), (3.5, 2.0), (3.5, 2.0), (1.6, 1.8), (1.6, 1.8), (1.6, 1.8), (1.2, 1.5)];
        let v = a.arr(); let mut o = [0.0; N];
        for i in 0..N { o[i] = self.mem.calm[i].step(v[i], dt, HZ[i].0, HZ[i].1); }
        let a = Act::from(o);
        self.act = a;
        let p = &self.puppet;
        let mut out = Live::default();
        let put = |w: Way, out: &mut Live| match w { Way::Dial { bone, angle } => { out.bones.retain(|b| !(b.0 == bone && b.1 == Channel::Rot)); out.bones.push((bone, Channel::Rot, angle)); } Way::Switch { id, option } => { out.switches.retain(|s| s.0 != id); out.switches.push((id, option)); } };
        if faced {
            for (o, c, half, side) in &p.blink {
                let v = if *side < 0.0 { a.blink_l } else if *side > 0.0 { a.blink_r } else { (a.blink_l + a.blink_r) * 0.5 };
                let v = if *half { v } else if v > 0.55 { 1.0 } else { 0.0 };
                put(face::between(*o, *c, v), &mut out);
            }
            self.mem.brow.resize(p.brows.len(), 0);
            for (k, list) in p.brows.iter().enumerate() {
                let r = list.iter().map(|x| x.1.raise.abs()).fold(0.06, f32::max);
                let t = list.iter().map(|x| x.1.tilt.abs()).fold(0.22, f32::max);
                let cost = |b: &Brow| (b.raise / r - a.raise).powi(2) * 0.8 + (b.tilt / t - a.tilt).powi(2);
                let best = pick(list.len(), self.mem.brow[k], 0.06, |i| cost(&list[i].1));
                self.mem.brow[k] = best;
                put(list[best].0, &mut out);
            }
            if !p.eyes.is_empty() { out.look = Some((p.eyes.clone(), a.look_x, a.look_y)); }
        }
        // الفم: أقرب شكل مرسوم لشكل فمك (انفتاح، عرض، ابتسامة)
        self.mem.mouth.resize(p.mouths.len(), usize::MAX);
        for (k, list) in p.mouths.iter().enumerate() {
            let c = list.iter().map(|x| x.1.curve.abs()).fold(0.12, f32::max);
            let quiet = face::calm(list);
            let still = a.open < 0.06 && a.smile.abs() < 0.3 && (a.wide - 0.5).abs() < 0.28;
            let smile = if faced { 0.55 } else { 0.0 };
            let cost = |i: usize| { let mut s = list[i].1; if s.wide < 0.4 { s.curve = s.curve.min(0.0); } if still { return if list[i].0 == quiet { -1.0 } else { 1.0 }; } 1.3 * (s.open - a.open).abs() + 0.45 * (s.wide - a.wide).abs() + smile * (s.curve / c - a.smile).abs() };
            let best = pick(list.len(), self.mem.mouth[k], 0.07, cost);
            self.mem.mouth[k] = best;
            put(list[best].0, &mut out);
        }
        if !faced && r.pose.is_none() { return out; }

        // الجسم والراس فوق الحركة الموجودة بهالإطار
        let base = crate::anim::evaluate_keys(doc, frame);
        let rest = crate::presets::base_world(doc);
        let mut turned = [false; 2]; // [يمين/يسار، فوگ/جوه]
        if faced {
            const FULL: f32 = 0.62; // ~35 درجة لف = نهاية القرص
            for (k, v) in [(0usize, a.yaw), (1, -a.yaw), (2, a.pitch * 1.3), (3, -a.pitch * 1.3)] {
                let Some(t) = p.turn[k] else { continue };
                turned[k / 2] = true;
                let u = (v / FULL).clamp(0.0, 1.0);
                if u > 0.0 || !out.bones.iter().any(|b| b.0 == t.bone) { put(Way::Dial { bone: t.bone, angle: t.rest + (t.end - t.rest) * u }, &mut out); }
            }
            let nod = if turned[1] { 0.0 } else { -p.dir * a.pitch * 0.45 };
            // شخصية بدون قرص لف: ميلان بسيط يعطي إحساس اللف بدل ما تجمد
            let sway = if p.turn[if a.yaw > 0.0 { 0 } else { 1 }].is_some() { 0.0 } else { a.yaw * 0.18 };
            let roll = (a.roll + nod + sway).clamp(-0.7, 0.7);
            for (id, v) in [(p.head, roll * 0.85), (p.chest, roll * 0.15 + (a.lean * 0.9).clamp(-0.3, 0.3))] {
                let Some(i) = id.and_then(|b| doc.bone_index(b)) else { continue };
                put(Way::Dial { bone: doc.bones[i].id, angle: base.locals[i].rot + v * crate::rig::turn_sign(doc, &rest, i) }, &mut out);
            }
            for (id, side) in &p.brow_bones {
                let Some(i) = doc.bone_index(*id) else { continue };
                let (dx, dy) = face::brow_move(doc, &rest, i, a.raise);
                let b = &doc.bones[i];
                out.bones.push((b.id, Channel::X, b.x + dx)); out.bones.push((b.id, Channel::Y, b.y + dy));
                put(Way::Dial { bone: b.id, angle: b.rot + side * 0.3 * a.tilt * crate::rig::turn_sign(doc, &rest, i) }, &mut out);
            }
        }
        if p.arms.iter().any(|x| x.is_some()) && r.pose.is_some() {
            let mut l = base.locals.clone();
            for (id, ch, v) in &out.bones { if let (Some(i), Channel::Rot) = (doc.bone_index(*id), ch) { l[i].rot = *v; } }
            for side in 0..2 {
                let Some(arm) = p.arms[side] else { continue };
                let Some(u) = doc.bone_index(arm.upper) else { continue };
                let got = Performer::arm_angles(r, side);
                // تختفي الإيد: ترجع لمكانها بنعومة بدل ما تطفر
                let seen = &mut self.mem.arm_seen[side];
                *seen = (*seen + if got.is_some() { dt * 5.0 } else { -dt * 2.5 }).clamp(0.0, 1.0);
                if *seen <= 0.0 { self.mem.arm[side * 2] = Calm::default(); self.mem.arm[side * 2 + 1] = Calm::default(); continue; }
                let k = *seen * *seen * (3.0 - 2.0 * *seen);
                let mut follow = |c: &mut Calm, x: Option<f32>| -> Option<f32> { match x { Some(x) => { let x = if c.on { c.v + wrap_angle(x - c.v) } else { x }; Some(c.step(x, dt, 2.2, 0.9)) } None => c.on.then_some(c.v) } };
                let (gu, gf) = match got { Some((a, b)) => (Some(a), b), None => (None, None) };
                let (au, af) = { let (x, y) = self.mem.arm.split_at_mut(side * 2 + 1); (follow(&mut x[side * 2], gu), follow(&mut y[0], gf)) };
                let fi = arm.fore.and_then(|f| doc.bone_index(f));
                if let Some(au) = au {
                    let w = crate::rig::world(doc, &l);
                    let o = (w[u].tx, w[u].ty);
                    let e = match fi { Some(f) => (w[f].tx, w[f].ty), None => w[u].apply(doc.bones[u].length.max(1.0), 0.0) };
                    let cur = (e.1 - o.1).atan2(e.0 - o.0);
                    l[u].rot += wrap_angle(au - cur) * k * crate::rig::turn_sign(doc, &w, u);
                    put(Way::Dial { bone: arm.upper, angle: l[u].rot }, &mut out);
                }
                if let (Some(f), Some(af)) = (fi, af) {
                    let w = crate::rig::world(doc, &l);
                    let e = w[f].apply(arm.tip.max(1.0), 0.0);
                    let cur = (e.1 - w[f].ty).atan2(e.0 - w[f].tx);
                    l[f].rot += wrap_angle(af - cur) * k * crate::rig::turn_sign(doc, &w, f);
                    put(Way::Dial { bone: doc.bones[f].id, angle: l[f].rot }, &mut out);
                }
            }
        }
        out
    }
}

/// أقل كلفة، والاختيار الحالي يبقى إلا إذا الثاني أحسن بوضوح.
fn pick(n: usize, now: usize, stick: f32, cost: impl Fn(usize) -> f32) -> usize {
    let best = (0..n).min_by(|&a, &b| cost(a).total_cmp(&cost(b))).unwrap_or(0);
    if now < n && now != best && cost(now) < cost(best) + stick { now } else { best }
}

#[derive(Clone, Debug, Deserialize)]
pub struct WriteArgs {
    pub samples: Vec<Raw>,
    #[serde(default)] pub from: f32,
    /// وجه الراحة (قراءة وحدة)؛ بدونه أول نص ثانية
    #[serde(default)] pub neutral: Option<Raw>,
    #[serde(default)] pub body: bool,
    /// أجزاء محددة بس (صوت = الفم وحده والباقي ما ينلمس)
    #[serde(default)] pub only: Option<Vec<String>>,
}
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Written { pub from: u32, pub to: u32, pub keys: usize, pub parts: Vec<&'static str> }

fn mix(a: &Raw, b: &Raw, u: f32, t: f32) -> Raw {
    // نفس الشي بين قراءتين حتى الكاميرا البطيئة (10 بالثانية) تطلع ناعمة
    let l = |x: f32, y: f32| x + (y - x) * u;
    let near = if u < 0.5 { a } else { b };
    let mut o = near.clone();
    o.t = t;
    if !a.shapes.is_empty() && !b.shapes.is_empty() { o.shapes = a.shapes.iter().map(|(k, v)| (k.clone(), l(*v, b.shapes.get(k).copied().unwrap_or(*v)))).collect(); }
    if let (Some(x), Some(y)) = (&a.head, &b.head) { if x.len() == y.len() { o.head = Some(x.iter().zip(y).map(|(p, q)| l(*p, *q)).collect()); } }
    if let (Some(x), Some(y)) = (&a.pose, &b.pose) { if x.len() == y.len() { o.pose = Some(x.iter().zip(y).map(|(p, q)| [l(p[0], q[0]), l(p[1], q[1]), p[2].min(q[2])]).collect()); } }
    if let (Some(x), Some(y)) = (a.voice, b.voice) { o.voice = Some([l(x[0], y[0]), l(x[1], y[1])]); }
    o
}

/// متوسط وجه الراحة.
fn rest_of(s: &[Raw]) -> Option<Act> {
    let v: Vec<[f32; N]> = s.iter().filter(|r| !r.shapes.is_empty()).map(|r| understand(r).arr()).collect();
    if v.is_empty() { return None; }
    // الوسيط: رمشة بالنص ما تخرب المعايرة
    Some(Act::from(std::array::from_fn(|i| { let mut c: Vec<f32> = v.iter().map(|x| x[i]).collect(); c.sort_by(f32::total_cmp); c[c.len() / 2] })))
}

pub fn puppet_of(doc: &Document, who: Option<&str>, frame: f32, body: bool, only: Option<&[String]>) -> Result<Puppet, String> {
    let mut p = crate::cast::with(doc, who, |d| Puppet::build(d, frame, body))?;
    if let Some(o) = only { p.keep(o); }
    if p.parts().is_empty() { return Err(if only.is_some_and(|o| o.len() == 1 && o[0] == "mouth") { "هالشخصية ما بيها فم يتحرك (قرص أو طبقة تبديل)".into() } else { "هالشخصية ما بيها وجه أو راس يتحرك".into() }); }
    Ok(p)
}

/// يكتب التسجيل كمفاتيح عادية على الخط الزمني.
pub fn write(doc: &mut Document, a: &WriteArgs, who: Option<&str>) -> Result<Written, String> {
    let mut s: Vec<Raw> = a.samples.iter().filter(|r| r.t.is_finite()).cloned().collect();
    s.sort_by(|x, y| x.t.total_cmp(&y.t));
    if s.len() < 2 { return Err("التسجيل فاضي، ماكو قراءات".into()); }
    let fps = doc.fps.max(1) as f32;
    let from = a.from.max(0.0).round();
    let t0 = s[0].t;
    let n = (((s[s.len() - 1].t - t0) * fps).round() as usize + 1).clamp(2, 60 * 60 * 10);
    let p = puppet_of(doc, who, from, a.body, a.only.as_deref())?;
    let parts = p.parts();
    let mut pf = Performer::new(p);
    pf.zero = match &a.neutral { Some(r) if !r.shapes.is_empty() => Some(understand(r)), _ => { let k = s.partition_point(|r| r.t < t0 + 0.5).max(1); rest_of(&s[..k]) } };
    if doc.frames < from as u32 + n as u32 { doc.frames = from as u32 + n as u32; }
    let mut dials: BTreeMap<(Id, Channel), Vec<f32>> = BTreeMap::new();
    let mut sw: BTreeMap<Id, Vec<u32>> = BTreeMap::new();
    let mut look: Vec<(f32, f32)> = vec![];
    let mut j = 0;
    for i in 0..n {
        let t = t0 + i as f32 / fps;
        while j + 2 < s.len() && s[j + 1].t < t { j += 1; }
        let (x, y) = (&s[j], &s[j + 1]);
        let r = mix(x, y, ((t - x.t) / (y.t - x.t).max(1e-4)).clamp(0.0, 1.0), t);
        let l = pf.step(doc, from + i as f32, &r);
        for (b, c, v) in l.bones { let e = dials.entry((b, c)).or_default(); while e.len() < i { let f = e.last().copied().unwrap_or(v); e.push(f); } e.push(v); }
        for (id, o) in l.switches { let e = sw.entry(id).or_default(); while e.len() < i { let f = e.last().copied().unwrap_or(o); e.push(f); } e.push(o); }
        if let Some((_, x, y)) = l.look { while look.len() < i { let f = look.last().copied().unwrap_or((x, y)); look.push(f); } look.push((x, y)); }
    }
    let to = from + n as f32 - 1.0;
    let mut keys = 0;
    let snap: std::collections::BTreeSet<Id> = pf.puppet.mouths.iter().flatten().filter_map(|w| match w.0 { Way::Dial { bone, .. } => Some(bone), _ => None }).collect();
    let ease = (fps * 0.16).round().max(2.0);
    let last = doc.frames as f32 - 1.0;
    for ((b, c), mut v) in dials {
        while v.len() < n { v.push(*v.last().unwrap()); }
        let Some(bi) = doc.bone_index(b) else { continue };
        let get = |d: &Document, f: f32| { let l = &crate::anim::evaluate_keys(d, f).locals[bi]; match c { Channel::X => l.x, Channel::Y => l.y, _ => l.rot } };
        let jump = snap.contains(&b);
        let end = (to + ease).min(last);
        let (first, after) = (get(doc, from), get(doc, end));
        let mut ks: Vec<(f32, f32, Interp)> = vec![];
        if jump {
            for i in 0..n { if i == 0 || (v[i] - v[i - 1]).abs() > 1e-5 { ks.push((from + i as f32, v[i], Interp::Step)); } }
        } else {
            // دخول ناعم من وضعها القديم
            for i in 0..(ease as usize).min(n) { let u = i as f32 / ease; let u = u * u * (3.0 - 2.0 * u); v[i] = first + (v[i] - first) * if from > 0.0 { u } else { 1.0 }; }
            let tol = match c { Channel::Rot => 0.006, _ => 0.25 };
            ks.extend(crate::import::sparse_keys(&v, tol).into_iter().map(|k| (from + k.frame, k.value, Interp::Linear)));
        }
        if end > to { if let (false, Some(k)) = (jump, ks.last_mut()) { k.2 = Interp::Ease; } ks.push((end, after, if jump { Interp::Step } else { Interp::Ease })); }
        keys += ks.len();
        face::write(doc, b, c, from, end.max(to), &ks);
    }
    for (id, mut v) in sw {
        while v.len() < n { v.push(*v.last().unwrap()); }
        settle(&mut v);
        let Some(s) = doc.switches.iter_mut().find(|s| s.id == id) else { continue };
        let (a, b) = (from as u32, to as u32 + 1);
        let after = crate::smart::switch_at(s, b);
        s.keys.retain(|k| k[0] < a || k[0] > b);
        for i in 0..n { if i == 0 || v[i] != v[i - 1] { s.keys.push([a + i as u32, v[i]]); keys += 1; } }
        if (b as f32) <= last { s.keys.push([b, after]); }
        s.keys.sort();
    }
    if look.len() > 1 {
        while look.len() < n { look.push(*look.last().unwrap()); }
        keys += crate::gaze::write_look(doc, &pf.puppet.eyes, pf.puppet.head, from, &look);
    }
    Ok(Written { from: from as u32, to: to as u32, keys, parts })
}

/// خيار يطلع إطار واحد ويرجع = رفرفة، مو كلام.
fn settle(v: &mut [u32]) { for i in 1..v.len().saturating_sub(1) { if v[i] != v[i - 1] && v[i + 1] == v[i - 1] { v[i] = v[i - 1]; } } }

/// وين نقرب العدسة: (الشخصية كلها، راسها) كمستطيلات [يسار، فوگ، يمين، جوه].
pub fn focus(doc: &Document, who: Option<&str>, frame: f32) -> (Option<[f32; 4]>, Option<[f32; 4]>) {
    crate::cast::with(doc, who, |d| {
        let ctx = crate::render::frame_ctx(d, frame);
        let head = crate::presets::head_chest(d).0.map(|h| {
            let mut set = std::collections::BTreeSet::from([d.bones[h].id]);
            loop { let n = set.len(); for b in &d.bones { if b.parent.is_some_and(|p| set.contains(&p)) { set.insert(b.id); } } if set.len() == n { break; } }
            set
        });
        let (mut all, mut top): (Option<[f32; 4]>, Option<[f32; 4]>) = (None, None);
        let (w, h) = (d.width as f32, d.height as f32);
        for (li, l) in d.layers.iter().enumerate() {
            if !l.visible || ctx.pose.layer_opacity[li] < 0.05 { continue; }
            let inf = crate::intel::layer_influence(l).0;
            if inf.is_empty() { continue; }
            let is_head = head.as_ref().is_some_and(|s| inf.iter().all(|b| s.contains(b)));
            for sh in crate::render::layer_shapes(d, &ctx, li, frame.max(0.0) as u32, None) { for p in sh {
                let (x, y) = (p.0, p.1);
                if !(x.is_finite() && y.is_finite()) || x < -w * 0.2 || x > w * 1.2 || y < -h * 0.2 || y > h * 1.2 { continue; }
                let add = |b: &mut Option<[f32; 4]>| *b = Some(match *b { Some(b) => [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)], None => [x, y, x, y] });
                add(&mut all); if is_head { add(&mut top); }
            } }
        }
        (all, top)
    }).unwrap_or((None, None))
}
