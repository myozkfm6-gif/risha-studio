//! الفيزياء: أجسام صلبة ومرنة وقماش وجسيمات وشعر، ومجالات قوة.
//! النتيجة دائماً «كاش»: مواقع رؤوس كل مجسم لكل إطار.
use crate::math::*;
use crate::mesh::Mesh;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const RIGID: u8 = 1;
pub const PASSIVE: u8 = 2;
pub const SOFT: u8 = 3;
pub const CLOTH: u8 = 4;
pub const PARTICLES: u8 = 5;
pub const HAIR: u8 = 6;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 0 ماكو، 1 صلب فعال، 2 صلب ثابت، 3 مرن، 4 قماش، 5 جسيمات، 6 شعر
    pub kind: u8,
    /// القماش يصطدم بيه
    pub collide: bool,
    pub mass: f32,
    pub friction: f32,
    pub bounce: f32,
    /// شكل التصادم: 0 كرة، 1 صندوق، 2 غلاف محدب، 3 الشبكة
    pub shape: u8,
    pub tension: f32,
    pub compression: f32,
    pub shear: f32,
    pub bending: f32,
    pub goal: f32,
    pub air: f32,
    /// خطوات الحساب لكل إطار
    pub quality: u32,
    pub self_collision: bool,
    pub sewing: f32,
    // الجسيمات والشعر
    pub source: u32,
    pub count: u32,
    pub lifetime: f32,
    pub speed: f32,
    pub random: f32,
    pub size: f32,
    pub spin: f32,
    pub from: f32,
    pub to: f32,
    pub length: f32,
    pub segments: u32,
    pub clump: f32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            kind: 0, collide: false, mass: 1.0, friction: 0.5, bounce: 0.3, shape: 2, tension: 0.9, compression: 0.9, shear: 0.6,
            bending: 0.1, goal: 0.0, air: 0.5, quality: 10, self_collision: false, sewing: 0.0, source: 0, count: 200, lifetime: 40.0,
            speed: 1.5, random: 0.4, size: 0.04, spin: 4.0, from: 0.0, to: 48.0, length: 0.3, segments: 6, clump: 0.0,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Field {
    /// 0 رياح، 1 اضطراب، 2 دوامة، 3 دفع من نقطة
    pub kind: u8,
    pub pos: V3,
    pub dir: V3,
    pub strength: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Joint {
    /// 0 مفصل (محور)، 1 نابض
    pub kind: u8,
    pub a: u32,
    /// صفر = مربوط بالعالم
    pub b: u32,
    pub axis: u8,
    pub stiffness: f32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct World {
    pub gravity: f32,
    pub floor: f32,
    pub floor_on: bool,
    pub fields: Vec<Field>,
    pub joints: Vec<Joint>,
    /// معلومات المشروع واللقطات
    pub meta: crate::studio::Meta,
}

impl Default for World {
    fn default() -> World { World { gravity: 4.0, floor: -1.6, floor_on: true, fields: Vec::new(), joints: Vec::new(), meta: Default::default() } }
}

/// عشوائية ثابتة: نفس الإعدادات تعطي نفس النتيجة دائماً
pub fn rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297a_2d39);
    x ^= x >> 15;
    (x & 0xff_ffff) as f32 / 16_777_215.0
}

fn rand3(seed: u32) -> V3 { [rand(seed) * 2.0 - 1.0, rand(seed + 1) * 2.0 - 1.0, rand(seed + 2) * 2.0 - 1.0] }

/// تسارع المجالات على نقطة
pub fn force(w: &World, p: V3, t: f32) -> V3 {
    let mut a = [0.0, -w.gravity, 0.0];
    for f in &w.fields {
        a = add(a, match f.kind {
            0 => mul(norm(f.dir), f.strength * (1.0 + 0.25 * (t * 7.0 + p[0] * 3.0).sin())),
            1 => {
                let n = [
                    (p[1] * 5.1 + t * 9.0).sin() + (p[2] * 3.7 - t * 5.0).cos(),
                    (p[2] * 4.3 + t * 8.0).sin() + (p[0] * 4.9 + t * 6.0).cos(),
                    (p[0] * 5.7 - t * 7.0).sin() + (p[1] * 3.1 + t * 4.0).cos(),
                ];
                mul(n, f.strength * 0.5)
            }
            2 => {
                let r = sub(p, f.pos);
                let axis = norm(f.dir);
                let flat = sub(r, mul(axis, dot(r, axis)));
                add(mul(cross(axis, norm(flat)), f.strength), mul(norm(flat), -f.strength * 0.3))
            }
            _ => {
                let r = sub(p, f.pos);
                mul(norm(r), f.strength / (1.0 + dot(r, r)))
            }
        });
    }
    a
}

