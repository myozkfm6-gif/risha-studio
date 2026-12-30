//! المنحنيات: بيزيه ومسار، بنصف قطر وميلان لكل نقطة، وتتحول لأنبوب أو شريط.
use crate::math::*;
use crate::mesh::Mesh;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Point {
    pub co: V3,
    /// مقبض المماس (للبيزيه)، صفر = تلقائي
    pub handle: V3,
    pub radius: f32,
    pub tilt: f32,
}

#[derive(Clone)]
pub struct Curve {
    /// false = مسار يمر بالنقاط، true = بيزيه بمقابض
    pub bezier: bool,
    pub points: Vec<Point>,
    /// سمك الأنبوب
    pub bevel: f32,
    /// ارتفاع السحب (يطلع شريط أو مقطع مستطيل مدور)
    pub extrude: f32,
    pub cyclic: bool,
}

pub const SIDES: usize = 12;
const STEPS: usize = 12;

impl Curve {
    pub fn new(bezier: bool) -> Curve {
        let p = |x: f32, y: f32| Point { co: [x, y, 0.0], handle: [0.0; 3], radius: 1.0, tilt: 0.0 };
        Curve { bezier, points: vec![p(-1.0, 0.0), p(-0.3, 0.6), p(0.3, -0.6), p(1.0, 0.0)], bevel: 0.08, extrude: 0.0, cyclic: false }
    }

    fn at(&self, i: isize) -> &Point {
        let n = self.points.len() as isize;
        let i = if self.cyclic { i.rem_euclid(n) } else { i.clamp(0, n - 1) };
        &self.points[i as usize]
    }

    fn handle(&self, i: isize) -> V3 {
        let p = self.at(i);
        if self.bezier && len(p.handle) > 1e-6 {
            p.handle
        } else {
            mul(sub(self.at(i + 1).co, self.at(i - 1).co), 1.0 / 6.0)
        }
    }

    pub fn segments(&self) -> usize {
        if self.points.len() < 2 { 0 } else if self.cyclic { self.points.len() } else { self.points.len() - 1 }
    }

    /// (موقع، نصف قطر، ميلان) على القطعة i عند t
    fn eval(&self, i: usize, t: f32) -> (V3, f32, f32) {
        let (a, b) = (self.at(i as isize), self.at(i as isize + 1));
        let (p1, p2) = (add(a.co, self.handle(i as isize)), sub(b.co, self.handle(i as isize + 1)));
        let u = 1.0 - t;
        let p = add(add(mul(a.co, u * u * u), mul(p1, 3.0 * u * u * t)), add(mul(p2, 3.0 * u * t * t), mul(b.co, t * t * t)));
        (p, a.radius + (b.radius - a.radius) * t, a.tilt + (b.tilt - a.tilt) * t)
    }

    /// العينات على طول المنحني
    pub fn samples(&self) -> Vec<(V3, f32, f32)> {
        let n = self.segments();
        let mut out = Vec::new();
        for i in 0..n {
            for s in 0..STEPS {
                out.push(self.eval(i, s as f32 / STEPS as f32));
            }
        }
        if n > 0 && !self.cyclic {
            out.push(self.eval(n - 1, 1.0));
        }
        out
    }

    /// موقع على المنحني بنسبة 0..1 من طوله (لمسار الكاميرا)
    pub fn along(&self, t: f32) -> V3 {
        let s = self.samples();
        if s.is_empty() {
            return self.points.first().map_or([0.0; 3], |p| p.co);
        }
        let mut lens = vec![0.0];
        for i in 1..s.len() {
            lens.push(lens[i - 1] + dist(s[i - 1].0, s[i].0));
        }
        let want = t.clamp(0.0, 1.0) * lens[lens.len() - 1];
        let i = lens.partition_point(|&l| l < want).clamp(1, s.len() - 1);
        let k = (want - lens[i - 1]) / (lens[i] - lens[i - 1]).max(1e-9);
        lerp(s[i - 1].0, s[i].0, k.clamp(0.0, 1.0))
    }

    pub fn mesh(&self) -> Mesh {
        let s = self.samples();
        let rings = s.len();
        if rings < 2 {
            return Mesh::cube(1);
        }
        let mut pos = Vec::with_capacity(rings * SIDES + 2);
        let mut frame = [0.0, 0.0, 1.0];
        let bevel = self.bevel.max(0.004);
        for i in 0..rings {
            let prev = s[if i > 0 { i - 1 } else if self.cyclic { rings - 1 } else { 0 }].0;
            let next = s[if i + 1 < rings { i + 1 } else if self.cyclic { 0 } else { i }].0;
            let t = norm(sub(next, prev));
            // نقل متوازي: نحافظ على الإطار حتى ما يلتوي
            let mut u = sub(frame, mul(t, dot(frame, t)));
            if len(u) < 1e-4 {
                u = sub([0.0, 1.0, 0.0], mul(t, t[1]));
            }
            frame = norm(u);
            let x = rotate(frame, t, s[i].2);
            let y = cross(t, x);
            for k in 0..SIDES {
                let a = (k as f32 + 0.5) / SIDES as f32 * std::f32::consts::TAU;
                let h = a.sin() * bevel + self.extrude * if a.sin() >= 0.0 { 1.0 } else { -1.0 };
                pos.push(add(s[i].0, add(mul(x, a.cos() * bevel * s[i].1), mul(y, h * s[i].1))));
            }
        }
        let mut tris = Vec::new();
        let last = if self.cyclic { rings } else { rings - 1 };
        for i in 0..last {
            for k in 0..SIDES {
                let v = |r: usize, k: usize| ((r % rings) * SIDES + k % SIDES) as u32;
                let q = [v(i, k), v(i, k + 1), v(i + 1, k + 1), v(i + 1, k)];
                tris.push([q[0], q[1], q[2]]);
                tris.push([q[0], q[2], q[3]]);
            }
        }
        if !self.cyclic {
            for (end, ring) in [(0, 0), (1, rings - 1)] {
                let c = pos.len() as u32;
                pos.push(s[ring].0);
                for k in 0..SIDES {
                    let a = (ring * SIDES + k) as u32;
                    let b = (ring * SIDES + (k + 1) % SIDES) as u32;
                    tris.push(if end == 0 { [c, b, a] } else { [c, a, b] });
                }
            }
        }
        let mut m = Mesh::new(pos, tris);
        m.curve = Some(Box::new(self.clone()));
        m
    }
}
