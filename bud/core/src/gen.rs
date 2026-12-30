//! مولدات العمارة والطبيعة والأثاث. كلها تبني شبكة عادية تكدر تنحتها وتعدلها بعدين.
//! القياسات بوحدة المشهد (المتر)، والأرضية عند y = 0.
use crate::math::*;
use crate::mesh::Mesh;
use std::f32::consts::{PI, TAU};

/// يجمع أجزاء ملونة بشبكة وحدة
#[derive(Default)]
pub struct Build {
    pos: Vec<V3>,
    tris: Vec<[u32; 3]>,
    col: Vec<V3>,
}

impl Build {
    fn v(&mut self, p: V3, c: V3) -> u32 {
        self.pos.push(p);
        self.col.push(c);
        (self.pos.len() - 1) as u32
    }

    /// وجه رباعي برؤوس خاصة به (حواف حادة)، ترتيبها عكس عقرب الساعة من برّه
    pub fn quad(&mut self, q: [V3; 4], c: V3) {
        let i = q.map(|p| self.v(p, c));
        self.tris.push([i[0], i[1], i[2]]);
        self.tris.push([i[0], i[2], i[3]]);
    }

    pub fn tri(&mut self, q: [V3; 3], c: V3) {
        let i = q.map(|p| self.v(p, c));
        self.tris.push(i);
    }

    /// صندوق من أصغر زاوية لأكبر زاوية
    pub fn cuboid(&mut self, a: V3, b: V3, c: V3) {
        let p = |x: usize, y: usize, z: usize| [[a[0], b[0]][x], [a[1], b[1]][y], [a[2], b[2]][z]];
        self.quad([p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)], c);
        self.quad([p(1, 0, 0), p(0, 0, 0), p(0, 1, 0), p(1, 1, 0)], c);
        self.quad([p(1, 0, 1), p(1, 0, 0), p(1, 1, 0), p(1, 1, 1)], c);
        self.quad([p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)], c);
        self.quad([p(0, 1, 1), p(1, 1, 1), p(1, 1, 0), p(0, 1, 0)], c);
        self.quad([p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)], c);
    }

    /// أنبوب بين نقطتين بنصف قطر لكل طرف (مخروط إذا الثاني صفر)
    pub fn tube(&mut self, a: V3, b: V3, ra: f32, rb: f32, n: usize, c: V3, caps: bool) {
        let axis = norm(sub(b, a));
        let u = norm(cross(axis, if axis[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
        let w = cross(axis, u);
        let ring = |o: V3, r: f32, k: usize| {
            let t = k as f32 / n as f32 * TAU;
            add(o, add(mul(u, r * t.cos()), mul(w, r * t.sin())))
        };
        let lo: Vec<u32> = (0..n).map(|k| self.v(ring(a, ra, k), c)).collect();
        let hi: Vec<u32> = (0..n).map(|k| self.v(ring(b, rb, k), c)).collect();
        for k in 0..n {
            let j = (k + 1) % n;
            self.tris.push([lo[k], lo[j], hi[j]]);
            if rb > 1e-6 {
                self.tris.push([lo[k], hi[j], hi[k]]);
            }
        }
        if caps {
            for k in 1..n - 1 {
                self.tri([ring(a, ra, 0), ring(a, ra, k + 1), ring(a, ra, k)], c);
                if rb > 1e-6 {
                    self.tri([ring(b, rb, 0), ring(b, rb, k), ring(b, rb, k + 1)], c);
                }
            }
        }
    }

    /// كرة صغيرة أو مفلطحة
    pub fn blob(&mut self, o: V3, r: V3, n: usize, c: V3) {
        let rows = n / 2 + 1;
        let start = self.pos.len() as u32;
        for i in 0..=rows {
            let t = i as f32 / rows as f32 * PI;
            for k in 0..n {
                let f = k as f32 / n as f32 * TAU;
                self.v(add(o, [r[0] * t.sin() * f.cos(), r[1] * t.cos(), -r[2] * t.sin() * f.sin()]), c);
            }
        }
        for i in 0..rows {
            for k in 0..n {
                let at = |i: usize, k: usize| start + (i * n + k % n) as u32;
                let (a, b, cc, d) = (at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1));
                if i + 1 < rows {
                    self.tris.push([a, b, cc]);
                }
                if i > 0 {
                    self.tris.push([a, cc, d]);
                }
            }
        }
    }

    pub fn append(&mut self, m: &Mesh, offset: V3, scale: f32, turn: f32) {
        let start = self.pos.len() as u32;
        let (s, c) = turn.sin_cos();
        for (i, p) in m.pos.iter().enumerate() {
            let q = [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c];
            self.pos.push(add(mul(q, scale), offset));
            self.col.push(m.paint.colors.get(i).copied().unwrap_or([1.0; 3]));
        }
        self.tris.extend(m.tris.iter().map(|t| t.map(|v| v + start)));
    }

    pub fn len(&self) -> usize {
        self.tris.len()
    }

    pub fn mesh(self) -> Mesh {
        let col = self.col;
        let mut m = Mesh::new(self.pos, self.tris);
        m.paint.colors = col;
        m
    }
}

/// عشوائية ثابتة حسب البذرة حتى نفس الرقم يطلع نفس الشكل
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed.wrapping_mul(2654435761).max(1))
    }
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

