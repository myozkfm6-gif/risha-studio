//! الأداء الحي: وجهك وجسمك (من الكاميرا) أو صوتك (من المايك) يحرك الشخصية مباشرة، وبعدها ينكتب مفاتيح عادية تتعدل.
//! ما نحتاج شخصية مجهزة خصيصاً: نستعمل أقراص موهو وطبقات التبديل والعظام الي بيها أصلاً، ونقيس الرسمة حتى نعرف شنو يسوي كل قرص.
//! المعاينة تنحط على المشروع كطبقة مؤقتة (`Document::live`) ما تنحفظ وما تدخل بالتراجع.
use crate::face::{self, Brow, Shape, Way};
use crate::gaze::Eye;
use crate::anim::Local;
use crate::geom::wrap_angle;
use crate::model::*;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};

/// أداء هاللحظة: قيم تغلب مفاتيح الخط الزمني.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub bones: Vec<(Id, Channel, f32)>,
    pub switches: Vec<(Id, u32)>,
    /// نظرة كل ممثل
    pub look: Vec<(Vec<Eye>, f32, f32)>,
    /// وقت العرض بالثواني: الشعر والملابس والذيل يتهزون وأنت تمثل
    pub t: f32,
    /// استدارة لسه ما انحفظت بالمشروع (المعاينة بس)
    pub facing: Vec<crate::fx::Fx>,
}
impl Live {
    /// ممثلين سوه: كل واحد عظامه وعيونه.
    pub fn join(mut self, o: &Live) -> Live { self.bones.extend(o.bones.iter().cloned()); self.switches.extend(o.switches.iter().cloned()); self.look.extend(o.look.iter().cloned()); self.facing.extend(o.facing.iter().cloned()); self.t = self.t.max(o.t); self }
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
    /// الإيدين: 21 نقطة [x, y, z] لكل إيد، بأي ترتيب
    #[serde(default)] pub hands: Vec<Vec<[f32; 3]>>,
    /// عرض الصورة على ارتفاعها
    #[serde(default)] pub aspect: Option<f32>,
    /// علو الصوت 0..1، وحدّته 0..1 (س/ش/إي أعلى)
    #[serde(default)] pub voice: Option<[f32; 2]>,
}

impl Raw {
    /// نفس القراءة بالمراية: للشخصية المستديرة، نحسبها بوضع رسمها الأصلي.
    fn mirrored(&self) -> Raw {
        let mut o = self.clone();
        o.shapes.clear(); o.head = None; // الوجه ينعكس بعد ما ينفهم (Act::mirrored)
        const PAIRS: [(usize, usize); 16] = [(1, 4), (2, 5), (3, 6), (7, 8), (9, 10), (11, 12), (13, 14), (15, 16), (17, 18), (19, 20), (21, 22), (23, 24), (25, 26), (27, 28), (29, 30), (31, 32)];
        if let Some(p) = &mut o.pose { for q in p.iter_mut() { q[0] = 1.0 - q[0]; } for (a, b) in PAIRS { p.swap(a, b); } }
        for h in &mut o.hands { for q in h { q[0] = 1.0 - q[0]; } }
        o
    }
    /// النقطة نثق بيها: مبيّنة، أو جوه الصورة حتى لو النموذج شاك (ضوه خافت، كم أسود).
    fn sure(&self, i: usize) -> bool {
        let Some(q) = self.pose.as_ref().and_then(|p| p.get(i)) else { return false };
        q[2] > 0.5 || (q[2] > 0.2 && (-0.03..=1.03).contains(&q[0]) && (-0.03..=1.03).contains(&q[1]))
    }
    /// جسم مبيّن: الكتفين معروفات. بدونها عدنا إيد لحالها.
    fn bodied(&self) -> bool { self.pose.as_ref().is_some_and(|p| p.len() >= 25) && self.sure(11) && self.sure(12) }