const DIRS: [V3; 13] = [
    [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0],
    [0.577, 0.577, 0.577], [-0.577, 0.577, 0.577], [0.577, -0.577, 0.577], [0.577, 0.577, -0.577],
    [0.707, 0.707, 0.0], [-0.707, 0.707, 0.0], [0.707, 0.0, 0.707], [-0.707, 0.0, 0.707], [0.0, 0.707, 0.707], [0.0, -0.707, 0.707],
];

/// شكل تصادم جاهز من مواقع الإطار
pub enum Shape<'a> {
    Sphere(V3, f32),
    /// مستويات (عمودي، بعد): داخل كلها = داخل الشكل
    Hull(Vec<(V3, f32)>),
    Mesh(&'a [V3], Vec<V3>, HashMap<[i32; 3], Vec<u32>>, f32),
}

impl<'a> Shape<'a> {
    pub fn new(kind: u8, pos: &'a [V3], m: &Mesh) -> Shape<'a> {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in pos {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        match kind {
            0 => {
                let c = mul(add(lo, hi), 0.5);
                Shape::Sphere(c, pos.iter().map(|&p| dist(p, c)).fold(0.0, f32::max))
            }
            1 | 2 => {
                let dirs = if kind == 1 { &DIRS[..3] } else { &DIRS[..] };
                let mut planes = Vec::with_capacity(dirs.len() * 2);
                for &d in dirs {
                    for n in [d, mul(d, -1.0)] {
                        planes.push((n, pos.iter().map(|&p| dot(p, n)).fold(f32::MIN, f32::max)));
                    }
                }
                Shape::Hull(planes)
            }
            _ => {
                let mut nor = vec![[0.0; 3]; pos.len()];
                let mut edge = 0.0;
                for t in &m.tris {
                    let [a, b, c] = t.map(|v| pos[v as usize]);
                    let f = cross(sub(b, a), sub(c, a));
                    for &v in t {
                        nor[v as usize] = add(nor[v as usize], f);
                    }
                    edge += dist(a, b);
                }
                for n in &mut nor {
                    *n = norm(*n);
                }
                let cell = (edge / m.tris.len().max(1) as f32 * 2.0).max(0.02);
                let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
                for (i, p) in pos.iter().enumerate() {
                    grid.entry(key(*p, cell)).or_default().push(i as u32);
                }
                Shape::Mesh(pos, nor, grid, cell)
            }
        }
    }

    /// إذا النقطة داخل الشكل (مع هامش): (اتجاه الإخراج، العمق)
    pub fn contact(&self, p: V3, margin: f32) -> Option<(V3, f32)> {
        match self {
            Shape::Sphere(c, r) => {
                let d = dist(p, *c);
                (d < r + margin).then(|| (norm(sub(p, *c)), r + margin - d))
            }
            Shape::Hull(planes) => {
                let mut best = ([0.0, 1.0, 0.0], f32::MAX);
                for &(n, d) in planes {
                    let depth = d + margin - dot(p, n);
                    if depth <= 0.0 {
                        return None;
                    }
                    if depth < best.1 {
                        best = (n, depth);
                    }
                }
                Some(best)
            }
            Shape::Mesh(pos, nor, grid, cell) => {
                let k = key(p, *cell);
                let mut best: Option<(f32, usize)> = None;
                for x in -1..=1 {
                    for y in -1..=1 {
                        for z in -1..=1 {
                            for &i in grid.get(&[k[0] + x, k[1] + y, k[2] + z]).into_iter().flatten() {
                                let d = dist(p, pos[i as usize]);
                                if best.is_none_or(|b| d < b.0) {
                                    best = Some((d, i as usize));
                                }
                            }
                        }
                    }
                }
                let (_, i) = best?;
                let depth = margin - dot(sub(p, pos[i]), nor[i]);
                (depth > 0.0 && depth < cell * 1.5 + margin).then_some((nor[i], depth))
            }
        }
    }
}

fn key(p: V3, cell: f32) -> [i32; 3] { p.map(|x| (x / cell).floor() as i32) }

/// قيد مسافة
struct Link {
    a: u32,
    b: u32,
    rest: f32,
    /// صلابة الشد والانضغاط
    pull: f32,
    push: f32,
}

/// قماش أو جسم مرن
pub struct Soft {
    pub x: Vec<V3>,
    v: Vec<V3>,
    links: Vec<Link>,
    pinned: Vec<bool>,
    near: Vec<HashSet<u32>>,
    spacing: f32,
    set: Settings,
}

impl Soft {
    pub fn new(m: &Mesh, start: &[V3], set: &Settings) -> Soft {
        let mut links = Vec::new();
        let mut seen: HashMap<(u32, u32), u32> = HashMap::new();
        let mut near = vec![HashSet::new(); start.len()];
        let mut total = 0.0;
        for t in &m.tris {
            for i in 0..3 {
                let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
                let e = (a.min(b), a.max(b));
                let rest = dist(start[a as usize], start[b as usize]);
                match seen.get(&e) {
                    // حافة مشتركة: نربط الرأسين المتقابلين (ثني، أو قص إذا الحافة قطر)
                    Some(&other) => {
                        let diagonal = m.hidden.contains(&e);
                        let k = if diagonal { set.shear } else { set.bending };
                        links.push(Link { a: c, b: other, rest: dist(start[c as usize], start[other as usize]), pull: k, push: k });
                    }
                    None => {
                        seen.insert(e, c);
                        links.push(Link { a, b, rest, pull: set.tension, push: set.compression });
                        near[a as usize].insert(b);
                        near[b as usize].insert(a);
                        total += rest;
                    }
                }
            }
        }
        let spacing = total / seen.len().max(1) as f32;
        if set.sewing > 0.0 {
            // خياطة: حواف مفتوحة قريبة من بعض وما متصلة
            let mut uses: HashMap<(u32, u32), u32> = HashMap::new();
            for t in &m.tris {
                for i in 0..3 {
                    let (a, b) = (t[i], t[(i + 1) % 3]);
                    *uses.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            let border: HashSet<u32> = uses.iter().filter(|u| *u.1 == 1).flat_map(|u| [(u.0).0, (u.0).1]).collect();
            let list: Vec<u32> = border.iter().copied().collect();
            for &a in &list {
                let best = list.iter().copied().filter(|&b| b > a && !near[a as usize].contains(&b))
                    .map(|b| (dist(start[a as usize], start[b as usize]), b))
                    .filter(|x| x.0 < spacing * 4.0)
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((_, b)) = best {
                    links.push(Link { a, b, rest: 0.0, pull: set.sewing * 0.2, push: 0.0 });
                }
            }
        }
        let pinned = (0..start.len()).map(|i| m.mask.get(i).copied().unwrap_or(0.0) > 0.5).collect();
        Soft { x: start.to_vec(), v: vec![[0.0; 3]; start.len()], links, pinned, near, spacing, set: set.clone() }
    }

    pub fn step(&mut self, target: &[V3], colliders: &[(Shape, f32, f32)], w: &World, t: f32, h: f32) {
        let n = self.x.len();
        let old = self.x.clone();
        let drag = (1.0 - self.set.air * h * 3.0).clamp(0.0, 1.0);
        for i in 0..n {
            if self.pinned[i] {
                self.x[i] = target[i];
                continue;
            }
            self.v[i] = mul(add(self.v[i], mul(force(w, self.x[i], t), h)), drag);
            self.x[i] = add(self.x[i], mul(self.v[i], h));
        }
        for round in 0..4 {
            for (k, l) in self.links.iter().enumerate() {
                let k = if round % 2 == 0 { l } else { &self.links[self.links.len() - 1 - k] };
                let (a, b) = (k.a as usize, k.b as usize);
                let d = sub(self.x[b], self.x[a]);
                let len_ = len(d);
                if len_ < 1e-7 {
                    continue;
                }
                let stiff = if len_ > k.rest { k.pull } else { k.push };
                let c = mul(d, (len_ - k.rest) / len_ * stiff.clamp(0.0, 1.0));
                let (wa, wb) = (!self.pinned[a] as u8 as f32, !self.pinned[b] as u8 as f32);
                if wa + wb > 0.0 {
                    self.x[a] = add(self.x[a], mul(c, wa / (wa + wb)));
                    self.x[b] = sub(self.x[b], mul(c, wb / (wa + wb)));
                }
            }
        }
        if self.set.goal > 0.0 {
            for i in 0..n {
                self.x[i] = lerp(self.x[i], target[i], (self.set.goal * h * 30.0).clamp(0.0, 1.0));
            }
        }
        if self.set.self_collision {
            let min = self.spacing * 0.8;
            let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
            for i in 0..n {
                grid.entry(key(self.x[i], min)).or_default().push(i as u32);
            }
            for i in 0..n {
                let k = key(self.x[i], min);
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            for &j in grid.get(&[k[0] + dx, k[1] + dy, k[2] + dz]).into_iter().flatten() {
                                let j = j as usize;
                                if j <= i || self.near[i].contains(&(j as u32)) {
                                    continue;
                                }
                                let d = sub(self.x[j], self.x[i]);
                                let l = len(d);
                                if l < min && l > 1e-7 {
                                    let c = mul(d, (min - l) / l * 0.5);
                                    if !self.pinned[i] { self.x[i] = sub(self.x[i], c); }
                                    if !self.pinned[j] { self.x[j] = add(self.x[j], c); }
                                }
                            }
                        }
                    }
                }
            }
        }
        for i in 0..n {
            if self.pinned[i] {
                continue;
            }
            let mut hit: Option<(V3, f32)> = None;
            for (shape, friction, _) in colliders {
                if let Some((normal, depth)) = shape.contact(self.x[i], 0.015) {
                    self.x[i] = add(self.x[i], mul(normal, depth));
                    hit = Some((normal, *friction));
                }
            }
            if w.floor_on && self.x[i][1] < w.floor {
                self.x[i][1] = w.floor;
                hit = Some(([0.0, 1.0, 0.0], self.set.friction));
            }
            let mut v = mul(sub(self.x[i], old[i]), 1.0 / h);
            if let Some((normal, friction)) = hit {
                let along = mul(normal, dot(v, normal));
                v = mul(sub(v, along), (1.0 - friction).clamp(0.0, 1.0));
            }
            self.v[i] = v;
        }
    }
}

type M3 = [V3; 3];

fn turn(r: &M3, p: V3) -> V3 { add(add(mul(r[0], p[0]), mul(r[1], p[1])), mul(r[2], p[2])) }

/// جسم صلب بمحاور ودوران وسرعتين
pub struct Rigid {
    local: Vec<V3>,
    pub at: V3,
    rot: M3,
    v: V3,
    w: V3,
    mass: f32,
    /// معكوس القصور (تقريب صندوق)
    inertia: V3,
    samples: Vec<usize>,
    pub set: Settings,
}

impl Rigid {
    pub fn new(start: &[V3], set: &Settings) -> Rigid {
        let at = mul(start.iter().fold([0.0; 3], |a, &p| add(a, p)), 1.0 / start.len().max(1) as f32);
        let local: Vec<V3> = start.iter().map(|&p| sub(p, at)).collect();
        let mut size = [1e-3f32; 3];
        for p in &local {
            for i in 0..3 {
                size[i] = size[i].max(p[i].abs() * 2.0);
            }
        }
        let mass = set.mass.max(0.01);
        let inertia = [0, 1, 2].map(|i| 12.0 / (mass * (size[(i + 1) % 3].powi(2) + size[(i + 2) % 3].powi(2))));
        // عينات التلامس: أبعد رأس بكل اتجاه، وبعدها عينات متباعدة
        let mut samples: Vec<usize> = Vec::new();
        for d in DIRS {
            for n in [d, mul(d, -1.0)] {
                if let Some(i) = (0..local.len()).max_by(|&a, &b| dot(local[a], n).total_cmp(&dot(local[b], n))) {
                    samples.push(i);
                }
            }
        }
        samples.extend((0..local.len()).step_by((local.len() / 300).max(1)));
        samples.sort_unstable();
        samples.dedup();
        Rigid { local, at, rot: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], v: [0.0; 3], w: [0.0; 3], mass, inertia, samples, set: set.clone() }
    }

