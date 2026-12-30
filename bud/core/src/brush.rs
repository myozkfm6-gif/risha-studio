//! فرش النحت: ضربة وحدة أو سحبة كاملة، ويا التناظر والقناع والحصر التلقائي.
use crate::math::*;
use crate::mesh::Mesh;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Brush {
    Draw, Sharp, Clay, ClayStrips, Layer, Inflate, Blob, Crease, Pinch,
    Grab, Elastic, SnakeHook, Smooth, Flatten, Scrape, Fill, Mask, Pose, Cloth,
}

pub const BRUSHES: [Brush; 19] = [
    Brush::Draw, Brush::Sharp, Brush::Clay, Brush::ClayStrips, Brush::Layer, Brush::Inflate, Brush::Blob,
    Brush::Crease, Brush::Pinch, Brush::Grab, Brush::Elastic, Brush::SnakeHook, Brush::Smooth,
    Brush::Flatten, Brush::Scrape, Brush::Fill, Brush::Mask, Brush::Pose, Brush::Cloth,
];

impl Brush {
    /// فرش تسحب المنطقة الي انمسكت أول مرة
    pub fn drags(self) -> bool {
        matches!(self, Brush::Grab | Brush::Elastic | Brush::Pose)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Falloff { Smooth, Sphere, Linear, Sharp, Flat }

#[derive(Clone, Copy)]
pub struct Settings {
    pub brush: Brush,
    pub radius: f32,
    pub strength: f32,
    pub falloff: Falloff,
    /// عكس الاتجاه (حفر بدل رفع، مسح القناع)
    pub invert: bool,
    pub mirror: [bool; 3],
    /// تناظر دائري: عدد النسخ (1 = طافي) حول المحور
    pub radial: u32,
    pub radial_axis: usize,
    /// تباعد الطبعات كنسبة من نصف القطر
    pub spacing: f32,
    /// عشوائية مكان الطبعة كنسبة من نصف القطر
    pub jitter: f32,
    /// بس الأجزاء المتصلة بنقطة اللمس
    pub auto_topology: bool,
    /// بس مجموعة الأوجه الي تحت الإصبع
    pub auto_face_set: bool,
    /// حسب التجاويف: موجب يحصر بالتجاويف، سالب بالبروزات، صفر طافي
    pub auto_cavity: f32,
    /// نسيج الفرشاة: 0 بدون، 1 حبيبات، 2 خطوط، 3 مربعات، 4 ضوضاء
    pub texture: u8,
    pub texture_scale: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            brush: Brush::Draw, radius: 0.22, strength: 0.5, falloff: Falloff::Smooth, invert: false,
            mirror: [true, false, false], radial: 1, radial_axis: 1, spacing: 0.25, jitter: 0.0,
            auto_topology: false, auto_face_set: false, auto_cavity: 0.0, texture: 0, texture_scale: 0.08,
        }
    }
}

/// نمط إجرائي بمكان الرأس (0..1) يضرب وزن الفرشاة
pub fn texture(kind: u8, p: V3, scale: f32) -> f32 {
    let q = mul(p, 1.0 / scale.max(1e-3));
    let hash = |c: [i32; 3]| {
        let h = (c[0] as u32).wrapping_mul(73856093) ^ (c[1] as u32).wrapping_mul(19349663) ^ (c[2] as u32).wrapping_mul(83492791);
        (h.wrapping_mul(2654435761) >> 8) as f32 / (1u32 << 24) as f32
    };
    let cell = q.map(|c| c.floor() as i32);
    match kind {
        1 => (1.0 - len(sub(q.map(|c| c - c.floor()), [0.5; 3])) * 1.8).clamp(0.0, 1.0),
        2 => 0.5 + 0.5 * (q[1] * std::f32::consts::TAU).sin(),
        3 => if (cell[0] + cell[1] + cell[2]) & 1 == 0 { 1.0 } else { 0.15 },
        4 => {
            // ضوضاء قيم ناعمة
            let f = q.map(|c| { let t = c - c.floor(); t * t * (3.0 - 2.0 * t) });
            let mut v = 0.0;
            for i in 0..8 {
                let o = [(i & 1) as i32, ((i >> 1) & 1) as i32, ((i >> 2) & 1) as i32];
                let w: f32 = (0..3).map(|a| if o[a] == 1 { f[a] } else { 1.0 - f[a] }).product();
                v += w * hash([cell[0] + o[0], cell[1] + o[1], cell[2] + o[2]]);
            }
            v
        }
        _ => 1.0,
    }
}

