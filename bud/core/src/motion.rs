//! الحركة المتقدمة: طبقات NLA، دورات المشي والركض، الحركة الثانوية، ملفات BVH ونقل الحركة،
//! العضلات، تعابير الوجه، وفحص الهيكل.
use crate::affine::M;
use crate::anim::{Action, Target};
use crate::armature::Shape;
use crate::math::*;
use crate::mesh::Mesh;
use crate::rig::{self, Bone, Pose};
use crate::scene::Scene;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// شريط على مسار NLA
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Strip {
    pub action: usize,
    pub start: f32,
    pub repeat: f32,
    pub speed: f32,
    pub weight: f32,
    /// يضاف فوق الي قبله (مو يبدله)
    pub add: bool,
    pub on: bool,
}

impl Default for Strip {
    fn default() -> Strip {
        Strip { action: 0, start: 0.0, repeat: 1.0, speed: 1.0, weight: 1.0, add: false, on: true }
    }
}

/// عضلة: تنتفخ لما ينطوي المفصل
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Muscle {
    /// العظم الي انثناؤه يشغل العضلة
    pub bone: String,
    pub center: V3,
    pub radius: f32,
    pub amount: f32,
    /// انزلاق الجلد على طول العظم
    pub slide: f32,
}

fn length_of(a: &Action) -> f32 {
    a.channels.iter().filter_map(|c| c.keys.last()).map(|k| k.t).fold(0.0, f32::max)
}

/// دوران العظم حول محور بالعالم (من وضع الراحة) كزوايا الوضعية
pub fn world_turn(b: &Bone, axis: V3, angle: f32) -> V3 {
    let r = M { t: [0.0; 3], ..rig::rest(b) };
    let local = norm(r.inverse().dir(axis));
    M::trs([0.0; 3], [0.0; 3], [1.0; 3]).turned(local, angle).euler()
}

impl Scene {
    /// يحسب وضعية العظام من طبقات NLA بالإطار t
    pub(crate) fn animate_strips(&mut self, t: f32) {
        let n = self.rig.bones.len();
        let mut out = vec![Pose::default(); n];
        for s in self.rig.strips.clone() {
            let Some(a) = self.rig.actions.get(s.action) else { continue };
            let len = length_of(a);
            let local = (t - s.start) * s.speed.max(0.01);
            if !s.on || local < 0.0 || len <= 0.0 {
                continue;
            }
            let end = len * s.repeat.max(0.01);
            let at = if local >= end { len * (s.repeat.fract().max(if s.repeat.fract() == 0.0 { 1.0 } else { 0.0 })) } else { local % len };
            let w = s.weight.clamp(0.0, 1.0);
            for c in &a.channels {
                let k = c.target;
                if k.kind != 0 || k.prop >= 9 || k.id as usize >= n {
                    continue;
                }
                let Some(v) = a.value(k, at, 0) else { continue };
                let rest = if k.prop >= 6 { 1.0 } else { 0.0 };
                let p = &mut out[k.id as usize];
                let old = p.get(k.prop);
                p.set(k.prop, if s.add { old + (v - rest) * w } else { old + (v - old) * w });
            }
        }
        self.rig.pose = out;
    }

    fn find_bone(&self, names: &[&str]) -> Option<usize> {
        names.iter().find_map(|n| self.rig.bones.iter().position(|b| b.name == *n))
    }

    fn key_rot(&mut self, action: usize, bone: usize, t: f32, axis: V3, angle: f32) {
        let rot = world_turn(&self.rig.bones[bone], axis, angle);
        for (i, v) in rot.into_iter().enumerate() {
            self.rig.actions[action].channel(Target { kind: 0, id: bone as u32, prop: 3 + i as u8 }).set(t, v);
        }
    }

    /// إزاحة بالعالم تتحول لمحاور العظم
    fn key_loc(&mut self, action: usize, bone: usize, t: f32, world: V3) {
        let r = M { t: [0.0; 3], ..rig::rest(&self.rig.bones[bone]) };
        let local = r.inverse().dir(world);
        for (i, v) in local.into_iter().enumerate() {
            self.rig.actions[action].channel(Target { kind: 0, id: bone as u32, prop: i as u8 }).set(t, v);
        }
    }