    /// قراءة فاسدة (NaN، لانهاية، رقم خيالي، عدد نقاط ناقص) = «ما شفته» مو حركة: رقم واحد خربان يخرب عظمة طول المشهد.
    pub(crate) fn clean(mut self) -> Raw {
        let ok = |v: f32, m: f32| v.is_finite() && v.abs() < m;
        self.shapes.retain(|_, v| ok(*v, 10.0));
        for v in self.shapes.values_mut() { *v = v.clamp(0.0, 1.0); }
        self.head = self.head.filter(|h| h.len() >= 16 && h.iter().all(|v| ok(*v, 1e5)));
        self.pose = self.pose.filter(|p| p.len() >= 33);
        // النقطة برا الصورة شوية طبيعية (إيد طالعة من الكادر)، بعيد هواي = غلط
        for q in self.pose.iter_mut().flatten() { if !(ok(q[0], 6.0) && ok(q[1], 6.0) && q[2].is_finite()) { *q = [0.5, 0.5, 0.0]; } }
        self.hands.retain(|h| h.len() >= 21 && h.iter().flatten().all(|v| ok(*v, 6.0)));
        self.aspect = self.aspect.filter(|a| ok(*a, 10.0) && *a > 0.1);
        self.voice = self.voice.filter(|v| v.iter().all(|x| x.is_finite())).map(|v| v.map(|x| x.clamp(0.0, 1.0)));
        self
    }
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

impl Act {
    fn mirrored(mut self) -> Act {
        std::mem::swap(&mut self.blink_l, &mut self.blink_r);
        self.look_x = -self.look_x; self.yaw = -self.yaw; self.roll = -self.roll; self.lean = -self.lean;
        self
    }
    /// مبالغة كرتونية: 1 = مثلك بالضبط، 2 = دبل، 0.5 = هادئ. الرمش يبقى مثل ما هو، وكل قيمة تلين قبل حدها.
    fn stretch(mut self, k: f32) -> Act {
        if (k - 1.0).abs() < 1e-3 { return self; }
        let soft = |v: f32, m: f32| if k <= 1.0 { v * k } else { let x = v * k; let lim = m.max(v.abs()); if x.abs() <= m * 0.6 { x } else { let a = (x.abs() - m * 0.6) / (lim - m * 0.6).max(1e-4); x.signum() * (m * 0.6 + (lim - m * 0.6) * a / (1.0 + a)).max(v.abs()) } };
        self.open = soft(self.open, 1.0); self.smile = soft(self.smile, 1.0); self.wide = 0.5 + soft(self.wide - 0.5, 0.5);
        self.raise = soft(self.raise, 1.0); self.tilt = soft(self.tilt, 1.0);
        self.yaw = soft(self.yaw, 1.0); self.pitch = soft(self.pitch, 0.8); self.roll = soft(self.roll, 0.7); self.lean = soft(self.lean, 0.45);
        self
    }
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
    if r.shapes.is_empty() {
        // بعيد عن الكاميرا والوجه صغير: ميلان الراس ولفته من الأذنين والخشم
        if let Some(p) = r.pose.as_ref().filter(|p| p.len() >= 25 && [0, 7, 8].iter().all(|&i: &usize| p[i][2] > 0.5)) {
            let asp = r.aspect.unwrap_or(1.0).max(0.1);
            let at = |i: usize| (-p[i][0] * asp, p[i][1]);
            let (l, e, n) = (at(7), at(8), at(0));
            let w = (e.0 - l.0).hypot(e.1 - l.1);
            if w > 0.01 && e.0 > l.0 { a.roll = (e.1 - l.1).atan2(e.0 - l.0); a.yaw = (((n.0 - (l.0 + e.0) * 0.5) / w) * 1.3).clamp(-0.7, 0.7); }
        }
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
pub(crate) struct Arm { pub upper: Id, pub fore: Option<Id>, pub tip: f32, pub hand: Option<Id> }

/// واقف مرتاح گدام الكاميرا: نقيس كل حركة نسبة لهالوقفة (بالمراية، وبوحدة ارتفاع الصورة).
#[derive(Clone, Copy, Debug, Default)]
struct Stand { hip: (f32, f32), foot: [(f32, f32); 2], leg: f32, lean: f32, back: f32, wide: f32 }

impl Stand {
    /// محور المراية بنص الصورة؛ النقاط مخزونة بـ -x * العرض، فالجمع ثابت = -العرض، والفرق الي نستعمله ما يتأثر بيه.
    fn mirrored(mut self) -> Stand { self.hip.0 = -self.hip.0 - self.wide; for f in &mut self.foot { f.0 = -f.0 - self.wide; } self.foot.swap(0, 1); self.lean = -self.lean; self }
}

/// وضعية الجسم الكامل من نقاط الصورة. None إذا الرجلين مو مبيّنة.
#[derive(Clone, Copy, Debug)]
struct Body { hip: (f32, f32), foot: [Option<(f32, f32)>; 2], knee: [f32; 2], lean: f32, back: f32, wide: f32 }

/// (الورك، ميلان الظهر، طوله)
fn torso(r: &Raw) -> Option<((f32, f32), f32, f32)> {
    let p = r.pose.as_ref().filter(|p| p.len() >= 25)?;
    if [11, 12, 23, 24].iter().any(|&i: &usize| p[i][2] < 0.5) { return None; }
    let asp = r.aspect.unwrap_or(1.0).max(0.1);
    let m = |a: usize, b: usize| (-(p[a][0] + p[b][0]) * 0.5 * asp, (p[a][1] + p[b][1]) * 0.5);
    let (s, h) = (m(11, 12), m(23, 24));
    Some((h, (s.0 - h.0).atan2(h.1 - s.1), (s.0 - h.0).hypot(h.1 - s.1)))
}
fn body(r: &Raw) -> Option<Body> {
    let (hip, lean, back) = torso(r)?;
    let p = r.pose.as_ref().filter(|p| p.len() >= 29)?;
    let asp = r.aspect.unwrap_or(1.0).max(0.1);
    let at = |i: usize| (-p[i][0] * asp, p[i][1]);
    // يسار الشاشة = رجلي اليسار (23، 25، 27)
    let mut b = Body { hip, foot: [None; 2], knee: [0.0; 2], lean, back, wide: asp };
    for (s, k) in [[23, 25, 27], [24, 26, 28]].iter().enumerate() {
        if p[k[2]][2] < 0.5 || p[k[1]][2] < 0.4 { continue; }
        let (h, n, f) = (at(k[0]), at(k[1]), at(k[2]));
        b.foot[s] = Some(f);
        let (dx, dy) = (f.0 - h.0, f.1 - h.1);
        b.knee[s] = (dx * (n.1 - h.1) - dy * (n.0 - h.0)) / dx.hypot(dy).max(1e-3);
    }
    b.foot.iter().any(|f| f.is_some()).then_some(b)
}
fn stand_of(b: &Body) -> Option<Stand> {
    let (l, r) = (b.foot[0]?, b.foot[1]?);
    let leg = ((l.1 + r.1) * 0.5 - b.hip.1).max(0.0);
    (leg > 0.08).then_some(Stand { hip: b.hip, foot: [l, r], leg, lean: b.lean, back: b.back.max(0.02), wide: b.wide })
}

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
    pub(crate) head: Option<Id>, pub(crate) chest: Option<Id>, pub(crate) dir: f32,
    pub(crate) arms: [Option<Arm>; 2],
    pub(crate) hands: [crate::hands::Hand; 2],
    pub(crate) legs: Vec<crate::presets::Leg>, pub(crate) root: Option<Id>, free: Vec<(usize, usize)>, names: Vec<Id>,
    /// استدارة الشخصية ولفة راسها (facing.rs)
    pub(crate) facing: Option<crate::fx::Fx>,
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
                both.push((rest[u].tx, Arm { upper: d.bones[u].id, fore: fore.map(|k| d.bones[k].id), tip: fore.map_or(0.0, |k| d.bones[k].length),
                    hand: fore.and_then(|k| d.bones.iter().filter(|c| c.parent == Some(d.bones[k].id) && c.length > 1.0).max_by(|a, b| a.length.total_cmp(&b.length))).map(|c| c.id) }));
            }
            both.sort_by(|a, b| a.0.total_cmp(&b.0));
            // إيد وحدة ظاهرة (شخصية جانبية): تتبع الإيد الي بجهتها
            match both.len() { 2 => { arms = [Some(both[0].1), Some(both[1].1)]; } 1 => { arms[if dir > 0.0 { 1 } else { 0 }] = Some(both[0].1); } _ => {} }
        }
        let hands = arms.map(|a: Option<Arm>| a.map(|a| crate::hands::find(d, a.upper)).unwrap_or_default());
        let legs = if body { crate::presets::two_legs(d) } else { vec![] };
        let root = (body && !d.bones.is_empty()).then(|| d.bones[crate::presets::root_index(d)].id);
        // المستند هنا بيه نفس ترتيب عظام المشروع
        let free = if body { crate::presets::loose_ends(d) } else { vec![] };
        Puppet {
            facing: crate::facing::build(d, frame),
            legs, root, free, names: d.bones.iter().map(|b| b.id).collect(), blink, mouths: f.mouths, brows: f.brows, brow_bones: f.brow_bones.iter().map(|(i, s)| (d.bones[*i].id, *s)).collect(),
            eyes: crate::gaze::find(d, frame, None), turn: turns(d, frame),
            head: id(head), chest: id(chest), dir, arms, hands,
        }
    }

    /// طرف كل ذراع (الرسغ) بالمشهد من تحويلات العظام.
    pub fn tips(&self, doc: &Document, w: &[crate::geom::Affine]) -> [Option<(f32, f32)>; 2] {
        self.arms.map(|a| { let a = a?; let i = doc.bone_index(a.fore.unwrap_or(a.upper))?; Some(w[i].apply(doc.bones[i].length, 0.0)) })
    }

    pub fn mouth_dials(&self) -> std::collections::BTreeSet<Id> { self.mouths.iter().flatten().filter_map(|w| match w.0 { Way::Dial { bone, .. } => Some(bone), _ => None }).collect() }
    /// شنو راح يتحرك (للواجهة).
    pub fn parts(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if !self.blink.is_empty() { v.push("eyes"); }
        if !self.eyes.is_empty() { v.push("gaze"); }
        if !self.mouths.is_empty() { v.push("mouth"); }
        if !self.brows.is_empty() || !self.brow_bones.is_empty() { v.push("brows"); }
        if self.head.is_some() { v.push("head"); }
        if self.turn[0].is_some() || self.turn[1].is_some() || (self.head.is_some() && self.facing.is_some()) { v.push("turn"); }
        if self.arms.iter().any(|a| a.is_some()) { v.push("arms"); }
        if self.hands.iter().any(|h| h.switch.is_some() || !h.bones.is_empty()) { v.push("fingers"); }
        if !self.legs.is_empty() { v.push("legs"); }
        if self.root.is_some() { v.push("body"); }
        v
    }
    /// يخلي بس الأجزاء المختارة (نفس أسماء `parts`، ولف الراس ويا head).
    fn keep(&mut self, only: &[String]) {
        let has = |k: &str| only.iter().any(|o| o == k);
        if !has("eyes") { self.blink.clear(); }
        if !has("gaze") { self.eyes.clear(); }
        if !has("mouth") { self.mouths.clear(); }
        if !has("brows") { self.brows.clear(); self.brow_bones.clear(); }
        if !has("head") { self.head = None; self.facing = None; self.turn = [None; 4]; if !has("body") { self.chest = None; } }
        if !has("arms") { self.arms = [None; 2]; }
        if !has("fingers") { self.hands = Default::default(); }
        if !has("legs") { self.legs.clear(); }
        if !has("body") { self.root = None; }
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
pub struct Memory { calm: [Calm; N], arm: [Calm; 4], last: Option<f32>, mouth: Vec<usize>, brow: Vec<usize>, arm_seen: [f32; 2], hand: [Calm; 2], curl: [[Calm; 5]; 2], grip: [Option<(u32, u32, u8)>; 2], grip_seen: [f32; 2],
    /// الورك x وy، القدمين x وy، ميلان الظهر
    body: [Calm; 7], stand: Option<Stand>, wait: Vec<Stand>, held: [(f32, f32); 2], ground: Calm, body_seen: f32, air: f32, near: Calm,
    /// المراية المبيّنة هسه (1 .. -1)، والاتجاه الأصلي، وهل الاتجاه معكوس عنه
    side: Option<(f32, f32, bool)>,
    /// عرض الكتفين (بنسبة الصورة)، وأي ذراع إلها كل إيد لحالها، ومكانها أول ما انشافت (x، y، حجم الكف، شكد غايبة)
    span: f32, lone: Option<usize>, home: [Option<(f32, f32, f32, f32)>; 2] }

/// حركة الجسم الكامل هاللحظة، نسبة للوقفة، بوحدة طول الرجل. `k` شگد نثق بيها (0..1).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Full { pub k: f32, pub hip: (f32, f32), pub foot: [(f32, f32); 2], pub knee: [f32; 2], pub lean: Option<f32> }

impl Memory {
    /// الشخصية انقلبت: كل المرشحات تنقلب وياها حتى الحركة تكمل بدون طفرة.
    fn flip(&mut self) {
        let m = |c: &mut Calm| { c.v = wrap_angle(std::f32::consts::PI - c.v); c.dv = -c.dv; };
        for c in &mut self.arm { m(c); }
        self.arm.swap(0, 2); self.arm.swap(1, 3); self.arm_seen.swap(0, 1);
        for c in &mut self.hand { c.v = -c.v; c.dv = -c.dv; }
        self.hand.swap(0, 1); self.curl.swap(0, 1); self.grip_seen.swap(0, 1); self.home.swap(0, 1);
        for h in self.home.iter_mut().flatten() { h.0 = -h.0; }
        self.lone = self.lone.map(|s| 1 - s);
        for i in [0, 2, 4, 6] { self.body[i].v = -self.body[i].v; self.body[i].dv = -self.body[i].dv; }
        self.body.swap(2, 4); self.body.swap(3, 5);
        for h in &mut self.held { h.0 = -h.0; }
        self.held.swap(0, 1);
        for s in self.stand.iter_mut().chain(&mut self.wait) { *s = s.mirrored(); }
    }
    fn full(&mut self, r: &Raw, dt: f32) -> Full {
        let lean = torso(r).map(|t| t.1);
        let b = body(r);
        // ما انعرفت الوقفة بالمعايرة: وسيط أول عشر قراءات تبيّن بيها الرجلين
        if self.stand.is_none() {
            if let Some(s) = b.as_ref().and_then(stand_of) { self.wait.push(s); if self.wait.len() >= 10 { let mut v = std::mem::take(&mut self.wait); v.sort_by(|a, b| a.leg.total_cmp(&b.leg)); self.stand = Some(v[v.len() / 2]); } }
        }
        let zl = self.stand.map_or(0.0, |s| s.lean);
        let mut o = Full::default();
        if let Some(l) = lean { o.lean = Some(self.body[6].step(wrap_angle(l - zl), dt, 1.6, 1.2).clamp(-1.2, 1.2)); } else { self.body[6] = Calm::default(); }
        let seen = b.is_some() && self.stand.is_some();
        self.body_seen = (self.body_seen + if seen { dt * 4.0 } else { -dt * 2.0 }).clamp(0.0, 1.0);
        o.k = self.body_seen * self.body_seen * (3.0 - 2.0 * self.body_seen);
        let Some(s) = self.stand.as_mut() else { return o };
        if let Some(b) = b {
            // قربك من الكاميرا (حجم ظهرك) يغير المقياس، مو طول الشخصية
            let near = self.near.step((b.back / s.back).clamp(0.4, 3.0), dt, 0.5, 0.3);
            let leg = s.leg * near;
            let u = |p: (f32, f32), z: (f32, f32)| ((p.0 - z.0) / leg, (p.1 - z.1) / leg);
            let mut hip = u(b.hip, s.hip);
            let mut foot = [0, 1].map(|i| b.foot[i].map_or(self.held[i], |f| u(f, s.foot[i])));
            // تقرب أو تبعد عن الكاميرا = الأرض تنزل أو تصعد ببطء، والنطة سريعة: الأرض تلحگ البطيء بس
            let low = foot[0].1.max(foot[1].1);
            let was = self.ground.v; let had = self.ground.on;
            self.ground.step(low, dt, 6.0, 0.0);
            let calm = had && ((self.ground.v - was) / dt).abs() < 0.25;
            // النطة ما تطول أكثر من ثانية إلا شوية: بعدها هاي أرض جديدة
            self.air = if low < -0.04 { self.air + dt } else { 0.0 };
            let drop = if low > 0.0 { low } else if self.air > 0.85 { low * (1.0 - (-dt / 0.12).exp()) } else if calm { low * (1.0 - (-dt / 0.45).exp()) } else { 0.0 };
            if drop != 0.0 {
                for f in &mut s.foot { f.1 += drop * leg; }
                self.ground.v -= drop; for c in [3, 5] { if self.body[c].on { self.body[c].v -= drop; } } for h in &mut self.held { h.1 -= drop; }
                for f in &mut foot { f.1 -= drop; }
            }
            // ارتفاع الورك عن القدم الواطية: القعدة تنزله، والواقف ما يطول أكثر من رجليه
            let floor = [0, 1].iter().filter_map(|&i| b.foot[i]).map(|f| f.1).fold(f32::MIN, f32::max);
            let sink = (1.0 - (floor - b.hip.1) / leg).clamp(-0.02, 0.8);
            hip.1 = foot[0].1.max(foot[1].1) + if sink < 0.05 { sink.max(0.0) * 0.6 } else { sink - 0.02 };
            // القدم الواقفة ما تتزحلگ من رجفة القراءة
            for i in 0..2 {
                let h = &mut self.held[i];
                let hold = |n: f32, o: f32, m: f32| n - (n - o).clamp(-m, m);
                *h = (hold(foot[i].0, h.0, 0.05), hold(foot[i].1, h.1, 0.035));
                if h.1 > -0.03 { h.1 = 0.0; }
            }
            let v = [hip.0, hip.1, self.held[0].0, self.held[0].1, self.held[1].0, self.held[1].1];
            for (c, x) in self.body.iter_mut().zip(v) { c.step(x, dt, 2.5, 2.5); }
            o.knee = b.knee.map(|k| k / leg);
        }
        let v = |i: usize| self.body[i].v;
        o.hip = (v(0), v(1)); o.foot = [(v(2), v(3)), (v(4), v(5))];
        o
    }
}

/// مفصلين يوصلون طرفهم لنقطة. `want`: جهة انحناء المفصل (1 أو -1 حول الخط من الأصل للهدف).
pub(crate) fn two_bone(doc: &Document, l: &mut [Local], up: usize, lo: usize, tip: (f32, f32), t: (f32, f32), want: f32) {
    let w = crate::rig::world(doc, l);
    let (p0, p1, p2) = ((w[up].tx, w[up].ty), (w[lo].tx, w[lo].ty), w[lo].apply(tip.0, tip.1));
    let (l1, l2) = ((p1.0 - p0.0).hypot(p1.1 - p0.1), (p2.0 - p1.0).hypot(p2.1 - p1.1));
    let d = (t.0 - p0.0, t.1 - p0.1);
    let dist = d.0.hypot(d.1).clamp((l1 - l2).abs() + 1.0, ((l1 + l2) * 0.9995).max((l1 - l2).abs() + 1.0));
    let bend = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist).max(1e-3)).clamp(-1.0, 1.0).acos();
    let a1 = d.1.atan2(d.0) + want * bend;
    l[up].rot += wrap_angle(a1 - (p1.1 - p0.1).atan2(p1.0 - p0.0)) * crate::rig::turn_sign(doc, &w, up);
    let w = crate::rig::world(doc, l);
    let (p1, p2) = ((w[lo].tx, w[lo].ty), w[lo].apply(tip.0, tip.1));
    let u = d.0.hypot(d.1).max(1e-3);
    let e = (p0.0 + d.0 / u * dist, p0.1 + d.1 / u * dist);
    l[lo].rot += wrap_angle((e.1 - p1.1).atan2(e.0 - p1.0) - (p2.1 - p1.1).atan2(p2.0 - p1.0)) * crate::rig::turn_sign(doc, &w, lo);
}