pub fn falloff(kind: Falloff, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let k = 1.0 - t;
    match kind {
        Falloff::Smooth => k * k * (3.0 - 2.0 * k),
        Falloff::Sphere => (1.0 - t * t).sqrt(),
        Falloff::Linear => k,
        Falloff::Sharp => k * k,
        Falloff::Flat => 1.0,
    }
}

/// حالة السحبة الحالية (من نزول الإصبع لرفعه)
#[derive(Default)]
pub struct Stroke {
    /// المكان والقناع قبل أول تغيير (للتراجع ولفرشاة الطبقة)
    pub before: HashMap<u32, (V3, f32)>,
    /// الرؤوس الممسوكة بفرش السحب: (الرأس، الوزن، أي نسخة تناظر)
    grabbed: Vec<(u32, f32, u8)>,
    anchor: V3,
    seed: u32,
}

/// نسخ التناظر: كل وحدة دالة (محاور المرآة، زاوية دائرية)
fn copies(s: &Settings) -> Vec<([f32; 3], f32)> {
    let mut mirrors = vec![[1.0f32; 3]];
    for a in 0..3 {
        if s.mirror[a] {
            for k in 0..mirrors.len() {
                let mut m = mirrors[k];
                m[a] = -1.0;
                mirrors.push(m);
            }
        }
    }
    let n = s.radial.max(1);
    let mut out = Vec::new();
    for m in mirrors {
        for r in 0..n {
            out.push((m, r as f32 * std::f32::consts::TAU / n as f32));
        }
    }
    out
}

fn apply_copy(s: &Settings, c: &([f32; 3], f32), p: V3) -> V3 {
    let mut axis = [0.0; 3];
    axis[s.radial_axis] = 1.0;
    let p = if c.1 != 0.0 { rotate(p, axis, c.1) } else { p };
    [p[0] * c.0[0], p[1] * c.0[1], p[2] * c.0[2]]
}

impl Stroke {
    fn remember(&mut self, m: &Mesh, v: u32) {
        self.before.entry(v).or_insert((m.pos[v as usize], m.mask[v as usize]));
    }

    /// الرؤوس المتأثرة بطبعة مع أوزانها
    fn weights(m: &Mesh, s: &Settings, center: V3, face: Option<usize>) -> Vec<(u32, f32)> {
        let mut verts = Vec::new();
        m.within(center, s.radius, &mut verts);
        if s.auto_topology && !verts.is_empty() {
            let inside: std::collections::HashSet<u32> = verts.iter().copied().collect();
            let start = *verts.iter().min_by(|&&a, &&b| {
                dist(m.pos[a as usize], center).total_cmp(&dist(m.pos[b as usize], center))
            }).unwrap();
            let mut seen = std::collections::HashSet::from([start]);
            let mut todo = vec![start];
            while let Some(v) = todo.pop() {
                for &u in m.near.get(v as usize) {
                    if inside.contains(&u) && seen.insert(u) {
                        todo.push(u);
                    }
                }
            }
            verts.retain(|v| seen.contains(v));
        }
        let set = if s.auto_face_set { face.map(|f| m.face_set[f]) } else { None };
        verts.into_iter().filter_map(|v| {
            let i = v as usize;
            if let Some(set) = set {
                if !m.faces.get(i).iter().any(|&f| m.face_set[f as usize] == set) {
                    return None;
                }
            }
            let mut w = falloff(s.falloff, dist(m.pos[i], center) / s.radius);
            if s.auto_cavity != 0.0 {
                // الرأس أوطى من معدل جيرانه = تجويف
                let near = m.near.get(i);
                if !near.is_empty() {
                    let avg = mul(near.iter().fold([0.0; 3], |a, &u| add(a, m.pos[u as usize])), 1.0 / near.len() as f32);
                    let c = dot(sub(avg, m.pos[i]), m.nor[i]) / dist(avg, m.pos[i]).max(1e-6);
                    w *= (c * s.auto_cavity.signum() * 4.0).clamp(0.0, 1.0) * s.auto_cavity.abs() + (1.0 - s.auto_cavity.abs());
                }
            }
            if s.texture > 0 {
                w *= texture(s.texture, m.pos[i], s.texture_scale);
            }
            if s.brush != Brush::Mask {
                w *= 1.0 - m.mask[i];
            }
            (w > 1e-5).then_some((v, w))
        }).collect()
    }

