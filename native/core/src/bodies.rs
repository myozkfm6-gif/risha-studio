//! فيزياء أجسام صلبة: جاذبية، تصادم، تراكم، احتكاك وارتداد. النتيجة تنكتب مفاتيح على الطبقات،
//! فالعرض ما يحسب شي (سلس على أضعف جهاز) والمستخدم يعدل أي مفتاح.
use crate::model::Id;
use serde::{Deserialize, Serialize};

fn yes() -> bool { true }
fn grav() -> f32 { 1400.0 }
fn fric() -> f32 { 0.45 }
fn bounce() -> f32 { 0.2 }
fn one() -> f32 { 1.0 }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Setup {
    pub bodies: Vec<Body>,
    /// بكسل بالثانية المربعة.
    #[serde(default = "grav")] pub gravity: f32,
    /// ارتفاع الأرض (بدونها: حافة الورقة الجوه).
    #[serde(default)] pub floor: Option<f32>,
    /// جدران بحواف الورقة.
    #[serde(default)] pub walls: bool,
    #[serde(default)] pub from: u32,
    pub to: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Body {
    pub layer: Id,
    /// ثابت = يصدم الباقي وما يتحرك.
    #[serde(default)] pub fixed: bool,
    #[serde(default)] pub round: bool,
    #[serde(default = "one")] pub mass: f32,
    #[serde(default = "bounce")] pub bounce: f32,
    #[serde(default = "fric")] pub friction: f32,
    #[serde(default)] pub vx: f32,
    #[serde(default)] pub vy: f32,
    /// درجة بالثانية.
    #[serde(default)] pub spin: f32,
    #[serde(default = "yes")] pub rotates: bool,
}

type V = (f32, f32);
fn add(a: V, b: V) -> V { (a.0 + b.0, a.1 + b.1) }
fn sub(a: V, b: V) -> V { (a.0 - b.0, a.1 - b.1) }
fn mul(a: V, k: f32) -> V { (a.0 * k, a.1 * k) }
fn dot(a: V, b: V) -> f32 { a.0 * b.0 + a.1 * b.1 }
fn cross(a: V, b: V) -> f32 { a.0 * b.1 - a.1 * b.0 }
fn turn(a: V, r: f32) -> V { let (s, c) = r.sin_cos(); (a.0 * c - a.1 * s, a.0 * s + a.1 * c) }

pub struct Rigid {
    /// شكل محدب حول المركز (فارغ = دائرة).
    shape: Vec<V>, r: f32,
    pub pos: V, pub rot: f32, vel: V, spin: f32, im: f32, ii: f32, bounce: f32, fric: f32,
}

/// الغلاف المحدب (عكس عقرب الساعة رياضياً)، ومختصر لحد 12 ضلع.
fn hull(pts: &[V]) -> Vec<V> {
    let mut p = pts.to_vec();
    p.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))); p.dedup();
    if p.len() < 3 { return p; }
    let half = |it: &mut dyn Iterator<Item = &V>| { let mut h: Vec<V> = vec![]; for q in it { while h.len() > 1 && cross(sub(h[h.len() - 1], h[h.len() - 2]), sub(*q, h[h.len() - 2])) <= 1e-4 { h.pop(); } h.push(*q); } h.pop(); h };
    let mut h = half(&mut p.iter()); h.extend(half(&mut p.iter().rev()));
    while h.len() > 12 {
        let n = h.len();
        let i = (0..n).min_by(|&a, &b| { let k = |i: usize| cross(sub(h[i], h[(i + n - 1) % n]), sub(h[(i + 1) % n], h[i])).abs(); k(a).total_cmp(&k(b)) }).unwrap();
        h.remove(i);
    }
    h
}