/// حركة مكتوبة (مو من الكاميرا): جسم كامل، زوايا الذراعين على الشاشة، وميلان الراس.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, Deserialize)]
pub(crate) struct Move {
    pub hip: (f32, f32), pub foot: [(f32, f32); 2], pub knee: [f32; 2], pub lean: f32, pub head: f32,
    /// زاوية العضد والساعد (راديان، 0 يمين، موجب لجوه)
    #[serde(default)] pub arms: [Option<(f32, f32)>; 2],
}

impl Puppet {
    /// (الفخذ، الساق، مكان القدم على الساق) بأرقام عظام المشروع.
    pub(crate) fn leg(&self, doc: &Document, k: usize) -> Option<(usize, usize, (f32, f32))> {
        let g = self.legs.get(k)?;
        let idx = |i: usize| self.names.get(i).and_then(|id| doc.bone_index(*id));
        Some((idx(g.thigh)?, idx(g.shin?)?, g.local()))
    }
    /// وضعية من حركة مكتوبة فوق إطار من الخط الزمني.
    pub(crate) fn pose(&self, doc: &Document, frame: f32, m: &Move) -> Live {
        let base = crate::anim::evaluate_keys(doc, frame).locals;
        let mut l = base.clone();
        self.pose_on(doc, &base, &mut l, m)
    }
    pub(crate) fn pose_on(&self, doc: &Document, base: &[Local], l: &mut [Local], m: &Move) -> Live {
        let rest = crate::presets::base_world(doc);
        let mut out = Live::default();
        let mut moved = vec![];
        let put = |i: usize, v: f32, out: &mut Live| { let id = doc.bones[i].id; out.bones.retain(|b| !(b.0 == id && b.1 == Channel::Rot)); out.bones.push((id, Channel::Rot, v)); };
        for (id, v) in [(self.chest, m.lean), (self.head, m.head - m.lean)] {
            let Some(i) = id.and_then(|b| doc.bone_index(b)) else { continue };
            l[i].rot += v * crate::rig::turn_sign(doc, &rest, i);
            put(i, l[i].rot, &mut out);
        }
        self.stand_on(doc, base, l, &Full { k: 1.0, hip: m.hip, foot: m.foot, knee: m.knee, lean: Some(m.lean) }, &mut out, &mut moved);
        for side in 0..2 {
            let (Some(arm), Some((au, af))) = (self.arms[side], m.arms[side]) else { continue };
            let Some(u) = doc.bone_index(arm.upper) else { continue };
            let f = arm.fore.and_then(|f| doc.bone_index(f));
            let w = crate::rig::world(doc, l);
            let e = match f { Some(f) => (w[f].tx, w[f].ty), None => w[u].apply(doc.bones[u].length.max(1.0), 0.0) };
            l[u].rot += wrap_angle(au - (e.1 - w[u].ty).atan2(e.0 - w[u].tx)) * crate::rig::turn_sign(doc, &w, u);
            put(u, l[u].rot, &mut out); moved.push(arm.upper);
            if let Some(f) = f {
                let w = crate::rig::world(doc, l);
                let e = w[f].apply(arm.tip.max(1.0), 0.0);
                l[f].rot += wrap_angle(af - (e.1 - w[f].ty).atan2(e.0 - w[f].tx)) * crate::rig::turn_sign(doc, &w, f);
                put(f, l[f].rot, &mut out); moved.push(doc.bones[f].id);
            }
        }
        self.attach(doc, l, &rest, &moved, &mut out);
        out
    }

