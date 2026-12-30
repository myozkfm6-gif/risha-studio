//! متتبع أشعة على المعالج: لقطة ثابتة من المشهد، عينات تتراكم، وتنعيم ضوضاء يحافظ على الحواف.
use crate::math::*;
use crate::scene::Scene;

struct Tri {
    p: [V3; 3],
    n: [V3; 3],
    c: [V3; 3],
    mat: u32,
}

struct Surface {
    base: V3,
    rough: f32,
    metal: f32,
    emit: V3,
    alpha: f32,
}

struct Node {
    lo: V3,
    hi: V3,
    /// ورقة: أول مثلث والعدد. عقدة: رقم الابن الأيمن والعدد صفر
    start: u32,
    count: u32,
}

struct Lamp {
    sun: bool,
    pos: V3,
    dir: V3,
    color: V3,
    cone: f32,
    radius: f32,
}

pub struct Tracer {
    tris: Vec<Tri>,
    mats: Vec<Surface>,
    nodes: Vec<Node>,
    lamps: Vec<Lamp>,
    eye: V3,
    fwd: V3,
    right: V3,
    up: V3,
    tan: f32,
    world: V3,
    env: u32,
    exposure: f32,
    view: u32,
    transparent: bool,
    pub width: usize,
    pub height: usize,
    sum: Vec<V3>,
    cover: Vec<f32>,
    albedo: Vec<V3>,
    normal: Vec<V3>,
    pub samples: u32,
}

fn bounds_of(t: &[Tri]) -> (V3, V3) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for t in t {
        for p in t.p {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
    }
    (lo, hi)
}

fn build(nodes: &mut Vec<Node>, tris: &mut [Tri], first: usize) {
    let (lo, hi) = bounds_of(tris);
    let at = nodes.len();
    nodes.push(Node { lo, hi, start: first as u32, count: tris.len() as u32 });
    if tris.len() <= 4 {
        return;
    }
    let size = sub(hi, lo);
    let axis = if size[0] > size[1] && size[0] > size[2] { 0 } else if size[1] > size[2] { 1 } else { 2 };
    let half = tris.len() / 2;
    tris.select_nth_unstable_by(half, |a, b| (a.p[0][axis] + a.p[1][axis] + a.p[2][axis]).total_cmp(&(b.p[0][axis] + b.p[1][axis] + b.p[2][axis])));
    let (a, b) = tris.split_at_mut(half);
    build(nodes, a, first);
    nodes[at].start = nodes.len() as u32;
    nodes[at].count = 0;
    build(nodes, b, first + half);
}

struct Rand(u32);
impl Rand {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn ball(&mut self) -> V3 {
        let z = self.next() * 2.0 - 1.0;
        let a = self.next() * std::f32::consts::TAU;
        let r = (1.0 - z * z).max(0.0).sqrt();
        [r * a.cos(), r * a.sin(), z]
    }
}

/// منحنى العرض: 0 قص، 1 فلمي، 2 ACES التقريبي. المدخل خطي والمخرج للشاشة
pub fn view_transform(c: V3, exposure: f32, view: u32) -> V3 {
    let gain = 2.0f32.powf(exposure);
    c.map(|v| {
        let x = (v * gain).max(0.0);
        let y = match view {
            1 => x / (1.0 + x) * 1.25,
            2 => (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14),
            _ => x,
        };
        y.clamp(0.0, 1.0).powf(1.0 / 2.2)
    })
}