    fn new_action(&mut self, name: &str) -> usize {
        let count = self.rig.actions.iter().filter(|a| a.name.starts_with(name)).count();
        let name = if count == 0 { name.to_string() } else { format!("{name} {}", count + 1) };
        self.rig.actions.push(Action::new(name));
        self.rig.action = self.rig.actions.len() - 1;
        self.rig.action
    }

    /// دورة حركة على الهيكل البشري: 0 مشي، 1 ركض، 2 قفز، 3 سقوط، 4 وقوف وتنفس، 5 تلويح
    /// stride = مسافة الخطوتين، travel = يتقدم بالعالم
    fn cycle(&mut self, kind: u32, stride: f32, travel: bool) -> bool {
        const NAMES: [&str; 6] = ["مشي", "ركض", "قفز", "سقوط", "وقوف", "تلويح"];
        let hips = self.find_bone(&["الحوض"]);
        let pair = |s: &Scene, n: &str| [s.find_bone(&[&format!("{n} يمين")]), s.find_bone(&[&format!("{n} يسار")])];
        let thigh = pair(self, "الفخذ");
        let shin = pair(self, "الساق");
        let foot = pair(self, "القدم");
        let upper = pair(self, "العضد");
        let fore = pair(self, "الساعد");
        let chest = self.find_bone(&["الصدر", "العمود"]);
        let head = self.find_bone(&["الراس"]);
        if thigh.iter().all(Option::is_none) && upper.iter().all(Option::is_none) {
            return false;
        }
        let kind = kind.min(5);
        let frames: u32 = [24, 16, 36, 30, 48, 24][kind as usize];
        let act = self.new_action(NAMES[kind as usize]);
        let height = hips.map_or(1.0, |h| self.rig.bones[h].head[1].abs().max(0.4));
        let x = [1.0, 0.0, 0.0];
        let side = [1.0f32, -1.0];
        // ينزل الذراع من وضع التصميم إلى جنب الجسم
        let hang = |s: &Scene, i: usize| -> f32 {
            upper[i].map_or(0.0, |u| {
                let b = &s.rig.bones[u];
                let d = sub(b.tail, b.head);
                d[0].atan2(-d[1]) * 0.8
            })
        };
        let down = [hang(self, 0), hang(self, 1)];
        for f in (0..=frames).step_by(2) {
            let t = f as f32;
            let p = t / frames as f32;
            let w = p * TAU;
            let smooth = |a: f32, b: f32| {
                let k = ((p - a) / (b - a)).clamp(0.0, 1.0);
                k * k * (3.0 - 2.0 * k)
            };
            for i in 0..2 {
                let s = side[i];
                // زاوية الفخذ (سالب = للأمام)، الركبة، الذراع، المرفق
                let (hip, knee, arm, elbow, out) = match kind {
                    0 => (-0.45 * s * w.sin(), 0.08 + 0.95 * (s * w.cos()).max(0.0), 0.4 * s * w.sin(), -0.25 - 0.15 * (-s * w.sin()).max(0.0), 0.0),
                    1 => (-0.8 * s * w.sin() - 0.2, 0.3 + 1.4 * (s * w.cos()).max(0.0), 0.9 * s * w.sin(), -1.3, 0.0),
                    2 => {
                        // انحناء ثم طيران ثم هبوط
                        let crouch = smooth(0.0, 0.2) - smooth(0.22, 0.32) + smooth(0.68, 0.78) - smooth(0.85, 1.0);
                        let air = smooth(0.25, 0.4) - smooth(0.6, 0.72);
                        (-0.9 * crouch - 0.35 * air, 1.6 * crouch + 0.7 * air, 0.7 * crouch - 2.4 * air, -0.4, 0.0)
                    }
                    3 => (-0.3 - 0.25 * (w * 2.0 + s).sin(), 0.5 + 0.3 * (w * 2.0 - s).sin(), -0.4 + 0.3 * (w * 2.0 + s).cos(), -0.5, 1.4),
                    4 => (0.0, 0.02, 0.03 * w.sin(), -0.1, 0.0),
                    _ => (0.0, 0.02, 0.0, -0.1, 0.0),
                };
                if let Some(b) = thigh[i] {
                    self.key_rot(act, b, t, x, hip);
                }
                if let Some(b) = shin[i] {
                    self.key_rot(act, b, t, x, knee);
                }
                if let Some(b) = foot[i] {
                    // القدم تبقى تقريباً موازية للأرض
                    self.key_rot(act, b, t, x, -(hip + knee) * 0.6);
                }
                if let Some(b) = upper[i] {
                    // التنزيل حول Z ثم التأرجح حول X
                    let wave = kind == 5 && i == 0;
                    let z = if wave { s * 1.6 * (smooth(0.0, 0.2) - smooth(0.8, 1.0)) - s * down[i] * (1.0 - smooth(0.0, 0.2) + smooth(0.8, 1.0)) } else { -s * down[i] + s * out };
                    let base = M { t: [0.0; 3], ..rig::rest(&self.rig.bones[b]) };
                    let to = |a: V3| norm(base.inverse().dir(a));
                    let rot = M::trs([0.0; 3], [0.0; 3], [1.0; 3]).turned(to([0.0, 0.0, 1.0]), z).turned(to(x), arm).euler();
                    for (k, v) in rot.into_iter().enumerate() {
                        self.rig.actions[act].channel(Target { kind: 0, id: b as u32, prop: 3 + k as u8 }).set(t, v);
                    }
                }
                if let Some(b) = fore[i] {
                    if kind == 5 && i == 0 {
                        let up = smooth(0.0, 0.2) - smooth(0.8, 1.0);
                        self.key_rot(act, b, t, [0.0, 0.0, 1.0], (1.2 + 0.45 * (w * 3.0).sin()) * up);
                    } else {
                        self.key_rot(act, b, t, x, elbow);
                    }
                }
            }
            if let Some(h) = hips {
                let y = match kind {
                    0 => height * 0.035 * (-(2.0 * w).cos()),
                    1 => height * 0.09 * (2.0 * w).sin().abs() - height * 0.04,
                    2 => {
                        let crouch = smooth(0.0, 0.2) - smooth(0.22, 0.32) + smooth(0.68, 0.78) - smooth(0.85, 1.0);
                        let fly = if (0.28..0.72).contains(&p) { ((p - 0.28) / 0.44 * PI).sin() } else { 0.0 };
                        height * (0.75 * fly - 0.3 * crouch)
                    }
                    3 => -height * 0.04 * (w * 2.0).sin(),
                    4 => height * 0.008 * w.sin(),
                    _ => 0.0,
                };
                let z = if travel && kind <= 1 { stride * p } else if travel && kind == 2 { stride * smooth(0.28, 0.72) } else { 0.0 };
                self.key_loc(act, h, t, [0.0, y, z]);
            }
            if let Some(c) = chest {
                let lean = match kind { 1 => 0.25, 3 => -0.2, _ => 0.03 };
                self.key_rot(act, c, t, x, lean + 0.02 * (2.0 * w).sin());
            }
            if let Some(h) = head {
                let lean = match kind { 1 => -0.18, 4 => 0.03 * w.sin(), _ => -0.02 * (2.0 * w).sin() };
                self.key_rot(act, h, t, x, lean);
            }
        }
        // نكرر الدورة لحد نهاية المشهد، والمشي المتقدم يكمل لقدام
        if kind <= 1 || kind == 4 {
            let loops = (self.stage.end as f32 / frames as f32).ceil().max(1.0) as u32;
            let hip_z = hips.map(|h| {
                let r = M { t: [0.0; 3], ..rig::rest(&self.rig.bones[h]) };
                (h, r.inverse().dir([0.0, 0.0, stride]))
            });
            for c in &mut self.rig.actions[act].channels {
                let base = c.keys.clone();
                let step = match hip_z {
                    Some((h, v)) if travel && kind <= 1 && c.target.id as usize == h && c.target.prop < 3 => v[c.target.prop as usize],
                    _ => 0.0,
                };
                for l in 1..loops {
                    for k in base.iter().skip(1) {
                        c.set(k.t + (l * frames) as f32, k.v + step * l as f32);
                    }
                }
            }
        }
        true
    }