    pub fn positions(&self) -> Vec<V3> { self.local.iter().map(|&p| add(self.at, turn(&self.rot, p))).collect() }

    fn inv_inertia(&self, x: V3) -> V3 {
        let local = [0, 1, 2].map(|i| dot(self.rot[i], x) * self.inertia[i]);
        turn(&self.rot, local)
    }

    fn impulse(&mut self, r: V3, j: V3) {
        self.v = add(self.v, mul(j, 1.0 / self.mass));
        self.w = add(self.w, self.inv_inertia(cross(r, j)));
    }

    fn velocity(&self, r: V3) -> V3 { add(self.v, cross(self.w, r)) }

    /// مقاومة الجسم للدفع باتجاه n عند r
    fn give(&self, r: V3, n: V3) -> f32 { 1.0 / self.mass + dot(cross(self.inv_inertia(cross(r, n)), r), n) }

    fn integrate(&mut self, w: &World, t: f32, h: f32) {
        self.v = add(self.v, mul(force(w, self.at, t), h));
        self.v = mul(self.v, 1.0 - 0.05 * h);
        self.w = mul(self.w, 1.0 - 0.3 * h);
        self.at = add(self.at, mul(self.v, h));
        let speed = len(self.w);
        if speed > 1e-6 {
            let axis = mul(self.w, 1.0 / speed);
            self.rot = self.rot.map(|c| rotate(c, axis, speed * h));
            // إعادة التعامد
            let x = norm(self.rot[0]);
            let y = norm(sub(self.rot[1], mul(x, dot(self.rot[1], x))));
            self.rot = [x, y, cross(x, y)];
        }
    }