    /// أول لمسة لفرش السحب: نمسك الرؤوس وأوزانها
    pub fn grab_start(&mut self, m: &Mesh, s: &Settings, p: V3, face: usize) {
        self.grabbed.clear();
        self.anchor = p;
        let mut taken: HashMap<u32, usize> = HashMap::new();
        for (k, c) in copies(s).iter().enumerate() {
            let center = apply_copy(s, c, p);
            let mut s2 = *s;
            if s.brush == Brush::Elastic {
                s2.radius *= 1.8;
                s2.falloff = Falloff::Sharp;
            }
            for (v, w) in Self::weights(m, &s2, center, Some(face)) {
                match taken.get(&v) {
                    Some(&i) if self.grabbed[i].1 >= w => {}
                    Some(&i) => self.grabbed[i] = (v, w, k as u8),
                    None => {
                        taken.insert(v, self.grabbed.len());
                        self.grabbed.push((v, w, k as u8));
                    }
                }
            }
        }
    }

    /// تحريك الممسوك لحد نقطة الإصبع الحالية. يرجع الرؤوس الي تغيرت.
    pub fn grab_to(&mut self, m: &mut Mesh, s: &Settings, to: V3) -> Vec<u32> {
        let cs = copies(s);
        let delta = sub(to, self.anchor);
        let grabbed = std::mem::take(&mut self.grabbed);
        let mut changed = Vec::with_capacity(grabbed.len());
        for &(v, w, k) in &grabbed {
            self.remember(m, v);
            let i = v as usize;
            let start = self.before[&v].0;
            let c = &cs[k as usize];
            m.pos[i] = if s.brush == Brush::Pose {
                // تدوير حول مركز الشبكة باتجاه السحب
                let a = norm(apply_copy(s, c, self.anchor));
                let b = norm(apply_copy(s, c, to));
                let axis = norm(cross(a, b));
                if len(axis) > 0.5 { rotate(start, axis, dot(a, b).clamp(-1.0, 1.0).acos() * w) } else { start }
            } else {
                add(start, mul(apply_copy(s, c, delta), w * s.strength.max(0.05) * 2.0f32.min(1.0 / s.strength.max(0.05))))
            };
            changed.push(v);
        }
        self.grabbed = grabbed;
        m.moved(&changed)
    }