/// ضوضاء ناعمة بين 0 و 1
pub fn noise(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let h = |i: i32, j: i32, k: i32| {
        let mut n = (i as u32).wrapping_mul(374761393) ^ (j as u32).wrapping_mul(668265263) ^ (k as u32).wrapping_mul(2147483647) ^ seed.wrapping_mul(2246822519);
        n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    let (i, j, k) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v, w) = (s(x - x.floor()), s(y - y.floor()), s(z - z.floor()));
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(
        l(l(h(i, j, k), h(i + 1, j, k), u), l(h(i, j + 1, k), h(i + 1, j + 1, k), u), v),
        l(l(h(i, j, k + 1), h(i + 1, j, k + 1), u), l(h(i, j + 1, k + 1), h(i + 1, j + 1, k + 1), u), v),
        w,
    )
}

const WALL: V3 = [0.86, 0.80, 0.70];
const WOOD: V3 = [0.55, 0.36, 0.20];
const DARK_WOOD: V3 = [0.36, 0.22, 0.13];
const GLASS: V3 = [0.55, 0.75, 0.88];
const METAL: V3 = [0.75, 0.74, 0.70];
const STONE: V3 = [0.62, 0.61, 0.58];
const TILE: V3 = [0.66, 0.28, 0.20];
const LEAF: V3 = [0.28, 0.52, 0.22];

pub fn plane(size: f32, cuts: usize) -> Mesh {
    let n = cuts.clamp(1, 200);
    let mut pos = Vec::new();
    let mut tris = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            pos.push([(i as f32 / n as f32 - 0.5) * size, 0.0, (j as f32 / n as f32 - 0.5) * size]);
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32 + 2, a + n as u32 + 1);
            tris.push([a, d, c]);
            tris.push([a, c, b]);
        }
    }
    Mesh::new(pos, tris)
}

pub fn cylinder(r: f32, h: f32, n: usize) -> Mesh {
    let mut b = Build::default();
    b.tube([0.0, -h / 2.0, 0.0], [0.0, h / 2.0, 0.0], r, r, n.clamp(3, 128), [1.0; 3], true);
    b.mesh()
}

pub fn cone(r: f32, h: f32, n: usize) -> Mesh {
    let mut b = Build::default();
    b.tube([0.0, -h / 2.0, 0.0], [0.0, h / 2.0, 0.0], r, 0.0, n.clamp(3, 128), [1.0; 3], true);
    b.mesh()
}

pub fn torus(big: f32, small: f32, n: usize) -> Mesh {
    let n = n.clamp(6, 128);
    let m = (n / 2).max(4);
    let mut pos = Vec::new();
    let mut tris = Vec::new();
    for i in 0..n {
        let t = i as f32 / n as f32 * TAU;
        for j in 0..m {
            let f = j as f32 / m as f32 * TAU;
            let r = big + small * f.cos();
            pos.push([r * t.cos(), small * f.sin(), -r * t.sin()]);
        }
    }
    for i in 0..n {
        for j in 0..m {
            let at = |i: usize, j: usize| ((i % n) * m + j % m) as u32;
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            tris.push([a, b, c]);
            tris.push([a, c, d]);
        }
    }
    Mesh::new(pos, tris)
}

/// فتحة بالجدار: من-إلى على طوله ومن-إلى بالارتفاع
pub type Hole = [f32; 4];