    /// خطوات على الأرض: يحرك تحكمات القدم (بعد «ولّد أدوات التحكم») ويتبع ارتفاع التضاريس
    fn footsteps(&mut self, steps: u32, stride: f32) -> bool {
        let Some(hips) = self.find_bone(&["الحوض"]) else { return false };
        let feet = [self.find_bone(&["تحكم القدم يمين"]), self.find_bone(&["تحكم القدم يسار"])];
        let (Some(r), Some(l)) = (feet[0], feet[1]) else { return false };
        let feet = [r, l];
        // الأرض: أي مجسم ظاهر ما مربوط بالعظام
        let grounds: Vec<Mesh> = self.objects.iter().filter(|o| o.visible && o.deform.groups.is_empty()).map(|o| o.mesh.clone()).collect();
        let height = |x: f32, z: f32| -> f32 {
            grounds.iter().filter_map(|m| crate::motion::ray_down(m, x, z)).fold(f32::MIN, f32::max)
        };
        let steps = steps.clamp(1, 40);
        let dur = 12.0;
        let act = self.new_action("خطوات");
        let start: Vec<V3> = feet.iter().map(|&f| self.rig.bones[f].head).collect();
        let floor = |p: V3, z: f32| {
            let h = height(p[0], z);
            if h == f32::MIN { 0.0 } else { h - height(p[0], p[2]).max(-1e9).max(0.0) }
        };
        let mut z = [0.0f32; 2];
        let mut ground = [0.0f32; 2];
        for i in 0..2 {
            self.key_loc(act, feet[i], 0.0, [0.0; 3]);
        }
        self.key_loc(act, hips, 0.0, [0.0; 3]);
        for k in 0..steps {
            let i = (k % 2) as usize;
            let t0 = k as f32 * dur;
            let target = z[1 - i] + if k + 1 == steps { 0.0 } else { stride / 2.0 };
            let y = floor(start[i], start[i][2] + target);
            for j in 1..=4 {
                let u = j as f32 / 4.0;
                let lift = (u * PI).sin() * stride * 0.18;
                let at = [0.0, ground[i] + (y - ground[i]) * u + lift, z[i] + (target - z[i]) * u];
                self.key_loc(act, feet[i], t0 + u * dur, at);
            }
            // القدم الثانية ثابتة طول الخطوة
            let o = 1 - i;
            self.key_loc(act, feet[o], t0 + dur, [0.0, ground[o], z[o]]);
            z[i] = target;
            ground[i] = y;
            let mid = (z[0] + z[1]) / 2.0;
            let level = (ground[0] + ground[1]) / 2.0;
            self.key_loc(act, hips, t0 + dur, [0.0, level - 0.02 * stride, mid]);
        }
        self.stage.end = self.stage.end.max((steps as f32 * dur) as u32);
        true
    }