    /// الجذر يتحرك ويا وركك، وكل قدم تروح وين راحت قدمك (IK مفصلين)، فالقعدة والنطة والخطوة والرفسة تطلع صح والقدم الواقفة ثابتة.
    pub(crate) fn stand_on(&self, doc: &Document, base: &[Local], l: &mut [Local], f: &Full, out: &mut Live, moved: &mut Vec<Id>) {
        let w0 = crate::rig::world(doc, base);
        // المشروع كامل بيه أكثر من شخصية: أرقام عظام هالشخصية من المعرّف
        let idx = |i: usize| self.names.get(i).and_then(|id| doc.bone_index(*id));
        let legs: Vec<(usize, usize, usize, crate::presets::Leg)> = self.legs.iter().enumerate().filter_map(|(k, g)| Some((k, idx(g.thigh)?, idx(g.shin?)?, *g))).collect();
        let span = legs.iter().map(|x| x.3.len).fold(0.0, f32::max);
        let len = if span > 0.0 { span } else { doc.height as f32 * 0.25 };
        let put = |i: usize, ch: Channel, v: f32, out: &mut Live| { let id = doc.bones[i].id; out.bones.retain(|b| !(b.0 == id && b.1 == ch)); out.bones.push((id, ch, v)); };
        if let Some(r) = self.root.and_then(|r| doc.bone_index(r)) {
            // الهبوط ما يعبر طول الرجل
            let (dx, dy) = (f.hip.0 * len * f.k, f.hip.1.min(if legs.is_empty() { 0.0 } else { 0.8 }) * len * f.k);
            let (dx, dy) = match doc.bones[r].parent.and_then(|p| doc.bone_index(p)).and_then(|p| w0[p].invert()) { Some(m) => (m.a * dx + m.c * dy, m.b * dx + m.d * dy), None => (dx, dy) };
            l[r].x = base[r].x + dx; l[r].y = base[r].y + dy;
            put(r, Channel::X, l[r].x, out); put(r, Channel::Y, l[r].y, out);
        }
        let side_view = legs.len() == 2 && (w0[legs[0].1].tx - w0[legs[1].1].tx).abs() < 0.06 * len;
        // انحناء الركبة بالرسمة، وما نثق بيه إذا الركبتين مايلات لنفس الجهة بشخصية گدامية
        let bends: Vec<f32> = legs.iter().map(|(_, th, sh, g)| { let z = w0[*sh].apply(g.local().0, g.local().1); let o = (w0[*th].tx, w0[*th].ty); wrap_angle((w0[*sh].ty - o.1).atan2(w0[*sh].tx - o.0) - (z.1 - o.1).atan2(z.0 - o.0)) }).collect();
        let odd = !side_view && bends.len() == 2 && bends[0] * bends[1] > 0.0 && bends.iter().all(|b| b.abs() < 0.35);
        for (n, (k, th, sh, g)) in legs.iter().enumerate() {
            let side = if legs.len() == 2 { *k } else if self.dir > 0.0 { 1 } else { 0 };
            let foot = |w: &[crate::geom::Affine]| w[*sh].apply(g.local().0, g.local().1);
            let z = foot(&w0);
            // بدون جذر يتحرك القدم تاخذ حركتها نسبة للورك
            let off = if self.root.is_some() { (0.0, 0.0) } else { f.hip };
            let t = (z.0 + (f.foot[side].0 - off.0) * len * f.k, z.1 + (f.foot[side].1 - off.1) * len * f.k);
            // وين تروح الركبة: مثل الرسمة إذا مثنية، وإلا مثل ركبتك، وإلا لگدام (جانبي) أو لبرا
            let bent = if odd { 0.0 } else { bends[n] };
            let want = if side_view { -self.dir } else if bent.abs() > 0.06 { bent.signum() } else if f.knee[side].abs() > 0.08 { f.knee[side].signum() } else if side == 0 { 1.0 } else { -1.0 };
            two_bone(doc, l, *th, *sh, g.local(), t, want);
            put(*th, Channel::Rot, l[*th].rot, out); put(*sh, Channel::Rot, l[*sh].rot, out);
            // القدم تبقى مستوية على الأرض وهي واقفة
            if let Some(ft) = doc.bones.iter().enumerate().filter(|(_, b)| b.parent == Some(doc.bones[*sh].id) && b.length > 1.0).max_by(|a, b| a.1.length.total_cmp(&b.1.length)).map(|x| x.0) {
                let w = crate::rig::world(doc, l);
                let a = |w: &crate::geom::Affine| w.b.atan2(w.a);
                let flat = (1.0 + f.foot[side].1 * 5.0).clamp(0.0, 1.0);
                l[ft].rot += wrap_angle(a(&w0[ft]) - a(&w[ft])) * flat * f.k * crate::rig::turn_sign(doc, &w, ft);
                put(ft, Channel::Rot, l[ft].rot, out);
            }
            moved.push(doc.bones[*th].id); moved.push(doc.bones[*sh].id);
        }
    }

    /// أهداف IK (موهو) والقطع المنفصلة تلحق الأطراف الي تحركت، وإلا القدم تبقى مكانها.
    pub(crate) fn attach(&self, doc: &Document, l: &[Local], rest: &[crate::geom::Affine], moved: &[Id], out: &mut Live) {
        if moved.is_empty() { return; }
        let w = crate::rig::world(doc, l);
        let put = |i: usize, ch: Channel, v: f32, out: &mut Live| { let id = doc.bones[i].id; out.bones.retain(|b| !(b.0 == id && b.1 == ch)); out.bones.push((id, ch, v)); };
        let up = |i: usize| doc.bones[i].parent.and_then(|p| doc.bone_index(p)).and_then(|p| w[p].invert());
        for (t, tip) in crate::presets::pins_of(doc, moved) {
            let (x, y) = w[tip].apply(doc.bones[tip].length, 0.0);
            let (x, y) = up(t).map_or((x, y), |m| m.apply(x, y));
            put(t, Channel::X, x, out); put(t, Channel::Y, y, out);
        }
        for &(i, j) in &self.free {
            let (Some(i), Some(j)) = (self.names.get(i).and_then(|b| doc.bone_index(*b)), self.names.get(j).and_then(|b| doc.bone_index(*b))) else { continue };
            let Some(inv) = rest[j].invert() else { continue };
            let mut m = w[j].mul(&inv.mul(&rest[i]));
            if let Some(p) = up(i) { m = p.mul(&m); }
            let s = if doc.bones[i].sx < 0.0 { -1.0 } else { 1.0 };
            put(i, Channel::X, m.tx, out); put(i, Channel::Y, m.ty, out);
            put(i, Channel::Rot, l[i].rot + wrap_angle((m.b * s).atan2(m.a * s) - l[i].rot), out);
        }
    }
}