/// جدار من نقطة لنقطة على الأرض، ويا فتحات (أبواب وشبابيك)
pub fn wall(b: &mut Build, from: [f32; 2], to: [f32; 2], h: f32, t: f32, holes: &[Hole], c: V3) {
    let d = [to[0] - from[0], to[1] - from[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if len < 1e-4 {
        return;
    }
    let (ux, uz) = (d[0] / len, d[1] / len);
    let at = |s: f32, y: f32, side: f32| [from[0] + ux * s - uz * side * t / 2.0, y, from[1] + uz * s + ux * side * t / 2.0];
    // قطعة صندوقية على طول الجدار
    let piece = |b: &mut Build, s0: f32, s1: f32, y0: f32, y1: f32| {
        if s1 - s0 < 1e-4 || y1 - y0 < 1e-4 {
            return;
        }
        let p = |s: usize, y: usize, z: usize| at([s0, s1][s], [y0, y1][y], [-1.0, 1.0][z]);
        b.quad([p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)], c);
        b.quad([p(1, 0, 0), p(0, 0, 0), p(0, 1, 0), p(1, 1, 0)], c);
        b.quad([p(1, 0, 1), p(1, 0, 0), p(1, 1, 0), p(1, 1, 1)], c);
        b.quad([p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)], c);
        b.quad([p(0, 1, 1), p(1, 1, 1), p(1, 1, 0), p(0, 1, 0)], c);
        b.quad([p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)], c);
    };
    let mut cuts: Vec<Hole> = holes.iter().map(|x| [x[0].clamp(0.0, len), x[1].clamp(0.0, len), x[2].clamp(0.0, h), x[3].clamp(0.0, h)]).collect();
    cuts.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut s = 0.0;
    for k in cuts {
        if k[0] < s {
            continue;
        }
        piece(b, s, k[0], 0.0, h);
        piece(b, k[0], k[1], 0.0, k[2]);
        piece(b, k[0], k[1], k[3], h);
        s = k[1];
    }
    piece(b, s, len, 0.0, h);
}

/// باب بإطار ومقبض
pub fn door(w: f32, h: f32, t: f32) -> Mesh {
    let mut b = Build::default();
    let f = (w * 0.07).max(0.03);
    b.cuboid([-w / 2.0, 0.0, -t / 2.0], [-w / 2.0 + f, h, t / 2.0], DARK_WOOD);
    b.cuboid([w / 2.0 - f, 0.0, -t / 2.0], [w / 2.0, h, t / 2.0], DARK_WOOD);
    b.cuboid([-w / 2.0 + f, h - f, -t / 2.0], [w / 2.0 - f, h, t / 2.0], DARK_WOOD);
    b.cuboid([-w / 2.0 + f, 0.0, -t / 5.0], [w / 2.0 - f, h - f, t / 5.0], WOOD);
    for (y0, y1) in [(0.12, 0.44), (0.54, 0.86)] {
        b.cuboid([-w / 2.0 + f * 2.5, h * y0, t / 5.0], [w / 2.0 - f * 2.5, h * y1, t / 3.2], DARK_WOOD);
    }
    b.blob([w / 2.0 - f * 2.0, h * 0.48, t / 2.6], [f * 0.45; 3], 10, METAL);
    b.mesh()
}

/// شباك بإطار وتقسيمات وزجاج
pub fn window(w: f32, h: f32, t: f32, cols: usize, rows: usize) -> Mesh {
    let mut b = Build::default();
    let f = (w.min(h) * 0.07).max(0.025);
    let (x, y) = (w / 2.0, h / 2.0);
    b.cuboid([-x, -y, -t / 2.0], [-x + f, y, t / 2.0], DARK_WOOD);
    b.cuboid([x - f, -y, -t / 2.0], [x, y, t / 2.0], DARK_WOOD);
    b.cuboid([-x + f, y - f, -t / 2.0], [x - f, y, t / 2.0], DARK_WOOD);
    b.cuboid([-x + f, -y, -t / 2.0], [x - f, -y + f, t / 2.0], DARK_WOOD);
    b.cuboid([-x + f, -y + f, -t * 0.08], [x - f, y - f, t * 0.08], GLASS);
    let (cols, rows) = (cols.clamp(1, 8), rows.clamp(1, 8));
    for i in 1..cols {
        let at = -x + w * i as f32 / cols as f32;
        b.cuboid([at - f / 3.0, -y + f, -t / 4.0], [at + f / 3.0, y - f, t / 4.0], DARK_WOOD);
    }
    for i in 1..rows {
        let at = -y + h * i as f32 / rows as f32;
        b.cuboid([-x + f, at - f / 3.0, -t / 4.0], [x - f, at + f / 3.0, t / 4.0], DARK_WOOD);
    }
    b.cuboid([-x - f, -y - f, -t * 0.7], [x + f, -y, t * 0.7], STONE);
    b.mesh()
}