impl Rigid {
    pub fn new(b: &Body, pts: &[V]) -> Option<Rigid> {
        let h = hull(pts); if h.len() < 3 { return None; }
        let (mut area, mut c, mut inertia) = (0.0f32, (0.0, 0.0), 0.0f32);
        for i in 0..h.len() { let (p, q) = (h[i], h[(i + 1) % h.len()]); let k = cross(p, q); area += k / 2.0; c = add(c, mul(add(p, q), k / 6.0)); }
        if area < 1.0 { return None; }
        let c = mul(c, 1.0 / area);
        let shape: Vec<V> = h.iter().map(|p| sub(*p, c)).collect();
        for i in 0..shape.len() { let (p, q) = (shape[i], shape[(i + 1) % shape.len()]); inertia += cross(p, q) * (dot(p, p) + dot(p, q) + dot(q, q)) / 12.0; }
        let r = (area / std::f32::consts::PI).sqrt();
        let m = (area * b.mass.clamp(0.01, 1000.0)).max(1e-3);
        let i = if b.round { m * r * r / 2.0 } else { inertia * b.mass.clamp(0.01, 1000.0) };
        let (im, ii) = if b.fixed { (0.0, 0.0) } else { (1.0 / m, if b.rotates { 1.0 / i.max(1e-3) } else { 0.0 }) };
        Some(Rigid { shape: if b.round { vec![] } else { shape }, r, pos: c, rot: 0.0, vel: if b.fixed { (0.0, 0.0) } else { (b.vx, b.vy) }, spin: if b.fixed { 0.0 } else { b.spin.to_radians() }, im, ii, bounce: b.bounce.clamp(0.0, 1.0), fric: b.friction.clamp(0.0, 2.0) })
    }
    fn wall(x0: f32, y0: f32, x1: f32, y1: f32) -> Rigid {
        let c = ((x0 + x1) / 2.0, (y0 + y1) / 2.0); let (w, h) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
        Rigid { shape: vec![(-w, -h), (w, -h), (w, h), (-w, h)], r: 0.0, pos: c, rot: 0.0, vel: (0.0, 0.0), spin: 0.0, im: 0.0, ii: 0.0, bounce: 0.0, fric: 0.6 }
    }
    fn pts(&self) -> Vec<V> { self.shape.iter().map(|p| add(self.pos, turn(*p, self.rot))).collect() }
    fn reach(&self) -> f32 { if self.shape.is_empty() { self.r } else { self.shape.iter().map(|p| dot(*p, *p)).fold(0.0, f32::max).sqrt() } }
}

/// تلامس: اتجاه من أ إلى ب، والنقاط (مكان، عمق).
struct Hit { a: usize, b: usize, n: V, at: Vec<(V, f32, f32, f32)>, rest: Vec<f32> }

fn axis(a: &[V], b: &[V]) -> (f32, usize) {
    (0..a.len()).map(|i| { let e = sub(a[(i + 1) % a.len()], a[i]); let l = e.0.hypot(e.1).max(1e-6); let n = (e.1 / l, -e.0 / l); (b.iter().map(|p| dot(sub(*p, a[i]), n)).fold(f32::MAX, f32::min), i) }).max_by(|x, y| x.0.total_cmp(&y.0)).unwrap()
}