pub struct Performer { pub puppet: Puppet, pub mem: Memory, pub zero: Option<Act>, pub act: Act,
    /// المبالغة الكرتونية
    pub gain: f32,
    /// (بداية النقلة، المبيّن هسه، الهدف)
    pub goal: Option<(Live, Live, Live)>,
}

impl Performer {
    pub fn new(puppet: Puppet) -> Performer { Performer { puppet, mem: Memory::default(), zero: None, act: Act::default(), gain: 1.0, goal: None } }

    /// هالقراءة هي وجه الراحة.
    pub fn neutral(&mut self, r: &Raw) { if !r.shapes.is_empty() { self.zero = Some(understand(r)); } self.stand(body(r).as_ref().and_then(stand_of)); }
    fn stand(&mut self, s: Option<Stand>) { if s.is_some() { self.mem.stand = s; self.mem.held = Default::default(); self.mem.ground = Calm::default(); self.mem.near = Calm::default(); } }

    /// ذراع من نقاط الجسم والكف: زاوية العضد والساعد على الشاشة (معكوسة مثل المراية). None = مو مبيّنة.
    /// `span` عرض الكتفين، `hand` نقاط الكف إذا انشافت (أدق من رسغ الجسم وتشتغل حتى لو الجسم شاك).
    fn arm_angles(r: &Raw, side: usize, span: f32, hand: Option<&[[f32; 3]]>) -> Option<(f32, Option<f32>)> {
        if !r.bodied() { return None; }
        let p = r.pose.as_ref()?;
        let asp = r.aspect.unwrap_or(1.0).max(0.1);
        // يسار الشاشة = يساري (نقاط 11، 13، 15)
        let k = if side == 0 { [11, 13, 15] } else { [12, 14, 16] };
        let at = |q: &[f32; 3]| (-q[0] * asp, q[1]);
        let s = at(&p[k[0]]);
        let w = if r.sure(k[2]) { Some(at(&p[k[2]])) } else { hand.map(|h| at(&h[0])) };
        let e = r.sure(k[1]).then(|| at(&p[k[1]]));
        let (Some(e), Some(w)) = (e, w) else {
            // كوع بلا رسغ: العضد بس. رسغ بلا كوع: الكوع يتقدر من طول الذراع
            if let Some(e) = e { let u = (e.0 - s.0, e.1 - s.1); return (u.0.hypot(u.1) > 0.28 * span).then(|| (u.1.atan2(u.0), None)); }
            return w.map(|w| Performer::reach((w.0 - s.0, w.1 - s.1), span, side)).map(|(a, b)| (a, Some(b)));
        };
        let (u, f) = ((e.0 - s.0, e.1 - s.1), (w.0 - e.0, w.1 - e.1));
        // الذراع باتجاه الكاميرا تبين قصيرة وزاويتها عشوائية: نعتمد مكان الكف
        if u.0.hypot(u.1) < 0.28 * span { let (a, b) = Performer::reach((w.0 - s.0, w.1 - s.1), span, side); return Some((a, Some(b))); }
        Some((u.1.atan2(u.0), (f.0.hypot(f.1) > 0.25 * span).then(|| f.1.atan2(f.0))))
    }

    /// زاويتين توصلن الكف لمكانه لما الكوع مو معروف: الكوع ينزل لجوه ولبرا مثل الإنسان.
    fn reach(d: (f32, f32), span: f32, side: usize) -> (f32, f32) {
        let (l1, l2) = (0.85 * span, 0.8 * span);
        let n = d.0.hypot(d.1).clamp(0.15 * span, (l1 + l2) * 0.999);
        let a = d.1.atan2(d.0);
        let b = ((l1 * l1 + n * n - l2 * l2) / (2.0 * l1 * n)).clamp(-1.0, 1.0).acos();
        let out = if side == 0 { -1.0 } else { 1.0 };
        let score = |x: f32| x.sin() + 0.6 * out * x.cos();
        let u = if score(a + b) > score(a - b) { a + b } else { a - b };
        let e = (l1 * u.cos(), l1 * u.sin());
        (u, (n * a.sin() - e.1).atan2(n * a.cos() - e.0))
    }

    /// إيد لحالها (ماكو وجه ولا جسم بالصورة): الذراع مرفوعة وتمشي ويا كفك، والبُعد ينقاس بحجم كفك نفسه.
    fn lone_arm(m: &mut Memory, side: usize, h: &[[f32; 3]], asp: f32) -> (f32, Option<f32>) {
        let at = |i: usize| (-h[i][0] * asp, h[i][1]);
        let (w, k) = (at(0), at(9));
        let palm = (k.0 - w.0).hypot(k.1 - w.1).max(0.02);
        let z = m.home[side].get_or_insert((w.0, w.1, palm, 0.0));
        z.2 = z.2.max(palm); z.3 = 0.0;
        // من الكتف للرسغ حوالي ست أكف؛ مكان البداية ذراع مرفوعة ومثنية شوية
        let arm = 1.65; let one = arm / (5.8 * z.2);
        let out = if side == 0 { -1.0 } else { 1.0 };
        let d = (out * 0.75 + (w.0 - z.0) * one, -0.7 + (w.1 - z.1) * one);
        let (a, b) = Performer::reach(d, 1.0, side);
        (a, Some(b))
    }

    /// انحناء الكف عن الساعد (نقاط الخنصر والسبابة من نموذج الجسم).
    /// ومن نقاط الكف نفسها إذا انشافت: `fore` زاوية الساعد.
    fn wrist(r: &Raw, side: usize, hand: Option<&[[f32; 3]]>, fore: f32) -> Option<f32> {
        if let Some(h) = hand {
            let asp = r.aspect.unwrap_or(1.0).max(0.1);
            let d = wrap_angle((h[9][1] - h[0][1]).atan2(-(h[9][0] - h[0][0]) * asp) - fore);
            return Some((d.abs() - 0.15).max(0.0).min(1.1) * d.signum());
        }
        let p = r.pose.as_ref().filter(|p| p.len() >= 23)?;
        let asp = r.aspect.unwrap_or(1.0).max(0.1);
        let k = if side == 0 { [13, 15, 17, 19] } else { [14, 16, 18, 20] };
        if k.iter().any(|&i: &usize| p[i][2] < 0.6) { return None; }
        let at = |i: usize| (-p[i][0] * asp, p[i][1]);
        let (e, w, a, b) = (at(k[0]), at(k[1]), at(k[2]), at(k[3]));
        let h = ((a.0 + b.0) * 0.5 - w.0, (a.1 + b.1) * 0.5 - w.1);
        let f = (w.0 - e.0, w.1 - e.1);
        if h.0.hypot(h.1) < 0.12 * f.0.hypot(f.1) { return None; }
        let d = wrap_angle(h.1.atan2(h.0) - f.1.atan2(f.0));
        Some((d.abs() - 0.15).max(0.0).min(1.1) * d.signum())
    }

