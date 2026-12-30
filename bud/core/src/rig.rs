//! الهيكل العظمي: العظام والقيود وحل IK والعظام المنحنية.
use crate::affine::{M, I};
use crate::math::*;
use serde::{Deserialize, Serialize};

pub const PI: f32 = std::f32::consts::PI;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub head: V3,
    pub tail: V3,
    pub roll: f32,
    pub connected: bool,
    pub group: String,
    /// 0 تشويه، 1 تحكم، 2 آلية
    pub kind: u8,
    /// مقاطع العظم المنحني
    pub segments: u32,
    pub ease_in: f32,
    pub ease_out: f32,
    pub envelope: bool,
    pub radius: f32,
    /// 0 مثمن، 1 دائرة، 2 مكعب، 3 كرة، 4 سهم
    pub shape: u8,
    pub hidden: bool,
    pub selected: bool,
    /// عظم التواء: ياخذ نسبة من برم هذا العظم
    pub twist_of: String,
    pub twist: f32,
    pub constraints: Vec<Constraint>,
}

/// الأنواع: 0 IK، 1 IK منحني، 2 تمدد نحو، 3 نسخ موقع، 4 نسخ دوران، 5 نسخ تحجيم،
/// 6 نسخ التحويل، 7 تابع لـ، 8 تتبع، 9 تتبع مخمد، 10 حد الموقع، 11 حد الدوران،
/// 12 حد التحجيم، 13 حد المسافة، 14 حفظ الحجم، 15 قيد الحركة، 16 قيد التحويل،
/// 17 أرضية، 18 تثبيت على منحني
pub const KINDS: u8 = 19;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Constraint {
    pub kind: u8,
    pub target: Option<usize>,
    pub pole: Option<usize>,
    /// مجسم المنحني (IK المنحني والتثبيت)
    pub curve: u32,
    pub influence: f32,
    pub chain: u32,
    pub stretch: bool,
    pub pole_angle: f32,
    pub min: f32,
    pub max: f32,
    pub axis: u8,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Pose {
    pub loc: V3,
    pub rot: V3,
    pub scale: V3,
}

impl Default for Pose {
    fn default() -> Pose { Pose { loc: [0.0; 3], rot: [0.0; 3], scale: [1.0; 3] } }
}

impl Pose {
    pub fn get(&self, prop: u8) -> f32 {
        let i = (prop % 3) as usize;
        match prop / 3 { 0 => self.loc[i], 1 => self.rot[i], _ => self.scale[i] }
    }
    pub fn set(&mut self, prop: u8, v: f32) {
        let i = (prop % 3) as usize;
        match prop / 3 { 0 => self.loc[i] = v, 1 => self.rot[i] = v, 2 => self.scale[i] = v, _ => {} }
    }
    /// الوضعية المعكوسة حوالين مستوى X
    pub fn mirrored(&self) -> Pose {
        Pose { loc: [-self.loc[0], self.loc[1], self.loc[2]], rot: [self.rot[0], -self.rot[1], -self.rot[2]], scale: self.scale }
    }
}

/// مصفوفة وضع الراحة: المحور y على طول العظم
pub fn rest(b: &Bone) -> M {
    let y = norm(sub(b.tail, b.head));
    let reference = if y[2].abs() > 0.99 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let x = norm(cross(y, reference));
    let x = rotate(x, y, b.roll);
    M { x, y, z: cross(x, y), t: b.head }
}

pub fn length(b: &Bone) -> f32 { dist(b.head, b.tail).max(1e-4) }

/// ترتيب يضمن الأب قبل الابن
pub fn order(bones: &[Bone]) -> Vec<usize> {
    let mut depth: Vec<(usize, usize)> = (0..bones.len()).map(|i| {
        let (mut d, mut p) = (0, bones[i].parent);
        while let Some(x) = p {
            d += 1;
            if d > bones.len() { break; }
            p = bones.get(x).and_then(|b| b.parent);
        }
        (d, i)
    }).collect();
    depth.sort_unstable();
    depth.into_iter().map(|x| x.1).collect()
}

pub fn is_ancestor(bones: &[Bone], a: usize, mut of: usize) -> bool {
    for _ in 0..bones.len() {
        match bones[of].parent {
            Some(p) if p == a => return true,
            Some(p) => of = p,
            None => return false,
        }
    }
    false
}

/// ما يحتاجه التقييم من خارج الهيكل
pub struct World<'a> {
    /// نقطة على منحني مجسم بنسبة t
    pub curve: &'a dyn Fn(u32, f32) -> Option<V3>,
    /// وضعية من حركة محفوظة (قيد الحركة)
    pub action: &'a dyn Fn(usize, f32) -> Option<Pose>,
}