impl Tracer {
    /// لقطة من المشهد بإطار (المشهد لازم يكون متحدث على نفس الإطار)
    pub fn new(s: &Scene, frame: f32, width: usize, height: usize) -> Tracer {
        let (width, height) = (width.clamp(16, 1920), height.clamp(16, 1920));
        let mut tris = Vec::new();
        let mut mats = Vec::new();
        for o in s.objects.iter().filter(|o| o.visible) {
            let m = &o.mesh;
            let (pos, nor) = o.posed.as_ref().filter(|p| p.0.len() == m.pos.len()).map_or((&m.pos, &m.nor), |p| (&p.0, &p.1));
            let first = mats.len() as u32;
            let slots = m.paint.slot.iter().copied().max().unwrap_or(0) as usize + 1;
            for k in 0..slots {
                let mat = m.paint.material(k as u8);
                let base = mat.surface(mat.color);
                mats.push(Surface {
                    base: base.map(|v| v.powf(2.2)),
                    rough: mat.extra[0].clamp(0.02, 1.0),
                    metal: mat.extra[1].clamp(0.0, 1.0),
                    emit: mul(mat.emission, mat.glow * 2.0),
                    alpha: mat.extra[12].clamp(0.05, 1.0),
                });
            }
            for (f, t) in m.tris.iter().enumerate() {
                tris.push(Tri {
                    p: t.map(|v| pos[v as usize]),
                    n: t.map(|v| nor[v as usize]),
                    c: t.map(|v| m.paint.color(v as usize).map(|c| c.powf(2.2))),
                    mat: first + m.paint.slot.get(f).copied().unwrap_or(0) as u32,
                });
            }
        }
        let mut nodes = Vec::new();
        if !tris.is_empty() {
            let mut work = tris;
            build(&mut nodes, &mut work, 0);
            tris = work;
        }
        let st = &s.stage;
        let path = |id: u32, t: f32| s.objects.iter().find(|o| o.id == id).and_then(|o| o.mesh.curve.as_ref()).map(|c| c.along(t));
        let shot = st.shot(frame, &|id| s.center_of(id), &path);
        let eye = [shot[0], shot[1], shot[2]];
        let fwd = norm(sub([shot[3], shot[4], shot[5]], eye));
        let right = norm(cross(fwd, [shot[6], shot[7], shot[8]]));
        let lamps = st.lights.iter().enumerate().map(|(i, l)| {
            let gain = st.gains[st.groups.get(i).copied().unwrap_or(0).min(3) as usize];
            Lamp { sun: l.kind == 0, pos: l.pos, dir: norm(sub(l.target, l.pos)), color: mul(l.color, l.power * gain), cone: if l.kind == 2 { l.angle.cos() } else { -1.0 }, radius: l.radius }
        }).collect();
        let n = width * height;
        Tracer {
            tris, mats, nodes, lamps, eye, fwd, right, up: cross(right, fwd),
            tan: (shot[9].to_radians() * 0.5).tan(),
            world: mul(st.world, st.world_power).map(|v| v.max(0.0)),
            env: st.grade[8] as u32, exposure: st.grade[4], view: st.grade[5] as u32, transparent: st.transparent,
            width, height, sum: vec![[0.0; 3]; n], cover: vec![0.0; n], albedo: vec![[0.0; 3]; n], normal: vec![[0.0; 3]; n], samples: 0,
        }
    }

    fn sky(&self, d: V3) -> V3 {
        let u = (d[1] * 0.5 + 0.5).clamp(0.0, 1.0);
        let spot = |v: V3, k: f32| dot(d, norm(v)).max(0.0).powf(k);
        match self.env {
            1 => add(lerp([0.05, 0.047, 0.055], [1.0; 3], u), mul([1.0; 3], 1.5 * spot([0.5, 0.6, 0.6], 24.0))),
            2 => lerp([0.03, 0.008, 0.012], lerp([1.0, 0.22, 0.03], [0.03, 0.05, 0.27], (d[1] * 2.0).clamp(0.0, 1.0)), ((u - 0.35) * 4.0).clamp(0.0, 1.0)),
            3 => add(lerp([0.001, 0.001, 0.003], [0.007, 0.012, 0.05], u), mul([0.3, 0.38, 0.6], spot([-0.4, 0.7, 0.3], 80.0))),
            _ => lerp(mul(self.world, 0.35), self.world, u),
        }
    }