fn touch(a: &Rigid, b: &Rigid) -> Option<(V, Vec<(V, f32)>)> {
    const SLOP: f32 = 0.5;
    match (a.shape.is_empty(), b.shape.is_empty()) {
        (true, true) => { let d = sub(b.pos, a.pos); let l = d.0.hypot(d.1); let g = l - a.r - b.r; if g > SLOP { return None; } let n = if l > 1e-4 { mul(d, 1.0 / l) } else { (0.0, 1.0) }; Some((n, vec![(add(a.pos, mul(n, a.r)), -g)])) }
        (true, false) => touch(b, a).map(|(n, c)| (mul(n, -1.0), c)),
        (false, true) => {
            let p = a.pts(); let (s, i) = axis(&p, &[b.pos]);
            if s > b.r + SLOP { return None; }
            let (u, v) = (p[i], p[(i + 1) % p.len()]); let e = sub(v, u); let t = (dot(sub(b.pos, u), e) / dot(e, e).max(1e-6)).clamp(0.0, 1.0);
            let q = add(u, mul(e, t)); let d = sub(b.pos, q); let l = d.0.hypot(d.1);
            let el = e.0.hypot(e.1).max(1e-6); let face = (e.1 / el, -e.0 / el);
            let (n, g) = if s <= 0.0 || l < 1e-4 { (face, s - b.r) } else { (mul(d, 1.0 / l), l - b.r) };
            (g <= SLOP).then(|| (n, vec![(q, -g)]))
        }
        _ => {
            let (p, q) = (a.pts(), b.pts());
            let (sa, ia) = axis(&p, &q); if sa > SLOP { return None; }
            let (sb, ib) = axis(&q, &p); if sb > SLOP { return None; }
            // وجه مرجعي، والوجه المقابل ينقص على حدوده
            let (rf, i, inc, flip) = if sa >= sb - 0.1 { (&p, ia, &q, false) } else { (&q, ib, &p, true) };
            let (v0, v1) = (rf[i], rf[(i + 1) % rf.len()]); let e = sub(v1, v0); let l = e.0.hypot(e.1).max(1e-6); let t = mul(e, 1.0 / l); let n = (t.1, -t.0);
            let k = (0..inc.len()).min_by(|&x, &y| { let g = |j: usize| { let e = sub(inc[(j + 1) % inc.len()], inc[j]); let l = e.0.hypot(e.1).max(1e-6); dot((e.1 / l, -e.0 / l), n) }; g(x).total_cmp(&g(y)) })?;
            let (mut c, mut d) = (inc[k], inc[(k + 1) % inc.len()]);
            for (o, s) in [(v0, t), (v1, mul(t, -1.0))] {
                let (x, y) = (dot(sub(c, o), s), dot(sub(d, o), s));
                if x < 0.0 && y < 0.0 { return None; }
                if x < 0.0 { c = add(c, mul(sub(d, c), x / (x - y))); } else if y < 0.0 { d = add(d, mul(sub(c, d), y / (y - x))); }
            }
            let at: Vec<(V, f32)> = [c, d].into_iter().map(|m| (m, -dot(sub(m, v0), n))).filter(|m| m.1 > -SLOP).collect();
            (!at.is_empty()).then(|| (if flip { mul(n, -1.0) } else { n }, at))
        }
    }
}