    /// قراءة خام ← وضعية الشخصية هاللحظة. `doc` المشروع كامل، `frame` الإطار الي يلحقه الأداء.
    pub fn step(&mut self, doc: &Document, frame: f32, r: &Raw) -> Live {
        let mut raw = understand(r);
        let faced = !r.shapes.is_empty();
        let dt = self.mem.last.map_or(1.0 / 30.0, |l| (r.t - l).clamp(1.0 / 240.0, 0.5));
        self.mem.last = Some(r.t);
        // صد هواي وانفقد الوجه: من خشمه وكتفيه، وإلا يبقى على آخر لفة بدل ما يرجع گدام
        if !faced && raw.yaw == 0.0 { raw.yaw = side_look(r).unwrap_or(if self.mem.calm[9].v.abs() > 0.3 { self.mem.calm[9].v } else { 0.0 }); }
        let mut a0 = calibrated(raw, &self.zero.unwrap_or_default(), faced);
        a0.yaw = a0.yaw.clamp(-1.2, 1.2);
        let a = a0;
        // الرمش والفم سريعات، الراس والحواجب أنعم
        const HZ: [(f32, f32); N] = [(9.0, 2.0), (9.0, 2.0), (8.0, 1.5), (4.0, 1.0), (3.0, 1.0), (2.5, 1.0), (2.5, 1.0), (3.5, 2.0), (3.5, 2.0), (1.6, 1.8), (1.6, 1.8), (1.6, 1.8), (1.2, 1.5)];
        let v = a.arr(); let mut o = [0.0; N];
        for i in 0..N { o[i] = self.mem.calm[i].step(v[i], dt, HZ[i].0, HZ[i].1); }
        let a = Act::from(o).stretch(self.gain);
        self.act = a;
        // الاستدارة: المراية تتقرر من لفة راسك، وبعدها كل شي ينحسب بوضع الرسم الأصلي
        let base = crate::anim::evaluate_keys(doc, frame);
        let m = self.puppet.side(doc, &base, a.yaw, dt, &mut self.mem);
        let (mirrored, a) = if m < 0.0 { (Some(r.mirrored()), a.mirrored()) } else { (None, a) };
        let r = mirrored.as_ref().unwrap_or(r);
        let p = &self.puppet;
        let mut out = Live { t: self.mem.last.unwrap_or(0.0), ..Default::default() };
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
            if !p.eyes.is_empty() { out.look = vec![(p.eyes.clone(), a.look_x, a.look_y)]; }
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
        let headed = faced || r.pose.as_ref().is_some_and(|p| p.len() >= 25 && p[7][2] > 0.5 && p[8][2] > 0.5);
        p.look(doc, m, &a, &mut out);
        if !faced && r.pose.is_none() && r.hands.is_empty() && self.mem.arm_seen == [0.0; 2] { return out; }

        // الجسم والراس فوق الحركة الموجودة بهالإطار
        let rest = crate::presets::base_world(doc);
        let mut turned = [false; 2]; // [يمين/يسار، فوگ/جوه]
        let full = self.mem.full(r, dt);
        if headed {
            const FULL: f32 = 0.62; // ~35 درجة لف = نهاية القرص
            for (k, v) in [(0usize, a.yaw), (1, -a.yaw), (2, a.pitch * 1.3), (3, -a.pitch * 1.3)] {
                let Some(t) = p.turn[k] else { continue };
                turned[k / 2] = true;
                let u = (v / FULL).clamp(0.0, 1.0);
                if u > 0.0 || !out.bones.iter().any(|b| b.0 == t.bone) { put(Way::Dial { bone: t.bone, angle: t.rest + (t.end - t.rest) * u }, &mut out); }
            }
            let deep = p.facing.as_ref().is_some_and(|f| matches!(f, crate::fx::Fx::Facing { head: Some(_), .. }));
            let nod = if turned[1] { 0.0 } else { -p.dir * a.pitch * if deep { 0.25 } else { 0.45 } };
            // شخصية بدون قرص لف: ميلان بسيط يعطي إحساس اللف بدل ما تجمد
            let sway = if p.turn[if a.yaw > 0.0 { 0 } else { 1 }].is_some() { 0.0 } else { a.yaw * if deep { 0.08 } else { 0.18 } };
            let roll = (a.roll + nod + sway).clamp(-0.7, 0.7);
            // الظهر مبيّن: ميلانه الحقيقي، والراس يبقى بزاويته بالصورة
            let (hv, cv) = match full.lean { Some(l) if p.chest.is_some() => (roll * 0.85 - l, l), _ => (roll * 0.85, roll * 0.15 + (a.lean * 0.9).clamp(-0.3, 0.3)) };
            for (id, v) in [(p.head, hv), (p.chest, cv)] {
                let Some(i) = id.and_then(|b| doc.bone_index(b)) else { continue };
                put(Way::Dial { bone: doc.bones[i].id, angle: base.locals[i].rot + v * crate::rig::turn_sign(doc, &rest, i) }, &mut out);
            }
            if faced { for (id, side) in &p.brow_bones {
                let Some(i) = doc.bone_index(*id) else { continue };
                let (dx, dy) = face::brow_move(doc, &rest, i, a.raise);
                let b = &doc.bones[i];
                out.bones.push((b.id, Channel::X, b.x + dx)); out.bones.push((b.id, Channel::Y, b.y + dy));
                put(Way::Dial { bone: b.id, angle: b.rot + side * 0.3 * a.tilt * crate::rig::turn_sign(doc, &rest, i) }, &mut out);
            } }
        }
        let mut l = base.locals.clone();
        for (id, ch, v) in &out.bones { if let (Some(i), Channel::Rot) = (doc.bone_index(*id), ch) { l[i].rot = *v; } }
        let mut moved: Vec<Id> = vec![];
        if full.k > 0.0 { p.stand_on(doc, &base.locals, &mut l, &full, &mut out, &mut moved); }
        // عرض الكتفين الحقيقي: لما تصد يصغر بالصورة، فنتذكر أكبر قيمة وتنزل ببطء
        let asp = r.aspect.unwrap_or(1.0).max(0.1);
        if r.bodied() { let q = r.pose.as_ref().unwrap(); let s = ((q[11][0] - q[12][0]) * asp).hypot(q[11][1] - q[12][1]).max(0.02); self.mem.span = s.max(self.mem.span * (-dt / 3.0).exp()); }
        let hs = hands_by_side(r, p, &mut self.mem, dt);
        if p.arms.iter().any(|x| x.is_some()) && (r.pose.is_some() || !r.hands.is_empty() || self.mem.arm_seen != [0.0; 2]) {
            for side in 0..2 {
                let Some(arm) = p.arms[side] else { continue };
                let Some(u) = doc.bone_index(arm.upper) else { continue };
                let hand = hs[side].map(|n| r.hands[n].as_slice());
                let got = if r.bodied() { Performer::arm_angles(r, side, self.mem.span, hand) } else { hand.map(|h| Performer::lone_arm(&mut self.mem, side, h, asp)) };
                // ذراع بعظمة وحدة: تأشر على كفك
                let got = got.map(|(a, b)| match (arm.fore, b) { (None, Some(b)) => ((a.sin() + b.sin()).atan2(a.cos() + b.cos()), None), _ => (a, b) });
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
                    moved.push(arm.upper);
                }
                if let (Some(f), Some(af)) = (fi, af) {
                    let w = crate::rig::world(doc, &l);
                    let e = w[f].apply(arm.tip.max(1.0), 0.0);
                    let cur = (e.1 - w[f].ty).atan2(e.0 - w[f].tx);
                    l[f].rot += wrap_angle(af - cur) * k * crate::rig::turn_sign(doc, &w, f);
                    put(Way::Dial { bone: doc.bones[f].id, angle: l[f].rot }, &mut out);
                    moved.push(doc.bones[f].id);
                    // الرسغ: انحناء كفك نسبة لساعدك
                    let bend = Performer::wrist(r, side, hand, af);
                    let c = &mut self.mem.hand[side];
                    if let Some(b) = bend { c.step(b, dt, 1.2, 0.6); } else if c.on { c.step(0.0, dt, 1.2, 0.6); }
                    if let Some(h) = arm.hand.and_then(|h| doc.bone_index(h)).filter(|_| c.on) {
                        l[h].rot = base.locals[h].rot + c.v * k * crate::rig::turn_sign(doc, &w, h);
                        put(Way::Dial { bone: doc.bones[h].id, angle: l[h].rot }, &mut out);
                    }
                }
            }
        }
        if p.hands.iter().any(|h| h.switch.is_some() || !h.bones.is_empty()) {
            let got = hs.map(|n| n.and_then(|n| crate::hands::fingers(&r.hands[n], asp)));
            for side in 0..2 {
                let (hand, m) = (&p.hands[side], &mut self.mem);
                let seen = &mut m.grip_seen[side];
                *seen = (*seen + if got[side].is_some() { dt * 6.0 } else { -dt * 2.0 }).clamp(0.0, 1.0);
                // اختفت إيدك من الصورة: ترجع لرسمتها الأصلية بعد نص ثانية
                if *seen <= 0.0 { m.curl[side] = Default::default(); m.grip[side] = None; continue; }
                let mut f = [0.0; 5];
                for i in 0..5 { f[i] = match got[side] { Some(g) => m.curl[side][i].step(g[i], dt, 3.0, 1.0), None => m.curl[side][i].v }; }
                if let Some((id, list)) = &hand.switch {
                    let (now, mut next, mut n) = m.grip[side].unwrap_or((u32::MAX, u32::MAX, 0));
                    let best = crate::hands::choose(list, &f, (now != u32::MAX).then_some(now));
                    // ثلاث قراءات نفس الشي حتى تتبدل الرسمة: وانت تفتح إيدك ما ترفرف بالنص
                    if best == next { n = n.saturating_add(1); } else { next = best; n = 1; }
                    let now = if now == u32::MAX || n >= 3 { best } else { now };
                    m.grip[side] = Some((now, next, n)); put(Way::Switch { id: *id, option: now }, &mut out);
                }
                for &(id, k, s) in &hand.bones {
                    let Some(i) = doc.bone_index(id) else { continue };
                    // مرسومة مفتوحة شوية: ننطويها بس، وما نعدلها أكثر من رسمتها
                    let bend = (1.0 - f[k]) * if k == 0 { 0.7 } else { 1.15 } * *seen;
                    put(Way::Dial { bone: id, angle: base.locals[i].rot + s * bend * crate::rig::turn_sign(doc, &rest, i) }, &mut out);
                }
            }
        }
        p.attach(doc, &l, &rest, &moved, &mut out);
        out
    }
}