    /// أقرب ضربة: (المسافة، المثلث، u، v)
    fn hit(&self, o: V3, d: V3, max: f32) -> Option<(f32, usize, f32, f32)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = d.map(|x| 1.0 / if x.abs() < 1e-8 { 1e-8 } else { x });
        let mut best: Option<(f32, usize, f32, f32)> = None;
        let mut far = max;
        let mut stack = [0u32; 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let i = stack[top] as usize;
            let n = &self.nodes[i];
            let (mut near, mut out) = (0.0f32, far);
            for a in 0..3 {
                let (x, y) = ((n.lo[a] - o[a]) * inv[a], (n.hi[a] - o[a]) * inv[a]);
                near = near.max(x.min(y));
                out = out.min(x.max(y));
            }
            if near > out {
                continue;
            }
            if n.count > 0 {
                for k in n.start as usize..(n.start + n.count) as usize {
                    let t = &self.tris[k];
                    let (e1, e2) = (sub(t.p[1], t.p[0]), sub(t.p[2], t.p[0]));
                    let p = cross(d, e2);
                    let det = dot(e1, p);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let s = sub(o, t.p[0]);
                    let u = dot(s, p) / det;
                    let q = cross(s, e1);
                    let v = dot(d, q) / det;
                    let dist = dot(e2, q) / det;
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dist > 1e-4 && dist < far {
                        far = dist;
                        best = Some((dist, k, u, v));
                    }
                }
            } else if top + 2 <= stack.len() {
                stack[top] = n.start;
                stack[top + 1] = i as u32 + 1;
                top += 2;
            }
        }
        best
    }

    /// مسار واحد: (اللون، هل ضرب شي، لون السطح الأول، عموديه)
    fn path(&self, mut o: V3, mut d: V3, rng: &mut Rand) -> (V3, bool, V3, V3) {
        let mut color = [0.0; 3];
        let mut through = [1.0f32; 3];
        let mut first = (false, [0.0; 3], [0.0; 3]);
        let tint = |a: V3, b: V3| [a[0] * b[0], a[1] * b[1], a[2] * b[2]];
        for bounce in 0..4 {
            let Some((t, k, u, v)) = self.hit(o, d, 1e9) else {
                if bounce > 0 || !self.transparent {
                    color = add(color, tint(through, self.sky(d)));
                }
                break;
            };
            let tri = &self.tris[k];
            let m = &self.mats[tri.mat as usize];
            let w = 1.0 - u - v;
            let mut n = norm(add(add(mul(tri.n[0], w), mul(tri.n[1], u)), mul(tri.n[2], v)));
            if dot(n, d) > 0.0 {
                n = mul(n, -1.0);
            }
            let at = add(o, mul(d, t));
            if rng.next() > m.alpha {
                o = add(at, mul(d, 2e-3));
                continue;
            }
            let albedo = tint(m.base, add(add(mul(tri.c[0], w), mul(tri.c[1], u)), mul(tri.c[2], v)));
            if !first.0 {
                first = (true, albedo, n);
            }
            color = add(color, tint(through, m.emit));
            let start = add(at, mul(n, 2e-3));
            // الإضاءة المباشرة بظل ناعم
            for l in &self.lamps {
                let (to, far, fall) = if l.sun {
                    (norm(add(mul(l.dir, -1.0), mul(rng.ball(), l.radius * 0.08))), 1e9, 1.0)
                } else {
                    let p = add(l.pos, mul(rng.ball(), l.radius * 0.4));
                    let len_ = dist(p, at);
                    let to = mul(sub(p, at), 1.0 / len_.max(1e-4));
                    let spot = if l.cone > -1.0 { ((dot(mul(to, -1.0), l.dir) - l.cone) / (1.0 - l.cone).max(1e-3) * 4.0).clamp(0.0, 1.0) } else { 1.0 };
                    (to, len_, spot / (1.0 + len_ * len_ * 0.35))
                };
                let ndl = dot(n, to);
                if ndl > 0.0 && fall > 0.0 && self.hit(start, to, far).is_none() {
                    let h = norm(sub(to, d));
                    let shine = 2.0f32.powf(8.0 - 6.0 * m.rough);
                    let spec = dot(n, h).max(0.0).powf(shine) * (1.0 - m.rough) * 0.5;
                    let surface = add(mul(albedo, 1.0 - m.metal), mul(lerp([1.0; 3], albedo, m.metal), spec));
                    color = add(color, tint(through, mul(tint(surface, l.color), ndl * fall)));
                }
            }
            // الارتداد: معدني يعكس، وغيره ينتشر
            d = if rng.next() < m.metal {
                let r = sub(d, mul(n, 2.0 * dot(d, n)));
                norm(add(r, mul(rng.ball(), m.rough * m.rough)))
            } else {
                norm(add(n, rng.ball()))
            };
            if dot(d, n) <= 0.0 {
                d = n;
            }
            through = tint(through, albedo);
            o = start;
        }
        (color, first.0, first.1, first.2)
    }

    /// يضيف دفعة عينات (على كل الأنوية)
    pub fn step(&mut self, count: u32) {
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
        let (w, h) = (self.width, self.height);
        let rows = h.div_ceil(threads).max(1);
        for _ in 0..count {
            let pass = self.samples;
            let mut out: Vec<(V3, bool, V3, V3)> = vec![([0.0; 3], false, [0.0; 3], [0.0; 3]); w * h];
            std::thread::scope(|scope| {
                for (part, chunk) in out.chunks_mut(rows * w).enumerate() {
                    let me = &*self;
                    scope.spawn(move || {
                        for (i, px) in chunk.iter_mut().enumerate() {
                            let index = part * rows * w + i;
                            let mut rng = Rand((index as u32).wrapping_mul(9781) ^ (pass + 1).wrapping_mul(6271) | 1);
                            rng.next();
                            let x = ((index % w) as f32 + rng.next()) / w as f32 * 2.0 - 1.0;
                            let y = 1.0 - ((index / w) as f32 + rng.next()) / h as f32 * 2.0;
                            let aspect = w as f32 / h as f32;
                            let d = norm(add(me.fwd, add(mul(me.right, x * me.tan * aspect), mul(me.up, y * me.tan))));
                            *px = me.path(me.eye, d, &mut rng);
                        }
                    });
                }
            });
            for (i, (c, solid, albedo, normal)) in out.into_iter().enumerate() {
                self.sum[i] = add(self.sum[i], c.map(|v| v.min(20.0)));
                self.cover[i] += if solid || !self.transparent { 1.0 } else { 0.0 };
                self.albedo[i] = add(self.albedo[i], albedo);
                self.normal[i] = add(self.normal[i], normal);
            }
            self.samples += 1;
        }
    }

    /// الصورة RGBA. denoise يعدل الإضاءة بين الجيران المتشابهين بالاتجاه واللون
    pub fn image(&self, denoise: bool) -> Vec<u8> {
        let k = 1.0 / self.samples.max(1) as f32;
        let (w, h) = (self.width, self.height);
        let mut light: Vec<V3> = self.sum.iter().map(|&c| mul(c, k)).collect();
        if denoise {
            for step in [1i32, 2, 4] {
                let from = light.clone();
                for y in 0..h as i32 {
                    for x in 0..w as i32 {
                        let i = (y * w as i32 + x) as usize;
                        let (n, a) = (mul(self.normal[i], k), mul(self.albedo[i], k));
                        let (mut sum, mut total) = ([0.0; 3], 0.0);
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                let (px, py) = (x + dx * step, y + dy * step);
                                if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                                    continue;
                                }
                                let j = (py * w as i32 + px) as usize;
                                let same_n = (1.0 - dist(mul(self.normal[j], k), n) * 2.5).max(0.0);
                                let same_a = (1.0 - dist(mul(self.albedo[j], k), a) * 6.0).max(0.0);
                                let q = same_n * same_a + if i == j { 0.05 } else { 0.0 };
                                sum = add(sum, mul(from[j], q));
                                total += q;
                            }
                        }
                        if total > 0.0 {
                            light[i] = mul(sum, 1.0 / total);
                        }
                    }
                }
            }
        }
        let mut out = Vec::with_capacity(w * h * 4);
        for (i, &c) in light.iter().enumerate() {
            let p = view_transform(c, self.exposure, self.view);
            out.extend(p.map(|v| (v * 255.0).round() as u8));
            out.push((self.cover[i] * k * 255.0).round().min(255.0) as u8);
        }
        out
    }
}