    fn jittered(&mut self, p: V3, amount: f32) -> V3 {
        if amount <= 0.0 {
            return p;
        }
        let mut r = || {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (self.seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        };
        add(p, [r() * amount, r() * amount, r() * amount])
    }

    /// طبعة وحدة بمكان اللمس (ويا كل نسخ التناظر). `drag` اتجاه حركة الإصبع.
    pub fn dab(&mut self, m: &mut Mesh, s: &Settings, point: V3, face: usize, drag: V3) -> Vec<u32> {
        let point = self.jittered(point, s.jitter * s.radius);
        let mut changed: Vec<u32> = Vec::new();
        for c in copies(s) {
            let center = apply_copy(s, &c, point);
            let pull = apply_copy(s, &c, drag);
            let w = Self::weights(m, s, center, Some(face));
            if !w.is_empty() {
                self.one(m, s, center, pull, &w);
                changed.extend(w.iter().map(|x| x.0));
            }
        }
        changed.sort_unstable();
        changed.dedup();
        m.moved(&changed)
    }

    fn one(&mut self, m: &mut Mesh, s: &Settings, center: V3, pull: V3, w: &[(u32, f32)]) {
        for &(v, _) in w {
            self.remember(m, v);
        }
        // مستوى المنطقة: معدل المكان والعمودي
        let mut area_n = [0.0; 3];
        let mut area_p = [0.0; 3];
        let mut total = 0.0;
        for &(v, k) in w {
            area_n = add(area_n, mul(m.nor[v as usize], k));
            area_p = add(area_p, mul(m.pos[v as usize], k));
            total += k;
        }
        let n = norm(area_n);
        let c = mul(area_p, 1.0 / total.max(1e-6));
        let sign = if s.invert { -1.0 } else { 1.0 };
        let amp = s.strength * s.radius * 0.12 * sign;
        let st = s.strength;
        let plane = |p: V3, off: f32| dot(sub(p, c), n) - off;
        let mut out: Vec<(u32, V3)> = Vec::with_capacity(w.len());
        for &(v, k) in w {
            let i = v as usize;
            let p = m.pos[i];
            let np = match s.brush {
                Brush::Draw => add(p, mul(n, amp * k)),
                Brush::Sharp => add(p, mul(n, amp * k * k * 1.6)),
                Brush::Clay | Brush::ClayStrips => {
                    // يبني لحد مستوى فوق السطح (الشرائط بحافة حادة وشكل مربع تقريباً)
                    let k2 = if s.brush == Brush::ClayStrips { (k * 3.0).min(1.0) } else { k };
                    let d = plane(p, s.radius * 0.12 * sign);
                    if d * sign < 0.0 { add(p, mul(n, -d * k2 * st * 0.6)) } else { p }
                }
                Brush::Layer => {
                    // ارتفاع ثابت عن مكان البداية مهما تكرر المرور
                    let start = self.before[&v].0;
                    let h = s.radius * 0.18 * st * sign;
                    let cur = dot(sub(p, start), m.nor[i]);
                    let next = cur + h * k * 0.35;
                    let next = if sign > 0.0 { next.min(h.max(cur)) } else { next.max(h.min(cur)) };
                    add(p, mul(m.nor[i], next - cur))
                }
                Brush::Inflate => add(p, mul(m.nor[i], amp * k)),
                Brush::Blob => add(p, mul(norm(add(n, norm(sub(p, center)))), amp * k)),
                Brush::Crease => {
                    let q = add(p, mul(n, -amp * k * k));
                    let side = sub(center, q);
                    let flat = sub(side, mul(n, dot(side, n)));
                    add(q, mul(flat, k * st * 0.25))
                }
                Brush::Pinch => {
                    let side = sub(center, p);
                    let flat = sub(side, mul(n, dot(side, n)));
                    add(p, mul(flat, k * st * 0.3 * sign))
                }
                Brush::SnakeHook => add(p, mul(pull, k)),
                Brush::Smooth => {
                    let near = m.near.get(i);
                    if near.is_empty() {
                        p
                    } else {
                        let avg = mul(near.iter().fold([0.0; 3], |a, &u| add(a, m.pos[u as usize])), 1.0 / near.len() as f32);
                        lerp(p, avg, (k * st).min(1.0))
                    }
                }
                Brush::Flatten => add(p, mul(n, -plane(p, 0.0) * k * st * 0.6)),
                Brush::Scrape => {
                    let d = plane(p, -s.radius * 0.02);
                    if d > 0.0 { add(p, mul(n, -d * k * st)) } else { p }
                }
                Brush::Fill => {
                    let d = plane(p, s.radius * 0.02);
                    if d < 0.0 { add(p, mul(n, -d * k * st)) } else { p }
                }
                Brush::Mask => {
                    m.mask[i] = (m.mask[i] + k * st * sign).clamp(0.0, 1.0);
                    p
                }
                Brush::Grab | Brush::Elastic | Brush::Pose | Brush::Cloth => p,
            };
            out.push((v, np));
        }
        for (v, p) in out {
            m.pos[v as usize] = p;
        }
        if s.brush == Brush::Cloth {
            // ندفع القماش باتجاه السحب (أو للداخل) والأطوال تنحفظ فتطلع طيات
            let ids: Vec<u32> = w.iter().map(|x| x.0).collect();
            let weight: HashMap<u32, f32> = w.iter().copied().collect();
            let push = if len(pull) > 1e-6 { mul(pull, st * 2.0) } else { mul(n, -amp) };
            crate::ops::cloth(m, &ids, |v| mul(push, weight[&v]), 6);
        }
    }
}