    /// حركة ثانوية: العظام المحددة تتأخر وترتد ورا أبوها (شعر، ذيل، أذن)
    fn jiggle(&mut self, stiffness: f32, damping: f32) -> bool {
        let chosen: Vec<usize> = (0..self.rig.bones.len()).filter(|&i| self.rig.bones[i].selected || i == self.rig.active).collect();
        if chosen.is_empty() || self.rig.actions.is_empty() {
            return false;
        }
        let act = self.rig.action.min(self.rig.actions.len() - 1);
        let end = self.stage.end;
        let (k, d) = (stiffness.clamp(0.02, 1.0), damping.clamp(0.02, 1.0));
        // الآباء أول حتى الأبناء يشوفون حركتهم الجديدة
        let mut order = chosen;
        let depth = |mut i: usize, b: &[Bone]| {
            let mut n = 0;
            while let Some(p) = b[i].parent {
                i = p;
                n += 1;
            }
            n
        };
        order.sort_by_key(|&i| depth(i, &self.rig.bones));
        for &bone in &order {
            for c in &mut self.rig.actions[act].channels {
                if c.target.kind == 0 && c.target.id as usize == bone && (3..6).contains(&c.target.prop) {
                    c.keys.clear();
                }
            }
            let length = rig::length(&self.rig.bones[bone]);
            let mut tip: Option<(V3, V3)> = None;
            let mut keys = Vec::new();
            for f in 0..=end {
                self.animate(f as f32);
                self.rig.pose[bone].rot = [0.0; 3];
                let mats = self.bone_matrices(&self.rig.pose);
                let m = mats[bone];
                let goal = m.point([0.0, length, 0.0]);
                let (p, v) = tip.get_or_insert((goal, [0.0; 3]));
                *v = add(mul(*v, 1.0 - d), mul(sub(goal, *p), k));
                *p = add(*p, *v);
                let aimed = m.aim(sub(*p, m.t));
                let local = M { t: [0.0; 3], ..m }.inverse().mul(&M { t: [0.0; 3], ..aimed });
                keys.push((f as f32, local.euler()));
            }
            for (t, rot) in keys {
                for (i, v) in rot.into_iter().enumerate() {
                    self.rig.actions[act].channel(Target { kind: 0, id: bone as u32, prop: 3 + i as u8 }).set(t, v);
                }
            }
        }
        self.animate(self.stage.frame as f32);
        true
    }