    /// تلامس مع سطح ثابت
    fn resolve(&mut self, p: V3, n: V3, depth: f32, friction: f32, bounce: f32) {
        let r = sub(p, self.at);
        let v = self.velocity(r);
        let vn = dot(v, n);
        if vn < 0.0 {
            let e = if vn < -0.4 { bounce } else { 0.0 };
            let j = -(1.0 + e) * vn / self.give(r, n);
            self.impulse(r, mul(n, j));
            let side = sub(v, mul(n, vn));
            let s = len(side);
            if s > 1e-5 {
                let d = mul(side, -1.0 / s);
                self.impulse(r, mul(d, (s / self.give(r, d)).min(friction * j)));
            }
        }
        self.at = add(self.at, mul(n, depth * 0.3));
    }
}

/// خطوة للأجسام الصلبة: تكامل وتلامسات ومفاصل
pub fn step_rigid(bodies: &mut [(u32, Rigid)], walls: &[(Shape, f32, f32)], meshes: &[&Mesh], anchors: &mut HashMap<usize, (V3, V3)>, w: &World, t: f32, h: f32) {
    for (_, b) in bodies.iter_mut() {
        b.integrate(w, t, h);
    }
    for i in 0..bodies.len() {
        let pos = bodies[i].1.positions();
        let samples = bodies[i].1.samples.clone();
        let (friction, bounce) = (bodies[i].1.set.friction, bodies[i].1.set.bounce);
        // أعمق تلامس لكل سطح حتى ما تتراكم الدفعات
        for &v in &samples {
            let p = pos[v];
            if w.floor_on && p[1] < w.floor {
                bodies[i].1.resolve(p, [0.0, 1.0, 0.0], (w.floor - p[1]) / 4.0, friction, bounce);
            }
            for (shape, f, e) in walls {
                if let Some((n, depth)) = shape.contact(p, 0.0) {
                    bodies[i].1.resolve(p, n, depth / 4.0, (friction + f) * 0.5, bounce.max(*e));
                }
            }
        }
        for j in 0..bodies.len() {
            if i == j || w.joints.iter().any(|k| (k.a == bodies[i].0 && k.b == bodies[j].0) || (k.b == bodies[i].0 && k.a == bodies[j].0)) {
                continue;
            }
            let other = bodies[j].1.positions();
            let shape = Shape::new(bodies[j].1.set.shape, &other, meshes[j]);
            for &v in &samples {
                let p = bodies[i].1.positions_at(v);
                let Some((n, depth)) = shape.contact(p, 0.0) else { continue };
                let (ra, rb) = (sub(p, bodies[i].1.at), sub(p, bodies[j].1.at));
                let vn = dot(sub(bodies[i].1.velocity(ra), bodies[j].1.velocity(rb)), n);
                let (ma, mb) = (bodies[i].1.mass, bodies[j].1.mass);
                if vn < 0.0 {
                    let e = if vn < -0.4 { bounce } else { 0.0 };
                    let imp = -(1.0 + e) * vn / (bodies[i].1.give(ra, n) + bodies[j].1.give(rb, n));
                    bodies[i].1.impulse(ra, mul(n, imp));
                    bodies[j].1.impulse(rb, mul(n, -imp));
                }
                bodies[i].1.at = add(bodies[i].1.at, mul(n, depth * 0.1 * mb / (ma + mb)));
                bodies[j].1.at = sub(bodies[j].1.at, mul(n, depth * 0.1 * ma / (ma + mb)));
            }
        }
    }
    for (k, joint) in w.joints.iter().enumerate() {
        let Some(a) = bodies.iter().position(|b| b.0 == joint.a) else { continue };
        let b = bodies.iter().position(|b| b.0 == joint.b);
        let anchor = *anchors.entry(k).or_insert_with(|| {
            let pa = bodies[a].1.at;
            let pb = b.map_or(add(pa, [0.0, 0.8, 0.0]), |b| bodies[b].1.at);
            let mid = lerp(pa, pb, 0.5);
            // المفصل: نقطة وحدة بإحداثيات كل جسم. النابض: المركزين والطول الأصلي
            if joint.kind == 0 {
                (sub(mid, pa), b.map_or(mid, |b| sub(mid, bodies[b].1.at)))
            } else {
                ([dist(pa, pb), 0.0, 0.0], pb)
            }
        });
        if joint.kind == 1 {
            let pa = bodies[a].1.at;
            let pb = b.map_or(anchor.1, |b| bodies[b].1.at);
            let d = sub(pb, pa);
            let stretch = len(d) - anchor.0[0];
            let dir = norm(d);
            let rel = dot(sub(b.map_or([0.0; 3], |b| bodies[b].1.v), bodies[a].1.v), dir);
            let f = mul(dir, (stretch * joint.stiffness * 40.0 + rel * 1.5) * h);
            bodies[a].1.impulse([0.0; 3], f);
            if let Some(b) = b {
                bodies[b].1.impulse([0.0; 3], mul(f, -1.0));
            }
            continue;
        }
        let ra = turn(&bodies[a].1.rot, anchor.0);
        let pa = add(bodies[a].1.at, ra);
        let (rb, pb) = match b {
            Some(b) => {
                let r = turn(&bodies[b].1.rot, anchor.1);
                (r, add(bodies[b].1.at, r))
            }
            None => ([0.0; 3], anchor.1),
        };
        let err = sub(pb, pa);
        let rel = sub(b.map_or([0.0; 3], |b| bodies[b].1.velocity(rb)), bodies[a].1.velocity(ra));
        let want = add(rel, mul(err, 0.2 / h));
        for axis in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            let give = bodies[a].1.give(ra, axis) + b.map_or(0.0, |b| bodies[b].1.give(rb, axis));
            let j = mul(axis, dot(want, axis) / give * 0.8);
            bodies[a].1.impulse(ra, j);
            if let Some(b) = b {
                bodies[b].1.impulse(rb, mul(j, -1.0));
            }
        }
        // دوران حول محور المفصل بس
        let mut axis = [0.0; 3];
        axis[(joint.axis % 3) as usize] = 1.0;
        bodies[a].1.w = mul(axis, dot(bodies[a].1.w, axis));
        if let Some(b) = b {
            bodies[b].1.w = mul(axis, dot(bodies[b].1.w, axis));
        }
    }
}