/// درج بدرجات ودرابزين
pub fn stairs(steps: usize, width: f32, rise: f32, run: f32, rail: bool) -> Mesh {
    let n = steps.clamp(1, 80);
    let mut b = Build::default();
    for i in 0..n {
        let z = -(i as f32) * run;
        b.cuboid([-width / 2.0, 0.0, z - run], [width / 2.0, rise * (i + 1) as f32, z], STONE);
    }
    if rail {
        let top = rise * 5.0;
        for side in [-1.0f32, 1.0] {
            let x = side * (width / 2.0 - 0.04);
            for i in (0..n).step_by(2).chain([n - 1]) {
                let y = rise * (i + 1) as f32;
                let z = -(i as f32) * run - run / 2.0;
                b.tube([x, y, z], [x, y + top, z], 0.02, 0.02, 8, METAL, false);
            }
            b.tube([x, rise + top, -run / 2.0], [x, rise * n as f32 + top, -(n as f32 - 0.5) * run], 0.035, 0.035, 10, DARK_WOOD, true);
        }
    }
    b.mesh()
}

/// سقف: 0 جملوني، 1 هرمي، 2 مسطح بحافة
pub fn roof(w: f32, d: f32, h: f32, kind: u32) -> Mesh {
    let mut b = Build::default();
    let (x, z) = (w / 2.0, d / 2.0);
    match kind {
        2 => {
            b.cuboid([-x, 0.0, -z], [x, 0.12, z], STONE);
            for (a, c) in [([-x, -z], [x, -z + 0.12]), ([-x, z - 0.12], [x, z]), ([-x, -z + 0.12], [-x + 0.12, z - 0.12]), ([x - 0.12, -z + 0.12], [x, z - 0.12])] {
                b.cuboid([a[0], 0.12, a[1]], [c[0], 0.12 + h.min(0.6), c[1]], WALL);
            }
        }
        _ => {
            let inset = if kind == 1 { (x.min(z) * 0.98).min(x) } else { 0.0 };
            let (l, r) = ([-x + inset, h, 0.0], [x - inset, h, 0.0]);
            b.quad([[-x, 0.0, z], [x, 0.0, z], r, l], TILE);
            b.quad([[x, 0.0, -z], [-x, 0.0, -z], l, r], TILE);
            let side = if kind == 1 { TILE } else { WALL };
            b.tri([[x, 0.0, z], [x, 0.0, -z], r], side);
            b.tri([[-x, 0.0, -z], [-x, 0.0, z], l], side);
            b.quad([[-x, 0.0, -z], [x, 0.0, -z], [x, 0.0, z], [-x, 0.0, z]], DARK_WOOD);
            // صفوف القرميد
            let rows = (h.max(z) * 5.0).clamp(3.0, 24.0) as usize;
            for i in 1..rows {
                let t = i as f32 / rows as f32;
                for s in [-1.0f32, 1.0] {
                    let span = x - inset * t;
                    b.tube([-span, h * t + 0.012, s * z * (1.0 - t)], [span, h * t + 0.012, s * z * (1.0 - t)], 0.018, 0.018, 5, TILE, false);
                }
            }
        }
    }
    b.mesh()
}

/// غرفة: أرضية وأربع جدران بباب وشبابيك
pub fn room(w: f32, d: f32, h: f32, t: f32) -> Mesh {
    let mut b = Build::default();
    let (x, z) = (w / 2.0, d / 2.0);
    b.cuboid([-x, -0.06, -z], [x, 0.0, z], WOOD);
    let door_w = (w * 0.22).clamp(0.3, 1.1);
    let door_h = h * 0.75;
    let win = |len: f32| [len / 2.0 - len * 0.16, len / 2.0 + len * 0.16, h * 0.35, h * 0.72];
    let front = [w * 0.5 - door_w / 2.0, w * 0.5 + door_w / 2.0, 0.0, door_h];
    wall(&mut b, [-x, z - t / 2.0], [x, z - t / 2.0], h, t, &[front], WALL);
    wall(&mut b, [-x, -z + t / 2.0], [x, -z + t / 2.0], h, t, &[win(w)], WALL);
    wall(&mut b, [-x + t / 2.0, -z + t], [-x + t / 2.0, z - t], h, t, &[win(d - t * 2.0)], WALL);
    wall(&mut b, [x - t / 2.0, -z + t], [x - t / 2.0, z - t], h, t, &[win(d - t * 2.0)], WALL);
    b.mesh()
}