fn clamp_pose(b: &Bone, poses: &[Pose], i: usize, world: &World) -> Pose {
    let mut p = poses[i];
    for c in &b.constraints {
        let k = c.influence;
        let axis = (c.axis % 3) as usize;
        match c.kind {
            10 => p.loc[axis] += (p.loc[axis].clamp(c.min, c.max.max(c.min)) - p.loc[axis]) * k,
            11 => p.rot[axis] += (p.rot[axis].clamp(c.min, c.max.max(c.min)) - p.rot[axis]) * k,
            12 => p.scale[axis] += (p.scale[axis].clamp(c.min, c.max.max(c.min)) - p.scale[axis]) * k,
            14 => {
                let s = 1.0 / p.scale[1].abs().max(0.05).sqrt();
                p.scale[0] *= 1.0 + (s - 1.0) * k;
                p.scale[2] *= 1.0 + (s - 1.0) * k;
            }
            // قيد التحويل: دوران الهدف حوالين المحور يقود نفس المحور هنا
            16 => if let Some(t) = c.target.filter(|&t| t < poses.len()) {
                let v = poses[t].rot[axis] * (c.max - c.min) + c.min * 0.0;
                p.rot[axis] += v * k;
            }
            // قيد الحركة: دوران الهدف (0..max) يشغل الحركة رقم chain
            15 => if let Some(t) = c.target.filter(|&t| t < poses.len()) {
                let u = (poses[t].rot[axis] / c.max.max(0.05)).clamp(0.0, 1.0);
                if let Some(a) = (world.action)(c.chain as usize * 1000 + i, u) {
                    for prop in 0..9 {
                        let v = p.get(prop) + (a.get(prop) - p.get(prop)) * k;
                        p.set(prop, v);
                    }
                }
            }
            _ => {}
        }
    }
    p
}

/// تحويلات العالم لكل العظام
pub fn evaluate(bones: &[Bone], poses: &[Pose], world: &World) -> Vec<M> {
    let rests: Vec<M> = bones.iter().map(rest).collect();
    let order = order(bones);
    let local: Vec<M> = (0..bones.len()).map(|i| {
        let mut p = clamp_pose(&bones[i], poses, i, world);
        if bones[i].connected && bones[i].parent.is_some() {
            p.loc = [0.0; 3];
        }
        M::trs(p.loc, p.rot, p.scale)
    }).collect();
    let fk = |out: &mut Vec<M>, i: usize| {
        out[i] = match bones[i].parent {
            Some(p) => out[p].mul(&rests[p].inverse()).mul(&rests[i]).mul(&local[i]),
            None => rests[i].mul(&local[i]),
        };
    };
    let mut out = vec![I; bones.len()];
    for &i in &order {
        fk(&mut out, i);
    }
    // مرتين حتى الأهداف الي تجي بعد بالترتيب تنحسب صح
    for _ in 0..2 {
        let before = out.clone();
        for &i in &order {
            fk(&mut out, i);
            for c in &bones[i].constraints {
                let target = c.target.filter(|&t| t < bones.len() && t != i).map(|t| if order.iter().position(|&x| x == t) < order.iter().position(|&x| x == i) { out[t] } else { before[t] });
                out[i] = constrain(&bones[i], &out[i], c, target, c.target.and_then(|t| rests.get(t).copied()), world);
            }
        }
    }
    // سلاسل IK بالآخر
    for &i in &order {
        for c in bones[i].constraints.clone().iter() {
            if (c.kind == 0 || c.kind == 1) && c.influence > 0.001 {
                solve_chain(bones, &mut out, &order, i, c, world);
            }
        }
    }
    out
}