    /// عظم التواء على العظم النشط، ياخذ برم ابنه ويقسم الأوزان
    fn twist_bone(&mut self, share: f32) -> bool {
        let i = self.rig.active;
        let Some(b) = self.rig.bones.get(i).cloned() else { return false };
        let Some(child) = self.rig.bones.iter().find(|c| c.parent == Some(i) && c.twist_of.is_empty()).map(|c| c.name.clone()) else { return false };
        let name = format!("التواء {}", b.name);
        if self.rig.bones.iter().any(|x| x.name == name) || !b.twist_of.is_empty() {
            return false;
        }
        let mid = lerp(b.head, b.tail, 0.5);
        self.rig.bones.push(Bone { name: name.clone(), parent: Some(i), head: mid, tail: b.tail, connected: false, twist_of: child, twist: share, constraints: Vec::new(), selected: false, segments: 1, ..b.clone() });
        self.rig.pose.push(Pose::default());
        let d = sub(b.tail, b.head);
        for o in &mut self.objects {
            let Some(g) = o.deform.groups.iter().position(|g| g.name == b.name) else { continue };
            let mut part = o.deform.groups[g].clone();
            part.name = name.clone();
            for (v, p) in o.mesh.pos.iter().enumerate().take(part.w.len()) {
                let u = (dot(sub(*p, b.head), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
                let k = ((u - 0.3) / 0.7).clamp(0.0, 1.0);
                part.w[v] *= k;
                o.deform.groups[g].w[v] *= 1.0 - k;
            }
            o.deform.groups.push(part);
        }
        true
    }

    /// فحص الهيكل والأوزان قبل التحريك
    fn rig_check(&mut self) {
        let bones = &self.rig.bones;
        let mut notes = Vec::new();
        if bones.is_empty() {
            notes.push("ماكو عظام".to_string());
        }
        let short = bones.iter().filter(|b| rig::length(b) < 1e-3).count();
        if short > 0 {
            notes.push(format!("{short} عظم طوله صفر"));
        }
        let mut names: Vec<&str> = bones.iter().map(|b| b.name.as_str()).collect();
        names.sort_unstable();
        let dup = names.windows(2).filter(|w| w[0] == w[1]).count();
        if dup > 0 {
            notes.push(format!("{dup} اسم مكرر (الأوزان تنربط بالاسم)"));
        }
        for o in self.objects.iter().filter(|o| o.visible && !bones.is_empty()) {
            let n = o.mesh.pos.len();
            if o.deform.groups.is_empty() {
                notes.push(format!("«{}» ما مربوط", o.name));
                continue;
            }
            let loose = (0..n).filter(|&v| o.deform.groups.iter().map(|g| g.w.get(v).copied().unwrap_or(0.0)).sum::<f32>() < 0.05).count();
            if loose > 0 {
                notes.push(format!("«{}»: {loose} رأس بلا وزن", o.name));
            }
            let orphan = o.deform.groups.iter().filter(|g| !bones.iter().any(|b| b.name == g.name)).count();
            if orphan > 0 {
                notes.push(format!("«{}»: {orphan} مجموعة بلا عظم", o.name));
            }
        }
        self.report = if notes.is_empty() { "الهيكل سليم".to_string() } else { notes.join(" • ") };
    }

    /// أشكال تعابير تلقائية على المجسم النشط (الوجه يباوع لقدام +Z). تقريبية وتكدر تنحتها
    fn facs(&mut self) -> bool {
        let o = &mut self.objects[self.active];
        let m = &o.mesh;
        let (lo, hi) = m.bounds();
        let size: V3 = [0, 1, 2].map(|i| (hi[i] - lo[i]).max(1e-4));
        let cx = (lo[0] + hi[0]) / 2.0;
        // مواضع نسبية: x من المنتصف (-0.5..0.5)، y من الأسفل (0..1)
        type Spot = (f32, f32, f32, V3);
        let shapes: [(&str, &[Spot]); 8] = [
            ("رفع الحواجب", &[(-0.18, 0.68, 0.14, [0.0, 0.05, 0.0]), (0.18, 0.68, 0.14, [0.0, 0.05, 0.0])]),
            ("عقدة الحواجب", &[(-0.11, 0.68, 0.12, [0.025, -0.04, 0.0]), (0.11, 0.68, 0.12, [-0.025, -0.04, 0.0])]),
            ("غمضة", &[(-0.18, 0.60, 0.09, [0.0, -0.055, 0.0]), (0.18, 0.60, 0.09, [0.0, -0.055, 0.0])]),
            ("ابتسامة", &[(-0.17, 0.32, 0.13, [-0.035, 0.05, 0.0]), (0.17, 0.32, 0.13, [0.035, 0.05, 0.0])]),
            ("زعل", &[(-0.17, 0.32, 0.13, [0.0, -0.05, 0.0]), (0.17, 0.32, 0.13, [0.0, -0.05, 0.0])]),
            ("فتح الفم", &[(0.0, 0.20, 0.26, [0.0, -0.10, 0.0])]),
            ("نفخ الخدود", &[(-0.3, 0.38, 0.17, [-0.06, 0.0, 0.03]), (0.3, 0.38, 0.17, [0.06, 0.0, 0.03])]),
            ("زم الشفايف", &[(-0.12, 0.30, 0.12, [0.04, 0.0, 0.035]), (0.12, 0.30, 0.12, [-0.04, 0.0, 0.035]), (0.0, 0.30, 0.12, [0.0, 0.0, 0.05])]),
        ];
        let base = m.pos.clone();
        for (name, spots) in shapes {
            if o.deform.shapes.iter().any(|s| s.name == name) {
                continue;
            }
            let mut pos = base.clone();
            for &(sx, sy, r, d) in spots {
                for (v, p) in base.iter().enumerate() {
                    // النص الأمامي بس
                    if p[2] < (lo[2] + hi[2]) / 2.0 {
                        continue;
                    }
                    let dx = (p[0] - cx) / size[0] - sx;
                    let dy = (p[1] - lo[1]) / size[1] - sy;
                    let q = 1.0 - (dx * dx + dy * dy) / (r * r);
                    if q > 0.0 {
                        pos[v] = add(pos[v], [d[0] * size[0] * q * q, d[1] * size[1] * q * q, d[2] * size[2] * q * q]);
                    }
                }
            }
            o.deform.shapes.push(Shape { name: name.into(), pos, value: 0.0, mode: 0 });
        }
        true
    }

    pub(crate) fn motion_command(&mut self, name: &str, a: &[f32]) -> Option<bool> {
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let t = self.stage.frame as f32;
        Some(match name {
            "cycle" => {
                if !self.cycle(arg(0, 0.0) as u32, arg(1, 0.9), arg(2, 0.0) > 0.5) {
                    return Some(false);
                }
                self.animate(t);
                true
            }
            "footsteps" => {
                if !self.footsteps(arg(0, 6.0) as u32, arg(1, 0.8)) {
                    return Some(false);
                }
                self.animate(t);
                true
            }
            "jiggle" => self.jiggle(arg(0, 0.25), arg(1, 0.3)),
            "nla_add" => {
                let action = arg(0, self.rig.action as f32) as usize;
                if action >= self.rig.actions.len() {
                    return Some(false);
                }
                self.rig.strips.push(Strip { action, start: arg(1, t), repeat: arg(2, 1.0).clamp(0.1, 100.0), speed: arg(3, 1.0).clamp(0.1, 10.0), weight: arg(4, 1.0).clamp(0.0, 1.0), add: arg(5, 0.0) > 0.5, on: true });
                self.animate(t);
                true
            }
            "nla_set" => {
                let v = arg(2, 0.0);
                let Some(s) = self.rig.strips.get_mut(arg(0, 0.0) as usize) else { return Some(false) };
                match arg(1, 0.0) as u32 {
                    0 => s.start = v,
                    1 => s.repeat = v.clamp(0.1, 100.0),
                    2 => s.speed = v.clamp(0.1, 10.0),
                    3 => s.weight = v.clamp(0.0, 1.0),
                    4 => s.add = v > 0.5,
                    _ => s.on = v > 0.5,
                }
                self.animate(t);
                true
            }
            "nla_delete" => {
                let i = arg(0, 0.0) as usize;
                if i >= self.rig.strips.len() {
                    return Some(false);
                }
                self.rig.strips.remove(i);
                self.animate(t);
                true
            }
            "rig_check" => {
                self.rig_check();
                true
            }
            "dual_quat" => {
                self.rig.dual = !self.rig.dual;
                true
            }
            "muscle_add" => {
                let Some(b) = self.rig.bones.get(self.rig.active) else { return Some(false) };
                let Some(p) = b.parent else { return Some(false) };
                let parent = &self.rig.bones[p];
                let muscle = Muscle {
                    bone: b.name.clone(),
                    center: lerp(parent.head, parent.tail, arg(3, 0.6)),
                    radius: arg(0, rig::length(parent) * 0.55).max(0.01),
                    amount: arg(1, rig::length(parent) * 0.18),
                    slide: arg(2, 0.0),
                };
                self.objects[self.active].deform.muscles.push(muscle);
                true
            }
            "muscle_clear" => {
                self.objects[self.active].deform.muscles.clear();
                true
            }
            "facs_make" => self.facs(),
            "nla_toggle" => {
                self.rig.nla = !self.rig.nla;
                self.animate(t);
                true
            }
            "twist_bone" => self.twist_bone(arg(0, 0.5).clamp(0.05, 1.0)),
            "cache_anim" => {
                let end = self.stage.end.min(600);
                let mut caches: Vec<Vec<Vec<V3>>> = vec![Vec::new(); self.objects.len()];
                for o in &mut self.objects {
                    o.cache.clear();
                }
                for f in 0..=end {
                    self.stage.frame = f;
                    self.animate(f as f32);
                    self.update_pose();
                    for (i, o) in self.objects.iter().enumerate() {
                        caches[i].push(o.posed.as_ref().map_or_else(|| o.mesh.pos.clone(), |p| p.0.clone()));
                    }
                }
                for (o, c) in self.objects.iter_mut().zip(caches) {
                    o.cache = c;
                }
                self.stage.frame = t as u32;
                true
            }
            _ => return None,
        })
    }
}

/// أعلى نقطة على المجسم تحت (x, z)
pub fn ray_down(m: &Mesh, x: f32, z: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for t in &m.tris {
        let [a, b, c] = t.map(|v| m.pos[v as usize]);
        let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
        if d.abs() < 1e-9 {
            continue;
        }
        let u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
        let v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
        if u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 {
            let y = u * a[1] + v * b[1] + (1.0 - u - v) * c[1];
            if best.is_none_or(|h| y > h) {
                best = Some(y);
            }
        }
    }
    best
}
