//! الفيزياء والمؤثرات الحية في نواة ريشة. كلها تُحسب من بيانات المشروع بشكل حتمي
//! (نفس الإطار = نفس النتيجة) فالمعاينة والتصدير متطابقان.
//!
//! - نابض (Spring): حركة ثانوية للذيل والشعر والأذن والملابس، تتأخر وترتد وتتأثر بالجاذبية والريح.
//! - نظر (LookAt): عظمة تتجه دائماً نحو عظمة هدف (عين، رأس، سلاح).
//! - نسخ دوران (CopyRot): عظمة تتبع دوران عظمة ثانية بنسبة.
//! - اهتزاز ناعم (Wiggle): حركة عشوائية ناعمة متكررة لأي قناة (تنفس، ارتجاف، طفو).
//! - تمطيط وانضغاط (Squash): تمدد كرتوني حسب سرعة العظمة مع حفظ الحجم.
//! - تثبيت IK (IkPin): سلسلة IK تلحق عظمة هدف كل إطار (تثبيت القدم على الأرض).
//! - جسيمات (Particles): مطر، ثلج، شرار، دخان، فقاعات، أوراق، قصاصات، نجوم، غبار، نار.
//! - اهتزاز الكاميرا (Shake) وعمق الطبقات (Parallax) مع الكاميرا المتحركة.
use crate::anim::{Local, Pose};
use crate::geom::{wrap_angle, Affine};
use crate::model::*;
use crate::rig;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn one() -> f32 { 1.0 }
fn zero(v: &f32) -> bool { *v == 0.0 }
fn half() -> f32 { 0.5 }
fn d_stiff() -> f32 { 0.18 }
fn d_damp() -> f32 { 0.22 }
fn d_freq() -> f32 { 0.6 }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Fx {
    Spring {
        #[serde(default)] id: Id,
        bone: Id,
        /// شدة الرجوع لوضع الحركة (0.01 رخو جداً .. 1 صلب).
        #[serde(default = "d_stiff")] stiffness: f32,
        /// التخميد (0 يرتد كثير .. 1 بدون ارتداد).
        #[serde(default = "d_damp")] damping: f32,
        /// الجاذبية (بكسل لكل إطار²، موجب = للأسفل).
        #[serde(default)] gravity: f32,
        /// قوة الريح الأفقية (تهب وتهدأ).
        #[serde(default)] wind: f32,
        #[serde(default = "one")] influence: f32,
        /// يصطدم بأطراف الشخصية: الثوب يندفع ويا الركبة، والشعر ما يعبر الوجه.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")] collide: bool,
    },
    /// هوا المشهد كله: كل النوابض (شعر، ملابس، أشجار) والجسيمات تحس بيه، والهبّة تعبر المشهد من جهة لجهة.
    Wind {
        #[serde(default)] id: Id,
        /// بالراديان: 0 لليمين.
        #[serde(default)] angle: f32,
        /// 1 نسمة، 3 ريح قوية.
        #[serde(default = "one")] force: f32,
        /// 0 ثابت .. 1 هبّات قوية.
        #[serde(default = "half")] gust: f32,
        /// من/إلى إطار (0,0 = طول المشهد)، يدخل ويطلع بنعومة.
        #[serde(default)] range: [f32; 2],
    },
    LookAt {
        #[serde(default)] id: Id,
        bone: Id,
        target: Id,
        /// زاوية إضافية بالراديان.
        #[serde(default)] offset: f32,
        #[serde(default = "one")] influence: f32,
        /// قيد متأخر: يتبع مكان الهدف قبل هالعدد من الإطارات.
        #[serde(default, skip_serializing_if = "zero")] delay: f32,
    },
    CopyRot {
        #[serde(default)] id: Id,
        bone: Id,
        source: Id,
        #[serde(default = "one")] factor: f32,
        #[serde(default)] offset: f32,
        #[serde(default, skip_serializing_if = "zero")] delay: f32,
    },
    /// مشغّل (Driver): قناة عظمة تتحكم بقناة عظمة ثانية: التغيير × factor + offset.
    Driver {
        #[serde(default)] id: Id,
        bone: Id,
        channel: Channel,
        source: Id,
        source_channel: Channel,
        #[serde(default = "one")] factor: f32,
        #[serde(default)] offset: f32,
    },
    /// يتمطط للهدف: يلف باتجاهه ويطول حتى رأسه يوصل له.
    StretchTo {
        #[serde(default)] id: Id,
        bone: Id,
        target: Id,
        #[serde(default = "one")] influence: f32,
    },
    /// ينسخ مكان عظمة ثانية (يلحقها) مع إزاحة.
    CopyLoc {
        #[serde(default)] id: Id,
        bone: Id,
        source: Id,
        #[serde(default)] dx: f32,
        #[serde(default)] dy: f32,
        #[serde(default = "one")] influence: f32,
        #[serde(default, skip_serializing_if = "zero")] delay: f32,
    },
    Wiggle {
        #[serde(default)] id: Id,
        bone: Id,
        #[serde(default = "rot_channel")] channel: Channel,
        /// السعة (راديان للدوران، بكسل للموقع، نسبة للحجم).
        amp: f32,
        /// عدد الدورات بالثانية.
        #[serde(default = "d_freq")] freq: f32,
        #[serde(default)] seed: u32,
    },
    Squash {
        #[serde(default)] id: Id,
        bone: Id,
        /// مقدار التمطيط لكل 10 بكسل/إطار سرعة.
        #[serde(default = "d_squash")] amount: f32,
    },
    IkPin {
        #[serde(default)] id: Id,
        chain: Id,
        target: Id,
        /// مفاتيح التبديل [إطار، 1 = IK و0 = FK]. فارغة = IK دائماً.
        #[serde(default, skip_serializing_if = "Vec::is_empty")] blend: Vec<[f32; 2]>,
        /// هدف القطب: عظمة تحدد جهة ثني المفصل.
        #[serde(default, skip_serializing_if = "Option::is_none")] pole: Option<Id>,
    },
    /// تثبيت طرف العظمة بمكان على المشهد من إطار لإطار (مسمار).
    Pin {
        #[serde(default)] id: Id,
        bone: Id,
        x: f32,
        y: f32,
        #[serde(default)] from: f32,
        #[serde(default)] to: f32,
    },
    /// استدارة الشخصية ولفة راسها (شوف facing.rs).
    Facing {
        #[serde(default)] id: Id,
        pivot: Id,
        /// قمم عظام الشخصية (كل قطعة منفصلة إلها قمة)
        tops: Vec<Id>,
        /// بُعد محور المراية عن عظمة المحور
        #[serde(default)] dx: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")] head: Option<crate::facing::HeadShape>,
    },
    /// العيون تتابع عظمة هدف: البؤبؤ يتحرك جوه بياض العين (شوف gaze.rs).
    Gaze {
        #[serde(default)] id: Id,
        target: Id,
        eyes: Vec<crate::gaze::Eye>,
        #[serde(default)] from: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")] to: Option<f32>,
        #[serde(default = "one")] influence: f32,
        /// العيون بنفس الاتجاه ومن مكان البؤبؤ المرسوم (نظرة مسجّلة من الكاميرا)، مو كل عين على نفس النقطة
        #[serde(default, skip_serializing_if = "std::ops::Not::not")] parallel: bool,
    },
    Shake {
        #[serde(default)] id: Id,
        from: f32,
        to: f32,
        /// بكسل.
        amp: f32,
        #[serde(default = "d_shake_freq")] freq: f32,
    },
    Parallax {
        #[serde(default)] id: Id,
        layer: Id,
        /// 0 = ثابت مع الشاشة (سماء بعيدة)، 1 = يتحرك مع الكاميرا تماماً، >1 قريب (مقدمة).
        depth: f32,
    },
    Particles(Particles),
}