impl Rigid {
    fn positions_at(&self, i: usize) -> V3 { add(self.at, turn(&self.rot, self.local[i])) }
}

// ───── الجسيمات ─────

const OCTA: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];
const OCTA_TRIS: [[u32; 3]; 8] = [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]];

pub fn particle_mesh(count: usize) -> Mesh {
    let mut pos = Vec::with_capacity(count * 6);
    let mut tris = Vec::with_capacity(count * 8);
    for i in 0..count {
        let base = pos.len() as u32;
        // متباعدة قليلاً حتى ما تندمج رؤوسها
        let at = [rand(i as u32 * 3) - 0.5, rand(i as u32 * 3 + 1) - 0.5, rand(i as u32 * 3 + 2) - 0.5];
        pos.extend(OCTA.iter().map(|&d| add(at, mul(d, 0.02))));
        tris.extend(OCTA_TRIS.iter().map(|t| t.map(|v| v + base)));
    }
    Mesh::new(pos, tris)
}

/// مواقع رؤوس كل الجسيمات لكل إطار. emitter(f) = مواقع وعموديات مصدر الإطار
pub fn particles(set: &Settings, w: &World, frames: u32, emitter: &dyn Fn(u32) -> (Vec<V3>, Vec<V3>)) -> Vec<Vec<V3>> {
    struct P { born: f32, x: V3, v: V3, alive: bool }
    let count = set.count.clamp(1, 2000) as usize;
    let span = (set.to - set.from).max(0.0);
    let mut list: Vec<P> = (0..count).map(|i| P { born: set.from + span * i as f32 / count as f32, x: [0.0; 3], v: [0.0; 3], alive: false }).collect();
    let mut out = Vec::with_capacity(frames as usize + 1);
    let h = 1.0 / 24.0 / 2.0;
    for f in 0..=frames {
        let (pos, nor) = emitter(f);
        let mut verts = Vec::with_capacity(count * 6);
        for (i, p) in list.iter_mut().enumerate() {
            let seed = i as u32 * 17 + 5;
            let age = f as f32 - p.born;
            if age >= 0.0 && !p.alive && !pos.is_empty() && age < 1.0 {
                let v = (rand(seed) * pos.len() as f32) as usize % pos.len();
                p.x = pos[v];
                p.v = add(mul(nor[v], set.speed), mul(rand3(seed + 1), set.random * set.speed));
                p.alive = true;
            }
            let life = set.lifetime * (1.0 - 0.3 * rand(seed + 9));
            let visible = p.alive && age < life;
            let size = if visible { set.size * (1.0 - 0.5 * (age / life).clamp(0.0, 1.0)) } else { 0.0 };
            let axis = norm(rand3(seed + 4));
            let angle = set.spin * age.max(0.0) / 24.0;
            verts.extend(OCTA.iter().map(|&d| add(p.x, mul(rotate(d, axis, angle), size))));
            if visible {
                for _ in 0..2 {
                    p.v = add(p.v, mul(force(w, p.x, f as f32 / 24.0), h));
                    p.x = add(p.x, mul(p.v, h));
                    if w.floor_on && p.x[1] < w.floor {
                        p.x[1] = w.floor;
                        p.v = [p.v[0] * (1.0 - set.friction), -p.v[1] * set.bounce, p.v[2] * (1.0 - set.friction)];
                    }
                }
            }
        }
        out.push(verts);
    }
    out
}