/// جدران على خط مرسوم (مخطط الطابق من منحني)
pub fn walls_along(points: &[V3], closed: bool, h: f32, t: f32) -> Mesh {
    let mut b = Build::default();
    let n = points.len();
    let last = if closed { n } else { n.saturating_sub(1) };
    for i in 0..last {
        let (p, q) = (points[i], points[(i + 1) % n]);
        let d = [q[0] - p[0], q[2] - p[2]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
        // نمد كل جدار نص سمك حتى الزوايا تنسد
        let e = [d[0] / len * t / 2.0, d[1] / len * t / 2.0];
        wall(&mut b, [p[0] - e[0], p[2] - e[1]], [q[0] + e[0], q[2] + e[1]], h, t, &[], WALL);
    }
    b.mesh()
}

/// بناية بطوابق وشبابيك
fn building(b: &mut Build, c: [f32; 2], w: f32, d: f32, floors: usize, r: &mut Rng) {
    let fh = 0.34;
    let h = floors as f32 * fh;
    let tone = [r.range(0.55, 0.9), r.range(0.5, 0.82), r.range(0.45, 0.75)];
    b.cuboid([c[0] - w / 2.0, 0.0, c[1] - d / 2.0], [c[0] + w / 2.0, h, c[1] + d / 2.0], tone);
    b.cuboid([c[0] - w / 2.0 - 0.02, h, c[1] - d / 2.0 - 0.02], [c[0] + w / 2.0 + 0.02, h + 0.05, c[1] + d / 2.0 + 0.02], STONE);
    for f in 0..floors {
        let y = f as f32 * fh + 0.09;
        for (along, depth, turn) in [(w, d, false), (d, w, true)] {
            let n = (along / 0.22).floor().max(1.0) as usize;
            for i in 0..n {
                let s = -along / 2.0 + along * (i as f32 + 0.5) / n as f32;
                for side in [-1.0f32, 1.0] {
                    let lit = if r.next() < 0.2 { [0.98, 0.85, 0.45] } else { GLASS };
                    let o = side * (depth / 2.0 + 0.004);
                    let p = |u: f32, v: f32| if turn { [c[0] + o, v, c[1] + u] } else { [c[0] + u, v, c[1] + o] };
                    let q = [p(s - 0.06, y), p(s + 0.06, y), p(s + 0.06, y + 0.17), p(s - 0.06, y + 0.17)];
                    // الترتيب ينعكس حسب الجهة حتى يبقى الوجه لبرّه
                    if (side > 0.0) != turn { b.quad(q, lit) } else { b.quad([q[1], q[0], q[3], q[2]], lit) }
                }
            }
        }
    }
}

/// مدينة: قطع وشوارع وبنايات
pub fn city(blocks: usize, seed: u32) -> Mesh {
    let n = blocks.clamp(1, 8);
    let mut r = Rng::new(seed + 7);
    let mut b = Build::default();
    let (cell, street) = (1.3, 0.45);
    let total = n as f32 * (cell + street) + street;
    b.cuboid([-total / 2.0, -0.05, -total / 2.0], [total / 2.0, 0.0, total / 2.0], [0.22, 0.22, 0.24]);
    for j in 0..n {
        for i in 0..n {
            let x = -total / 2.0 + street + i as f32 * (cell + street) + cell / 2.0;
            let z = -total / 2.0 + street + j as f32 * (cell + street) + cell / 2.0;
            b.cuboid([x - cell / 2.0, 0.0, z - cell / 2.0], [x + cell / 2.0, 0.03, z + cell / 2.0], STONE);
            for (dx, dz) in [(-0.32, -0.32), (0.32, -0.32), (-0.32, 0.32), (0.32, 0.32)] {
                let floors = 2 + (r.next() * r.next() * 9.0) as usize;
                building(&mut b, [x + dx, z + dz], r.range(0.42, 0.56), r.range(0.42, 0.56), floors, &mut r);
            }
        }
        // خطوط الشارع
        for k in 0..(total / 0.4) as usize {
            let x = -total / 2.0 + 0.4 * k as f32;
            let z = -total / 2.0 + street / 2.0 + j as f32 * (cell + street);
            b.cuboid([x, 0.001, z - 0.012], [x + 0.2, 0.006, z + 0.012], [0.9, 0.85, 0.5]);
        }
    }
    b.mesh()
}

/// تضاريس جبال ووديان، تنحت فوقها
pub fn terrain(size: f32, res: usize, height: f32, seed: u32) -> Mesh {
    let mut m = plane(size, res.clamp(8, 200));
    for p in &mut m.pos {
        let (x, z) = (p[0] / size * 5.0 + 17.0, p[2] / size * 5.0 + 31.0);
        let mut h = 0.0;
        let mut amp = 1.0;
        let mut f = 1.0;
        for o in 0..5 {
            h += amp * noise(x * f, 0.0, z * f, seed + o);
            amp *= 0.5;
            f *= 2.0;
        }
        let v = (h / 1.94 - 0.38).max(0.0) / 0.62;
        p[1] = v * v * height * 2.2;
    }
    m.paint.colors = m.pos.iter().map(|p| {
        let k = p[1] / height.max(1e-4);
        if k < 0.012 { [0.25, 0.45, 0.65] }
        else if k < 0.25 { [0.40, 0.55, 0.24] }
        else if k < 0.6 { [0.47, 0.37, 0.25] }
        else { [0.92, 0.93, 0.95] }
    }).collect();
    m.rebuild();
    m
}

fn branch(b: &mut Build, leaves: &mut Vec<V3>, from: V3, dir: V3, len: f32, radius: f32, depth: u32, r: &mut Rng) {
    let to = add(from, mul(dir, len));
    b.tube(from, to, radius, radius * 0.62, (5 + depth as usize).min(10), DARK_WOOD, depth == 0);
    if depth == 0 {
        leaves.push(to);
        return;
    }
    let kids = 2 + (r.next() > 0.55) as u32;
    let turn = r.range(0.0, TAU);
    for i in 0..kids {
        let a = turn + i as f32 / kids as f32 * TAU;
        let side = [a.cos(), 0.0, a.sin()];
        let d = norm(add(add(mul(dir, 0.75), mul(side, r.range(0.5, 0.85))), [0.0, 0.25, 0.0]));
        branch(b, leaves, to, d, len * r.range(0.68, 0.82), radius * 0.62, depth - 1, r);
    }
}

/// شجرة: العمر يحدد تفرع الأغصان، والكثافة عدد الأوراق
pub fn tree(age: u32, density: f32, seed: u32) -> Mesh {
    let age = age.clamp(1, 6);
    let mut r = Rng::new(seed + 3);
    let mut b = Build::default();
    let mut tips = Vec::new();
    branch(&mut b, &mut tips, [0.0; 3], [0.0, 1.0, 0.0], 0.35 + 0.08 * age as f32, 0.03 + 0.012 * age as f32, age - 1, &mut r);
    let each = (density.clamp(0.0, 3.0) * 26.0) as usize;
    for &t in &tips {
        for _ in 0..each {
            let o = add(t, [r.range(-0.18, 0.18), r.range(-0.14, 0.16), r.range(-0.18, 0.18)]);
            let u = norm([r.range(-1.0, 1.0), r.range(-0.4, 0.6), r.range(-1.0, 1.0)]);
            let v = norm(cross(u, [r.range(-0.3, 0.3), 1.0, r.range(-0.3, 0.3)]));
            let s = r.range(0.04, 0.07);
            let c = [LEAF[0] * r.range(0.8, 1.3), LEAF[1] * r.range(0.85, 1.2), LEAF[2]];
            b.quad([add(o, mul(u, -s)), add(o, mul(v, s * 0.55)), add(o, mul(u, s)), add(o, mul(v, -s * 0.55))], c);
        }
    }
    b.mesh()
}

/// صخرة: كرة مشوهة بالضوضاء
pub fn rock(seed: u32) -> Mesh {
    let mut m = Mesh::sphere(28);
    for p in &mut m.pos {
        let d = norm(*p);
        let k = 0.65 + 0.5 * noise(d[0] * 2.0 + 9.0, d[1] * 2.0, d[2] * 2.0, seed) + 0.18 * noise(d[0] * 6.0, d[1] * 6.0, d[2] * 6.0, seed + 1);
        *p = [d[0] * k * 0.4, d[1] * k * 0.28 + 0.2, d[2] * k * 0.4];
    }
    m.paint.colors = vec![STONE; m.pos.len()];
    m.rebuild();
    m
}

pub const ASSETS: [&str; 10] = ["طاولة", "كرسي", "سرير", "عمود", "مصباح شارع", "سياج", "رف", "كنبة", "دولاب", "نافورة"];

/// مكتبة الأثاث وعناصر البناء
pub fn asset(kind: usize) -> Mesh {
    let mut b = Build::default();
    let legs = |b: &mut Build, x: f32, z: f32, h: f32, r: f32| {
        for (i, j) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            b.tube([i * x, 0.0, j * z], [i * x, h, j * z], r, r, 10, DARK_WOOD, true);
        }
    };
    match kind {
        0 => {
            b.cuboid([-0.7, 0.68, -0.42], [0.7, 0.75, 0.42], WOOD);
            legs(&mut b, 0.62, 0.34, 0.68, 0.04);
        }
        1 => {
            b.cuboid([-0.25, 0.42, -0.25], [0.25, 0.48, 0.25], WOOD);
            legs(&mut b, 0.21, 0.21, 0.42, 0.028);
            for x in [-0.21f32, 0.21] {
                b.tube([x, 0.46, -0.21], [x, 1.0, -0.25], 0.028, 0.025, 10, DARK_WOOD, true);
            }
            b.cuboid([-0.24, 0.72, -0.27], [0.24, 0.96, -0.23], WOOD);
        }
        2 => {
            b.cuboid([-0.6, 0.12, -1.0], [0.6, 0.3, 1.0], WOOD);
            b.cuboid([-0.56, 0.3, -0.96], [0.56, 0.46, 0.96], [0.93, 0.93, 0.95]);
            b.cuboid([-0.57, 0.44, -0.25], [0.57, 0.5, 0.97], [0.35, 0.45, 0.75]);
            b.blob([0.0, 0.52, -0.7], [0.36, 0.08, 0.2], 20, [0.97, 0.97, 0.95]);
            b.cuboid([-0.62, 0.12, -1.07], [0.62, 0.95, -1.0], DARK_WOOD);
            legs(&mut b, 0.54, 0.94, 0.12, 0.05);
        }
        3 => {
            b.cuboid([-0.28, 0.0, -0.28], [0.28, 0.12, 0.28], STONE);
            b.tube([0.0, 0.12, 0.0], [0.0, 2.2, 0.0], 0.19, 0.16, 24, WALL, false);
            b.cuboid([-0.27, 2.2, -0.27], [0.27, 2.34, 0.27], STONE);
        }
        4 => {
            b.tube([0.0, 0.0, 0.0], [0.0, 0.12, 0.0], 0.14, 0.1, 16, [0.15; 3], true);
            b.tube([0.0, 0.12, 0.0], [0.0, 2.3, 0.0], 0.045, 0.035, 12, [0.18; 3], false);
            b.tube([0.0, 2.3, 0.0], [0.35, 2.42, 0.0], 0.03, 0.03, 10, [0.18; 3], true);
            b.blob([0.42, 2.34, 0.0], [0.11, 0.09, 0.11], 16, [1.0, 0.9, 0.55]);
        }
        5 => {
            for i in 0..9 {
                let x = -1.0 + i as f32 * 0.25;
                b.cuboid([x - 0.035, 0.0, -0.02], [x + 0.035, 0.75, 0.02], WOOD);
                b.tri([[x - 0.035, 0.75, 0.02], [x + 0.035, 0.75, 0.02], [x, 0.84, 0.0]], WOOD);
                b.tri([[x + 0.035, 0.75, -0.02], [x - 0.035, 0.75, -0.02], [x, 0.84, 0.0]], WOOD);
            }
            for y in [0.2, 0.55] {
                b.cuboid([-1.06, y, 0.02], [1.06, y + 0.07, 0.05], DARK_WOOD);
            }
        }
        6 => {
            for x in [-0.55f32, 0.52] {
                b.cuboid([x, 0.0, -0.18], [x + 0.03, 1.6, 0.18], DARK_WOOD);
            }
            let mut r = Rng::new(11);
            for k in 0..4 {
                let y = 0.05 + k as f32 * 0.45;
                b.cuboid([-0.52, y, -0.18], [0.52, y + 0.035, 0.18], WOOD);
                let mut x = -0.5;
                while k < 3 && x < 0.42 {
                    let w = r.range(0.035, 0.08);
                    let c = [r.range(0.2, 0.85), r.range(0.2, 0.7), r.range(0.2, 0.7)];
                    b.cuboid([x, y + 0.035, -0.12], [x + w, y + r.range(0.22, 0.36), 0.12], c);
                    x += w + 0.006;
                }
            }
        }
        7 => {
            let c = [0.35, 0.5, 0.6];
            b.cuboid([-0.9, 0.1, -0.4], [0.9, 0.38, 0.4], c);
            b.cuboid([-0.9, 0.38, -0.4], [0.9, 0.88, -0.18], c);
            for x in [-0.9f32, 0.72] {
                b.cuboid([x, 0.38, -0.18], [x + 0.18, 0.62, 0.4], c);
            }
            for i in 0..3 {
                b.blob([-0.48 + i as f32 * 0.48, 0.43, 0.08], [0.23, 0.08, 0.3], 20, [0.45, 0.62, 0.72]);
            }
            legs(&mut b, 0.82, 0.32, 0.1, 0.035);
        }
        8 => {
            b.cuboid([-0.6, 0.08, -0.3], [0.6, 1.9, 0.3], WOOD);
            for x in [-0.58f32, 0.01] {
                b.cuboid([x, 0.14, 0.3], [x + 0.57, 1.84, 0.33], DARK_WOOD);
            }
            for x in [-0.06f32, 0.06] {
                b.blob([x, 1.0, 0.35], [0.025; 3], 8, METAL);
            }
            legs(&mut b, 0.52, 0.24, 0.08, 0.05);
        }
        _ => {
            b.tube([0.0, 0.0, 0.0], [0.0, 0.3, 0.0], 0.9, 0.95, 40, STONE, true);
            b.tube([0.0, 0.3, 0.0], [0.0, 0.31, 0.0], 0.82, 0.82, 40, GLASS, true);
            b.tube([0.0, 0.3, 0.0], [0.0, 0.95, 0.0], 0.12, 0.09, 20, STONE, false);
            b.tube([0.0, 0.95, 0.0], [0.0, 1.05, 0.0], 0.2, 0.42, 28, STONE, true);
            b.blob([0.0, 1.12, 0.0], [0.09, 0.14, 0.09], 16, GLASS);
        }
    }
    b.mesh()
}