fn rot_channel() -> Channel { Channel::Rot }
fn d_squash() -> f32 { 0.12 }
fn d_shake_freq() -> f32 { 12.0 }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Particles {
    #[serde(default)]
    pub id: Id,
    /// rain, snow, sparks, smoke, bubbles, leaves, confetti, stars, dust, fire
    pub preset: String,
    /// تُرسم مباشرة فوق هذه الطبقة (بدونها: فوق كل شيء).
    #[serde(default)]
    pub layer: Option<Id>,
    /// تخرج من رأس هذه العظمة بدل المستطيل.
    #[serde(default)]
    pub bone: Option<Id>,
    /// منطقة الانبعاث بإحداثيات المشهد.
    #[serde(default)]
    pub area: [f32; 4],
    /// عدد بالثانية (0 = حسب النوع).
    #[serde(default)]
    pub rate: f32,
    /// حجم مضروب (1 = الافتراضي).
    #[serde(default = "one")]
    pub size: f32,
    /// سرعة مضروبة.
    #[serde(default = "one")]
    pub speed: f32,
    /// لون بديل ARGB (0 = لون النوع).
    #[serde(default)]
    pub color: u32,
    #[serde(default)]
    pub seed: u32,
    /// من/إلى إطار (0,0 = طول المشهد).
    #[serde(default)]
    pub range: [f32; 2],
}

/// الكاميرا الأساسية للمشهد (تتحرك بمسارات Target::Camera: X، Y، Rot، Sx للتقريب).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Camera {
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "one")]
    pub zoom: f32,
    #[serde(default)]
    pub rot: f32,
}

impl Default for Camera {
    fn default() -> Self { Camera { x: 0.0, y: 0.0, zoom: 1.0, rot: 0.0 } }
}

impl Fx {
    pub fn id(&self) -> Id {
        match self {
            Fx::Spring { id, .. } | Fx::Driver { id, .. } | Fx::LookAt { id, .. } | Fx::StretchTo { id, .. } | Fx::CopyLoc { id, .. } | Fx::CopyRot { id, .. } | Fx::Wiggle { id, .. } | Fx::Squash { id, .. }
            | Fx::IkPin { id, .. } | Fx::Facing { id, .. } | Fx::Gaze { id, .. } | Fx::Shake { id, .. } | Fx::Parallax { id, .. } | Fx::Wind { id, .. } | Fx::Pin { id, .. } => *id,
            Fx::Particles(p) => p.id,
        }
    }
    pub fn set_id(&mut self, v: Id) {
        match self {
            Fx::Spring { id, .. } | Fx::Driver { id, .. } | Fx::LookAt { id, .. } | Fx::StretchTo { id, .. } | Fx::CopyLoc { id, .. } | Fx::CopyRot { id, .. } | Fx::Wiggle { id, .. } | Fx::Squash { id, .. }
            | Fx::IkPin { id, .. } | Fx::Gaze { id, .. } | Fx::Shake { id, .. } | Fx::Parallax { id, .. } | Fx::Facing { id, .. } | Fx::Wind { id, .. } | Fx::Pin { id, .. } => *id = v,
            Fx::Particles(p) => p.id = v,
        }
    }
    /// العظام التي يعتمد عليها المؤثر (للتحقق عند الحذف).
    pub fn bones(&self) -> Vec<Id> {
        match self {
            Fx::Spring { bone, .. } | Fx::Wiggle { bone, .. } | Fx::Squash { bone, .. } | Fx::Pin { bone, .. } => vec![*bone],
            Fx::LookAt { bone, target, .. } | Fx::StretchTo { bone, target, .. } => vec![*bone, *target],
            Fx::CopyLoc { bone, source, .. } | Fx::Driver { bone, source, .. } => vec![*bone, *source],
            Fx::CopyRot { bone, source, .. } => vec![*bone, *source],
            Fx::Gaze { target, .. } => vec![*target],
            Fx::IkPin { target, pole, .. } => std::iter::once(*target).chain(*pole).collect(),
            Fx::Facing { pivot, tops, head, .. } => std::iter::once(*pivot).chain(tops.iter().copied()).chain(head.map(|h| h.bone)).collect(),
            Fx::Particles(p) => p.bone.into_iter().collect(),
            _ => vec![],
        }
    }
    pub fn validate(&self, doc: &Document) -> Result<(), String> {
        for b in self.bones() {
            if doc.bone(b).is_none() {
                return Err("المؤثر مربوط بعظمة غير موجودة".into());
            }
        }
        match self {
            Fx::IkPin { chain, target, .. } => {
                let c = doc.ik_chains.iter().find(|c| c.id == *chain).ok_or("سلسلة IK غير موجودة")?;
                if c.bones.contains(target) {
                    return Err("الهدف لازم يكون خارج السلسلة".into());
                }
            }
            Fx::Parallax { layer, .. } if doc.layer(*layer).is_none() => return Err("الطبقة غير موجودة".into()),
            Fx::Particles(p) => {
                if !PRESETS.contains(&p.preset.as_str()) {
                    return Err(format!("نوع جسيمات غير معروف: {}", p.preset));
                }
                if let Some(l) = p.layer {
                    if doc.layer(l).is_none() {
                        return Err("الطبقة غير موجودة".into());
                    }
                }
            }
            Fx::LookAt { bone, target, .. } | Fx::CopyRot { bone, source: target, .. } | Fx::StretchTo { bone, target, .. } | Fx::CopyLoc { bone, source: target, .. } | Fx::Driver { bone, source: target, .. } if bone == target => {
                return Err("العظمة ما تكدر تتبع نفسها".into())
            }
            _ => {}
        }
        Ok(())
    }
}

pub const PRESETS: [&str; 10] = ["rain", "snow", "sparks", "smoke", "bubbles", "leaves", "confetti", "stars", "dust", "fire"];

// ---------------------------------------------------------------- ضجيج ناعم حتمي
fn hash01(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B).rotate_left(13);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