fn constrain(b: &Bone, m: &M, c: &Constraint, target: Option<M>, target_rest: Option<M>, world: &World) -> M {
    let k = c.influence.clamp(0.0, 1.0);
    let s = m.scale_of();
    let scaled = |x: V3, y: V3, z: V3, t: V3, s: V3| M { x: mul(norm(x), s[0]), y: mul(norm(y), s[1]), z: mul(norm(z), s[2]), t };
    let want = match (c.kind, target) {
        (2, Some(t)) => {
            let d = sub(t.t, m.t);
            let ratio = len(d) / length(b);
            let a = scaled(m.x, m.y, m.z, m.t, s).aim(d);
            let side = 1.0 / ratio.max(0.05).sqrt();
            M { x: mul(a.x, side), y: mul(norm(a.y), s[1] * ratio), z: mul(a.z, side), t: m.t }
        }
        (3, Some(t)) => M { t: t.t, ..*m },
        (4, Some(t)) => scaled(t.x, t.y, t.z, m.t, s),
        (5, Some(t)) => scaled(m.x, m.y, m.z, m.t, t.scale_of()),
        (6, Some(t)) => t,
        (7, Some(t)) => match target_rest {
            Some(r) => t.mul(&r.inverse()).mul(m),
            None => *m,
        },
        (8, Some(t)) => {
            let y = norm(sub(t.t, m.t));
            let up = if y[1].abs() > 0.99 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
            let x = norm(cross(y, up));
            scaled(x, y, cross(x, y), m.t, s)
        }
        (9, Some(t)) => m.aim(sub(t.t, m.t)),
        (13, Some(t)) => {
            let d = sub(m.t, t.t);
            let l = len(d);
            let clamped = l.clamp(c.min, c.max.max(c.min));
            M { t: add(t.t, mul(norm(d), clamped)), ..*m }
        }
        (17, t) => {
            let floor = t.map_or(c.min, |t| t.t[1] + c.min);
            M { t: [m.t[0], m.t[1].max(floor), m.t[2]], ..*m }
        }
        (18, _) => {
            let mut best = (f32::MAX, m.t);
            for i in 0..=64 {
                if let Some(p) = (world.curve)(c.curve, i as f32 / 64.0) {
                    let d = dist(p, m.t);
                    if d < best.0 {
                        best = (d, p);
                    }
                }
            }
            M { t: best.1, ..*m }
        }
        _ => return *m,
    };
    m.blend(&want, k)
}

fn solve_chain(bones: &[Bone], out: &mut [M], order: &[usize], tip: usize, c: &Constraint, world: &World) {
    let mut chain = vec![tip];
    let want = if c.chain == 0 { bones.len() } else { c.chain as usize };
    while chain.len() < want {
        match bones[*chain.last().unwrap()].parent {
            Some(p) if !chain.contains(&p) => chain.push(p),
            _ => break,
        }
    }
    chain.reverse();
    let n = chain.len();
    let lens: Vec<f32> = chain.iter().map(|&i| length(&bones[i]) * len(out[i].y)).collect();
    let mut joints: Vec<V3> = chain.iter().map(|&i| out[i].t).collect();
    let last = out[chain[n - 1]];
    joints.push(add(last.t, mul(norm(last.y), lens[n - 1])));
    let fk = joints.clone();
    let root = joints[0];
    let total: f32 = lens.iter().sum();
    let mut stretch = 1.0;
    if c.kind == 1 {
        // IK منحني: المفاصل على المنحني حسب أطوال العظام
        let samples: Vec<V3> = (0..=200).filter_map(|i| (world.curve)(c.curve, i as f32 / 200.0)).collect();
        if samples.len() < 2 {
            return;
        }
        let (mut at, mut walked, mut need) = (0, 0.0, 0.0);
        joints[0] = samples[0];
        for j in 0..n {
            need += lens[j];
            while at + 1 < samples.len() && walked < need {
                walked += dist(samples[at], samples[at + 1]);
                at += 1;
            }
            joints[j + 1] = samples[at];
        }
    } else {
        let Some(t) = c.target.filter(|&t| t < bones.len()) else { return };
        let goal = out[t].t;
        let reach = dist(root, goal);
        if reach > total && c.stretch {
            stretch = reach / total;
        }
        let pole = c.pole.filter(|&p| p < bones.len()).map(|p| out[p].t);
        // لما السلسلة مستقيمة نميلها شوي نحو القطب حتى تعرف تنثني
        let bend = pole.map_or([0.0, 0.0, 0.02], |p| mul(norm(sub(p, root)), 0.02));
        for j in joints.iter_mut().take(n).skip(1) {
            *j = add(*j, mul(bend, total));
        }
        for _ in 0..40 {
            joints[n] = goal;
            for j in (0..n).rev() {
                joints[j] = add(joints[j + 1], mul(norm(sub(joints[j], joints[j + 1])), lens[j] * stretch));
            }
            joints[0] = root;
            for j in 0..n {
                joints[j + 1] = add(joints[j], mul(norm(sub(joints[j + 1], joints[j])), lens[j] * stretch));
            }
            if dist(joints[n], goal) < total * 1e-4 {
                break;
            }
        }
        if let Some(pole) = pole {
            let axis = norm(sub(joints[n], root));
            let flat = |p: V3| { let d = sub(p, root); sub(d, mul(axis, dot(d, axis))) };
            for j in 1..n {
                let (a, b) = (flat(joints[j]), flat(pole));
                if len(a) > 1e-5 && len(b) > 1e-5 {
                    let angle = dot(cross(a, b), axis).atan2(dot(a, b)) + c.pole_angle;
                    if j == 1 {
                        for q in joints.iter_mut().take(n).skip(1) {
                            *q = add(root, rotate(sub(*q, root), axis, angle));
                        }
                    }
                }
            }
        }
    }
    let k = c.influence.clamp(0.0, 1.0);
    for j in 0..=n {
        joints[j] = lerp(fk[j], joints[j], k);
    }
    let old: Vec<M> = out.to_vec();
    for (j, &i) in chain.iter().enumerate() {
        let d = sub(joints[j + 1], joints[j]);
        let mut m = out[i].aim(d);
        m.t = joints[j];
        if stretch > 1.0 || c.kind == 1 {
            let ratio = len(d) / length(&bones[i]);
            m.y = mul(norm(m.y), ratio);
        }
        out[i] = m;
    }
    // أبناء السلسلة يمشون وياها
    let mut moved: Vec<bool> = (0..bones.len()).map(|i| chain.contains(&i)).collect();
    for &i in order {
        if moved[i] {
            continue;
        }
        if let Some(p) = bones[i].parent {
            if moved[p] {
                out[i] = out[p].mul(&old[p].inverse()).mul(&old[i]);
                moved[i] = true;
            }
        }
    }
}