/// ينثر نسخ من عنصر على سطح مجسم ثاني، واقفة وعشوائية الحجم والدوران
pub fn scatter(item: &Mesh, ground: &Mesh, count: usize, seed: u32, vary: f32) -> Option<Mesh> {
    let areas: Vec<f32> = ground.tris.iter().map(|t| {
        let [a, b, c] = t.map(|v| ground.pos[v as usize]);
        let n = cross(sub(b, a), sub(c, a));
        // الأسطح الي تباوع لفوق بس
        if n[1] > 0.45 * len(n) { len(n) } else { 0.0 }
    }).collect();
    let total: f32 = areas.iter().sum();
    if total <= 0.0 || item.tris.is_empty() {
        return None;
    }
    let count = count.clamp(1, 2000).min(600_000 / item.tris.len().max(1)).max(1);
    let (lo, hi) = item.bounds();
    let foot = [(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0];
    let mut base = item.clone();
    for p in &mut base.pos {
        *p = sub(*p, foot);
    }
    let mut r = Rng::new(seed + 5);
    let mut b = Build::default();
    for _ in 0..count {
        let mut pick = r.next() * total;
        let mut f = 0;
        while f + 1 < areas.len() && pick > areas[f] {
            pick -= areas[f];
            f += 1;
        }
        let [a, bb, c] = ground.tris[f].map(|v| ground.pos[v as usize]);
        let (mut u, mut v) = (r.next(), r.next());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let at = add(a, add(mul(sub(bb, a), u), mul(sub(c, a), v)));
        let size = 1.0 + r.range(-vary, vary);
        b.append(&base, at, size.max(0.05), r.range(0.0, TAU));
    }
    Some(b.mesh())
}