// ───── الشعر ─────

/// جذور الخصل: (مثلث، وزن 1، وزن 2) موزعة حسب المساحة
pub fn roots(m: &Mesh, count: usize) -> Vec<(usize, f32, f32)> {
    let mut sum = 0.0;
    let areas: Vec<f32> = (0..m.tris.len()).map(|f| { sum += len(m.face_cross(f)); sum }).collect();
    (0..count).map(|i| {
        let pick = rand(i as u32 * 7 + 3) * sum;
        let f = areas.partition_point(|&a| a < pick).min(m.tris.len().saturating_sub(1));
        let (mut u, mut v) = (rand(i as u32 * 7 + 4), rand(i as u32 * 7 + 5));
        if u + v > 1.0 {
            u = 1.0 - u;
            v = 1.0 - v;
        }
        (f, u, v)
    }).collect()
}

fn root_at(m: &Mesh, pos: &[V3], r: (usize, f32, f32)) -> (V3, V3) {
    let [a, b, c] = m.tris[r.0].map(|v| pos[v as usize]);
    (add(a, add(mul(sub(b, a), r.1), mul(sub(c, a), r.2))), norm(cross(sub(b, a), sub(c, a))))
}

fn ribbon(nodes: &[V3], normal: V3, width: f32, out: &mut Vec<V3>) {
    for (i, &p) in nodes.iter().enumerate() {
        let dir = if i + 1 < nodes.len() { sub(nodes[i + 1], p) } else { sub(p, nodes[i - 1]) };
        let side = norm(cross(dir, add(normal, [0.013, 0.007, 0.019])));
        let w = width * (1.0 - 0.85 * i as f32 / (nodes.len() - 1) as f32);
        out.push(add(p, mul(side, w)));
        out.push(sub(p, mul(side, w)));
    }
}