/// عينات العظم المنحني: (تحويل عند u) بين وضع الراحة والوضعية
pub struct Bend {
    frames: Vec<M>,
}

/// لكل عظم: مصفوفة التشويه، وإطارات الانحناء إذا عنده مقاطع
pub struct Skin {
    pub mats: Vec<M>,
    bends: Vec<Option<Bend>>,
    rests: Vec<(V3, V3)>,
}

impl Skin {
    pub fn new(bones: &[Bone], pose: &[M]) -> Skin {
        let rests: Vec<M> = bones.iter().map(rest).collect();
        let mats: Vec<M> = bones.iter().enumerate().map(|(i, _)| pose[i].mul(&rests[i].inverse())).collect();
        let bends = bones.iter().enumerate().map(|(i, b)| {
            if b.segments < 2 {
                return None;
            }
            let l = length(b);
            let p0 = pose[i].t;
            let p3 = pose[i].point([0.0, l, 0.0]);
            let own = norm(pose[i].y);
            let chord = dist(p0, p3);
            let before = b.parent.map_or(own, |p| norm(add(norm(pose[p].y), own)));
            let child = bones.iter().position(|c| c.parent == Some(i) && c.connected);
            let after = child.map_or(own, |c| norm(add(norm(pose[c].y), own)));
            let p1 = add(p0, mul(before, chord / 3.0 * b.ease_in));
            let p2 = sub(p3, mul(after, chord / 3.0 * b.ease_out));
            let n = b.segments.min(32) as usize;
            let frames = (0..=n).map(|s| {
                let u = s as f32 / n as f32;
                let v = 1.0 - u;
                let pos = add(add(mul(p0, v * v * v), mul(p1, 3.0 * v * v * u)), add(mul(p2, 3.0 * v * u * u), mul(p3, u * u * u)));
                let tan = add(add(mul(sub(p1, p0), 3.0 * v * v), mul(sub(p2, p1), 6.0 * v * u)), mul(sub(p3, p2), 3.0 * u * u));
                let mut m = if len(tan) > 1e-6 { pose[i].aim(tan) } else { pose[i] };
                m.t = pos;
                // نطرح موضع الراحة على طول العظم حتى تتركب فوقه
                let base = M { t: rests[i].point([0.0, l * u, 0.0]), ..rests[i] };
                m.mul(&base.inverse())
            }).collect();
            Some(Bend { frames })
        }).collect();
        Skin { mats, bends, rests: bones.iter().map(|b| (b.head, b.tail)).collect() }
    }