/// يحاكي ويرجع لكل إطار (إزاحة المركز، الدوران) لكل جسم. `shapes` نقاط كل جسم ببدايته.
pub fn simulate(s: &Setup, shapes: &[Vec<V>], page: (f32, f32), fps: f32) -> Result<Vec<(V, Vec<(V, f32)>)>, String> {
    if s.to <= s.from { return Err("نهاية المحاكاة لازم بعد بدايتها".into()); }
    if s.to - s.from > 3000 { return Err("المحاكاة أطول من 3000 إطار".into()); }
    let mut w: Vec<Rigid> = s.bodies.iter().zip(shapes).map(|(b, p)| Rigid::new(b, p).ok_or_else(|| "جسم بلا شكل واضح: ارسم بالطبقة شكل مغلق".to_string())).collect::<Result<_, _>>()?;
    let n = w.len(); if n == 0 { return Err("ما اخترت أي طبقة".into()); }
    let start: Vec<V> = w.iter().map(|b| b.pos).collect();
    let (pw, ph) = page; let big = (pw + ph) * 4.0;
    let y = s.floor.unwrap_or(ph); w.push(Rigid::wall(-big, y, big, y + big));
    if s.walls { w.push(Rigid::wall(-big, -big, 0.0, big)); w.push(Rigid::wall(pw, -big, pw + big, big)); }
    let reach: Vec<f32> = w.iter().map(|b| b.reach()).collect();
    const SUB: usize = 8;
    let dt = 1.0 / fps.max(1.0) / SUB as f32;
    let mut out: Vec<(V, Vec<(V, f32)>)> = start.iter().map(|p| (*p, vec![((0.0, 0.0), 0.0)])).collect();
    let mut warm: std::collections::HashMap<(usize, usize, usize), (V, f32, f32)> = Default::default();
    for _ in s.from..s.to {
        for _ in 0..SUB {
            for b in w.iter_mut().filter(|b| b.im > 0.0) { b.vel.1 += s.gravity * dt; }
            let mut hits: Vec<Hit> = vec![];
            for i in 0..w.len() { for j in i + 1..w.len() {
                if w[i].im + w[j].im == 0.0 { continue; }
                if j < n { let d = sub(w[j].pos, w[i].pos); if dot(d, d) > (reach[i] + reach[j] + 1.0).powi(2) { continue; } }
                if let Some((nn, c)) = touch(&w[i], &w[j]) {
                    let at: Vec<(V, f32, f32, f32)> = c.iter().enumerate().map(|(k, (p, d))| {
                        // نبدي من دفعة الخطوة الي قبلها إذا نفس نقطة التلامس (التراكم يثبت)
                        let old = warm.get(&(i, j, k)).filter(|o| { let e = sub(o.0, *p); dot(e, e) < 9.0 }).map_or((0.0, 0.0), |o| (o.1, o.2));
                        (*p, *d, old.0, old.1)
                    }).collect();
                    let e = w[i].bounce.max(w[j].bounce);
                    let rest = at.iter().map(|c| { let v = rel(&w[i], &w[j], c.0); let vn = dot(v, nn); if vn < -60.0 { -vn * e } else { 0.0 } }).collect();
                    hits.push(Hit { a: i, b: j, n: nn, at, rest });
                }
            } }
            for h in &hits { let t = (-h.n.1, h.n.0); for c in &h.at { push(&mut w, h, c.0, add(mul(h.n, c.2), mul(t, c.3))); } }
            for _ in 0..12 { for h in hits.iter_mut() {
                let t = (-h.n.1, h.n.0); let mu = (w[h.a].fric * w[h.b].fric).sqrt();
                for k in 0..h.at.len() {
                    let (p, d, jn, jt) = h.at[k];
                    let (ra, rb) = (sub(p, w[h.a].pos), sub(p, w[h.b].pos));
                    let im = w[h.a].im + w[h.b].im;
                    let v = rel(&w[h.a], &w[h.b], p);
                    let kn = im + cross(ra, h.n).powi(2) * w[h.a].ii + cross(rb, h.n).powi(2) * w[h.b].ii;
                    let bias = 0.12 / dt * (d - 0.3).max(0.0);
                    let nj = (jn - (dot(v, h.n) - h.rest[k].max(bias.min(400.0))) / kn).max(0.0);
                    push(&mut w, h, p, mul(h.n, nj - jn));
                    let v = rel(&w[h.a], &w[h.b], p);
                    let kt = im + cross(ra, t).powi(2) * w[h.a].ii + cross(rb, t).powi(2) * w[h.b].ii;
                    let tj = (jt - dot(v, t) / kt).clamp(-mu * nj, mu * nj);
                    push(&mut w, h, p, mul(t, tj - jt));
                    h.at[k].2 = nj; h.at[k].3 = tj;
                }
            } }
            warm = hits.iter().flat_map(|h| h.at.iter().enumerate().map(move |(k, c)| ((h.a, h.b, k), (c.0, c.2, c.3)))).collect();
            for b in w.iter_mut().filter(|b| b.im > 0.0) {
                b.pos = add(b.pos, mul(b.vel, dt)); b.rot += b.spin * dt;
                if !(b.pos.0.is_finite() && b.pos.1.is_finite() && b.rot.is_finite()) { return Err("المحاكاة ما استقرت: قلل السرعة أو الجاذبية".into()); }
            }
        }
        for i in 0..n { out[i].1.push((sub(w[i].pos, start[i]), w[i].rot)); }
    }
    Ok(out)
}

fn rel(a: &Rigid, b: &Rigid, p: V) -> V {
    let (ra, rb) = (sub(p, a.pos), sub(p, b.pos));
    sub(add(b.vel, (-rb.1 * b.spin, rb.0 * b.spin)), add(a.vel, (-ra.1 * a.spin, ra.0 * a.spin)))
}
fn push(w: &mut [Rigid], h: &Hit, p: V, j: V) {
    let (ra, rb) = (sub(p, w[h.a].pos), sub(p, w[h.b].pos));
    let a = &mut w[h.a]; a.vel = sub(a.vel, mul(j, a.im)); a.spin -= cross(ra, j) * a.ii;
    let b = &mut w[h.b]; b.vel = add(b.vel, mul(j, b.im)); b.spin += cross(rb, j) * b.ii;
}