/// ضجيج ناعم في المدى تقريباً -1..1.
pub fn smooth_noise(t: f32, seed: u32) -> f32 {
    let p = |k: u32| hash01(seed, k) * std::f32::consts::TAU;
    let tau = std::f32::consts::TAU;
    0.6 * (t * tau + p(1)).sin() + 0.3 * (t * tau * 2.13 + p(2)).sin() + 0.1 * (t * tau * 3.71 + p(3)).sin()
}

// ---------------------------------------------------------------- المؤثرات اللحظية (بدون ذاكرة)
fn set_channel(l: &mut Local, ch: Channel, d: f32) {
    match ch {
        Channel::X => l.x += d,
        Channel::Y => l.y += d,
        Channel::Rot => l.rot += d,
        Channel::Sx => l.sx *= 1.0 + d,
        Channel::Sy => l.sy *= 1.0 + d,
        _ => {}
    }
}

/// يطبّق المؤثرات التي لا تحتاج تاريخ الحركة. `prev` وضع الإطار السابق (للتمطيط حسب السرعة).
fn apply_instant(doc: &Document, frame: f32, pose: &mut Pose, prev: Option<&Pose>) {
    let fps = doc.fps.max(1) as f32;
    for fx in &doc.fx {
        match fx {
            Fx::Wiggle { bone, channel, amp, freq, seed, .. } => {
                if let Some(i) = doc.bone_index(*bone) {
                    let v = amp * smooth_noise(frame / fps * freq, *seed ^ (*bone as u32));
                    set_channel(&mut pose.locals[i], *channel, v);
                }
            }
            Fx::Driver { bone, channel, source, source_channel, factor, offset, .. } => {
                if let (Some(i), Some(si)) = (doc.bone_index(*bone), doc.bone_index(*source)) {
                    let (l, r) = (&pose.locals[si], &doc.bones[si]);
                    let d = match source_channel {
                        Channel::X => l.x - r.x, Channel::Y => l.y - r.y, Channel::Rot => wrap_angle(l.rot - r.rot),
                        Channel::Sx => l.sx / r.sx.max(1e-4) - 1.0, Channel::Sy => l.sy / r.sy.max(1e-4) - 1.0, _ => 0.0,
                    };
                    set_channel(&mut pose.locals[i], *channel, d * factor + offset);
                }
            }
            Fx::CopyRot { bone, source, factor, offset, delay, .. } => {
                if let (Some(i), Some(s)) = (doc.bone_index(*bone), doc.bone_index(*source)) {
                    let rot = if *delay > 0.0 { past(doc, frame, *delay).locals[s].rot } else { pose.locals[s].rot };
                    let d = wrap_angle(rot - doc.bones[s].rot);
                    pose.locals[i].rot += d * factor + offset;
                }
            }
            _ => {}
        }
    }
    // المؤثرات المعتمدة على مواضع العالم بالترتيب المكتوب.
    for fx in &doc.fx {
        match fx {
            Fx::LookAt { bone, target, offset, influence, delay, .. } => {
                let (Some(i), Some(t)) = (doc.bone_index(*bone), doc.bone_index(*target)) else { continue };
                let w = rig::world_part(doc, &pose.locals, &[i, t]);
                let (ox, oy) = w[i].apply(0.0, 0.0);
                let (tx, ty) = if *delay > 0.0 { rig::world_part(doc, &past(doc, frame, *delay).locals, &[t])[t].apply(0.0, 0.0) } else { w[t].apply(0.0, 0.0) };
                if (tx - ox).hypot(ty - oy) < 1e-3 {
                    continue;
                }
                let want = (ty - oy).atan2(tx - ox) + offset;
                pose.locals[i].rot += rig::turn_sign(doc, &w, i) * wrap_angle(want - w[i].angle()) * influence.clamp(0.0, 1.0);
            }
            Fx::CopyLoc { bone, source, dx, dy, influence, delay, .. } => {
                let (Some(i), Some(t)) = (doc.bone_index(*bone), doc.bone_index(*source)) else { continue };
                let w = rig::world_part(doc, &pose.locals, &[i, t]);
                let (tx, ty) = if *delay > 0.0 { rig::world_part(doc, &past(doc, frame, *delay).locals, &[t])[t].apply(*dx, *dy) } else { w[t].apply(*dx, *dy) };
                let (px, py) = match doc.bones[i].parent.and_then(|p| doc.bone_index(p)) {
                    Some(pi) => w[pi].invert().map(|m| m.apply(tx, ty)).unwrap_or((tx, ty)),
                    None => (tx, ty),
                };
                let k = influence.clamp(0.0, 1.0);
                let l = &mut pose.locals[i];
                l.x += (px - l.x) * k; l.y += (py - l.y) * k;
            }
            Fx::StretchTo { bone, target, influence, .. } => {
                let (Some(i), Some(t)) = (doc.bone_index(*bone), doc.bone_index(*target)) else { continue };
                let w = rig::world_part(doc, &pose.locals, &[i, t]);
                let (ox, oy) = w[i].apply(0.0, 0.0);
                let (tx, ty) = w[t].apply(0.0, 0.0);
                let dist = (tx - ox).hypot(ty - oy);
                let (ex, ey) = w[i].apply(doc.bones[i].length, 0.0);
                let cur = (ex - ox).hypot(ey - oy);
                if dist < 1e-3 || cur < 1e-3 { continue; }
                let k = influence.clamp(0.0, 1.0);
                let want = (ty - oy).atan2(tx - ox);
                pose.locals[i].rot += rig::turn_sign(doc, &w, i) * wrap_angle(want - w[i].angle()) * k;
                pose.locals[i].sx *= 1.0 + (dist / cur - 1.0) * k;
            }
            Fx::IkPin { chain, target, blend, pole, .. } => {
                let k = blend_at(blend, frame);
                if k <= 0.0 { continue; }
                let Some(c) = doc.ik_chains.iter().find(|c| c.id == *chain) else { continue };
                let Some(t) = doc.bone_index(*target) else { continue };
                let idx: Vec<usize> = c.bones.iter().filter_map(|b| doc.bone_index(*b)).collect();
                if idx.len() < 2 {
                    continue;
                }
                let w = rig::world_part(doc, &pose.locals, &[t]);
                let (tx, ty) = w[t].apply(0.0, 0.0);
                let before: Vec<f32> = idx.iter().map(|&i| pose.locals[i].rot).collect();
                if idx.len() == 2 {
                    let mut bend = c.bend;
                    if let Some(p) = pole.and_then(|p| doc.bone_index(p)) {
                        // المفصل يميل لجهة هدف القطب
                        let w = rig::world_part(doc, &pose.locals, &[p, idx[0]]);
                        let (rx, ry) = w[idx[0]].apply(0.0, 0.0);
                        let (px, py) = w[p].apply(0.0, 0.0);
                        let side = (tx - rx) * (py - ry) - (ty - ry) * (px - rx);
                        if side.abs() > 1e-3 { bend = if side > 0.0 { -1.0 } else { 1.0 }; }
                    }
                    rig::solve_two_bone(doc, &mut pose.locals, idx[0], idx[1], tx, ty, bend);
                } else {
                    rig::solve_ccd(doc, &mut pose.locals, &idx, tx, ty, 12);
                }
                // مزج IK ويا FK
                if k < 1.0 { for (n, &i) in idx.iter().enumerate() { pose.locals[i].rot = before[n] + crate::geom::wrap_angle(pose.locals[i].rot - before[n]) * k; } }
            }
            Fx::Squash { bone, amount, .. } => {
                let (Some(i), Some(p)) = (doc.bone_index(*bone), prev) else { continue };
                let w0 = rig::world_part(doc, &p.locals, &[i]);
                let w1 = rig::world_part(doc, &pose.locals, &[i]);
                let (ax, ay) = w0[i].apply(0.0, 0.0);
                let (bx, by) = w1[i].apply(0.0, 0.0);
                let speed = (bx - ax).hypot(by - ay);
                let s = (1.0 + amount * speed / 10.0).clamp(0.6, 1.8);
                // التمدد على اتجاه الحركة تقريباً: نمدّ محور العظمة ونضغط العرضي بنفس النسبة (حفظ الحجم).
                let l = &mut pose.locals[i];
                l.sx *= s;
                l.sy /= s;
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- النوابض (محاكاة مخزنة)
#[derive(Clone, Copy, Default)]
struct SpringState {
    p: (f32, f32),
    v: (f32, f32),
}

struct SimCache {
    key: u64,
    /// حالة كل نابض بعد كل إطار صحيح محسوب.
    states: Vec<Vec<SpringState>>,
}

thread_local! {
    static CACHE: RefCell<Option<SimCache>> = const { RefCell::new(None) };
}

/// بصمة كل ما يؤثر على حركة العظام (بدون الرسوم). تنحسب كل إطار، فالمفاتيح تنقرا مباشرة بدون تحويلها لنص:
/// مشروع بـ50 ألف مفتاح كان ياخذ عشرات الملي بكل إطار.
fn sim_key(doc: &Document) -> u64 {
    let mut h = DefaultHasher::new();
    if let Ok(s) = serde_json::to_string(&(&doc.bones, &doc.fx, &doc.ik_chains, &doc.controllers, doc.fps)) { s.hash(&mut h); }
    for t in &doc.tracks {
        t.target.hash(&mut h);
        std::mem::discriminant(&t.channel).hash(&mut h);
        t.keys.len().hash(&mut h);
        // FNV سريع على البتات، والهاش الثقيل مرة وحدة لكل مسار
        let mut x = 0xcbf29ce484222325u64;
        let mut mix = |v: u32| x = (x ^ v as u64).wrapping_mul(0x100000001b3).rotate_left(23);
        for k in &t.keys {
            mix(k.frame.to_bits()); mix(k.value.to_bits());
            match k.interp {
                Interp::Linear => mix(1), Interp::Ease => mix(2), Interp::Step => mix(3),
                ref i => for b in format!("{i:?}").bytes() { mix(b as u32) },
            }
        }
        x.hash(&mut h);
    }
    h.finish()
}

/// نابض جاهز للحساب.
#[derive(Clone, Copy)]
struct Sp { i: usize, stiff: f32, damp: f32, grav: f32, wind: f32, infl: f32 }

/// طرف من الجسم يصطدم بيه نابض: (رقم النابض، بداية الطرف، نهايته بطوله، الجهة وأقل مسافة).
struct Wall { k: usize, bone: usize, len: f32, side: f32, min: f32 }

/// هوا المشهد عند نقطة بإطار: الهبّة موجة تمشي بجهة الهوا، فالأشجار تنحني وحدة ورا الثانية.
pub fn wind_at(doc: &Document, x: f32, y: f32, frame: f32) -> (f32, f32) {
    let mut o = (0.0, 0.0);
    for f in &doc.fx {
        let Fx::Wind { id, angle, force, gust, range } = f else { continue };
        let mut k = 1.0;
        if range[1] > range[0] {
            let e = doc.fps.max(1) as f32 * 0.6;
            k = ((frame - range[0]) / e).clamp(0.0, 1.0) * ((range[1] - frame) / e).clamp(0.0, 1.0);
            if k <= 0.0 { continue; }
        }
        let (s, c) = angle.sin_cos();
        let along = (x * c + y * s) / doc.width.max(1) as f32;
        let t = frame / doc.fps.max(1) as f32;
        let n = 0.65 * smooth_noise(t * 0.7 - along * 1.6 + 50.0, *id as u32 + 11) + 0.35 * smooth_noise(t * 2.3 - along * 4.0 + 90.0, *id as u32 + 12);
        let g = gust.clamp(0.0, 1.0);
        let v = force * k * (1.0 - 0.5 * g + g * 0.9 * n);
        o.0 += c * v; o.1 += s * v;
    }
    o
}

fn walls(doc: &Document, sp: &[Sp]) -> Vec<Wall> {
    let on: Vec<usize> = (0..sp.len()).filter(|&k| doc.fx.iter().any(|f| matches!(f, Fx::Spring { bone, collide: true, .. } if *bone == doc.bones[sp[k].i].id))).collect();
    if on.is_empty() { return vec![]; }
    let w = crate::presets::base_world(doc);
    let up = |mut i: usize| { let mut v = vec![i]; while let Some(p) = doc.bones[i].parent.and_then(|p| doc.bone_index(p)) { v.push(p); i = p; if v.len() > 512 { break; } } v };
    let soft: Vec<bool> = (0..doc.bones.len()).map(|i| up(i).iter().any(|a| sp.iter().any(|s| s.i == *a))).collect();
    let root = |i: usize| up(i).last().copied();
    let mut out = vec![];
    for k in on {
        let i = sp[k].i;
        let len = doc.bones[i].length.max(1.0);
        let (o, tip) = (w[i].apply(0.0, 0.0), w[i].apply(len, 0.0));
        let ln = (tip.0 - o.0).hypot(tip.1 - o.1).max(1.0);
        for (b, bn) in doc.bones.iter().enumerate() {
            if soft[b] || bn.length < 2.0 || root(b) != root(i) { continue; }
            let (a, c) = (w[b].apply(0.0, 0.0), w[b].apply(bn.length, 0.0));
            let l = (c.0 - a.0).hypot(c.1 - a.1);
            if l < ln * 0.15 { continue; }
            let (ux, uy) = ((c.0 - a.0) / l, (c.1 - a.1) / l);
            let (dx, dy) = (tip.0 - a.0, tip.1 - a.1);
            let (t, s) = ((dx * ux + dy * uy) / l, ux * dy - uy * dx);
            // الطرف لازم يكون جنبه بوضع الرسم، مو فوقه ولا بعيد عنه
            if !(-0.35..=1.35).contains(&t) || s.abs() < ln * 0.06 || s.abs() > ln * 1.6 { continue; }
            out.push(Wall { k, bone: b, len: bn.length, side: s.signum(), min: (s.abs() * 0.55).min(l * 0.35) });
        }
    }
    out
}

fn springs(doc: &Document) -> Vec<Sp> {
    let mut v: Vec<Sp> = doc
        .fx
        .iter()
        .filter_map(|f| match f {
            Fx::Spring { bone, stiffness, damping, gravity, wind, influence, .. } => doc
                .bone_index(*bone)
                .map(|i| Sp { i, stiff: stiffness.clamp(0.005, 1.0), damp: damping.clamp(0.0, 1.0), grav: *gravity, wind: *wind, infl: influence.clamp(0.0, 1.0) }),
            _ => None,
        })
        .collect();
    // الآباء قبل الأبناء حتى تنتقل الحركة على طول السلسلة.
    let depth = |mut i: usize| {
        let mut d = 0;
        while let Some(p) = doc.bones[i].parent.and_then(|p| doc.bone_index(p)) {
            i = p;
            d += 1;
            if d > 512 {
                break;
            }
        }
        d
    };
    v.sort_by_key(|s| depth(s.i));
    v
}

/// زاوية بحد أعلى ناعم: لحد نص الحد تبقى نفسها، وبعدها تقترب من الحد وما تعبره.
fn soft_limit(a: f32, max: f32) -> f32 {
    let half = max * 0.5;
    if a.abs() <= half { a } else { a.signum() * (half + half * ((a.abs() - half) / half).tanh()) }
}

/// خطوة نابض واحدة: تعدّل دوران العظام في `pose` وتحدّث الحالات.
fn step_springs(doc: &Document, sp: &[Sp], hit: &[Wall], windy: bool, frame: u32, pose: &mut Pose, st: &mut [SpringState], first: bool) {
    for (k, &Sp { i, stiff, damp, grav, wind, infl }) in sp.iter().enumerate() {
        let mut need = vec![i];
        need.extend(hit.iter().filter(|h| h.k == k).map(|h| h.bone));
        let w = rig::world_part(doc, &pose.locals, &need);
        let len = doc.bones[i].length.max(1.0);
        let o = w[i].apply(0.0, 0.0);
        let t = w[i].apply(len, 0.0);
        let s = &mut st[k];
        if first {
            *s = SpringState { p: t, v: (0.0, 0.0) };
            continue;
        }
        let gust = wind * (0.6 + 0.4 * smooth_noise(frame as f32 / 40.0, i as u32 + 7));
        let ax = (t.0 - s.p.0) * stiff + gust;
        let ay = (t.1 - s.p.1) * stiff + grav;
        // هوا المشهد حسب طول الجزء وليونته: الشجرة والشعرة يميلون بنفس النسبة
        let (ax, ay) = if windy { let a = wind_at(doc, t.0, t.1, frame as f32); let g = len * stiff * 0.28; (ax + a.0 * g, ay + a.1 * g) } else { (ax, ay) };
        s.v = ((s.v.0 + ax) * (1.0 - damp), (s.v.1 + ay) * (1.0 - damp));
        let mut p = (s.p.0 + s.v.0, s.p.1 + s.v.1);
        let (dx, dy) = (p.0 - o.0, p.1 - o.1);
        let d = dx.hypot(dy);
        if d > 1e-4 {
            p = (o.0 + dx / d * len, o.1 + dy / d * len);
        } else {
            p = t;
        }
        for h in hit.iter().filter(|h| h.k == k) {
            let (a, b) = (w[h.bone].apply(0.0, 0.0), w[h.bone].apply(h.len, 0.0));
            let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
            let (ux, uy) = ((b.0 - a.0) / l, (b.1 - a.1) / l);
            let (dx, dy) = (p.0 - a.0, p.1 - a.1);
            let (q, sd) = ((dx * ux + dy * uy) / l, (ux * dy - uy * dx) * h.side);
            if !(-0.1..=1.1).contains(&q) || sd >= h.min || sd < -l * 0.6 { continue; }
            let push = (h.min - sd) * h.side;
            let e = (p.0 - uy * push - o.0, p.1 + ux * push - o.1);
            let d = e.0.hypot(e.1).max(1e-3);
            let to = (o.0 + e.0 / d * len, o.1 + e.1 / d * len);
            // السرعة تموت عند الاصطدام حتى ما يرجف
            s.v = ((s.v.0 + to.0 - p.0) * 0.5, (s.v.1 + to.1 - p.1) * 0.5);
            p = to;
        }
        let want = (p.1 - o.1).atan2(p.0 - o.0);
        let cur = (t.1 - o.1).atan2(t.0 - o.0);
        // حد ناعم للانثناء: النطّة القوية تهز الشعر والأذن بس ما تقلبهم (وما تكشف الراس). الجاذبية والريح يحتاجون مدى أوسع.
        let swing = soft_limit(wrap_angle(want - cur), if grav == 0.0 && wind == 0.0 && !windy && hit.is_empty() { 0.4 } else { 2.6 });
        let (sn, cs) = (cur + swing).sin_cos();
        s.p = (o.0 + cs * len, o.1 + sn * len);
        pose.locals[i].rot += swing * infl * rig::turn_sign(doc, &w, i);
    }
}

/// وضع "أساسي" للإطار (مفاتيح + تحكم + مؤثرات لحظية) بدون النوابض.
fn base(doc: &Document, frame: f32, with_prev: bool) -> Pose {
    let mut p = crate::anim::evaluate_keys(doc, frame);
    let prev = if with_prev && frame >= 1.0 && has_squash(doc) { Some(base(doc, frame - 1.0, false)) } else { None };
    apply_instant(doc, frame, &mut p, prev.as_ref());
    p
}

fn has_squash(doc: &Document) -> bool {
    doc.fx.iter().any(|f| matches!(f, Fx::Squash { .. }))
}

/// يطبّق كل المؤثرات على وضع الإطار. يُستدعى من `anim::evaluate`.
pub fn apply(doc: &Document, frame: f32, pose: &mut Pose) {
    if doc.fx.is_empty() {
        return;
    }
    let prev = if frame >= 1.0 && has_squash(doc) { Some(base(doc, frame - 1.0, false)) } else { None };
    apply_instant(doc, frame, pose, prev.as_ref());
    let sp = springs(doc);
    if sp.is_empty() {
        pins(doc, frame, pose);
        return;
    }
    let target = frame.max(0.0).floor() as u32;
    let hit = walls(doc, &sp);
    let windy = doc.fx.iter().any(|f| matches!(f, Fx::Wind { .. }));
    if let Some(l) = &doc.live { swing_live(doc, l.t, &sp, &hit, windy, target, pose); return pins(doc, frame, pose); }
    let key = sim_key(doc);
    let states = CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().map_or(true, |s| s.key != key) {
            *c = Some(SimCache { key, states: vec![] });
        }
        let cache = c.as_mut().unwrap();
        while cache.states.len() as u32 <= target {
            let f = cache.states.len() as u32;
            let mut st = cache.states.last().cloned().unwrap_or_else(|| vec![SpringState::default(); sp.len()]);
            let mut p = base(doc, f as f32, true);
            if f == 0 && windy {
                // الهوا هاب من قبل أول إطار: الأشجار تبدي مايلة، مو تنطخ فجأة
                let l0 = p.locals.clone();
                for q in 0..40 { p.locals = l0.clone(); step_springs(doc, &sp, &hit, windy, 0, &mut p, &mut st, q == 0); }
            } else { step_springs(doc, &sp, &hit, windy, f, &mut p, &mut st, f == 0); }
            cache.states.push(st);
            if cache.states.len() > 20_000 {
                break;
            }
        }
        let i = (target as usize).min(cache.states.len() - 1);
        (cache.states[i].clone(), if i > 0 { Some(cache.states[i - 1].clone()) } else if windy { Some(cache.states[0].clone()) } else { None })
    });
    // نعيد تطبيق آخر خطوة على الوضع الحالي (قد يكون كسرياً) من الحالة السابقة.
    let (_, prev_st) = states;
    let mut st = prev_st.clone().unwrap_or_else(|| vec![SpringState::default(); sp.len()]);
    step_springs(doc, &sp, &hit, windy, target, pose, &mut st, prev_st.is_none());
    pins(doc, frame, pose);
}

/// الوضع قبل `delay` إطار (من المفاتيح) للقيود المتأخرة.
fn past(doc: &Document, frame: f32, delay: f32) -> Pose {
    crate::anim::evaluate_keys(doc, (frame - delay).max(0.0))
}

/// قيمة مزج IK/FK بالإطار (بين المفاتيح خطي).
pub fn blend_at(keys: &[[f32; 2]], frame: f32) -> f32 {
    let (Some(a), Some(b)) = (keys.first(), keys.last()) else { return 1.0 };
    if frame <= a[0] { return a[1]; }
    if frame >= b[0] { return b[1]; }
    let i = keys.partition_point(|k| k[0] <= frame).clamp(1, keys.len() - 1);
    let (a, b) = (keys[i - 1], keys[i]);
    a[1] + (b[1] - a[1]) * ((frame - a[0]) / (b[0] - a[0]).max(1e-6)).clamp(0.0, 1.0)
}

/// المسامير: آخر شي، حتى طرف العظمة يبقى بمكانه مهما تحرك الباقي.
fn pins(doc: &Document, frame: f32, pose: &mut Pose) {
    for f in &doc.fx {
        let Fx::Pin { bone, x, y, from, to, .. } = f else { continue };
        if frame < *from - 0.5 || (*to > *from && frame > *to + 0.5) { continue; }
        let Some(i) = doc.bone_index(*bone) else { continue };
        match doc.bones[i].parent.and_then(|p| doc.bone_index(p)) {
            Some(p) => { rig::solve_two_bone(doc, &mut pose.locals, p, i, *x, *y, 0.0); }
            None => {
                let w = rig::world_part(doc, &pose.locals, &[i]);
                let (tx, ty) = w[i].apply(doc.bones[i].length, 0.0);
                pose.locals[i].x += x - tx; pose.locals[i].y += y - ty;
            }
        }
    }
}

/// الأداء الحي: ماكو خط زمني نحاكيه من أوله، فالنوابض تمشي ويا الوقت الحقيقي بنفس خطوة المشروع (المعاينة نفس المكتوب).
struct Swing { t: f32, n: usize, bones: usize, prev: Vec<SpringState>, now: Vec<SpringState> }
thread_local! { static LIVE: RefCell<Option<Swing>> = const { RefCell::new(None) }; }
fn swing_live(doc: &Document, t: f32, sp: &[Sp], hit: &[Wall], windy: bool, frame: u32, pose: &mut Pose) {
    let dt = 1.0 / doc.fps.max(1) as f32;
    LIVE.with(|c| {
        let mut c = c.borrow_mut();
        let ok = c.as_ref().is_some_and(|s| s.n == sp.len() && s.bones == doc.bones.len() && t >= s.t - 0.001 && t - s.t < 1.0);
        if !ok {
            let mut st = vec![SpringState::default(); sp.len()];
            step_springs(doc, sp, hit, windy, frame, &mut pose.clone(), &mut st, true);
            *c = Some(Swing { t, n: sp.len(), bones: doc.bones.len(), prev: st.clone(), now: st });
        }
        let s = c.as_mut().unwrap();
        while t - s.t >= dt - 1e-4 {
            s.t += dt; s.prev = s.now.clone();
            step_springs(doc, sp, hit, windy, frame, &mut pose.clone(), &mut s.now, false);
        }
        let mut st = s.prev.clone();
        step_springs(doc, sp, hit, windy, frame, pose, &mut st, false);
    });
}

// ---------------------------------------------------------------- الكاميرا والعمق
/// وضع الكاميرا عند الإطار مع الاهتزاز: (x, y, zoom, rot).
pub fn camera_at(doc: &Document, pose: &Pose, frame: f32) -> [f32; 4] {
    let mut c = pose.camera;
    for fx in &doc.fx {
        if let Fx::Shake { from, to, amp, freq, id } = fx {
            if frame >= *from && frame <= *to && to > from {
                let k = 1.0 - (frame - from) / (to - from);
                let t = frame / doc.fps.max(1) as f32 * freq;
                c[0] += amp * k * smooth_noise(t, *id as u32 * 3 + 1);
                c[1] += amp * k * smooth_noise(t, *id as u32 * 3 + 2);
                c[3] += amp * k * 0.002 * smooth_noise(t, *id as u32 * 3 + 3);
            }
        }
    }
    c
}

pub fn depth_of(doc: &Document, layer: Id) -> f32 {
    doc.fx
        .iter()
        .find_map(|f| match f {
            Fx::Parallax { layer: l, depth, .. } if *l == layer => Some(*depth),
            _ => None,
        })
        .unwrap_or(1.0)
}

/// مصفوفة العرض لطبقة بعمق معين، أو None إذا الكاميرا ثابتة.
/// البعد البؤري للكاميرا ثلاثية الأبعاد (بكسل): عرض المشهد × 1.2 ≈ عدسة 45°.
pub fn focal(doc: &Document) -> f32 { doc.width.max(doc.height) as f32 * 1.2 }

/// كاميرا ثلاثية الأبعاد بسيطة (pinhole): كل طبقة مستوى موازي للشاشة على عمق z3d، والكاميرا تقرب/تبعد بـcamera_z.
/// الشاشة = المركز + تكبير × s × (النقطة − المركز − إزاحة الكاميرا)، و s = F / (F + z − cz).
pub fn view_matrix_3d(doc: &Document, cam: [f32; 4], cam_z: f32, depth: f32, z: f32) -> Option<Affine> {
    if z == 0.0 && cam_z == 0.0 { return view_matrix(doc, cam, depth); }
    // طبقة عمقها محدد كنسبة (بدون z): نفس العمق الحقيقي f/(f+z) = depth، ومعوّضة الحجم، فالمشهد الواگف ما يتغير
    if z == 0.0 && depth != 1.0 {
        let k = depth_zoom(doc, cam_z, depth);
        let (cx, cy) = (doc.width as f32 / 2.0, doc.height as f32 / 2.0);
        let v = view_matrix(doc, cam, depth).unwrap_or_default();
        return Some(Affine::translate(cx, cy).mul(&Affine::scale(k, k)).mul(&Affine::translate(-cx, -cy)).mul(&v));
    }
    let [x, y, zoom, rot] = cam;
    let f = focal(doc);
    let d = (f + z - cam_z).max(f * 0.02);
    let s = f / d;
    let (cx, cy) = (doc.width as f32 / 2.0, doc.height as f32 / 2.0);
    let k = (zoom * s).max(0.01);
    Some(Affine::translate(cx, cy).mul(&Affine::rotate(-rot)).mul(&Affine::scale(k, k)).mul(&Affine::translate(-cx - x, -cy - y)))
}

/// تكبير طبقة بعمق نسبي لما الكاميرا تتقدم: السما (0) ما تتغير، والقريب يكبر أسرع.
fn depth_zoom(doc: &Document, cam_z: f32, depth: f32) -> f32 {
    if depth <= 0.0 { return 1.0; }
    let f = focal(doc); let far = f / depth;
    far / (far - cam_z).max(far * 0.02)
}

/// مقدمة عبرتها الكاميرا: ما تنرسم.
pub fn passed(doc: &Document, cam_z: f32, depth: f32, z: f32) -> bool { behind_camera(doc, cam_z, z) || z == 0.0 && depth > 1.0 && cam_z > 0.0 && focal(doc) / depth - cam_z < focal(doc) * 0.12 }

/// الطبقة صارت ورا الكاميرا أو لاصقة بيها (ما تنرسم).
pub fn behind_camera(doc: &Document, cam_z: f32, z: f32) -> bool { (z != 0.0 || cam_z != 0.0) && focal(doc) + z - cam_z < focal(doc) * 0.02 }

pub fn view_matrix(doc: &Document, cam: [f32; 4], depth: f32) -> Option<Affine> {
    let [x, y, zoom, rot] = cam;
    if x == 0.0 && y == 0.0 && (zoom - 1.0).abs() < 1e-6 && rot == 0.0 {
        return None;
    }
    let (cx, cy) = (doc.width as f32 / 2.0, doc.height as f32 / 2.0);
    let z = (1.0 + (zoom - 1.0) * depth).max(0.05);
    Some(
        Affine::translate(cx, cy)
            .mul(&Affine::rotate(-rot * depth.min(1.0)))
            .mul(&Affine::scale(z, z))
            .mul(&Affine::translate(-cx - x * depth, -cy - y * depth)),
    )
}

// ---------------------------------------------------------------- الجسيمات (تحليلية، بدون حالة)
struct Look {
    rate: f32,
    life: f32,
    vx: (f32, f32),
    vy: (f32, f32),
    grav: f32,
    size: (f32, f32),
    colors: &'static [u32],
    shape: u8, // 0 دائرة، 1 خط مطر، 2 ورقة، 3 قصاصة، 4 نجمة
    fade: bool,
    grow: f32,
    sway: f32,
}

fn look(p: &str) -> Look {
    match p {
        "rain" => Look { rate: 90.0, life: 1.4, vx: (-1.5, -0.5), vy: (18.0, 24.0), grav: 0.0, size: (1.6, 2.4), colors: &[0xCC9EC9E8, 0xB0B8D8F0], shape: 1, fade: false, grow: 0.0, sway: 0.0 },
        "snow" => Look { rate: 30.0, life: 6.0, vx: (-0.4, 0.4), vy: (1.0, 2.2), grav: 0.0, size: (2.5, 6.0), colors: &[0xF0FFFFFF, 0xE0EEF4FF], shape: 0, fade: false, grow: 0.0, sway: 1.2 },
        "sparks" => Look { rate: 60.0, life: 0.9, vx: (-6.0, 6.0), vy: (-9.0, -3.0), grav: 0.5, size: (1.5, 3.0), colors: &[0xFFFFE066, 0xFFFFA020, 0xFFFF6020], shape: 0, fade: true, grow: -0.6, sway: 0.0 },
        "smoke" => Look { rate: 12.0, life: 3.5, vx: (-0.4, 0.4), vy: (-1.6, -0.8), grav: 0.0, size: (10.0, 18.0), colors: &[0x70909090, 0x60B0B0B0], shape: 0, fade: true, grow: 2.2, sway: 0.6 },
        "bubbles" => Look { rate: 8.0, life: 4.0, vx: (-0.3, 0.3), vy: (-2.2, -1.2), grav: 0.0, size: (4.0, 10.0), colors: &[0x80BFE8FF, 0x70D8F2FF], shape: 0, fade: false, grow: 0.3, sway: 0.9 },
        "leaves" => Look { rate: 5.0, life: 7.0, vx: (0.6, 2.0), vy: (1.0, 2.0), grav: 0.0, size: (7.0, 11.0), colors: &[0xFFD98A2B, 0xFFC0562A, 0xFF8FA83A, 0xFFE0B040], shape: 2, fade: false, grow: 0.0, sway: 2.5 },
        "confetti" => Look { rate: 40.0, life: 4.0, vx: (-2.5, 2.5), vy: (1.5, 3.5), grav: 0.0, size: (4.0, 7.0), colors: &[0xFFFF4D6D, 0xFFFFC93C, 0xFF4CC9F0, 0xFF7BD389, 0xFFB388EB], shape: 3, fade: false, grow: 0.0, sway: 1.5 },
        "stars" => Look { rate: 6.0, life: 2.5, vx: (-0.2, 0.2), vy: (-0.2, 0.2), grav: 0.0, size: (3.0, 7.0), colors: &[0xFFFFF6C0, 0xFFFFFFFF], shape: 4, fade: true, grow: 0.0, sway: 0.0 },
        "dust" => Look { rate: 14.0, life: 1.6, vx: (-2.0, 2.0), vy: (-1.4, -0.2), grav: 0.05, size: (4.0, 9.0), colors: &[0x90C8B090, 0x80B09878], shape: 0, fade: true, grow: 1.5, sway: 0.0 },
        _ /* fire */ => Look { rate: 40.0, life: 0.9, vx: (-0.6, 0.6), vy: (-4.5, -2.5), grav: -0.05, size: (6.0, 12.0), colors: &[0xE0FFD23F, 0xD0FF8A1F, 0xB0F0401A], shape: 0, fade: true, grow: -0.7, sway: 0.8 },
    }
}

fn lerp(r: (f32, f32), t: f32) -> f32 { r.0 + (r.1 - r.0) * t }

/// مضلعات الجسيمات لإطار: (لون، شفافية، نقاط).
pub fn particle_polys(doc: &Document, pose_world: &[Affine], p: &Particles, frame: f32) -> Vec<(u32, f32, Vec<(f32, f32)>)> {
    let lk = look(&p.preset);
    let fps = doc.fps.max(1) as f32;
    let (start, end) = if p.range[1] > p.range[0] { (p.range[0], p.range[1]) } else { (0.0, f32::MAX) };
    if frame < start {
        return vec![];
    }
    let rate = if p.rate > 0.0 { p.rate } else { lk.rate };
    let life_f = lk.life * fps;
    let per_frame = rate / fps;
    // نبدأ بالمشهد ممتلئ (للمطر والثلج) حتى ما يبين فراغ أول ثانية.
    let warm = if matches!(p.preset.as_str(), "rain" | "snow" | "leaves" | "bubbles" | "stars" | "confetti") { life_f } else { 0.0 };
    let t_now = frame - start + warm;
    let first = ((t_now - life_f) * per_frame).floor().max(0.0) as i64;
    let last = (t_now * per_frame).floor() as i64;
    let last_emit = if end == f32::MAX { last } else { (((end - start + warm) * per_frame).floor() as i64).min(last) };
    let area = if p.area[2] > 0.0 && p.area[3] >= 0.0 { p.area } else {
        match p.preset.as_str() {
            "rain" | "snow" | "leaves" | "confetti" => [-60.0, -40.0, doc.width as f32 + 120.0, 10.0],
            "stars" => [0.0, 0.0, doc.width as f32, doc.height as f32 * 0.5],
            _ => [doc.width as f32 / 2.0 - 20.0, doc.height as f32 * 0.8, 40.0, 10.0],
        }
    };
    let origin = p.bone.and_then(|b| doc.bone_index(b)).map(|i| pose_world[i].apply(doc.bones[i].length, 0.0));
    // الهوا يسحب الخفيف (دخان، ثلج، ورق) أكثر من المطر والشرر
    let drag = match p.preset.as_str() { "smoke" | "dust" | "snow" => 2.2, "leaves" | "confetti" | "bubbles" => 2.8, "rain" => 3.5, "stars" => 0.0, _ => 1.0 };
    let w = wind_at(doc, doc.width as f32 * 0.5, doc.height as f32 * 0.5, frame);
    let blow = if w == (0.0, 0.0) { (0.0, 0.0) } else {
        let (mut x, mut y) = (0.0, 0.0);
        for f in &doc.fx { if let Fx::Wind { angle, force, .. } = f { x += angle.cos() * force; y += angle.sin() * force; } }
        (x * drag, y * drag)
    };
    let mut out = vec![];
    let n = (last_emit - first + 1).clamp(0, 3000);
    for k in 0..n {
        let idx = (first + k) as u32;
        let born = idx as f32 / per_frame;
        let age = t_now - born;
        if age < 0.0 || age > life_f {
            continue;
        }
        let r = |j: u32| hash01(p.seed.wrapping_mul(31).wrapping_add(j), idx);
        let (x0, y0) = match origin {
            Some((ox, oy)) => (ox + (r(1) - 0.5) * area[2].min(40.0), oy + (r(2) - 0.5) * area[3].min(20.0)),
            None => (area[0] + r(1) * area[2], area[1] + r(2) * area[3]),
        };
        let vx = lerp(lk.vx, r(3)) * p.speed + blow.0;
        let vy = lerp(lk.vy, r(4)) * p.speed + blow.1;
        let sway = lk.sway * (age / fps * 2.0 + r(5) * 6.28).sin() * 6.0;
        let x = x0 + vx * age + sway;
        let y = y0 + vy * age + 0.5 * lk.grav * age * age;
        let life_t = age / life_f;
        let mut size = lerp(lk.size, r(6)) * p.size * (1.0 + lk.grow * life_t).max(0.05);
        if size < 0.2 {
            size = 0.2;
        }
        let alpha = if lk.fade { (1.0 - life_t).clamp(0.0, 1.0) } else { (life_t * 8.0).min(1.0) * ((1.0 - life_t) * 8.0).min(1.0) };
        let color = if p.color != 0 { p.color } else { lk.colors[(r(7) * lk.colors.len() as f32) as usize % lk.colors.len()] };
        let spin = r(8) * 6.28 + age * (r(9) - 0.5) * 0.3;
        let pts: Vec<(f32, f32)> = match lk.shape {
            1 => {
                let (dx, dy) = (vx, vy);
                let l = dx.hypot(dy).max(1e-3);
                let (ux, uy) = (dx / l, dy / l);
                let (nx, ny) = (-uy * size * 0.5, ux * size * 0.5);
                let len = 14.0 * p.size;
                vec![(x + nx, y + ny), (x - nx, y - ny), (x - nx - ux * len, y - ny - uy * len), (x + nx - ux * len, y + ny - uy * len)]
            }
            2 => (0..10).map(|j| {
                let a = j as f32 / 10.0 * 6.28;
                let (lx, ly) = (a.cos() * size, a.sin() * size * 0.45);
                (x + lx * spin.cos() - ly * spin.sin(), y + lx * spin.sin() + ly * spin.cos())
            }).collect(),
            3 => {
                let (w, h) = (size, size * 0.5 * (age * 0.2 + r(10) * 6.0).cos().abs().max(0.15));
                [(-w, -h), (w, -h), (w, h), (-w, h)].iter().map(|(lx, ly)| (x + lx * spin.cos() - ly * spin.sin(), y + lx * spin.sin() + ly * spin.cos())).collect()
            }
            4 => {
                let tw = 0.6 + 0.4 * (age * 0.4 + r(11) * 6.0).sin();
                (0..8).map(|j| {
                    let a = j as f32 / 8.0 * 6.28;
                    let rr = if j % 2 == 0 { size * tw } else { size * 0.3 * tw };
                    (x + a.cos() * rr, y + a.sin() * rr)
                }).collect()
            }
            _ => (0..10).map(|j| {
                let a = j as f32 / 10.0 * 6.28;
                (x + a.cos() * size, y + a.sin() * size)
            }).collect(),
        };
        out.push((color, alpha, pts));
    }
    out
}

/// يقترح إعدادات نابض مناسبة حسب جزء الجسم.
pub fn spring_preset(part: &str) -> (f32, f32, f32) {
    match part {
        p if p.contains("tail") || p.contains("ذيل") => (0.12, 0.16, 0.6),
        p if p.contains("ear") || p.contains("اذن") || p.contains("أذن") => (0.25, 0.25, 0.3),
        p if p.contains("hair") || p.contains("شعر") => (0.15, 0.2, 0.8),
        p if p.contains("cloth") || p.contains("cape") || p.contains("ملابس") || p.contains("عباية") => (0.1, 0.18, 1.0),
        _ => (d_stiff(), d_damp(), 0.4),
    }
}