    #[inline]
    pub fn apply(&self, bone: usize, p: V3) -> V3 {
        let Some(b) = &self.bends[bone] else { return self.mats[bone].point(p) };
        let (h, t) = self.rests[bone];
        let d = sub(t, h);
        let u = (dot(sub(p, h), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
        let n = b.frames.len() - 1;
        let at = u * n as f32;
        let i = (at as usize).min(n - 1);
        lerp(b.frames[i].point(p), b.frames[i + 1].point(p), at - i as f32)
    }
}

/// رباعي مزدوج: (الدوران، الإزاحة)
pub type Dual = ([f32; 4], [f32; 4]);

fn qmul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

fn quat(m: &M) -> [f32; 4] {
    let (x, y, z) = (norm(m.x), norm(m.y), norm(m.z));
    let t = x[0] + y[1] + z[2];
    let q = if t > 0.0 {
        let s = (t + 1.0).sqrt() * 2.0;
        [s / 4.0, (y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s]
    } else if x[0] > y[1] && x[0] > z[2] {
        let s = (1.0 + x[0] - y[1] - z[2]).sqrt() * 2.0;
        [(y[2] - z[1]) / s, s / 4.0, (y[0] + x[1]) / s, (z[0] + x[2]) / s]
    } else if y[1] > z[2] {
        let s = (1.0 + y[1] - x[0] - z[2]).sqrt() * 2.0;
        [(z[0] - x[2]) / s, (y[0] + x[1]) / s, s / 4.0, (z[1] + y[2]) / s]
    } else {
        let s = (1.0 + z[2] - x[0] - y[1]).sqrt() * 2.0;
        [(x[1] - y[0]) / s, (z[0] + x[2]) / s, (z[1] + y[2]) / s, s / 4.0]
    };
    let l = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    q.map(|v| v / l)
}

impl Skin {
    pub fn quats(&self) -> Vec<Dual> {
        self.mats.iter().map(|m| {
            let r = quat(m);
            let d = qmul([0.0, m.t[0], m.t[1], m.t[2]], r).map(|v| v * 0.5);
            (r, d)
        }).collect()
    }

    /// خلط الرباعي المزدوج لرأس. يرجع None إذا بيه عظم منحني أو مكبر (نبقى على الخطي)
    pub fn blend_dual(&self, q: &[Dual], bound: &[(usize, &[f32])], v: usize, p: V3) -> Option<V3> {
        let (mut r, mut d) = ([0.0f32; 4], [0.0f32; 4]);
        let mut first: Option<[f32; 4]> = None;
        for &(i, w) in bound {
            if w[v] <= 1e-4 {
                continue;
            }
            if self.bends[i].is_some() || (len(self.mats[i].x) - 1.0).abs() > 0.02 || (len(self.mats[i].y) - 1.0).abs() > 0.02 {
                return None;
            }
            let (qr, qd) = q[i];
            let base = *first.get_or_insert(qr);
            let s = if (0..4).map(|k| base[k] * qr[k]).sum::<f32>() < 0.0 { -w[v] } else { w[v] };
            for k in 0..4 {
                r[k] += qr[k] * s;
                d[k] += qd[k] * s;
            }
        }
        let l = r.iter().map(|v| v * v).sum::<f32>().sqrt();
        if l < 1e-6 {
            return None;
        }
        let (r, d) = (r.map(|v| v / l), d.map(|v| v / l));
        let u = [r[1], r[2], r[3]];
        let turned = add(p, mul(cross(u, add(cross(u, p), mul(p, r[0]))), 2.0));
        let t = qmul(d, [r[0], -r[1], -r[2], -r[3]]);
        Some(add(turned, [t[1] * 2.0, t[2] * 2.0, t[3] * 2.0]))
    }
}

/// بعد نقطة عن قطعة العظم
pub fn segment_distance(b: &Bone, p: V3) -> f32 {
    let d = sub(b.tail, b.head);
    let u = (dot(sub(p, b.head), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
    dist(p, add(b.head, mul(d, u)))
}