/// بين وضعيتين: العظام والبؤبؤ ينتقلون بنعومة، والتبديل ياخذ الجديد.
/// `jump`: أقراص الفم (كل زاوية رسمة ثانية، فالنص بينهم شكل غلط).
pub fn blend(a: &Live, b: &Live, u: f32, jump: &std::collections::BTreeSet<Id>) -> Live {
    let mut o = b.clone(); let u = u.clamp(0.0, 1.0);
    for (id, c, v) in &mut o.bones { if jump.contains(id) { continue; } if let Some(x) = a.bones.iter().find(|x| x.0 == *id && x.1 == *c) { *v = x.2 + (*v - x.2) * u; } }
    for (x, y) in a.look.iter().zip(&mut o.look) { y.1 = x.1 + (y.1 - x.1) * u; y.2 = x.2 + (y.2 - x.2) * u; }
    o
}

/// لفة الراس لما الوجه ما ينقرا: مكان الخشم عن نص الكتفين.
fn side_look(r: &Raw) -> Option<f32> {
    if !r.bodied() || !r.sure(0) { return None; }
    let p = r.pose.as_ref()?;
    // الأذنين مبيّنات بترتيبهن: اللفة انقرت منهن
    if p[7][2] > 0.5 && p[8][2] > 0.5 && p[7][0] > p[8][0] + 0.005 { return None; }
    let asp = r.aspect.unwrap_or(1.0).max(0.1);
    let span = ((p[11][0] - p[12][0]) * asp).hypot(p[11][1] - p[12][1]).max(0.05);
    let off = -(p[0][0] - (p[11][0] + p[12][0]) * 0.5) * asp / span;
    // الخشم گدام الأذن الي مبيّنة: جهة أوضح من الكتفين
    let ear = [7, 8].iter().map(|&i: &usize| &p[i]).max_by(|a, b| a[2].total_cmp(&b[2]))?;
    let near = -(p[0][0] - ear[0]) * asp / span;
    let v = if near.abs() > 0.12 && near.signum() * off > -0.1 { near.signum() * 0.7 } else { off * 1.6 };
    (v.abs() > 0.2).then(|| v.clamp(-0.8, 0.8))
}

impl Puppet {
    /// المراية لهاللحظة (1 مثل الرسم .. -1 معكوسة). الشخصية المرسومة جانبية تنقلب لما تصد عكس وجهها، والگدامية تلف راسها بس.
    fn side(&self, doc: &Document, base: &crate::anim::Pose, yaw: f32, dt: f32, mem: &mut Memory) -> f32 {
        let Some(crate::fx::Fx::Facing { pivot, head, .. }) = &self.facing else { return 1.0 };
        let (mut v, home, mut away) = mem.side.unwrap_or_else(|| { let h = if crate::facing::at(doc, base, *pivot)[0] < 0.0 { -1.0 } else { 1.0 }; (h, h, false) });
        // عظمة موهو تلف الراس للجهتين، أو الوجه مرسوم گدامي: ماكو قلب
        let face = head.map_or(self.dir * 0.5, |h| h.off);
        let can = !(self.turn[0].is_some() && self.turn[1].is_some()) && face.abs() >= FRONT;
        let toward = yaw * face.signum() * home;
        if !can { away = false; } else if toward < -0.34 { away = true; } else if toward > -0.15 { away = false; }
        let to = if away { -home } else { home };
        let was = v;
        // لفة سريعة: خمس الثانية
        v += (to - v).clamp(-dt * 11.0, dt * 11.0);
        if was.signum() != v.signum() { mem.flip(); }
        mem.side = Some((v, home, away));
        v
    }

    /// قيم الاستدارة ولفة الملامح. `a` بوضع الرسم الأصلي.
    fn look(&self, doc: &Document, m: f32, a: &Act, out: &mut Live) {
        let Some(f @ crate::fx::Fx::Facing { pivot, head, .. }) = &self.facing else { return };
        if doc.bone(*pivot).is_none() { return; }
        out.facing.push(f.clone());
        out.bones.push((*pivot, Channel::Turn, m));
        let Some(h) = head else { return };
        // الوجه الي مرسوم مباوع لجهة: ملامحه قريبة من الحافة هناك، فتمشي أقل
        let room = |v: f32| if v * h.off > 0.0 { v * (1.0 - h.off.abs()).max(0.2) } else { v };
        let soft = |v: f32| v / (1.0 + v.abs().powi(3)).cbrt();
        let x = if self.turn[if a.yaw > 0.0 { 0 } else { 1 }].is_some() { 0.0 } else { room(soft(a.yaw / 0.6)) };
        let y = if self.turn[if a.pitch > 0.0 { 2 } else { 3 }].is_some() { 0.0 } else { -soft(a.pitch / 0.55) };
        out.bones.push((*pivot, Channel::LookX, x)); out.bones.push((*pivot, Channel::LookY, y));
    }
}
/// أقل من هالإزاحة الملامح بنص الوجه = شخصية مباوعة علينا.
const FRONT: f32 = 0.10;