pub fn hair_mesh(m: &Mesh, set: &Settings) -> Mesh {
    let count = set.count.clamp(1, 1500) as usize;
    let segs = set.segments.clamp(2, 12) as usize;
    let (mut pos, mut tris) = (Vec::new(), Vec::new());
    for (i, r) in roots(m, count).into_iter().enumerate() {
        let (p, n) = root_at(m, &m.pos, r);
        let base = pos.len() as u32;
        let nodes: Vec<V3> = (0..=segs).map(|k| add(p, mul(n, set.length * k as f32 / segs as f32))).collect();
        ribbon(&nodes, rand3(i as u32), set.size * 0.25, &mut pos);
        for k in 0..segs as u32 {
            let a = base + k * 2;
            tris.push([a, a + 1, a + 3]);
            tris.push([a, a + 3, a + 2]);
        }
    }
    Mesh::new(pos, tris)
}

pub fn hair(source: &Mesh, set: &Settings, w: &World, frames: u32, emitter: &dyn Fn(u32) -> Vec<V3>) -> Vec<Vec<V3>> {
    let count = set.count.clamp(1, 1500) as usize;
    let segs = set.segments.clamp(2, 12) as usize;
    let list = roots(source, count);
    let step = set.length / segs as f32;
    let start = emitter(0);
    let mut nodes: Vec<Vec<V3>> = list.iter().map(|&r| {
        let (p, n) = root_at(source, &start, r);
        (0..=segs).map(|k| add(p, mul(n, step * k as f32))).collect()
    }).collect();
    let mut old = nodes.clone();
    let mut out = Vec::with_capacity(frames as usize + 1);
    let h = 1.0 / 24.0 / 4.0;
    // الدليل: كل 8 خصل تتبع أولها
    for f in 0..=frames {
        let pos = emitter(f);
        let shape = Shape::new(3, &pos, source);
        for _ in 0..4 {
            for (s, strand) in nodes.iter_mut().enumerate() {
                let (p, n) = root_at(source, &pos, list[s]);
                strand[0] = p;
                for k in 1..=segs {
                    let now = strand[k];
                    let v = mul(sub(now, old[s][k]), 0.9);
                    old[s][k] = now;
                    let a = force(w, now, f as f32 / 24.0);
                    let mut x = add(add(now, v), mul(a, h * h));
                    // تميل للرجوع لاتجاه النمو (أقوى عند الجذر)
                    let rest = add(strand[k - 1], mul(n, step));
                    x = lerp(x, rest, 0.02 * (1.0 - k as f32 / (segs + 1) as f32));
                    x = add(strand[k - 1], mul(norm(sub(x, strand[k - 1])), step));
                    if let Some((normal, depth)) = shape.contact(x, set.size * 0.2) {
                        x = add(x, mul(normal, depth));
                    }
                    strand[k] = x;
                }
            }
        }
        let mut verts = Vec::with_capacity(count * (segs + 1) * 2);
        for s in 0..count {
            let guide = s - s % 8;
            let shown: Vec<V3> = (0..=segs).map(|k| {
                let u = k as f32 / segs as f32;
                lerp(nodes[s][k], nodes[guide][k], set.clump.clamp(0.0, 1.0) * u)
            }).collect();
            ribbon(&shown, rand3(s as u32), set.size * 0.25, &mut verts);
        }
        out.push(verts);
    }
    out
}