/// كل إيد لجهتها: حسب رسغ الجسم الأقرب، وإلا الكتف، وإيد لحالها حسب اتجاه أصابعها (0 = يسارك = يسار الشاشة).
fn hands_by_side(r: &Raw, p: &Puppet, m: &mut Memory, dt: f32) -> [Option<usize>; 2] {
    let mut o = [None; 2];
    for h in &mut m.home { if let Some(x) = h { x.3 += dt; if x.3 > 1.5 { *h = None; } } }
    if r.hands.is_empty() { if m.home == [None; 2] { m.lone = None; } return o; }
    let asp = r.aspect.unwrap_or(1.0).max(0.1);
    if !r.bodied() {
        let x = |n: usize| -r.hands[n][0][0];
        if r.hands.len() >= 2 { o = if x(0) <= x(1) { [Some(0), Some(1)] } else { [Some(1), Some(0)] }; return o; }
        // ذراع وحدة بالشخصية: هي الي تتحرك
        let h = &r.hands[0];
        let s = match (p.arms[0].is_some(), p.arms[1].is_some()) {
            (true, false) => 0, (false, true) => 1,
            _ => *m.lone.get_or_insert_with(|| { let d = (-(h[9][0] - h[0][0]) * asp, h[9][1] - h[0][1]); let side = if d.0.abs() > 0.25 * d.1.abs() { d.0 } else { 0.5 - h[0][0] }; (side > 0.0) as usize }),
        };
        o[s] = Some(0);
        return o;
    }
    let q = r.pose.as_ref().unwrap();
    let size = ((q[11][0] - q[12][0]) * asp).hypot(q[11][1] - q[12][1]).max(m.span).max(0.05);
    let far = |n: usize, i: usize| ((r.hands[n][0][0] - q[i][0]) * asp).hypot(r.hands[n][0][1] - q[i][1]) / size;
    let mut all: Vec<(f32, usize, usize)> = (0..r.hands.len()).flat_map(|n| [0usize, 1].map(|s| (n, s))).filter(|&(_, s)| r.sure(15 + s)).map(|(n, s)| (far(n, 15 + s), s, n)).filter(|x| x.0 < 1.0)
        // الرسغ مو معروف: الكتف الأقرب، بشرط الذراع توصل
        .chain((0..r.hands.len()).flat_map(|n| [0usize, 1].map(|s| (n, s))).map(|(n, s)| (1.0 + far(n, 11 + s), s, n)).filter(|x| x.0 < 3.2)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, s, n) in all { if o[s].is_none() && !o.contains(&Some(n)) { o[s] = Some(n); } }
    o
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
    /// المبالغة (1 = بدون)
    #[serde(default)] pub gain: Option<f32>,
    /// لحظة بداية التسجيل بنفس ساعة القراءات (بدونها أول قراءة): الصورة والصوت يبقون سوه
    #[serde(default)] pub start: Option<f32>,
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
    let mut s: Vec<Raw> = a.samples.iter().filter(|r| r.t.is_finite()).cloned().map(Raw::clean).collect();
    let neutral = a.neutral.clone().map(Raw::clean);
    s.sort_by(|x, y| x.t.total_cmp(&y.t));
    if s.len() < 2 { return Err("التسجيل فاضي، ماكو قراءات".into()); }
    let fps = doc.fps.max(1) as f32;
    let from = a.from.max(0.0).round();
    let t0 = a.start.filter(|t| *t < s[s.len() - 1].t && (*t - s[0].t).abs() < 1.0).unwrap_or(s[0].t);
    let n = (((s[s.len() - 1].t - t0) * fps).round() as usize + 1).clamp(2, 60 * 60 * 10);
    let p = puppet_of(doc, who, from, a.body, a.only.as_deref())?;
    let parts = p.parts();
    let mut pf = Performer::new(p);
    pf.gain = a.gain.unwrap_or(1.0).clamp(0.3, 2.5);
    pf.zero = match &neutral { Some(r) if !r.shapes.is_empty() => Some(understand(r)), _ => { let k = s.partition_point(|r| r.t < t0 + 0.5).max(1); rest_of(&s[..k]) } };
    pf.stand(neutral.as_ref().and_then(|r| body(r)).as_ref().and_then(stand_of).or_else(|| { let k = s.partition_point(|r| r.t < t0 + 0.5).max(1); let mut v: Vec<Stand> = s[..k].iter().filter_map(|r| body(r).as_ref().and_then(stand_of)).collect(); v.sort_by(|a, b| a.leg.total_cmp(&b.leg)); (!v.is_empty()).then(|| v[v.len() / 2]) }));
    if doc.frames < from as u32 + n as u32 { doc.frames = from as u32 + n as u32; }
    // عظمة مقلوبة بنص المشهد (ملف موهو): الوضعية محسوبة على وضع الأساس، والي ما تتحرك من الكاميرا (مثل الرجلين بالنص فوق) تبقى على حركتها الأصلية
    let mut limbs: Vec<usize> = pf.puppet.arms.iter().flatten().flat_map(|a| [Some(a.upper), a.fore]).flatten().filter_map(|b| doc.bone_index(b)).collect();
    limbs.extend(pf.puppet.legs.iter().flat_map(|l| [Some(l.thigh), l.shin]).flatten());
    crate::presets::steady_sides(doc, &limbs, from, from + n as f32 - 1.0);
    let mut lives: Vec<Live> = Vec::with_capacity(n);
    let mut j = 0;
    for i in 0..n {
        let t = t0 + i as f32 / fps;
        while j + 2 < s.len() && s[j + 1].t <= t { j += 1; }
        let (x, y) = (&s[j], &s[j + 1]);
        let r = mix(x, y, ((t - x.t) / (y.t - x.t).max(1e-4)).clamp(0.0, 1.0), t);
        lives.push(pf.step(doc, from + i as f32, &r));
    }
    let snap = pf.puppet.mouth_dials();
    let (to, keys) = lay(doc, lives, from, &snap, Some(&pf.puppet), true, from > 0.0);
    Ok(Written { from: from as u32, to: to as u32, keys, parts })
}

/// يكتب سلسلة وضعيات كمفاتيح. `back` يرجع للي قبله بعد النهاية، و`soft` يدخل بنعومة من الوضعية الي قبله.
pub(crate) fn lay(doc: &mut Document, lives: Vec<Live>, from: f32, snap: &std::collections::BTreeSet<Id>, p: Option<&Puppet>, back: bool, soft: bool) -> (f32, usize) {
    let n = lives.len();
    if n == 0 { return (from, 0); }
    if doc.frames < from as u32 + n as u32 { doc.frames = from as u32 + n as u32; }
    let fps = doc.fps.max(1) as f32;
    let mut dials: BTreeMap<(Id, Channel), Vec<f32>> = BTreeMap::new();
    let mut sw: BTreeMap<Id, Vec<u32>> = BTreeMap::new();
    let used: std::collections::BTreeSet<Id> = lives.iter().flat_map(|l| l.bones.iter().map(|b| b.0)).collect();
    crate::presets::unroll(doc, |b| used.contains(&b));
    let mut look: Vec<(f32, f32)> = vec![];
    // الاستدارة تنحفظ بس إذا صارت فعلاً
    let turned = lives.iter().flat_map(|l| &l.bones).any(|b| match b.1 { Channel::Turn => b.2 < 0.999, Channel::LookX | Channel::LookY => b.2.abs() > 0.02, _ => false });
    let had = |d: &Document, b: Id| d.tracks.iter().any(|t| t.target == Target::Bone(b) && matches!(t.channel, Channel::Turn | Channel::LookX | Channel::LookY));
    if turned { if let Some(f) = lives.iter().find_map(|l| l.facing.first()) { crate::facing::ensure(doc, f.clone()); } }
    for (i, l) in lives.into_iter().enumerate() {
        for (b, c, v) in l.bones { let e = dials.entry((b, c)).or_default(); while e.len() < i { let f = e.last().copied().unwrap_or(v); e.push(f); } e.push(v); }
        for (id, o) in l.switches { let e = sw.entry(id).or_default(); while e.len() < i { let f = e.last().copied().unwrap_or(o); e.push(f); } e.push(o); }
        if let Some((_, x, y)) = l.look.into_iter().next() { while look.len() < i { let f = look.last().copied().unwrap_or((x, y)); look.push(f); } look.push((x, y)); }
    }
    let to = from + n as f32 - 1.0;
    let mut keys = 0;
    crate::presets::note_move(doc, from, to);
    let ease = (fps * 0.16).round().max(2.0);
    let last = doc.frames as f32 - 1.0;
    for ((b, c), mut v) in dials {
        while v.len() < n { v.push(*v.last().unwrap()); }
        let Some(bi) = doc.bone_index(b) else { continue };
        if !turned && matches!(c, Channel::Turn | Channel::LookX | Channel::LookY) && !had(doc, b) { continue; }
        let get = |d: &Document, f: f32| { let l = &crate::anim::evaluate_keys(d, f).locals[bi]; match c { Channel::X => l.x, Channel::Y => l.y, Channel::Turn | Channel::LookX | Channel::LookY => crate::facing::at(d, &crate::anim::evaluate_keys(d, f), b)[(c == Channel::LookX) as usize + 2 * (c == Channel::LookY) as usize], _ => l.rot } };
        let jump = snap.contains(&b);
        let end = (to + ease).min(last);
        let (first, after) = (get(doc, from), get(doc, end));
        let mut ks: Vec<(f32, f32, Interp)> = vec![];
        if jump {
            for i in 0..n { if i == 0 || (v[i] - v[i - 1]).abs() > 1e-5 { ks.push((from + i as f32, v[i], Interp::Step)); } }
        } else {
            // دخول ناعم من وضعها القديم
            for i in 0..(ease as usize).min(n) { let u = i as f32 / ease; let u = u * u * (3.0 - 2.0 * u); v[i] = first + (v[i] - first) * if soft { u } else { 1.0 }; }
            let tol = match c { Channel::Rot => 0.006, Channel::Turn | Channel::LookX | Channel::LookY => 0.012, _ => 0.25 };
            ks.extend(crate::import::sparse_keys(&v, tol).into_iter().map(|k| (from + k.frame, k.value, Interp::Linear)));
        }
        let after = if back { after } else { *v.last().unwrap() };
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
    if let Some(p) = p.filter(|_| look.len() > 1) {
        while look.len() < n { look.push(*look.last().unwrap()); }
        keys += crate::gaze::write_look(doc, &p.eyes, p.head, from, &look);
    }
    (to, keys)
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
